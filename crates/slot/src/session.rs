use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::Duration;

use slot_input::{Action, Btn, Chord, Contexts, Entry, Gestures, Millis, Mod, RawEvent};
use slot_retro::Rumble;
use slot_store::Platform;
use slot_ui::FfState;

pub const RUMBLE_MIN_MS: Millis = 100;
pub const RUMBLE_MAX_MS: Millis = 150;

use crate::app::{App, Phase};
use crate::audio::{AudioSink, Ring, Sfx, opened_sink};
use crate::core::{Opened, open_core};
use crate::emu::{CoreState, EmuHandle, Speed};
use crate::frames::FrameRef;
use crate::input::Pad;
use crate::persist;
use crate::prefetch::Prefetch;

pub struct Session {
    usb_monitor: crate::usb_audio::Monitor,
    usb_switch: Option<crate::bluetooth::Manager>,
    bluetooth_volume: crate::bluetooth_volume::Volume,
    bluetooth_monitor: crate::bluetooth::Indicator,
    bluetooth_reconnect: crate::bluetooth::Reconnect,
    bluetooth_events: crate::bluetooth::Events,
    root: PathBuf,
    app: App,
    emu: Option<EmuHandle>,
    opening: Option<Opening>,
    sink: Box<dyn AudioSink>,
    gestures: Gestures,
    entries: Vec<Entry>,
    captured: Vec<Btn>,
    pad: Pad,
    sent: u16,
    rewinding: bool,
    fast: bool,
    motor: u16,
    pulse: Option<(Millis, u16)>,
    prefetch: Prefetch,
    reloading: bool,
    driven: bool,
}

impl Session {
    pub fn boot(root: PathBuf) -> Self {
        Self::boot_with(root, opened_sink())
    }

    pub fn boot_with(root: PathBuf, sink: Box<dyn AudioSink>) -> Self {
        let mut session = Session {
            usb_monitor: Default::default(),
            usb_switch: None,
            bluetooth_volume: Default::default(),
            bluetooth_monitor: Default::default(),
            bluetooth_reconnect: Default::default(),
            bluetooth_events: Default::default(),
            app: App::boot(&root),
            root,
            emu: None,
            opening: None,
            sink,
            gestures: Gestures::new(),
            entries: Vec::new(),
            captured: Vec::new(),
            pad: Pad::default(),
            sent: 0,
            rewinding: false,
            fast: false,
            motor: 0,
            pulse: None,
            prefetch: Prefetch::default(),
            reloading: false,
            driven: false,
        };
        // A game left running comes straight back. Its core loads on its own thread, so start it
        // now and let the card read overlap the rest of the boot. Waiting for the first update
        // left a cold boot (after a power off) idle on the slot for the whole load.
        if session.inserting() {
            session.sync_core();
        }
        session
    }

    fn software_volume(&self) -> u8 {
        self.bluetooth_volume
            .software_volume(
                self.app.bluetooth_volume_address(),
                self.app.output_volume(),
            )
            .min(self.app.kid_volume_limit())
    }

    pub fn play_sfx(&mut self, sfx: Sfx) {
        let ring = self.sink.ring();
        let rate = ring.sample_rate();
        if rate == 0 {
            return;
        }
        let mut samples = sfx.render(rate);
        crate::audio::volume::apply(&mut samples, self.software_volume());
        ring.mix(&samples);
    }

    pub fn prepare_poweroff(&mut self) {
        self.sink.shutdown();
    }

    pub fn audio_queued(&self) -> usize {
        self.sink.ring().queued_frames()
    }

    pub fn audio_ring(&self) -> std::sync::Arc<Ring> {
        self.sink.ring()
    }

    pub fn rumble(&mut self, strength: u16) {
        if strength == self.motor {
            return;
        }
        self.motor = strength;
        self.app.set_rumble(strength);
    }

    pub fn prefetching(&self) -> Option<&std::path::Path> {
        self.prefetch.reading()
    }

    pub fn core_rumble(&self) -> Option<&Rumble> {
        self.emu.as_ref().map(EmuHandle::rumble)
    }

