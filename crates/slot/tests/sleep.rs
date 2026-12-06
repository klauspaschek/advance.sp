mod common;
use slot::{
    app::{App, Phase},
    power_settings::PowerSettings,
};
use slot_input::{Action, Btn};
use slot_power::{Battery, Charge, LedState, Platform, Power};
use slot_ui::QuickRow;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

struct SleepPlatform {
    root: PathBuf,
    calls: Arc<Mutex<Vec<Option<Duration>>>>,
    expired: bool,
}
impl Platform for SleepPlatform {
    fn set_backlight(&mut self, _: u8) {}
    fn battery(&self) -> Option<Battery> {
        None
    }
    fn charge(&self) -> Charge {
        Charge::Unknown
    }
    fn set_led(&mut self, _: LedState) {}
    fn poweroff(&mut self) -> ! {
        panic!("unexpected poweroff")
    }
    fn restart(&mut self) -> ! {
        panic!("unexpected restart")
    }
    fn root(&self) -> &Path {
        &self.root
    }
    fn now(&self) -> i64 {
        1_800_000_000
    }
    fn set_clock(&mut self, _: i64) {}
    fn set_rumble(&mut self, _: u16) {}
    fn supports_deep_sleep(&self) -> bool {
        true
    }
    fn suspend(&mut self, timeout: Option<Duration>) -> std::io::Result<bool> {
        self.calls.lock().unwrap().push(timeout);
        Ok(self.expired)
    }
}
fn setup(
    expired: bool,
    timeout: u8,
) -> (tempfile::TempDir, App, Arc<Mutex<Vec<Option<Duration>>>>) {
    let d = common::tmp_root_with_carts(&["Alpha", "Beta"]);
    common::clocked(d.path());
    let mut c = PowerSettings::default();
    c.lid_close = 1;
    c.sleep_timeout = timeout;
    c.save(d.path()).unwrap();
    let mut a = App::boot(d.path());
    let calls = Arc::new(Mutex::new(Vec::new()));
    a.set_power(Power::new(
        Box::new(SleepPlatform {
            root: d.path().into(),
            calls: calls.clone(),
            expired,
        }),
        Duration::from_secs(180),
    ));
    (d, a, calls)
}
#[test]
fn deep_sleep_waits_for_the_open_editor_to_commit_before_suspending() {
    let (d, mut a, calls) = setup(false, 0);
    a.open_studio();
    let editor=a.studio.as_mut().unwrap();
    editor.model.shell=Some(slot_store::ShellChoice {outline:slot_store::Outline::Auto,colour:[12,34,56],finish:slot_store::ShellFinish::Clear});
    a.apply(Action::LidClose);
    assert!(a.studio.as_ref().unwrap().busy());
    a.suspend_if_requested();
    assert!(calls.lock().unwrap().is_empty());
    let deadline=std::time::Instant::now()+Duration::from_secs(5);
    while calls.lock().unwrap().is_empty() {
        assert!(std::time::Instant::now()<deadline,"editor save prevented sleep");
        std::thread::sleep(Duration::from_millis(5));
        a.tick_ms(a.now()+17);a.suspend_if_requested();
    }
    assert_eq!(calls.lock().unwrap().len(),1);
    assert!(slot_store::scan(d.path()).unwrap().iter().any(|c|c.shell.is_some_and(|s|s.colour==[12,34,56])));
}
#[test]
fn deep_sleep_cancels_if_lid_reopens_and_power_wake_does_not_sleep_again() {
    let (_d, mut a, calls) = setup(false, 0);
    a.apply(Action::LidClose);
    assert!(a.suspend_requested());
    a.apply(Action::LidOpen);
    a.suspend_if_requested();
    assert!(calls.lock().unwrap().is_empty());
    a.apply(Action::LidClose);
    a.suspend_if_requested();
    assert_eq!(*calls.lock().unwrap(), vec![Some(Duration::from_secs(180))]);
    assert!(matches!(a.phase(), Phase::Shelf));
    a.apply(Action::PowerPress);
    a.apply(Action::PowerTap);
    assert!(matches!(a.phase(), Phase::Shelf));
}
#[test]
fn timed_wake_shuts_down_and_never_has_no_alarm() {
    let (_d, mut a, calls) = setup(true, 1);
    a.apply(Action::LidClose);
    a.suspend_if_requested();
    assert!(a.powering_off());
    assert_eq!(*calls.lock().unwrap(), vec![Some(Duration::from_secs(900))]);
    let (_d, mut a, calls) = setup(false, 3);
    a.apply(Action::LidClose);
    a.suspend_if_requested();
    assert!(!a.powering_off());
    assert_eq!(*calls.lock().unwrap(), vec![None]);
}
#[test]
fn power_page_persists_lid_choice_and_sleep_timer() {
    let (d, mut a, _) = setup(false, 0);
    a.apply(Action::QuickMenu);
    for _ in 0..QuickRow::Power.position(&[])%4 {
        a.apply(Action::GbaDown(Btn::Right));
    }
    for _ in 0..QuickRow::Power.position(&[])/4 {
        a.apply(Action::GbaDown(Btn::Down));
    }
    assert_eq!(a.quick_menu(), Some(QuickRow::Power));
    a.apply(Action::GbaDown(Btn::A));
    assert_eq!(a.quick_menu(), Some(QuickRow::LidClose));
    a.apply(Action::GbaDown(Btn::Right));
    a.apply(Action::GbaDown(Btn::Down));
    a.apply(Action::GbaDown(Btn::Right));
    let c = PowerSettings::read(d.path());
    assert_eq!((c.lid_close, c.sleep_timeout), (2, 5));
    a.apply(Action::LidClose);
    assert!(a.powering_off());
    assert!(!a.suspend_requested());
}

