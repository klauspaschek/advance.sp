macro_rules! eprintln {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

mod achievement_browser;
pub mod app;
pub mod audio;
pub mod baseos;
pub mod bezel;
pub mod boot_time;
pub mod bootlogo;
pub mod brand_motion;
pub mod boot_motion;
pub mod build_info;
pub mod cable;
pub mod card_log;
pub mod cart_faces;
pub mod core;
pub mod core_picker;
#[cfg(unix)]
pub mod crash;
#[cfg(not(unix))]
pub mod crash {
    pub fn install() {}
}
pub mod drc;
pub mod emu;
pub mod face_builder;
pub mod frames;
pub mod frame_blending;
pub mod reference;
pub mod frontend;
pub mod input;
pub mod kid_policy;
pub mod kid_menu;
pub mod parent_code;
pub mod label_cache;
pub mod latency;
pub mod link_art_builder;
pub mod link_kind;
pub mod link_net;
pub mod link_radio;
pub mod link_screen;
pub mod link_start;
pub mod link_state;
pub mod loading_mark;
pub mod motion;
pub mod panel_turn;
pub mod pacing;
pub mod persist;
pub mod prefetch;
pub mod resample;
pub mod rewind;
pub mod root;
pub mod session;
pub mod shot_loader;
pub mod shot_writer;
pub mod state_writer;
pub mod thumb;
pub mod video_mode;
pub mod wallpaper;

pub mod bluetooth;
pub mod hdmi;
mod bluetooth_volume;
pub mod usb_audio;

pub mod power_settings;

pub mod display_settings;
pub mod display_schedule;

pub mod network;
pub mod network_vault;
pub mod wifi;
mod wifi_diagnostics;

pub mod update;
pub mod net_time;
pub mod sntp;

pub mod studio;
pub mod studio_menu;
mod studio_gallery;
pub mod art;

pub mod sharing;

pub mod shell_logos;