    pub fn app(&self) -> &App {
        &self.app
    }

    pub fn app_mut(&mut self) -> &mut App {
        &mut self.app
    }

    pub fn emu(&self) -> Option<&EmuHandle> {
        self.emu.as_ref()
    }

    pub fn set_driven(&mut self, driven: bool) {
        self.driven = driven;
        if let Some(emu) = &self.emu {
            emu.set_driven(driven);
        }
    }

    pub fn frame_clock(&self) -> crate::pacing::FrameClock {
        self.emu
            .as_ref()
            .filter(|emu| emu.locked())
            .map_or_else(|| self.app.ui_frame_clock(), EmuHandle::frame_clock)
    }

    pub fn step_emulator(&self, timeout: Duration) -> bool {
        self.emu.as_ref().is_some_and(|emu| {
            emu.tick();
            emu.wait_frame(timeout)
        })
    }

    pub fn frame(&self) -> Option<FrameRef> {
        self.emu.as_ref().and_then(|e| e.latest_frame())
    }

    pub fn core_settling(&self) -> bool {
        self.opening.is_some()
            || self
                .emu
                .as_ref()
                .is_some_and(|e| e.state() == CoreState::Loading)
    }

    pub fn has_core(&self) -> bool {
        self.emu.is_some() || self.opening.is_some()
    }

    pub fn frame_ready(&self) -> bool {
        self.emu.as_ref().is_some_and(EmuHandle::frame_ready)
    }

    pub fn frames_published(&self) -> u64 {
        self.emu.as_ref().map_or(0, EmuHandle::published_count)
    }

    pub fn observed_speed(&self) -> Option<Speed> {
        self.emu.as_ref().map(EmuHandle::observed_speed)
    }

    pub fn frames_taken(&self) -> u64 {
        self.emu.as_ref().map_or(0, EmuHandle::frames_taken)
    }

    pub fn game_visible(&self) -> bool {
        self.app.game_visible()
    }

    pub fn feed(&mut self, events: impl IntoIterator<Item = RawEvent>, now: Millis) {
        let mut actions = Vec::new();
        let latched = self.gestures.ff_latched();
        self.gestures.set_context(self.app.input_context());
        let mut entries = self.app.binding_table().entries();
        if self.app.repair_offered() {
            let chord = Chord {
                modifier: Some(Mod::Select),
                button: Btn::Start,
            };
            entries.insert(
                0,
                Entry {
                    chord,
                    action: Action::RepairCard,
                    contexts: Contexts::ALL,
                },
            );
        }
        if self.app.kid_mode() {
            // Remove unsafe shortcuts before gesture matching so their button
            // combinations remain ordinary game input, rather than swallowed.
            entries.retain(|entry| self.app.kid_action_allowed(entry.action));
        }
        if self.entries != entries {
            self.gestures.set_entries(entries.clone());
            self.entries = entries;
        }
        for ev in events {
            // Code and keyboard editors use literal buttons, never game shortcuts or
            // delayed modifier gestures. Apply each edge before the next event.
            let button = match ev { RawEvent::Down(b) | RawEvent::Up(b) => b };
            // The button checker sees every button as it is, and none acts; power and the lid
            // still sleep and wake the handheld.
            if self.app.testing_buttons() && !matches!(button, Btn::Power | Btn::Lid) {
                self.gestures.observe(ev);
                self.app.test_button(ev, now);
                continue;
            }
            if self.app.literal_menu_buttons()
                && !self.dozing()
                && !matches!(button, Btn::Power | Btn::Lid | Btn::VolUp | Btn::VolDown)
            {
                self.gestures.observe(ev);
                match ev {
                    RawEvent::Down(b) if !self.captured.contains(&b) => {
                        self.captured.push(b);
                        self.act(if b == Btn::Menu { Action::QuickMenu } else { Action::GbaDown(b) });
                    }
                    RawEvent::Up(b) => {
                        self.captured.retain(|held| *held != b);
                        self.act(Action::GbaUp(b));
                    }
                    _ => {}
                }
                continue;
            }
            if self.app.capturing() {
                match ev {
                    RawEvent::Down(b) => self.captured.push(b),
                    RawEvent::Up(b) => self.captured.retain(|x| *x != b),
                }
                self.gestures.observe(ev);
                self.app.capture_input(ev);
                continue;
            }
            if let RawEvent::Up(b) = ev {
                if let Some(at) = self.captured.iter().position(|x| *x == b) {
                    self.captured.remove(at);
                    self.gestures.observe(ev);
                    continue;
                }
            }
            self.gestures.set_context(self.app.input_context());
            actions.extend(self.gestures.feed(ev, now));
            for action in actions.drain(..) {
                self.act(action);
            }
        }
        if self.app.capturing() || self.app.literal_menu_buttons() || self.dozing() {
            self.gestures.cancel_display_ramps();
        }
        self.app.test_tick(now);
        actions.extend(self.gestures.tick(now));
        if !latched && self.app.in_game_menu().is_some() {
            actions.extend(self.gestures.drop_ff_latch());
        }
        for action in actions {
            self.act(action);
        }
        self.sync_pad();
    }

