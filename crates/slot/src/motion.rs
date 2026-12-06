//! A motion sensor on the USB-C port as the handheld's tilt and gyro.
//!
//! The sensor is a Seeed XIAO nRF52840 Sense running `accessories/xiao-motion`: a USB HID
//! device with six axes and no buttons (the raw accelerometer at ±2 g and gyroscope at
//! ±500 °/s of its LSM6DS3TR-C). A reader thread finds its input node, turns the board's axes
//! into the handheld's with the stored mounting, and publishes the result for the core
//! (`slot_retro::Motion`), which hands it to games with a tilt or gyro cartridge.
//!
//! Handheld axes, as on a GBA SP whose cartridge carries the sensor: X along the hinge to the
//! right, Y across the base towards the hinge, Z out of the button face. Acceleration is what
//! an accelerometer reads (lying flat gives +1 g on Z). The gyro's Z is taken around the axis
//! the player steers with: level and across the hinge, towards the player.
//!
//! Mounting: where the board's axes point on the handheld depends on how it is plugged in, so
//! it is measured once (Gameplay → Tilt sensor): hold the handheld still, then tilt it to the
//! right. A board lying parallel to the base (on a U-shaped adapter) has its own Z along the
//! handheld's, so holding still only tells which face is up, and the hinge is the line
//! across that and the axis the tilt turned around (measured by the gyro). Neither depends on
//! how the handheld was held, so a slightly rolled "level" builds in no offset. A board at
//! some other angle falls back to taking the still pose as level. Until set up, a board
//! hanging upside down under the base is assumed. The board under the base keeps the handheld
//! from lying on a table, so it is held by hand.

use std::fs::File;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use slot_retro::Motion;

use crate::input::evdev::{decode, has_bit, EVENT_BYTES, EV_ABS, EV_SYN};

const DEV: &str = "/dev/input";
const SYS: &str = "/sys/class/input";
const CONFIG: &str = "Config/motion.txt";

/// The board's sensor scales (see `accessories/xiao-motion/boot.py`).
const G_PER_COUNT: f32 = 0.061e-3;
const DPS_PER_COUNT: f32 = 17.5e-3;
const STANDARD_GRAVITY: f32 = 9.806_65;

/// How often the input nodes are looked at while no sensor is plugged in.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// The sensor's product name, as `boot.py` sets it.
const PRODUCT: &str = "XIAO Motion Sensor";
const SEEED_VENDOR: &str = "2886";

/// Calibration: how long the handheld must lie still, and be held tilted, at 125 reports/s.
const FLAT_SAMPLES: u32 = 100;
const TILT_SAMPLES: u32 = 40;
/// A board whose Z is within 60° of gravity while held still lies parallel to the base.
const PARALLEL_COS: f32 = 0.5;
/// Gyro readings above this (°/s) count as turning towards the right tilt.
const TURNING_DPS: f32 = 5.0;
/// The turn the gyro must have seen (°/s summed over reports, about 125 a second: 10°) to
/// tell the axis.
const TURN_SEEN: f32 = 10.0 * 125.0;
const CALIBRATION_TIMEOUT: Duration = Duration::from_secs(45);
const FAILED_SHOWN: Duration = Duration::from_secs(5);

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum MotionStatus {
    /// No sensor is plugged in.
    Missing,
    /// A sensor works with the assumed mounting: it should be set up once.
    Unset,
    /// A sensor works with a measured mounting.
    Ready,
    /// Setting up: waiting for the handheld to be held level and still.
    HoldStill,
    /// Setting up: waiting for the handheld to be held tilted to the right.
    TiltRight,
    /// Setting up did not finish in time; the earlier mounting is kept.
    Failed,
}

impl MotionStatus {
    fn code(self) -> u8 {
        self as u8
    }

    fn from_code(code: u8) -> MotionStatus {
        [
            MotionStatus::Missing,
            MotionStatus::Unset,
            MotionStatus::Ready,
            MotionStatus::HoldStill,
            MotionStatus::TiltRight,
            MotionStatus::Failed,
        ]
        .get(code as usize)
        .copied()
        .unwrap_or(MotionStatus::Missing)
    }

    pub fn calibrating(self) -> bool {
        matches!(self, MotionStatus::HoldStill | MotionStatus::TiltRight)
    }
}