#[test]
fn menu_sleep_uses_deep_sleep_and_never_timer_without_shutting_down() {
    let (_d, mut a, calls) = setup(false, 3);
    a.apply(Action::QuickMenu);
    for _ in 0..QuickRow::Power.position(&[])%4 {
        a.apply(Action::GbaDown(Btn::Right));
    }
    for _ in 0..QuickRow::Power.position(&[])/4 {
        a.apply(Action::GbaDown(Btn::Down));
    }
    a.apply(Action::GbaDown(Btn::A));
    for _ in 0..QuickRow::SleepNow.position(&a.hidden_rows()) {
        a.apply(Action::GbaDown(Btn::Down));
    }
    assert_eq!(a.quick_menu(), Some(QuickRow::SleepNow));
    a.apply(Action::GbaDown(Btn::A));
    assert!(a.suspend_requested());
    a.suspend_if_requested();
    assert_eq!(*calls.lock().unwrap(), vec![None]);
    assert!(!a.powering_off());
}

#[test]
fn preferences_migrate_without_overwriting_other_comfort_settings() {
    let d = common::tmp_root_with_carts(&["Alpha"]);
    let path = d.path().join("Config/comfort.txt");
    let old = "sounds=0\nlid_close=1\nsleep_timeout=2\nnight=1\n";
    std::fs::write(&path, old).unwrap();
    let mut settings = PowerSettings::read(d.path());
    assert_eq!((settings.lid_close, settings.sleep_timeout), (1, 2));
    settings.sleep_timeout = 3;
    settings.save(d.path()).unwrap();
    assert_eq!(std::fs::read_to_string(path).unwrap(), old);
    assert_eq!(PowerSettings::read(d.path()).sleep_timeout, 3);
    std::fs::write(
        d.path().join("Config/power.txt"),
        "lid_close=99\nsleep_timeout=-1\n",
    )
    .unwrap();
    assert_eq!(PowerSettings::read(d.path()), PowerSettings::default());
}