    fn sync_pad(&mut self) {
        for btn in self.app.taken_buttons() {
            self.pad.apply(Action::GbaUp(btn));
        }
        if let Some(emu) = &self.emu {
            let mask = self.pad.mask(&self.app.controls());
            if trace() && mask.0 != self.sent {
                eprintln!("advance: pad {:#06x}", mask.0);
            }
            self.sent = mask.0;
            emu.set_input(mask);
        }
    }

    fn bridge_link(&mut self, f: impl FnOnce(&mut App)) {
        let had_link = self.app.link_active();
        f(&mut self.app);
        if had_link && !self.app.link_active() {
            if let Some(emu) = &self.emu {
                emu.end_link();
            }
        }
    }

    /// An action from a gamepad's extra buttons (screenshot, save or load state), taken like a
    /// shortcut, except while an editor reads buttons literally or the handheld sleeps.
    pub fn pad_action(&mut self, action: Action) {
        if self.app.capturing() || self.app.literal_menu_buttons() || self.dozing() {
            return;
        }
        self.act(action);
    }

    /// A step of the screen size from a gamepad's right stick, while a game plays.
    pub fn pad_picture(&mut self, larger: bool) {
        if self.app.capturing() || self.app.literal_menu_buttons() || self.dozing() {
            return;
        }
        self.app.step_picture(larger);
    }

    pub fn is_dozing(&self) -> bool {
        self.dozing()
    }

    fn act(&mut self, action: Action) {
        if trace() {
            eprintln!("advance: {action:?} in {:?}", self.app.phase());
        }
        if !self.app.kid_action_allowed(action) {
            return;
        }
        let menu_open = self.app.in_game_menu().is_some();
        match action {
            Action::RewindStart if !menu_open => self.rewinding = true,
            Action::RewindStop => self.rewinding = false,
            Action::FfStart if !menu_open => self.fast = true,
            Action::FfStop => self.fast = false,
            _ => {}
        }
        let menu = self.overlaid();
        self.bridge_link(|app| app.apply(action));
        if matches!(
            action,
            Action::VolumeUp | Action::VolumeDown | Action::MuteToggle
        ) {
            if let Some(emu) = &self.emu {
                emu.set_volume(self.software_volume());
            }
        }
        if menu || self.overlaid() {
            self.pad.clear();
        } else if self.app.takes_from_the_game(action) {
            if let Action::GbaDown(btn) | Action::GbaUp(btn) = action {
                self.pad.apply(Action::GbaUp(btn));
            }
        } else {
            self.pad.apply(action);
        }
        self.sync_rumble();
    }