/// The app's side of the reader: what to show, and the request to set the mounting up.
#[derive(Clone)]
pub struct MotionSensor(Arc<Control>);

struct Control {
    status: AtomicU8,
    calibrate: AtomicBool,
    cancel: AtomicBool,
}

impl Default for MotionSensor {
    fn default() -> Self {
        MotionSensor(Arc::new(Control {
            status: AtomicU8::new(MotionStatus::Missing.code()),
            calibrate: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
        }))
    }
}

static INSTALLED: std::sync::OnceLock<MotionSensor> = std::sync::OnceLock::new();

impl MotionSensor {
    /// Starts the handheld's reader once, feeding the core's shared Motion.
    pub fn install(root: &Path) -> MotionSensor {
        INSTALLED
            .get_or_init(|| MotionSensor::start(root, Motion::shared()))
            .clone()
    }

    /// The reader `install` started, if any.
    pub fn installed() -> Option<MotionSensor> {
        INSTALLED.get().cloned()
    }

    /// Starts the reader for the handheld's own input nodes; mounting lives under `root`.
    pub fn start(root: &Path, motion: Motion) -> MotionSensor {
        MotionSensor::start_in(Path::new(DEV), Path::new(SYS), root, motion)
    }

    pub fn start_in(dev: &Path, sys: &Path, root: &Path, motion: Motion) -> MotionSensor {
        let sensor = MotionSensor::default();
        let reader = Reader {
            dev: dev.to_path_buf(),
            sys: sys.to_path_buf(),
            config: root.join(CONFIG),
            motion,
            control: sensor.0.clone(),
        };
        let spawned = std::thread::Builder::new()
            .name("slot-motion".into())
            .spawn(move || reader.run());
        if let Err(e) = spawned {
            eprintln!("advance: motion: {e}");
        }
        sensor
    }

    pub fn status(&self) -> MotionStatus {
        MotionStatus::from_code(self.0.status.load(Ordering::Acquire))
    }

    /// Set the mounting up: hold still, then tilt right. Again while setting up cancels it.
    pub fn calibrate(&self) {
        if self.status().calibrating() {
            self.0.cancel.store(true, Ordering::Release);
        } else if self.status() != MotionStatus::Missing {
            self.0.calibrate.store(true, Ordering::Release);
        }
    }

    fn set(&self, status: MotionStatus) {
        self.0.status.store(status.code(), Ordering::Release);
    }
}

// ----------------------------------------------------------------------------- finding it

/// The sensor's event node: our product name, or Seeed's vendor ID with exactly the six
/// motion axes and no keys.
pub fn find_node(dev: &Path, sys: &Path) -> Option<PathBuf> {
    let mut nodes: Vec<PathBuf> = std::fs::read_dir(dev)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("event"))
        })
        .collect();
    nodes.sort();
    nodes.into_iter().find(|node| {
        let Some(name) = node.file_name() else {
            return false;
        };
        is_sensor(&sys.join(name).join("device"))
    })
}

fn is_sensor(device: &Path) -> bool {
    let read = |file: &str| std::fs::read_to_string(device.join(file)).unwrap_or_default();
    let abs = read("capabilities/abs");
    let six_axes = (0..6).all(|axis| has_bit(&abs, axis));
    let keys = read("capabilities/key");
    let no_keys = keys
        .split_whitespace()
        .all(|word| word.trim_start_matches('0').is_empty());
    let named = read("name").contains(PRODUCT);
    let seeed = read("id/vendor").trim().eq_ignore_ascii_case(SEEED_VENDOR);
    six_axes && no_keys && (named || seeed)
}

/// Lets small changes through: the kernel's joystick filter would hold back changes below
/// 1/256 of the range (about 0.5°), which reads as jitter in a tilt game.
fn unfilter(file: &File) {
    for axis in 0..6u64 {
        let mut info = [0i32; 6];
        let get = 0x8018_4540u64 + axis;
        let set = 0x4018_45c0u64 + axis;
        // SAFETY: EVIOCGABS/EVIOCSABS read and write one struct input_absinfo, six 32-bit
        // integers, and nothing else.
        unsafe {
            if libc::ioctl(file.as_raw_fd(), get as _, info.as_mut_ptr()) != 0 {
                continue;
            }
            info[3] = 0;
            info[4] = 0;
            libc::ioctl(file.as_raw_fd(), set as _, info.as_ptr());
        }
    }
}