#[test]
fn unavailable_suspend_wakes_safely_and_reports_the_failure() {
    let d = common::tmp_root_with_carts(&["Alpha"]);
    common::clocked(d.path());
    PowerSettings {
        lid_close: 1,
        sleep_timeout: 0,
    }
    .save(d.path())
    .unwrap();
    let mut a = App::boot(d.path());
    a.apply(Action::LidClose);
    assert!(a.suspend_requested());
    a.suspend_if_requested();
    assert!(!a.suspend_requested());
    assert!(matches!(a.phase(), Phase::Shelf));
    assert!(!a.powering_off());
    assert_eq!(a.toast(), Some(slot_ui::Toast::SleepUnavailable));
}

#[test]
fn shutdown_cancels_a_pending_deep_sleep() {
    let (_d, mut a, calls) = setup(false, 0);
    a.apply(Action::LidClose);
    assert!(a.suspend_requested());
    a.apply(Action::PowerHold);
    assert!(a.powering_off());
    assert!(!a.suspend_requested());
    a.suspend_if_requested();
    assert!(calls.lock().unwrap().is_empty());
}

#[test]
fn upstream_lid_timer_migrates_only_without_existing_fork_power_preferences() {
    let d = common::tmp_root_with_carts(&["Alpha"]);
    slot_store::write_slot_state(
        d.path(),
        &slot_store::SlotState {
            lid_off_min: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let imported = PowerSettings::read(d.path());
    assert_eq!(
        imported.duration(Duration::from_secs(180)),
        Some(Duration::from_secs(60))
    );
    PowerSettings {
        lid_close: 1,
        sleep_timeout: 3,
    }
    .save(d.path())
    .unwrap();
    let existing = PowerSettings::read(d.path());
    assert_eq!((existing.lid_close, existing.sleep_timeout), (1, 3));
    assert_eq!(existing.duration(Duration::from_secs(180)), None);
}

#[test]
fn deep_sleep_wake_reinstalls_the_remapped_shortcut_table() {
    use slot::session::Session;
    use slot_input::RawEvent;
    use slot_store::{Binding, Device, Modifier, Shortcut, ShortcutKeys};
    let (d, _, calls) = setup(false, 0);
    let mut keys = ShortcutKeys::default();
    keys.set(
        Shortcut::NightToggle,
        Binding::with(Modifier::Menu, Device::X),
    );
    slot_store::write_shortcuts(d.path(), &keys).unwrap();
    let mut session = Session::boot(d.path().to_path_buf());
    session.app_mut().set_power(Power::new(
        Box::new(SleepPlatform {
            root: d.path().into(),
            calls: calls.clone(),
            expired: false,
        }),
        Duration::from_secs(180),
    ));
    for (n, event) in [
        RawEvent::Down(Btn::Menu),
        RawEvent::Down(Btn::X),
        RawEvent::Up(Btn::X),
        RawEvent::Up(Btn::Menu),
    ]
    .into_iter()
    .enumerate()
    {
        session.feed([event], n as u64 * 20);
    }
    assert!(session.app().night_mode());
    session.app_mut().apply(Action::LidClose);
    session.update(0.1);
    assert_eq!(calls.lock().unwrap().len(), 1);
    assert!(matches!(session.app().phase(), Phase::Shelf));
    for (n, event) in [
        RawEvent::Down(Btn::Menu),
        RawEvent::Down(Btn::X),
        RawEvent::Up(Btn::X),
        RawEvent::Up(Btn::Menu),
    ]
    .into_iter()
    .enumerate()
    {
        session.feed([event], 300 + n as u64 * 20);
    }
    assert!(
        !session.app().night_mode(),
        "wake lost the configured MENU+X shortcut"
    );
}

// Unplugging the TV with the lid shut starts slot again on the handheld's screen: the lid's
// setting then waits, so the lid can be opened to play on.
#[test]
fn a_lid_shut_over_the_tv_waits_ten_seconds_after_the_cable_comes_out() {
    let (_d, mut a, calls) = setup(false, 0);
    a.arrive_from_tv();
    a.apply(Action::LidClose);
    assert!(!a.suspend_requested(), "slept at once, with no time to open the lid");
    assert!(a.lid_waiting());
    a.tick_ms(slot::app::LID_AFTER_TV_MS - 1);
    assert!(!a.suspend_requested());
    a.tick_ms(slot::app::LID_AFTER_TV_MS);
    assert!(a.suspend_requested(), "the lid stayed shut, and its setting never acted");
    a.suspend_if_requested();
    assert_eq!(calls.lock().unwrap().len(), 1);
}

#[test]
fn opening_the_lid_in_time_plays_on_and_the_next_close_acts_at_once() {
    let (_d, mut a, calls) = setup(false, 0);
    a.arrive_from_tv();
    a.apply(Action::LidClose);
    a.tick_ms(4_000);
    a.apply(Action::LidOpen);
    assert!(!a.lid_waiting());
    a.tick_ms(20_000);
    a.suspend_if_requested();
    assert!(calls.lock().unwrap().is_empty(), "slept after the lid was opened");
    assert!(matches!(a.phase(), Phase::Shelf));
    a.apply(Action::LidClose);
    assert!(a.suspend_requested(), "a later close of the lid waited as well");
}

#[test]
fn a_lid_closed_well_after_the_cable_came_out_acts_at_once() {
    let (_d, mut a, _calls) = setup(false, 0);
    a.arrive_from_tv();
    a.tick_ms(6_000);
    a.apply(Action::LidClose);
    assert!(a.suspend_requested());
    assert!(!a.lid_waiting());
}

/// Records when the session closes and reopens the output, against the platform's suspends.
struct ParkingSink {
    ring: Arc<slot::audio::Ring>,
    suspends: Arc<Mutex<Vec<Option<Duration>>>>,
    parks: Arc<Mutex<Vec<(bool, usize)>>>,
}
impl slot::audio::AudioSink for ParkingSink {
    fn open(&mut self, sample_rate: u32) -> Result<(), slot::audio::AudioError> {
        self.ring.reopen(sample_rate);
        Ok(())
    }
    fn ring(&self) -> Arc<slot::audio::Ring> {
        self.ring.clone()
    }
    fn park(&self, parked: bool) {
        let suspends = self.suspends.lock().unwrap().len();
        self.parks.lock().unwrap().push((parked, suspends));
    }
}

// BaseOS switches the speaker path on when a stream opens: one left open through deep sleep
// wakes silent, so the output is closed just before the system sleeps and free to open after.
#[test]
fn deep_sleep_closes_the_audio_output_until_after_wake() {
    use slot::session::Session;
    let (d, _, calls) = setup(false, 0);
    let parks = Arc::new(Mutex::new(Vec::new()));
    let sink = ParkingSink {
        ring: Arc::new(slot::audio::Ring::new(0)),
        suspends: calls.clone(),
        parks: parks.clone(),
    };
    let mut session = Session::boot_with(d.path().to_path_buf(), Box::new(sink));
    session.app_mut().set_power(Power::new(
        Box::new(SleepPlatform {
            root: d.path().into(),
            calls: calls.clone(),
            expired: false,
        }),
        Duration::from_secs(180),
    ));
    session.update(0.1);
    assert!(parks.lock().unwrap().is_empty(), "closed without sleeping");
    session.app_mut().apply(Action::LidClose);
    session.update(0.1);
    assert_eq!(calls.lock().unwrap().len(), 1);
    assert_eq!(
        *parks.lock().unwrap(),
        vec![(true, 0), (false, 1)],
        "closed before the suspend, reopened after it"
    );
}

#[test]
fn a_deferred_deep_sleep_leaves_the_audio_output_alone() {
    let (_d, mut a, calls) = setup(false, 0);
    a.open_studio();
    let editor = a.studio.as_mut().unwrap();
    editor.model.shell = Some(slot_store::ShellChoice {
        outline: slot_store::Outline::Auto,
        colour: [12, 34, 56],
        finish: slot_store::ShellFinish::Clear,
    });
    a.apply(Action::LidClose);
    assert!(a.suspend_requested());
    assert!(!a.suspend_ready(), "the editor is still saving");
    a.suspend_if_requested();
    assert!(calls.lock().unwrap().is_empty());
}