    pub fn update(&mut self, dt: f32) {
        let was_overlaid = self.overlaid();
        let awake = !matches!(self.app.phase(), crate::app::Phase::Doze { .. });
        let (changed, watching) = self.bluetooth_events.poll(&self.root, awake);
        let mut automatic_choice = None;
        if awake {
            if let Some(worker) = &mut self.usb_switch {
                worker.poll();
                if let Some(menu) = &mut self.app.bluetooth {
                    menu.adopt_usb_switch(worker);
                    self.usb_switch = None;
                } else if !worker.busy() {
                    automatic_choice = worker.route_choice.take();
                    self.usb_switch = None;
                }
            }
            if changed {
                self.bluetooth_monitor.changed();
                self.bluetooth_reconnect.changed();
            }
            let connected = self.bluetooth_monitor.poll(watching);
            self.app
                .bluetooth_state(self.bluetooth_monitor.address(), connected);
            self.bluetooth_reconnect.poll(&self.root, connected);
            let inserted = self.usb_monitor.poll();
            if let Some(device) = inserted.filter(|d| {
                !std::fs::read_to_string(crate::usb_audio::route_path())
                    .is_ok_and(|s| s.trim() == d.route)
            }) {
                if self.usb_switch.is_none() {
                    if let Some(menu) = &mut self.app.bluetooth {
                        // A deliberate user action already in progress wins.
                        if !menu.busy() {
                            menu.select_usb_automatically(device.route);
                        }
                    } else {
                        let mut worker = crate::bluetooth::Manager::new(self.root.clone(), false);
                        worker.select_usb_automatically(device.route);
                        self.usb_switch = Some(worker);
                    }
                }
            }
            let route = std::fs::read_to_string(crate::usb_audio::route_path()).unwrap_or_default();
            let route = route.trim();
            // the TV's HDMI sound is no USB device, present or gone
            let selected = crate::usb_audio::valid_route(route) && !crate::hdmi::is_hdmi_route(route);
            let present = self.usb_monitor.devices.iter().any(|d| d.route == route);
            self.app
                .usb_state(selected && present, selected && !present);
            if selected && !present {
                // Lower local volume before allowing ALSA to open the speaker.
                if let Some(emu) = &self.emu {
                    emu.set_volume(self.software_volume());
                }
                if std::fs::read_to_string(crate::usb_audio::route_path())
                    .is_ok_and(|s| s.trim() == route)
                {
                    // the TV's speakers while it has the picture, else the handheld's
                    let _ = crate::usb_audio::write_route(crate::hdmi::default_route());
                }
            }
            let tv = self.app.on_tv() && crate::hdmi::is_hdmi_route(route);
            if let Some(menu) = &mut self.app.bluetooth {
                if menu.usb_devices != self.usb_monitor.devices {
                    menu.usb_devices = self.usb_monitor.devices.clone();
                    menu.selected = menu.selected.min(menu.rows().len().saturating_sub(1));
                }
                // `bluetooth_state` above reports no headset as the local output: put back the
                // output the sound really goes to, a USB device or the TV's speakers.
                if (selected && present) || tv {
                    menu.observe_output(Some(route), true);
                }
            }
        }

        self.bridge_link(|app| app.update(dt));
        // Open the lazy PCM during the slide, rather than spending the short
        // click waking the DAC at the detent. Keep it awake through shutdown.
        self.sink
            .ring()
            .set_warm(self.app.powering_off() && self.software_volume() > 0);

        if let Some(output) = self
            .app
            .bluetooth
            .as_mut()
            .and_then(|menu| menu.route_choice.take())
            .or(automatic_choice)
        {
            let usb = crate::usb_audio::valid_route(&output) && !crate::hdmi::is_hdmi_route(&output);
            let address = crate::bluetooth::valid_address(&output).then_some(output);
            self.bluetooth_monitor.select(address.clone());
            self.app.bluetooth_state(address.clone(), address.is_some());
            self.app.usb_state(usb, false);
        }
        // A headset whose volume slot set to silence (muted or 0%) keeps its stream: one whose
        // stream stopped may not report its own buttons turning the volume up again.
        let silent_headset = awake
            && self.app.feedback_volume() == 0
            && self.bluetooth_volume.linked(self.app.bluetooth_volume_address());
        self.sink.hold_open(self.app.wired_audio_active() || silent_headset);
        if awake {
            // muted is silence at the headset too, so its own buttons start from there
            if let Some(level) = self
                .bluetooth_volume
                .poll(self.app.bluetooth_volume_address(), self.app.feedback_volume())
            {
                self.app.observe_bluetooth_volume(level);
            }
        }
        if let Some(emu) = &self.emu {
            emu.set_volume(self.software_volume());
        }
        if let Some((client_id, transport)) = self.app.take_link_transport() {
            match &self.emu {
                Some(emu) => match self.app.link_player() {
                    Some(player) => emu.begin_cable(player, transport),
                    None => emu.begin_link(client_id, transport),
                },
                None => eprintln!("advance: link: a transport arrived with no core to run it"),
            }
        }
        if let Some(on)=self.app.take_frame_blending() {
            if !self.app.link_active() {
                if let Some(emu)=&self.emu {
                    let (key,value)=crate::frame_blending::option(self.app.core(),on);
                    emu.set_option(key,value);
                    if self.held() { emu.refresh_blending(); }
                }
            }
        }
        let mut recoloured = false;
        if let Some(p) = self.app.take_gb_colors() {
            if let Some(emu) = &self.emu {
                emu.set_option("mgba_gb_colors", p.core_name());
                recoloured = true;
            }
        }
        if let Some(on) = self.app.take_colour_correction() {
            if let Some((key, value)) =
                crate::core::colour_option(self.app.core(), self.app.playing_platform(), on)
            {
                if let Some(emu) = &self.emu {
                    emu.set_option(key, value);
                    recoloured = true;
                }
            }
        }
        if recoloured && self.held() && !self.app.link_active() {
            if let Some(emu) = &self.emu {
                emu.refresh();
            }
        }
        if let Some((stem, serial)) = self.app.take_link_reload() {
            self.reload_for_link(&stem, serial);
        }
        if self.app.link_active() {
            if self.emu.as_ref().is_some_and(EmuHandle::bios_mismatch) {
                self.bridge_link(|app| app.bios_mismatch());
            } else if self.emu.as_ref().is_some_and(EmuHandle::peer_ended) {
                self.bridge_link(|app| app.peer_ended());
            } else if self.emu.as_ref().is_some_and(EmuHandle::link_lost) {
                self.app.peer_lost();
            }
        }
        if let Some(sfx) = self.app.take_sfx() {
            self.play_sfx(sfx);
        }
        self.sync_core();
        self.sync_reload();
        if !self.has_core() {
            for action in self.gestures.drop_ff_latch() {
                self.act(action);
            }
        }
        let ready = self.emu.as_ref().is_some_and(EmuHandle::has_published);
        if ready && !self.app.game_ready() {
            launch("first frame shown");
        }
        self.app.set_game_ready(ready);
        self.sync_speed();
        if self.app.suspend_requested()
            && self
                .emu
                .as_ref()
                .is_none_or(|e| e.observed_speed() == Speed::Paused)
        {
            let ring = self.sink.ring();
            let was_muted = ring.muted();
            ring.set_muted(true);
            // Only when it will sleep now: a deferred sleep must not close and reopen the
            // speaker on every frame.
            let parked = self.app.suspend_ready();
            if parked {
                self.sink.park(true);
            }
            self.app.suspend_if_requested();
            if parked {
                self.sink.park(false);
            }
            ring.set_muted(was_muted);
            self.pad.clear();
            self.gestures = Gestures::new();
            self.entries.clear(); // Reinstall remapped shortcuts after clearing held inputs.
            self.sync_speed();
        }
        // Disconnects and policy timers can open a pause menu without an input edge.
        if !was_overlaid && self.overlaid() {
            self.pad.clear();
            self.fast = false;
            self.rewinding = false;
        }
        self.sync_rewind_hud();
        self.sync_ff_hud();
        self.sync_rumble();
        self.sync_pad();
        let now = self.app.now();
        self.prefetch.browse(self.app.browsed_rom(), now);
    }