// ----------------------------------------------------------------------------- mounting

/// Where the handheld's "up" (Z) and "right" (X) point in the board's axes.
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct Mounting {
    pub up: [f32; 3],
    pub right: [f32; 3],
}

impl Mounting {
    /// A board hanging upside down under the base, its X axis along the hinge.
    pub const ASSUMED: Mounting = Mounting {
        up: [0.0, 0.0, -1.0],
        right: [1.0, 0.0, 0.0],
    };

    /// Measured `up` and `right` made exactly perpendicular unit vectors; None if they are
    /// too close to parallel to mean anything.
    pub fn new(up: [f32; 3], right: [f32; 3]) -> Option<Mounting> {
        let up = unit(up)?;
        let right = unit(sub(right, scale(up, dot(right, up))))?;
        Some(Mounting { up, right })
    }

    /// From the set-up: `level` and `tilted` are the directions of gravity (board axes) held
    /// still and tilted right, `turn` the gyro summed while turning from one to the other.
    pub fn from_setup(level: [f32; 3], tilted: [f32; 3], turn: [f32; 3]) -> Option<Mounting> {
        let level = unit(level)?;
        let tilted = unit(tilted)?;
        // Tipping the right edge down moves "up" towards the left.
        let rough_right = scale(sub(tilted, scale(level, dot(tilted, level))), -1.0);
        if level[2].abs() < PARALLEL_COS {
            return Mounting::new(level, rough_right);
        }
        let up = [0.0, 0.0, level[2].signum()];
        // The tilt turns around a line in the handheld's Y-Z plane (towards the player, at
        // whatever angle the base is held), so it and up span that plane and their cross is
        // the hinge. Without a usable gyro, the line both gravity directions turn around.
        let axis = if norm(turn) >= TURN_SEEN {
            unit(turn)
        } else {
            unit(cross(level, tilted))
        };
        let hinge = axis
            .and_then(|axis| unit(cross(up, axis)))
            .filter(|hinge| dot(*hinge, rough_right).abs() > 0.5);
        let right = match hinge {
            Some(h) if dot(h, rough_right) < 0.0 => scale(h, -1.0),
            Some(h) => h,
            None => rough_right,
        };
        Mounting::new(up, right)
    }

    /// A board-axis vector in the handheld's axes.
    pub fn apply(&self, v: [f32; 3]) -> [f32; 3] {
        let forward = cross(self.up, self.right);
        [dot(self.right, v), dot(forward, v), dot(self.up, v)]
    }

    pub fn load(path: &Path) -> Option<Mounting> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut up = None;
        let mut right = None;
        for line in text.lines() {
            let mut words = line.split_whitespace();
            let key = words.next();
            let v: Vec<f32> = words.filter_map(|w| w.parse().ok()).collect();
            let Ok(v) = <[f32; 3]>::try_from(v) else {
                continue;
            };
            match key {
                Some("up") => up = Some(v),
                Some("right") => right = Some(v),
                _ => {}
            }
        }
        Mounting::new(up?, right?)
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = format!(
            "# Motion sensor mounting: the handheld's up and right in the board's axes.\n\
             # Set by Gameplay > Tilt sensor; delete this file to start over.\n\
             up {:.5} {:.5} {:.5}\nright {:.5} {:.5} {:.5}\n",
            self.up[0], self.up[1], self.up[2], self.right[0], self.right[1], self.right[2]
        );
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)
    }
}

// ----------------------------------------------------------------------------- the reading

/// Raw counts to what the core is given, with the gyro's resting offset learned on the way.
pub struct Tracker {
    pub mounting: Mounting,
    bias: [f32; 3],
    still: u32,
    up: [f32; 3],
}

impl Tracker {
    pub fn new(mounting: Mounting) -> Tracker {
        Tracker {
            mounting,
            bias: [0.0; 3],
            still: 0,
            up: [0.0, 0.0, 1.0],
        }
    }

    /// A board gyro reading with the learned resting offset taken off.
    pub fn steady(&self, gyro_dps: [f32; 3]) -> [f32; 3] {
        sub(gyro_dps, self.bias)
    }

