use std::path::PathBuf;
use std::time::{Duration, Instant};

use slot::frontend::Frontend;
use slot::input::DeviceInput;
use slot::pacing::FramePacer;
use slot::panel_turn::{panel_turn, PanelTurn};
use slot_gfx::{Compositor, FbdevSurface, Surface};
use slot_power::{trace_first_frame, DevicePlatform};

const CARD: &str = "/mnt/sdcard";

const STEP_TIMEOUT: Duration = Duration::from_millis(12);

const LOG_SYNC: Duration = Duration::from_secs(1);

pub fn run() {
    slot::boot_time::mark("start");
    let _ = std::thread::Builder::new()
        .name("advance-fonts".into())
        .spawn(slot_ui::warm_fonts);
    let audio = std::thread::Builder::new()
        .name("advance-audio-open".into())
        .spawn(slot::audio::opened_sink);
    let root = std::env::var_os("SLOT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(CARD));
    let mut surface = match FbdevSurface::new() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("advance: {e}");
            return;
        }
    };
    slot::boot_time::mark("surface");
    let mut compositor = match Compositor::new(&surface) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("advance: {e}");
            return;
        }
    };
    slot::boot_time::mark("compositor");
    let framebuffer = surface.window_size();
    // on a TV the framebuffer is 16:9 (hdmi.sh): slot still draws the handheld's 720x480
    // screen, upright, and places it in the middle of the framebuffer each frame
    let on_tv = slot::hdmi::active();
    let panel = if on_tv {
        (slot_gfx::OUT_W, slot_gfx::OUT_H)
    } else {
        framebuffer
    };
    let env = |key| std::env::var(key).ok();
    let turn = if on_tv {
        PanelTurn::None
    } else {
        panel_turn(
            panel,
            slot::baseos::var("BASEOS_PANEL_ROTATION_CCW").as_deref(),
            env("SLOT_ROTATE").as_deref(),
        )
    };
    let turned = turn != PanelTurn::None;
    let window = if turned { (panel.1, panel.0) } else { panel };
    eprintln!(
        "advance: baseos target {}, model {}, rotation ccw {}",
        slot::baseos::var("BASEOS_TARGET").unwrap_or_default(),
        slot::baseos::var("BASEOS_MODEL").unwrap_or_default(),
        slot::baseos::var("BASEOS_PANEL_ROTATION_CCW").unwrap_or_default()
    );
    eprintln!(
        "advance: panel {}x{}, canvas {}x{}, turn {turn:?}",
        panel.0, panel.1, window.0, window.1
    );
    if on_tv {
        eprintln!(
            "advance: hdmi: framebuffer {}x{}, the screen centred in it",
            framebuffer.0, framebuffer.1
        );
    }
    if turned {
        if let Err(e) = compositor.set_panel_turn(panel, turn == PanelTurn::Ccw) {
            eprintln!("advance: {e}");
            return;
        }
    }
    let platform = DevicePlatform::new(root.clone());
    eprintln!("advance: {}", platform.report());
    platform.trace_boot();
    slot::boot_time::mark("platform");
    let sink = match audio.map(|h| h.join()) {
        Ok(Ok(sink)) => sink,
        _ => slot::audio::opened_sink(),
    };
    slot::boot_time::mark("audio");
    let mut frontend = Frontend::boot_with(Box::new(platform), sink);
    slot::boot_time::mark("frontend");
    let target = slot::baseos::var("BASEOS_TARGET").unwrap_or_default();
    frontend.set_left_stick(slot::input::evdev::has_left_stick(&target));
    frontend.upload_boot_faces(&mut compositor);
    slot::boot_time::mark("faces");
    frontend.upload_bezel(&mut compositor, window);
    frontend.enable_boot_intro(&mut compositor);
    slot::boot_time::mark("bezel");
    let mut input = DeviceInput::open(&root);
    slot::motion::MotionSensor::install(&root);
    let mut hotplug = slot::hdmi::Hotplug::default();
    let started = Instant::now();
    slot::boot_time::mark("input");
    let card = root.clone();
    let _ = std::thread::Builder::new()
        .name("advance-bootlogo".into())
        .spawn(move || {
            slot::bootlogo::refresh(&card);
            slot::root::sweep_temps(&card);
        });
    let _ = std::thread::Builder::new()
        .name("advance-logsync".into())
        .spawn(sync_log_writes);
    let mut drawn = false;
    frontend.drive_emulator();
    let mut pacer = FramePacer::new(Instant::now());
    let (mut frames, mut steps) = (0u32, 0u32);
    let mut said = Instant::now();
    loop {
        let deadline = pacer.deadline(frontend.frame_clock(), Instant::now());
        if let Some(left) = deadline.checked_duration_since(Instant::now()) {
            std::thread::sleep(left);
        }
        input.steer_with_stick(frontend.app().left_stick_dpad());
        input.pad_faces_by_position(frontend.app().pad_faces_by_position());
        input.set_testing(frontend.app().testing_buttons());
        frontend.set_controllers(!input.gamepads().is_empty(), input.pad_pressed_last());
        frontend.advance(&mut input);
        for (name, down) in input.take_tested() {
            frontend.test_extra(name, down);
        }
        for action in input.take_actions() {
            frontend.pad_action(action);
        }
        for larger in input.take_picture_steps() {
            frontend.pad_picture(larger);
        }
        // a controller turned on while the handheld sleeps lightly wakes it, as on a console
        if input.take_pad_arrival() && frontend.dozing() {
            input.press_power();
        }
        // a cable in or out of the HDMI port: save, then run the launcher again in this process,
        // which switches the output before the new slot draws
        if hotplug.poll(started.elapsed().as_millis() as u64) && frontend.leave_for_cable() {
            // as on a normal end: GL objects first, then the EGL surface and display
            drop(compositor);
            drop(surface);
            let e = slot::hdmi::relaunch(&root, on_tv);
            eprintln!("advance: hdmi: could not run the launcher again: {e}");
            return;
        }
        if frontend.restarting() {
            frontend.restart();
        }
        if frontend.repairing() {
            frontend.repair();
        }
        if frontend.powering_off() {
            frontend.poweroff();
            return;
        }
        if slot::crash::stopping() {
            eprintln!("advance: told to stop, saving first");
            frontend.stop();
            return;
        }
        let due = pacer.due(frontend.frame_clock(), Instant::now());
        for step in 0..due {
            if step > 0 {
                frontend.advance(&mut input);
            }
            let completed = frontend.step_emulator(STEP_TIMEOUT);
            steps += 1;
            if !pacer.stepped(frontend.frame_clock(), Instant::now()) || !completed {
                break;
            }
        }

        if on_tv {
            let fill = frontend.app().tv_fills_screen();
            compositor.set_letterbox(Some(slot_gfx::letterbox(framebuffer, window, fill)));
        }
        frontend.render(&mut compositor, window);
        let swap = Instant::now();
        if let Err(e) = surface.swap() {
            eprintln!("advance: {e}");
            frontend.stop();
            return;
        }
        let swap_took = swap.elapsed();
        slot::latency::swapped(swap_took.as_secs_f64() * 1000.0);
        if slot::latency::tracing() {
            frames += 1;
            if frames == 600 {
                eprintln!(
                    "advance: pace: {frames} presents, {steps} steps, {:.2} presents/s, {:.2} nominal fps, {} missed game periods",
                    frames as f64 / said.elapsed().as_secs_f64(),
                    1.0 / frontend.frame_clock().period.as_secs_f64(),
                    pacer.dropped
                );
                (frames, steps) = (0, 0);
                said = Instant::now();
            }
        }
        if !drawn {
            drawn = true;
            slot::boot_time::mark("first frame");
            trace_first_frame();
        }
    }
}

fn sync_log_writes() {
    let mut synced = 0;
    loop {
        std::thread::sleep(LOG_SYNC);
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        if unsafe { libc::fstat(2, &mut st) } != 0 {
            return;
        }
        if st.st_size != synced {
            #[cfg(target_os = "linux")]
            unsafe {
                libc::syncfs(2);
            }
            synced = st.st_size;
        }
    }
}
