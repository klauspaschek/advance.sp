//! The handheld's motion for cores that use libretro's sensor interface: mGBA reads it for
//! tilt cartridges (Yoshi's Universal Gravitation, Koro Koro Puzzle, Kirby Tilt 'n' Tumble) and
//! the gyro cartridge (WarioWare: Twisted!).
//!
//! slot's motion reader publishes what the core should see; the core's sensor callbacks read
//! it on the emulation thread. Values use libretro's axes as seen by a player looking at the
//! screen: X to the right, Y up, Z towards the player. Acceleration is in the units the core
//! is given (slot scales it to feel like the original cartridge), rotation in radians per
//! second, counter-clockwise positive.

use std::ffi::c_uint;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};

pub const SENSOR_ACCELEROMETER_ENABLE: c_uint = 0;
pub const SENSOR_ACCELEROMETER_DISABLE: c_uint = 1;
pub const SENSOR_GYROSCOPE_ENABLE: c_uint = 2;
pub const SENSOR_GYROSCOPE_DISABLE: c_uint = 3;

pub const SENSOR_ACCELEROMETER_X: c_uint = 0;
pub const SENSOR_GYROSCOPE_X: c_uint = 3;
pub const SENSOR_GYROSCOPE_Z: c_uint = 5;

/// How strongly acceleration (m/s²) reaches mGBA's tilt cartridges, chosen so tilting feels
/// like the original. mGBA turns the value `a` into `a * 3e8 >> 22` steps of a GBA tilt
/// cartridge (about 71.5 per m/s²) and `a * 3e8 >> 21` steps of the Game Boy's MBC7 (about 143
/// per m/s²); the original GBA cartridge moves about 0xE4 steps for 1 g (GBATEK: 0x2AF..0x477
/// around 0x392) and the MBC7 about 0x70.
pub const GBA_TILT_SCALE: f32 = 228.0 / (71.53 * 9.806_65);
pub const GB_TILT_SCALE: f32 = 112.0 / (143.05 * 9.806_65);

/// mGBA keeps `a * 3e8` in 32 bits: beyond about 7.1 it would wrap around.
const CORE_LIMIT: f32 = 7.0;

#[derive(Clone)]
pub struct Motion(Arc<State>);

struct State {
    accel: [AtomicU32; 3],
    gyro: [AtomicU32; 3],
    connected: AtomicBool,
    accel_wanted: AtomicBool,
    gyro_wanted: AtomicBool,
    accel_scale: AtomicU32,
}

impl Default for Motion {
    fn default() -> Self {
        let zero = || [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];
        Motion(Arc::new(State {
            accel: zero(),
            gyro: zero(),
            connected: AtomicBool::new(false),
            accel_wanted: AtomicBool::new(false),
            gyro_wanted: AtomicBool::new(false),
            accel_scale: AtomicU32::new(GBA_TILT_SCALE.to_bits()),
        }))
    }
}

impl Motion {
    /// The one the running core reads.
    pub fn shared() -> Motion {
        static SHARED: OnceLock<Motion> = OnceLock::new();
        SHARED.get_or_init(Motion::default).clone()
    }

    /// The sensor's latest reading, already in the core's axes and units.
    pub fn publish(&self, accel: [f32; 3], gyro: [f32; 3]) {
        for (slot, v) in self.0.accel.iter().zip(accel) {
            slot.store(finite(v).to_bits(), Ordering::Relaxed);
        }
        for (slot, v) in self.0.gyro.iter().zip(gyro) {
            slot.store(finite(v).to_bits(), Ordering::Relaxed);
        }
        self.0.connected.store(true, Ordering::Release);
    }

    /// The sensor went away: the core sees a level, still handheld.
    pub fn disconnect(&self) {
        for slot in self.0.accel.iter().chain(self.0.gyro.iter()) {
            slot.store(0f32.to_bits(), Ordering::Relaxed);
        }
        self.0.connected.store(false, Ordering::Release);
    }

    pub fn connected(&self) -> bool {
        self.0.connected.load(Ordering::Acquire)
    }

    /// Whether the running game reads tilt or rotation (its core turned a sensor on).
    pub fn wanted(&self) -> bool {
        self.0.accel_wanted.load(Ordering::Relaxed) || self.0.gyro_wanted.load(Ordering::Relaxed)
    }

    /// How acceleration is scaled for the running game's cartridge (`GBA_TILT_SCALE`,
    /// `GB_TILT_SCALE`).
    pub fn set_accel_scale(&self, scale: f32) {
        self.0
            .accel_scale
            .store(finite(scale).to_bits(), Ordering::Relaxed);
    }

    pub fn accel(&self) -> [f32; 3] {
        self.0
            .accel
            .each_ref()
            .map(|a| f32::from_bits(a.load(Ordering::Relaxed)))
    }