    /// One report: board acceleration in g and rotation in °/s. Returns the handheld's
    /// acceleration in m/s² and rotation in rad/s (X, Y, and Z around the steering axis).
    pub fn update(&mut self, accel_g: [f32; 3], gyro_dps: [f32; 3]) -> ([f32; 3], [f32; 3]) {
        // Learn the gyro's resting offset whenever the handheld rests (about a second of
        // gravity alone and next to no rotation), slowly, so a slow turn is not mistaken for it.
        let drift = sub(gyro_dps, self.bias);
        let resting = (norm(accel_g) - 1.0).abs() < 0.05 && drift.iter().all(|d| d.abs() < 4.0);
        self.still = if resting {
            self.still.saturating_add(1)
        } else {
            0
        };
        if self.still > 125 {
            self.bias = add(self.bias, scale(drift, 0.01));
        }
        let accel = self.mounting.apply(accel_g);
        let gyro = self.mounting.apply(sub(gyro_dps, self.bias));
        if let Some(up) = unit(accel) {
            self.up = unit(add(scale(self.up, 0.95), scale(up, 0.05))).unwrap_or(up);
        }
        // Steering turns the handheld around the level line across the hinge, which the
        // base meets at any angle; a cartridge gyro in the base would see only part of it.
        let hinge = sub([1.0, 0.0, 0.0], scale(self.up, self.up[0]));
        let steer = unit(cross(hinge, self.up)).map_or(gyro[2], |axis| dot(gyro, axis));
        let rad = std::f32::consts::PI / 180.0;
        (
            scale(accel, STANDARD_GRAVITY),
            [gyro[0] * rad, gyro[1] * rad, steer * rad],
        )
    }
}

// ----------------------------------------------------------------------------- setting up

#[derive(Debug)]
pub enum Step {
    HoldStill {
        sum: [f32; 3],
        count: u32,
    },
    TiltRight {
        level: [f32; 3],
        turn: [f32; 3],
        sum: [f32; 3],
        count: u32,
    },
}

pub enum Outcome {
    Waiting,
    Done(Mounting),
}

impl Step {
    pub fn start() -> Step {
        Step::HoldStill {
            sum: [0.0; 3],
            count: 0,
        }
    }

    pub fn status(&self) -> MotionStatus {
        match self {
            Step::HoldStill { .. } => MotionStatus::HoldStill,
            Step::TiltRight { .. } => MotionStatus::TiltRight,
        }
    }

    /// One report in board axes (g, °/s, the gyro's resting offset taken off).
    pub fn feed(&mut self, accel_g: [f32; 3], gyro_dps: [f32; 3]) -> Outcome {
        let turning = norm(gyro_dps);
        match self {
            Step::HoldStill { sum, count } => {
                let still = (norm(accel_g) - 1.0).abs() < 0.08 && turning < 8.0;
                if !still {
                    *sum = [0.0; 3];
                    *count = 0;
                    return Outcome::Waiting;
                }
                *sum = add(*sum, accel_g);
                *count += 1;
                if *count >= FLAT_SAMPLES {
                    if let Some(level) = unit(*sum) {
                        *self = Step::TiltRight {
                            level,
                            turn: [0.0; 3],
                            sum: [0.0; 3],
                            count: 0,
                        };
                    }
                }
                Outcome::Waiting
            }
            Step::TiltRight {
                level,
                turn,
                sum,
                count,
            } => {
                if turning > TURNING_DPS {
                    *turn = add(*turn, gyro_dps);
                }
                let Some(now) = unit(accel_g) else {
                    return Outcome::Waiting;
                };
                let angle = dot(now, *level).clamp(-1.0, 1.0).acos().to_degrees();
                if !(20.0..=80.0).contains(&angle) || turning > 25.0 {
                    *sum = [0.0; 3];
                    *count = 0;
                    return Outcome::Waiting;
                }
                *sum = add(*sum, now);
                *count += 1;
                if *count >= TILT_SAMPLES {
                    if let Some(m) = Mounting::from_setup(*level, *sum, *turn) {
                        return Outcome::Done(m);
                    }
                }
                Outcome::Waiting
            }
        }
    }
}

// ----------------------------------------------------------------------------- the thread

struct Reader {
    dev: PathBuf,
    sys: PathBuf,
    config: PathBuf,
    motion: Motion,
    control: Arc<Control>,
}