    fn sync_rumble(&mut self) {
        let asked = match &self.emu {
            Some(emu) if self.playing() && self.app.rumble_enabled() => emu.rumble().strength(),
            _ => {
                self.pulse = None;
                return self.rumble(0);
            }
        };
        let now = self.app.now();
        let want = match (asked, self.pulse) {
            (0, Some((at, strength))) if now.saturating_sub(at) < RUMBLE_MIN_MS => strength,
            (0, _) => {
                self.pulse = None;
                0
            }
            (asked, Some((at, _))) => {
                self.pulse = Some((at, asked));
                if now.saturating_sub(at) < RUMBLE_MAX_MS {
                    asked
                } else {
                    0
                }
            }
            (asked, None) => {
                self.pulse = Some((now, asked));
                asked
            }
        };
        self.rumble(want);
    }

    fn sync_ff_hud(&mut self) {
        let ff = match (self.actually_fast_forwarding(), self.gestures.ff_latched()) {
            (false, _) => FfState::Off,
            (true, false) => FfState::Held,
            (true, true) => FfState::Latched,
        };
        self.app.set_ff(ff);
    }

    fn sync_rewind_hud(&mut self) {
        let fill = self
            .actually_rewinding()
            .then(|| self.emu.as_ref().map(EmuHandle::rewind_fill))
            .flatten();
        match fill {
            Some(fill) => self.app.show_rewind(fill),
            None => self.app.hide_rewind(),
        }
    }

