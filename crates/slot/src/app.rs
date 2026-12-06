#[path = "kid_controls.rs"]
mod kid_controls;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use slot_gfx::{Canvas, OUT_H, OUT_W};
use slot_input::{Action, Btn, MENU_DOUBLE_TAP_MS, MUTE_CHORD_MS, RawEvent};
use slot_power::{Battery, Charge, LedState, LidPolicy, Power, RepairResult};
use slot_retro::LinkChannel;
use slot_store::{
    BLUE_LIGHT_MAX, BRIGHTNESS_MAX, BezelPick, Cart, Core, FF_SPEEDS, GbColors, Platform, RING_MAX,
    FavoriteSort, PlayHistory, Recent, Shader, ShotDir, ShotEntry, SlotState, StateEntry, StateRing, VOLUME_MAX,
    WallpaperPick, WallpaperTint, format_stamp, parse_stamp, read_slot_state, scan,
    write_slot_state,
};
use slot_ui::{
    CART_W, CHIP_H, CHIP_U, CHIP_V, CHIP_W, ClockPicker, Draw, FfState, GbShell, HINT_EDGE,
    HOP_LIFT, Hud, HudKind, Icon, LinkBadge, MOUTH_H, Millis, Placed, Polaroids, PowerChoice,
    QuickMenu, QuickMenuFaces, QuickRow, QuickValue, REPEAT_DELAY_MS, Refusal, SHADOW_H, SHADOW_W,
    SOCKET_H, SOCKET_U, SOCKET_V, SOCKET_W, Shelf, ShotMode, ShotViewer, SlotChrome, TURN_PAD,
    TexId, Toast, board_from, board_zoom, draw_empty_slot, draw_ground, 
    ease, grown, lid_at, lid_from, lift_of, on_board, repeat_gap,
    shelf_cart_at,
};

use crate::audio::Sfx;
use crate::core_picker::{Chip, CorePicker, Outcome, Press};
use crate::link_kind::{LinkKind, link_carried, link_dual, link_kind, serial_option};
use crate::link_radio::{LinkRole, RadioJob, RadioJobs, radio_jobs};
use crate::link_screen::LinkSprites;
use crate::link_start::{LinkFail, LinkProgress, LinkStarter, LinkStep, link_port};
use crate::loading_mark::LoadingMark;
use crate::persist::{self, Snapshot};
use crate::video_mode::{self, VideoMode};
use slot_store::{
    Binding, CarouselKeys, Controls, Device, GameButton, Modifier, ShortcutKeys, read_carousel,
    read_controls, read_shortcuts, write_carousel, write_controls, write_shortcuts,
};

pub const RECORDING: &str = "Recording";
pub const CLASH_MARK: &str = "!";

#[derive(Copy, Clone, Debug)]
struct BindCapture {
    row: QuickRow,
    menu: bool,
    first: Option<Device>,
}

pub const INSERT_S: f32 = 0.73;
/// How long a lid shut over the TV waits once the cable is out, for the hand to open it and play
/// on: unplugging comes first, then opening.
pub const LID_AFTER_TV_MS: Millis = 10_000;
/// How soon after starting again a shut lid still counts as the one closed over the TV.
const LID_FROM_TV_MS: Millis = 5_000;
const INSERT_HOLD_S: f32 = 0.28;

pub const SEATED_AT: f32 = INSERT_S - INSERT_HOLD_S;

pub const EJECT_S: f32 = SEATED_AT;

const EJECT_HOLD_S: f32 = 0.35;

const POWER_ON_S: f32 = 0.22;

const POWER_OFF_S: f32 = 0.16;


const BLANK_WARM_S: f32 = 1.5;
const BLANK_DIM: f32 = 0.1;

const VOLUME_STEP: u8 = 5;
/// A radio switched on but idle: its status icon is drawn at this opacity.
const IDLE_RADIO_ALPHA: f32 = 0.45;

const AUTOSAVE_MS: Millis = 60_000;
const RESUME_MS: Millis = 300_000;
const SETTLED_MS: Millis = 10_000;
const CARD_CHECK_MS: Millis = 2_000;

const BATTERY_CRITICAL: u8 = 5;

const REPAIR_BATTERY_MIN: u8 = 20;

const BATTERY_POLL_MS: Millis = 10_000;
const MENU_REVEAL_MS: Millis = 180;

const CHARGE_POLL_MS: Millis = 1_000;
const HEADPHONES_POLL_MS: Millis = 500;

const BATTERY_LOW: u8 = 20;

pub const UNDO_GRACE_MS: Millis = 30_000;

pub const LINK_LOST_MS: Millis = 2000;

const PLAY_HOLD_MS: Millis = 500;

const SHUTDOWN_SHOW_MS: Millis = 250;

const REPAIR_GAP: u32 = 12;

const CORE_PICKER_RECEDE: f32 = 0.26;

const SLOT_NAME_IN_MS: Millis = 200;
const SLOT_NAME_HOLD_MS: Millis = 1200;
const SLOT_NAME_OUT_MS: Millis = 800;
const SLOT_NAME_ALPHA: f32 = 1.0;
const CORE_PICKER_DIM: f32 = 0.25 / (1.0 - CORE_PICKER_RECEDE);
const CORE_LEGEND_Y: f32 = OUT_H as f32 - MOUTH_H - slot_ui::MENU_HINT_H as f32 - 12.0;
const CORE_LEGEND_GAP: f32 = 24.0;
const LINK_TEXT_Y: f32 = 44.0;
const LINK_LEGEND_Y: f32 = OUT_H as f32 - MOUTH_H - slot_ui::MENU_HINT_H as f32 - 12.0;
pub const LINK_SCRIM: [f32; 4] = [0.0, 0.0, 0.0, 0.5];
const LINK_LEGEND_GAP: f32 = 40.0;
const LINK_LEGEND_EDGE: f32 = 16.0;

fn link_keys_w(faces: &[(TexId, u32)]) -> f32 {
    faces
        .iter()
        .map(|(_, w)| w.saturating_sub(HINT_EDGE) as f32)
        .sum::<f32>()
        + LINK_LEGEND_GAP * faces.len().saturating_sub(1) as f32
}
const LID_SHADOW_W: f32 = 168.0;
const LID_SHADOW_H: f32 = 18.0;
const LID_SHADOW_DROP: f32 = 27.1;
const LID_SHADOW_ALPHA: f32 = 0.8;
const FACES_WAIT_MS: Millis = 1500;

const ALERT_HOLD: f32 = 0.45;
const ALERT_GONE: f32 = 0.9;

const CLOCK_FLOOR: i64 = 1_577_836_800;

pub enum PendingUndo {
    Save {
        stamp: String,
        evicted: Option<(String, Vec<u8>, Vec<u8>)>,
    },
    Load {
        prior: Vec<u8>,
    },
}

struct LinkSession {
    client_id: u16,
    lost_at: Option<Millis>,
}

struct LinkStarting {
    starter: LinkStarter,
    client_id: u16,
}

struct Reload {
    stem: String,
    role: LinkRow,
    cancelled: bool,
    from: LinkKind,
    from_serial: &'static str,
    fallback: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GameMenu {
    Pick(LinkRow),
    Working {
        role: LinkRow,
        step: LinkStep,
        since: Millis,
    },
    Linked {
        role: LinkRow,
        worked: Millis,
        since: Millis,
        opened: bool,
    },
    Failed {
        role: LinkRow,
        fail: LinkFail,
        worked: Millis,
        since: Millis,
    },
    Unplug {
        role: LinkRow,
        since: Millis,
    },
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LinkRow {
    Host,
    Join,
}

impl LinkRow {
    pub const ALL: [LinkRow; 2] = [LinkRow::Host, LinkRow::Join];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn text(self) -> &'static str {
        match self {
            LinkRow::Host => "Host",
            LinkRow::Join => "Join",
        }
    }

    pub fn role(self) -> LinkRole {
        match self {
            LinkRow::Host => LinkRole::Host,
            LinkRow::Join => LinkRole::Join,
        }
    }

    pub fn client_id(self) -> u16 {
        match self {
            LinkRow::Host => 0,
            LinkRow::Join => 1,
        }
    }

    pub fn other(self) -> LinkRow {
        match self {
            LinkRow::Host => LinkRow::Join,
            LinkRow::Join => LinkRow::Host,
        }
    }

    pub fn from_client_id(id: u16) -> LinkRow {
        if id == 0 {
            LinkRow::Host
        } else {
            LinkRow::Join
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LinkLegend {
    Cancel,
    Mode,
    Swap,
    Link,
    Ok,
    Back,
    EndLink,
}

impl LinkLegend {
    pub const ALL: [LinkLegend; 7] = [
        LinkLegend::Cancel,
        LinkLegend::Mode,
        LinkLegend::Swap,
        LinkLegend::Link,
        LinkLegend::Ok,
        LinkLegend::Back,
        LinkLegend::EndLink,
    ];

    pub fn index(self) -> usize {
        self as usize
    }
}

pub const LINKED_HOLD_MS: Millis = 1000;

pub const UNPLUG_HOLD_MS: Millis = 420;

#[derive(Debug)]
pub enum Phase {
    SetClock {
        picker: ClockPicker,
        seed: i64,
        from_menu: bool,
    },
    Shelf,
    QuickMenu {
        row: QuickRow,
    },
    Inserting {
        cart: String,
        t: f32,
        core_ready: bool,
        resumed: bool,
        clean: bool,
    },
    Playing {
        cart: String,
    },
    Ejecting {
        cart: String,
        t: f32,
    },
    Polaroids {
        cart: String,
    },
    About,
    Doze {
        cart: Option<String>,
    },
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Rack {
    Recents,
    Favorites,
    Of(Platform),
}

impl Rack {
    fn platform(self) -> Option<Platform> {
        match self {
            Rack::Of(p) => Some(p),
            Rack::Recents | Rack::Favorites => None,
        }
    }

    fn key(self) -> String {
        match self {
            Rack::Recents => "recents".into(),
            Rack::Favorites => "favorites".into(),
            Rack::Of(p) => p.dir_name().to_ascii_lowercase(),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Rack::Recents => "Recents",
            Rack::Favorites => "Favorites",
            Rack::Of(p) => p.name(),
        }
    }
}

const RECENTS_AT: usize = 0;
const FAVORITES_AT: usize = 1;

struct FavoriteRemoval {
    platform: Platform,
    stem: String,
    shelf: usize,
    since: Millis,
    released: bool,
}

pub struct App {
    pub kids: crate::kid_policy::Policy,
    pub kid_menu: Option<crate::kid_menu::Menu>,
    pub network: Option<crate::network::Menu>,
    pub studio: Option<crate::studio_menu::Menu>,
    net_time: crate::net_time::NetTime,
    shell_logos: crate::shell_logos::Loader,
    pub display_schedule: Option<crate::display_schedule::Menu>,
    kid_error: bool,
    catalog: Vec<Cart>,
    pub bluetooth: Option<crate::bluetooth::Manager>,
    bluetooth_supported: bool,
    pad_faces_by_position: bool,
    /// The HDMI transmitter has the output (checked at start: the cable restarts slot).
    on_tv: bool,
    /// Started again because the TV's cable went out: until then, a lid found shut is the one
    /// closed over the TV, and waits [`LID_AFTER_TV_MS`] instead of acting at once.
    left_tv_until: Option<Millis>,
    /// A lid shut over the unplugged TV acts at this time, unless it opens first.
    lid_wait: Option<Millis>,
    /// A Bluetooth (or USB) controller is connected now.
    controllers: bool,
    pub(crate) kid_status_icon: Option<TexId>,
    pub ra_sync_indicator: Option<TexId>,
    pub wifi_connecting_indicator: Option<TexId>,
    pub hud_wifi_connecting_indicator: Option<TexId>,
    pub wifi_indicator: Option<TexId>,
    pub hud_wifi_indicator: Option<TexId>,
    /// Wi-Fi is on but not connected: its icon is drawn dimmed.
    pub wifi_idle: bool,
    /// The Bluetooth rune, while Bluetooth is switched on; dimmed while nothing is connected.
    pub radio_indicator: Option<TexId>,
    /// A controller is connected.
    pub pad_indicator: Option<TexId>,
    radio_on: bool,
    radio_checked_at: u64,
    pub audio_indicator: Option<TexId>,
    pub hud_audio_indicator: Option<TexId>,
    pub mute_indicator: Option<TexId>,
    pub hud_mute_indicator: Option<TexId>,
    bluetooth_connected: bool,
    bluetooth_route: Option<String>,
    usb_active: bool,
    /// The motion sensor was plugged in at the last look (for its toasts).
    tilt_present: bool,
    disconnect_volume: u8,
    pause_on_disconnect: bool,
    bluetooth_probe: Option<std::sync::mpsc::Receiver<bool>>,
    phase: Phase,
    shelves: Vec<(Rack, Shelf)>,
    shelf_at: usize,
    orphaned: Vec<TexId>,
    play_held: Option<Millis>,
    favorite_removal: Option<FavoriteRemoval>,
    kid_removal: Option<FavoriteRemoval>,
    kid_remove_face: Option<(TexId, u32, u32)>,
    favorite_departure: Option<Millis>,
    favorite_remove_face: Option<(TexId, u32, u32)>,
    held_dir: Option<(Btn, Millis, usize)>,
    refusal: Option<Refusal>,
    refused_from: Option<f32>,
    alert_face: Option<TexId>,
    shutdown_faces: Vec<(TexId, u32, u32)>,
    power_switch_faces: Option<[[TexId; 2]; 4]>,
    repair_faces: Vec<(TexId, u32, u32)>,
    core_picker: Option<CorePicker>,
    studio_after_picker: bool,
    core_board_face: Option<TexId>,
    core_interior_face: Option<TexId>,
    core_lid_face: Option<TexId>,
    core_faces_stem: Option<String>,
    cart_appearance_revision: u64,
    core_socket_faces: Vec<TexId>,
    core_chip_faces: Vec<TexId>,
    core_blank_chip_face: Option<TexId>,
    core_chip_shadow_face: Option<TexId>,
    core_legend_faces: Vec<(TexId, u32)>,
    game_menu: Option<GameMenu>,
    link_sprites: Option<LinkSprites>,
    link_shot: Option<TexId>,
    link_hardware: LinkKind,
    last_role: LinkRow,
    link_choices: HashMap<String, LinkKind>,
    link_loaded: Option<&'static str>,
    link_reload: Option<(String, &'static str)>,
    reload: Option<Reload>,
    link_menu_faces: Vec<(TexId, u32, u32)>,
    link_linked_face: Option<(TexId, u32, u32)>,
    link_step_faces: Vec<(TexId, u32, u32)>,
    link_fail_faces: Vec<(TexId, u32, u32)>,
    link_legend_faces: Vec<(TexId, u32)>,
    starting: Option<LinkStarting>,
    link_transport: Option<(u16, Box<dyn LinkChannel>)>,
    restarting: bool,
    repairing: bool,
    repair_prompt: bool,
    reset_prompt: Option<QuickRow>,
    reset_faces: Vec<(TexId, u32, u32)>,
    delete_prompt: bool,
    delete_faces: Vec<(TexId, u32, u32)>,
    act_at: Millis,
    power_click_at: Option<Millis>,
    root: Option<PathBuf>,
    state: SlotState,
    display_settings: crate::display_settings::DisplaySettings,
    play_history: PlayHistory,
    history_readable: bool,
    history_dirty: bool,
    history_queued_at: Millis,
    history_tick: Option<(Platform, String, Millis)>,
    left_stick: bool,
    controls: Controls,
    capture: Option<BindCapture>,
    plugged_face: Option<TexId>,
    binding_faces: HashMap<String, [(TexId, u32, u32); 2]>,
    carousel: CarouselKeys,
    shortcuts: ShortcutKeys,
    vol_before: Vec<(u8, bool, Millis)>,
    snapshot: Option<Box<dyn Snapshot>>,
    core: Core,
    colour_pending: Option<bool>,
    blending_pending: Option<bool>,
    frame_blending: [bool;3],
    palette_live: bool,
    palette_pending: Option<GbColors>,
    link_player: Option<u8>,
    platform: Platform,
    named_core: bool,
    video_mode: VideoMode,
    link: Option<LinkSession>,
    sfx: Option<Sfx>,
    click_at: Option<Millis>,
    click_variant: u8,
    polaroids: Option<Polaroids>,
    pending: Option<(PendingUndo, Millis)>,
    legend_faces: Vec<TexId>,
    undo_face: Option<TexId>,
    clock_faces: Option<(TexId, TexId)>,
    clock_return_row:QuickRow,
    clock_back: Option<(TexId, u32)>,
    quick_menu_faces: Option<QuickMenuFaces>,
    menu_motion: slot_ui::MenuMotion,
    about_motion: slot_ui::AboutMotion,
    about_body_face: Option<TexId>,
    menu_title_motion: std::cell::RefCell<slot_ui::expressive::ChromeMotion>,
    menu_hint_motion: std::cell::RefCell<slot_ui::expressive::ChromeMotion>,
    settings_return_game: Option<String>,
    about_heading: Option<(TexId,u32,u32)>,
    custom_chrome: Vec<(TexId,Vec<Draw>,Vec<Draw>)>,
    special_menu_cache: std::cell::RefCell<Vec<(u64,Vec<Draw>)>>,
    kid_surface: slot_ui::expressive::SurfaceMotion,
    kid_meter_motion: slot_ui::expressive::SurfaceMotion,
    kid_meter_face: Option<(TexId,u32,u32)>,
    pub network_meter_face: Option<(TexId,u32,u32)>,
    footer_motion: slot_ui::expressive::SurfaceMotion,
    settings_notice_revision: u64,
    current_custom_face: Option<(u64, TexId)>,
    switch_motion: slot_ui::expressive::SwitchMotion,
    slider_motion: slot_ui::expressive::SliderMotion,
    clock_motion: slot_ui::expressive::RectMotion,
    footer_contrast:Option<[bool;2]>,
    current_custom_sliders: Vec<slot_ui::MenuSlider>,
    previous_custom_sliders: Vec<slot_ui::MenuSlider>,
    current_custom_switches: Vec<slot_ui::MenuSwitch>,
    previous_custom_switches: Vec<slot_ui::MenuSwitch>,
    previous_custom_face: Option<(u64, TexId)>,
    status_motion: slot_ui::expressive::StatusMotion,
    quick_clock_faces: Option<[(TexId, u32, u32); 2]>,
    quick_wallpaper_faces: Option<[(TexId, u32, u32); 2]>,
    quick_palette_faces: Option<[(TexId, u32, u32); 2]>,
    quick_bezel_faces: [Option<[(TexId, u32, u32); 2]>; 3],
    game_bezel: Option<TexId>,
    in_game_menu: Option<QuickRow>,
    /// 0 while the pause footer is off the bottom, 1 when it sits in the carousel's place.
    footer: f32,
    footer_row: Option<QuickRow>,
    states_from_menu: bool,
    menu_tap: Option<(Millis, Option<QuickRow>)>,
    sticker_face: Option<TexId>,
    ground: Option<TexId>,
    blur: Option<TexId>,
    wallpaper: Option<TexId>,
    random_wallpaper: Option<Option<String>>,
    battery_percent: slot_ui::Printed,
    bolt: Option<TexId>,
    hud_bolt: Option<TexId>,
    slot_faces: Option<(TexId, TexId)>,
    shelf_platform: slot_ui::Printed,
    shelf_platform_h:u32,
    shelf_title: slot_ui::Printed,
    name_pending: bool,
    slot_letter: Option<char>,
    shelf_named: Option<Millis>,
    shelf_clock: slot_ui::Printed,
    hud: Hud,
    screen: f32,
    blank_s: f32,
    lift: f32,
    sp_strip: Option<TexId>,
    eject_overlay: f32,
    eject_close_s: f32,
    eject_strip: bool,
    panel: (u32, u32),
    game_ready: bool,
    clock: f64,
    power: Option<Power>,
    dozed_at: Millis,
    power_settings: crate::power_settings::PowerSettings,
    suspend_pending: bool,
    wake_guard: Option<std::time::Instant>,
    woke_on_press: bool,
    autosave_at: Millis,
    resume_at: Millis,
    loading: Option<LoadingMark>,
    marked: bool,
    playing_since: Option<Millis>,
    pending_save: Option<std::thread::JoinHandle<()>>,
    card_writes: Arc<crate::card_log::CardWrites>,
    resume_unread: bool,
    card_read_only: bool,
    card_check_at: Millis,
    battery_at: Millis,
    charge_at: Millis,
    headphones: bool,
    headphones_at: Millis,
    battery: Option<Battery>,
    battery_warned: bool,
    last_charge: Option<Charge>,
    charging_notice_at: Option<Millis>,
    last_led: Option<LedState>,
    powering_off: bool,
    radio: Box<dyn RadioJobs>,
    state_writer: crate::state_writer::StateWriter,
    shot_writer: crate::shot_writer::ShotWriter,
    shot_wanted: bool,
    last_shot: Option<i64>,
    shot_listing: Option<std::sync::mpsc::Receiver<Vec<ShotEntry>>>,
    has_states: bool,
    has_shots: bool,
    shot_viewer: Option<ShotViewer>,
    delete_shot_faces: Vec<(TexId, u32, u32)>,
    shot_hint_faces: Vec<(TexId,u32)>,
    shot_opens: u64,
    shot_tick_face: Option<(TexId, u32, u32)>,
    delete_shot_text: Option<[(TexId, u32, u32); 2]>,
}

const FACE_AHEAD: i32 = 8;
const FACE_KEEP: i32 = 12;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FaceWant {
    pub shelf: usize,
    pub index: usize,
    pub on_screen: bool,
}

fn shelves_of(carts: Vec<Cart>) -> Vec<(Rack, Shelf)> {
    let mut rows: Vec<(Rack, Vec<Cart>)> = [Rack::Recents, Rack::Favorites]
        .into_iter()
        .chain(Platform::ALL.iter().map(|p| Rack::Of(*p)))
        .map(|r| (r, Vec::new()))
        .collect();
    for cart in carts {
        if let Some((_, row)) = rows.iter_mut().find(|(r, _)| *r == Rack::Of(cart.platform)) {
            row.push(cart);
        }
    }
    rows.into_iter()
        .map(|(rack, carts)| (rack, Shelf::new(carts)))
        .collect()
}

fn shift_down(draws: &mut [Draw], dy: f32) {
    if dy == 0.0 {
        return;
    }
    for draw in draws {
        match draw {
            Draw::RoundRect { y, .. }
            | Draw::Rect { y, .. }
            | Draw::Tex { y, .. }
            | Draw::Part { y, .. }
            | Draw::Turned { y, .. } => *y += dy,
            Draw::Lava { .. } | Draw::Game | Draw::Shot { .. } | Draw::Capture => {}
        }
    }
}

impl App {
    pub fn new(carts: Vec<Cart>) -> Self {
        let catalog = carts.clone();
        let shelves = shelves_of(carts);
        let shelf_at = shelves
            .iter()
            .position(|(_, s)| !s.carts.is_empty())
            .unwrap_or(0);
        let state_writer = crate::state_writer::StateWriter::spawn();
        let card_writes = state_writer.card_writes();
        App {
            kids: crate::kid_policy::Policy::default(),
            kid_menu: None,
            network: None,
            studio: None,
            net_time: crate::net_time::NetTime::new(Arc::new(crate::sntp::fetch)),
            shell_logos: crate::shell_logos::Loader::default(),
            display_schedule: None,
            kid_error: false,
            catalog,
            bluetooth: None,
            bluetooth_supported: false,
            pad_faces_by_position: true,
            on_tv: false,
            left_tv_until: None,
            lid_wait: None,
            controllers: false,
            kid_status_icon: None,
            ra_sync_indicator: None,
            wifi_connecting_indicator: None,
            hud_wifi_connecting_indicator: None,
            wifi_indicator: None,
            hud_wifi_indicator: None,
            wifi_idle: false,
            radio_indicator: None,
            pad_indicator: None,
            radio_on: false,
            radio_checked_at: 0,
            audio_indicator: None,
            hud_audio_indicator: None,
            mute_indicator: None,
            hud_mute_indicator: None,
            bluetooth_connected: false,
            bluetooth_route: None,
            usb_active: false,
            tilt_present: false,
            disconnect_volume: 0,
            pause_on_disconnect: false,
            bluetooth_probe: None,
            radio: radio_jobs(),
            state_writer,
            shot_writer: crate::shot_writer::ShotWriter::spawn(card_writes.clone()),
            shot_wanted: false,
            last_shot: None,
            shot_listing: None,
            has_states: false,
            has_shots: false,
            shot_viewer: None,
            delete_shot_faces: Vec::new(),
            shot_hint_faces: Vec::new(),
            shot_opens: 0,
            shot_tick_face: None,
            delete_shot_text: None,
            phase: Phase::Shelf,
            shelves,
            shelf_at,
            orphaned: Vec::new(),
            play_held: None,
            favorite_removal: None,
            kid_removal: None,
            kid_remove_face: None,
            favorite_departure: None,
            favorite_remove_face: None,
            held_dir: None,
            refusal: None,
            refused_from: None,
            alert_face: None,
            shutdown_faces: Vec::new(),
            power_switch_faces: None,
            repair_faces: Vec::new(),
            core_picker: None,
            studio_after_picker: false,
            core_board_face: None,
            core_interior_face: None,
            core_lid_face: None,
            core_faces_stem: None,
            cart_appearance_revision: 0,
            core_socket_faces: Vec::new(),
            core_chip_faces: Vec::new(),
            core_blank_chip_face: None,
            core_chip_shadow_face: None,
            core_legend_faces: Vec::new(),
            game_menu: None,
            link_sprites: None,
            link_shot: None,
            link_hardware: LinkKind::Cable,
            last_role: LinkRow::Host,
            link_choices: HashMap::new(),
            link_loaded: None,
            link_reload: None,
            reload: None,
            link_menu_faces: Vec::new(),
            link_linked_face: None,
            link_step_faces: Vec::new(),
            link_fail_faces: Vec::new(),
            link_legend_faces: Vec::new(),
            starting: None,
            link_transport: None,
            restarting: false,
            repairing: false,
            repair_prompt: false,
            reset_prompt: None,
            reset_faces: Vec::new(),
            delete_prompt: false,
            delete_faces: Vec::new(),
            act_at: 0,
            power_click_at: None,
            root: None,
            state: SlotState::default(),
            display_settings: Default::default(),
            play_history: PlayHistory::default(),
            history_readable: true,
            history_dirty: false,
            history_queued_at: 0,
            history_tick: None,
            left_stick: false,
            controls: Controls::default(),
            capture: None,
            plugged_face: None,
            binding_faces: HashMap::new(),
            carousel: CarouselKeys::default(),
            shortcuts: ShortcutKeys::default(),
            vol_before: Vec::new(),
            snapshot: None,
            core: Core::default(),
            colour_pending: None,
            blending_pending: None,
            frame_blending: [false;3],
            palette_live: false,
            palette_pending: None,
            link_player: None,
            platform: Platform::default(),
            named_core: false,
            video_mode: VideoMode::default(),
            link: None,
            sfx: None,
            click_at: None,
            click_variant: 0,
            polaroids: None,
            pending: None,
            legend_faces: Vec::new(),
            undo_face: None,
            clock_faces: None,clock_return_row:QuickRow::DateTime,
            clock_back: None,
            quick_menu_faces: None,
            menu_motion: slot_ui::MenuMotion::default(),
            about_motion: slot_ui::AboutMotion::default(),
            about_body_face: None,
            menu_title_motion: Default::default(),menu_hint_motion:Default::default(),
            settings_return_game:None,about_heading:None,custom_chrome:Default::default(),
            special_menu_cache: Default::default(),
            kid_surface: Default::default(),
            kid_meter_motion:Default::default(),kid_meter_face:None,network_meter_face:None,
            footer_motion: Default::default(),
            settings_notice_revision: 0,
            current_custom_face: None,
            switch_motion: Default::default(),
            slider_motion:Default::default(),clock_motion:Default::default(),footer_contrast:None,
            current_custom_sliders:Vec::new(),previous_custom_sliders:Vec::new(),
            current_custom_switches: Vec::new(),
            previous_custom_switches: Vec::new(),
            previous_custom_face: None,
            status_motion: Default::default(),
            quick_clock_faces: None,
            quick_wallpaper_faces: None,
            quick_palette_faces: None,
            quick_bezel_faces: [None, None, None],
            game_bezel: None,
            in_game_menu: None,
            footer: 0.0,
            footer_row: None,
            states_from_menu: false,
            menu_tap: None,
            sticker_face: None,
            ground: None,
            blur: None,
            wallpaper: None,
            random_wallpaper: None,
            battery_percent: slot_ui::Printed::default(),
            bolt: None,
            hud_bolt: None,
            slot_faces: None,
            shelf_platform: slot_ui::Printed::default(),
            shelf_platform_h:slot_ui::HINT_H,
            shelf_title: slot_ui::Printed::default(),
            name_pending: false,
            slot_letter: None,
            shelf_named: None,
            shelf_clock: slot_ui::Printed::default(),
            hud: Hud::new(),
            screen: 0.0,
            blank_s: 0.0,
            lift: 1.0,
            sp_strip: None,
            eject_overlay: 0.0,
            eject_close_s: POWER_OFF_S,
            eject_strip: false,
            panel: (0, 0),
            game_ready: false,
            clock: 0.0,
            power: None,
            dozed_at: 0,
            power_settings: Default::default(),
            suspend_pending: false,
            wake_guard: None,
            woke_on_press: false,
            autosave_at: AUTOSAVE_MS,
            resume_at: RESUME_MS,
            loading: None,
            marked: false,
            playing_since: None,
            pending_save: None,
            card_writes,
            resume_unread: false,
            card_read_only: false,
            card_check_at: 0,
            battery_at: BATTERY_POLL_MS,
            charge_at: CHARGE_POLL_MS,
            headphones: false,
            headphones_at: 0,
            battery: None,
            battery_warned: false,
            last_charge: None,
            charging_notice_at: None,
            last_led: None,
            powering_off: false,
        }
    }

    pub fn boot(root: &Path) -> Self {
        Self::boot_marked(root, LoadingMark::from_env())
    }

    pub fn boot_marked(root: &Path, loading: Option<LoadingMark>) -> Self {
        crate::root::ensure(root);
        crate::boot_time::mark("root");
        let carts = scan(root).unwrap_or_default();
        crate::boot_time::mark("scan");
        let mut app = App::new(carts);
        app.root = Some(root.to_path_buf());
        app.network = Some(crate::network::Menu::new(root.to_path_buf()));
        app.bluetooth_probe = crate::bluetooth::probe(root);
        app.disconnect_volume = crate::bluetooth::disconnect_volume(root);
        app.pause_on_disconnect = crate::bluetooth::pause_on_disconnect(root);
        app.loading = loading;

        app.state = read_slot_state(root);
        app.state.shell_colour=app.state.shell_colour.resolved(app.state.appearance.light());
        match PlayHistory::read(root) {
            Ok(history) => app.play_history = history,
            Err(e) => { app.history_readable = false; eprintln!("advance: play history: {e}"); }
        }
        // Seed known recency once from the old list without inventing playtime or dates.
        if app.history_readable && !root.join("Config/play-history.txt").exists() {
            for recent in app.state.recents.iter().rev() {
                app.play_history.started(recent.platform, &recent.stem, None);
                app.history_dirty = true;
            }
        }
        app.display_settings = crate::display_settings::DisplaySettings::read(root, &app.state);
        (app.state.brightness, app.state.blue_light) = app.display_settings.current();
        app.power_settings = crate::power_settings::PowerSettings::read(root);
        app.pad_faces_by_position = crate::bluetooth::pad_faces_by_position(root);
        app.on_tv = crate::hdmi::active();
        // the TV shows the game without a shader; the handheld gets its own back
        if crate::hdmi::swap_shaders(root, &mut app.state, app.on_tv) {
            app.persist();
        }
        if !app.on_tv {
            crate::hdmi::forget_kept_shaders(root);
            if crate::hdmi::left_tv() {
                app.arrive_from_tv();
            }
        }
        for p in Platform::ALL { app.frame_blending[p as usize]=crate::frame_blending::read(root,p); }
        app.carousel = read_carousel(root);
        app.shortcuts = read_shortcuts(root);
        app.controls = read_controls(root);
        app.restock_recents();
        app.restock_favorites();
        if let Some((at, i)) = app.remembered_seat() {
            app.shelf_at = at;
            app.shelves[at].1.select(i);
        } else if !app.shelves[RECENTS_AT].1.carts.is_empty() {
            app.shelf_at = RECENTS_AT;
        }
        match crate::kid_policy::Policy::read(root) {
            Ok(policy) => app.kids = policy,
            Err(_) => {
                app.kids.active = true;
                app.kid_error = true;
            }
        }
        app.apply_kid_scope();
        if app.kids.active {
            app.phase = Phase::Shelf;
            app.state.cart = None;
            app.state.cart_platform = None;
            if app.kid_error {
                app.open_kid_controls();
            }
        } else if app.state.clock_set {
            app.start();
        } else {
            app.phase = clock_screen(system_secs(), 0, false);
        }
        app
    }

    fn start(&mut self) {
        if self.kids.active {
            self.phase = Phase::Shelf;
            return;
        }
        if let Some(stem) = self.loading.as_ref().and_then(LoadingMark::left) {
            return self.start_after_a_crash(&stem);
        }
        let seated = if self.single_cart() {
            Some((self.shelf_at, 0))
        } else {
            let stem = self.state.cart.clone();
            let platform = self.state.cart_platform;
            stem.and_then(|stem| {
                let shelf = &self.shelf().carts;
                let here = shelf
                    .iter()
                    .position(|c| c.stem == stem && platform.is_none_or(|p| c.platform == p));
                here.map(|i| (self.shelf_at, i))
                    .or_else(|| self.seat_of(&stem, platform))
            })
        };
        self.phase = Phase::Shelf;
        match seated {
            Some((at, i)) => {
                self.shelf_at = at;
                self.shelf_mut().select(i);
                self.insert(!self.state.auto_load);
                if let Phase::Inserting { resumed, t, .. } = &mut self.phase {
                    *resumed = true;
                    *t = INSERT_S;
                }
            }
            None => {
                self.state.cart = None;
                self.state.cart_platform = None;
                self.name_pending = true;
            }
        }
    }

    fn start_after_a_crash(&mut self, stem: &str) {
        eprintln!("advance: {stem} took slot down while it was loading, starting on the shelf");
        if let Some(mark) = &self.loading {
            mark.clear();
        }
        self.phase = Phase::Shelf;
        let platform = self
            .state
            .cart_platform
            .or_else(|| self.carts().find(|c| c.stem == stem).map(|c| c.platform));
        self.state.cart = None;
        self.state.cart_platform = None;
        self.name_pending = true;
        self.persist_soon();
        let (Some(root), Some(platform)) = (&self.root, platform) else {
            return;
        };
        let core = slot_store::core_for_platform(root, stem, platform);
        let ring = StateRing::new(root, platform, core, stem);
        match ring.retire_resume(&format_stamp(self.wall_secs())) {
            Ok(Some(to)) => eprintln!("advance: resume: moved {stem}'s state to {}", to.display()),
            Ok(None) => {}
            Err(e) => eprintln!("advance: resume: could not move {stem}'s state aside: {e}"),
        }
    }

    fn settle_loading_mark(&mut self) {
        if !self.marked {
            return;
        }
        let settled = match self.phase {
            Phase::Playing { .. } => {
                let since = *self.playing_since.get_or_insert(self.now());
                self.now().saturating_sub(since) >= SETTLED_MS
            }
            Phase::Shelf => true,
            _ => false,
        };
        if settled {
            self.clear_loading_mark();
        }
    }

    pub fn clear_loading_mark(&mut self) {
        if let Some(mark) = &self.loading {
            mark.clear();
        }
        self.marked = false;
        self.playing_since = None;
    }

    fn shelf(&self) -> &Shelf {
        &self.shelves[self.shelf_at].1
    }

    fn shelf_mut(&mut self) -> &mut Shelf {
        &mut self.shelves[self.shelf_at].1
    }

    fn switch_shelf(&mut self, by: i32) {
        let Some(to) = self.next_shelf(by) else {
            return;
        };
        self.shelf_mut().release_hold();
        self.play_held = None;
        self.shelf_at = to;
        self.shelf_platform = slot_ui::Printed::default();
        self.slot_letter = None;
        self.shelf_named = None;
        self.name_pending = true;
    }

    fn track_held_dir(&mut self, action: Action) {
        match action {
            Action::GbaDown(b @ (Btn::Up | Btn::Down | Btn::Left | Btn::Right)) => {
                if self.held_dir.map(|(held, ..)| held) != Some(b) {
                    self.held_dir = Some((b, self.now() + REPEAT_DELAY_MS, 0));
                }
            }
            Action::GbaUp(b) if self.held_dir.is_some_and(|(held, ..)| held == b) => {
                self.held_dir = None;
            }
            _ => {}
        }
    }

    fn repeat_held_dir(&mut self) {
        let Some((btn, due, fired)) = self.held_dir else {
            return;
        };
        if self.now() < due {
            return;
        }
        if !self.repeats(btn) {
            self.held_dir = None;
            return;
        }
        self.held_dir = Some((btn, self.now() + repeat_gap(fired), fired + 1));
        self.apply(Action::GbaDown(btn));
    }

    fn repeats(&self, btn: Btn) -> bool {
        if self.studio.is_some() {return matches!(btn,Btn::Up|Btn::Down|Btn::Left|Btn::Right);}
        if let Some(menu)=self.network.as_ref().filter(|m|m.visible) { return menu.repeats(btn); }
        if self.display_schedule.is_some() { return true; }
        let vertical = matches!(btn, Btn::Up | Btn::Down);
        if let Some(menu)=&self.bluetooth {return !menu.busy() && (vertical || menu.slider_selected());}
        if !vertical && matches!(btn,Btn::Left|Btn::Right) && self.quick_menu().or(self.in_game_menu()).is_some_and(|row|matches!(row,QuickRow::Brightness|QuickRow::BlueLight|QuickRow::PlayBrightness|QuickRow::PlayBlueLight)) {return true;}

        if self.game_menu.is_some() {
            return false;
        }
        match self.phase {
            Phase::SetClock { .. } => true,
            Phase::QuickMenu { row } => vertical || row.page()==QuickRow::MAIN,
            Phase::Shelf => vertical && self.core_picker.is_none(),
            Phase::Polaroids { .. } => match self.shot_viewer.as_ref().map(ShotViewer::mode) {
                Some(ShotMode::Grid) => true,
                Some(ShotMode::Zoomed) => false,
                _ => !vertical,
            },
            Phase::Playing { .. } => vertical && self.in_game_menu.is_some(),
            _ => false,
        }
    }

    fn jump_letter(&mut self, dir: i32) {
        let before = self.shelf().index;
        match dir > 0 {
            true => self.shelf_mut().jump_next_letter(),
            false => self.shelf_mut().jump_prev_letter(),
        }
        if self.shelf().index == before {
            return;
        }
        let Some(letter) = self.selected_stem().map(slot_store::initial) else {
            return;
        };
        if self.slot_letter != Some(letter) {
            self.shelf_platform = slot_ui::Printed::default();
        }
        self.slot_letter = Some(letter);
        self.shelf_named = None;
        self.name_pending = true;
    }

    fn slot_name_alpha(&self) -> f32 {
        let Some(at) = self.shelf_named else {
            return 0.0;
        };
        let t = self.now().saturating_sub(at);
        let level = if t < SLOT_NAME_IN_MS {
            t as f32 / SLOT_NAME_IN_MS as f32
        } else if t < SLOT_NAME_IN_MS + SLOT_NAME_HOLD_MS {
            1.0
        } else {
            let out = t - SLOT_NAME_IN_MS - SLOT_NAME_HOLD_MS;
            1.0 - (out as f32 / SLOT_NAME_OUT_MS as f32).min(1.0)
        };
        SLOT_NAME_ALPHA * ease(level)
    }

    fn next_shelf(&self, by: i32) -> Option<usize> {
        let n = self.shelves.len() as i32;
        (1..n)
            .map(|step| (self.shelf_at as i32 + by * step).rem_euclid(n) as usize)
            .find(|at| !self.shelves[*at].1.carts.is_empty())
    }

    fn remembered_seat(&self) -> Option<(usize, usize)> {
        let key = self.state.shelf.as_deref()?;
        let cart = self.state.shelf_cart.as_ref()?;
        let at = self.shelves.iter().position(|(r, _)| r.key() == key)?;
        let i = self.shelves[at]
            .1
            .carts
            .iter()
            .position(|c| c.platform == cart.platform && c.stem == cart.stem)?;
        Some((at, i))
    }

    fn remember_shelf(&mut self) {
        let Some(cart) = self.shelf().carts.get(self.shelf().index) else {
            return;
        };
        self.state.shelf_cart = Some(Recent {
            platform: cart.platform,
            stem: cart.stem.clone(),
        });
        self.state.shelf = Some(self.shelves[self.shelf_at].0.key());
        self.persist();
    }

    fn seat_of(&self, stem: &str, platform: Option<Platform>) -> Option<(usize, usize)> {
        self.shelves
            .iter()
            .enumerate()
            .filter(|(_, (r, _))| {
                platform.is_none_or(|want| r.platform().is_none_or(|p| p == want))
            })
            .find_map(|(at, (_, shelf))| {
                shelf
                    .carts
                    .iter()
                    .position(|c| c.stem == stem && platform.is_none_or(|p| c.platform == p))
                    .map(|i| (at, i))
            })
    }

    pub fn confirm_clock(&mut self) {
        let Phase::SetClock {
            picker,
            seed,
            from_menu,
        } = &self.phase
        else {
            return;
        };
        let (moved, offset, from_menu) = (picker.secs() - *seed, picker.offset_min(), *from_menu);
        let utc = self.utc_secs() + moved;
        if let Some(power) = &mut self.power {
            power.set_clock(utc);
        }
        self.state.utc_offset_min = offset as i16;
        self.state.clock_set = true;
        self.display_settings.override_until = None;
        self.sync_display_schedule();
        self.save_display();
        self.persist();
        if from_menu {
            self.return_from_settings_page(self.clock_return_row);
        } else {
            self.start();
        }
    }

    fn apply_clock_edit(&mut self) {
        let Phase::SetClock{picker,seed,from_menu:true}=&mut self.phase else{return;};
        let moved=picker.secs()-*seed;let offset=picker.offset_min()as i16;
        if moved==0 && offset==self.state.utc_offset_min {return;}
        *seed=picker.secs();
        let utc=self.utc_secs()+moved;
        if moved!=0 {if let Some(power)=&mut self.power {power.set_clock(utc);}}
        self.state.utc_offset_min=offset;self.state.clock_set=true;
        self.display_settings.override_until=None;self.sync_display_schedule();self.save_display();self.persist();
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    pub fn wall_secs(&self) -> i64 {
        self.utc_secs() + i64::from(self.state.utc_offset_min) * 60
    }

    fn utc_secs(&self) -> i64 {
        self.power.as_ref().map_or_else(system_secs, |p| p.now())
    }

    pub fn picker(&self) -> Option<&ClockPicker> {
        match &self.phase {
            Phase::SetClock { picker, .. } => Some(picker),
            _ => None,
        }
    }

    pub fn quick_menu(&self) -> Option<QuickRow> {
        match self.phase {
            Phase::QuickMenu { row } => Some(row),
            _ => None,
        }
    }

    pub fn in_game_menu(&self) -> Option<QuickRow> {
        self.in_game_menu
    }

    pub fn in_game_hidden(&self) -> Vec<QuickRow> {
        let no_bezel = self.playing_platform() == Platform::Gba && !self.framed_panel() && !self.on_tv;
        let mut hidden = vec![QuickRow::CartStudio];
        if self.hidden_rows().contains(&QuickRow::WallpaperTint){hidden.push(QuickRow::WallpaperTint);}
        if self.link_active() { hidden.push(QuickRow::FrameBlending); }
        if !self.palette_live {
            hidden.push(QuickRow::Palette);
        }
        if no_bezel {
            hidden.push(QuickRow::Bezel);
        }
        if self.single_cart() {
            hidden.push(QuickRow::ExitGame);
        }
        if !self.network.as_ref().is_some_and(|m|m.achievements_enabled()) {hidden.push(QuickRow::PlayAchievements);}
        if self.playing_platform() != Platform::Gba {
            hidden.extend([QuickRow::GameL, QuickRow::GameR]);
        }
        if !self.left_stick {
            hidden.push(QuickRow::LeftStick);
        }
        if !tilt_row_shown() {
            hidden.push(QuickRow::Tilt);
        }
        if !self.state.turbo {
            hidden.extend([QuickRow::GameTurboA, QuickRow::GameTurboB]);
        }
        if !self.has_states || self.link_active() {
            hidden.push(QuickRow::States);
        }
        if !self.has_shots || self.link_active() {
            hidden.push(QuickRow::Screenshots);
        }
        let offer = match self.undo_available(self.now()) {
            true => self.pending.as_ref().map(|(what, _)| what),
            false => None,
        };
        if !matches!(offer, Some(PendingUndo::Save { .. })) {
            hidden.push(QuickRow::UndoSave);
        }
        if !matches!(offer, Some(PendingUndo::Load { .. })) || !self.may_load_state() {
            hidden.push(QuickRow::UndoLoad);
        }
        hidden
    }

    fn refresh_albums(&mut self) {
        self.has_states = !self.entries().is_empty();
        let removing = self.shot_writer.removing();
        self.has_shots = self.shot_dir().is_some_and(|s| s.any(&removing));
    }

    fn list_shots_later(&mut self) {
        let (Some(dir), (tx, rx)) = (self.shot_dir(), std::sync::mpsc::channel()) else {
            return;
        };
        let removing = self.shot_writer.removing();
        let spawned = std::thread::Builder::new()
            .name("advance-shot-list".into())
            .spawn(move || {
                let at = std::time::Instant::now();
                let mut shots = dir.list().unwrap_or_default();
                shots.retain(|e| !removing.contains(&e.path));
                eprintln!(
                    "advance: shots: listed {} in {} ms",
                    shots.len(),
                    at.elapsed().as_millis()
                );
                let _ = tx.send(shots);
            });
        match spawned {
            Ok(_) => self.shot_listing = Some(rx),
            Err(e) => eprintln!("advance: shots: no list thread: {e}"),
        }
    }

    fn take_shot_list(&mut self) {
        let Some(rx) = &self.shot_listing else {
            return;
        };
        let shots = match rx.try_recv() {
            Ok(shots) => shots,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Vec::new(),
        };
        self.shot_listing = None;
        let Some(v) = &mut self.shot_viewer else {
            return;
        };
        if shots.is_empty() {
            self.has_shots = false;
            return self.close_polaroids();
        }
        v.fill(shots);
        self.push_hint_faces();
    }

    fn shot_dir(&self) -> Option<ShotDir> {
        let (Some(root), Some(cart)) = (&self.root, self.seated()) else {
            return None;
        };
        Some(ShotDir::new(root, self.platform, cart))
    }

    pub fn gb_colors_label(&self) -> &'static str {
        self.state.gb_colors().label()
    }

    pub fn set_quick_palette_faces(&mut self, dim: (TexId, u32, u32), lit: (TexId, u32, u32)) {
        self.quick_palette_faces = Some([dim, lit]);
    }

    fn playing_row(&self, row: QuickRow) -> QuickRow {
        match (row, self.playing_platform()) {
            (QuickRow::Shader, Platform::Gba) => QuickRow::GbaShader,
            (QuickRow::Shader, Platform::Gb) => QuickRow::GbShader,
            (QuickRow::Shader, Platform::Gbc) => QuickRow::GbcShader,
            (QuickRow::ColourCorrection, Platform::Gba) => QuickRow::GbaColourCorrection,
            (QuickRow::ColourCorrection, Platform::Gb) => QuickRow::GbColourCorrection,
            (QuickRow::ColourCorrection, Platform::Gbc) => QuickRow::GbcColourCorrection,
            (QuickRow::Bezel, Platform::Gba) => QuickRow::GbaBezel,
            (QuickRow::Bezel, Platform::Gb) => QuickRow::GbBezel,
            (QuickRow::Bezel, Platform::Gbc) => QuickRow::GbcBezel,
            (QuickRow::PlayBrightness, _) => QuickRow::Brightness,
            (QuickRow::PlayBlueLight, _) => QuickRow::BlueLight,
            (row, _) => row,
        }
    }

    pub fn quick_value(&self, row: QuickRow) -> Option<QuickValue> {
        match row {
            QuickRow::Scaling => Some(match self.video_mode { VideoMode::Actual=>QuickValue::Actual, VideoMode::Stretch=>QuickValue::Stretch, VideoMode::Fit=>QuickValue::Fit, VideoMode::Integer=>QuickValue::Integer }),
            QuickRow::FrameBlending => Some(if self.frame_blending() { QuickValue::Mix } else { QuickValue::Off }),
            QuickRow::Power | QuickRow::SleepNow | QuickRow::ShutDown => None,
            QuickRow::LidClose => Some(
                [
                    QuickValue::LightSleep,
                    QuickValue::DeepSleep,
                    QuickValue::PowerOff,
                ][self.power_settings.lid_close as usize],
            ),
            QuickRow::SleepTimeout => Some(
                [
                    QuickValue::Minutes3,
                    QuickValue::Minutes15,
                    QuickValue::Minutes30,
                    QuickValue::Never,
                    QuickValue::Minutes1,
                    QuickValue::Minutes5,
                    QuickValue::Minutes10,
                ][self.power_settings.sleep_timeout as usize],
            ),
            QuickRow::Shader
            | QuickRow::ColourCorrection
            | QuickRow::PlayBrightness
            | QuickRow::PlayBlueLight => self.quick_value(self.playing_row(row)),
            QuickRow::AutomaticTime=>Some(if self.network.as_ref().is_some_and(|m|m.automatic_time_enabled()){QuickValue::On}else{QuickValue::Off}),
            QuickRow::ClockFormat => Some(if self.state.clock_12h {QuickValue::Hour12}else{QuickValue::Hour24}),
            // no value, and greyed out, until a controller is connected
            QuickRow::PadLayout => self.controllers.then_some(if self.pad_faces_by_position {QuickValue::Nintendo}else{QuickValue::Xbox}),
            QuickRow::CarouselMotion => Some(if self.state.carousel_wheel {QuickValue::Wheel}else{QuickValue::Classic}),
            QuickRow::Brightness => Some(QuickValue::level(self.state.brightness)),
            QuickRow::BlueLight => Some(QuickValue::temperature(self.state.blue_light)),
            QuickRow::ScreenGeneral => None,

            QuickRow::FastForward => QuickValue::speed(self.state.ff_speed),
            QuickRow::FastForwardSound => Some(QuickValue::flag(self.state.ff_sound)),
            QuickRow::GbaColourCorrection => {
                Some(QuickValue::flag(self.state.colour_correction_gba))
            }
            QuickRow::GbColourCorrection => Some(QuickValue::flag(self.state.colour_correction_gb)),
            QuickRow::GbcColourCorrection => {
                Some(QuickValue::flag(self.state.colour_correction_gbc))
            }
            QuickRow::GbaShader => Some(shader_value(self.state.shader_gba)),
            QuickRow::GbShader => Some(shader_value(self.state.shader_gb)),
            QuickRow::GbcShader => Some(shader_value(self.state.shader_gbc)),
            QuickRow::Rumble => Some(QuickValue::flag(self.state.rumble)),
            QuickRow::Tilt => Some(tilt_value()),
            QuickRow::LeftStick => Some(QuickValue::flag(self.state.left_stick_dpad)),
            QuickRow::AutoLoad => Some(QuickValue::flag(self.state.auto_load)),
            QuickRow::EjectSave => Some(QuickValue::flag(self.state.eject_save)),
            QuickRow::Turbo => Some(QuickValue::flag(self.state.turbo)),
            QuickRow::Rewind => Some(QuickValue::flag(self.state.rewind)),
            QuickRow::Recents => Some(if self.state.show_recents {
                QuickValue::Show
            } else {
                QuickValue::Hide
            }),
            QuickRow::BootAnimation => Some(QuickValue::flag(self.state.boot_animation)),
            QuickRow::CarouselSounds => Some(QuickValue::flag(self.state.carousel_sounds)),
            QuickRow::FavoriteSort => Some(match self.state.favorite_sort {
                FavoriteSort::Alphabetical => QuickValue::Alphabetical,
                FavoriteSort::MostUsed => QuickValue::MostUsed,
                FavoriteSort::RecentlyUsed => QuickValue::RecentlyUsed,
            }),
            QuickRow::ShowTitles => Some(if !self.state.show_titles {
                QuickValue::Off
            } else if self.state.clean_titles {
                QuickValue::Clean
            } else {
                QuickValue::Filename
            }),
            QuickRow::WallpaperTint => Some(match self.state.wallpaper_tint {
                WallpaperTint::Off => QuickValue::Off,
                WallpaperTint::Low => QuickValue::Low,
                WallpaperTint::Medium => QuickValue::Medium,
                WallpaperTint::High => QuickValue::High,
            }),
            QuickRow::ShellColour => Some(match self.shell_colour() {
                slot_store::ShellColour::Theme => QuickValue::MatchTheme,
                slot_store::ShellColour::Graphite => QuickValue::Graphite,
                slot_store::ShellColour::Platinum => QuickValue::Platinum,
                slot_store::ShellColour::PearlBlue => QuickValue::PearlBlue,
                slot_store::ShellColour::PearlPink => QuickValue::PearlPink,
            }),
            QuickRow::Theme => Some(if self.light() {
                QuickValue::Light
            } else {
                QuickValue::Dark
            }),
            QuickRow::Bluetooth
            | QuickRow::Radio
            | QuickRow::ButtonTest
            | QuickRow::Kids
            | QuickRow::DateTime
            | QuickRow::About
            | QuickRow::Wifi | QuickRow::CartStudio
            | QuickRow::Achievements | QuickRow::PlayAchievements
            | QuickRow::SecurityPin | QuickRow::Updates | QuickRow::TimeZone
            | QuickRow::DisplaySchedule
            | QuickRow::GameDetails
            | QuickRow::PlayDetails
            | QuickRow::Reference
            | QuickRow::PlayReference
            | QuickRow::Screen
            | QuickRow::Game
            | QuickRow::Wallpaper
            | QuickRow::Resume
            | QuickRow::UndoSave
            | QuickRow::UndoLoad
            | QuickRow::States
            | QuickRow::Screenshots
            | QuickRow::Settings
            | QuickRow::ExitGame
            | QuickRow::PlayScreen
            | QuickRow::PlayGameplay
            | QuickRow::PlaySound
            | QuickRow::Palette
            | QuickRow::GbPalette
            | QuickRow::ScreenGba
            | QuickRow::ScreenGbc
            | QuickRow::ScreenGb
            | QuickRow::GbBezel
            | QuickRow::GbcBezel
            | QuickRow::GbaBezel
            | QuickRow::Bezel
            | QuickRow::General
            | QuickRow::ShelfPrev
            | QuickRow::ShelfNext
            | QuickRow::ShelfFavorite
            | QuickRow::PlayControls
            | QuickRow::Shortcuts
            | QuickRow::GameUp
            | QuickRow::GameDown
            | QuickRow::GameLeft
            | QuickRow::GameRight
            | QuickRow::GameA
            | QuickRow::GameB
            | QuickRow::GameSelect
            | QuickRow::GameStart
            | QuickRow::GameL
            | QuickRow::GameR
            | QuickRow::GameTurboA
            | QuickRow::GameTurboB
            | QuickRow::ScSave
            | QuickRow::ScLoad
            | QuickRow::ScScreenshot
            | QuickRow::ScBrightUp
            | QuickRow::ScBrightDown
            | QuickRow::ScBlueDown
            | QuickRow::ScBlueUp
            | QuickRow::ScColour
            | QuickRow::ScPaletteBack
            | QuickRow::ScPaletteNext
            | QuickRow::ScShaderNext
            | QuickRow::ScShaderBack
            | QuickRow::ScFastForward
            | QuickRow::ScFastForwardToggle
            | QuickRow::ScRewind
            | QuickRow::ScNight
            | QuickRow::Controls
            | QuickRow::ControlsShelf
            | QuickRow::ControlsInGame => None,
        }
    }

    pub fn set_quick_menu_faces(&mut self, faces: QuickMenuFaces) {
        self.quick_menu_faces = Some(faces);
    }

    pub fn set_quick_clock_faces(&mut self, dim: (TexId, u32, u32), lit: (TexId, u32, u32)) {
        self.quick_clock_faces = Some([dim, lit]);
    }

    pub fn set_quick_wallpaper_faces(&mut self, dim: (TexId, u32, u32), lit: (TexId, u32, u32)) {
        self.quick_wallpaper_faces = Some([dim, lit]);
    }

    pub fn set_quick_bezel_faces(
        &mut self,
        platform: Platform,
        dim: (TexId, u32, u32),
        lit: (TexId, u32, u32),
    ) {
        self.quick_bezel_faces[bezel_slot(platform)] = Some([dim, lit]);
    }

    pub fn bezel_files(&self, platform: Platform) -> Vec<String> {
        // on a TV the Bezel setting chooses the TV's own, kept apart from the handheld's
        if self.on_tv {
            return self.root().map(|root| crate::bezel::tv_list(root, platform)).unwrap_or_default();
        }
        match platform == Platform::Gba && !self.framed_panel() {
            true => Vec::new(),
            false => self
                .root()
                .map(|root| crate::bezel::list(root, platform))
                .unwrap_or_default(),
        }
    }

    fn bezel_choices(&self, platform: Platform) -> Vec<BezelPick> {
        let mut choices = vec![BezelPick::None];
        if platform != Platform::Gba {
            choices.push(BezelPick::Default);
        }
        if self.framed_panel() {
            choices.push(BezelPick::Ags102);
        }
        choices.extend(self.bezel_files(platform).into_iter().map(BezelPick::File));
        choices
    }

    fn bezel_pick(&mut self, platform: Platform) -> &mut BezelPick {
        match (self.on_tv, platform) {
            (true, Platform::Gba) => &mut self.state.tv_bezel_gba,
            (true, Platform::Gb) => &mut self.state.tv_bezel_gb,
            (true, Platform::Gbc) => &mut self.state.tv_bezel_gbc,
            (false, Platform::Gba) => &mut self.state.bezel_gba,
            (false, Platform::Gb) => &mut self.state.bezel_gb,
            (false, Platform::Gbc) => &mut self.state.bezel_gbc,
        }
    }

    pub fn resolved_bezel(&self, platform: Platform) -> BezelPick {
        let pick = match (self.on_tv, platform) {
            (true, Platform::Gba) => &self.state.tv_bezel_gba,
            (true, Platform::Gb) => &self.state.tv_bezel_gb,
            (true, Platform::Gbc) => &self.state.tv_bezel_gbc,
            (false, Platform::Gba) => &self.state.bezel_gba,
            (false, Platform::Gb) => &self.state.bezel_gb,
            (false, Platform::Gbc) => &self.state.bezel_gbc,
        };
        match self.bezel_choices(platform).contains(pick) {
            true => pick.clone(),
            false => BezelPick::None,
        }
    }

    fn cycle_bezel(&mut self, platform: Platform, right: bool) {
        let choices = self.bezel_choices(platform);
        let key = self.resolved_bezel(platform).key();
        let at = choices.iter().position(|c| c.key() == key).unwrap_or(0);
        let n = choices.len();
        *self.bezel_pick(platform) = choices[if right {
            (at + 1) % n
        } else {
            (at + n - 1) % n
        }]
        .clone();
    }

    pub fn sp_frame(&self) -> bool {
        !matches!(self.video_mode, VideoMode::Fit | VideoMode::Integer) && self.resolved_bezel(self.playing_platform()) == BezelPick::Ags102
    }

    pub fn set_game_bezel(&mut self, tex: Option<TexId>) {
        self.game_bezel = tex;
    }

    /// On a TV, the file in `Bezels/TV/<system>/` chosen for the game playing.
    pub fn tv_bezel(&self) -> Option<String> {
        if !self.on_tv {
            return None;
        }
        match self.resolved_bezel(self.playing_platform()) {
            BezelPick::File(name) => Some(name),
            _ => None,
        }
    }

    /// Where the game's picture is on the canvas while a TV bezel shows around it: the bezel
    /// covers the rest of the TV, never the picture. `None` while no TV bezel shows: in menus,
    /// with none chosen, or with the game stretched across the whole TV.
    pub fn tv_picture(&self) -> Option<[f32; 4]> {
        if self.tv_bezel().is_none()
            || !matches!(self.phase, Phase::Playing { .. })
            || !self.shows_game()
            || self.tv_fills_screen()
        {
            return None;
        }
        if let Some(rect) = self.game_destination() {
            return Some(rect);
        }
        // Actual: a Game Boy picture sits in the middle of a GBA-sized screen
        let (w, h) = self.playing_platform().picture();
        let (sx, sy) = (
            OUT_W as f32 / slot_gfx::SRC_W as f32,
            OUT_H as f32 / slot_gfx::SRC_H as f32,
        );
        Some([
            slot_gfx::SRC_W.saturating_sub(w) as f32 / 2.0 * sx,
            slot_gfx::SRC_H.saturating_sub(h) as f32 / 2.0 * sy,
            w.min(slot_gfx::SRC_W) as f32 * sx,
            h.min(slot_gfx::SRC_H) as f32 * sy,
        ])
    }

    pub fn shown_game_bezel(&self) -> Option<TexId> {
        if self.video_mode != VideoMode::Actual {
            return None;
        }
        self.game_bezel
    }

    pub fn wallpaper_files(&self) -> Vec<String> {
        self.root().map(crate::wallpaper::list).unwrap_or_default()
    }

    pub fn boot_animation_enabled(&self) -> bool {
        self.state.boot_animation
    }

    pub fn wallpaper(&self) -> WallpaperPick {
        self.state.wallpaper.clone()
    }

    pub fn resolved_wallpaper(&self) -> WallpaperPick {
        match &self.state.wallpaper {
            WallpaperPick::Blur => WallpaperPick::Default,
            WallpaperPick::File(name) if !self.wallpaper_files().iter().any(|n| n == name) => {
                WallpaperPick::Default
            }
            other => other.clone(),
        }
    }

    pub fn shown_wallpaper(&mut self) -> Option<String> {
        match self.resolved_wallpaper() {
            WallpaperPick::File(name) => Some(name),
            WallpaperPick::Random => self.random_wallpaper(),
            _ => None,
        }
    }

    fn random_wallpaper(&mut self) -> Option<String> {
        if self.random_wallpaper.is_none() {
            let seed = self.wall_secs().unsigned_abs();
            let pick = self
                .root()
                .and_then(|root| crate::wallpaper::pick(root, seed))
                .and_then(|path| Some(path.file_name()?.to_str()?.to_owned()));
            self.random_wallpaper = Some(pick);
        }
        self.random_wallpaper.clone().flatten()
    }

    fn cycle_wallpaper(&mut self, right: bool) {
        let mut choices = vec![
            WallpaperPick::None,
            WallpaperPick::Random,
            WallpaperPick::Default,
            WallpaperPick::Static,
        ];
        choices.extend(self.wallpaper_files().into_iter().map(WallpaperPick::File));
        let key = self.resolved_wallpaper().key();
        let at = choices.iter().position(|c| c.key() == key).unwrap_or(2);
        let n = choices.len();
        let next = if right {
            (at + 1) % n
        } else {
            (at + n - 1) % n
        };
        self.state.wallpaper = choices[next].clone();
    }

    fn grounds(&self) -> [Option<(TexId, u32)>; 3] {
        let ground = self.ground.map(|t| (t, OUT_W));
        let blur = self.blur.map(|t| (t, OUT_W)).or(ground);
        let own = self
            .wallpaper
            .map(|t| (t, self.wallpaper_size().0))
            .or(ground);
        [ground, blur, own]
    }

    fn menu_ground(&self) -> Option<(TexId, u32)> {
        let [_, blur, own] = self.grounds();
        match &self.state.wallpaper {
            WallpaperPick::None => None,
            WallpaperPick::Default | WallpaperPick::Static | WallpaperPick::Blur => blur,
            WallpaperPick::Random if !self.random_drawn() => blur,
            WallpaperPick::File(_) | WallpaperPick::Random => own,
        }
    }

    fn draw_background(&self, out: &mut Vec<Draw>) {
        let [ground, blur, own] = self.grounds();
        let face = match &self.state.wallpaper {
            WallpaperPick::None => None,
            WallpaperPick::Default | WallpaperPick::Static => ground,
            WallpaperPick::Random if !self.random_drawn() => ground,
            WallpaperPick::Blur => blur,
            WallpaperPick::File(_) | WallpaperPick::Random => own,
        };
        // This method is called only when a background is needed. Keep the
        // flowing wallpaper behind the fading game during insertion/ejection;
        // switching from a static image after the overlay ends causes a pop.
        if face.is_some() && matches!(self.state.wallpaper, WallpaperPick::Default) {
            out.push(Draw::Lava {
                w: self.canvas().w,
                h: self.canvas().h,
                phase: slot_gfx::lava_phase(self.now()),
            });
        } else {
            draw_ground(self.canvas(), face, out);
        }
        if face.is_none() && self.light() {
            out.push(Draw::Rect{x:0.0,y:0.0,w:self.canvas().w,h:self.canvas().h,colour:slot_gfx::ui_palette::BACKDROP});
        }
        let alpha = tint_alpha(self.state.wallpaper_tint);
        if alpha > 0.0 && self.own_wallpaper_shown() {
            out.push(Draw::Rect {
                x: 0.0,
                y: 0.0,
                w: self.canvas().w,
                h: OUT_H as f32,
                colour: if self.light() {let mut c=slot_gfx::ui_palette::BACKDROP;c[3]=alpha;c}else{[0.0,0.0,0.0,alpha]},
            });
        }
    }

    fn own_wallpaper_shown(&self) -> bool {
        match self.state.wallpaper {
            WallpaperPick::File(_) => self.wallpaper.is_some(),
            WallpaperPick::Random => self.random_drawn() && self.wallpaper.is_some(),
            _ => false,
        }
    }

    pub fn bluetooth_state(&mut self, address: Option<String>, connected: bool) {
        let active = address.is_some() && connected;
        let changed = self.bluetooth_connected != active || self.bluetooth_route != address;
        let lost = self.bluetooth_connected && !active;
        let previous_address = self.bluetooth_route.clone();
        self.bluetooth_route = address.clone();
        if changed {self.vol_before.clear();}
        if lost && address.is_some() && address == previous_address {
            // The monitor reports a lost connection with its old address. A
            // cleared route is an explicit output choice: restore that output's
            // own saved level/mute, without overwriting it with the fallback.
            self.pause_after_disconnect();
            self.apply_disconnect_volume(self.headphones);
            if let (Some(root), Some(address)) = (self.root.clone(), previous_address) {
                crate::bluetooth::fallback_to_local(root, address);
            }
        }
        self.bluetooth_connected = active;
        if active && changed {
            if self.state.volume_bt.is_none() {
                // Keep the first connection at the user's existing volume.
                self.state.volume_bt = Some(self.state.volume);
                self.state.muted_bt = self.state.muted;
            }
            self.vol_before.clear();
            self.persist_soon();
        }
        self.hud.set_headphones(self.headphones);
        self.hud.set_bluetooth(self.bluetooth_connected);
        if let Some(menu) = &mut self.bluetooth {
            menu.wired = self.headphones;
            menu.observe_output(address.as_deref(), connected);
        }
        if changed && (active || lost) {
            let now = self.now();
            self.hud
                .show(HudKind::Volume, self.feedback_volume(), self.muted(), now);
            self.hud.toast(
                if active {
                    Toast::BluetoothConnected
                } else if lost && self.disconnect_volume == 0 {
                    Toast::BluetoothDisconnectedSilent
                } else {
                    Toast::BluetoothDisconnected
                },
                now,
            );
        }
    }

    pub fn usb_audio_active(&self) -> bool {
        self.usb_active
    }

    pub fn usb_state(&mut self, active: bool, unplugged: bool) {
        if self.usb_active == active {
            // A restarted application may inherit a stale runtime USB route.
            if unplugged && self.output_volume() != self.disconnect_volume {
                self.apply_disconnect_volume(self.headphones);
            }
            return;
        }
        if !active && unplugged { self.pause_after_disconnect(); }
        self.usb_active = active;
        self.hud.set_usb(active);
        self.vol_before.clear();
        if !active && unplugged && !self.bluetooth_connected {
            self.apply_disconnect_volume(self.headphones);
        }
        let now = self.now();
        self.hud
            .show(HudKind::Volume, self.feedback_volume(), self.muted(), now);
        if active || unplugged {
            self.hud.toast(
                if active {
                    Toast::UsbConnected
                } else if unplugged && !self.bluetooth_connected && self.disconnect_volume == 0 {
                    Toast::UsbDisconnectedSilent
                } else {
                    Toast::UsbDisconnected
                },
                now,
            );
        }
    }

    fn pause_after_disconnect(&mut self) {
        if self.pause_on_disconnect && matches!(self.phase, Phase::Playing { .. })
            && self.game_ready && !self.link_active() && !self.shutting_down()
            && self.in_game_menu.is_none() && self.game_menu.is_none() && self.kid_menu.is_none()
        {
            self.apply(Action::QuickMenu);
        }
    }

    fn apply_disconnect_volume(&mut self, wired: bool) {
        let value = self.disconnect_volume;
        if wired {
            self.state.volume_hp = value;
            self.state.muted_hp = value == 0;
        } else {
            self.state.volume = value;
            self.state.muted = value == 0;
        }
        self.vol_before.clear();
        self.persist_soon();
    }

    fn local_headphones(&self) -> bool {
        self.headphones && !self.bluetooth_connected && !self.usb_active
    }

    pub fn wired_audio_active(&self) -> bool {
        self.local_headphones()
    }

    pub fn bluetooth_active(&self) -> bool {
        self.bluetooth_connected
    }

    pub fn hidden_rows(&self) -> Vec<QuickRow> {
        let own = matches!(
            self.state.wallpaper,
            WallpaperPick::File(_) | WallpaperPick::Random
        );
        let mut hidden = vec![];
        if self.kids.active || self.shelf().carts.is_empty() {hidden.push(QuickRow::CartStudio);}
        if !own {
            hidden.push(QuickRow::WallpaperTint);
        }
        // a GBA game fills the handheld's 3:2 screen: a frame shows only on 4:3, or on a TV
        if !self.framed_panel() && !self.on_tv {
            hidden.push(QuickRow::GbaBezel);
        }
        if !self.left_stick {
            hidden.push(QuickRow::LeftStick);
        }
        if !tilt_row_shown() {
            hidden.push(QuickRow::Tilt);
        }
        if !self.state.turbo {
            hidden.extend([QuickRow::GameTurboA, QuickRow::GameTurboB]);
        }
        hidden
    }

    fn random_drawn(&self) -> bool {
        matches!(self.random_wallpaper, Some(Some(_)))
    }


    pub fn set_kid_meter_face(&mut self,face:(TexId,u32,u32)){self.kid_meter_face=Some(face);}
    pub fn kid_meter_presence(&self)->f32 {self.kid_meter_motion.value()}
    pub fn kid_meter_visible(&self)->bool {self.kid_meter_presence()>0.001}
    pub fn set_custom_chrome(&mut self,tex:TexId,title:Vec<Draw>,hints:Vec<Draw>){if let Some(p)=self.custom_chrome.iter_mut().find(|p|p.0==tex){*p=(tex,title,hints);}else{self.custom_chrome.push((tex,title,hints));}}
    pub fn about_reveal(&self) -> f32 { self.about_motion.value() }
    pub fn set_about_body_face(&mut self, face: TexId) { self.about_body_face = Some(face); }
    pub fn about_heading_needed(&self)->bool {self.about_heading.is_none()}
    pub fn set_about_heading(&mut self,face:(TexId,u32,u32)){self.about_heading=Some(face);}
    pub fn set_sticker_face(&mut self, face: TexId) {
        self.sticker_face = Some(face);
    }

    pub fn set_clock_faces(&mut self, line: TexId, hint: TexId) {
        self.clock_faces = Some((line, hint));
    }

    pub fn set_clock_back_face(&mut self, back: (TexId, u32)) {
        self.clock_back = Some(back);
    }

    pub fn set_star_face(&mut self, face: TexId, w: u32, h: u32) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_star(face, w, h);
        }
    }

    fn mark_stars(&mut self) {
        let state = &self.state;
        for (_, shelf) in &mut self.shelves {
            shelf.mark_starred(|c| state.is_favorite(c.platform, &c.stem));
        }
    }

    pub fn set_cart_shadow(&mut self, face: TexId) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_shadow(face);
        }
    }

    pub fn set_gb_cart_shadows(&mut self, notched: TexId, rounded: TexId) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_gb_shadow(GbShell::Notched, notched);
            shelf.set_gb_shadow(GbShell::Rounded, rounded);
        }
    }

    pub fn set_cart_backing(&mut self, face: TexId) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_backing(face);
        }
    }

    pub fn set_gb_cart_backings(&mut self, notched: TexId, rounded: TexId) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_gb_backing(GbShell::Notched, notched);
            shelf.set_gb_backing(GbShell::Rounded, rounded);
        }
    }

    pub fn set_ground(&mut self, face: TexId) {
        self.ground = Some(face);
    }

    pub fn set_blur(&mut self, face: TexId) {
        self.blur = Some(face);
    }

    pub fn set_wallpaper(&mut self, face: TexId) {
        self.wallpaper = Some(face);
    }

    pub fn set_bolt_face(&mut self, bolt: TexId) {
        self.bolt = Some(bolt);
    }

    pub fn set_hud_bolt_face(&mut self, bolt: TexId) {
        self.hud_bolt = Some(bolt);
    }

    pub fn compose_boot_intro(&self,motion:&crate::boot_motion::BootMotion,ms:u64,out:&mut Vec<Draw>) {
        motion.compose(ms,self.canvas(),self.slot_faces,out);
    }

    pub fn set_slot_faces(&mut self, back: TexId, front: TexId) {
        self.slot_faces = Some((back, front));
    }

    pub fn set_shelf_platform_face(&mut self, face: TexId, w: u32) {
        self.shelf_platform = slot_ui::Printed::new(face, w);
    }

    pub fn set_shelf_name_face(&mut self,face:TexId,w:u32,h:u32) {
        self.set_shelf_platform_face(face,w);self.shelf_platform_h=h;
    }

    pub fn clear_shelf_platform(&mut self) {
        self.shelf_platform = slot_ui::Printed::default();
    }

    pub fn slot_text(&self) -> Option<String> {
        match self.slot_letter {
            Some(letter) => Some(letter.to_string()),
            None => self.shelf_platform_name().map(str::to_string),
        }
    }

    pub fn title_text(&self) -> Option<String> {
        if !self.state.show_titles {
            return None;
        }
        let shelf = self.shelf();
        shelf.carts.get(shelf.index).map(|cart| {
            if self.state.clean_titles { slot_ui::label_text(cart) } else { cart.stem.clone() }
        })
    }

    pub fn set_shelf_title_face(&mut self, face: TexId, w: u32) {
        self.shelf_title = slot_ui::Printed::new(face, w);
    }

    pub fn clear_shelf_title(&mut self) {
        self.shelf_title = slot_ui::Printed::default();
    }

    fn title_alpha(&self) -> f32 {
        if !self.state.show_titles || (self.name_pending && self.slot_text().is_some()) {
            return 0.0;
        }
        let named = self.shelf_named.map(|at| self.now().saturating_sub(at));
        if named.is_some_and(|t| t < SLOT_NAME_IN_MS + SLOT_NAME_HOLD_MS) {
            return 0.0;
        }
        1.0 - self.slot_name_alpha() / SLOT_NAME_ALPHA
    }

    pub fn shelf_platform_name(&self) -> Option<&'static str> {
        self.next_shelf(1)?;
        Some(self.shelves[self.shelf_at].0.name())
    }

    pub fn set_battery_percent_face(&mut self, face: TexId, w: u32) {
        self.battery_percent = slot_ui::Printed::new(face, w);
    }

    pub fn set_shelf_clock_face(&mut self, face: TexId, w: u32) {
        self.shelf_clock = slot_ui::Printed::new(face, w);
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    pub fn carts(&self) -> impl Iterator<Item = &Cart> {
        self.shelves
            .iter()
            .filter(|(r, _)| r.platform().is_some())
            .flat_map(|(_, shelf)| shelf.carts.iter())
    }

    pub fn seated_cart(&self) -> Option<&Cart> {
        let stem = match &self.phase {
            Phase::Inserting { cart, .. }
            | Phase::Playing { cart }
            | Phase::Ejecting { cart, .. }
            | Phase::Polaroids { cart } => cart,
            Phase::Doze { cart: Some(cart) } => cart,
            _ => self.settings_return_game.as_ref()?,
        };
        self.shelf().carts.iter().find(|c| c.stem == *stem)
    }

    pub fn single_cart(&self) -> bool {
        self.carts().count() == 1
    }

    pub fn set_faces(&mut self, faces: Vec<TexId>) {
        let mut faces = faces.into_iter();
        for (_, shelf) in &mut self.shelves {
            let n = shelf.carts.len();
            shelf.set_faces(faces.by_ref().take(n).collect());
        }
    }

    pub fn face_wants(&self) -> Vec<FaceWant> {
        let here = self.shelf();
        let screen = here.on_screen();
        let mut wants: Vec<(usize, usize)> = screen.iter().map(|i| (self.shelf_at, *i)).collect();
        for at in self.neighbour_shelves() {
            wants.extend(self.shelves[at].1.on_screen().into_iter().map(|i| (at, i)));
        }
        wants.extend(
            here.around(FACE_AHEAD)
                .into_iter()
                .filter(|i| !screen.contains(i))
                .map(|i| (self.shelf_at, i)),
        );
        wants
            .into_iter()
            .filter(|(at, i)| self.shelves[*at].1.face(*i).is_none())
            .map(|(shelf, index)| FaceWant {
                shelf,
                index,
                on_screen: shelf == self.shelf_at && screen.contains(&index),
            })
            .collect()
    }

    pub fn face_cart(&self, shelf: usize, index: usize) -> Option<&Cart> {
        self.shelves.get(shelf)?.1.carts.get(index)
    }

    pub fn set_cart_face(&mut self, shelf: usize, index: usize, tex: TexId) -> Option<TexId> {
        self.shelves.get_mut(shelf)?.1.set_face(index, tex)
    }

    pub fn set_cart_interior(&mut self, shelf: usize, index: usize, tex: TexId) -> Option<TexId> {
        self.shelves.get_mut(shelf)?.1.set_interior(index, tex)
    }

    pub fn shed_faces(&mut self) -> Vec<TexId> {
        let neighbours = self.neighbour_shelves();
        let mut shed = std::mem::take(&mut self.orphaned);
        for (at, (_, shelf)) in self.shelves.iter_mut().enumerate() {
            let keep = if at == self.shelf_at {
                shelf.around(FACE_KEEP)
            } else if neighbours.contains(&at) {
                shelf.on_screen()
            } else {
                Vec::new()
            };
            for i in 0..shelf.carts.len() {
                if !keep.contains(&i) {
                    shed.extend(shelf.take_face(i));
                    shed.extend(shelf.take_interior(i));
                }
            }
        }
        shed
    }

    fn neighbour_shelves(&self) -> Vec<usize> {
        let mut out = Vec::new();
        for by in [1, -1] {
            if let Some(at) = self.next_shelf(by) {
                if !out.contains(&at) {
                    out.push(at);
                }
            }
        }
        out
    }

    pub fn set_snapshot(&mut self, snapshot: Box<dyn Snapshot>) {
        self.snapshot = Some(snapshot);
    }

    pub fn set_core(&mut self, core: Core) {
        self.core = core;
    }

    pub fn set_platform(&mut self, platform: Platform) {
        self.platform = platform;
    }

    pub fn set_named_core(&mut self, named: bool) {
        self.named_core = named;
    }

    pub fn set_video_mode(&mut self, mode: VideoMode) {
        self.video_mode = mode;
    }

    pub fn game_destination(&self) -> Option<[f32;4]> {
        self.video_mode.destination(self.playing_platform(), if self.panel.0==0 || self.panel.1==0 {(OUT_W,OUT_H)} else {self.panel})
    }
    pub fn source_rect(&self) -> [f32; 4] {
        video_mode::source_rect(self.platform, self.video_mode)
    }

    fn slot_owns_the_shoulders(&self) -> bool {
        matches!(self.phase, Phase::Playing { .. }) && self.platform != Platform::Gba
    }

    pub fn taken_buttons(&self) -> Vec<Btn> {
        if !self.slot_owns_the_shoulders() {
            return Vec::new();
        }
        [Btn::L1, Btn::R1]
            .into_iter()
            .filter(|b| !self.bound_to_game(*b))
            .collect()
    }

    fn bound_to_game(&self, b: Btn) -> bool {
        GameButton::of(self.platform).iter().any(|g| {
            self.controls
                .game(*g)
                .is_some_and(|x| x.modifier.is_none() && crate::input::device_btn(x.button) == b)
        })
    }

    pub fn controls(&self) -> Controls {
        self.controls
    }

    pub fn shortcuts(&self) -> ShortcutKeys {
        self.shortcuts
    }

    pub fn set_plugged_face(&mut self, tex: TexId) {
        self.plugged_face = Some(tex);
    }

    pub fn capturing(&self) -> bool {
        self.capture.is_some()
    }

    pub fn capture_row(&self) -> Option<QuickRow> {
        self.capture.map(|c| c.row)
    }

    fn start_capture(&mut self, row: QuickRow) {
        self.capture = Some(BindCapture {
            row,
            menu: false,
            first: None,
        });
    }

    pub fn capture_input(&mut self, ev: RawEvent) {
        let Some(mut c) = self.capture else {
            return;
        };
        let pairs = c.row.game_button().is_none();
        match ev {
            RawEvent::Down(Btn::Menu) if c.first.is_none() => c.menu = true,
            RawEvent::Up(Btn::Menu) => c.menu = false,
            RawEvent::Down(b) => {
                if let Some(button) = crate::input::btn_device(b) {
                    let binding = match (c.menu, c.first) {
                        (true, _) => Binding::with(Modifier::Menu, button),
                        (false, Some(first)) => Binding::pair(first, button),
                        (false, None) if pairs => {
                            c.first = Some(button);
                            self.capture = Some(c);
                            return;
                        }
                        (false, None) => Binding::plain(button),
                    };
                    return self.bind(c.row, binding);
                }
            }
            RawEvent::Up(b) => {
                if let Some(first) = c.first.filter(|f| crate::input::btn_device(b) == Some(*f)) {
                    return self.bind(c.row, Binding::plain(first));
                }
            }
        }
        self.capture = Some(c);
    }

    fn bind(&mut self, row: QuickRow, binding: Option<Binding>) {
        self.capture = None;
        self.set_binding(row, binding);
        if let Some(other) = self.clash(row) {
            let now = self.now();
            self.hud.toast(Toast::Duplicate(other), now);
        }
    }

    pub fn clash(&self, row: QuickRow) -> Option<QuickRow> {
        self.binding_table().clash(row)
    }

    pub fn binding_table(&self) -> crate::input::Table {
        crate::input::Table::new(
            &self.controls,
            &self.shortcuts,
            &self.carousel,
            self.state.turbo,
        )
    }

    pub fn input_context(&self) -> slot_input::Context {
        if self.studio.is_some() {return slot_input::Context::Menu;}
        if self.network.as_ref().is_some_and(|m|m.visible) { return slot_input::Context::Menu; }
        let overlaid = self.parent_controls_open()
            || self.game_menu_open()
            || self.in_game_menu().is_some()
            || self.repair_prompt()
            || self.shutting_down();
        let shelf = self.kid_menu.is_none()
            && matches!(self.phase, Phase::Shelf)
            && self.core_picker.is_none()
            && !self.repair_prompt
            && self.reset_prompt.is_none();
        match self.phase {
            Phase::Playing { .. } if !overlaid => slot_input::Context::Game,
            _ if shelf => slot_input::Context::Shelf,
            _ => slot_input::Context::Menu,
        }
    }

    pub fn literal_menu_buttons(&self) -> bool {
        self.studio.is_some() || self.parent_controls_open() || self.network.as_ref().is_some_and(|m|m.visible && m.is_keyboard())
    }

    fn binding_of(&self, row: QuickRow) -> Option<Binding> {
        if let Some(g) = row.game_button() {
            return self.controls.game(g);
        }
        if let Some(s) = row.shortcut() {
            return self.shortcuts.get(s);
        }
        row.carousel_action().and_then(|a| self.carousel.get(a))
    }

    fn reset_page(&mut self, row: QuickRow) {
        self.reset_prompt = None;
        let (what, written) = if row.game_button().is_some() {
            self.controls = Controls::default();
            let Some(root) = &self.root else {
                return;
            };
            ("controls", write_controls(root, &self.controls))
        } else if row.shortcut().is_some() {
            self.shortcuts = ShortcutKeys::default();
            let Some(root) = &self.root else {
                return;
            };
            ("shortcuts", write_shortcuts(root, &self.shortcuts))
        } else {
            self.carousel = CarouselKeys::default();
            let Some(root) = &self.root else {
                return;
            };
            ("carousel", write_carousel(root, &self.carousel))
        };
        if let Err(e) = &written {
            eprintln!("advance: {what}: {e}");
        }
        self.card_writes.wrote(what, &written);
    }

    fn page_is_default(&self, row: QuickRow) -> bool {
        if row.game_button().is_some() {
            self.controls == Controls::default()
        } else if row.shortcut().is_some() {
            self.shortcuts == ShortcutKeys::default()
        } else {
            self.carousel == CarouselKeys::default()
        }
    }

    pub fn reset_prompt(&self) -> bool {
        self.reset_prompt.is_some()
    }

    fn reset_prompt_faces(&self, row: QuickRow) -> Vec<(TexId, u32, u32)> {
        let at = if row.game_button().is_some() {
            0
        } else if row.shortcut().is_some() {
            2
        } else {
            4
        };
        match self.reset_faces[..] {
            [_, _, _, _, _, _, cancel, reset] => {
                vec![
                    self.reset_faces[at],
                    self.reset_faces[at + 1],
                    cancel,
                    reset,
                ]
            }
            _ => Vec::new(),
        }
    }

    fn set_binding(&mut self, row: QuickRow, binding: Option<Binding>) {
        if let Some(g) = row.game_button() {
            self.controls.set_game(g, binding);
            if let Some(root) = &self.root {
                let written = write_controls(root, &self.controls);
                if let Err(e) = &written {
                    eprintln!("advance: controls: {e}");
                }
                self.card_writes.wrote("controls", &written);
            }
        } else if let Some(s) = row.shortcut() {
            self.shortcuts.set(s, binding);
            if let Some(root) = &self.root {
                let written = write_shortcuts(root, &self.shortcuts);
                if let Err(e) = &written {
                    eprintln!("advance: shortcuts: {e}");
                }
                self.card_writes.wrote("shortcuts", &written);
            }
        } else if let Some(a) = row.carousel_action() {
            self.carousel.set(a, binding);
            if let Some(root) = &self.root {
                let written = write_carousel(root, &self.carousel);
                if let Err(e) = &written {
                    eprintln!("advance: carousel: {e}");
                }
                self.card_writes.wrote("carousel", &written);
            }
        }
    }

    pub fn binding_texts(&self) -> Vec<String> {
        let mut texts: Vec<String> = QuickRow::ALL
            .iter()
            .filter(|r| r.binds())
            .map(|r| self.bound_text(*r))
            .collect();
        texts.push(RECORDING.to_string());
        texts.sort();
        texts.dedup();
        texts
    }

    pub fn has_binding_face(&self, text: &str) -> bool {
        self.binding_faces.contains_key(text)
    }

    pub fn add_binding_face(&mut self, text: String, faces: [(TexId, u32, u32); 2]) {
        self.binding_faces.insert(text, faces);
    }

    fn bound_faces(&self) -> Vec<Option<[(TexId, u32, u32); 2]>> {
        QuickRow::ALL
            .iter()
            .map(|r| {
                if !r.binds() {
                    return None;
                }
                let text = match self.capture_row() == Some(*r) {
                    true => RECORDING.to_string(),
                    false => self.bound_text(*r),
                };
                self.binding_faces.get(&text).copied()
            })
            .collect()
    }

    fn bound_text(&self, row: QuickRow) -> String {
        let text = Binding::text(self.binding_of(row));
        match self.clash(row) {
            Some(_) => format!("{CLASH_MARK}{text}"),
            None => text,
        }
    }

    fn description(&self, row: QuickRow) -> Option<(TexId, u32, u32)> {
        let _ = row;
        None
    }

    pub fn carousel(&self) -> CarouselKeys {
        self.carousel
    }

    pub fn takes_from_the_game(&self, action: Action) -> bool {
        match action {
            Action::GbaDown(btn) | Action::GbaUp(btn) => self.taken_buttons().contains(&btn),
            _ => false,
        }
    }

    /// The next larger or smaller screen size (Actual, Stretch, Fit, Integer) of the game playing,
    /// as L1 and R1 step it in a Game Boy game: a controller's right stick does it in any game.
    pub fn step_picture(&mut self, larger: bool) {
        if matches!(self.phase, Phase::Playing { .. }) && self.in_game_menu().is_none() {
            self.say_picture(self.video_mode.step(larger));
        }
    }

    /// A shortcut changed the screen size: with no menu showing the value, name it.
    fn say_picture(&mut self, mode: VideoMode) {
        self.set_picture(mode);
        let said = match self.video_mode {
            VideoMode::Actual => Toast::PictureActual,
            VideoMode::Stretch => Toast::PictureStretch,
            VideoMode::Fit => Toast::PictureFit,
            VideoMode::Integer => Toast::PictureInteger,
        };
        self.hud.toast(said, self.now());
    }

    fn set_picture(&mut self, mode: VideoMode) {
        if self.video_mode == mode {
            return;
        }
        self.video_mode = mode;
        let (Some(root), Phase::Playing { cart }) = (self.root.clone(), &self.phase) else {
            return;
        };
        let written = video_mode::write_video_mode(&root, cart, mode);
        if let Err(e) = &written {
            eprintln!("advance: video: could not write video_mode.txt: {e}");
        }
        self.card_writes.wrote("video_mode.txt", &written);
    }

    pub fn set_link_loaded(&mut self, serial: &'static str) {
        self.link_loaded = Some(serial);
    }

    pub fn link_mode(&self, stem: &str) -> (LinkKind, &'static str) {
        let Some((cart, auto)) = self.auto_link(stem) else {
            return (LinkKind::Cable, "auto");
        };
        let chosen = self.link_choices.get(stem).copied().unwrap_or(auto);
        (chosen, serial_option(chosen, auto, &cart.code, &cart.title))
    }

    pub fn link_active(&self) -> bool {
        self.link.is_some()
    }

    pub fn begin_link(&mut self, client_id: u16) {
        self.link = Some(LinkSession {
            client_id,
            lost_at: None,
        });
        self.sync_link_badge();
    }

    pub fn link_client_id(&self) -> Option<u16> {
        self.link.as_ref().map(|s| s.client_id)
    }

    pub fn may_rewind(&self) -> bool {
        self.state.rewind && !self.link_active()
    }

    pub fn turbo(&self) -> bool {
        self.state.turbo
    }

    pub fn records_rewind(&self) -> bool {
        self.state.rewind
    }

    pub fn picture_rect(&self) -> [f32; 4] {
        let (w, h) = self.platform.picture();
        let (sw, sh) = (slot_gfx::SRC_W as f32, slot_gfx::SRC_H as f32);
        let (x, y) = ((sw - w as f32) / 2.0, (sh - h as f32) / 2.0);
        [x / sw, y / sh, (x + w as f32) / sw, (y + h as f32) / sh]
    }

    pub fn may_load_state(&self) -> bool {
        !self.link_active()
    }

    pub fn may_fast_forward(&self) -> bool {
        self.state.ff_speed != 0 && !self.link_active()
    }

    pub fn end_link(&mut self) {
        self.link = None;
        self.link_player = None;
        self.sync_link_badge();
        self.radio.ask(RadioJob::Down);
        self.radio.ask(RadioJob::Cool);
    }

    pub fn peer_lost(&mut self) {
        if matches!(self.game_menu, Some(GameMenu::Linked { .. })) {
            self.game_menu = None;
        }
        let now = self.now();
        if let Some(session) = &mut self.link {
            session.lost_at.get_or_insert(now);
        }
        self.sync_link_badge();
    }

    pub fn bios_mismatch(&mut self) {
        if !self.link_active() {
            return;
        }
        let role = self
            .link_client_id()
            .map_or(self.last_role, LinkRow::from_client_id);
        self.end_link();
        self.hud.toast(Toast::BiosMismatch, self.now());
        self.unplug(role);
    }

    pub fn peer_ended(&mut self) {
        if !self.link_active() {
            return;
        }
        let role = self
            .link_client_id()
            .map_or(self.last_role, LinkRow::from_client_id);
        self.end_link();
        self.hud.toast(Toast::PeerEnded, self.now());
        self.unplug(role);
    }

    pub fn link_badge(&self) -> LinkBadge {
        self.hud.link()
    }

    pub fn set_link_badge_faces(&mut self, faces: Vec<TexId>) {
        self.hud.set_link_faces(faces);
    }

    fn sync_link_badge(&mut self) {
        let badge = match &self.link {
            None => LinkBadge::Off,
            Some(s) => match (s.client_id == 0, s.lost_at.is_some()) {
                (true, false) => LinkBadge::Hosting,
                (false, false) => LinkBadge::Joined,
                (true, true) => LinkBadge::HostingLost,
                (false, true) => LinkBadge::JoinedLost,
            },
        };
        self.hud.set_link(badge);
    }

    pub fn take_sfx(&mut self) -> Option<Sfx> {
        self.sfx.take()
    }

    pub fn ui_frame_clock(&self) -> crate::pacing::FrameClock {
        crate::pacing::FrameClock::ui(self.power.as_ref().is_some_and(Power::high_refresh_enabled))
    }

    pub fn set_power(&mut self, mut power: Power) {
        if power.supports_high_refresh() {
            power.set_high_refresh(self.state.high_refresh);
        }
        power.set_backlight(self.state.brightness + 1);
        self.headphones = power.headphones();
        self.hud.set_headphones(self.headphones);
        let secs = power.now();
        if matches!(self.phase, Phase::SetClock { .. }) || secs < CLOCK_FLOOR {
            if self.kids.active {
                self.kid_error = true;
                self.phase = Phase::Shelf;
                self.open_kid_controls();
            } else {
                self.phase = clock_screen(secs, 0, false);
            }
        }
        self.copy_card_log(&power);
        if let Some(result) = power.take_repair_result() {
            let toast = match result {
                RepairResult::Repaired | RepairResult::Clean => Toast::CardRepaired,
                RepairResult::Failed => Toast::CardRepairFailed,
            };
            self.hud.toast(toast, self.now());
        }
        self.power = Some(power);
        self.sync_display_schedule();
        self.battery_at = self.now();
        self.charge_at = self.now();
        self.last_led = None;
    }

    fn copy_card_log(&self, power: &Power) {
        let (Some(log), Some(root)) = (power.card_log(), &self.root) else {
            return;
        };
        if let Err(e) = crate::card_log::copy_to_card(&log, root) {
            eprintln!("advance: card log: {e}");
        }
    }

    fn log_card(&self, alarm: bool) {
        let Some(power) = &self.power else {
            return;
        };
        let Some(log) = power.card_log() else {
            return;
        };
        let kernel = if alarm {
            power.card_kernel_lines()
        } else {
            Vec::new()
        };
        let write_error = self.card_writes.last_error();
        let entry = crate::card_log::entry(&crate::card_log::CardEvent {
            secs: power.now(),
            alarm,
            read_only: self.card_read_only,
            write_error: write_error.as_deref(),
            cart: self.seated(),
            kernel: &kernel,
        });
        if let Err(e) = crate::card_log::append(&log, &entry) {
            eprintln!("advance: card log: {e}");
        }
    }

    pub fn set_rumble(&mut self, strength: u16) {
        if let Some(power) = &mut self.power {
            power.set_rumble(strength);
        }
    }

    pub fn rumble_enabled(&self) -> bool {
        self.state.rumble
    }

    pub fn set_left_stick(&mut self, present: bool) {
        self.left_stick = present;
    }

    /// Shows slot as on a TV, or on the handheld (set at start from the HDMI output; for tests).
    pub fn set_on_tv(&mut self, on: bool) {
        self.on_tv = on;
    }

    /// Whether slot is showing on a TV through HDMI.
    pub fn on_tv(&self) -> bool {
        self.on_tv
    }

    /// On a TV, a game set to Stretch fills the TV's 16:9; everything else keeps the
    /// handheld's 3:2 shape in the middle.
    pub fn tv_fills_screen(&self) -> bool {
        self.on_tv
            && matches!(self.phase, Phase::Playing { .. })
            && self.video_mode == VideoMode::Stretch
    }

    /// This slot was started again because the TV's cable went out: a lid still shut over it
    /// waits [`LID_AFTER_TV_MS`] before sleep or power off, so it can be opened to play on.
    pub fn arrive_from_tv(&mut self) {
        self.left_tv_until = Some(self.now() + LID_FROM_TV_MS);
    }

    /// The closed lid is waiting for the hand to open it after the TV was unplugged.
    pub fn lid_waiting(&self) -> bool {
        self.lid_wait.is_some()
    }

    /// A cable went into the HDMI port or out of it: the game is saved where it stands, so that
    /// slot can end and BaseOS start it again on the other output, back in the same game.
    /// Returns false while that would cut a link session short, or while slot is already
    /// shutting down; the watcher asks again a second later.
    pub fn leave_for_cable(&mut self) -> bool {
        if self.link_active() || self.shutting_down() {
            return false;
        }
        eprintln!("advance: hdmi: the cable changed, starting again on the other output");
        if let Some(menu) = &mut self.network { menu.set_sharing_allowed(false); }
        self.close_game_menu();
        self.remember_shelf();
        self.flush_resume();
        self.settle_saves();
        self.persist();
        // a restart for the cable is no crash: a game in its first seconds must not come back
        // on the shelf with its resume state put aside
        self.clear_loading_mark();
        true
    }

    /// Whether Bluetooth is switched on (checked once a second: it is a file on the card).
    pub fn bluetooth_radio_on(&mut self) -> bool {
        let now = self.now();
        if now >= self.radio_checked_at {
            self.radio_checked_at = now + 1000;
            self.radio_on = self.root.as_deref().is_some_and(crate::bluetooth::bluetooth_enabled);
        }
        self.radio_on
    }

    pub fn controllers_connected(&self) -> bool {
        self.controllers
    }

    /// Whether the button checker (General → Test buttons) is open and awake.
    pub fn testing_buttons(&self) -> bool {
        self.bluetooth.as_ref().is_some_and(|m| m.testing()) && !matches!(self.phase, Phase::Doze { .. })
    }

    /// A button pressed or let go while the button checker is open.
    pub fn test_button(&mut self, event: RawEvent, now: slot_input::Millis) {
        if let Some(menu) = &mut self.bluetooth { menu.test_input(event, now); }
    }

    /// A controller's extra button pressed or let go while the button checker is open.
    pub fn test_extra(&mut self, name: &str, down: bool) {
        if let Some(menu) = self.bluetooth.as_mut().filter(|m| m.testing()) { menu.test_extra(name, down); }
    }

    pub fn test_tick(&mut self, now: slot_input::Millis) {
        if let Some(menu) = &mut self.bluetooth {
            menu.test_tick(now);
            if menu.closed {
                self.bluetooth = None;
            }
        }
    }

    /// Whether a controller is connected, and whether it made the last press: the checker then
    /// draws the controller instead of the handheld.
    pub fn set_controllers(&mut self, connected: bool, pressed_last: bool) {
        self.controllers = connected;
        if let Some(menu) = self.bluetooth.as_mut().filter(|m| m.testing()) {
            menu.test_controller = connected && pressed_last;
            menu.pad_by_position = self.pad_faces_by_position;
        }
    }

    /// Whether Bluetooth controllers' face buttons are read by position rather than label.
    pub fn pad_faces_by_position(&self) -> bool {
        self.pad_faces_by_position
    }

    pub fn left_stick_dpad(&self) -> bool {
        self.left_stick && self.state.left_stick_dpad
    }

    pub fn ff_speed(&self) -> u8 {
        self.state.ff_speed
    }

    pub fn ff_sound(&self) -> bool {
        self.state.ff_sound
    }

    pub fn screen_shader(&self) -> Shader {
        match self.playing_platform() {
            Platform::Gba => self.state.shader_gba,
            Platform::Gb => self.state.shader_gb,
            Platform::Gbc => self.state.shader_gbc,
        }
    }

    pub fn colour_correction(&self) -> bool {
        self.colour_correction_for(self.playing_platform())
    }

    pub fn playing_platform(&self) -> Platform {
        self.seated_cart().map_or(self.platform, |c| c.platform)
    }

    pub fn colour_correction_for(&self, platform: Platform) -> bool {
        match platform {
            Platform::Gba => self.state.colour_correction_gba,
            Platform::Gb => self.state.colour_correction_gb,
            Platform::Gbc => self.state.colour_correction_gbc,
        }
    }

    pub fn shell_colour(&self) -> slot_store::ShellColour {
        self.state.shell_colour.resolved(self.light())
    }

    pub fn set_footer_contrast(&mut self,light:[bool;2]){self.footer_contrast=Some(light);}

    pub fn light(&self) -> bool {
        self.state.appearance.light()
    }

    pub fn status_ink(&self) -> [u8; 3] {
        slot_ui::HUD_INK
    }

    pub fn powering_off(&self) -> bool {
        self.powering_off
    }

    pub fn ready_to_power_off(&self) -> bool {
        self.powering_off && self.now() >= self.act_at
    }

    pub fn ready_to_repair(&self) -> bool {
        self.repairing && self.now() >= self.act_at
    }

    pub fn repair_offered(&self) -> bool {
        self.repair_possible() && self.charged_to_repair()
    }

    fn repair_possible(&self) -> bool {
        self.card_read_only
            && !self.repair_prompt
            && !self.shutting_down()
            && matches!(self.phase, Phase::Shelf | Phase::Playing { .. })
    }

    fn charged_to_repair(&self) -> bool {
        self.battery.is_none_or(|b| {
            b.percent >= REPAIR_BATTERY_MIN || matches!(b.charge, Charge::Charging | Charge::Full)
        })
    }

    pub fn repair_prompt(&self) -> bool {
        self.repair_prompt
    }

    pub fn repair(&mut self) {
        self.settle_saves();
        if let Some(power) = &mut self.power {
            power.repair_card();
        }
    }

    pub fn ready_to_restart(&self) -> bool {
        self.restarting && self.now() >= self.act_at
    }

    pub fn shutting_down(&self) -> bool {
        self.powering_off || self.restarting || self.repairing
    }

    pub fn restarting(&self) -> bool {
        self.restarting
    }

    pub fn restart(&mut self) {
        self.settle_saves();
        if let Some(power) = &mut self.power {
            power.restart();
        }
    }

    pub fn core_picker(&self) -> Option<Core> {
        self.core_picker.map(|p| p.seat())
    }

    pub fn core_picker_openness(&self) -> Option<f32> {
        self.core_picker.map(|p|p.openness(self.now()))
    }

    pub fn core_picker_chip(&self) -> Option<Chip> {
        self.core_picker.map(|p| p.chip(self.now()))
    }

    pub fn game_menu_open(&self) -> bool {
        self.game_menu.is_some()
    }

    pub fn game_menu(&self) -> Option<GameMenu> {
        self.game_menu
    }

    pub fn take_link_transport(&mut self) -> Option<(u16, Box<dyn LinkChannel>)> {
        self.link_transport.take()
    }

    pub fn take_link_reload(&mut self) -> Option<(String, &'static str)> {
        self.link_reload.take()
    }

    pub fn link_player(&self) -> Option<u8> {
        self.link_player
    }

    fn tick_play_history(&mut self) {
        let active = matches!(self.phase, Phase::Playing { .. }) && self.game_ready
            && self.kid_menu.is_none() && self.in_game_menu.is_none() && self.game_menu.is_none()
            && !self.repair_prompt && !self.shutting_down();
        let current = if active { self.seated_cart().map(|c| (c.platform, c.stem.clone())) } else { None };
        let previous = self.history_tick.take();
        if let Some((platform, stem)) = current {
            let now = self.now();
            if let Some((old_platform, old_stem, at)) = previous {
                if old_platform == platform && old_stem == stem {
                    let elapsed = now.saturating_sub(at);
                    if elapsed > 0 {
                        self.play_history.add_time(platform, &stem, elapsed);
                        self.history_dirty = true;
                    }
                }
            }
            self.history_tick = Some((platform, stem, now));
        }
        if !active || self.now().saturating_sub(self.history_queued_at) >= 60_000 {
            self.flush_play_history();
        }
    }

    fn flush_play_history(&mut self) {
        if self.history_dirty && self.history_readable {
            if let Some(root) = &self.root {
                self.state_writer.save_history(root, &self.play_history);
                self.history_dirty = false;
                self.history_queued_at = self.now();
            }
        }
    }

    pub fn game_details(&self) -> Option<crate::reference::Page> {
        let cart = self.seated_cart().or_else(|| self.shelf().carts.get(self.shelf().index))?;
        let record = self.play_history.get(cart.platform, &cart.stem);
        let minutes = record.milliseconds / 60_000;
        let duration = if record.milliseconds == 0 { "Not recorded".into() }
            else if minutes == 0 { "Less than 1 min".into() }
            else if minutes < 60 { format!("{minutes} min") }
            else { format!("{} h {} min", minutes / 60, minutes % 60) };
        let stamp = record.last_utc.map(|utc| format_stamp(utc + i64::from(self.state.utc_offset_min) * 60));
        let date = stamp.as_ref().map(|s| s[..10].to_string()).unwrap_or("Not recorded".into());
        let time = stamp.as_ref().map(|s| slot_ui::clock_text(parse_stamp(s).unwrap_or(0),self.clock_12h())).unwrap_or("—".into());
        Some(("Game Details".into(), vec![
            ("System".into(), cart.platform.dir_name().into(), false),
            ("Playtime".into(), duration, false),
            ("Last played".into(), date, false),
            ("At".into(), time, false),
        ]))
    }

    fn open_game_details(&mut self) {
        if let (Some(root), Some(page)) = (self.root.clone(), self.game_details()) {
            self.kid_menu = Some(crate::kid_menu::Menu::reference(root, self.kids.clone(), vec![page]));
        }
    }

    pub fn frame_blending(&self) -> bool { self.frame_blending[self.playing_platform() as usize] }
    pub fn take_frame_blending(&mut self) -> Option<bool> { self.blending_pending.take() }
    pub fn reference_pages(&self, in_game: bool) -> Vec<crate::reference::Page> {
        crate::reference::pages(self.kid_mode(),in_game,self.playing_platform(),self.controls,self.shortcuts,self.carousel)
    }
    fn open_reference(&mut self) {
        if let Some(root)=self.root.clone() {
            self.kid_menu=Some(crate::kid_menu::Menu::reference(root,self.kids.clone(),self.reference_pages(matches!(self.phase,Phase::Playing {..}))));
        }
    }
    pub fn take_colour_correction(&mut self) -> Option<bool> {
        self.colour_pending.take()
    }

    pub fn gb_colors(&self) -> GbColors {
        self.state.gb_colors()
    }

    pub fn card_read(
        &self,
        what: &str,
        read: std::io::Result<Option<Vec<u8>>>,
    ) -> Option<Option<Vec<u8>>> {
        match read {
            Ok(bytes) => Some(bytes),
            Err(e) => {
                eprintln!("advance: {what} read: {e}");
                self.card_writes.failed(what, &e);
                None
            }
        }
    }

    pub fn set_resume_unread(&mut self, unread: bool) {
        self.resume_unread = unread;
    }

    pub fn set_palette_live(&mut self, live: bool) {
        self.palette_live = live;
    }

    pub fn palette_live(&self) -> bool {
        self.palette_live
    }

    pub fn take_gb_colors(&mut self) -> Option<GbColors> {
        self.palette_pending.take()
    }

    pub fn core(&self) -> Core {
        self.core
    }

    pub fn link_reload_done(&mut self) {
        let Some(reload) = self.reload.take() else {
            return;
        };
        if reload.fallback {
            self.link_choices.insert(reload.stem, reload.from);
            self.close_game_menu();
            return self.refuse();
        }
        if reload.cancelled {
            return self.close_game_menu();
        }
        let since = match self.game_menu {
            Some(GameMenu::Working { since, .. }) => since,
            _ => self.now(),
        };
        self.start_link_from(
            LinkStarter::spawn(reload.role.role(), link_port()),
            reload.role.client_id(),
            since,
        );
    }

    pub fn link_reload_failed(&mut self) {
        let Some(mut reload) = self.reload.take() else {
            return;
        };
        if !reload.fallback {
            self.link_reload = Some((reload.stem.clone(), reload.from_serial));
            reload.fallback = true;
            self.reload = Some(reload);
            return;
        }
        self.link_choices.insert(reload.stem, reload.from);
        self.refuse_seated();
    }

    pub fn selected_stem(&self) -> Option<&str> {
        self.shelf()
            .carts
            .get(self.shelf().index)
            .map(|c| c.stem.as_str())
    }

    pub fn clock_12h(&self)->bool {self.state.clock_12h}

    pub fn battery(&self) -> Option<Battery> {
        self.battery
    }

    pub fn poweroff(&mut self) {
        self.settle_saves();
        if let Some(power) = &mut self.power {
            power.poweroff();
        }
    }

    pub fn apply(&mut self, action: Action) {
        if matches!(action,Action::GbaDown(_)|Action::Insert|Action::QuickMenu) {
            if let Some(menu)=&mut self.network {menu.dismiss_automatic_time_notice();}
        }
        if self.custom_menu_key().is_some() && matches!(action, Action::GbaDown(_)) {
            self.settings_notice_revision=self.settings_notice_revision.wrapping_add(1);
        }
        self.tick_play_history();
        self.apply_inner(action);
        self.tick_play_history();
    }

    fn apply_inner(&mut self, action: Action) {
        if !self.kid_action_allowed(action) {
            return;
        }
        if action == Action::CartStudio {
            if matches!(self.phase, Phase::Shelf) && self.kid_menu.is_none()
                && self.bluetooth.is_none() && self.core_picker.is_none()
                && !self.network.as_ref().is_some_and(|m| m.visible)
            {
                self.open_studio();
            }
            return;
        }
        if self
            .wake_guard
            .is_some_and(|until| std::time::Instant::now() < until)
            && matches!(
                action,
                Action::PowerPress | Action::PowerTap | Action::PowerHold
            )
        {
            return;
        }
        if action == Action::NightToggle {
            if !self.shutting_down() && !matches!(self.phase, Phase::Doze { .. }) {
                self.toggle_night();
            }
            return;
        }
        if self.favorite_departure.is_some() {
            match action {
                Action::LidClose
                | Action::LidOpen
                | Action::PowerPress
                | Action::PowerTap
                | Action::PowerHold
                | Action::PowerOff => {
                    self.finish_favorite_departure();
                }
                _ => return,
            }
        }
        // Confirmation requires releasing the configured favorite button.
        let favorite_button = self
            .carousel
            .get(slot_store::CarouselAction::Favorite)
            .map(|binding| crate::input::device_btn(binding.button));
        match action {
            Action::FavoriteRelease => {
                if let Some(pending) = &mut self.favorite_removal {
                    pending.released = true;
                }
            }
            Action::GbaUp(btn) if Some(btn) == favorite_button => {
                if let Some(pending) = &mut self.favorite_removal {
                    pending.released = true;
                }
            }
            Action::Favorite | Action::GbaUp(_) => {}
            Action::GbaDown(btn) if Some(btn) == favorite_button => {}
            _ => self.favorite_removal = None,
        }
        if self.kid_input(action) {
            return;
        }
        if matches!(action,Action::VolumeUp|Action::VolumeDown|Action::MuteToggle|Action::BrightnessUp|Action::BrightnessDown)
            && !self.shutting_down() && !matches!(self.phase,Phase::Doze{..}) {
            self.adjust(action);
            return;
        }
        self.track_held_dir(action);
        match action {
            Action::LidClose => return self.lid_close(),
            Action::LidOpen => {
                self.left_tv_until = None;
                self.lid_wait = None;
                return self.wake();
            }
            Action::PowerPress => {
                if self.link_active() {
                    self.end_link();
                    return;
                }
                self.woke_on_press = matches!(self.phase, Phase::Doze { .. });
                if self.woke_on_press {
                    self.wake();
                }
                return self.flush_resume();
            }
            Action::PowerTap => return self.power_press(),
            Action::PowerHold => return self.hold_power(),
            Action::PowerOff => return,
            _ => {}
        }
        if let Some(menu)=self.studio.as_mut().filter(|_|!matches!(self.phase,Phase::Doze{..})) {menu.input(action);return;}
        if self.network.as_ref().is_some_and(|m|m.visible) && !matches!(self.phase, Phase::Doze { .. }) {
            self.network.as_mut().unwrap().input(action);
            return;
        }
        if self.display_schedule.is_some() && !matches!(self.phase, Phase::Doze { .. }) {
            let clock_set = self.state.clock_set && self.utc_clock_valid();
            let menu = self.display_schedule.as_mut().unwrap();
            let changed = menu.input(action, clock_set);
            let close = !menu.visible;
            if let Some(next) = changed {
                self.display_settings.schedule = next.schedule;
                self.display_settings.day_start = next.day_start;
                self.display_settings.night_start = next.night_start;
                self.display_settings.bedtime.1=next.bedtime.1;
                if self.display_settings.night {self.state.blue_light=next.bedtime.1;self.persist_soon();}
                self.display_settings.override_until = None;
                self.sync_display_schedule();
                self.save_display();
            }
            if close { self.display_schedule = None; self.held_dir = None; }
            return;
        }
        if self.bluetooth.is_some() && !matches!(self.phase, Phase::Doze { .. }) {
            if self.bluetooth.as_ref().is_some_and(|m|m.volume_selected()) && matches!(action,Action::GbaDown(Btn::Left|Btn::Right)) {
                self.remember_volume();
                let was_muted=std::mem::take(self.muted_mut());
                // out of mute, the volume starts from silence, not from where it was muted
                let now=if was_muted {0} else {self.volume().min(self.kid_volume_limit())};
                let to=if action==Action::GbaDown(Btn::Right){now.saturating_add(VOLUME_STEP).min(self.kid_volume_limit())}else{now.saturating_sub(VOLUME_STEP)};
                if !self.set_level(HudKind::Volume,to) && was_muted {self.persist_soon();}
                return;
            }
            if self.adjust(action) {
                return;
            }
            if let Some(menu) = &mut self.bluetooth {
                let close = menu.input(action);
                self.pad_faces_by_position = menu.pad_by_position;
                self.disconnect_volume = menu.disconnect_volume;
                self.pause_on_disconnect = menu.pause_on_disconnect;
                let changed = self.state.carousel_sounds != menu.carousel_sounds;
                self.state.carousel_sounds = menu.carousel_sounds;
                if close {
                    self.bluetooth = None;
                }
                if changed { self.persist(); }
            }
            return;
        }
        if let Phase::SetClock {
            picker, from_menu, ..
        } = &mut self.phase
        {
            if self.network.as_ref().is_some_and(|m|m.automatic_time_enabled()) && picker.cursor()!=slot_ui::Field::Offset
                && matches!(action,Action::GbaDown(Btn::A)|Action::Insert) {
                if let Some(menu)=&mut self.network {menu.automatic_time_notice();}
                return;
            }
            if *from_menu && self.clock_return_row == QuickRow::TimeZone {
                match action {
                    Action::GbaDown(Btn::Left) | Action::ShelfLeft => picker.navigate(-1, 0),
                    Action::GbaDown(Btn::Right) | Action::ShelfRight => picker.navigate(1, 0),
                    Action::GbaDown(Btn::Up) => picker.navigate(0, -1),
                    Action::GbaDown(Btn::Down) => picker.navigate(0, 1),
                    Action::GbaDown(Btn::B | Btn::Start) | Action::QuickMenu => {
                        self.return_from_settings_page(self.clock_return_row);
                    }
                    _ => {}
                }
                self.apply_clock_edit();
                return;
            }
            match action {
                Action::GbaDown(Btn::Left) | Action::ShelfLeft => picker.navigate(-1, 0),
                Action::GbaDown(Btn::Right) | Action::ShelfRight => picker.navigate(1, 0),
                Action::GbaDown(Btn::Up) => picker.navigate(0, -1),
                Action::GbaDown(Btn::Down) => picker.navigate(0, 1),
                Action::GbaDown(Btn::A) | Action::Insert => picker.toggle_editing(),
                Action::GbaDown(Btn::Start) => self.confirm_clock(),
                Action::GbaDown(Btn::B) if picker.editing() => picker.toggle_editing(),
                Action::GbaDown(Btn::B) if *from_menu => {
                    self.return_from_settings_page(self.clock_return_row);
                }
                _ => {}
            }
            self.apply_clock_edit();
            return;
        }
        if self.repair_prompt {
            match action {
                Action::GbaDown(Btn::A) => self.begin_repair(),
                Action::GbaDown(Btn::B) => self.repair_prompt = false,
                _ => {}
            }
            return;
        }
        if let Some(row) = self.reset_prompt {
            match action {
                Action::GbaDown(Btn::A) => self.reset_page(row),
                Action::GbaDown(Btn::B) => self.reset_prompt = None,
                _ => {}
            }
            return;
        }
        if self.delete_prompt {
            match action {
                Action::GbaDown(Btn::X) => {
                    self.delete_prompt = false;
                    match self.shot_viewer {
                        Some(_) => self.delete_shot(),
                        None => self.delete_selected(),
                    }
                }
                Action::GbaDown(Btn::B) => self.delete_prompt = false,
                _ => {}
            }
            return;
        }
        if action == Action::RepairCard {
            self.repair_prompt = self.repair_offered();
            return;
        }
        if self.adjust(action) {
            return;
        }
        match action {
            Action::GbaUp(Btn::Left) => self.shelf_mut().release_left(),
            Action::GbaUp(Btn::Right) => self.shelf_mut().release_right(),
            _ => {}
        }
        if self.game_menu.is_some() {
            return self.game_menu_input(action);
        }
        if let (Some(row), Phase::Playing { .. }) = (self.in_game_menu, &self.phase) {
            if action != Action::Eject {
                return self.in_game_menu_input(row, action);
            }
        }
        let now = self.now();
        match self.phase {
            Phase::Shelf => match action {
                Action::GbaDown(Btn::Start) if self.core_picker.is_none() => {
                    if self.shelf().carts.get(self.shelf().index).is_some_and(|c| c.platform == Platform::Gba) {
                        self.open_core_picker();
                    } else {
                        self.open_studio();
                    }
                }
                _ if self.core_picker.is_some() => self.core_picker_input(action),
                Action::PreviousShelf => self.switch_shelf(-1),
                Action::NextShelf => self.switch_shelf(1),
                Action::Favorite => self.toggle_favorite(),
                Action::GbaDown(Btn::Up) => self.jump_letter(-1),
                Action::GbaDown(Btn::Down) => self.jump_letter(1),
                Action::ShelfLeft | Action::GbaDown(Btn::Left) => self.shelf_mut().hold_left(now),
                Action::ShelfRight | Action::GbaDown(Btn::Right) => {
                    self.shelf_mut().hold_right(now)
                }
                Action::QuickMenu => self.open_quick_menu(),
                Action::GbaDown(Btn::A) => self.play_held = Some(now),
                Action::GbaUp(Btn::A) => {
                    if self.play_held.take().is_some() {
                        self.insert(!self.state.auto_load);
                    }
                }
                Action::Insert => self.insert(!self.state.auto_load),
                _ => {}
            },
            Phase::Inserting { .. } if action == Action::Eject => self.eject(),
            Phase::Playing { .. } => match action {
                Action::GbaDown(Btn::L1)
                    if self.slot_owns_the_shoulders() && !self.bound_to_game(Btn::L1) =>
                {
                    self.say_picture(self.video_mode.step(false))
                }
                Action::GbaDown(Btn::R1)
                    if self.slot_owns_the_shoulders() && !self.bound_to_game(Btn::R1) =>
                {
                    self.say_picture(self.video_mode.step(true))
                }
                Action::Eject => self.eject(),
                Action::GameMenu => self.game_menu_shortcut(),
                Action::QuickMenu => self.tap_in_game_menu(Some(QuickRow::PLAY[0])),
                Action::Polaroids => self.double_tap_states(),
                Action::SaveState => self.save_state(),
                Action::Screenshot if self.screen >= 1.0 && self.game_visible() => {
                    self.shot_wanted = true
                }
                Action::LoadState => self.load_newest(),
                Action::RewindStart if !self.may_rewind() => self.refuse(),
                Action::FfStart if !self.may_fast_forward() => self.refuse(),
                _ => {}
            },
            Phase::Polaroids { .. } if self.shot_viewer.is_some() => self.shot_input(action),
            Phase::Polaroids { .. } => match action {
                Action::ShelfLeft | Action::GbaDown(Btn::Left) => self.flick(Polaroids::left),
                Action::ShelfRight | Action::GbaDown(Btn::Right) => self.flick(Polaroids::right),
                Action::GbaDown(Btn::A) => self.load_selected(),
                Action::GbaDown(Btn::B) | Action::Polaroids => self.close_polaroids(),
                Action::GbaDown(Btn::X) => self.undo(self.now()),
                Action::GbaDown(Btn::Y) => {
                    self.delete_prompt =
                        self.polaroids.as_ref().and_then(|p| p.selected()).is_some()
                }
                _ => {}
            },
            Phase::About if action == Action::GbaDown(Btn::B) || action == Action::QuickMenu => {
                self.return_from_settings_page(QuickRow::About);
            }
            Phase::About if action == Action::GbaDown(Btn::X) => self.begin_restart(),
            Phase::QuickMenu { row } => self.quick_menu_input(row, action),
            _ => {}
        }
    }

    fn return_from_settings_page(&mut self,row:QuickRow) {
        if let Some(cart)=self.settings_return_game.take() {self.phase=Phase::Playing{cart};self.in_game_menu=Some(row);}
        else {self.phase=Phase::QuickMenu{row};}
    }
    fn open_quick_menu(&mut self) {
        self.phase = Phase::QuickMenu {
            row: QuickRow::MAIN[0],
        };
    }

    fn quick_menu_input(&mut self, row: QuickRow, action: Action) {
        if row.page()==QuickRow::MAIN {
            let direction=match action {
                Action::GbaDown(Btn::Left)=>Some((-1,0)),Action::GbaDown(Btn::Right)=>Some((1,0)),
                Action::GbaDown(Btn::Up)=>Some((0,-1)),Action::GbaDown(Btn::Down)=>Some((0,1)),_=>None
            };
            if let Some((dx,dy))=direction {
                self.phase=Phase::QuickMenu{row:slot_ui::menu_grid::navigate(row,&self.hidden_rows(),dx,dy)};
                return;
            }
        }
        if row.binds() {
            match action {
                Action::GbaDown(Btn::A) => return self.start_capture(row),
                Action::GbaDown(Btn::X) => return self.set_binding(row, None),
                Action::GbaDown(Btn::Y) if !self.page_is_default(row) => {
                    self.reset_prompt = Some(row);
                    return;
                }
                Action::GbaDown(Btn::Left | Btn::Right) => return,
                _ => {}
            }
        }
        if action==Action::GbaDown(Btn::Right) && row.disclosure() && !row.binds() {
            return self.open_quick_row(row);
        }
        let row = match action {
            Action::GbaDown(Btn::Up) => row.up(&self.hidden_rows()),
            Action::GbaDown(Btn::Down) => row.down(&self.hidden_rows()),
            Action::GbaDown(Btn::Left) => return self.change_setting(row, false),
            Action::GbaDown(Btn::Right) => return self.change_setting(row, true),
            Action::GbaDown(Btn::A) => return self.open_quick_row(row),
            Action::GbaDown(Btn::B) | Action::QuickMenu => {
                self.phase = match row.parent() {
                    Some(row) => Phase::QuickMenu { row },
                    None => Phase::Shelf,
                };
                return;
            }
            _ => return,
        };
        self.phase = Phase::QuickMenu { row };
    }

    fn in_game_menu_input(&mut self, row: QuickRow, action: Action) {
        let hidden = self.in_game_hidden();
        let hidden = &hidden[..];
        if slot_ui::menu_grid::is_page(row.page()) {
            let direction=match action {Action::GbaDown(Btn::Left)=>Some((-1,0)),Action::GbaDown(Btn::Right)=>Some((1,0)),Action::GbaDown(Btn::Up)=>Some((0,-1)),Action::GbaDown(Btn::Down)=>Some((0,1)),_=>None};
            if let Some((dx,dy))=direction{self.in_game_menu=Some(slot_ui::menu_grid::navigate(row,hidden,dx,dy));return;}
        }
        if row.binds() {
            match action {
                Action::GbaDown(Btn::A) => return self.start_capture(row),
                Action::GbaDown(Btn::X) => return self.set_binding(row, None),
                Action::GbaDown(Btn::Y) if !self.page_is_default(row) => {
                    self.reset_prompt = Some(row);
                    return;
                }
                Action::GbaDown(Btn::Left | Btn::Right) => return,
                _ => {}
            }
        }
        if action==Action::GbaDown(Btn::Right) && row.disclosure() && !row.binds() {
            return self.open_in_game_row(row);
        }
        self.in_game_menu = match action {
            Action::GbaDown(Btn::Up) => Some(row.up(hidden)),
            Action::GbaDown(Btn::Down) => Some(row.down(hidden)),
            Action::GbaDown(Btn::Left) => return self.change_setting(row, false),
            Action::GbaDown(Btn::Right) => return self.change_setting(row, true),
            Action::GbaDown(Btn::A) => return self.open_in_game_row(row),
            Action::GbaDown(Btn::B) => row.parent_in_game(),
            Action::QuickMenu => return self.tap_in_game_menu(None),
            Action::Polaroids => return self.double_tap_states(),
            _ => return,
        };
    }

    fn open_in_game_row(&mut self, row: QuickRow) {
        if row.toggle() { return self.change_setting(row, true); }
        match row {
            QuickRow::Reference | QuickRow::PlayReference => self.open_reference(),
            QuickRow::GameDetails | QuickRow::PlayDetails => self.open_game_details(),
            QuickRow::Resume => self.in_game_menu = None,
            QuickRow::UndoSave | QuickRow::UndoLoad => {
                self.in_game_menu = None;
                self.undo(self.now());
            }
            QuickRow::States => self.open_states(),
            QuickRow::Screenshots => self.open_shots(),
            QuickRow::ExitGame => self.eject(),
            QuickRow::Screen => {self.in_game_menu=Some(QuickRow::PlayBrightness);},
            QuickRow::PlaySound => self.open_quick_row(QuickRow::Bluetooth),
            QuickRow::Wifi|QuickRow::Achievements|QuickRow::PlayAchievements|QuickRow::Updates|QuickRow::SecurityPin|QuickRow::Bluetooth|QuickRow::Radio|QuickRow::ButtonTest|QuickRow::Kids|QuickRow::DisplaySchedule|QuickRow::SleepNow|QuickRow::ShutDown => self.open_quick_row(row),
            QuickRow::DateTime|QuickRow::TimeZone|QuickRow::About => {
                if row == QuickRow::DateTime && self.network.as_ref().is_some_and(|m| m.automatic_time_enabled()) {
                    self.open_quick_row(row);
                    return;
                }
                if let Phase::Playing{cart}=&self.phase {self.settings_return_game=Some(cart.clone());}
                self.open_quick_row(row);
            },
            _ => {
                if let Some(child) = row.child() {
                    let hidden=self.in_game_hidden();
                    self.in_game_menu = child.shown(&hidden).first().copied();
                } else {self.change_setting(row,true);}
            }
        }
    }

    fn tap_in_game_menu(&mut self, to: Option<QuickRow>) {
        if to.is_some() && self.in_game_menu.is_none() {
            self.refresh_albums();
            self.hud.hush();
        }
        self.menu_tap = Some((self.now(), self.in_game_menu));
        self.in_game_menu = to;
    }

    fn in_game_menu_shown(&self) -> Option<QuickRow> {
        match self.menu_tap {
            Some((at, None)) if self.now().saturating_sub(at) < MENU_REVEAL_MS => None,
            _ => self.in_game_menu,
        }
    }

    fn double_tap_states(&mut self) {
        if let Some((at, before)) = self.menu_tap.take() {
            if self.now().saturating_sub(at) <= MENU_DOUBLE_TAP_MS {
                self.in_game_menu = before;
            }
        }
        match self.in_game_menu {
            Some(_) => self.open_states(),
            None => self.open_polaroids(),
        }
    }

    fn open_states(&mut self) {
        let before = self.in_game_menu;
        self.in_game_menu = None;
        self.open_polaroids();
        match self.phase {
            Phase::Polaroids { .. } => self.states_from_menu = true,
            _ => self.in_game_menu = before,
        }
    }

    fn open_quick_row(&mut self, row: QuickRow) {
        if row.toggle() { return self.change_setting(row, true); }
        match row {
            QuickRow::SleepNow => {
                self.doze();
                self.suspend_pending = self.power_settings.lid_close == 1;
            }
            QuickRow::ShutDown => self.hold_power(),
            QuickRow::LidClose | QuickRow::SleepTimeout | QuickRow::AutomaticTime => {}
            QuickRow::ClockFormat | QuickRow::CarouselMotion | QuickRow::ShowTitles | QuickRow::FavoriteSort | QuickRow::PadLayout | QuickRow::Tilt => self.change_setting(row, true),
            QuickRow::ButtonTest => {
                if let Some(root) = &self.root {
                    self.bluetooth = Some(crate::bluetooth::Manager::button_test(root.clone()));
                }
            }
            QuickRow::Bluetooth | QuickRow::Radio => {
                if let Some(root) = &self.root {
                    let mut menu = if row == QuickRow::Radio {
                        crate::bluetooth::Manager::bluetooth(root.clone(), self.bluetooth_supported)
                    } else {
                        crate::bluetooth::Manager::new(root.clone(), self.bluetooth_supported)
                    };
                    menu.wired = self.headphones;
                    menu.tv = self.on_tv;
                    menu.carousel_sounds = self.state.carousel_sounds;
                    self.bluetooth = Some(menu);
                }
            }
            QuickRow::DateTime | QuickRow::TimeZone => {
                let automatic=self.network.as_ref().is_some_and(|m|m.automatic_time_enabled());
                if automatic && row==QuickRow::DateTime {
                    if let Some(menu)=&mut self.network {menu.automatic_time_notice();}
                    return;
                }
                self.clock_return_row=row;
                self.phase = clock_screen(self.utc_secs(), self.state.utc_offset_min, true);
                if let Phase::SetClock{picker,..}=&mut self.phase {
                    picker.set_automatic(automatic);
                    if row==QuickRow::TimeZone {picker.edit_offset_only();}
                }
            }
            QuickRow::DisplaySchedule => {
                self.display_schedule = Some(crate::display_schedule::Menu::new(self.display_settings));
            }
            QuickRow::Wifi | QuickRow::Achievements | QuickRow::PlayAchievements
            | QuickRow::SecurityPin | QuickRow::Updates => {
                let achievement_rom=self.seated_cart().map(|cart|cart.rom.clone());
                if let Some(menu) = &mut self.network {
                    if row == QuickRow::PlayAchievements {menu.open_current_achievements(achievement_rom);}else if row == QuickRow::Updates {menu.open_updates();}else if row == QuickRow::Wifi { menu.open_network(); } else if row == QuickRow::SecurityPin {menu.open_security();} else { menu.open_achievements_for(achievement_rom); }
                }
            }
            QuickRow::CartStudio => self.open_studio(),
            QuickRow::About => self.phase = Phase::About,
            QuickRow::Reference | QuickRow::PlayReference => self.open_reference(),
            QuickRow::GameDetails | QuickRow::PlayDetails => self.open_game_details(),
            QuickRow::Kids => self.open_kid_controls(),
            QuickRow::Power
            | QuickRow::Screen
            | QuickRow::ScreenGeneral
            | QuickRow::Game
            | QuickRow::ScreenGba
            | QuickRow::ScreenGbc
            | QuickRow::ScreenGb
            | QuickRow::Shortcuts
            | QuickRow::General
            | QuickRow::Controls
            | QuickRow::ControlsShelf
            | QuickRow::ControlsInGame => {
                if let Some(row) = row.child() {
                    let row = row.shown(&self.hidden_rows())[0];
                    self.phase = Phase::QuickMenu { row };
                }
            }
            QuickRow::Scaling
            | QuickRow::FrameBlending
            | QuickRow::Brightness
            | QuickRow::BlueLight
            | QuickRow::PlayBrightness
            | QuickRow::PlayBlueLight
            | QuickRow::AutoLoad
            | QuickRow::EjectSave
            | QuickRow::Turbo
            | QuickRow::Rewind
            | QuickRow::FastForward
            | QuickRow::FastForwardSound
            | QuickRow::GbaColourCorrection
            | QuickRow::GbColourCorrection
            | QuickRow::GbcColourCorrection
            | QuickRow::GbaShader
            | QuickRow::GbShader
            | QuickRow::GbcShader
            | QuickRow::GbPalette
            | QuickRow::Rumble
            | QuickRow::ShellColour
            | QuickRow::LeftStick
            | QuickRow::Theme
            | QuickRow::Recents
            | QuickRow::BootAnimation
            | QuickRow::CarouselSounds
            | QuickRow::Wallpaper
            | QuickRow::WallpaperTint
            | QuickRow::Resume
            | QuickRow::UndoSave
            | QuickRow::UndoLoad
            | QuickRow::States
            | QuickRow::Screenshots
            | QuickRow::Settings
            | QuickRow::ExitGame
            | QuickRow::PlayScreen
            | QuickRow::PlayGameplay
            | QuickRow::PlaySound
            | QuickRow::Shader
            | QuickRow::ColourCorrection
            | QuickRow::Palette
            | QuickRow::GbBezel
            | QuickRow::GbcBezel
            | QuickRow::GbaBezel
            | QuickRow::Bezel
            | QuickRow::ShelfPrev
            | QuickRow::ShelfNext
            | QuickRow::ShelfFavorite
            | QuickRow::PlayControls
            | QuickRow::GameUp
            | QuickRow::GameDown
            | QuickRow::GameLeft
            | QuickRow::GameRight
            | QuickRow::GameA
            | QuickRow::GameB
            | QuickRow::GameSelect
            | QuickRow::GameStart
            | QuickRow::GameL
            | QuickRow::GameR
            | QuickRow::GameTurboA
            | QuickRow::GameTurboB
            | QuickRow::ScSave
            | QuickRow::ScLoad
            | QuickRow::ScScreenshot
            | QuickRow::ScBrightUp
            | QuickRow::ScBrightDown
            | QuickRow::ScBlueDown
            | QuickRow::ScBlueUp
            | QuickRow::ScColour
            | QuickRow::ScPaletteBack
            | QuickRow::ScPaletteNext
            | QuickRow::ScShaderNext
            | QuickRow::ScShaderBack
            | QuickRow::ScFastForward
            | QuickRow::ScFastForwardToggle
            | QuickRow::ScRewind
            | QuickRow::ScNight => {}
        }
    }

    fn change_setting(&mut self, row: QuickRow, right: bool) {
        if row==QuickRow::AutomaticTime {if let Some(m)=&mut self.network {m.toggle_automatic_time();}return;}

        if row == QuickRow::Scaling { self.set_picture(self.video_mode.step(right)); return; }
        if row == QuickRow::FrameBlending {
            if self.link_active() { return; }
            if let Some(root)=self.root.clone() {
                let on=!self.frame_blending();
                let written=crate::frame_blending::write(&root,self.playing_platform(),on);
                if written.is_ok() { self.frame_blending[self.playing_platform() as usize]=on; self.blending_pending=Some(on); }
                self.card_writes.wrote("frame-blending.txt",&written);
            }
            return;
        }

        if matches!(row, QuickRow::LidClose | QuickRow::SleepTimeout) {
            if row == QuickRow::LidClose {
                self.power_settings.lid_close =
                    (self.power_settings.lid_close + if right { 1 } else { 2 }) % 3;
            } else {
                let order = [4, 0, 5, 6, 1, 2, 3]; // 1, 3, 5, 10, 15, 30 minutes, Never
                let at = order
                    .iter()
                    .position(|v| *v == self.power_settings.sleep_timeout)
                    .unwrap_or(1);
                self.power_settings.sleep_timeout =
                    order[(at + if right { 1 } else { order.len() - 1 }) % order.len()];
            }
            if row == QuickRow::LidClose && self.power_settings.lid_close == 1 {
                if self.power.as_ref().is_some_and(|p| p.supports_deep_sleep()) {
                    self.hud.toast(Toast::DeepSleepWake, self.now());
                } else {
                    self.power_settings.lid_close = if right { 2 } else { 0 };
                    self.hud.toast(Toast::SleepUnavailable, self.now());
                }
            }
            if let Some(root) = &self.root {
                if let Err(e) = self.power_settings.save(root) {
                    self.card_writes.failed("power settings", &e);
                }
            }
            return;
        }
        let row = self.playing_row(row);
        if let QuickRow::Brightness | QuickRow::BlueLight = row {
            let (kind, now, max) = match row {
                QuickRow::Brightness => {
                    (HudKind::Brightness, self.state.brightness, BRIGHTNESS_MAX)
                }
                _ => (HudKind::BlueLight, self.state.blue_light, BLUE_LIGHT_MAX),
            };
            let to = match right {
                true => up(now, 1, max),
                false => now.saturating_sub(1),
            };
            self.set_level(kind, to);
            return;
        }
        if let QuickRow::Palette | QuickRow::GbPalette = row {
            let to = match right {
                true => self.state.gb_colors().next(),
                false => self.state.gb_colors().prev(),
            };
            self.state.set_gb_colors(to);
            self.palette_pending = Some(to);
            self.persist();
            return;
        }
        if let QuickRow::GbaBezel | QuickRow::GbBezel | QuickRow::GbcBezel = row {
            let platform = match row {
                QuickRow::GbaBezel => Platform::Gba,
                QuickRow::GbBezel => Platform::Gb,
                _ => Platform::Gbc,
            };
            self.cycle_bezel(platform, right);
            self.persist();
            return;
        }
        if row == QuickRow::Wallpaper {
            self.cycle_wallpaper(right);
            self.persist();
            return;
        }
        if row == QuickRow::Recents {
            self.state.show_recents = !self.state.show_recents;
            self.restock_recents();
            self.persist();
            return;
        }
        if row == QuickRow::PadLayout {
            if !self.controllers {
                return;
            }
            let value = !self.pad_faces_by_position;
            if let Some(root) = &self.root {
                if let Err(e) = crate::bluetooth::save_pad_faces(root, value) {
                    eprintln!("advance: controller layout: {e}");
                    return;
                }
            }
            self.pad_faces_by_position = value;
            return;
        }
        if row == QuickRow::ClockFormat || row == QuickRow::CarouselMotion {
            if row == QuickRow::ClockFormat {self.state.clock_12h=!self.state.clock_12h;}else{self.state.carousel_wheel=!self.state.carousel_wheel;}
            self.persist();return;
        }
        if row == QuickRow::CarouselSounds {
            self.state.carousel_sounds = !self.state.carousel_sounds;
            self.persist();
            return;
        }
        if row == QuickRow::BootAnimation {
            self.state.boot_animation = !self.state.boot_animation;
            self.persist();
            return;
        }
        if row == QuickRow::FavoriteSort {
            self.state.favorite_sort = self.state.favorite_sort.step(right);
            self.restock_favorites();
            self.persist();
            return;
        }
        if row == QuickRow::ShowTitles {
            let current = if !self.state.show_titles { 0 } else if self.state.clean_titles { 1 } else { 2 };
            let next = (current + if right { 1 } else { 2 }) % 3;
            self.state.show_titles = next != 0;
            self.state.clean_titles = next != 2;
            self.persist();
            return;
        }
        let s = &mut self.state;
        match row {
            QuickRow::FastForward => {
                let to = ff_next(s.ff_speed, right);
                if to == s.ff_speed {
                    return;
                }
                s.ff_speed = to;
            }
            QuickRow::FastForwardSound => s.ff_sound = !s.ff_sound,
            QuickRow::GbaColourCorrection => {
                s.colour_correction_gba = !s.colour_correction_gba;
                self.colour_pending = Some(self.colour_correction());
            }
            QuickRow::GbColourCorrection => {
                s.colour_correction_gb = !s.colour_correction_gb;
                self.colour_pending = Some(self.colour_correction());
            }
            QuickRow::GbcColourCorrection => {
                s.colour_correction_gbc = !s.colour_correction_gbc;
                self.colour_pending = Some(self.colour_correction());
            }
            QuickRow::GbaShader => {
                let to = s.shader_gba.step(&Shader::GBA, right);
                if to == s.shader_gba {
                    return;
                }
                s.shader_gba = to;
            }
            QuickRow::GbShader => {
                let to = s.shader_gb.step(&Shader::GB, right);
                if to == s.shader_gb {
                    return;
                }
                s.shader_gb = to;
            }
            QuickRow::GbcShader => {
                let to = s.shader_gbc.step(&Shader::GB, right);
                if to == s.shader_gbc {
                    return;
                }
                s.shader_gbc = to;
            }
            QuickRow::Rumble => s.rumble = !s.rumble,
            QuickRow::LeftStick => s.left_stick_dpad = !s.left_stick_dpad,
            QuickRow::AutoLoad => s.auto_load = !s.auto_load,
            QuickRow::EjectSave => s.eject_save = !s.eject_save,
            QuickRow::Turbo => s.turbo = !s.turbo,
            QuickRow::Rewind => s.rewind = !s.rewind,
            // Not a stored setting: (re)measure how the sensor is mounted, or cancel that.
            QuickRow::Tilt => {
                if let Some(sensor) = crate::motion::MotionSensor::installed() {
                    sensor.calibrate();
                }
                return;
            }
            QuickRow::Theme => s.appearance = s.appearance.toggle(),
            QuickRow::ShellColour => s.shell_colour = s.shell_colour.resolved(s.appearance.light()).step(right),
            QuickRow::WallpaperTint => s.wallpaper_tint = s.wallpaper_tint.step(right),
            QuickRow::ClockFormat | QuickRow::CarouselMotion | QuickRow::ScreenGeneral
            | QuickRow::PadLayout | QuickRow::ButtonTest
            | QuickRow::Brightness
            | QuickRow::BlueLight
            | QuickRow::PlayBrightness
            | QuickRow::PlayBlueLight
            | QuickRow::Wallpaper
            | QuickRow::Recents
            | QuickRow::ShowTitles
            | QuickRow::FavoriteSort
            | QuickRow::BootAnimation
            | QuickRow::CarouselSounds
            | QuickRow::Kids
            | QuickRow::DateTime
            | QuickRow::Bluetooth
            | QuickRow::Radio
            | QuickRow::About
            | QuickRow::Wifi | QuickRow::CartStudio
            | QuickRow::Achievements | QuickRow::PlayAchievements
            | QuickRow::SecurityPin | QuickRow::Updates | QuickRow::TimeZone | QuickRow::AutomaticTime
            | QuickRow::DisplaySchedule
            | QuickRow::GameDetails
            | QuickRow::PlayDetails
            | QuickRow::Scaling
            | QuickRow::FrameBlending
            | QuickRow::Reference
            | QuickRow::PlayReference
            | QuickRow::Screen
            | QuickRow::Game
            | QuickRow::Resume
            | QuickRow::UndoSave
            | QuickRow::UndoLoad
            | QuickRow::States
            | QuickRow::Screenshots
            | QuickRow::Settings
            | QuickRow::ExitGame
            | QuickRow::PlayScreen
            | QuickRow::PlayGameplay
            | QuickRow::PlaySound
            | QuickRow::Shader
            | QuickRow::ColourCorrection
            | QuickRow::Palette
            | QuickRow::GbPalette
            | QuickRow::ScreenGba
            | QuickRow::ScreenGbc
            | QuickRow::ScreenGb
            | QuickRow::GbBezel
            | QuickRow::GbcBezel
            | QuickRow::GbaBezel
            | QuickRow::Bezel
            | QuickRow::Power
            | QuickRow::SleepNow
            | QuickRow::ShutDown
            | QuickRow::LidClose
            | QuickRow::SleepTimeout
            | QuickRow::General
            | QuickRow::ShelfPrev
            | QuickRow::ShelfNext
            | QuickRow::ShelfFavorite
            | QuickRow::PlayControls
            | QuickRow::Shortcuts
            | QuickRow::GameUp
            | QuickRow::GameDown
            | QuickRow::GameLeft
            | QuickRow::GameRight
            | QuickRow::GameA
            | QuickRow::GameB
            | QuickRow::GameSelect
            | QuickRow::GameStart
            | QuickRow::GameL
            | QuickRow::GameR
            | QuickRow::GameTurboA
            | QuickRow::GameTurboB
            | QuickRow::ScSave
            | QuickRow::ScLoad
            | QuickRow::ScScreenshot
            | QuickRow::ScBrightUp
            | QuickRow::ScBrightDown
            | QuickRow::ScBlueDown
            | QuickRow::ScBlueUp
            | QuickRow::ScColour
            | QuickRow::ScPaletteBack
            | QuickRow::ScPaletteNext
            | QuickRow::ScShaderNext
            | QuickRow::ScShaderBack
            | QuickRow::ScFastForward
            | QuickRow::ScFastForwardToggle
            | QuickRow::ScRewind
            | QuickRow::ScNight
            | QuickRow::Controls
            | QuickRow::ControlsShelf
            | QuickRow::ControlsInGame => return,
        }
        self.persist();
    }

    pub fn apply_at(&mut self, action: Action, now: Millis) {
        self.clock = now as f64;
        self.apply(action);
    }

    fn step_shader(&mut self, right: bool) {
        if !matches!(self.phase, Phase::Inserting { .. } | Phase::Playing { .. }) {
            return;
        }
        let (shader, choices) = match self.playing_platform() {
            Platform::Gba => (&mut self.state.shader_gba, &Shader::GBA[..]),
            Platform::Gb => (&mut self.state.shader_gb, &Shader::GB[..]),
            Platform::Gbc => (&mut self.state.shader_gbc, &Shader::GB[..]),
        };
        *shader = shader.step(choices, right);
        let said = match *shader {
            Shader::Off => Toast::ShaderOff,
            Shader::Lcd3x => Toast::ShaderLcd3x,
            Shader::Grid => Toast::ShaderGrid,
            Shader::Dot => Toast::ShaderDot,
            Shader::Simpletex => Toast::ShaderSimpletex,
        };
        self.persist();
        self.hud.toast(said, self.now());
    }

    fn adjust(&mut self, action: Action) -> bool {
        if action == Action::MuteToggle {
            self.mute_toggle();
            return true;
        }
        if self.in_game_menu.is_some()
            && matches!(
                action,
                Action::ShaderNext
                    | Action::ShaderPrev
                    | Action::PaletteNext
                    | Action::PalettePrev
                    | Action::ColourCorrectionToggle
            )
        {
            return true;
        }
        if let Action::ShaderNext | Action::ShaderPrev = action {
            self.step_shader(action == Action::ShaderNext);
            return true;
        }
        if let Action::PaletteNext | Action::PalettePrev = action {
            if self.palette_live && matches!(self.phase, Phase::Playing { .. }) {
                let to = match action {
                    Action::PalettePrev => self.state.gb_colors().prev(),
                    _ => self.state.gb_colors().next(),
                };
                self.state.set_gb_colors(to);
                self.palette_pending = Some(to);
                self.persist();
                self.hud.toast(Toast::Palette(to), self.now());
            }
            return true;
        }
        if action == Action::ColourCorrectionToggle {
            let row = match self.playing_platform() {
                Platform::Gba => QuickRow::GbaColourCorrection,
                Platform::Gb => QuickRow::GbColourCorrection,
                Platform::Gbc => QuickRow::GbcColourCorrection,
            };
            self.change_setting(row, true);
            let said = match self.colour_correction() {
                true => Toast::ColourOn,
                false => Toast::ColourOff,
            };
            self.hud.toast(said, self.now());
            return true;
        }
        let s = &self.state;
        // A press out of mute starts from silence: up is the smallest step, not the volume as
        // it was muted plus a step, which came back loud after a while of quiet. Only the
        // mute chord again brings back the volume as it was.
        let heard = if self.muted() { 0 } else { self.level().min(self.kid_volume_limit()) };
        let (kind, value) = match action {
            Action::BrightnessUp => (HudKind::Brightness, up(s.brightness, 1, BRIGHTNESS_MAX)),
            Action::BrightnessDown => (HudKind::Brightness, s.brightness.saturating_sub(1)),
            Action::BlueLightUp => (HudKind::BlueLight, up(s.blue_light, 1, BLUE_LIGHT_MAX)),
            Action::BlueLightDown => (HudKind::BlueLight, s.blue_light.saturating_sub(1)),
            Action::VolumeUp => (
                HudKind::Volume,
                up(
                    heard,
                    VOLUME_STEP,
                    VOLUME_MAX.min(self.kid_volume_limit()),
                ),
            ),
            Action::VolumeDown => (HudKind::Volume, heard.saturating_sub(VOLUME_STEP)),
            _ => return false,
        };
        if kind == HudKind::Volume {
            self.remember_volume();
        }
        let unmuted = kind == HudKind::Volume && std::mem::take(self.muted_mut());
        let moved = self.set_level(kind, value);
        let (shown, now) = (self.hud_value(kind, value), self.now());
        self.hud.show(kind, shown, self.muted(), now);
        if unmuted && !moved {
            self.persist_soon();
        }
        true
    }

    fn set_level(&mut self, kind: HudKind, value: u8) -> bool {
        let level = match kind {
            HudKind::Brightness => &mut self.state.brightness,
            HudKind::BlueLight => &mut self.state.blue_light,
            HudKind::Volume if self.usb_active => &mut self.state.volume_usb,
            HudKind::Volume if self.bluetooth_connected => self.state.volume_bt.get_or_insert(0),
            HudKind::Volume if self.local_headphones() => &mut self.state.volume_hp,
            HudKind::Volume => &mut self.state.volume,
            HudKind::Rewind => return false,
        };
        let moved = *level != value;
        *level = value;
        if let (HudKind::Brightness, Some(power)) = (kind, &mut self.power) {
            power.set_backlight(value + 1);
        }
        if moved && matches!(kind, HudKind::Brightness | HudKind::BlueLight) {
            self.display_settings
                .remember(self.state.brightness, self.state.blue_light);
            self.save_display();
        }
        if moved {
            self.persist_soon();
        }
        moved
    }

    pub fn night_mode(&self) -> bool {
        self.display_settings.night
    }

    fn save_display(&mut self) {
        if let Some(root) = &self.root {
            let result = self.display_settings.save(root);
            self.card_writes.wrote("display.txt", &result);
        }
    }

    fn utc_clock_valid(&self) -> bool { self.utc_secs() >= CLOCK_FLOOR }

    fn sync_display_schedule(&mut self) {
        if !self.state.clock_set || !self.utc_clock_valid() || self.shutting_down()
            || matches!(self.phase, Phase::Doze { .. }) { return; }
        let wall = self.wall_secs();
        let expired = self.display_settings.override_until.is_some() && !self.display_settings.overridden(wall);
        if expired { self.display_settings.override_until = None; }
        if let Some(night) = self.display_settings.scheduled_night(wall) {
            if night != self.display_settings.night { self.set_night(night); }
            else if expired { self.save_display(); }
        } else if expired { self.save_display(); }
    }

    fn toggle_night(&mut self) {
        self.display_settings.override_until = (self.display_settings.schedule && self.state.clock_set && self.utc_clock_valid())
            .then(|| self.display_settings.next_change(self.wall_secs()));
        self.set_night(!self.display_settings.night);
    }

    fn set_night(&mut self, night: bool) {
        self.display_settings
            .remember(self.state.brightness, self.state.blue_light);
        self.display_settings.night = night;
        let (brightness, warmth) = self.display_settings.current();
        self.state.brightness = brightness;
        self.state.blue_light = warmth;
        if let Some(power) = &mut self.power {
            power.set_backlight(brightness + 1);
        }
        self.save_display();
        self.persist_soon();
        self.hud.toast(
            if self.night_mode() {
                Toast::NightOn
            } else {
                Toast::NightOff
            },
            self.now(),
        );
    }

    fn remember_volume(&mut self) {
        if self.vol_before.len() == 2 {
            self.vol_before.remove(0);
        }
        self.vol_before
            .push((self.level(), self.muted(), self.now()));
    }

    fn mute_toggle(&mut self) {
        let now = self.now();
        if let Some((volume, muted, _)) = self
            .vol_before
            .iter()
            .find(|(_, _, at)| now.saturating_sub(*at) <= MUTE_CHORD_MS)
            .copied()
        {
            *self.level_mut() = volume;
            *self.muted_mut() = muted;
        }
        self.vol_before.clear();
        let muted = !self.muted();
        *self.muted_mut() = muted;
        self.hud
            .show(HudKind::Volume, self.feedback_volume(), muted, now);
        self.persist_soon();
    }

    fn hud_value(&self, kind: HudKind, value: u8) -> u8 {
        match kind {
            HudKind::Volume => self.feedback_volume(),
            _ => value,
        }
    }

    pub fn show_rewind(&mut self, fill: u8) {
        let now = self.now();
        self.hud.show(HudKind::Rewind, fill, false, now);
    }

    pub fn hide_rewind(&mut self) {
        self.hud.release_rewind();
    }

    pub fn set_ff(&mut self, ff: FfState) {
        self.hud.set_ff(ff);
    }

    pub fn ff_badge(&self) -> Option<Icon> {
        self.hud.badge()
    }

    pub fn blue_light(&self) -> u8 {
        self.display_schedule.as_ref().and_then(|m|m.warmth_preview()).unwrap_or(self.state.blue_light)
    }

    pub fn brightness(&self) -> u8 {
        self.state.brightness
    }

    pub fn volume(&self) -> u8 {
        self.level().min(self.kid_volume_limit())
    }

    fn level(&self) -> u8 {
        if self.usb_active {
            self.state.volume_usb
        } else if self.bluetooth_connected {
            self.state.volume_bt.unwrap_or(0)
        } else if self.local_headphones() {
            self.state.volume_hp
        } else {
            self.state.volume
        }
    }

    fn level_mut(&mut self) -> &mut u8 {
        if self.usb_active {
            &mut self.state.volume_usb
        } else if self.bluetooth_connected {
            self.state.volume_bt.get_or_insert(0)
        } else if self.local_headphones() {
            &mut self.state.volume_hp
        } else {
            &mut self.state.volume
        }
    }

    pub fn muted(&self) -> bool {
        if self.usb_active {
            self.state.muted_usb
        } else if self.bluetooth_connected {
            self.state.muted_bt
        } else if self.local_headphones() {
            self.state.muted_hp
        } else {
            self.state.muted
        }
    }

    fn muted_mut(&mut self) -> &mut bool {
        if self.usb_active {
            &mut self.state.muted_usb
        } else if self.bluetooth_connected {
            &mut self.state.muted_bt
        } else if self.local_headphones() {
            &mut self.state.muted_hp
        } else {
            &mut self.state.muted
        }
    }

    pub fn bluetooth_volume_address(&self) -> Option<&str> {
        if self.bluetooth_connected && !self.usb_active {
            self.bluetooth_route.as_deref()
        } else {
            None
        }
    }

    /// The headset's own buttons changed its volume. Turned up while slot is muted, it unmutes
    /// at the headset's volume: slot set that to silence when it muted.
    pub fn observe_bluetooth_volume(&mut self, level: u8) {
        if self.bluetooth_volume_address().is_none() || self.feedback_volume() == level {
            return;
        }
        if self.muted() {
            if level == 0 {
                return;
            }
            self.state.muted_bt = false;
        }
        self.state.volume_bt = Some(level.min(self.kid_volume_limit()));
        self.vol_before.clear();
        self.persist_soon();
        let now = self.now();
        self.hud
            .show(HudKind::Volume, self.feedback_volume(), self.muted(), now);
    }

    /// The user's level, independent of a parent menu temporarily silencing gameplay.
    pub fn feedback_volume(&self) -> u8 {
        if self.muted() { 0 } else { self.volume() }
    }

    pub fn output_volume(&self) -> u8 {
        if self.kid_menu.is_some() && !self.shutting_down() { 0 }
        else { self.feedback_volume() }
    }

    pub fn hud_icon(&self) -> Icon {
        self.hud.glyph()
    }

    pub fn now(&self) -> Millis {
        self.clock as Millis
    }

    fn flick(&mut self, step: fn(&mut Polaroids)) {
        if let Some(p) = &mut self.polaroids {
            step(p);
        }
    }

    pub fn update(&mut self, dt: f32) {
        if let Some(menu)=&mut self.display_schedule {if menu.twelve!=self.state.clock_12h {menu.twelve=self.state.clock_12h;menu.face=None;}}
        if let Some(menu)=&mut self.kid_menu {if menu.twelve!=self.state.clock_12h {menu.twelve=self.state.clock_12h;menu.face=None;}}
        if let Phase::SetClock{picker,..}=&mut self.phase {picker.set_twelve(self.state.clock_12h);}
        for (_,shelf) in &mut self.shelves {shelf.wheel=self.state.carousel_wheel;}
        self.clock += dt as f64 * 1000.0;
        let repeated = self.kid_menu.as_mut().and_then(|menu| menu.update(dt));
        if let Some(action) = repeated { self.kid_input(action); }
        if self.favorite_removal.is_some() && !self.favorite_removal_pending() {
            self.favorite_removal = None;
        }
        if self.name_pending && self.shelf_platform.face.is_some() {
            self.name_pending = false;
            self.shelf_named = Some(self.now());
        }
        self.timers();
        self.poll_link();
        let now = self.now();
        let ready = self.core_faces_ready();
        if let Some(picker) = &mut self.core_picker {
            if picker.waiting() && (ready || picker.waited(now) >= FACES_WAIT_MS) {
                picker.start(now);
            }
        }
        if self.core_picker.is_some_and(|p| p.finished(now)) {
            self.core_picker = None;
            if std::mem::take(&mut self.studio_after_picker) && !self.shutting_down() && matches!(self.phase,Phase::Shelf) {
                self.open_studio();
            }
        }
        if !matches!(self.phase,Phase::Shelf) || self.shutting_down() {self.studio_after_picker=false;}
        if !self.on_shelf() {
            self.shelf_mut().release_hold();
        }
        if matches!(self.phase,Phase::QuickMenu{..}|Phase::About|Phase::SetClock{..}) {self.shelf_mut().update(dt);}
        let mut touched = false;
        let at = self.shelf_at;
        let next = match &mut self.phase {
            Phase::Shelf => {
                let shelf = &mut self.shelves[at].1;
                let before = shelf.scroll.round() as i32;
                shelf.tick(now);
                shelf.update(dt);
                if self.state.carousel_sounds
                    && before != shelf.scroll.round() as i32
                    && self.bluetooth.is_none()
                    && self.core_picker.is_none()
                    && self.favorite_departure.is_none()
                    && !self.powering_off
                    && !self.restarting
                    && self.click_at.is_none_or(|at| now.saturating_sub(at) >= 35)
                    && self.sfx.is_none()
                {
                    self.click_variant = (self.click_variant + 1) % 5;
                    self.sfx = Some(Sfx::Cartridge(self.click_variant));
                    self.click_at = Some(now);
                }
                None
            }
            Phase::Inserting {
                cart,
                t,
                core_ready,
                resumed,
                ..
            } => {
                let was = *t;
                *t += dt;
                let at = SEATED_AT - Sfx::Insert.lead();
                touched = !*resumed && was < at && *t >= at;
                (*t >= INSERT_S && *core_ready).then(|| Phase::Playing {
                    cart: std::mem::take(cart),
                })
            }
            Phase::Ejecting { t, .. } => {
                if self.screen <= 0.0 {
                    let was = *t;
                    *t += dt;
                    let at = -Sfx::Eject.lead();
                    touched = was < at && *t >= at;
                }
                (*t >= EJECT_S).then_some(Phase::Shelf)
            }
            _ => None,
        };
        if touched {
            self.sfx = Some(match self.phase {
                Phase::Ejecting { .. } => Sfx::Eject,
                _ => Sfx::Insert,
            });
        }
        if let Some(phase) = next {
            self.phase = phase;
            self.refused_from = None;
            let seated = match &self.phase {
                Phase::Playing { cart } => Some(cart.clone()),
                _ => None,
            };
            // Show this when gameplay starts, so loading cannot use up the
            // indicator's display time. Zero volume is silent too, even unmuted.
            if seated.is_some() && self.output_volume() == 0 {
                self.hud.show(HudKind::Volume, 0, self.muted(), now);
            }
            if seated.is_none() {
                self.link_loaded = None;
            }
            self.record_cart(seated);
        }
        self.step_screen(dt);
        self.step_footer(dt);
        let about = matches!(self.phase, Phase::About);
        self.about_motion.update(about, dt);
        // Keep General's live selection and scroll while About uses its own
        // spring. A quick Back/reopen never creates a frozen outgoing page.
        let custom = self.custom_menu_key().filter(|key| *key != 5000);
        let menu = if about { Some(QuickRow::About) } else {
            self.quick_menu().or_else(|| self.in_game_menu_shown()).or_else(|| custom.map(|_| QuickRow::Kids))
        };
        let hidden = if menu.is_none() { Vec::new() } else if self.quick_menu().is_some() || (about && self.settings_return_game.is_none()) { self.hidden_rows() } else { self.in_game_hidden() };
        let on = menu.filter(|r| r.toggle()).and_then(|r| self.quick_value(r))
            .map(|v| matches!(v, QuickValue::On | QuickValue::Show));
        let selection=self.studio.as_ref().and_then(|m|m.focus_info()).or_else(||self.network.as_ref().filter(|m|m.visible).map(|m|m.focus_info())).or_else(||self.kid_menu.as_ref().and_then(|m|m.focus_info())).or_else(||self.display_schedule.as_ref().map(|m|m.focus_info())).or_else(||self.bluetooth.as_ref().map(|m|{let(s,_,first,_)=m.scroll_info();(s,first)}));
        self.menu_motion.update_page_at(menu, &hidden, on, custom, selection, dt);
        self.menu_title_motion.borrow_mut().advance(dt);self.menu_hint_motion.borrow_mut().advance(dt);
        if let Some(menu)=&self.kid_menu {self.kid_surface.update(menu.in_game_card(),dt);}else{self.kid_surface.advance(dt);}
        self.kid_meter_motion.update(self.kid_menu.as_ref().and_then(|m|m.remaining_meter()).is_some(),dt);
        self.switch_motion.update(&self.visible_custom_switches(),dt);
        let volume=self.volume();if let Some(menu)=&mut self.bluetooth {menu.current_volume=volume;}
        let sliders=self.visible_custom_sliders();
        let global=[slot_ui::MenuSlider{width:slot_ui::MENU_SLIDER_W,span:slot_ui::MENU_SLIDER_SPAN,id:1,fraction:self.state.brightness as f32/9.0,y:0.0},slot_ui::MenuSlider{width:slot_ui::MENU_SLIDER_W,span:slot_ui::MENU_SLIDER_SPAN,id:2,fraction:self.state.blue_light as f32/9.0,y:0.0}];
        self.slider_motion.update(sliders.iter().chain(global.iter()),dt);
        let rect=self.picker().map(|p|p.field_rect(self.canvas()));self.clock_motion.update(rect,dt);
        let status_key = u8::from(self.bluetooth_active() || self.wired_audio_active() || self.usb_active)
            | (u8::from(self.muted() || self.volume() == 0) << 1)
            | (u8::from(self.kids.active)<<2)
            | (u8::from(self.radio_indicator.is_some())<<3)
            | (u8::from(self.controllers)<<4)
            | (u8::from(self.wifi_indicator.is_some())<<5);
        self.status_motion.update(status_key, dt);
    }

    fn step_screen(&mut self, dt: f32) {
        self.blank_s = match self.blank_panel() {
            Some(_) => self.blank_s + dt,
            None => 0.0,
        };
        let lit = matches!(self.phase, Phase::Playing { .. } | Phase::Polaroids { .. })
            || self.settings_return_game.is_some() || self.powering_up();
        let step = if lit {
            dt / POWER_ON_S
        } else {
            -dt / if matches!(self.phase,Phase::Ejecting{..}) {self.eject_close_s}else{POWER_OFF_S}
        };
        self.screen = (self.screen + step).clamp(0.0, 1.0);
        let docked = matches!(
            self.phase,
            Phase::Shelf | Phase::Inserting { .. } | Phase::Ejecting { .. }
        );
        let sliding = matches!(
            self.phase,
            Phase::Inserting { .. }
                | Phase::Playing { .. }
                | Phase::Polaroids { .. }
                | Phase::Ejecting { .. }
        );
        let reach = if sliding { dt / POWER_ON_S } else { 1.0 };
        self.lift = match docked {
            true => (self.lift - reach).max(0.0),
            false => (self.lift + reach).min(1.0),
        };
    }

    fn step_footer(&mut self, dt: f32) {
        let shown = match &self.phase {
            Phase::Playing { .. } => self.in_game_menu_shown(),
            // The carousel already holds this strip, so the menu does not slide it.
            Phase::QuickMenu { row } => {
                self.footer = 1.0;
                self.footer_motion.snap(true);
                self.footer_row = Some(*row);
                return;
            }
            Phase::Ejecting { .. } => {
                self.footer_motion.update(true,dt);
                self.footer=self.footer_motion.value();
                self.footer_row=None;
                return;
            }
            Phase::About | Phase::SetClock { .. } if self.settings_return_game.is_some() => self.in_game_menu,
            _ => {
                self.footer = 0.0;
                self.footer_motion.snap(false);
                self.footer_row = None;
                return;
            }
        };
        if let Some(row) = shown {
            self.footer_row = Some(row);
        }
        self.footer_motion.update(shown.is_some(),dt);
        self.footer=self.footer_motion.value();
        if self.footer == 0.0 {
            self.footer_row = None;
        }
    }

    fn menu_footer_offset(&self) -> f32 {
        (1.0 - self.footer) * MOUTH_H
    }

    /// The carousel strip shares this canvas, so the picture scales in the space above it.
    /// A 4:3 game frame is a different canvas; its close keeps the full-frame scale.
    fn footer_on_carousel_canvas(&self) -> bool {
        !self.framed_panel() || !self.shows_game()
    }

    pub fn screen_footer(&self) -> f32 {
        if matches!(self.phase, Phase::Ejecting { .. })
            && self.screen > 0.0
            && self.footer_on_carousel_canvas()
        {
            MOUTH_H * ease(self.footer)
        } else {
            0.0
        }
    }

    pub fn set_panel(&mut self, panel: (u32, u32)) {
        self.panel = panel;
    }

    pub fn wallpaper_size(&self) -> (u32, u32) {
        (Canvas::of(self.panel).w as u32, OUT_H)
    }

    pub fn game_bezel_size(&self) -> (u32, u32) {
        match slot_gfx::framed(self.panel) {
            true => self.panel,
            false => (OUT_W, OUT_H),
        }
    }

    pub fn shows_game(&self) -> bool {
        if matches!(self.phase, Phase::Playing { .. }) && self.in_game_menu_shown().is_some() {
            return false;
        }
        if self.powering_up() {
            return true;
        }
        match &self.phase {
            Phase::Playing { .. } | Phase::Polaroids { .. } => true,
            Phase::Ejecting { .. } => self.overlay_slide() > 0.0,
            Phase::Doze { cart } => cart.is_some(),
            _ => false,
        }
    }

    pub fn canvas(&self) -> Canvas {
        Canvas::of(self.panel)
    }

    pub fn set_sp_strip(&mut self, tex: Option<TexId>) {
        self.sp_strip = tex;
    }

    fn draw_sp_strip(&self, out: &mut Vec<Draw>) {
        let exiting=matches!(self.phase,Phase::Ejecting{..}) && self.eject_strip;
        let slide=if exiting {ease(self.screen)}else{self.overlay_slide()};
        let shown=(self.shows_game() || exiting) && self.sp_frame() && self.framed_panel() && slide>0.0;
        let Some(tex) = self.sp_strip.filter(|_| shown) else {
            return;
        };
        let canvas = self.canvas();
        let drop =
            slot_gfx::lifted_rect(self.panel, slide).1 as f32 * canvas.h / self.panel.1 as f32;
        out.push(Draw::Tex {
            x: 0.0,
            y: drop,
            w: canvas.w,
            h: canvas.h,
            tex,
            alpha: 1.0,
        });
    }

    pub fn overlay_slide(&self) -> f32 {
        match &self.phase {
            Phase::Ejecting { t, .. } => ((-t - (EJECT_HOLD_S - POWER_ON_S)) / POWER_ON_S)
                .clamp(0.0, 1.0)
                .min(self.eject_overlay),
            Phase::Playing { .. } | Phase::Polaroids { .. } | Phase::Doze { cart: Some(_) } => {
                self.lift
            }
            _ => 0.0,
        }
    }

    fn framed_panel(&self) -> bool {
        slot_gfx::framed(self.panel)
    }

    fn draw_powering(&self, out: &mut Vec<Draw>) {
        out.push(Draw::Rect {
            x: 0.0,
            y: 0.0,
            w: self.canvas().w,
            h: OUT_H as f32,
            colour: [0.0, 0.0, 0.0, 1.0],
        });
        if self.panel_lit() && self.screen > 0.0 {
            out.push(Draw::Game);
        }
    }

    fn powering_up(&self) -> bool {
        matches!(self.phase, Phase::Inserting { t, resumed: false, .. } if t >= INSERT_S)
    }

    pub fn blank_panel(&self) -> Option<[u8; 3]> {
        let waiting = self.powering_up()
            || (matches!(self.phase, Phase::Playing { .. }) && self.blank_s > 0.0);
        if self.game_ready || !waiting {
            return None;
        }
        let lit = match self.playing_platform() {
            Platform::Gb => [0x9b, 0xa5, 0x82],
            _ => [0xe6, 0xe4, 0xda],
        };
        let k = (self.blank_s / BLANK_WARM_S).min(1.0);
        let level = BLANK_DIM + (1.0 - BLANK_DIM) * (1.0 - (1.0 - k) * (1.0 - k));
        Some(lit.map(|c| (c as f32 * level) as u8))
    }

    fn panel_lit(&self) -> bool {
        self.game_ready || self.blank_panel().is_some()
    }

    pub fn screen_power(&self) -> f32 {
        self.screen
    }

    pub fn set_game_ready(&mut self, ready: bool) {
        self.tick_play_history();
        self.game_ready = ready;
        self.tick_play_history();
    }

    pub fn game_ready(&self) -> bool {
        self.game_ready
    }

    pub fn game_visible(&self) -> bool {
        self.panel_lit() && self.screen > 0.0
    }

    /// Startup credential prompts wait for the boot intro and other modal pages.
    pub fn open_studio(&mut self) {
        if self.kids.active || self.studio.is_some() || self.link_active() || self.seated_cart().is_some() {return;}
        let Some(root)=self.root.clone() else {return;};
        let Some(cart)=self.shelf().carts.get(self.shelf().index).cloned() else {return;};
        if self.network.as_mut().is_some_and(|m|!m.local_files_ready()) {return;}
        let wifi=self.network.as_ref().is_some_and(|m|m.wifi_connected());
        self.play_held=None;self.shelf_mut().release_hold();
        let mut menu=crate::studio_menu::Menu::new(root,cart,wifi);
        menu.source_rect=Some(self.shelf().selected_rect(self.canvas()));
        self.studio=Some(menu);
    }
    pub fn cart_appearance_revision(&self) -> u64 {self.cart_appearance_revision}
    fn invalidate_core_appearance(&mut self) {
        self.cart_appearance_revision=self.cart_appearance_revision.wrapping_add(1);
        self.core_faces_stem=None;
    }
    fn update_cart_appearance(&mut self,cart:&Cart) {
        self.invalidate_core_appearance();
        for c in &mut self.catalog {if c.platform==cart.platform && c.stem==cart.stem {*c=cart.clone();}}
        for (_,shelf) in &mut self.shelves {for i in 0..shelf.carts.len() {
            if shelf.carts[i].platform==cart.platform && shelf.carts[i].stem==cart.stem {
                shelf.carts[i]=cart.clone();self.orphaned.extend(shelf.take_face(i));self.orphaned.extend(shelf.take_interior(i));
            }
        }}
    }

    pub fn startup_network(&mut self) {
        if (self.kids.active && !self.network.as_ref().is_some_and(|m|m.requires_startup_lock())) || self.link_active() || self.kid_menu.is_some()
            || self.bluetooth.is_some() || self.display_schedule.is_some()
            || !matches!(self.phase, Phase::Shelf | Phase::Playing { .. }) {
            return;
        }
        if let Some(menu)=self.network.as_mut().filter(|m|!m.visible) { menu.startup(); }
    }

    /// Says when a motion sensor for tilt games is plugged in or pulled out.
    fn watch_tilt_sensor(&mut self) {
        let Some(sensor) = crate::motion::MotionSensor::installed() else {
            return;
        };
        let present = sensor.status() != crate::motion::MotionStatus::Missing;
        if present == self.tilt_present {
            return;
        }
        self.tilt_present = present;
        if !self.shutting_down() {
            let toast = if present { Toast::TiltConnected } else { Toast::TiltDisconnected };
            let now = self.now();
            self.hud.toast(toast, now);
        }
    }

    pub fn tick_ms(&mut self, now: Millis) {
        self.clock = self.clock.max(now as f64);
        self.timers();
    }

    pub fn set_net_time_source(&mut self,source:crate::net_time::Source) {self.net_time=crate::net_time::NetTime::new(source);}
    fn step_net_time(&mut self) {
        let ready=!self.shutting_down() && !matches!(self.phase,Phase::Doze{..}|Phase::SetClock{..})
            && self.network.as_ref().is_some_and(|m|m.automatic_time_ready());
        let Some(utc)=self.net_time.step(ready,self.now()) else {return;};
        if !(1_577_836_800..4_102_444_800).contains(&utc) {return;}
        let drift=utc.abs_diff(self.utc_secs());
        if let Some(power)=&mut self.power {if drift>=2 {power.set_clock_in_background(utc);}}
        if !self.state.clock_set {self.state.clock_set=true;self.persist();}
    }

    fn timers(&mut self) {
        self.watch_tilt_sensor();
        // the lid stayed shut after the TV was unplugged: now it acts as set
        if self.lid_wait.is_some_and(|at| self.now() >= at) {
            self.lid_wait = None;
            if !self.shutting_down() {
                self.close_lid_now();
            }
        }
        #[cfg(feature = "device")]
        if let Some(root) = self.root.as_deref() {
            let online = !self.kids.active && !self.shutting_down() && !self.link_active()
                && !matches!(self.phase, Phase::Doze { .. } | Phase::SetClock { .. })
                && self.network.as_ref().is_some_and(|m| m.wifi_connected());
            if self.shell_logos.step(root, online, self.now()) {
                self.invalidate_core_appearance();
                if let Some(menu) = &mut self.studio { menu.refresh_shell(); }
                for (_, shelf) in &mut self.shelves {
                    for i in 0..shelf.carts.len() { self.orphaned.extend(shelf.take_face(i)); }
                }
            }
        }
        let studio_now=self.now();
        if let Some(menu)=&mut self.studio {menu.update_at(studio_now);}
        if let Some(cart)=self.studio.as_mut().and_then(|m|m.take_saved()) {self.update_cart_appearance(&cart);}
        if self.studio.as_ref().is_some_and(|m|!m.visible&&!m.busy()) {self.studio=None;}
        let sharing_allowed=!self.kids.active && !self.shutting_down() && !self.link_active() && self.studio.is_none() && matches!(self.phase,Phase::Shelf|Phase::QuickMenu{..}|Phase::About|Phase::SetClock{..});
        if let Some(network)=&mut self.network {network.set_sharing_allowed(sharing_allowed);}
        let linking=self.link_active();
        if let Some(network) = &mut self.network {if linking{network.suspend_for_link();}network.set_battery(self.battery);network.update();
            if network.take_parent_authenticated() {if let Some(menu)=&mut self.kid_menu {menu.authorize_device_pin();}}
            if network.take_parent_cancelled() {if let Some(menu)=&mut self.kid_menu {menu.cancel_device_pin();}if self.kid_menu.as_ref().is_some_and(|m|!m.visible) {self.kid_menu=None;}}}
        if self.network.as_mut().is_some_and(|m|m.take_update_restart()) {self.begin_restart();}
        if matches!(self.phase,Phase::Shelf|Phase::QuickMenu{..}) && self.studio.is_none() {
            if let Some(carts)=self.network.as_mut().and_then(|m|m.take_shared_snapshot()) {
                self.catalog=carts;self.apply_kid_scope();
            }
        }
        self.step_net_time();
        self.sync_display_schedule();
        self.tick_play_history();
        self.tick_kid_policy();
        if self.power_click_at.is_some_and(|at| self.now() >= at) {
            self.power_click_at = None;
            self.sfx = Some(Sfx::PowerSwitch);
        }
        if self
            .favorite_departure
            .is_some_and(|since| self.now().saturating_sub(since) as f32 >= SEATED_AT * 1000.0)
        {
            self.finish_favorite_departure();
        }
        if let Some(probe) = &self.bluetooth_probe {
            match probe.try_recv() {
                Ok(supported) => {
                    self.bluetooth_supported = supported;
                    if let Some(menu) = &mut self.bluetooth {
                        menu.set_available(supported);
                    }
                    self.bluetooth_probe = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.bluetooth_probe = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(menu) = &mut self.bluetooth {
            menu.poll();
            menu.refresh();
            self.disconnect_volume = menu.disconnect_volume;
                self.pause_on_disconnect = menu.pause_on_disconnect;
        }

        self.play_hold();
        self.repeat_held_dir();
        self.take_shot_list();
        if self.shot_writer.take_failures() > 0 {
            self.hud.toast(Toast::ShotFailed, self.now());
        }
        let (now, canvas) = (self.now(), self.canvas());
        if let Some(v) = &mut self.shot_viewer {
            v.tick(now, canvas);
        }
        let offer = self.undo_label();
        if let Some(p) = &mut self.polaroids {
            p.set_undo(offer);
        }
        if let Some(row @ (QuickRow::UndoSave | QuickRow::UndoLoad)) = self.in_game_menu {
            if self.in_game_hidden().contains(&row) {
                self.in_game_menu = Some(QuickRow::Resume);
            }
        }
        if self.doze_expired() {
            self.on_doze_timeout();
        }
        self.settle_loading_mark();
        if self.now() >= self.autosave_at.min(self.resume_at) {
            self.autosave();
        }
        if self.now() >= self.card_check_at {
            self.card_check_at = self.now() + CARD_CHECK_MS;
            self.card_read_only = self.power.as_ref().is_some_and(|p| p.card_read_only());
        }
        let failing = self.card_writes.failing() || self.card_read_only;
        if failing != self.hud.alarmed() {
            eprintln!(
                "advance: card: alarm {} (read-only {})",
                if failing { "on" } else { "off" },
                self.card_read_only
            );
            self.log_card(failing);
        }
        self.hud.set_alarm(failing, self.now());
        self.hud
            .set_alarm_toast(match (self.repair_possible(), self.charged_to_repair()) {
                (true, true) => Toast::CardRepair,
                (true, false) => Toast::CardRepairCharge,
                (false, _) => Toast::CardUnwritable,
            });
        if self.now() >= self.battery_at {
            self.battery_at = self.now() + BATTERY_POLL_MS;
            self.battery = self.power.as_ref().and_then(|p| p.battery());
            if let Some(b) = self.battery {
                self.on_battery(b);
            }
        }
        if self.now() >= self.headphones_at {
            self.headphones_at = self.now() + HEADPHONES_POLL_MS;
            let on = self.power.as_ref().is_some_and(|p| p.headphones());
            if on != self.headphones {
                self.headphones = on;
                if !on && !self.bluetooth_connected && !self.usb_active {
                    self.pause_after_disconnect();
                    self.apply_disconnect_volume(false);
                    let toast = if self.disconnect_volume == 0 { Toast::HeadphonesDisconnectedSilent } else { Toast::HeadphonesDisconnected };
                    self.hud.toast(toast, self.now());
                }
                self.hud.set_headphones(on);
                if let Some(menu) = &mut self.bluetooth {
                    menu.wired = on;
                }
                let now = self.now();
                self.hud
                    .show(HudKind::Volume, self.feedback_volume(), self.muted(), now);
            }
        }
        if self.now() >= self.charge_at {
            self.charge_at = self.now() + CHARGE_POLL_MS;
            if let (Some(power), Some(b)) = (self.power.as_ref(), self.battery.as_mut()) {
                b.charge = power.charge();
            }
            if let Some(b)=self.battery {self.on_battery(b);}
            let state = self.led_state();
            self.set_led(state);
        }
        if let Some(GameMenu::Linked {
            since,
            opened: false,
            ..
        }) = self.game_menu
        {
            if self.now().saturating_sub(since) >= LINKED_HOLD_MS {
                self.game_menu = None;
            }
        }
        if let Some(GameMenu::Unplug { since, .. }) = self.game_menu {
            if self.now().saturating_sub(since) >= UNPLUG_HOLD_MS {
                self.game_menu = None;
            }
        }
        if let Some(at) = self.link.as_ref().and_then(|s| s.lost_at) {
            if self.now().saturating_sub(at) >= LINK_LOST_MS {
                self.end_link();
            }
        }
    }

    pub fn led_state(&self) -> LedState {
        let Some(b) = self.battery else {
            return LedState::Running;
        };
        match b.charge {
            Charge::Charging => LedState::Charging,
            Charge::Full => LedState::Charged,
            _ if b.percent <= BATTERY_LOW => LedState::Low,
            _ => LedState::Running,
        }
    }

    fn set_led(&mut self, state: LedState) {
        if self.shutting_down() && state != LedState::Off {
            return;
        }
        if self.last_led == Some(state) {
            return;
        }
        self.last_led = Some(state);
        if let Some(power) = self.power.as_mut() {
            power.set_led(state);
        }
    }

    fn restock_recents(&mut self) {
        let carts: Vec<Cart> = match self.state.show_recents {
            true => self
                .state
                .recents
                .iter()
                .filter_map(|r| {
                    self.carts()
                        .find(|c| c.platform == r.platform && c.stem == r.stem)
                })
                .cloned()
                .collect(),
            false => Vec::new(),
        };
        self.restock(RECENTS_AT, carts);
        self.mark_stars();
        self.mark_kid_approved();
    }

    fn restock_favorites(&mut self) {
        let mut carts: Vec<Cart> = self
            .carts()
            .filter(|c| self.state.is_favorite(c.platform, &c.stem))
            .cloned()
            .collect();
        self.play_history.sort(&mut carts, self.state.favorite_sort);
        let index = self.shelves[FAVORITES_AT].1.index;
        let selected = self.shelves[FAVORITES_AT].1.carts.get(index).map(|c| (c.platform, c.stem.clone()));
        self.restock(FAVORITES_AT, carts);
        let shelf = &mut self.shelves[FAVORITES_AT].1;
        if self.shelf_at == FAVORITES_AT && !shelf.carts.is_empty() {
            let keep = selected.and_then(|(p, stem)| shelf.carts.iter().position(|c| c.platform == p && c.stem == stem));
            shelf.select(keep.unwrap_or(index.min(shelf.carts.len() - 1)));
        }
        self.mark_stars();
        self.mark_kid_approved();
    }

    fn restock(&mut self, at: usize, carts: Vec<Cart>) {
        let stocked = &self.shelves[at].1.carts;
        if stocked.len() == carts.len()
            && stocked
                .iter()
                .zip(&carts)
                .all(|(a, b)| a.platform == b.platform && a.stem == b.stem)
        {
            return;
        }
        let old = self.shelves[at].1.restock(carts);
        self.orphaned.extend(old);
        let empty = self.shelves[at].1.carts.is_empty();
        if self.shelf_at == at && empty {
            self.shelf_at = self.next_shelf(1).unwrap_or(0);
        }
    }

    pub fn favorite_removal_pending(&self) -> bool {
        self.favorite_removal.as_ref().is_some_and(|p| {
            matches!(self.phase, Phase::Shelf)
                && self.core_picker.is_none()
                && p.shelf == self.shelf_at
                && self.now().saturating_sub(p.since) < slot_ui::FAVORITE_REMOVE_MS
                && self
                    .shelf()
                    .carts
                    .get(self.shelf().index)
                    .is_some_and(|c| c.platform == p.platform && c.stem == p.stem)
        })
    }

    pub fn set_favorite_remove_face(&mut self, tex: TexId, w: u32, h: u32) {
        self.favorite_remove_face = Some((tex, w, h));
    }

    fn draw_favorite_removal(&self, out: &mut Vec<Draw>) {
        if !self.favorite_removal_pending() {
            return;
        }
        let (Some(pending), Some(face)) = (&self.favorite_removal, self.favorite_remove_face)
        else {
            return;
        };
        let (cw, ch) = slot_ui::cart_box(pending.platform);
        let (x, scale) = self.shelf().selected_at(self.canvas());
        let (w, h) = (cw as f32 * scale, ch as f32 * scale);
        let body = slot_ui::Placed {
            x,
            y: slot_ui::foot_y(ch as f32) - h,
            w,
            h,
        };
        slot_ui::draw_favorite_remove(
            self.canvas(),
            body,
            face,
            self.now().saturating_sub(pending.since),
            out,
        );
    }

    fn toggle_favorite(&mut self) {
        let Some(cart) = self.shelf().carts.get(self.shelf().index) else {
            return;
        };
        let (platform, stem) = (cart.platform, cart.stem.clone());
        if self.state.is_favorite(platform, &stem) {
            if self.favorite_removal_pending() {
                if !self.favorite_removal.as_ref().is_some_and(|p| p.released) {
                    return;
                }
            } else {
                self.favorite_removal = Some(FavoriteRemoval {
                    platform,
                    stem,
                    shelf: self.shelf_at,
                    since: self.now(),
                    released: false,
                });
                return;
            }
        }
        self.favorite_removal = None;
        let removing = self.state.is_favorite(platform, &stem);
        self.state.toggle_favorite(platform, &stem);
        // Save immediately; only the visual shelf refresh waits for the departure.
        self.persist();
        if removing && self.shelf_at == FAVORITES_AT {
            self.favorite_departure = Some(self.now());
            self.play_held = None;
            self.held_dir = None;
            self.shelf_mut().release_hold();
            return;
        }
        self.refresh_favorite_shelf();
    }

    fn finish_favorite_departure(&mut self) {
        if self.favorite_departure.take().is_some() {
            self.refresh_favorite_shelf();
        }
    }

    fn refresh_favorite_shelf(&mut self) {
        let shelf_at = self.shelf_at;
        self.restock_favorites();
        if self.shelf_at != shelf_at {
            self.shelf_platform = slot_ui::Printed::default();
            self.slot_letter = None;
            self.shelf_named = None;
            self.name_pending = true;
        }
        self.persist();
    }

    fn record_cart(&mut self, cart: Option<String>) {
        let platform = self.seated_cart().map(|c| c.platform);
        if let (Some(stem), Some(platform)) = (&cart, platform) {
            self.play_history.started(platform, stem, self.state.clock_set.then(|| self.utc_secs()));
            self.history_dirty = true;
            self.flush_play_history();
            let first = self.state.recents.first();
            if first.is_none_or(|r| r.platform != platform || r.stem != *stem) {
                let stem = stem.clone();
                self.state.played(platform, &stem);
                self.restock_recents();
                self.persist();
            }
        }
        if cart.is_none() { self.restock_favorites(); }
        if self.state.cart == cart && self.state.cart_platform == platform {
            return;
        }
        self.state.cart = cart;
        self.state.cart_platform = platform;
        self.persist();
    }

    fn persist(&self) {
        let Some(root) = &self.root else {
            return;
        };
        self.state_writer.flush();
        let written = write_slot_state(root, &self.state);
        if let Err(e) = &written {
            eprintln!("advance: advance.state: {e}");
        }
        self.card_writes.wrote("advance.state", &written);
    }

    fn persist_soon(&self) {
        if let Some(root) = &self.root {
            self.state_writer.save(root, &self.state);
        }
    }

    pub fn flush_state(&self) {
        self.state_writer.flush();
    }

    pub fn on_core_ready(&mut self) {
        let Phase::Inserting {
            cart, core_ready, ..
        } = &mut self.phase
        else {
            return;
        };
        *core_ready = true;
        let cart = cart.clone();
        self.retire_refused_resume(&cart);
    }

    fn retire_refused_resume(&mut self, stem: &str) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        if snapshot.resume_trusted() || self.resume_unread {
            return;
        }
        if !self.named_core {
            return;
        }
        let Some(root) = &self.root else {
            return;
        };
        if let Some(h) = self.pending_save.take() {
            let _ = h.join();
        }
        let ring = StateRing::new(root, self.platform, self.core, stem);
        match ring.retire_resume(&format_stamp(self.wall_secs())) {
            Ok(Some(to)) => eprintln!(
                "advance: resume: {} refused this state, moved it to {}",
                self.core.as_str(),
                to.display()
            ),
            Ok(None) => {}
            Err(e) => eprintln!("advance: resume: could not move the refused state aside: {e}"),
        }
    }

    pub fn on_core_failed(&mut self) {
        let caught = self.seat();
        let Phase::Inserting { cart, .. } = &mut self.phase else {
            return;
        };
        let cart = std::mem::take(cart);
        self.refuse_out(cart, caught);
    }

    fn refuse_out(&mut self, cart: String, caught: f32) {
        let t = slot_ui::eject_progress_for_depth(caught) * EJECT_S;
        self.phase = Phase::Ejecting { cart, t };
        self.refused_from = Some(t);
    }

    pub fn refuse(&mut self) {
        self.refusal = Some(Refusal::started(self.now()));
    }

    pub fn refusal_active(&self, now: Millis) -> bool {
        self.refusal.is_some_and(|r| r.active(now))
    }

    pub fn seat(&self) -> f32 {
        match &self.phase {
            Phase::Shelf => 0.0,
            Phase::Inserting { t, resumed, .. } => {
                if *resumed {
                    1.0
                } else {
                    slot_ui::insert_depth(t / SEATED_AT)
                }
            }
            Phase::Ejecting { t, .. } => slot_ui::eject_depth(t / EJECT_S),
            _ => 1.0,
        }
    }

    pub fn draw(&self,out:&mut Vec<Draw>) {
        let begin=out.len();self.draw_scene(out);
        let row=self.quick_menu().or_else(||self.in_game_menu_shown());
        let custom=self.custom_menu_key();
        let active=!self.shutting_down()&&!matches!(self.phase,Phase::Doze{..})&&(row.is_some()||custom.is_some()||self.menu_motion.closing_row().is_some()||self.about_motion.active());
        if active {
            if matches!(self.phase,Phase::Playing{..}|Phase::Ejecting{..}) || self.settings_return_game.is_some() {
                if let Some(game)=out[begin..].iter().rposition(|d|matches!(d,Draw::Game)) {
                    let mut tint=if self.light() {slot_gfx::ui_palette::BACKDROP}else{[0.0,0.0,0.0,1.0]};
                    tint[3]=if self.light(){0.65}else{0.60}*self.menu_motion.reveal();
                    out.insert(begin+game+1,Draw::Rect{x:0.0,y:0.0,w:self.canvas().w,h:self.canvas().h,colour:tint});
                }
            }
            let mut title=vec![];let mut hints=vec![];
            let mut i=begin;
            while i<out.len() {
                if slot_ui::expressive::is_chrome(&out[i]) {
                    let d=out.remove(i);
                    let heading=matches!(d,Draw::Tex{y:0.0,..}|Draw::Part{y:0.0,..});
                    let cached=match d {Draw::Part{tex,..}=>self.custom_chrome.iter().find(|p|p.0==tex).map(|p|(&p.1,&p.2)),_=>None};
                    if let Some((t,h))=cached {if heading {title.extend_from_slice(t);}else{hints.extend_from_slice(h);}}
                    else if heading {title.push(d);}else{hints.push(d);}
                }else{i+=1;}
            }
            let page=custom.unwrap_or_else(||row.or_else(||self.menu_motion.closing_row()).map_or(0,|r|r.page()[0].index() as u64));
            let kind=if let Some(m)=self.network.as_ref().filter(|m|m.visible) {m.pin_hint_key()}else {
                row.map_or_else(||self.kid_menu.as_ref().and_then(|m|m.focus_info()).map_or(0,|p|p.0 as u64),|r|if r.binds(){3+u64::from(!self.page_is_default(r))}else{u64::from(r.opens() || (r==QuickRow::AutomaticTime && !self.network.as_ref().is_some_and(|m|m.wifi_connected())))})
            };
            if let Some((back,front))=self.slot_faces {
                out.retain(|d|!matches!(d,Draw::Tex{tex,..}|Draw::Part{tex,..} if *tex==back||*tex==front));
            }
            let mut hardware = Vec::new();
            if !custom.is_some_and(|k|matches!(k,4006|4007)) {self.draw_menu_hardware(&mut hardware);}
            if matches!(self.phase, Phase::Playing { .. } | Phase::Ejecting { .. })
                && !self.about_motion.active()
            {
                // Tall GB/GBC paks extend into the pause card. Keep the whole
                // slot assembly behind menu surfaces and ink, after the game
                // and its tint. About deliberately carries it over the card.
                let at = out[begin..].iter().rposition(|d| matches!(d, Draw::Game))
                    .map_or(begin, |game| begin + game + 2);
                out.splice(at..at, hardware);
            } else {
                out.extend(hardware);
            }
            let chrome=out.len();
            self.menu_title_motion.borrow_mut().present(page,title,out);
            let title_end=out.len();
            if matches!(self.phase,Phase::Playing{..}) && !custom.is_some_and(|k|matches!(k,4006|4007)) {
                let kid=custom.or_else(||self.menu_motion.current_custom_key()).is_some_and(|key|(2000..3000).contains(&key));
                let (compact,top)=if kid {(self.kid_surface.value(),slot_ui::menu_grid::pause_rect(self.canvas(),3)[1])}
                    else {let row=row.or_else(||self.menu_motion.closing_row()).unwrap_or(QuickRow::Resume);let hidden=self.in_game_hidden();(self.menu_motion.frame(row,&hidden).focus_compact,slot_ui::menu_grid::pause_rect(self.canvas(),QuickRow::Resume.shown(&hidden).len())[1])};
                let offset=(top-slot_ui::expressive::CARD_TOP)*compact/2.0;
                for draw in &mut out[chrome..title_end] {if let Draw::Tex{y,..}|Draw::Part{y,..}=draw{*y+=offset;}}
            }
            let mut shown_hints = Vec::new();
            self.menu_hint_motion.borrow_mut().present(page*32+kind,hints,&mut shown_hints);
            self.draw_about_hint_backings(&shown_hints, out);
            out.extend(shown_hints);
            let reveal=self.menu_motion.reveal();
            for d in &mut out[chrome..] {if let Draw::Tex{alpha,..}|Draw::Part{alpha,..}=d {*alpha*=reveal;}}

        }else {self.menu_title_motion.borrow_mut().reset();self.menu_hint_motion.borrow_mut().reset();}
        if !self.shutting_down() && !matches!(self.phase,Phase::Doze{..}) {
            if let Some((tex,w,h))=self.kid_meter_face.filter(|_|self.kid_meter_visible()) {
                let t=self.kid_meter_motion.value();
                out.push(Draw::Tex{x:self.canvas().centred(w as f32),y:slot_ui::expressive::FOOTER_Y-2.0+(1.0-t)*48.0,w:w as f32,h:h as f32,tex,alpha:t});
            }
            if let Some((tex,w,h))=self.network_meter_face.filter(|_|self.network.as_ref().and_then(|m|m.floating_progress()).is_some()) {
                out.push(Draw::Tex{x:self.canvas().centred(w as f32),y:slot_ui::expressive::FOOTER_Y-2.0,w:w as f32,h:h as f32,tex,alpha:self.menu_motion.reveal()});
            }
            // Transient system feedback is composed after cards, titles and hardware.
            self.hud.draw_with_bottom_inset(self.canvas(),self.now(),50.0*self.kid_meter_presence(),out);
        }
    }

    fn draw_network_progress(&self, out: &mut Vec<Draw>) {
        if let Some(tex)=self.network.as_ref().filter(|m|m.visible&&m.show_progress()).and_then(|m|m.progress_face) {
            out.push(Draw::Tex{x:self.canvas().centred(96.),y:192.,w:96.,h:96.,tex,alpha:self.menu_motion.reveal()});
        }
    }
    fn draw_scene(&self, out: &mut Vec<Draw>) {
        if !self.shutting_down() && !matches!(self.phase, Phase::Doze { .. }) {
            if let Some(tex) = self.studio.as_ref().and_then(|m|m.face).or_else(||self.network.as_ref().filter(|m|m.visible).and_then(|m|m.face))
                .or_else(||self.display_schedule.as_ref().and_then(|m| m.face))
                .or_else(|| self.kid_menu.as_ref().and_then(|m| m.face)) {
                if matches!(self.phase,Phase::Playing{..}) && (self.kid_menu.is_some() || self.network.as_ref().is_some_and(|m|m.visible)) {
                    self.push_game(out);
                    self.draw_cached_overlay(tex,out);
                    self.draw_network_progress(out);
                    self.draw_status_bar(out);
                    return;
                }
                self.draw_background(out);
                self.draw_menu_shelf(out);
                self.draw_cached_overlay(tex, out);
                self.draw_network_progress(out);
                if !self.custom_menu_key().is_some_and(|k|matches!(k,4006|4007)) {draw_empty_slot(self.canvas(), self.slot_faces, out);}
                self.draw_status_bar(out);
                return;
            }
        }
        if self.shutting_down() {
            out.push(Draw::Rect {
                x: 0.0,
                y: 0.0,
                w: self.canvas().w,
                h: OUT_H as f32,
                colour: [0.0, 0.0, 0.0, 1.0],
            });
            if self.powering_off {
                if let Some(faces) = self.power_switch_faces {
                    let remaining = self.act_at.saturating_sub(self.now());
                    let elapsed = slot_ui::POWER_SWITCH_MS.saturating_sub(remaining);
                    slot_ui::draw_power_switch(
                        self.canvas(),
                        elapsed as f32 / slot_ui::POWER_SWITCH_MS as f32,
                        faces[self.shell_colour().finish_index()],
                        out,
                    );
                    return;
                }
            }
            let which = if self.repairing {
                PowerChoice::Repair
            } else if self.restarting {
                PowerChoice::Restart
            } else {
                PowerChoice::PowerOff
            };
            if let Some((tex, w, h)) = self.shutdown_faces.get(which.index()).copied() {
                out.push(Draw::Tex {
                    x: self.canvas().centred(w as f32).floor(),
                    y: ((OUT_H - h) / 2) as f32,
                    w: w as f32,
                    h: h as f32,
                    tex,
                    alpha: 1.0,
                });
            }
            return;
        }
        if let Some(menu) = self
            .bluetooth
            .as_ref()
            .filter(|_| !matches!(self.phase, Phase::Doze { .. }))
        {
            match &self.phase {
                Phase::Playing { .. } => self.push_game(out),
                _ => {
                    self.draw_background(out);
                    self.draw_menu_shelf(out);
                }
            }
            if let Some(tex) = menu.face { self.draw_cached_overlay(tex, out); }
            if let Some(tex) = menu.progress_face {
                out.push(Draw::Tex {x:self.canvas().centred(96.),y:192.,w:96.,h:96.,tex,alpha:1.});
            }
            self.draw_status_bar(out);
            return;
        }
        if self.repair_prompt {
            return self.draw_prompt(&self.repair_faces, out);
        }
        if let Some(row) = self.reset_prompt {
            return self.draw_prompt(&self.reset_prompt_faces(row), out);
        }
        if self.delete_prompt {
            return match self.shot_viewer {
                Some(_) => {
                    let mut faces = self.delete_shot_faces.clone();
                    if let Some(text) = self.delete_shot_text {
                        for (face, line) in faces.iter_mut().zip(text) {
                            *face = line;
                        }
                    }
                    self.draw_prompt(&faces, out)
                }
                None => self.draw_prompt(&self.delete_faces, out),
            };
        }
        match &self.phase {
            Phase::SetClock {
                picker, from_menu, ..
            } => {
                let (line, hint) = match self.clock_faces {
                    Some((line, hint)) => (Some(line), Some(hint)),
                    None => (None, None),
                };
                let back = self.clock_back.filter(|_| *from_menu);
                let mut body=Vec::new();
                picker.draw_animated(self.canvas(),line,hint,back,self.clock_motion.frame(picker.field_rect(self.canvas())),&mut body);
                if matches!(body.first(),Some(Draw::Rect{..}|Draw::RoundRect{..})) {body.remove(0);}
                self.draw_special_sheet(5001,body,out);
                draw_empty_slot(self.canvas(),self.slot_faces,out);
                if *from_menu {
                    self.draw_status_bar(out);
                }
                return;
            }
            Phase::QuickMenu { row } => self.draw_quick_overlay(*row, false, out),
            Phase::Shelf => {
                self.draw_background(out);
                let shelf_begin=out.len();
                match (self.core_picker_shown(), self.selected_stem()) {
                    (Some(picker), Some(stem)) => {
                        let open = ease(picker.openness(self.now()));
                        let dim = 1.0 + (CORE_PICKER_DIM - 1.0) * open;
                        self.shelf().draw_row(
                            self.canvas(),
                            Some(stem),
                            0.0,
                            CORE_PICKER_RECEDE * open,
                            dim,
                            out,
                        );
                        draw_empty_slot(self.canvas(), self.slot_faces, out);
                    }
                    _ => {
                        if let Some(since) = self.favorite_departure {
                            let progress =
                                self.now().saturating_sub(since) as f32 / (SEATED_AT * 1000.0);
                            self.shelf().draw_departing(
                                self.canvas(),
                                progress,
                                self.slot_faces,
                                out,
                            );
                        } else {
                            self.shelf().draw(
                                self.canvas(),
                                self.shelf_shake(),
                                self.slot_faces,
                                out,
                            );
                        }
                        slot_ui::draw_slot_name_sized(
                            self.canvas(),
                            self.shelf_platform,
                            self.shelf_platform_h,
                            self.slot_name_alpha(),
                            out,
                        );
                        slot_ui::draw_slot_title(
                            self.canvas(),
                            self.shelf_title,
                            self.title_alpha(),
                            out,
                        );
                    }
                }
                if self.menu_motion.closing_row().is_some(){self.menu_motion.retreat_shelf(self.canvas(),&mut out[shelf_begin..]);}
                self.draw_favorite_removal(out);
                self.draw_kid_removal(out);
            }
            Phase::About => {
                let over_game = self.settings_return_game.is_some();
                if over_game { self.push_game(out); }
                let parent = out.len();
                self.draw_quick_overlay(QuickRow::About, over_game, out);
                // The live parent remains underneath; only its title/actions
                // are replaced by About's fixed chrome.
                let mut i = parent;
                while i < out.len() { if slot_ui::expressive::is_chrome(&out[i]) { out.remove(i); } else { i += 1; } }
                if let Some((tex,w,h))=self.about_heading {out.push(Draw::Tex{x:self.canvas().centred(w as f32),y:0.0,w:w as f32,h:h as f32,tex,alpha:1.0});}
                self.draw_about_legend(out);
                self.draw_status_bar(out);
                return;
            }
            Phase::Inserting { .. } if self.powering_up() && self.framed_panel() => {
                self.draw_powering(out)
            }
            Phase::Inserting { cart, .. } if self.powering_up() => {
                self.draw_background(out);
                self.chrome(cart, 0.0, out);
            }
            Phase::Inserting { cart, resumed, .. } => {
                if !resumed {
                    self.draw_background(out);
                    self.shelf()
                        .draw_row(self.canvas(), Some(cart), 0.0, self.seat(), 1.0, out);
                }
                self.chrome(cart, 0.0, out);
            }
            Phase::Ejecting { .. }
                if self.framed_panel() && (self.shows_game() || self.screen > 0.0) =>
            {
                self.draw_powering(out)
            }
            Phase::Playing { .. } if self.framed_panel() && self.screen < 1.0 => {
                self.draw_powering(out)
            }
            Phase::Ejecting { cart, .. } => {
                self.draw_background(out);
                self.shelf()
                    .draw_row(self.canvas(), Some(cart), 0.0, self.seat(), 1.0, out);
                self.chrome(cart, 0.0, out);
            }
            Phase::Playing { cart } if self.screen < 1.0 => {
                self.draw_background(out);
                self.chrome(cart, 0.0, out);
            }
            Phase::Playing { .. } => self.push_game(out),
            Phase::Polaroids { .. } if self.shot_viewer.is_some() => {
                if let Some(v) = &self.shot_viewer {
                    v.draw_on(
                        self.canvas(),
                        self.battery,
                        self.battery_percent,
                        self.hud_bolt,
                        self.shelf_clock,
                        self.light(),
                        out,
                    );
                }
            }
            Phase::Polaroids { .. } => {
                self.push_game(out);
                if let Some(p) = &self.polaroids {
                    p.draw_photo(self.canvas(), out);
                    self.draw_sp_strip(out);
                    p.draw_chrome(
                        self.canvas(),
                        self.battery,
                        self.battery_percent,
                        self.hud_bolt,
                        self.shelf_clock,
                        out,
                    );
                }
            }
            Phase::Doze { .. } => {
                out.push(Draw::Rect {
                    x: 0.0,
                    y: 0.0,
                    w: self.canvas().w,
                    h: OUT_H as f32,
                    colour: [0.0, 0.0, 0.0, 1.0],
                });
                self.draw_sp_strip(out);
                return;
            }
        }
        if !matches!(self.phase, Phase::Polaroids { .. }) {
            self.draw_sp_strip(out);
        }
        if self.shot_wanted && matches!(self.phase, Phase::Playing { .. }) && self.game_visible() {
            out.push(Draw::Capture);
        }
        if let (Some(row), Phase::Playing { .. }, true) =
            (self.in_game_menu_shown(), &self.phase, self.screen >= 1.0)
        {
            self.draw_quick_overlay(row, true, out);
            self.draw_status_bar(out);
        }
        if matches!(self.phase, Phase::Shelf | Phase::Playing { .. } | Phase::Ejecting { .. }) {
            if let Some(row) = self.menu_motion.closing_row() {
                if let Some(key)=self.menu_motion.current_custom_key() {
                    if key>=5000 {
                        let begin=out.len();slot_ui::expressive::draw_card(self.canvas(),out);
                        self.draw_special_body(key,self.menu_motion.frame_page(row,&[],Some(key)),out);
                        self.transform_settings_panel(&mut out[begin..]);
        slot_ui::expressive::clip_panel(out,begin,self.canvas());
                    } else if let Some((_,tex))=self.previous_custom_face {
                        let begin=out.len();
                        let mut frame=self.menu_motion.frame_page(row,&[],Some(key)); frame.entry=1.0;
                        if matches!(self.phase,Phase::Playing{..}|Phase::Ejecting{..}) {
                            let mut surface=frame;
                            surface.focus_compact=if (2000..3000).contains(&key) {self.kid_surface.value()}else{0.0};
                            if (2000..3000).contains(&key) {slot_ui::expressive::draw_kid_pause_surface(self.canvas(),surface,out);}else{slot_ui::expressive::draw_pause_surface(self.canvas(),surface,&[],out);}
                        } else {
                            slot_ui::draw_menu_ground(self.canvas(),self.menu_ground(),out);
                            slot_ui::expressive::draw_card(self.canvas(),out);
                        }
                        self.draw_custom_focus(key,frame,out);
                        slot_ui::expressive::draw_cached_menu(self.canvas(),tex,frame,out);
                        slot_ui::draw_menu_switches(self.canvas(),&self.previous_custom_switches,&self.switch_motion,frame,out);
                    slot_ui::draw_menu_sliders(self.canvas(),&self.previous_custom_sliders,&self.slider_motion,frame,out);
                        self.transform_settings_panel(&mut out[begin..]);
        slot_ui::expressive::clip_panel(out,begin,self.canvas());
                    }
                } else {self.draw_quick_overlay(row, matches!(self.phase, Phase::Playing { .. }|Phase::Ejecting{..}), out);}
            }
        }
        if matches!(
            self.phase,
            Phase::Shelf | Phase::QuickMenu { .. } | Phase::Inserting { .. }
        ) {
            self.draw_status_bar(out);
        }
        self.draw_menu_footer(out);
        self.draw_close_footer(out);
        if matches!(self.phase,Phase::QuickMenu{..}) || (matches!(self.phase,Phase::Shelf) && self.menu_motion.closing_row().is_some()) {
            if let Some((back,front))=self.slot_faces {
                out.retain(|draw|!matches!(draw,Draw::Part{tex,..}|Draw::Tex{tex,..}if *tex==back||*tex==front));
            }
            draw_empty_slot(self.canvas(),self.slot_faces,out);
        }
        if let Some(picker) = self.core_picker_shown() {
            self.draw_core_picker(&picker, out);
        }
        if let Some(menu) = self.game_menu {
            self.draw_game_menu(menu, out);
        }
    }

    pub fn screen_shake(&self) -> f32 {
        self.shake_at(self.now())
    }

    pub fn shake_at(&self, now: Millis) -> f32 {
        self.shake_when(matches!(self.phase, Phase::Playing { .. }), now)
    }

    pub fn shelf_shake(&self) -> f32 {
        self.shake_when(self.on_shelf() && self.core_picker.is_none(), self.now())
    }

    fn shake_when(&self, mine: bool, now: Millis) -> f32 {
        if !mine {
            return 0.0;
        }
        self.refusal.map_or(0.0, |r| r.offset(now))
    }

    fn push_game(&self, out: &mut Vec<Draw>) {
        if self.game_visible() {
            out.push(Draw::Game);
        }
    }

    fn draw_menu_footer(&self, out: &mut Vec<Draw>) {
        if matches!(self.phase,Phase::Shelf) {
            if let Some(row)=self.menu_motion.closing_row() {
                let begin=out.len();
                self.draw_menu_legends(row,LINK_LEGEND_Y,out);
                self.transform_settings_panel(&mut out[begin..]);
                slot_ui::expressive::clip_panel(out,begin,self.canvas());
            }
            return;
        }
        let carousel = matches!(self.phase, Phase::QuickMenu { .. } | Phase::About);
        let dy = if carousel {
            0.0
        } else {
            self.menu_footer_offset()
        };
        let start = out.len();
        let common_hardware = self.quick_menu().is_some() || self.in_game_menu_shown().is_some()
            || self.custom_menu_key().is_some() || self.menu_motion.closing_row().is_some()
            || self.about_motion.active();
        let row = match &self.phase {
            Phase::Playing { cart } if self.footer > 0.0 => {
                let row = self.in_game_menu_shown().or(self.footer_row);
                if !common_hardware {
                    match row.is_some_and(QuickRow::binds) {
                        true => draw_empty_slot(self.canvas(), self.slot_faces, out),
                        false => self.draw_seated_mouth(cart, out),
                    }
                }
                row
            }
            // The carousel menu is not a game, so the mouth stays empty, in the
            // same place the shelf already had it.
            Phase::QuickMenu { row } if row.binds() => {
                draw_empty_slot(self.canvas(), self.slot_faces, out);
                Some(*row)
            }
            Phase::QuickMenu { row } => {
                draw_empty_slot(self.canvas(), self.slot_faces, out);
                Some(*row)
            }
            Phase::About => {
                draw_empty_slot(self.canvas(), self.slot_faces, out);
                self.draw_about_legend(out);
                return;
            }
            _ => return,
        };
        shift_down(&mut out[start..], dy);
        if let Some(row) = row {
            let begin=out.len();
            self.draw_menu_legends(row, LINK_LEGEND_Y, out);
            slot_ui::expressive::clip_panel(out,begin,self.canvas());
        }
    }

    fn draw_close_footer(&self, out: &mut Vec<Draw>) {
        let Phase::Ejecting { cart, .. } = &self.phase else {
            return;
        };
        if !self.footer_on_carousel_canvas() {
            return;
        }
        let start = out.len();
        // The framed power-off paints black and the picture, and never the slot. The other
        // close already draws the seated cart through the chrome.
        if self.framed_panel() && self.screen > 0.0 {
            self.draw_seated_mouth(cart, out);
        }
        shift_down(&mut out[start..], self.menu_footer_offset());
        self.draw_status_bar(out);
    }

    fn custom_menu_key(&self) -> Option<u64> {
        self.studio.as_ref().map(|m|m.page_key()).or_else(||self.network.as_ref().filter(|m|m.visible).map(|m|m.page_key()))
            .or_else(|| self.display_schedule.as_ref().filter(|m|m.visible).map(|m|m.page_key()))
            .or_else(||self.kid_menu.as_ref().filter(|m|m.visible).map(|m|m.page_key()))
            .or_else(||self.bluetooth.as_ref().map(|m|m.page_key()))
            .or_else(||match self.phase {Phase::About=>Some(5000),Phase::SetClock{..}=>Some(5001),_=>None})
    }
    fn visible_custom_sliders(&self)->Vec<slot_ui::MenuSlider> {
        self.display_schedule.as_ref().map(|m|m.visible_sliders()).or_else(||self.kid_menu.as_ref().map(|m|m.visible_sliders())).or_else(||self.bluetooth.as_ref().map(|m|m.visible_sliders())).unwrap_or_default()
    }
    fn visible_custom_switches(&self) -> Vec<slot_ui::MenuSwitch> {
        if let Some(menu)=self.network.as_ref().filter(|m|m.visible) {return menu.switches();}
        self.display_schedule.as_ref().map(|m|m.visible_switches())
            .or_else(||self.kid_menu.as_ref().map(|m|m.visible_switches()))
            .or_else(||self.bluetooth.as_ref().map(|m|m.visible_switches())).unwrap_or_default()
    }
    pub fn note_custom_menu_face(&mut self) {
        let face=self.studio.as_ref().and_then(|m|m.face).or_else(||self.network.as_ref().filter(|m|m.visible).and_then(|m|m.face))
            .or_else(||self.display_schedule.as_ref().and_then(|m|m.face))
            .or_else(||self.kid_menu.as_ref().and_then(|m|m.face))
            .or_else(||self.bluetooth.as_ref().and_then(|m|m.face));
        let now=self.custom_menu_key().zip(face);
        if now.map(|p|p.0) != self.current_custom_face.map(|p|p.0) {
            self.previous_custom_face=self.current_custom_face;
            self.previous_custom_switches=self.current_custom_switches.clone();
            self.previous_custom_sliders=self.current_custom_sliders.clone();
        }
        self.current_custom_face=now;
        self.current_custom_switches=self.visible_custom_switches();
        self.current_custom_sliders=self.visible_custom_sliders();
    }
    fn draw_menu_shelf(&self,out:&mut Vec<Draw>){
        if let Some(menu)=&self.studio {
            let begin=out.len();
            self.shelf().draw_row(self.canvas(),Some(&menu.model.cart.stem),0.0,0.0,1.0,out);
            shift_down(&mut out[begin..],menu.entry().clamp(0.0,1.0)*(self.canvas().h+96.0));
            return;
        }
        let begin=out.len();self.shelf().draw(self.canvas(),self.shelf_shake(),None,out);
        slot_ui::draw_slot_name_sized(self.canvas(),self.shelf_platform,self.shelf_platform_h,self.slot_name_alpha(),out);
        slot_ui::draw_slot_title(self.canvas(),self.shelf_title,self.title_alpha(),out);
        self.menu_motion.retreat_shelf(self.canvas(),&mut out[begin..]);
    }
    fn draw_special_body(&self,key:u64,frame:slot_ui::MenuFrame,out:&mut Vec<Draw>) {
        let begin=out.len();let mut chrome=vec![];
        if let Some((_,body))=self.special_menu_cache.borrow().iter().find(|(k,_)|*k==key) {
            for d in body {if slot_ui::expressive::is_chrome(d){if !frame.outgoing{chrome.push(*d);}}else{out.push(*d);}}
        }
        let dx=frame.page_shift*(self.canvas().w-2.0*slot_ui::expressive::MENU_INSET);
        for d in &mut out[begin..] {match d {Draw::Rect{x,..}|Draw::RoundRect{x,..}|Draw::Tex{x,..}|Draw::Part{x,..}|Draw::Turned{x,..}=>*x+=dx,_=>{}}}
        slot_ui::clip_menu_body(out,begin,self.canvas());out.extend(chrome);
    }
    fn draw_special_sheet(&self,key:u64,body:Vec<Draw>,out:&mut Vec<Draw>) {
        {let mut cache=self.special_menu_cache.borrow_mut();
        if let Some((_,old))=cache.iter_mut().find(|(k,_)|*k==key) {*old=body;}else{cache.push((key,body));}}
        if self.settings_return_game.is_some() {self.push_game(out);}else{self.draw_background(out);self.draw_menu_shelf(out);}
        let begin=out.len();
        slot_ui::expressive::draw_card(self.canvas(),out);
        self.draw_outgoing_menu(false,out);
        let frame=self.menu_motion.frame_page(QuickRow::Kids,&[],Some(key));
        self.draw_special_body(key,frame,out);
        self.transform_settings_panel(&mut out[begin..]);
        slot_ui::expressive::clip_panel(out,begin,self.canvas());
    }
    fn draw_custom_focus(&self,key:u64,frame:slot_ui::MenuFrame,out:&mut Vec<Draw>){
        let begin=out.len();
        if frame.suppress_focus {return;}
        match key {
            4100|4101|4103=>{
                let edge=self.canvas().w*0.47;let x=edge+4.0;let w=self.canvas().w-76.0-edge+4.0;
                let pitch=if key==4100 {self.studio.as_ref().map_or(52.0,|m|m.option_pitch())}else if key==4101 {crate::studio_gallery::SHEET_PITCH}else{52.0};
                let top=if key==4100 {80.0}else if key==4101 {108.0}else{128.0};
                let offset=(frame.focus_y-slot_ui::expressive::ROW_TOP)/slot_ui::QUICK_PITCH;
                let dx=if frame.outgoing {frame.page_shift*(self.canvas().w-2.0*slot_ui::expressive::MENU_INSET)}else{0.0};
                let (y,h)=(top+offset*pitch,pitch-4.0);
                slot_ui::expressive::rounded(out,x+dx,y,w,h,12.0,slot_ui::expressive::SELECTED);
            },
            4105=>{
                let x=self.canvas().w*0.47+4.0;let w=self.canvas().w-76.0-x+8.0;
                let offset=(frame.focus_y-slot_ui::expressive::ROW_TOP)/slot_ui::QUICK_PITCH;
                slot_ui::expressive::rounded(out,x,138.0+offset*60.0,w,52.0,12.0,slot_ui::expressive::SELECTED);
            },
            2001=>slot_ui::expressive::draw_kid_grid_focus(self.canvas(),frame,out),
            2009|2010=>slot_ui::expressive::draw_kid_settings_focus(self.canvas(),frame,out),
            1000..=1999|2000|2002|2011|2012|3000|3001|4000..=4006=>{
                if key==4006 && self.network.as_ref().is_some_and(|m|m.rows().is_empty()) {return;}
                let width=self.canvas().w-168.0;let x=self.canvas().centred(width)+if frame.outgoing {frame.page_shift*(self.canvas().w-2.0*slot_ui::expressive::MENU_INSET)}else{0.0};
                slot_ui::expressive::rounded(out,x,frame.focus_y.clamp(slot_ui::expressive::ROW_TOP-2.0,slot_ui::expressive::CARD_BOTTOM-slot_ui::expressive::ROW_H),width,slot_ui::expressive::ROW_H,12.0,slot_ui::expressive::SELECTED);
            },_=>{}
        }
        slot_ui::clip_menu_body(out,begin,self.canvas());
    }
    fn draw_outgoing_menu(&self, over_game: bool, out: &mut Vec<Draw>) {
        if let Some(previous)=self.menu_motion.outgoing_row() {
            if self.menu_motion.outgoing_custom_key().is_some_and(|key|key>=5000) {
                let frame=self.menu_motion.outgoing_frame(previous,&[]);
                self.draw_special_body(self.menu_motion.outgoing_custom_key().unwrap(),frame,out);
            } else if self.menu_motion.outgoing_is_custom() {
                if let Some((_,tex))=self.previous_custom_face {
                    let frame=self.menu_motion.outgoing_frame(previous,&[]);
                    if self.menu_motion.outgoing_custom_key().is_some_and(|k|matches!(k,4006|4007)) {
                        slot_ui::draw_achievement_sheet(self.canvas(),tex,frame,None,out);return;
                    }
                    if let Some(key)=self.menu_motion.outgoing_custom_key(){self.draw_custom_focus(key,frame,out);}
                    if self.menu_motion.outgoing_custom_key().is_some_and(|k|(4100..=4105).contains(&k)) {
                        crate::studio_gallery::draw_menu(self.canvas(),tex,frame,out);
                    } else {slot_ui::expressive::draw_cached_menu(self.canvas(),tex,frame,out);}
                    slot_ui::draw_menu_switches(self.canvas(),&self.previous_custom_switches,&self.switch_motion,frame,out);
                    slot_ui::draw_menu_sliders(self.canvas(),&self.previous_custom_sliders,&self.slider_motion,frame,out);
                            }
            } else { self.draw_quick_page(previous,over_game,true,out); }
        }
    }
    fn draw_cached_overlay(&self, tex: TexId, out: &mut Vec<Draw>) {
        let begin=out.len();
        let over_game=matches!(self.phase,Phase::Playing{..});
        let row=self.quick_menu().or_else(||self.in_game_menu_shown()).unwrap_or(QuickRow::Kids);
        let mut frame=self.menu_motion.frame_page(row,&[],self.custom_menu_key());
        frame.entry=1.0;
        if self.custom_menu_key().is_some_and(|k|matches!(k,4006|4007)) {
            self.draw_outgoing_menu(over_game,out);
            let scroll=self.network.as_ref().map(|m|m.scroll_info());
            slot_ui::draw_achievement_sheet(self.canvas(),tex,frame,scroll,out);
            return;
        }
        if !over_game {slot_ui::draw_menu_ground(self.canvas(),self.menu_ground(),out);}
        if over_game {
            let mut surface=frame;
            surface.focus_compact=if self.kid_menu.is_some() {self.kid_surface.value()}else{0.0};
            if self.kid_menu.is_some() {slot_ui::expressive::draw_kid_pause_surface(self.canvas(),surface,out);}else{slot_ui::expressive::draw_pause_surface(self.canvas(),surface,&[],out);}
        }
        if !over_game {
            if self.studio.is_some() {
                let x=self.canvas().w*0.47-4.0;
                slot_ui::expressive::rounded(out,x,slot_ui::expressive::CARD_TOP,
                    self.canvas().w-slot_ui::expressive::MENU_INSET-x,
                    slot_ui::expressive::CARD_BOTTOM-slot_ui::expressive::CARD_TOP,28.0,slot_ui::expressive::SURFACE);
            } else {slot_ui::expressive::draw_card(self.canvas(),out);}
        }
        self.draw_outgoing_menu(over_game,out);
        if !self.network.as_ref().is_some_and(|m|m.visible && m.is_keyboard()) {if let Some(key)=self.custom_menu_key(){self.draw_custom_focus(key,frame,out);}}
        if self.studio.is_some() {crate::studio_gallery::draw_menu(self.canvas(),tex,frame,out);}
        else {slot_ui::expressive::draw_cached_menu(self.canvas(),tex,frame,out);}
        if let Some(art)=self.studio.as_ref().and_then(|m|m.art_face) {crate::studio_gallery::draw_menu(self.canvas(),art,frame,out);}
        slot_ui::draw_menu_switches(self.canvas(),&self.current_custom_switches,&self.switch_motion,frame,out);
        slot_ui::draw_menu_sliders(self.canvas(),&self.current_custom_sliders,&self.slider_motion,frame,out);
        let scroll=self.network.as_ref().filter(|m|m.visible && !m.is_keyboard()).map(|m|m.scroll_info()).or_else(||self.bluetooth.as_ref().map(|m|m.scroll_info())).or_else(||self.kid_menu.as_ref().and_then(|m|m.scroll_info()));
        if let Some((_,total,_,visible))=scroll {slot_ui::expressive::draw_scrollbar(self.canvas(),slot_ui::expressive::ROW_TOP,visible,total,frame.window_start,out);}
        if let Some(menu)=&self.studio {
            // The option card rises independently, behind the floating cartridge.
            let dy=(1.0-menu.entry())*(self.canvas().h+32.0);
            for draw in &mut out[begin..] {
                if !slot_ui::expressive::is_chrome(draw) {shift_down(std::slice::from_mut(draw),dy);}
            }
        } else {self.transform_settings_panel(&mut out[begin..]);}
        slot_ui::expressive::clip_panel(out,begin,self.canvas());
        if let Some(menu)=&self.studio {
            let [x,y,w,h]=menu.shown_cart_rect(self.canvas());
            if let Some(cart)=menu.cart_face {
                out.push(Draw::Tex{x,y,w,h,tex:cart,alpha:1.0});
            } else {
                let from=self.shelf().selected_rect(self.canvas());
                let start=out.len();self.shelf().draw_selected(self.canvas(),out);
                for d in &mut out[start..] {
                    if let Draw::Tex{x:dx,y:dy,w:dw,h:dh,..}|Draw::Rect{x:dx,y:dy,w:dw,h:dh,..}=d {
                        *dx=x+(*dx-from[0])*w/from[2];*dy=y+(*dy-from[1])*h/from[3];
                        *dw*=w/from[2];*dh*=h/from[3];
                    }
                }
            }
            menu.draw_title(self.canvas(),tex,out);
            let start=out.len();menu.draw_gallery(self.canvas(),frame,out);
            shift_down(&mut out[start..],(1.0-menu.entry())*(self.canvas().h+32.0));
        }
    }
    fn transform_settings_panel(&self, draws: &mut [Draw]) {
        self.menu_motion.transform(self.canvas(), draws);
        // Keep the returning sheet attached to the same motion even when a
        // fast Back → Up → A opens a different settings page before settling.
        if self.about_motion.active() { self.about_motion.transform_parent(self.canvas(), draws); }
    }

    fn draw_quick_overlay(&self, row: QuickRow, over_game: bool, out: &mut Vec<Draw>) {
        if !over_game && self.menu_motion.closing_row().is_none() {
            self.draw_background(out);
            self.draw_menu_shelf(out);
        }
        let begin=out.len();
        if over_game {
            let hidden = self.in_game_hidden();
            let frame = self.menu_motion.frame(row, &hidden);
            slot_ui::expressive::draw_pause_surface(self.canvas(), frame, &hidden, out);
        } else {
            slot_ui::draw_menu_ground(self.canvas(), self.menu_ground(), out);
        }
        let root=row.page()==QuickRow::MAIN;
        if !over_game {slot_ui::expressive::draw_card(self.canvas(),out);}
        if root {self.draw_quick_page(row,over_game,false,out);}
        if self.menu_motion.outgoing_row().is_some() {self.draw_outgoing_menu(over_game,out);}
        if !root {self.draw_quick_page(row,over_game,false,out);}
        self.transform_settings_panel(&mut out[begin..]);
        slot_ui::expressive::clip_panel(out,begin,self.canvas());
    }

    fn draw_quick_page(&self, row: QuickRow, over_game: bool, outgoing: bool, out: &mut Vec<Draw>) {
        let hidden = if over_game { self.in_game_hidden() } else { self.hidden_rows() };
        let bound = self.bound_faces();
        let mut frame=if outgoing {self.menu_motion.outgoing_frame(row,&hidden)}else{self.menu_motion.frame(row,&hidden)};
        frame.entry=1.0; // The whole panel is translated after its layers are composed.
        frame.background = false; // The panel owns one surface behind both pages.
        frame.sliders=[Some(self.slider_motion.value(1,self.state.brightness as f32/9.0)),Some(self.slider_motion.value(2,self.state.blue_light as f32/9.0))];
        let mut disabled=Vec::new();
        if !self.network.as_ref().is_some_and(|m|m.wifi_connected()) {disabled.push(QuickRow::Updates);}
        if !self.controllers {disabled.push(QuickRow::PadLayout);}
        if self.network.as_ref().is_some_and(|m|m.automatic_time_enabled()) {disabled.push(QuickRow::DateTime);}
        else if !self.network.as_ref().is_some_and(|m|m.wifi_connected()) {disabled.push(QuickRow::AutomaticTime);}
        QuickMenu {
            disabled: &disabled, row, hidden: &hidden, bound: Some(&bound), description: self.description(row),
            values: QuickRow::ALL.map(|r| self.quick_value(r)),
            clock: self.quick_clock_faces, wallpaper: self.quick_wallpaper_faces,
            faces: self.quick_menu_faces.as_ref(), ground: self.menu_ground(),
            palette: self.quick_palette_faces,
            gba_bezel: self.quick_bezel_faces[bezel_slot(Platform::Gba)],
            gb_bezel: self.quick_bezel_faces[bezel_slot(Platform::Gb)],
            gbc_bezel: self.quick_bezel_faces[bezel_slot(Platform::Gbc)],
            bezel: over_game.then(|| self.quick_bezel_faces[bezel_slot(self.playing_platform())]).flatten(),
            over_game, footer_legends: true,
            footer_top: OUT_H as f32 - MOUTH_H + self.menu_footer_offset(), canvas: self.canvas(),
        }.draw_animated(frame,out);
    }

    fn draw_status_bar(&self, out: &mut Vec<Draw>) {
        let in_game = matches!(self.phase, Phase::Playing { .. } | Phase::Polaroids { .. });
        slot_ui::draw_status(
            self.canvas(),
            self.battery,
            self.battery_percent,
            if in_game { self.hud_bolt } else { self.bolt },
            self.shelf_clock,
            self.status_ink(),
            out,
        );
        let audio_start = out.len();
        slot_ui::draw_corner_audio(self.canvas(),
            self.battery,
            self.battery_percent,
            if in_game {
                self.hud_audio_indicator
            } else {
                self.audio_indicator
            },
            if self.muted() || self.volume() == 0 {
                if in_game {
                    self.hud_mute_indicator
                } else {
                    self.mute_indicator
                }
            } else {
                None
            },
            out,
        );
        let mut preceding=out[audio_start..].iter().filter(|d|matches!(d,Draw::Tex{..})).count();
        let mut dimmed=Vec::new();
        if let Some(atlas) = if in_game {self.hud_wifi_connecting_indicator} else {self.wifi_connecting_indicator} {
            slot_ui::draw_corner_wifi_connecting(self.canvas(), self.battery, self.battery_percent,
                atlas, preceding, self.now(), out);
            preceding += 1;
        } else if let Some(tex)=if in_game {self.hud_wifi_indicator}else{self.wifi_indicator} {
            slot_ui::draw_corner_indicator(self.canvas(),self.battery,self.battery_percent,tex,preceding,out);
            // switched on, not connected: a reminder it is drawing power, dimmed
            if self.wifi_idle {dimmed.push(tex);}
            preceding += 1;
        }
        if let Some(tex)=self.radio_indicator {
            slot_ui::draw_corner_indicator(self.canvas(),self.battery,self.battery_percent,tex,preceding,out);
            if !(self.bluetooth_active() || self.controllers) {dimmed.push(tex);}
            preceding += 1;
        }
        if let Some(tex)=self.pad_indicator.filter(|_|self.controllers) {
            slot_ui::draw_corner_indicator(self.canvas(),self.battery,self.battery_percent,tex,preceding,out);
            preceding += 1;
        }
        if let Some(tex) = self.ra_sync_indicator {
            slot_ui::draw_corner_indicator(self.canvas(),self.battery,self.battery_percent,tex,preceding,out);
            preceding += 1;
        }
        if self.kids.active {
            if let Some(tex)=self.kid_status_icon {
                slot_ui::draw_corner_kid(self.canvas(),self.battery,self.battery_percent,tex,preceding,out);
            }
        }
        self.status_motion.apply(&mut out[audio_start..]);
        for draw in &mut out[audio_start..] {
            if let Draw::Tex{tex,alpha,..}=draw {if dimmed.contains(tex) {*alpha*=IDLE_RADIO_ALPHA;}}
        }
        if let Some(activity)=self.ra_sync_indicator {
            // Keep activity visible throughout a slow, continuous three-second breath.
            let phase=(self.now()%3000) as f32/3000.0*std::f32::consts::TAU;
            let pulse=0.72+0.28*phase.cos();
            for draw in &mut out[audio_start..] {
                if let Draw::Tex{tex,alpha,..}=draw {if *tex==activity {*alpha*=pulse;}}
            }
        }
    }

    fn draw_about_hint_backings(&self, hints: &[Draw], out: &mut Vec<Draw>) {
        if !self.about_motion.active() { return; }
        let mut sticker = Vec::new();
        slot_ui::draw_about_sticker(self.canvas(), self.sticker_face, &mut sticker);
        self.about_motion.transform(self.canvas(), &mut sticker);
        let Some(Draw::Tex { x: sx, y: sy, w: sw, h: sh, .. }) = sticker.first().copied() else { return; };
        // Captions keep their established backdrop contrast. Give each a small
        // local surface only while the moving black label passes behind it.
        // Merge crossfading legends on each side so their backings do not stack.
        let mut bounds: [Option<[f32; 5]>; 2] = [None, None];
        for d in hints {
            if let Draw::Tex { x, y, w, h, alpha, .. } | Draw::Part { x, y, w, h, alpha, .. } = *d {
                // Cached custom pages can put several actions in one broad
                // atlas slice; never turn that slice into a footer-wide bar.
                if w > 180.0 || h > 44.0 { continue; }
                let side = usize::from(x + w / 2.0 > self.canvas().w / 2.0);
                let b = [x, y, x + w, y + h, alpha];
                bounds[side] = Some(bounds[side].map_or(b, |a| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3]), a[4].max(b[4])]));
            }
        }
        let contrast = self.footer_contrast.unwrap_or([self.light(); 2]);
        for (side, b) in bounds.into_iter().enumerate().filter_map(|(i,b)|b.map(|b|(i,b))) {
            if b[2] - b[0] > 180.0 { continue; }
            let gap = (sx - b[2]).max(b[0] - (sx + sw)).max(sy - b[3]).max(b[1] - (sy + sh));
            let cover = ((18.0 - gap) / 18.0).clamp(0.0, 1.0);
            let cover = cover * cover * (3.0 - 2.0 * cover);
            let alpha = cover * b[4] * self.menu_motion.reveal() * 0.96;
            let rgb = if contrast[side] { [0.96, 0.975, 0.97] } else { [0.13, 0.145, 0.16] };
            slot_ui::expressive::rounded(out, b[0] - 6.0, b[1] - 4.0, b[2] - b[0] + 12.0, b[3] - b[1] + 8.0, 20.0, [rgb[0], rgb[1], rgb[2], alpha]);
        }
    }

    fn draw_menu_hardware(&self, out: &mut Vec<Draw>) {
        let cart = match &self.phase {
            Phase::Playing { cart } | Phase::Ejecting { cart, .. } => Some(cart.as_str()),
            _ => self.settings_return_game.as_deref(),
        };
        let begin = out.len();
        if let Some(cart) = cart { self.draw_seated_mouth(cart, out); }
        else { draw_empty_slot(self.canvas(), self.slot_faces, out); }
        if self.about_motion.active() {
            // Continue the front shell over the cartridge below the mouth.
            slot_ui::draw_about_body(self.canvas(), self.about_body_face, out);
            slot_ui::draw_about_sticker(self.canvas(), self.sticker_face, out);
            self.about_motion.transform(self.canvas(), &mut out[begin..]);
            if cart.is_some() { shift_down(&mut out[begin..], self.menu_footer_offset() * (1.0 - self.about_motion.value())); }
            self.about_motion.clip_hardware(self.canvas(), out, begin);
        } else if cart.is_some() { shift_down(&mut out[begin..], self.menu_footer_offset()); }
    }

    fn draw_seated_mouth(&self, stem: &str, out: &mut Vec<Draw>) {
        let Some((cart, face)) = self.shelf().find(stem) else {
            return;
        };
        let (rest, scale) = self.shelf().selected_at(self.canvas());
        SlotChrome {
            cart,
            face,
            rest,
            scale,
            seat: 1.0,
            alert: None,
            dim: 0.0,
            screen: 0.0,
            game: false,
            over: true,
            behind: self.shelf().behind(stem),
            slot: self.slot_faces,
            canvas: self.canvas(),
        }
        .draw(out);
    }

    fn draw_prompt(&self, faces: &[(TexId, u32, u32)], out: &mut Vec<Draw>) {
        out.push(Draw::Rect {
            x: 0.0,
            y: 0.0,
            w: self.canvas().w,
            h: OUT_H as f32,
            colour: [0.0, 0.0, 0.0, 1.0],
        });
        let [title, detail, no, yes] = match faces[..] {
            [a, b, c, d] => [a, b, c, d],
            _ => return,
        };
        let top = ((OUT_H - title.2 - REPAIR_GAP - detail.2) / 2) as f32;
        for ((tex, w, h), y) in [(title, top), (detail, top + (title.2 + REPAIR_GAP) as f32)] {
            out.push(Draw::Tex {
                x: self.canvas().centred(w as f32).floor(),
                y,
                w: w as f32,
                h: h as f32,
                tex,
                alpha: 1.0,
            });
        }
        self.draw_side_legend((no.0, no.1), false, LINK_LEGEND_Y, out);
        self.draw_side_legend((yes.0, yes.1), true, LINK_LEGEND_Y, out);
    }

    fn draw_about_legend(&self, out: &mut Vec<Draw>) {
        let Some(faces) = &self.quick_menu_faces else {
            return;
        };
        let contrast=self.footer_contrast.unwrap_or([self.light();2]);
        let back=if contrast[0]{faces.legend_light[0]}else{faces.legend[0]};
        let restart=if contrast[1]{faces.legend_light[4]}else{faces.legend[4]};
        self.draw_side_legend(back, false, LINK_LEGEND_Y, out);
        self.draw_side_legend(restart, true, LINK_LEGEND_Y, out);
    }

    fn draw_menu_legends(&self, row: QuickRow, y: f32, out: &mut Vec<Draw>) {
        let Some(faces) = &self.quick_menu_faces else {
            return;
        };
        let contrast=self.footer_contrast.unwrap_or([self.light();2]);
        let [back,_,_,resume,..]=if contrast[0]{faces.legend_light}else{faces.legend};
        let [_,change,open,_,_,set,clear,reset]=if contrast[1]{faces.legend_light}else{faces.legend};
        if row.binds() {
            let seen = |w: u32| w.saturating_sub(HINT_EDGE) as f32;
            let legends = match self.page_is_default(row) {
                true => vec![back, clear, set],
                false => vec![back, reset, clear, set],
            };
            let room = self.canvas().w - 2.0 * LINK_LEGEND_EDGE;
            let gap = (room - legends.iter().map(|l| seen(l.1)).sum::<f32>())
                / (legends.len() - 1) as f32;
            let mut x = LINK_LEGEND_EDGE;
            for (tex, w) in legends {
                out.push(Draw::Tex {
                    x: x.round(),
                    y,
                    w: w as f32,
                    h: slot_ui::MENU_HINT_H as f32,
                    tex,
                    alpha: 1.0,
                });
                x += seen(w) + gap;
            }
            return;
        }
        let left = match row.page() == QuickRow::PLAY {
            true => resume,
            false => back,
        };
        self.draw_side_legend(left, false, y, out);
        let right = if row.opens() || (row==QuickRow::AutomaticTime && !self.network.as_ref().is_some_and(|m|m.wifi_connected())) { open } else { change };
        self.draw_side_legend(right, true, y, out);
    }

    fn draw_side_legend(&self, face: (TexId, u32), right: bool, y: f32, out: &mut Vec<Draw>) {
        let seen = face.1.saturating_sub(HINT_EDGE) as f32;
        let x = if right {
            (self.canvas().w - LINK_LEGEND_EDGE - seen).round()
        } else {
            LINK_LEGEND_EDGE
        };
        out.push(Draw::Tex {
            x,
            y,
            w: face.1 as f32,
            h: slot_ui::MENU_HINT_H as f32,
            tex: face.0,
            alpha: 1.0,
        });
    }

    fn chrome(&self, stem: &str, dim: f32, out: &mut Vec<Draw>) {
        let Some((cart, face)) = self.shelf().find(stem) else {
            return;
        };
        let begin=out.len();
        let alpha = self.alert_alpha();
        let (rest, scale) = self.shelf().selected_at(self.canvas());
        SlotChrome {
            cart,
            face,
            rest,
            scale,
            seat: self.seat(),
            alert: self.alert_face.filter(|_| alpha > 0.0).map(|t| (t, alpha)),
            dim,
            screen: self.screen,
            game: self.panel_lit(),
            over: !self.powering_up()
                && !matches!(
                    &self.phase,
                    Phase::Inserting { resumed: true, .. }
                        | Phase::Playing { .. }
                        | Phase::Ejecting { .. }
                ),
            behind: self.shelf().behind(stem),
            slot: self.slot_faces,
            canvas: self.canvas(),
        }
        .draw_with_marks(self.shelf().star_for(stem), self.shelf().kid_for(stem), out);
        if matches!(self.phase,Phase::Ejecting{..}) {shift_down(&mut out[begin..],self.menu_footer_offset());}
    }

    pub fn alert_visible(&self) -> bool {
        self.alert_alpha() > 0.0
    }

    pub fn alert_alpha(&self) -> f32 {
        let (Some(from), Phase::Ejecting { t, .. }) = (self.refused_from, &self.phase) else {
            return 0.0;
        };
        let span = EJECT_S - from;
        if span <= 0.0 {
            return 0.0;
        }
        let u = ((t - from) / span).clamp(0.0, 1.0);
        ((ALERT_GONE - u) / (ALERT_GONE - ALERT_HOLD)).clamp(0.0, 1.0)
    }

    pub fn set_alert_face(&mut self, face: TexId) {
        self.alert_face = Some(face);
    }

    pub fn set_shell_switch_faces(&mut self, faces: [[TexId; 2]; 4]) {
        self.power_switch_faces = Some(faces);
    }

    pub fn set_power_switch_faces(&mut self, faces: [[TexId; 2]; 2]) {
        self.power_switch_faces = Some([faces[0], faces[1], faces[0], faces[1]]);
    }

    pub fn set_repair_faces(&mut self, faces: Vec<(TexId, u32, u32)>) {
        self.repair_faces = faces;
    }

    pub fn set_delete_faces(&mut self, faces: Vec<(TexId, u32, u32)>) {
        self.delete_faces = faces;
    }

    pub fn delete_prompt(&self) -> bool {
        self.delete_prompt
    }

    pub fn set_reset_faces(&mut self, faces: Vec<(TexId, u32, u32)>) {
        self.reset_faces = faces;
    }

    pub fn set_shutdown_faces(&mut self, faces: Vec<(TexId, u32, u32)>) {
        self.shutdown_faces = faces;
    }

    pub fn set_core_interior_face(&mut self, interior: TexId) {
        self.core_interior_face = Some(interior);
    }

    pub fn set_core_board_faces(&mut self, board: TexId, lid: TexId) {
        self.core_board_face = Some(board);
        self.core_lid_face = Some(lid);
        self.core_faces_stem = self.selected_stem().map(str::to_string);
    }

    pub fn set_core_part_faces(
        &mut self,
        sockets: Vec<TexId>,
        chips: Vec<TexId>,
        blank: TexId,
        shadow: TexId,
    ) {
        self.core_socket_faces = sockets;
        self.core_chip_faces = chips;
        self.core_blank_chip_face = Some(blank);
        self.core_chip_shadow_face = Some(shadow);
    }

    pub fn set_core_legend_faces(&mut self, faces: Vec<(TexId, u32)>) {
        self.core_legend_faces = faces;
    }

    pub fn set_link_menu_faces(&mut self, faces: Vec<(TexId, u32, u32)>) {
        self.link_menu_faces = faces;
    }

    pub fn set_link_linked_face(&mut self, face: (TexId, u32, u32)) {
        self.link_linked_face = Some(face);
    }

    pub fn set_link_step_faces(&mut self, faces: Vec<(TexId, u32, u32)>) {
        self.link_step_faces = faces;
    }

    pub fn set_link_fail_faces(&mut self, faces: Vec<(TexId, u32, u32)>) {
        self.link_fail_faces = faces;
    }

    pub fn set_link_legend_faces(&mut self, faces: Vec<(TexId, u32)>) {
        self.link_legend_faces = faces;
    }

    pub fn set_link_sprites(&mut self, sprites: LinkSprites) {
        self.link_sprites = Some(sprites);
    }

    pub fn set_link_shot(&mut self, tex: Option<TexId>) {
        self.link_shot = tex;
    }

    pub fn set_link_port(&mut self, tex: TexId) {
        if let Some(sprites) = &mut self.link_sprites {
            sprites.port.tex = tex;
        }
    }

    pub fn link_sprites_ready(&self) -> bool {
        self.link_sprites.is_some()
    }

    fn core_picker_shown(&self) -> Option<CorePicker> {
        self.core_picker.filter(|p| !p.waiting())
    }

    fn draw_core_picker(&self, picker: &CorePicker, out: &mut Vec<Draw>) {
        let now = self.now();
        let progress = picker.openness(now);
        let lift = lift_of(progress);
        let (rest, scale) = self.shelf().selected_at(self.canvas());
        let shelf = shelf_cart_at(rest, scale);
        let board = board_from(self.canvas(), shelf, progress);
        let zoom = board_zoom(board);
        let ready = self.core_faces_ready();

        if ready {
            if let Some(tex) = self.core_interior_face {
                out.push(Draw::Tex {
                    x: board.x,
                    y: board.y,
                    w: board.w,
                    h: board.h,
                    tex,
                    alpha: 1.0,
                });
            }
            if let Some(tex) = self.core_board_face {
                out.push(Draw::Tex {
                    x: board.x,
                    y: board.y,
                    w: board.w,
                    h: board.h,
                    tex,
                    alpha: 1.0,
                });
            }
            for (i, tex) in self.core_socket_faces.iter().copied().enumerate() {
                let (x, y) = on_board(board, SOCKET_U[i], SOCKET_V);
                out.push(Draw::Tex {
                    x: x.round(),
                    y: y.round(),
                    w: SOCKET_W as f32 * zoom,
                    h: SOCKET_H as f32 * zoom,
                    tex,
                    alpha: 1.0,
                });
            }

            let chip = picker.chip(now);
            let u = CHIP_U[0] + (CHIP_U[1] - CHIP_U[0]) * chip.across;
            if chip.lift > 0.0 {
                if let Some(tex) = self.core_chip_shadow_face {
                    let (cx, cy) = on_board(board, u + 19.0, CHIP_V + 29.4);
                    let (w, h) = (SHADOW_W as f32 * zoom, SHADOW_H as f32 * zoom);
                    out.push(Draw::Tex {
                        x: cx - w / 2.0,
                        y: cy - h / 2.0,
                        w,
                        h,
                        tex,
                        alpha: 0.6 * chip.lift * lift,
                    });
                }
            }
            let face = match chip.seated {
                Some(core) => self.core_chip_faces.get(core.index()).copied(),
                None => self.core_blank_chip_face,
            };
            if let Some(tex) = face {
                let (x, y) = on_board(board, u, CHIP_V - HOP_LIFT * chip.lift);
                let body = Placed {
                    x: x + chip.shake,
                    y,
                    w: CHIP_W as f32 * zoom,
                    h: CHIP_H as f32 * zoom,
                };
                let at = grown(body, TURN_PAD as f32 * zoom);
                out.push(Draw::Turned {
                    x: at.x.round(),
                    y: at.y.round(),
                    w: at.w,
                    h: at.h,
                    tex,
                    alpha: 1.0,
                    turn: chip.tip,
                });
            }
        }

        if let Some(tex) = self.core_chip_shadow_face {
            let (lid, _) = lid_from(self.canvas(), shelf, progress);
            let k = lid.w / lid_at(self.canvas(), 1.0).0.w;
            let (w, h) = (LID_SHADOW_W * k, LID_SHADOW_H * k);
            out.push(Draw::Tex {
                x: lid.x + (lid.w - w) / 2.0,
                y: lid.y + lid.h + LID_SHADOW_DROP * k - h / 2.0,
                w,
                h,
                tex,
                alpha: LID_SHADOW_ALPHA * lift,
            });
        }

        if ready {
            if let Some(tex) = self.core_lid_face {
                let (lid, turn) = lid_from(self.canvas(), shelf, progress);
                let at = grown(lid, TURN_PAD as f32 * lid.w / CART_W as f32);
                out.push(Draw::Turned {
                    x: at.x,
                    y: at.y,
                    w: at.w,
                    h: at.h,
                    tex,
                    alpha: 1.0,
                    turn,
                });
            }
        } else if let Some((_, Some(tex))) = self
            .selected_stem()
            .and_then(|stem| self.shelf().find(stem))
        {
            let (lid, turn) = lid_from(self.canvas(), shelf, progress);
            out.push(Draw::Turned {
                x: lid.x,
                y: lid.y,
                w: lid.w,
                h: lid.h,
                tex,
                alpha: 1.0,
                turn,
            });
        }

        if let Some(stem) = self.selected_stem() {
            if let (Some((cart, _)), Some(star)) =
                (self.shelf().find(stem), self.shelf().star_for(stem))
            {
                let (lid, turn) = lid_from(self.canvas(), shelf, progress);
                slot_ui::draw_star(cart, star, lid, 1.0, turn, out);
            }
            if let (Some((cart, _)), Some(kid)) =
                (self.shelf().find(stem), self.shelf().kid_for(stem))
            {
                let (lid, turn) = lid_from(self.canvas(), shelf, progress);
                slot_ui::draw_kid(cart, kid, lid, 1.0, turn, out);
            }
        }

        if let [cancel, swap, choose, ..] = self.core_legend_faces.as_slice() {
            let seen = |w: u32| w.saturating_sub(HINT_EDGE) as f32;
            let studio = self.core_legend_faces.get(3).copied().filter(|_| !self.kids.active);
            let mut x = match studio {
                Some((_, width)) => self.canvas().centred(
                    seen(cancel.1) + seen(swap.1) + seen(choose.1) + seen(width)
                        + 3.0 * CORE_LEGEND_GAP,
                ),
                None => self.canvas().centred(seen(swap.1)) - CORE_LEGEND_GAP - seen(cancel.1),
            };
            for (tex, w) in [Some(*cancel), Some(*swap), Some(*choose), studio].into_iter().flatten() {
                out.push(Draw::Tex {
                    x: x.round(),
                    y: CORE_LEGEND_Y,
                    w: w as f32,
                    h: slot_ui::MENU_HINT_H as f32,
                    tex,
                    alpha: lift,
                });
                x += seen(w) + CORE_LEGEND_GAP;
            }
        }
    }

    fn draw_game_menu(&self, menu: GameMenu, out: &mut Vec<Draw>) {
        let canvas = self.canvas();
        if let Some(tex) = self.link_shot {
            out.push(Draw::Tex {
                x: 0.0,
                y: 0.0,
                w: canvas.w,
                h: OUT_H as f32,
                tex,
                alpha: 1.0,
            });
        }
        out.push(Draw::Rect {
            x: 0.0,
            y: 0.0,
            w: canvas.w,
            h: OUT_H as f32,
            colour: LINK_SCRIM,
        });
        if let Some(sprites) = &self.link_sprites {
            crate::link_screen::draw_link_art(
                self.canvas(),
                menu,
                self.link_hardware,
                self.now(),
                sprites,
                out,
            );
        }
        let line = match menu {
            GameMenu::Pick(role) => self.link_menu_faces.get(role.index()).copied(),
            GameMenu::Working { step, .. } => self
                .link_step_faces
                .get(step.shown(self.radio.warmed()).index())
                .copied(),
            GameMenu::Linked { .. } => self.link_linked_face,
            GameMenu::Failed { fail, .. } => fail
                .shown()
                .and_then(|i| self.link_fail_faces.get(i).copied()),
            GameMenu::Unplug { .. } => None,
        };
        if let Some((tex, w, h)) = line {
            out.push(Draw::Tex {
                x: canvas.centred(w as f32).round(),
                y: LINK_TEXT_Y,
                w: w as f32,
                h: h as f32,
                tex,
                alpha: 1.0,
            });
        }
        let switchable = self.seated().is_some_and(|stem| self.link_switchable(stem));
        let (left, right): (&[LinkLegend], &[LinkLegend]) = match menu {
            GameMenu::Pick(_) if switchable => (&[LinkLegend::Cancel], &[LinkLegend::Mode]),
            GameMenu::Pick(_) => (&[LinkLegend::Cancel], &[LinkLegend::Link]),
            GameMenu::Working { .. } => (&[LinkLegend::Cancel], &[]),
            GameMenu::Linked { opened: true, .. } => (&[LinkLegend::Back], &[LinkLegend::EndLink]),
            GameMenu::Linked { .. } => (&[], &[]),
            GameMenu::Failed { .. } => (&[], &[LinkLegend::Ok]),
            GameMenu::Unplug { .. } => (&[], &[]),
        };
        let (left, right) = (self.link_faces(left), self.link_faces(right));
        let room = self.canvas().w - 2.0 * LINK_LEGEND_EDGE;
        if link_keys_w(&left) + link_keys_w(&right) + LINK_LEGEND_GAP <= room {
            self.draw_link_keys(&left, false, out);
            self.draw_link_keys(&right, true, out);
            return;
        }
        let all: Vec<(TexId, u32)> = left.into_iter().chain(right).collect();
        let seen = |w: u32| w.saturating_sub(HINT_EDGE) as f32;
        let gap = (room - all.iter().map(|(_, w)| seen(*w)).sum::<f32>())
            / all.len().saturating_sub(1).max(1) as f32;
        let mut x = LINK_LEGEND_EDGE;
        for (tex, w) in all {
            out.push(Draw::Tex {
                x: x.round(),
                y: LINK_LEGEND_Y,
                w: w as f32,
                h: MOUTH_H,
                tex,
                alpha: 1.0,
            });
            x += seen(w) + gap;
        }
    }

    fn link_faces(&self, keys: &[LinkLegend]) -> Vec<(TexId, u32)> {
        keys.iter()
            .filter_map(|k| self.link_legend_faces.get(k.index()).copied())
            .collect()
    }

    fn draw_link_keys(&self, faces: &[(TexId, u32)], right: bool, out: &mut Vec<Draw>) {
        if faces.is_empty() {
            return;
        }
        let seen = |w: u32| w.saturating_sub(HINT_EDGE) as f32;
        let total = link_keys_w(faces);
        let mut x = if right {
            (self.canvas().w - LINK_LEGEND_EDGE - total).round()
        } else {
            LINK_LEGEND_EDGE
        };
        for &(tex, w) in faces {
            out.push(Draw::Tex {
                x,
                y: LINK_LEGEND_Y,
                w: w as f32,
                h: slot_ui::MENU_HINT_H as f32,
                tex,
                alpha: 1.0,
            });
            x += seen(w) + LINK_LEGEND_GAP;
        }
    }

    fn auto_link(&self, stem: &str) -> Option<(&Cart, LinkKind)> {
        let cart = self.shelf().carts.iter().find(|c| c.stem == stem)?;
        let auto = link_kind(&cart.code, &cart.title, slot_store::header_clean(&cart.rom));
        Some((cart, auto))
    }

    fn on_shelf(&self) -> bool {
        matches!(self.phase, Phase::Shelf) && !self.network.as_ref().is_some_and(|m|m.visible)
    }

    pub fn browsed_rom(&self) -> Option<&std::path::Path> {
        if !self.on_shelf() {
            return None;
        }
        let shelf = self.shelf();
        shelf.carts.get(shelf.index).map(|c| c.rom.as_path())
    }

    fn insert(&mut self, clean: bool) {
        if !self.kid_can_launch() {
            return;
        }
        if !self.on_shelf() {
            return;
        }
        if self.network.as_mut().is_some_and(|m|!m.local_files_ready()) {self.play_held=None;return;}
        let at = self.shelf().index;
        let Some(cart) = self.shelf_mut().carts.get_mut(at).map(|c| {
            c.read_header();
            c.stem.clone()
        }) else {
            return;
        };
        eprintln!(
            "advance: launch: insert {cart} at {:.1} ms",
            crate::boot_time::ms()
        );
        self.play_held = None;
        self.refusal = None;
        self.refused_from = None;
        if let Some(mark) = &self.loading {
            mark.set(&cart);
            self.marked = true;
            self.playing_since = None;
        }
        self.phase = Phase::Inserting {
            cart,
            t: 0.0,
            core_ready: false,
            resumed: false,
            clean,
        };
    }

    pub fn starting_clean(&self) -> bool {
        matches!(self.phase, Phase::Inserting { clean: true, .. })
    }

    fn play_hold(&mut self) {
        let Some(at) = self.play_held else {
            return;
        };
        if !self.on_shelf() {
            self.play_held = None;
            return;
        }
        if self.now().saturating_sub(at) >= PLAY_HOLD_MS {
            self.insert(true);
        }
    }

    fn eject(&mut self) {
        if self.single_cart() && !self.kids.active {
            return self.refuse();
        }
        let depth = self.seat();
        self.shot_wanted = false;
        self.eject_strip=self.shows_game();
        self.eject_close_s=if self.in_game_menu.is_none() {0.28}else{POWER_OFF_S};
        self.eject_overlay = match self.shows_game() && !self.framed_panel() {
            true => self.overlay_slide(),
            false => 0.0,
        };
        self.in_game_menu = None;
        let cart = match &mut self.phase {
            Phase::Playing { cart } | Phase::Inserting { cart, .. } => std::mem::take(cart),
            _ => return,
        };
        self.end_link();
        self.close_game_menu();
        self.flush_eject(&cart);
        self.pending = None;
        self.refusal = None;
        self.refused_from = None;
        self.phase = Phase::Ejecting {
            cart,
            t: if depth >= 1.0 {
                -EJECT_HOLD_S
            } else {
                slot_ui::eject_progress_for_depth(depth) * EJECT_S
            },
        };
    }

    fn flush_eject(&mut self, stem: &str) {
        self.settle_saves();
        let (Some(root), Some(snapshot)) = (&self.root, &self.snapshot) else {
            return;
        };
        let (state, sav) = match snapshot.state() {
            Some(state) => trusted_write(snapshot.as_ref(), state, "eject"),
            None => {
                eprintln!("advance: eject: the core gave up no state");
                (None, None)
            }
        };
        let state = state.filter(|_| self.state.eject_save);
        self.state_writer.flush();
        match persist::eject(
            root,
            self.platform,
            self.core,
            stem,
            state.as_deref(),
            sav.as_deref(),
            &self.state,
        ) {
            Ok(()) => {
                self.state.cart = None;
                self.state.cart_platform = None;
                self.card_writes.ok("eject");
            }
            Err(e) => {
                eprintln!("advance: eject: {e}");
                self.card_writes.failed("eject", &e);
            }
        }
    }

    fn lid_close(&mut self) {
        // on the TV the lid is shut to get it out of the way: keep playing
        if self.on_tv {
            return;
        }
        // the TV was unplugged with the lid shut: time to open it and play on
        let now = self.now();
        if self.left_tv_until.take().is_some_and(|until| now <= until) {
            self.lid_wait = Some(now + LID_AFTER_TV_MS);
            return;
        }
        self.lid_wait = None;
        self.close_lid_now();
    }

    /// The lid's own setting: sleep, deep sleep or power off.
    fn close_lid_now(&mut self) {
        match self.power_settings.lid_close {
            2 => {
                self.flush_resume();
                self.begin_power_off();
            }
            1 => {
                self.doze();
                self.suspend_pending = true;
            }
            _ => self.doze(),
        }
    }

    pub fn suspend_requested(&self) -> bool {
        self.suspend_pending && !self.shutting_down() && matches!(self.phase, Phase::Doze { .. })
    }

    /// Requested and nothing holds it back: `suspend_if_requested` will sleep now.
    pub fn suspend_ready(&self) -> bool {
        // Let the editor commit and the sharing worker close all writers before freezing them.
        self.suspend_requested()
            && !self.studio.as_ref().is_some_and(|m| m.busy())
            && !self.network.as_ref().is_some_and(|m| !m.flush_ready())
    }

    pub fn suspend_if_requested(&mut self) {
        if !self.suspend_ready() {
            return;
        }
        self.suspend_pending = false;
        self.settle_saves();
        let timeout = self.sleep_duration();
        let result = match &mut self.power {
            Some(power) => power.suspend(timeout),
            None => Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "Deep sleep unavailable",
            )),
        };
        if matches!(result, Ok(true)) {
            self.begin_power_off();
            return;
        }
        // Kernel returns after wake (or failure). Consume the waking Power event.
        self.wake();
        self.wake_guard = Some(std::time::Instant::now() + std::time::Duration::from_millis(750));
        if let Err(e) = result {
            eprintln!("advance: suspend: {e}");
            self.hud.toast(Toast::SleepUnavailable, self.now());
        }
    }

    fn doze(&mut self) {
        if let Some(menu)=&mut self.studio {menu.finish();}
        if let Some(network)=&mut self.network {network.set_sharing_allowed(false);}
        if let Some(cart)=self.settings_return_game.take(){self.phase=Phase::Playing{cart};}
        if self.link_active() {
            self.end_link();
        }
        self.close_game_menu();
        self.core_picker = None;
        self.shot_wanted = false;
        if matches!(self.phase, Phase::Doze { .. }) {
            return;
        }
        self.state_writer.flush();
        self.flush_resume();
        let cart = match &mut self.phase {
            Phase::Playing { cart } | Phase::Polaroids { cart } => Some(std::mem::take(cart)),
            _ => None,
        };
        let row = self.album_row();
        self.shot_viewer = None;
        if std::mem::take(&mut self.states_from_menu) {
            self.in_game_menu = Some(row);
        }
        self.polaroids = None;
        self.phase = Phase::Doze { cart };
        self.tick_play_history();
        // Record the pause even when no frame runs during hardware suspend.
        self.tick_kid_policy();
        self.dozed_at = self.now();
        self.radio.ask(RadioJob::Cool);
        if let Some(power) = &mut self.power {
            power.on_close();
        }
    }

    fn wake(&mut self) {
        self.suspend_pending = false;
        let Phase::Doze { cart } = &mut self.phase else {
            return;
        };
        self.phase = match cart.take() {
            Some(cart) => Phase::Playing { cart },
            None => Phase::Shelf,
        };
        if let Some(power) = &mut self.power {
            power.on_open();
        }
        self.sync_display_schedule();
        self.history_tick = None;
        self.tick_play_history();
        // Enforce persisted deadlines before the caller can resume the core.
        self.tick_kid_policy();
    }

    pub fn on_doze_timeout(&mut self) {
        if !matches!(self.phase, Phase::Doze { .. }) {
            return;
        }
        self.begin_power_off();
    }

    fn power_press(&mut self) {
        if std::mem::take(&mut self.woke_on_press) {
            return;
        }
        match self.phase {
            Phase::Doze { .. } => self.wake(),
            _ => self.doze(),
        }
    }

    fn hold_power(&mut self) {
        self.flush_resume();
        self.begin_power_off();
    }

    fn begin_repair(&mut self) {
        self.repair_prompt = false;
        if self.shutting_down() {
            return;
        }
        self.repairing = true;
        self.act_at = self.now() + SHUTDOWN_SHOW_MS;
        self.set_led(LedState::Off);
    }

    fn begin_restart(&mut self) {
        if let Some(menu)=&mut self.studio {menu.finish();}
        if let Some(menu)=&mut self.network {menu.set_sharing_allowed(false);}
        if self.shutting_down() {
            return;
        }
        self.remember_shelf();
        self.restarting = true;
        self.act_at = self.now() + SHUTDOWN_SHOW_MS;
        self.set_led(LedState::Off);
    }

    fn open_core_picker(&mut self) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let Some(cart) = self.shelf().carts.get(self.shelf().index) else {
            return;
        };
        if cart.platform != Platform::Gba {
            return;
        }
        let seat = slot_store::core_for(&root, &cart.stem);
        let now = self.now();
        let mut picker = CorePicker::open(seat, now);
        if self.core_faces_ready() {
            picker.start(now);
        }
        self.core_picker = Some(picker);
        self.shelf_mut().release_hold();
        self.play_held = None;
    }

    fn core_faces_ready(&self) -> bool {
        self.core_faces_stem
            .as_deref()
            .is_some_and(|stem| self.selected_stem() == Some(stem))
    }

    fn core_picker_input(&mut self, action: Action) {
        if action == Action::GbaDown(Btn::Select) && !self.kids.active
            && self.core_picker.is_some_and(|p| !p.closing()) {
            let now=self.now();
            self.studio_after_picker=true;
            if let Some(picker)=&mut self.core_picker {picker.press(Press::Back,now);}
            return;
        }
        let press = match action {
            Action::GbaDown(Btn::Left) | Action::ShelfLeft => Press::Left,
            Action::GbaDown(Btn::Right) | Action::ShelfRight => Press::Right,
            Action::GbaDown(Btn::A) => Press::Keep,
            Action::GbaDown(Btn::B | Btn::Start) => Press::Back,
            _ => return,
        };
        let now = self.now();
        let Some(picker) = &mut self.core_picker else {
            return;
        };
        let outcome = picker.press(press, now);
        if let Outcome::Write(core) = outcome {
            self.write_core(core);
        }
    }

    fn open_game_menu(&mut self) {
        if self.game_menu.is_some() {
            return;
        }
        if self.link_active() {
            return self.refuse();
        }
        if self.core == Core::Mgba {
            let wireless = self
                .seated()
                .is_some_and(|stem| self.link_mode(stem).0 == LinkKind::Wireless);
            if wireless {
                self.hud.toast(Toast::NeedsGpsp, self.now());
                return;
            }
            self.link_hardware = LinkKind::Cable;
            self.radio.ask(RadioJob::Warm);
            self.game_menu = Some(GameMenu::Pick(self.last_role));
            return;
        }
        if self.platform != Platform::Gba {
            self.hud.toast(Toast::NoLink, self.now());
            return;
        }
        let carried = self
            .seated()
            .and_then(|stem| self.auto_link(stem))
            .is_some_and(|(cart, _)| link_carried(&cart.code, &cart.title));
        if !carried {
            self.hud.toast(Toast::NoLink, self.now());
            return;
        }
        if self.core != Core::Gpsp {
            self.hud.toast(Toast::NeedsGpsp, self.now());
            return;
        }
        let hardware = self
            .seated()
            .map_or(LinkKind::Cable, |stem| self.link_mode(stem).0);
        self.link_hardware = hardware;
        self.radio.ask(RadioJob::Warm);
        self.game_menu = Some(GameMenu::Pick(self.last_role));
    }

    fn game_menu_shortcut(&mut self) {
        let Some(client_id) = self.link_client_id() else {
            return self.open_game_menu();
        };
        let now = self.now();
        self.game_menu = Some(GameMenu::Linked {
            role: LinkRow::from_client_id(client_id),
            worked: now,
            since: now,
            opened: true,
        });
    }

    fn end_link_from_menu(&mut self) {
        let role = self
            .link_client_id()
            .map_or(self.last_role, LinkRow::from_client_id);
        self.end_link();
        self.hud.toast(Toast::LinkEnded, self.now());
        self.unplug(role);
    }

    fn unplug(&mut self, role: LinkRow) {
        self.game_menu = Some(GameMenu::Unplug {
            role,
            since: self.now(),
        });
    }

    pub fn set_radio_jobs(&mut self, jobs: Box<dyn RadioJobs>) {
        self.radio = jobs;
    }

    fn game_menu_input(&mut self, action: Action) {
        let Some(menu) = self.game_menu else {
            return;
        };
        match menu {
            GameMenu::Pick(role) => match action {
                Action::GbaDown(Btn::Left) | Action::GbaDown(Btn::Right) => {
                    self.last_role = role.other();
                    self.game_menu = Some(GameMenu::Pick(role.other()));
                }
                Action::GbaDown(Btn::Select) => self.switch_hardware(),
                Action::GbaDown(Btn::A) => self.pick_link(role),
                Action::GbaDown(Btn::B) | Action::GameMenu => self.close_game_menu(),
                _ => {}
            },
            GameMenu::Working { .. } => {
                if action == Action::GbaDown(Btn::B) {
                    if let Some(starting) = &mut self.starting {
                        starting.starter.cancel();
                    }
                    if let Some(reload) = &mut self.reload {
                        reload.cancelled = true;
                    }
                }
            }
            GameMenu::Linked { opened: true, .. } => match action {
                Action::GbaDown(Btn::A) => self.end_link_from_menu(),
                Action::GbaDown(Btn::B) | Action::GameMenu => self.close_game_menu(),
                _ => {}
            },
            GameMenu::Linked { .. } => {}
            GameMenu::Failed { .. } => {
                if matches!(
                    action,
                    Action::GbaDown(Btn::A) | Action::GbaDown(Btn::B) | Action::GameMenu
                ) {
                    self.close_game_menu();
                }
            }
            GameMenu::Unplug { .. } => {}
        }
    }

    pub fn start_link(&mut self, starter: LinkStarter, client_id: u16) {
        self.start_link_from(starter, client_id, self.now());
    }

    fn start_link_from(&mut self, starter: LinkStarter, client_id: u16, since: Millis) {
        if let Some(mut old) = self.starting.replace(LinkStarting { starter, client_id }) {
            old.starter.cancel();
        }
        self.game_menu = Some(GameMenu::Working {
            role: LinkRow::from_client_id(client_id),
            step: LinkStep::Radio,
            since,
        });
    }

    fn switch_hardware(&mut self) {
        let Some(stem) = self.seated().map(str::to_string) else {
            return;
        };
        if !self.link_switchable(&stem) {
            return self.refuse();
        }
        let other = self.link_hardware.other();
        self.link_hardware = other;
        self.link_choices.insert(stem, other);
    }

    fn link_switchable(&self, stem: &str) -> bool {
        self.core == Core::Gpsp
            && self
                .auto_link(stem)
                .is_some_and(|(cart, _)| link_dual(&cart.code, &cart.title))
    }

    fn pick_link(&mut self, role: LinkRow) {
        let Some(stem) = self.seated().map(str::to_string) else {
            return;
        };
        let loaded = self.link_loaded.unwrap_or("auto");
        if self.core == Core::Mgba {
            let player = role.client_id() as u8;
            if self.link_player == Some(player) {
                return self.start_link(
                    LinkStarter::spawn(role.role(), link_port()),
                    role.client_id(),
                );
            }
            if self.snapshot.as_ref().is_some_and(|s| !s.resume_trusted()) {
                return self.refuse();
            }
            self.link_player = Some(player);
            self.link_reload = Some((stem.clone(), loaded));
            self.reload = Some(Reload {
                stem,
                role,
                cancelled: false,
                from: self.link_hardware,
                from_serial: loaded,
                fallback: false,
            });
            self.game_menu = Some(GameMenu::Working {
                role,
                step: LinkStep::Radio,
                since: self.now(),
            });
            return;
        }
        let (_, serial) = self.link_mode(&stem);
        if serial == loaded {
            return self.start_link(
                LinkStarter::spawn(role.role(), link_port()),
                role.client_id(),
            );
        }
        if self.snapshot.as_ref().is_some_and(|s| !s.resume_trusted()) {
            return self.refuse();
        }
        self.link_reload = Some((stem.clone(), serial));
        self.reload = Some(Reload {
            stem,
            role,
            cancelled: false,
            from: self.link_hardware.other(),
            from_serial: loaded,
            fallback: false,
        });
        self.game_menu = Some(GameMenu::Working {
            role,
            step: LinkStep::Radio,
            since: self.now(),
        });
    }

    fn refuse_seated(&mut self) {
        self.close_game_menu();
        self.pending = None;
        let caught = self.seat();
        let cart = match &mut self.phase {
            Phase::Playing { cart } => Some(std::mem::take(cart)),
            Phase::Doze { cart } => {
                *cart = None;
                None
            }
            _ => None,
        };
        if let Some(cart) = cart {
            self.refuse_out(cart, caught);
        }
    }

    fn close_game_menu(&mut self) {
        self.game_menu = None;
        if let Some(mut starting) = self.starting.take() {
            starting.starter.cancel();
        }
        if !self.link_active() {
            self.radio.ask(RadioJob::Cool);
        }
        let uncollected =
            self.link_reload.is_some() && self.reload.as_ref().is_some_and(|r| !r.fallback);
        if uncollected {
            self.link_reload = None;
            self.reload = None;
        } else if let Some(reload) = &mut self.reload {
            reload.cancelled = true;
        }
    }

    fn working_role(&self, client_id: u16) -> (LinkRow, Millis) {
        match self.game_menu {
            Some(GameMenu::Working { role, since, .. }) => (role, since),
            _ => (LinkRow::from_client_id(client_id), self.now()),
        }
    }

    fn poll_link(&mut self) {
        let Some(mut starting) = self.starting.take() else {
            return;
        };
        match starting.starter.poll() {
            None => self.starting = Some(starting),
            Some(LinkProgress::At(step)) => {
                if let Some(GameMenu::Working { role, since, .. }) = self.game_menu {
                    self.game_menu = Some(GameMenu::Working { role, step, since });
                }
                self.starting = Some(starting);
            }
            Some(LinkProgress::Ready(link)) => {
                let (role, worked) = self.working_role(starting.client_id);
                self.game_menu = Some(GameMenu::Linked {
                    role,
                    worked,
                    since: self.now(),
                    opened: false,
                });
                self.begin_link(starting.client_id);
                self.link_transport = Some((starting.client_id, Box::new(link)));
            }
            Some(LinkProgress::Failed(LinkFail::Cancelled)) => self.game_menu = None,
            Some(LinkProgress::Failed(fail)) => {
                let (role, worked) = self.working_role(starting.client_id);
                self.game_menu = Some(GameMenu::Failed {
                    role,
                    fail,
                    worked,
                    since: self.now(),
                });
            }
        }
    }

    fn write_core(&self, core: Core) {
        let (Some(root), Some(cart)) = (
            self.root.clone(),
            self.shelf().carts.get(self.shelf().index),
        ) else {
            return;
        };
        if let Err(e) = slot_store::write_selected_core(&root, &cart.stem, core) {
            eprintln!("advance: core: could not write selected_core.txt: {e}");
        }
    }

    fn begin_power_off(&mut self) {
        if let Some(menu)=&mut self.studio {menu.finish();}
        if let Some(menu)=&mut self.network {menu.set_sharing_allowed(false);}
        if self.powering_off {
            return;
        }
        if self.link_active() {
            self.end_link();
        }
        self.close_game_menu();
        self.remember_shelf();
        self.powering_off = true;
        self.power_click_at = Some(self.now() + slot_ui::POWER_SWITCH_SLIDE_MS);
        self.act_at = self.now() + slot_ui::POWER_SWITCH_MS;
        self.set_led(LedState::Off);
    }

    pub fn on_battery(&mut self, b: Battery) {
        self.battery=Some(b);
        let charging=matches!(b.charge,Charge::Charging|Charge::Full);
        let was_charging=self.last_charge.is_some_and(|c|matches!(c,Charge::Charging|Charge::Full));
        if charging && !was_charging {
            self.charging_notice_at=Some(self.now());
            // Initial battery discovery can already be plugged in. Only an
            // observed unplugged-to-plugged transition makes a connection sound.
            if self.last_charge.is_some() && !self.powering_off {
                self.sfx=Some(Sfx::Charging);
            }
        }
        if !charging {self.charging_notice_at=None;}
        self.last_charge=Some(b.charge);
        if charging || b.percent>BATTERY_LOW+5 {self.battery_warned=false;}
        if !charging && b.percent<=BATTERY_LOW && !self.battery_warned && !self.powering_off {
            self.battery_warned=true;
            self.sfx=Some(Sfx::LowBattery);
        }
        if b.percent > BATTERY_CRITICAL || self.powering_off {
            return;
        }
        if matches!(b.charge, Charge::Charging | Charge::Full) {
            return;
        }
        self.flush_resume();
        self.begin_power_off();
    }

    fn sleep_duration(&self) -> Option<std::time::Duration> {
        self.power_settings.duration(
            self.power
                .as_ref()
                .map_or(std::time::Duration::from_secs(180), |p| p.timeout()),
        )
    }

    fn doze_expired(&self) -> bool {
        if self.link_active()
            || self.suspend_pending
            || !matches!(self.phase, Phase::Doze { .. })
            || self.power.is_none()
        {
            return false;
        }
        self.sleep_duration()
            .is_some_and(|t| self.now().saturating_sub(self.dozed_at) >= t.as_millis() as Millis)
    }

    pub fn settle_saves(&mut self) {
        self.tick_play_history();
        self.flush_play_history();
        self.state_writer.flush();
        self.state_writer.flush();
        self.shot_writer.flush();
        if let Some(h) = self.pending_save.take() {
            let _ = h.join();
        }
    }

    fn autosave(&mut self) {
        self.autosave_at = self.now() + AUTOSAVE_MS;
        self.state_writer.flush();
        if let Some(h) = self.pending_save.take() {
            let _ = h.join();
        }
        let resume = self.now() >= self.resume_at;
        if resume {
            self.resume_at = self.now() + RESUME_MS;
        }
        let (Some(root), Some(snapshot), Some(cart)) = (&self.root, &self.snapshot, self.seated())
        else {
            return;
        };
        let (state, sav, what) = if resume {
            let Some(state) = snapshot.state() else {
                eprintln!("advance: autosave: the core gave up no state");
                return;
            };
            let (state, sav) = trusted_write(snapshot.as_ref(), state, "autosave");
            (state, sav, "autosave")
        } else {
            match trusted_sav(snapshot.as_ref(), "autosave") {
                Some(sav) => (None, Some(sav), "in-game save"),
                None => return,
            }
        };
        let (root, platform, core, cart) =
            (root.clone(), self.platform, self.core, cart.to_owned());
        let failing = self.card_writes.clone();
        let write = move || {
            let written = persist::flush(
                &root,
                platform,
                core,
                &cart,
                state.as_deref(),
                sav.as_deref(),
            );
            if let Err(e) = &written {
                eprintln!("advance: {what}: {e}");
            }
            failing.wrote(what, &written);
        };
        match std::thread::Builder::new()
            .name("advance-autosave".into())
            .spawn(write)
        {
            Ok(h) => self.pending_save = Some(h),
            Err(e) => eprintln!("advance: autosave: no writer thread: {e}"),
        }
    }

    pub fn flush_resume(&mut self) {
        self.tick_play_history();
        self.flush_play_history();
        self.state_writer.flush();
        self.settle_saves();
        self.autosave_at = self.now() + AUTOSAVE_MS;
        self.resume_at = self.now() + RESUME_MS;
        let (Some(root), Some(snapshot), Some(cart)) = (&self.root, &self.snapshot, self.seated())
        else {
            return;
        };
        let Some(state) = snapshot.state() else {
            eprintln!("advance: flush: the core gave up no state");
            return;
        };
        let (state, sav) = trusted_write(snapshot.as_ref(), state, "flush");
        let written = persist::flush(
            root,
            self.platform,
            self.core,
            cart,
            state.as_deref(),
            sav.as_deref(),
        );
        if let Err(e) = &written {
            eprintln!("advance: flush: {e}");
        }
        self.card_writes.wrote("flush", &written);
    }

    fn ring(&self) -> Option<StateRing> {
        let (Some(root), Some(cart)) = (&self.root, self.seated()) else {
            return None;
        };
        Some(StateRing::new(root, self.platform, self.core, cart))
    }

    fn seated(&self) -> Option<&str> {
        match &self.phase {
            Phase::Playing { cart } | Phase::Polaroids { cart } => Some(cart),
            _ => self.settings_return_game.as_deref(),
        }
    }

    fn entries(&self) -> Vec<StateEntry> {
        self.ring().and_then(|r| r.list().ok()).unwrap_or_default()
    }

    fn open_polaroids(&mut self) {
        if self.link_active() {
            return self.refuse();
        }
        let entries = self.entries();
        if entries.is_empty() {
            return self.refuse();
        }
        let Phase::Playing { cart } = &mut self.phase else {
            return;
        };
        let cart = std::mem::take(cart);
        let mut p = Polaroids::new(entries);
        p.set_undo(self.undo_label());
        self.polaroids = Some(p);
        self.phase = Phase::Polaroids { cart };
        self.push_hint_faces();
    }

    fn close_polaroids(&mut self) {
        let Phase::Polaroids { cart } = &mut self.phase else {
            return;
        };
        let cart = std::mem::take(cart);
        let row = self.album_row();
        self.polaroids = None;
        self.shot_viewer = None;
        self.delete_prompt = false;
        self.phase = Phase::Playing { cart };
        if std::mem::take(&mut self.states_from_menu) {
            let hidden = self.in_game_hidden();
            self.in_game_menu = Some(match hidden.contains(&row) {
                true => row.shown(&hidden)[0],
                false => row,
            });
        }
    }

    fn shot_input(&mut self, action: Action) {
        let canvas = self.canvas();
        let Some(mode) = self.shot_viewer.as_ref().map(ShotViewer::mode) else {
            return;
        };
        let pressed = match action {
            Action::Polaroids => return self.close_polaroids(),
            Action::ShelfLeft if mode != ShotMode::Zoomed => Btn::Left,
            Action::ShelfRight if mode != ShotMode::Zoomed => Btn::Right,
            Action::GbaDown(b) => b,
            Action::GbaUp(b) => {
                if let (Some((dx, dy)), Some(v)) = (pan_step(b), &mut self.shot_viewer) {
                    v.pan_hold(dx, dy, false);
                }
                return;
            }
            _ => return,
        };
        let Some(v) = &mut self.shot_viewer else {
            return;
        };
        if mode == ShotMode::Grid && v.selecting() {
            match (pressed, pan_step(pressed)) {
                (_, Some((dx, dy))) => v.grid_move(dx, dy, canvas),
                (Btn::A, _) => v.tick_selected(),
                (Btn::B | Btn::Select, _) => v.toggle_selecting(),
                (Btn::Y, _) if v.ticked_count() > 0 => self.delete_prompt = true,
                (Btn::Y, _) => self.refuse(),
                _ => {}
            }
            return;
        }
        match (mode, pressed, pan_step(pressed)) {
            (ShotMode::Grid, Btn::Select, _) => v.toggle_selecting(),
            (ShotMode::Grid, _, Some((dx, dy))) => v.grid_move(dx, dy, canvas),
            (ShotMode::Grid, Btn::A, _) => v.open(),
            (ShotMode::Grid, Btn::B, _) => self.close_polaroids(),
            (ShotMode::Grid | ShotMode::Full, Btn::Y, _) => {
                self.delete_prompt = v.selected().is_some()
            }
            (ShotMode::Full, Btn::Left | Btn::Up, _) => v.step(-1),
            (ShotMode::Full, Btn::Right | Btn::Down, _) => v.step(1),
            (ShotMode::Full | ShotMode::Zoomed, Btn::A, _) => v.zoom_in(canvas),
            (ShotMode::Full, Btn::B, _) => v.to_grid(canvas),
            (ShotMode::Zoomed, Btn::B, _) => v.zoom_out(canvas),
            (ShotMode::Zoomed, _, Some((dx, dy))) => {
                v.pan_tap(dx, dy, canvas);
                v.pan_hold(dx, dy, true);
            }
            _ => {}
        }
        if self.shot_viewer.as_ref().map(ShotViewer::mode) != Some(mode) {
            self.held_dir = None;
        }
    }

    fn album_row(&self) -> QuickRow {
        match self.shot_viewer {
            Some(_) => QuickRow::Screenshots,
            None => QuickRow::States,
        }
    }

    fn open_shots(&mut self) {
        if self.link_active() {
            return self.refuse();
        }
        let removing = self.shot_writer.removing();
        if !self.shot_dir().is_some_and(|s| s.any(&removing)) {
            self.has_shots = false;
            let hidden = self.in_game_hidden();
            if let Some(row) = self.in_game_menu.filter(|r| hidden.contains(r)) {
                self.in_game_menu = Some(row.shown(&hidden)[0]);
            }
            return self.refuse();
        }
        self.shot_opens += 1;
        let Phase::Playing { cart } = &mut self.phase else {
            return;
        };
        let cart = std::mem::take(cart);
        self.in_game_menu = None;
        self.shot_viewer = Some(ShotViewer::new(Vec::new()));
        self.states_from_menu = true;
        self.phase = Phase::Polaroids { cart };
        self.list_shots_later();
        self.push_hint_faces();
    }

    fn delete_shot(&mut self) {
        let canvas = self.canvas();
        let Some(v) = &mut self.shot_viewer else {
            return;
        };
        let gone = match v.selecting() {
            true => v.remove_ticked(canvas),
            false => {
                let one = v.selected().cloned();
                v.remove_selected(canvas);
                one.into_iter().collect()
            }
        };
        let empty = v.is_empty();
        for e in gone {
            self.shot_writer.remove(e.path);
        }
        self.has_shots = !empty;
        if empty {
            self.close_polaroids();
        }
    }

    pub fn shots_to_delete(&self) -> usize {
        match &self.shot_viewer {
            Some(v) if v.selecting() => v.ticked_count(),
            Some(_) => 1,
            None => 0,
        }
    }

    pub fn shot_opens(&self) -> u64 {
        self.shot_opens
    }

    fn load_selected(&mut self) {
        let state = self
            .polaroids
            .as_ref()
            .and_then(|p| p.selected())
            .map(|e| e.state.clone());
        let refused = state.map(|state| self.load_file(&state)) == Some(false);
        if !refused {
            self.states_from_menu = false;
            self.close_polaroids();
        }
    }

    fn delete_selected(&mut self) {
        let stamp = self
            .polaroids
            .as_ref()
            .and_then(|p| p.selected())
            .map(|e| e.stamp.clone());
        let (Some(stamp), Some(ring)) = (stamp, self.ring()) else {
            return;
        };
        if let Err(e) = ring.remove(&stamp) {
            eprintln!("advance: delete: {e}");
            return;
        }
        if self.undo_targets(&stamp) {
            self.pending = None;
        }
        self.refresh_albums();
        let Some(p) = &mut self.polaroids else {
            return;
        };
        p.remove_selected();
        if p.is_empty() {
            self.close_polaroids();
        }
    }

    fn undo_targets(&self, stamp: &str) -> bool {
        match self.pending.as_ref() {
            Some((PendingUndo::Save { stamp: pending, .. }, _)) => pending == stamp,
            _ => false,
        }
    }

    fn load_newest(&mut self) {
        let Some(newest) = self.entries().first().map(|e| e.state.clone()) else {
            return self.refuse();
        };
        self.load_file(&newest);
    }

    fn load_file(&mut self, state: &Path) -> bool {
        if !self.may_load_state() {
            self.refuse();
            return false;
        }
        let Some(snapshot) = &self.snapshot else {
            return false;
        };
        let bytes = match std::fs::read(state) {
            Ok(bytes) => bytes,
            Err(e) => {
                eprintln!("advance: load: {e}");
                return false;
            }
        };
        let prior = snapshot.state();
        snapshot.load(bytes);
        self.hud.toast(Toast::StateLoaded, self.now());
        if let Some(prior) = prior {
            self.pending = Some((PendingUndo::Load { prior }, self.now()));
        }
        true
    }

    pub fn shot_requested(&self) -> bool {
        self.shot_wanted
    }

    pub fn shot_taken(&mut self, w: u32, h: u32, rgba: Vec<u8>) {
        self.shot_wanted = false;
        let Some(shots) = self.shot_dir() else {
            return;
        };
        let mut ms = self.wall_secs() * 1000 + i64::from(system_subsec_ms());
        if let Some(last) = self.last_shot.filter(|&last| ms <= last) {
            ms = last + 1;
        }
        self.shot_writer.write(crate::shot_writer::Shot {
            path: shots.path(&slot_store::shot_stamp(ms)),
            w,
            h,
            rgba,
        });
        self.last_shot = Some(ms);
        self.has_shots = true;
        self.hud.toast(Toast::ShotCaptured, self.now());
    }

    pub fn flush_shots(&self) {
        self.shot_writer.flush();
    }

    fn save_state(&mut self) {
        let (Some(ring), Some(snapshot)) = (self.ring(), &self.snapshot) else {
            return;
        };
        if !snapshot.resume_trusted() {
            eprintln!("advance: save: the core refused the resume it was given, not pushing a state");
            return self.refuse();
        }
        let Some(state) = snapshot.state() else {
            eprintln!("advance: save: the core gave up no state");
            return;
        };
        let thumb = snapshot.thumb().unwrap_or_default();
        let stamp = free_stamp(&stamps_of(&ring), self.wall_secs());
        let evicted = doomed(&ring);
        let pushed = ring.push(&state, &thumb, &stamp);
        self.card_writes.wrote("save state", &pushed);
        if let Err(e) = pushed {
            eprintln!("advance: save: {e}");
            return;
        }
        self.has_states = true;
        self.hud.toast(Toast::StateSaved, self.now());
        self.pending = Some((PendingUndo::Save { stamp, evicted }, self.now()));
    }

    pub fn undo_available(&self, now: Millis) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|(_, at)| now.saturating_sub(*at) <= UNDO_GRACE_MS)
    }

    pub fn undo_label(&self) -> Option<&'static str> {
        if !self.undo_available(self.now()) {
            return None;
        }
        match self.pending.as_ref()?.0 {
            PendingUndo::Save { .. } => Some("undo save"),
            PendingUndo::Load { .. } => Some("undo load"),
        }
    }

    pub fn set_legend_faces(&mut self, faces: Vec<TexId>) {
        self.legend_faces = faces;
        self.push_hint_faces();
    }

    pub fn set_undo_face(&mut self, face: Option<TexId>) {
        self.undo_face = face;
        self.push_hint_faces();
    }

    fn push_hint_faces(&mut self) {
        let mut faces = self.legend_faces.clone();
        faces.extend(self.undo_face);
        if let Some(v) = &mut self.shot_viewer {
            v.set_hint_faces(self.shot_hint_faces.clone());
            v.set_tick_face(self.shot_tick_face);
        }
        if let Some(p) = &mut self.polaroids {
            p.set_hint_faces(faces);
        }
    }

    pub fn shot_viewer(&self) -> Option<&ShotViewer> {
        self.shot_viewer.as_ref()
    }

    pub fn set_shot_face(&mut self, face: Option<(TexId, u32, u32)>) {
        if let Some(v) = &mut self.shot_viewer {
            v.set_face(face);
        }
    }

    pub fn set_shot_thumb(&mut self, path: &std::path::Path, face: Option<(TexId, u32, u32)>) {
        if let Some(v) = &mut self.shot_viewer {
            v.set_thumb(path, face);
        }
    }

    pub fn set_shot_count_face(&mut self, face: Option<(TexId, u32)>) {
        if let Some(v) = &mut self.shot_viewer {
            v.set_count_face(face);
        }
    }

    pub fn set_shot_tick_face(&mut self, face: (TexId, u32, u32)) {
        self.shot_tick_face = Some(face);
        self.push_hint_faces();
    }

    pub fn set_delete_shot_text(&mut self, title: (TexId, u32, u32), detail: (TexId, u32, u32)) {
        self.delete_shot_text = Some([title, detail]);
    }

    pub fn delete_shot_lines(&self) -> Option<(String, &'static str)> {
        if !self.delete_prompt || self.shot_viewer.is_none() {
            return None;
        }
        Some(match self.shots_to_delete() {
            1 => (
                "Delete this screenshot?".to_string(),
                "It cannot be brought back.",
            ),
            n => (
                format!("Delete {n} screenshots?"),
                "They cannot be brought back.",
            ),
        })
    }

    pub fn set_shot_hint_faces(&mut self, faces: Vec<(TexId,u32)>) {
        self.shot_hint_faces = faces;
        self.push_hint_faces();
    }

    pub fn shot_wants_full(&self) -> Option<&std::path::Path> {
        self.shot_viewer
            .as_ref()
            .filter(|v| v.mode() != ShotMode::Grid)
            .and_then(|v| v.selected())
            .map(|e| e.path.as_path())
    }

    pub fn set_delete_shot_faces(&mut self, faces: Vec<(TexId, u32, u32)>) {
        self.delete_shot_faces = faces;
    }

    pub fn hud_meter_key(&self)->(HudKind,u8,slot_ui::Icon) {self.hud.meter_key()}
    pub fn set_hud_meter_faces(&mut self,faces:[TexId;2]) {self.hud.set_meter_faces(faces);}
    pub fn set_icon_faces(&mut self, faces: Vec<TexId>) {
        self.hud.set_icons(faces);
    }

    pub fn settings_notice_tone(&self)->slot_ui::NoticeTone {
        if self.charging_notice_at.is_some_and(|at|self.now().saturating_sub(at)<2400) {return slot_ui::NoticeTone::Neutral;}
        self.network.as_ref().filter(|m|if m.visible {m.notice_text().is_some()}else{m.take_toast().is_some()})
            .map_or(slot_ui::NoticeTone::Neutral,|m|m.notice_tone())
    }
    pub fn settings_notice(&self) -> Option<(u64,String)> {
        if self.shutting_down() || matches!(self.phase,Phase::Doze{..}) { return None; }
        if let Some(at)=self.charging_notice_at.filter(|at|self.now().saturating_sub(*at)<2400) {
            if let Some(b)=self.battery {return Some((0xC0000000 ^ at,format!("Charging: {}%",b.percent)));}
        }
        if let Some(menu)=self.network.as_ref() {
            if let Some(message)=menu.take_toast().filter(|message| !menu.visible || menu.achievement_toast(message).is_some()) {return Some((0xA0000000 ^ menu.toast_key(),message.into()));}
        }
        if let Some(menu)=&self.studio {return menu.notice_text().map(|s|(menu.page_key(),s.into()));}
        if self.capture.is_some() {return Some((0xB0000000 ^ self.settings_notice_revision,"Press a button or chord".into()));}
        let (page,message)=if let Some(menu)=self.network.as_ref().filter(|m|m.visible) {
            (menu.page_key(),menu.notice_text()?.to_string())
        } else if let Some(menu)=&self.display_schedule {
            (menu.page_key(),menu.notice_text()?.to_string())
        } else if let Some(menu)=&self.kid_menu {
            (menu.page_key(),menu.notice_text()?.to_string())
        } else if let Some(menu)=&self.bluetooth {
            let message=menu.lines().get(1)?.clone();
            if message.is_empty() || message=="CONFIRM_FORGET" { return None; }
            (menu.page_key(),message)
        } else { return None; };
        Some((page ^ self.settings_notice_revision.wrapping_mul(65536),message))
    }

    pub fn set_toast_faces(&mut self, faces: Vec<TexId>) {
        self.hud.set_toasts(faces);
    }

    pub fn toast(&self) -> Option<Toast> {
        self.hud.said(self.now())
    }

    pub fn card_alarm(&self) -> bool {
        self.hud.alarmed()
    }

    pub fn alarm_toast(&self) -> Option<Toast> {
        self.hud.alarm_toast()
    }

    pub fn undo(&mut self, now: Millis) {
        if !self.undo_available(now) {
            self.pending = None;
            return;
        }
        if matches!(&self.pending, Some((PendingUndo::Load { .. }, _))) && !self.may_load_state() {
            return self.refuse();
        }
        let Some((what, _)) = self.pending.take() else {
            return;
        };
        match what {
            PendingUndo::Save { stamp, evicted } => self.undo_save(&stamp, evicted),
            PendingUndo::Load { prior } => {
                if let Some(snapshot) = &self.snapshot {
                    snapshot.load(prior);
                }
                self.states_from_menu = false;
            }
        }
        self.refresh_albums();
        self.close_polaroids();
    }

    fn undo_save(&self, stamp: &str, evicted: Option<(String, Vec<u8>, Vec<u8>)>) {
        let Some(ring) = self.ring() else {
            return;
        };
        if let Err(e) = ring.remove(stamp) {
            eprintln!("advance: undo: {e}");
            return;
        }
        let Some((stamp, state, thumb)) = evicted else {
            return;
        };
        if let Err(e) = ring.push(&state, &thumb, &stamp) {
            eprintln!("advance: undo: {e}");
        }
    }

    pub fn polaroid_entries(&self) -> &[StateEntry] {
        match &self.polaroids {
            Some(p) => &p.entries,
            None => &[],
        }
    }

    pub fn set_polaroid_faces(&mut self, faces: Vec<TexId>) {
        if let Some(p) = &mut self.polaroids {
            p.set_faces(faces);
        }
    }

    pub fn polaroid_stamp(&self) -> Option<&str> {
        if let Some(v) = &self.shot_viewer {
            return v.selected().map(|e| e.stamp.as_str());
        }
        self.polaroids
            .as_ref()
            .and_then(|p| p.selected())
            .map(|e| e.stamp.as_str())
    }

    pub fn polaroid_title(&self, now: &str) -> String {
        if let Some(v) = &self.shot_viewer {
            return v.title_format(now,self.clock_12h());
        }
        self.polaroids
            .as_ref()
            .map_or_else(String::new, |p| p.title_format(now,self.clock_12h()))
    }

    pub fn set_polaroid_title_face(&mut self, face: TexId) {
        if let Some(v) = &mut self.shot_viewer {
            v.set_title_face(Some(face));
        }
        if let Some(p) = &mut self.polaroids {
            p.set_title_face(Some(face));
        }
    }
}

fn system_subsec_ms() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_millis())
}

fn pan_step(b: Btn) -> Option<(i32, i32)> {
    match b {
        Btn::Left => Some((-1, 0)),
        Btn::Right => Some((1, 0)),
        Btn::Up => Some((0, -1)),
        Btn::Down => Some((0, 1)),
        _ => None,
    }
}

fn trusted_write(
    snapshot: &dyn Snapshot,
    state: Vec<u8>,
    verb: &str,
) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let state = if snapshot.resume_trusted() {
        Some(state)
    } else {
        eprintln!(
            "advance: {verb}: the core refused the resume it was given, not overwriting the saved one"
        );
        None
    };
    (state, trusted_sav(snapshot, verb))
}

fn trusted_sav(snapshot: &dyn Snapshot, verb: &str) -> Option<Vec<u8>> {
    let sav = snapshot.save_ram();
    if snapshot.save_ram_trusted() {
        return sav;
    }
    if sav.is_some() {
        eprintln!(
            "advance: {verb}: the core refused the save ram it was given, not overwriting the saved one"
        );
    }
    None
}

fn up(level: u8, step: u8, max: u8) -> u8 {
    level.saturating_add(step).min(max)
}

fn shader_value(shader: Shader) -> QuickValue {
    match shader {
        Shader::Off => QuickValue::Off,
        Shader::Lcd3x => QuickValue::Lcd3x,
        Shader::Grid => QuickValue::Grid,
        Shader::Dot => QuickValue::Dot,
        Shader::Simpletex => QuickValue::Simpletex,
    }
}

fn tint_alpha(tint: WallpaperTint) -> f32 {
    match tint {
        WallpaperTint::Off => 0.0,
        WallpaperTint::Low => 0.25,
        WallpaperTint::Medium => 0.45,
        WallpaperTint::High => 0.65,
    }
}

fn ff_next(from: u8, right: bool) -> u8 {
    let n = FF_SPEEDS.len();
    let at = FF_SPEEDS.iter().position(|&v| v == from).unwrap_or(0);
    FF_SPEEDS[if right {
        (at + 1) % n
    } else {
        (at + n - 1) % n
    }]
}

fn clock_screen(utc: i64, offset_min: i16, from_menu: bool) -> Phase {
    Phase::SetClock {
        picker: ClockPicker::local(utc, offset_min),
        seed: utc - utc.rem_euclid(60),
        from_menu,
    }
}

fn system_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn doomed(ring: &StateRing) -> Option<(String, Vec<u8>, Vec<u8>)> {
    let entries = ring.list().ok()?;
    let oldest = entries.get(RING_MAX - 1)?;
    let (state, thumb) = ring.read(&oldest.stamp).ok()?;
    Some((oldest.stamp.clone(), state, thumb))
}

fn stamps_of(ring: &StateRing) -> Vec<String> {
    ring.list()
        .map(|l| l.into_iter().map(|e| e.stamp).collect())
        .unwrap_or_default()
}

fn free_stamp(taken: &[String], now: i64) -> String {
    let newest = taken.iter().filter_map(|s| parse_stamp(s)).max();
    let mut secs = newest.map_or(now, |n| now.max(n + 1));
    let mut stamp = format_stamp(secs);
    while taken.contains(&stamp) {
        secs += 1;
        stamp = format_stamp(secs);
    }
    stamp
}

fn bezel_slot(platform: Platform) -> usize {
    match platform {
        Platform::Gba => 0,
        Platform::Gb => 1,
        Platform::Gbc => 2,
    }
}

#[cfg(test)]
mod bluetooth_tests {
    use super::*;

    #[test]
    fn a_saved_appearance_invalidates_ready_picker_art_even_for_the_same_filename() {
        let cart=Cart{platform:Platform::Gba,stem:"Aurora".into(),rom:"Games/GBA/Aurora.gba".into(),
            label:None,title:"AURORA".into(),code:String::new(),shell:None};
        let mut app=App::new(vec![cart.clone()]);
        app.set_core_board_faces(TexId::from_raw(981),TexId::from_raw(982));
        assert!(app.core_faces_ready());let revision=app.cart_appearance_revision();
        app.update_cart_appearance(&cart);
        assert_eq!(app.cart_appearance_revision(),revision+1);assert!(!app.core_faces_ready());
    }

    #[test]
    fn right_opens_disclosed_lists_but_keeps_values_and_plain_actions_distinct() {
        let mut app=App::new(vec![]);
        app.phase=Phase::QuickMenu{row:QuickRow::ScreenGba};
        app.quick_menu_input(QuickRow::ScreenGba,Action::GbaDown(Btn::Right));
        assert_eq!(app.quick_menu(),Some(QuickRow::GbaShader));
        app.phase=Phase::QuickMenu{row:QuickRow::ShowTitles};
        let before=app.quick_value(QuickRow::ShowTitles);
        app.quick_menu_input(QuickRow::ShowTitles,Action::GbaDown(Btn::Right));
        assert_ne!(app.quick_value(QuickRow::ShowTitles),before);
        assert_eq!(app.quick_menu(),Some(QuickRow::ShowTitles));
        app.phase=Phase::QuickMenu{row:QuickRow::SleepNow};
        app.quick_menu_input(QuickRow::SleepNow,Action::GbaDown(Btn::Right));
        assert!(matches!(app.phase,Phase::QuickMenu{row:QuickRow::SleepNow}));
    }

    #[test]
    fn idle_radios_are_dimmed_and_a_controller_shows_its_own_icon() {
        let mut app=App::new(vec![]);
        let (wifi,radio,pad)=(TexId::from_raw(901),TexId::from_raw(902),TexId::from_raw(903));
        app.wifi_indicator=Some(wifi);app.wifi_idle=true;app.radio_indicator=Some(radio);app.pad_indicator=Some(pad);
        let alpha=|app:&App,t:TexId|{let mut d=Vec::new();app.draw_status_bar(&mut d);d.into_iter().find_map(|d|match d {Draw::Tex{tex,alpha,..} if tex==t=>Some(alpha),_=>None})};
        assert!(alpha(&app,wifi).unwrap()<0.5,"Wi-Fi on but not connected is dimmed");
        assert!(alpha(&app,radio).unwrap()<0.5,"Bluetooth on with nothing connected is dimmed");
        assert_eq!(alpha(&app,pad),None,"no controller, no controller icon");
        app.wifi_idle=false;app.controllers=true;
        assert!(alpha(&app,wifi).unwrap()>0.9);
        assert!(alpha(&app,radio).unwrap()>0.9,"a connected controller lights the rune");
        assert!(alpha(&app,pad).unwrap()>0.9);
    }

    #[test]
    fn background_achievement_icon_breathes_without_disappearing_or_moving() {
        let mut app=App::new(vec![]);
        let icon=TexId::from_raw(987);app.ra_sync_indicator=Some(icon);
        let mut samples=Vec::new();
        for now in [0,750,1500,2250,3000] {
            app.tick_ms(now);let mut draws=Vec::new();app.draw_status_bar(&mut draws);
            let d=draws.into_iter().find(|d|matches!(d,Draw::Tex{tex,..} if *tex==icon)).unwrap();
            if let Draw::Tex{x,y,w,h,alpha,..}=d {samples.push((x,y,w,h,alpha));}
        }
        assert_eq!(samples[0],samples[4]);
        assert!(samples[0].4>samples[1].4 && samples[1].4>samples[2].4);
        assert!(samples[2].4>=0.43 && samples[3].4>samples[2].4);
        for s in &samples {assert_eq!((s.0,s.1,s.2,s.3),(samples[0].0,samples[0].1,samples[0].2,samples[0].3));}
        app.ra_sync_indicator=None;let mut draws=Vec::new();app.draw_status_bar(&mut draws);
        assert!(!draws.iter().any(|d|matches!(d,Draw::Tex{tex,..} if *tex==icon)));
    }

    #[test]
    fn active_output_distinguishes_bluetooth_from_a_plugged_in_jack() {
        let mut app = App::new(vec![]);
        app.headphones = true;
        assert!(app.wired_audio_active());
        app.bluetooth_state(Some("AA:BB:CC:DD:EE:FF".into()), true);
        assert!(app.bluetooth_active());
        assert!(!app.wired_audio_active());
        app.bluetooth_state(None, false);
        assert!(app.wired_audio_active());
        app.headphones = false;
        assert!(!app.wired_audio_active());
    }

    #[test]
    fn headset_buttons_turning_up_unmute_and_leave_other_outputs() {
        let mut app = App::new(vec![]);
        app.state.volume = 20;
        app.state.volume_hp = 30;
        app.bluetooth_state(Some("AA:BB:CC:DD:EE:FF".into()), true);
        app.state.muted_bt = true;
        app.observe_bluetooth_volume(0);
        assert!(app.muted(), "the headset at silence keeps slot muted");
        app.observe_bluetooth_volume(6);
        assert!(!app.muted(), "turned up on the headset, slot unmutes");
        assert_eq!(app.output_volume(), 6, "at the headset's small step, not the muted volume");
        app.observe_bluetooth_volume(65);
        assert_eq!(app.volume(), 65);
        assert_eq!(app.state.volume, 20);
        assert_eq!(app.state.volume_hp, 30);
        app.usb_state(true, false);
        app.observe_bluetooth_volume(90);
        assert_eq!(app.state.volume_bt, Some(65));
        assert_eq!(app.bluetooth_volume_address(), None);
    }

    #[test]
    fn a_disconnect_says_when_it_left_the_sound_at_zero() {
        let address = Some("AA:BB:CC:DD:EE:FF".to_owned());
        let mut app = App::new(vec![]);
        app.disconnect_volume = 30;
        app.bluetooth_state(address.clone(), true);
        app.bluetooth_state(address.clone(), false);
        assert_eq!(app.toast(), Some(Toast::BluetoothDisconnected), "a level that is heard needs no note");
        let mut app = App::new(vec![]);
        app.disconnect_volume = 0;
        app.usb_state(true, false);
        app.usb_state(false, true);
        assert_eq!(app.toast(), Some(Toast::UsbDisconnectedSilent));
    }

    #[test]
    fn reconnect_restores_bluetooth_volume_without_resetting_each_poll() {
        let mut app = App::new(vec![]);
        let address = Some("AA:BB:CC:DD:EE:FF".to_owned());
        app.state.volume = 45;
        app.state.muted = false;
        app.bluetooth_state(address.clone(), true);
        app.bluetooth_state(address.clone(), false);
        assert_eq!(app.output_volume(), 0);
        assert_eq!(app.hud_icon(), Icon::VolumeMuted);
        assert_eq!(app.toast(), Some(Toast::BluetoothDisconnectedSilent), "the silence is explained");
        app.bluetooth_state(None, false); // fallback helper clears the route
        app.state.volume = 15;app.state.muted=false; // adjust speaker while disconnected
        app.bluetooth_state(address.clone(), true);
        assert_eq!(app.output_volume(), 45);
        assert_eq!(app.toast(), Some(Toast::BluetoothConnected));
        app.state.volume_bt = Some(35);
        app.bluetooth_state(address.clone(), true);
        assert_eq!(app.output_volume(), 35);
        app.bluetooth_state(None, false); // manually select local output
        assert_eq!(app.output_volume(), 15);
        app.bluetooth_state(address, true);
        assert_eq!(app.output_volume(), 35);
    }

    #[test]
    fn bluetooth_volume_survives_restart_without_overwriting_local_volume() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("Config")).unwrap();
        let mut app = App::new(vec![]);
        app.state.volume = 20;
        app.state.volume_hp = 30;
        let address = Some("AA:BB:CC:DD:EE:FF".to_owned());
        app.bluetooth_state(address.clone(), true);
        *app.level_mut() = 65;
        *app.muted_mut() = true;
        write_slot_state(root.path(), &app.state).unwrap();
        let mut restarted = App::new(vec![]);
        restarted.state = slot_store::read_slot_state(root.path());
        assert_eq!(restarted.volume(), 20);
        restarted.bluetooth_state(address, true);
        assert_eq!(restarted.volume(), 65);
        assert!(restarted.muted());
        assert_eq!(restarted.state.volume_hp, 30);
        restarted.bluetooth_state(None, false);
        assert_eq!(restarted.volume(), 20);
        assert_eq!(restarted.state.volume_bt, Some(65));
    }

    #[test]
    fn usb_volume_is_independent_and_unplug_applies_disconnect_volume() {
        let mut app = App::new(vec![]);
        app.state.volume = 55;
        app.state.volume_hp = 35;
        app.disconnect_volume = 10;
        app.usb_state(true, false);
        assert_eq!(app.volume(), 20);
        assert_eq!(app.hud_icon(), Icon::Headphones);
        *app.level_mut() = 45;
        *app.muted_mut() = true;
        app.usb_state(false, true);
        assert_eq!(app.volume(), 10);
        assert_eq!(app.state.volume_usb, 45);
        assert_eq!(app.state.volume_hp, 35);
        app.headphones = true;
        app.usb_state(true, false);
        assert_eq!(app.volume(), 45);
        assert!(app.muted());
        assert!(!app.wired_audio_active());
        app.usb_state(false, true);
        assert_eq!(app.state.volume_hp, 10);
        assert!(app.wired_audio_active());
    }

    #[test]
    fn manual_audio_choices_restore_destination_levels_and_mute() {
        let mut app=App::new(vec![]);
        app.state.volume=55;app.state.volume_hp=35;app.state.volume_bt=Some(65);app.state.volume_usb=45;
        app.state.muted_hp=true;app.disconnect_volume=10;
        let address=Some("AA:BB:CC:DD:EE:FF".to_owned());
        app.bluetooth_state(address.clone(),true);assert_eq!(app.volume(),65);
        app.bluetooth_state(None,false);assert_eq!(app.volume(),55);
        assert_eq!(app.state.volume,55,"manual choice must preserve speaker memory");
        app.headphones=true;
        app.bluetooth_state(address.clone(),true);app.bluetooth_state(None,false);
        assert_eq!(app.volume(),35);assert!(app.muted(),"destination mute is restored too");
        app.usb_state(true,false);assert_eq!(app.volume(),45);
        app.usb_state(false,false);assert_eq!(app.volume(),35);assert!(app.muted());
        app.usb_state(true,false);app.bluetooth_state(address,true);app.usb_state(false,false);
        assert_eq!(app.volume(),65);assert_eq!(app.state.volume_usb,45);
        assert_eq!(app.state.volume_hp,35);assert_eq!(app.state.volume,55);
    }

    #[test]
    fn reconnect_preserves_explicit_bluetooth_mute() {
        let mut app = App::new(vec![]);
        let address = Some("AA:BB:CC:DD:EE:FF".to_owned());
        app.state.volume = 40;
        app.state.muted = true;
        app.disconnect_volume = 20;
        app.bluetooth_state(address.clone(), true);
        app.bluetooth_state(address.clone(), false);
        assert_eq!(app.output_volume(), 20);
        app.bluetooth_state(address, true);
        assert_eq!(app.volume(), 40);
        assert_eq!(app.output_volume(), 0);
    }

    #[test]
    fn bluetooth_disconnect_sets_local_volume_once_and_hides_icon() {
        let mut app = App::new(vec![]);
        app.disconnect_volume = 25;
        let address = Some("AA:BB:CC:DD:EE:FF".to_owned());
        app.bluetooth_state(address.clone(), true);
        assert!(app.bluetooth_active());
        app.bluetooth_state(address.clone(), false);
        assert!(!app.bluetooth_active());
        assert_eq!(app.state.volume, 25);
        assert!(!app.state.muted);
        app.state.volume = 30;
        app.bluetooth_state(address, false);
        assert_eq!(app.state.volume, 30, "repeated polls must not reset volume");
    }

    #[test]
    fn bluetooth_disconnect_uses_wired_output_if_a_cable_is_present() {
        let mut app = App::new(vec![]);
        app.headphones = true;
        app.state.volume = 45;
        app.state.volume_hp = 15;
        app.disconnect_volume = 10;
        let address = Some("AA:BB:CC:DD:EE:FF".to_owned());
        app.bluetooth_state(address.clone(), true);
        assert_eq!(
            app.volume(),
            45,
            "wired jack must not select Bluetooth volume"
        );
        app.bluetooth_state(address, false);
        assert_eq!(app.state.volume_hp, 10);
        assert_eq!(app.state.volume, 45);
        app.bluetooth_state(None, false);
        assert_eq!(app.volume(), 10);
    }

    #[test]
    fn bluetooth_controls_stay_unavailable_until_a_successful_probe() {
        for result in [false, true] {
            let mut app = App::new(vec![]);
            assert!(!app.bluetooth_supported);
            let (tx, rx) = std::sync::mpsc::channel();
            app.bluetooth_probe = Some(rx);
            app.tick_ms(0);
            assert!(!app.bluetooth_supported);
            tx.send(result).unwrap();
            app.tick_ms(1);
            assert_eq!(app.bluetooth_supported, result);
            assert!(app.bluetooth_probe.is_none());
        }
    }

    #[test]
    fn failed_probe_worker_keeps_bluetooth_controls_unavailable() {
        let mut app = App::new(vec![]);
        let (tx, rx) = std::sync::mpsc::channel();
        app.bluetooth_probe = Some(rx);
        drop(tx);
        app.tick_ms(0);
        assert!(!app.bluetooth_supported);
        app.phase = Phase::QuickMenu {
            row: QuickRow::Screen,
        };
        app.apply(Action::GbaDown(Btn::Right));
        assert_eq!(app.quick_menu(), Some(QuickRow::Bluetooth));
        app.open_quick_row(QuickRow::Bluetooth);
        assert!(app.bluetooth.is_none());
    }
}

#[cfg(test)]
mod expressive_navigation_tests {
    use super::*;
    #[test]
    fn cached_settings_keep_the_previous_texture_when_sliding_forward_and_back() {
        let mut app=App::new(vec![]);
        app.phase=Phase::QuickMenu{row:QuickRow::DisplaySchedule};
        app.update(1.0);
        let first=TexId::from_raw(9001);
        let second=TexId::from_raw(9002);
        app.display_schedule=Some(crate::display_schedule::Menu::new(Default::default()));
        app.display_schedule.as_mut().unwrap().face=Some(first);
        app.note_custom_menu_face();app.update(0.03);
        let mut draws=vec![];app.draw(&mut draws);
        assert!(draws.iter().any(|d|matches!(d,Draw::Part{tex,x,y,..} if *tex==first && *x>0.0 && *y==slot_ui::expressive::CARD_TOP)));
        app.update(1.0);
        let menu=app.display_schedule.as_mut().unwrap();
        menu.input(Action::GbaDown(Btn::Down),true);
        menu.input(Action::GbaDown(Btn::A),true);
        menu.face=Some(second);
        app.note_custom_menu_face();app.update(0.03);
        draws.clear();app.draw(&mut draws);
        for face in [first,second] {assert!(draws.iter().any(|d|matches!(d,Draw::Part{tex,y,..} if *tex==face && *y==slot_ui::expressive::CARD_TOP)));}
        app.display_schedule=None;app.note_custom_menu_face();app.update(0.03);
        assert_eq!(app.quick_menu(),Some(QuickRow::DisplaySchedule),"animation must not delay returning to the parent");
        draws.clear();app.draw(&mut draws);
        assert!(draws.iter().any(|d|matches!(d,Draw::Part{tex,y,..} if *tex==second && *y==slot_ui::expressive::CARD_TOP)));
        app.update(1.0);draws.clear();app.draw(&mut draws);
        assert!(!draws.iter().any(|d|matches!(d,Draw::Part{tex,..} if *tex==second)));
    }
}

/// The Tilt sensor row shows while a sensor is plugged in, or while the game reads tilt or
/// rotation (then it says the sensor is missing).
fn tilt_row_shown() -> bool {
    crate::motion::MotionSensor::installed().is_some_and(|s| {
        s.status() != crate::motion::MotionStatus::Missing || slot_retro::Motion::shared().wanted()
    })
}

fn tilt_value() -> QuickValue {
    use crate::motion::MotionStatus;
    match crate::motion::MotionSensor::installed().map(|s| s.status()) {
        None | Some(MotionStatus::Missing) => QuickValue::TiltMissing,
        Some(MotionStatus::Unset) => QuickValue::TiltSetUp,
        Some(MotionStatus::Ready) => QuickValue::TiltReady,
        Some(MotionStatus::HoldStill) => QuickValue::TiltHoldStill,
        Some(MotionStatus::TiltRight) => QuickValue::TiltRight,
        Some(MotionStatus::Failed) => QuickValue::TiltFailed,
    }
}