impl Reader {
    fn run(self) {
        let sensor = MotionSensor(self.control.clone());
        let failed_at: Mutex<Option<Instant>> = Mutex::new(None);
        loop {
            let Some(node) = find_node(&self.dev, &self.sys) else {
                self.motion.disconnect();
                sensor.set(MotionStatus::Missing);
                self.control.calibrate.store(false, Ordering::Release);
                std::thread::sleep(LOOK_EVERY);
                continue;
            };
            let file = match File::open(&node) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("advance: motion {}: {e}", node.display());
                    std::thread::sleep(LOOK_EVERY * 5);
                    continue;
                }
            };
            eprintln!("advance: motion sensor {}", node.display());
            unfilter(&file);
            self.read(file, &sensor, &failed_at);
            eprintln!("advance: motion sensor {} gone", node.display());
            self.motion.disconnect();
        }
    }

    fn resting_status(&self, measured: bool) -> MotionStatus {
        if measured {
            MotionStatus::Ready
        } else {
            MotionStatus::Unset
        }
    }

    fn read(&self, mut file: File, sensor: &MotionSensor, failed_at: &Mutex<Option<Instant>>) {
        let stored = Mounting::load(&self.config);
        let mut measured = stored.is_some();
        let mut tracker = Tracker::new(stored.unwrap_or(Mounting::ASSUMED));
        let mut step: Option<(Step, Instant)> = None;
        let mut raw = [0i32; 6];
        sensor.set(self.resting_status(measured));
        let mut buf = [0u8; EVENT_BYTES * 32];
        loop {
            let n = match file.read(&mut buf) {
                Ok(0) | Err(_) => return,
                Ok(n) => n,
            };
            for packet in buf[..n].chunks_exact(EVENT_BYTES) {
                let Some(ev) = decode(packet) else { continue };
                if ev.kind == EV_ABS && ev.code < 6 {
                    raw[ev.code as usize] = ev.value;
                    continue;
                }
                if ev.kind != EV_SYN {
                    continue;
                }
                let accel = [0, 1, 2].map(|i| raw[i] as f32 * G_PER_COUNT);
                let gyro = [3, 4, 5].map(|i| raw[i] as f32 * DPS_PER_COUNT);

                if self.control.cancel.swap(false, Ordering::AcqRel) && step.is_some() {
                    step = None;
                    sensor.set(self.resting_status(measured));
                }
                if self.control.calibrate.swap(false, Ordering::AcqRel) {
                    step = Some((Step::start(), Instant::now()));
                    *failed_at.lock().unwrap_or_else(|e| e.into_inner()) = None;
                }
                if let Some((s, started)) = step.as_mut() {
                    match s.feed(accel, tracker.steady(gyro)) {
                        Outcome::Done(m) => {
                            if let Err(e) = m.save(&self.config) {
                                eprintln!("advance: motion: saving {}: {e}", self.config.display());
                            }
                            eprintln!("advance: motion mounting up {:?} right {:?}", m.up, m.right);
                            tracker.mounting = m;
                            measured = true;
                            step = None;
                            sensor.set(MotionStatus::Ready);
                        }
                        Outcome::Waiting if started.elapsed() > CALIBRATION_TIMEOUT => {
                            step = None;
                            *failed_at.lock().unwrap_or_else(|e| e.into_inner()) =
                                Some(Instant::now());
                            sensor.set(MotionStatus::Failed);
                        }
                        Outcome::Waiting => sensor.set(s.status()),
                    }
                } else {
                    let mut failed = failed_at.lock().unwrap_or_else(|e| e.into_inner());
                    if failed.is_some_and(|at| at.elapsed() > FAILED_SHOWN) {
                        *failed = None;
                        sensor.set(self.resting_status(measured));
                    }
                }

                let (a, w) = tracker.update(accel, gyro);
                self.motion.publish(a, w);
            }
        }
    }
}

// ----------------------------------------------------------------------------- vectors

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn norm(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}