    fn actually_rewinding(&self) -> bool {
        !self.app.kid_mode() && self.rewinding && self.playing() && self.app.may_rewind()
    }

    fn actually_fast_forwarding(&self) -> bool {
        !self.app.kid_mode() && self.fast && self.playing() && self.app.may_fast_forward()
    }

    fn inserting(&self) -> bool {
        matches!(self.app.phase(), Phase::Inserting { .. })
    }

    fn showing_polaroids(&self) -> bool {
        matches!(self.app.phase(), Phase::Polaroids { .. })
    }

    fn overlaid(&self) -> bool {
        self.showing_polaroids() || self.held()
    }

    fn playing(&self) -> bool {
        matches!(self.app.phase(), Phase::Playing { .. }) && !self.held()
    }

    fn held(&self) -> bool {
        self.app.parent_controls_open()
            || self.app.network.as_ref().is_some_and(|m|m.visible)
            || self.app.game_menu_open()
            || self.app.in_game_menu().is_some()
            || self.app.repair_prompt()
            || self.app.shutting_down()
    }

    fn dozing(&self) -> bool {
        matches!(self.app.phase(), Phase::Doze { .. })
    }

    fn ejecting(&self) -> bool {
        matches!(self.app.phase(), Phase::Ejecting { .. })
    }

    fn sync_speed(&self) {
        if let Some(emu) = &self.emu {
            emu.set_fast_quarters(u32::from(self.app.ff_speed()));
            emu.set_ff_sound(self.app.ff_sound());
            emu.set_speed(
                if self.inserting()
                    || self.ejecting()
                    || self.showing_polaroids()
                    || self.dozing()
                    || (self.held() && !self.app.link_active())
                {
                    Speed::Paused
                } else if self.actually_fast_forwarding() {
                    Speed::Fast
                } else {
                    Speed::Normal
                },
            );
            emu.set_rewinding(self.actually_rewinding());
            emu.set_turbo(self.app.turbo());
            emu.set_rewind_recording(self.app.records_rewind());
        }
    }

    fn no_core() -> bool {
        std::env::var_os("SLOT_NO_CORE").is_some_and(|v| v != "0")
    }

