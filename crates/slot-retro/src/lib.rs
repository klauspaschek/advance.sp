macro_rules! eprintln {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

mod core;
mod memory;
mod ffi;
mod libretro;
mod link;
mod mock;
mod motion;
mod rumble;

pub use core::{AchievementLayout, AvInfo, ButtonMask, CoreError, RetroCore, GBA_H, GBA_W};
pub use ffi::{
    NETPACKET_BROADCAST, NETPACKET_FLUSH_HINT, NETPACKET_RELIABLE, NETPACKET_UNRELIABLE,
    NETPACKET_UNSEQUENCED,
};
pub use libretro::LibretroCore;
pub use link::{Link, LinkChannel, LoopbackLink};
pub use mock::MockCore;
pub use motion::{Motion, GBA_TILT_SCALE, GB_TILT_SCALE};
pub use rumble::Rumble;