fn unit(a: [f32; 3]) -> Option<[f32; 3]> {
    let n = norm(a);
    (n > 1e-3 && n.is_finite()).then(|| scale(a, 1.0 / n))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3], tol: f32) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < tol)
    }

    /// A board turned by `rot` (rows: the board's axes in the handheld's) reads a handheld
    /// vector `v` as this.
    fn on_board(rot: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
        [dot(rot[0], v), dot(rot[1], v), dot(rot[2], v)]
    }

    fn tilted_right(degrees: f32) -> [f32; 3] {
        // Right edge down: "up" leans to the handheld's left.
        let r = degrees.to_radians();
        [-r.sin(), 0.0, r.cos()]
    }

    fn sensor_node(sys: &Path, dev: &Path, n: u32, name: &str, vendor: &str, abs: &str, key: &str) {
        let device = sys.join(format!("event{n}")).join("device");
        std::fs::create_dir_all(device.join("capabilities")).unwrap();
        std::fs::create_dir_all(device.join("id")).unwrap();
        std::fs::write(device.join("name"), format!("{name}\n")).unwrap();
        std::fs::write(device.join("id/vendor"), format!("{vendor}\n")).unwrap();
        std::fs::write(device.join("capabilities/abs"), format!("{abs}\n")).unwrap();
        std::fs::write(device.join("capabilities/key"), format!("{key}\n")).unwrap();
        std::fs::write(dev.join(format!("event{n}")), "").unwrap();
    }

    #[test]
    fn the_sensor_is_found_among_pads_and_the_board_default_hid() {
        let d = tempfile::tempdir().unwrap();
        let (sys, dev) = (d.path().join("sys"), d.path().join("dev"));
        std::fs::create_dir_all(&dev).unwrap();
        // The handheld's buttons, a pad with sticks, CircuitPython's default keyboard.
        sensor_node(&sys, &dev, 0, "gpio-keys", "0001", "0", "7fff 0 0 0 0");
        sensor_node(
            &sys,
            &dev,
            3,
            "Xbox Wireless Controller",
            "045e",
            "3003f",
            "7cdb000000000000 0",
        );
        sensor_node(
            &sys,
            &dev,
            5,
            "Seeed XIAO nRF52840 Sense Keyboard",
            "2886",
            "100000000",
            "733eff 0",
        );
        assert_eq!(find_node(&dev, &sys), None);
        sensor_node(&sys, &dev, 7, "Seeed XIAO Motion Sensor", "2886", "3f", "0");
        assert_eq!(find_node(&dev, &sys), Some(dev.join("event7")));
    }

    #[test]
    fn a_six_axis_device_from_another_maker_needs_the_product_name() {
        let d = tempfile::tempdir().unwrap();
        let (sys, dev) = (d.path().join("sys"), d.path().join("dev"));
        std::fs::create_dir_all(&dev).unwrap();
        sensor_node(&sys, &dev, 2, "Some Flight Stick", "1234", "3f", "0");
        assert_eq!(find_node(&dev, &sys), None);
        sensor_node(&sys, &dev, 4, "Acme XIAO Motion Sensor", "1234", "3f", "0");
        assert_eq!(find_node(&dev, &sys), Some(dev.join("event4")));
    }

    #[test]
    fn the_assumed_mounting_reads_an_upside_down_board_as_level() {
        // Lying level, the upside-down board feels gravity on its own -Z.
        let level = Mounting::ASSUMED.apply([0.0, 0.0, -1.0]);
        assert!(close(level, [0.0, 0.0, 1.0], 1e-6), "{level:?}");
    }

    #[test]
    fn setting_up_learns_any_mounting() {
        // The board's X along the handheld's Y, its Y along X, its Z down (upside down).
        let rot = [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]];
        let mut step = Step::start();
        assert_eq!(step.status(), MotionStatus::HoldStill);
        for _ in 0..FLAT_SAMPLES {
            assert!(matches!(
                step.feed(on_board(rot, [0.0, 0.0, 1.0]), [0.5, -0.3, 0.2]),
                Outcome::Waiting
            ));
        }
        assert_eq!(step.status(), MotionStatus::TiltRight);
        let mut done = None;
        for _ in 0..TILT_SAMPLES {
            if let Outcome::Done(m) = step.feed(on_board(rot, tilted_right(35.0)), [1.0, 0.0, 0.0])
            {
                done = Some(m);
            }
        }
        let m = done.expect("set up after holding the tilt");
        for v in [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.3, -0.5, 0.8],
        ] {
            assert!(
                close(m.apply(on_board(rot, v)), v, 1e-4),
                "{v:?} -> {:?}",
                m.apply(on_board(rot, v))
            );
        }
    }

    /// The handheld held with its base pitched `pitch`° (positive: screen turned towards the
    /// player) and rolled `roll`° to the right (right edge down): rows of its orientation in
    /// the room (x right, y away from the player, z up).
    fn held(pitch: f32, roll: f32) -> [[f32; 3]; 3] {
        let (sp, cp) = pitch.to_radians().sin_cos();
        let (sr, cr) = roll.to_radians().sin_cos();
        let rx = [[1.0, 0.0, 0.0], [0.0, cp, -sp], [0.0, sp, cp]];
        let ry = [[cr, 0.0, sr], [0.0, 1.0, 0.0], [-sr, 0.0, cr]];
        let col = |m: [[f32; 3]; 3], j: usize| [m[0][j], m[1][j], m[2][j]];
        ry.map(|row| [0, 1, 2].map(|j| dot(row, col(rx, j))))
    }

    /// Gravity (what the accelerometer reads) in the handheld's axes.
    fn gravity(pitch: f32, roll: f32) -> [f32; 3] {
        held(pitch, roll)[2]
    }

    /// Set up with the board turned by `board`: hold still at `pitch`/`roll`, then tilt right by
    /// `by`° around the line towards the player, turning at 90°/s, and hold there.
    fn set_up(board: [[f32; 3]; 3], pitch: f32, roll: f32, by: f32) -> Mounting {
        let mut step = Step::start();
        for _ in 0..FLAT_SAMPLES {
            step.feed(on_board(board, gravity(pitch, roll)), [0.0; 3]);
        }
        assert_eq!(step.status(), MotionStatus::TiltRight);
        let per_report = 90.0 / 125.0;
        let mut angle = roll;
        while angle < roll + by {
            angle += per_report;
            // Turning about the room's y axis, seen in the handheld's axes.
            let spin = scale(held(pitch, angle)[1], 90.0);
            assert!(matches!(
                step.feed(
                    on_board(board, gravity(pitch, angle)),
                    on_board(board, spin)
                ),
                Outcome::Waiting
            ));
        }
        for _ in 0..TILT_SAMPLES {
            if let Outcome::Done(m) = step.feed(on_board(board, gravity(pitch, angle)), [0.0; 3]) {
                return m;
            }
        }
        panic!("not set up after holding the tilt");
    }

    /// Upside down under the base, twisted 30° in its plane: the U-shaped adapter.
    const UNDER_THE_BASE: [[f32; 3]; 3] = [
        [0.866_025_4, 0.5, 0.0],
        [0.5, -0.866_025_4, 0.0],
        [0.0, 0.0, -1.0],
    ];

    #[test]
    fn a_rolled_or_pitched_hold_builds_in_no_offset() {
        for (pitch, roll) in [(25.0, 8.0), (40.0, -10.0), (-15.0, 5.0), (0.0, 0.0)] {
            let m = set_up(UNDER_THE_BASE, pitch, roll, 35.0);
            // Straight side to side reads as straight, at any base angle.
            for play_pitch in [0.0, 20.0, 45.0] {
                let x = m.apply(on_board(UNDER_THE_BASE, gravity(play_pitch, 0.0)))[0];
                assert!(
                    x.abs() < 0.01,
                    "set up at {pitch}/{roll}, held at {play_pitch}: {x}"
                );
                let x = m.apply(on_board(UNDER_THE_BASE, gravity(play_pitch, 20.0)))[0];
                let want = -(20f32.to_radians().sin());
                assert!(
                    (x - want).abs() < 0.01,
                    "{pitch}/{roll} at {play_pitch}: {x}"
                );
            }
            // The handheld's axes come out exactly.
            let up = m.apply(on_board(UNDER_THE_BASE, [0.0, 0.0, 1.0]));
            assert!(close(up, [0.0, 0.0, 1.0], 1e-4), "{up:?}");
        }
    }

    #[test]
    fn without_a_gyro_turn_the_tilt_alone_finds_the_hinge() {
        let mut step = Step::start();
        for _ in 0..FLAT_SAMPLES {
            step.feed(on_board(UNDER_THE_BASE, gravity(30.0, 6.0)), [0.0; 3]);
        }
        let mut done = None;
        for _ in 0..TILT_SAMPLES {
            if let Outcome::Done(m) =
                step.feed(on_board(UNDER_THE_BASE, gravity(30.0, 41.0)), [0.0; 3])
            {
                done = Some(m);
            }
        }
        let m = done.expect("set up");
        let x = m.apply(on_board(UNDER_THE_BASE, gravity(30.0, 0.0)))[0];
        assert!(x.abs() < 0.01, "{x}");
    }

    #[test]
    fn a_board_at_another_angle_takes_the_still_pose_as_level() {
        // Standing on its edge across the base: its Z points towards the player.
        let board = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]];
        let m = set_up(board, 0.0, 0.0, 35.0);
        for v in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            let got = m.apply(on_board(board, v));
            assert!(close(got, v, 1e-3), "{v:?} -> {got:?}");
        }
    }

    #[test]
    fn moving_while_lying_flat_starts_the_count_again() {
        let mut step = Step::start();
        for _ in 0..FLAT_SAMPLES - 1 {
            step.feed([0.0, 0.0, 1.0], [0.0; 3]);
        }
        step.feed([0.0, 0.0, 1.0], [0.0, 30.0, 0.0]);
        for _ in 0..FLAT_SAMPLES - 1 {
            step.feed([0.0, 0.0, 1.0], [0.0; 3]);
        }
        assert_eq!(step.status(), MotionStatus::HoldStill);
        step.feed([0.0, 0.0, 1.0], [0.0; 3]);
        assert_eq!(step.status(), MotionStatus::TiltRight);
    }

    #[test]
    fn a_slight_or_a_wild_tilt_does_not_count_as_right() {
        let mut step = Step::start();
        for _ in 0..FLAT_SAMPLES {
            step.feed([0.0, 0.0, 1.0], [0.0; 3]);
        }
        for _ in 0..TILT_SAMPLES * 3 {
            assert!(matches!(
                step.feed(tilted_right(8.0), [0.0; 3]),
                Outcome::Waiting
            ));
            assert!(matches!(
                step.feed(tilted_right(90.0), [0.0; 3]),
                Outcome::Waiting
            ));
        }
        assert_eq!(step.status(), MotionStatus::TiltRight);
    }

    #[test]
    fn the_mounting_survives_a_restart() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join(CONFIG);
        assert_eq!(Mounting::load(&path), None);
        let m = Mounting::new([0.0, 0.6, -0.8], [1.0, 0.0, 0.0]).unwrap();
        m.save(&path).unwrap();
        let back = Mounting::load(&path).unwrap();
        assert!(close(back.up, m.up, 1e-4) && close(back.right, m.right, 1e-4));
        std::fs::write(&path, "up 0 0 1\nright 0 0 2\n").unwrap();
        assert_eq!(Mounting::load(&path), None, "parallel axes mean nothing");
    }

    #[test]
    fn the_core_gets_metres_per_second_squared_and_steering_rotation() {
        let mut t = Tracker::new(Mounting::ASSUMED);
        // Level and still: gravity on Z.
        let (a, w) = t.update([0.0, 0.0, -1.0], [0.0; 3]);
        assert!(close(a, [0.0, 0.0, STANDARD_GRAVITY], 1e-4), "{a:?}");
        assert!(close(w, [0.0; 3], 1e-6));
        // Turning anticlockwise (as the player sees it) around the axis towards the player:
        // that axis is the handheld's -Y when it lies level, the board's +Y upside down.
        let (_, w) = t.update([0.0, 0.0, -1.0], [0.0, 90.0, 0.0]);
        assert!((w[2] - std::f32::consts::FRAC_PI_2).abs() < 1e-3, "{w:?}");
    }

    #[test]
    fn steering_is_measured_whatever_the_base_angle() {
        let mut t = Tracker::new(Mounting::new([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).unwrap());
        // Base raised 60° towards the player (screen up and away): "up" in the handheld's axes.
        let tilt = 60f32.to_radians();
        let up = [0.0, -tilt.sin(), tilt.cos()];
        for _ in 0..200 {
            t.update(up, [0.0; 3]);
        }
        // Steering axis: level, across the hinge, towards the player.
        let towards_player = [0.0, -tilt.cos(), -tilt.sin()];
        let (_, w) = t.update(up, scale(towards_player, 30.0));
        assert!((w[2] - 30f32.to_radians()).abs() < 1e-3, "{w:?}");
    }

    #[test]
    fn a_resting_gyro_offset_fades_away() {
        let mut t = Tracker::new(Mounting::new([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).unwrap());
        let mut w = [0.0; 3];
        for _ in 0..2000 {
            w = t.update([0.0, 0.0, 1.0], [1.5, -0.8, 2.0]).1;
        }
        assert!(w.iter().all(|v| v.abs() < 0.2f32.to_radians()), "{w:?}");
    }
}