    fn sync_core(&mut self) {
        if Self::no_core() {
            return;
        }
        let stem = match self.app.phase() {
            Phase::Shelf => {
                self.opening = None;
                self.emu = None;
                return;
            }
            Phase::Inserting { cart, .. } => cart.clone(),
            _ => return,
        };
        if self.emu.is_none() && self.opening.is_none() {
            let (_, serial) = self.app.link_mode(&stem);
            self.spawn_core(&stem, serial);
        }
        if !self.finish_opening() {
            return;
        }
        match self.emu.as_ref().map(EmuHandle::state) {
            Some(CoreState::Loading) => {}
            Some(CoreState::Ready) => {
                if let (true, Some(emu)) = (self.app.palette_live(), &self.emu) {
                    emu.set_option("mgba_gb_colors", self.app.gb_colors().core_name());
                }
                self.app.on_core_ready()
            }
            Some(CoreState::Failed) | None => {
                self.emu = None;
                self.app.on_core_failed();
            }
        }
    }

    fn spawn_core(&mut self, stem: &str, serial: &'static str) {
        let Some((rom, platform)) = self
            .app
            .seated_cart()
            .filter(|c| c.stem == stem)
            .map(|c| (c.rom.clone(), c.platform))
        else {
            return;
        };
        let core = slot_store::core_for_platform(&self.root, stem, platform);
        launch(&format!("opening {stem} on {}", core.as_str()));
        self.app.set_core(core);
        self.app.set_platform(platform);
        self.app
            .set_video_mode(crate::video_mode::video_mode_for(&self.root, stem));
        self.app.set_link_loaded(serial);
        let root = self.root.clone();
        let stem = stem.to_owned();
        let clean = self.app.starting_clean();
        let player = self.app.link_player();
        let chosen = self.app.gb_colors();
        let colour = self.app.colour_correction_for(platform);
        let join = std::thread::Builder::new()
            .name("advance-open".into())
            .spawn(move || {
                let resume = match clean {
                    true => Ok(None),
                    false => persist::read_resume(&root, platform, core, &stem),
                };
                launch("resume state read");
                let palette = crate::core::palette_for(chosen, platform, &rom, player);
                let opened = open_core(&root, core, platform, serial, colour, palette, player);
                launch("core opened");
                let sav = persist::read_sav(&root, platform, &stem);
                launch("save read");
                Loaded {
                    opened,
                    rom,
                    platform,
                    player,
                    palette_live: palette.is_some(),
                    sav,
                    resume,
                }
            })
            .ok();
        self.opening = join.map(|join| Opening { join: Some(join) });
    }

    fn finish_opening(&mut self) -> bool {
        let Some(opening) = &mut self.opening else {
            return true;
        };
        if !opening.join.as_ref().is_some_and(JoinHandle::is_finished) {
            return false;
        }
        let loaded = opening.join.take().and_then(|j| j.join().ok());
        self.opening = None;
        let Some(loaded) = loaded else {
            return true;
        };
        self.app.set_palette_live(loaded.palette_live);
        self.app.set_named_core(loaded.opened.named);
        let ring = self.sink.ring();
        let sav = self.app.card_read("save", loaded.sav);
        let resume = self.app.card_read("resume", loaded.resume);
        let (sav_unread, resume_unread) = (sav.is_none(), resume.is_none());
        let (core, rom, sav, resume) = (
            if loaded.player.is_none() {
                // GB and GBC run on mGBA and share RetroAchievements' GB address space.
                let layout = if loaded.platform == Platform::Gba {slot_retro::AchievementLayout::Gba} else {slot_retro::AchievementLayout::Gb};
                match self.app.network.as_ref().and_then(|m|m.achievement_hub()) {
                    Some(hub)=>hub.wrap(loaded.opened.core, layout), None=>loaded.opened.core,
                }
            } else {loaded.opened.core},
            loaded.rom,
            sav.flatten(),
            resume.flatten(),
        );
        // Tilt cartridges answer differently on GBA and on the Game Boy (MBC7).
        slot_retro::Motion::shared().set_accel_scale(match loaded.platform {
            Platform::Gba => slot_retro::GBA_TILT_SCALE,
            _ => slot_retro::GB_TILT_SCALE,
        });
        let emu = match loaded.player.filter(|_| loaded.platform == Platform::Gba) {
            Some(p) => EmuHandle::spawn_linked(core, rom, ring, sav, resume, p),
            None => EmuHandle::spawn(core, rom, ring, sav, resume),
        };
        if sav_unread {
            emu.refuse_save_ram();
        }
        if resume_unread {
            emu.refuse_resume();
        }
        self.app.set_resume_unread(resume_unread);
        emu.set_volume(self.software_volume());

        emu.set_driven(self.driven);
        self.app.set_snapshot(Box::new(emu.snapshot()));
        self.emu = Some(emu);
        true
    }