    pub fn gyro(&self) -> [f32; 3] {
        self.0
            .gyro
            .each_ref()
            .map(|a| f32::from_bits(a.load(Ordering::Relaxed)))
    }

    /// A new core starts with every sensor off.
    pub(crate) fn forget_requests(&self) {
        self.0.accel_wanted.store(false, Ordering::Relaxed);
        self.0.gyro_wanted.store(false, Ordering::Relaxed);
    }

    /// `retro_set_sensor_state_t`: the accelerometer and gyroscope exist (they read as a level,
    /// still handheld until a sensor is plugged in); there is no light sensor.
    pub(crate) fn set_state(&self, port: c_uint, action: c_uint) -> bool {
        if port != 0 {
            return false;
        }
        let (flag, on) = match action {
            SENSOR_ACCELEROMETER_ENABLE => (&self.0.accel_wanted, true),
            SENSOR_ACCELEROMETER_DISABLE => (&self.0.accel_wanted, false),
            SENSOR_GYROSCOPE_ENABLE => (&self.0.gyro_wanted, true),
            SENSOR_GYROSCOPE_DISABLE => (&self.0.gyro_wanted, false),
            _ => return false,
        };
        flag.store(on, Ordering::Relaxed);
        true
    }

    /// `retro_sensor_get_input_t`.
    pub(crate) fn input(&self, port: c_uint, id: c_uint) -> f32 {
        if port != 0 {
            return 0.0;
        }
        match id {
            SENSOR_ACCELEROMETER_X..=2 => {
                let scale = f32::from_bits(self.0.accel_scale.load(Ordering::Relaxed));
                let a = self.accel()[(id - SENSOR_ACCELEROMETER_X) as usize] * scale;
                a.clamp(-CORE_LIMIT, CORE_LIMIT)
            }
            SENSOR_GYROSCOPE_X..=SENSOR_GYROSCOPE_Z => {
                self.gyro()[(id - SENSOR_GYROSCOPE_X) as usize]
            }
            _ => 0.0,
        }
    }
}

fn finite(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_core_reads_what_was_published_until_the_sensor_goes() {
        let m = Motion::default();
        m.set_accel_scale(1.0);
        assert_eq!(m.input(0, SENSOR_ACCELEROMETER_X), 0.0);
        assert!(!m.connected());
        m.publish([1.0, -2.0, 3.0], [0.5, 0.25, -0.125]);
        assert!(m.connected());
        assert_eq!(m.input(0, 0), 1.0);
        assert_eq!(m.input(0, 1), -2.0);
        assert_eq!(m.input(0, 2), 3.0);
        assert_eq!(m.input(0, SENSOR_GYROSCOPE_Z), -0.125);
        assert_eq!(m.input(1, 0), 0.0, "only port 0 has sensors");
        assert_eq!(m.input(0, 6), 0.0, "no light sensor");
        m.disconnect();
        assert!(!m.connected());
        assert_eq!(m.input(0, 1), 0.0);
    }

    #[test]
    fn enabling_a_sensor_marks_the_game_as_using_motion() {
        let m = Motion::default();
        assert!(!m.wanted());
        assert!(m.set_state(0, SENSOR_ACCELEROMETER_ENABLE));
        assert!(m.wanted());
        assert!(m.set_state(0, SENSOR_ACCELEROMETER_DISABLE));
        assert!(!m.wanted());
        assert!(m.set_state(0, SENSOR_GYROSCOPE_ENABLE));
        assert!(m.wanted());
        m.forget_requests();
        assert!(!m.wanted());
        assert!(!m.set_state(0, 4), "illuminance is refused");
        assert!(!m.set_state(1, SENSOR_ACCELEROMETER_ENABLE));
    }

    #[test]
    fn tilt_is_scaled_like_the_cartridge_and_never_overflows_the_core() {
        let m = Motion::default();
        // Held upright on a GBA cartridge: 1 g is about 0xE4 steps from the centre.
        m.publish([9.806_65, 0.0, 0.0], [0.0; 3]);
        let steps = (m.input(0, 0) * 3e8) as i32 >> 22;
        assert!((226..=229).contains(&steps), "{steps}");
        m.set_accel_scale(GB_TILT_SCALE);
        let steps = (m.input(0, 0) * 3e8) as i32 >> 21;
        assert!((110..=113).contains(&steps), "{steps}");
        // A hard shake stays inside what mGBA can hold.
        m.set_accel_scale(1.0);
        m.publish([-40.0, 40.0, 0.0], [0.0; 3]);
        for id in [0, 1] {
            let v = m.input(0, id) * 3e8;
            assert!(v.abs() < i32::MAX as f32, "{v}");
        }
    }

    #[test]
    fn a_broken_reading_is_published_as_level() {
        let m = Motion::default();
        m.publish([f32::NAN, f32::INFINITY, 1.0], [0.0; 3]);
        assert_eq!(m.accel(), [0.0, 0.0, 1.0]);
    }
}