    fn reload_for_link(&mut self, stem: &str, serial: &'static str) {
        eprintln!("advance: link: loading {stem} again with gpsp_serial={serial}");
        if self.emu.is_some() {
            self.app.flush_resume();
        }
        self.opening = None;
        self.emu = None;
        self.spawn_core(stem, serial);
        self.reloading = true;
    }

    fn sync_reload(&mut self) {
        if !self.reloading || !self.finish_opening() {
            return;
        }
        match self.emu.as_ref().map(EmuHandle::state) {
            Some(CoreState::Loading) => {}
            Some(CoreState::Ready) => {
                self.reloading = false;
                self.app.link_reload_done();
            }
            Some(CoreState::Failed) | None => {
                self.reloading = false;
                self.emu = None;
                self.app.link_reload_failed();
                if let Some((stem, serial)) = self.app.take_link_reload() {
                    self.reload_for_link(&stem, serial);
                }
            }
        }
    }
}

struct Loaded {
    opened: Opened,
    rom: PathBuf,
    platform: Platform,
    player: Option<u8>,
    palette_live: bool,
    sav: std::io::Result<Option<Vec<u8>>>,
    resume: std::io::Result<Option<Vec<u8>>>,
}

struct Opening {
    join: Option<JoinHandle<Loaded>>,
}

impl Drop for Opening {
    fn drop(&mut self) {
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

pub(crate) fn trace() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SLOT_TRACE").is_some())
}

fn launch(step: &str) {
    eprintln!("advance: launch: {step} at {:.1} ms", crate::boot_time::ms());
}

#[cfg(test)]
mod kid_shortcut_tests {
    use super::*;
    #[test]
    fn child_shortcuts_cannot_arm_fast_or_rewind_latches() {
        let d = tempfile::tempdir().unwrap();
        let mut keys = slot_store::ShortcutKeys::default();
        keys.set(slot_store::Shortcut::FastForwardToggle, slot_store::Binding::plain(slot_store::Device::R2));
        slot_store::write_shortcuts(d.path(), &keys).unwrap();
        let mut sink = crate::audio::StubSink::new();
        sink.open(48000).unwrap();
        let mut session = Session::boot_with(d.path().to_path_buf(), Box::new(sink));
        session.app.kids.active = true;
        session.feed(
            [
                RawEvent::Down(Btn::Select),
                RawEvent::Down(Btn::X),
                RawEvent::Up(Btn::X),
                RawEvent::Up(Btn::Select),
            ],
            0,
        );
        assert!(
            session
                .entries
                .iter()
                .all(|entry| session.app.kid_action_allowed(entry.action))
        );
        assert!(!session.entries.iter().any(|entry| matches!(
            entry.action,
            Action::SaveState
                | Action::LoadState
                | Action::FfStart
                | Action::FfToggle
                | Action::RewindStart
        )));
        for action in [Action::FfStart, Action::FfToggle, Action::RewindStart] {
            session.act(action);
        }
        assert!(!session.fast && !session.rewinding);
        session.app.kid_menu = Some(crate::kid_menu::Menu::new(
            d.path().to_path_buf(),
            session.app.kids.clone(),
        ));
        for action in [Action::FfStart, Action::FfToggle, Action::RewindStart] {
            session.act(action);
        }
        assert!(!session.fast && !session.rewinding);
        session.fast = true;
        session.rewinding = true;
        assert!(!session.actually_fast_forwarding());
        assert!(!session.actually_rewinding());
    }
}
