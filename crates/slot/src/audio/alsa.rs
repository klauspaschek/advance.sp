use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use libloading::Library;

use super::pacer::Pacer;
use super::ring::Ring;
use super::silence::Silence;
use super::sink::{AudioError, AudioSink};

const SND_PCM_STREAM_PLAYBACK: c_int = 0;
const SND_PCM_FORMAT_S16_LE: c_int = 2;
const SND_PCM_ACCESS_RW_INTERLEAVED: c_int = 3;
const CHANNELS: c_uint = 2;

const LATENCY_US: c_uint = 40_000;

const PERIOD_FRAMES: usize = 512;

const RELEASE_AFTER: Duration = Duration::from_secs(3);

/// How long `park` waits for the output thread to close the device.
const PARK_WAIT: Duration = Duration::from_millis(500);

/// `snd_pcm_writei` on a stream the system suspended.
const ESTRPIPE: i64 = 86;

pub fn requested_device() -> Option<String> {
    let path =
        std::env::var_os("SLOT_AUDIO_ROUTE").unwrap_or_else(|| "/run/advance-audio-device".into());
    let text = std::fs::read_to_string(path).ok()?;
    parse_device(&text)
}

fn parse_device(text: &str) -> Option<String> {
    let name = text.trim();
    if crate::usb_audio::valid_route(name) {
        return Some(name.to_owned());
    }
    let address = name
        .strip_prefix("bluealsa:DEV=")?
        .strip_suffix(",PROFILE=a2dp")?;
    let parts: Vec<_> = address.split(':').collect();
    if parts.len() != 6
        || !parts
            .iter()
            .all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return None;
    }
    // The plug wrapper resamples the emulator's rate to the headphone transport's rate.
    Some(format!("plug:SLAVE='{name}'"))
}

// A selected headset never falls back to the speaker. Selecting Internal speaker
// explicitly clears the route, including when headphones go out of range.
fn candidates(requested: Option<&str>) -> impl Iterator<Item = &str> {
    requested
        .into_iter()
        .chain(DEVICES.into_iter().filter(move |_| requested.is_none()))
}

const DEVICES: [&str; 4] = ["plug:default", "default", "plughw:0,0", "hw:0,0"];

type PcmOpen = unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
type PcmSetParams =
    unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
type PcmWritei = unsafe extern "C" fn(*mut c_void, *const c_void, u64) -> i64;
type PcmRecover = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;
type PcmDrop = unsafe extern "C" fn(*mut c_void) -> c_int;
type PcmClose = unsafe extern "C" fn(*mut c_void) -> c_int;
type StrError = unsafe extern "C" fn(c_int) -> *const c_char;

struct Alsa {
    open: PcmOpen,
    set_params: PcmSetParams,
    writei: PcmWritei,
    recover: PcmRecover,
    drop: PcmDrop,
    drain: PcmDrop,
    close: PcmClose,
    strerror: StrError,
    _lib: Library,
}

impl Alsa {
    fn load() -> Result<Self, AudioError> {
        let lib = unsafe { Library::new("libasound.so.2") }
            .or_else(|_| unsafe { Library::new("libasound.so") })
            .map_err(|e| AudioError::Device(format!("libasound: {e}")))?;
        macro_rules! get {
            ($name:literal) => {
                *lib.get(concat!($name, "\0").as_bytes())
                    .map_err(|e| AudioError::Device(format!("{}: {e}", $name)))?
            };
        }
        unsafe {
            Ok(Alsa {
                open: get!("snd_pcm_open"),
                set_params: get!("snd_pcm_set_params"),
                writei: get!("snd_pcm_writei"),
                recover: get!("snd_pcm_recover"),
                drop: get!("snd_pcm_drop"),
                drain: get!("snd_pcm_drain"),
                close: get!("snd_pcm_close"),
                strerror: get!("snd_strerror"),
                _lib: lib,
            })
        }
    }

    fn message(&self, err: c_int) -> String {
        let text = unsafe { (self.strerror)(err) };
        match text.is_null() {
            true => format!("error {err}"),
            false => unsafe { CStr::from_ptr(text) }
                .to_string_lossy()
                .into_owned(),
        }
    }

    fn open_pcm(&self, rate: u32) -> Result<(*mut c_void, String), AudioError> {
        let mut last = AudioError::NoDevice;
        let requested = requested_device();
        for name in candidates(requested.as_deref()) {
            let Ok(cname) = CString::new(name) else {
                continue;
            };
            let mut pcm: *mut c_void = std::ptr::null_mut();
            let err = unsafe { (self.open)(&mut pcm, cname.as_ptr(), SND_PCM_STREAM_PLAYBACK, 0) };
            if err < 0 || pcm.is_null() {
                last = AudioError::Device(format!("{name}: {}", self.message(err)));
                continue;
            }
            let err = unsafe {
                (self.set_params)(
                    pcm,
                    SND_PCM_FORMAT_S16_LE,
                    SND_PCM_ACCESS_RW_INTERLEAVED,
                    CHANNELS,
                    rate,
                    1,
                    LATENCY_US,
                )
            };
            if err < 0 {
                unsafe { (self.close)(pcm) };
                last = AudioError::Config(format!("{name}: {}", self.message(err)));
                continue;
            }
            eprintln!("advance: audio {name} at {rate} Hz");
            return Ok((pcm, name.to_owned()));
        }
        Err(last)
    }
}

pub struct AlsaSink {
    ring: Arc<Ring>,
    held: Arc<AtomicBool>,
    park: Arc<Park>,
    device: Option<Device>,
}

/// Asked by the app before deep sleep, answered by the output thread.
#[derive(Default)]
struct Park {
    wanted: AtomicBool,
    closed: AtomicBool,
}

struct Device {
    stop: Arc<AtomicBool>,
    join: JoinHandle<()>,
}

impl AlsaSink {
    pub fn new() -> Self {
        AlsaSink {
            ring: Arc::new(Ring::new(0)),
            held: Arc::new(AtomicBool::new(false)),
            park: Arc::new(Park::default()),
            device: None,
        }
    }

    fn close(&mut self) {
        if let Some(d) = self.device.take() {
            d.stop.store(true, Ordering::Relaxed);
            let _ = d.join.join();
        }
    }
}

impl Default for AlsaSink {
    fn default() -> Self {
        AlsaSink::new()
    }
}

impl Drop for AlsaSink {
    fn drop(&mut self) {
        self.close();
    }
}

impl AudioSink for AlsaSink {
    fn open(&mut self, sample_rate: u32) -> Result<(), AudioError> {
        self.close();
        let ring = self.ring.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let held = self.held.clone();
        let park = self.park.clone();
        let (ready_tx, ready_rx) = mpsc::channel();
        let join = std::thread::Builder::new()
            .name("advance-audio".into())
            .spawn(move || match play(&ring, sample_rate) {
                Ok(mut device) => {
                    let _ = ready_tx.send(Ok(()));
                    device.run(&ring, &flag, &held, &park);
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                }
            })
            .map_err(|e| AudioError::Device(e.to_string()))?;
        match ready_rx.recv() {
            Ok(Ok(())) => {
                self.device = Some(Device { stop, join });
                Ok(())
            }
            Ok(Err(e)) => {
                let _ = join.join();
                Err(e)
            }
            Err(_) => {
                let _ = join.join();
                Err(AudioError::Device("output thread stopped".into()))
            }
        }
    }

    fn hold_open(&self, held: bool) {
        self.held.store(held, Ordering::Relaxed);
    }

    // BaseOS's default PCM switches the speaker and line-out path on when a stream opens and
    // back when it closes. A stream left open through deep sleep wakes with the codec's path
    // off (a pop, then silence) and the switches locked by the open stream, so close it first
    // and open a fresh one afterwards.
    fn park(&self, parked: bool) {
        self.park.closed.store(false, Ordering::Release);
        self.park.wanted.store(parked, Ordering::Release);
        if !parked || self.device.is_none() {
            return;
        }
        let until = Instant::now() + PARK_WAIT;
        while !self.park.closed.load(Ordering::Acquire) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn shutdown(&mut self) {
        self.hold_open(false);
        self.ring.set_warm(false);
        self.ring.set_muted(true);
        self.close();
    }

    fn ring(&self) -> Arc<Ring> {
        self.ring.clone()
    }
}

struct Playback {
    alsa: Alsa,
    pcm: Option<*mut c_void>,
    rate: u32,
    failing: bool,
    /// While the output cannot be opened (headphones gone), when to try again: not on every
    /// period, which filled the log with thousands of failed opens.
    retry_at: Option<Instant>,
    route: Option<String>,
    actual: String,
}

fn play(ring: &Arc<Ring>, sample_rate: u32) -> Result<Playback, AudioError> {
    let alsa = Alsa::load()?;

    ring.reopen(sample_rate);
    Ok(Playback {
        alsa,
        pcm: None,
        rate: sample_rate,
        failing: false,
        retry_at: None,
        route: requested_device(),
        actual: String::new(),
    })
}

impl Playback {
    fn run(&mut self, ring: &Ring, stop: &AtomicBool, held: &AtomicBool, park: &Park) {
        let mut buf = vec![0i16; PERIOD_FRAMES * CHANNELS as usize];
        let span = Duration::from_secs_f64(PERIOD_FRAMES as f64 / self.rate as f64);
        let mut silence = Silence::quiet(RELEASE_AFTER);
        let mut route_check = Instant::now();

        let mut pace = Pacer::new(span);
        while !stop.load(Ordering::Relaxed) {
            if self.route.as_ref().is_some_and(|r| *r != self.actual) {
                self.release();
            }
            if route_check.elapsed() >= Duration::from_millis(200) {
                let route = requested_device();
                if route != self.route || route.as_ref().is_some_and(|r| *r != self.actual) {
                    self.release();
                    if route != self.route {
                        // a new output is tried at once
                        self.retry_at = None;
                    }
                    self.route = route;
                }
                route_check = Instant::now();
            }
            ring.fill(&mut buf);
            let hold = silence.hear(&buf, span) || ring.warm();
            if park.wanted.load(Ordering::Acquire) {
                if self.pcm.is_some() {
                    self.release();
                    eprintln!("advance: audio closed for sleep");
                }
                park.closed.store(true, Ordering::Release);
                std::thread::sleep(pace.wait(Instant::now()));
                continue;
            }
            match (self.pcm, hold) {
                (Some(_), false) if !held.load(Ordering::Relaxed) => {
                    self.release();
                    eprintln!("advance: audio released after silence");
                }
                (None, true) if self.retry_at.is_none_or(|at| Instant::now() >= at) => match self.alsa.open_pcm(self.rate) {
                    Ok((pcm, name)) => {
                        self.actual = name;
                        eprintln!("advance: audio reopened at {:.1} ms", crate::boot_time::ms());
                        self.pcm = Some(pcm);
                        self.failing = false;
                        self.retry_at = None;
                    }
                    Err(e) => {
                        if !self.failing {
                            eprintln!("advance: audio: {e}, retrying");
                            self.failing = true;
                        }
                        self.retry_at = Some(Instant::now() + Duration::from_millis(500));
                    }
                },
                _ => {}
            }
            match self.pcm {
                Some(pcm) => {
                    pace.reset();
                    if !self.write(pcm, &buf) {
                        self.release();
                        std::thread::sleep(Duration::from_millis(200));
                    }
                }
                None => std::thread::sleep(pace.wait(Instant::now())),
            }
        }
        // Finish with actual zero PCM before closing the DAC. Abruptly dropping
        // an active stream at process shutdown can truncate its last period.
        if let Some(pcm) = self.pcm.take() {
            buf.fill(0);
            if self.write(pcm, &buf) {
                unsafe { (self.alsa.drain)(pcm); }
            } else {
                unsafe { (self.alsa.drop)(pcm); }
            }
            unsafe { (self.alsa.close)(pcm); }
        }
    }

    fn write(&self, pcm: *mut c_void, buf: &[i16]) -> bool {
        let mut written = 0;
        let mut stalled = 0;
        while written < PERIOD_FRAMES {
            let at = written * CHANNELS as usize;
            let frames = unsafe {
                (self.alsa.writei)(
                    pcm,
                    buf[at..].as_ptr() as *const c_void,
                    (PERIOD_FRAMES - written) as u64,
                )
            };
            if frames == -ESTRPIPE {
                // Suspended under us: resuming keeps the codec's path off, a new stream does not.
                eprintln!("advance: audio was suspended, reopening");
                return false;
            }
            if frames <= 0 {
                stalled += 1;
                if stalled >= 5 {
                    return false;
                }
            } else {
                stalled = 0;
            }
            if frames < 0 {
                let err = unsafe { (self.alsa.recover)(pcm, frames as c_int, 1) };
                if err < 0 {
                    eprintln!("advance: audio: {}", self.alsa.message(err));
                    return false;
                }
                continue;
            }
            if frames == 0 {
                std::thread::sleep(Duration::from_millis(1));
            }
            written += frames as usize;
        }
        true
    }

    fn release(&mut self) {
        if let Some(pcm) = self.pcm.take() {
            unsafe {
                (self.alsa.drop)(pcm);
                (self.alsa.close)(pcm);
            }
        }
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
mod tests {
    use super::{candidates, parse_device, DEVICES};
    #[test]
    fn quiet_headphone_failure_has_no_speaker_candidate() {
        assert_eq!(
            candidates(Some("headset")).collect::<Vec<_>>(),
            vec!["headset"]
        );
        assert_eq!(candidates(None).collect::<Vec<_>>(), DEVICES);
    }
    #[test]
    fn usb_playback_resamples_without_implicit_speaker_fallback() {
        let route = "plughw:CARD=Audio,DEV=0";
        assert_eq!(parse_device(route), Some(route.into()));
        assert_eq!(candidates(Some(route)).collect::<Vec<_>>(), vec![route]);
    }
    #[test]
    fn headphone_route_wraps_bluealsa_for_resampling_and_rejects_other_pcm_names() {
        assert_eq!(
            parse_device("bluealsa:DEV=AA:BB:CC:DD:EE:FF,PROFILE=a2dp\n"),
            Some("plug:SLAVE='bluealsa:DEV=AA:BB:CC:DD:EE:FF,PROFILE=a2dp'".into())
        );
        for route in [
            "",
            "default",
            "bluealsa:DEV=bad,PROFILE=a2dp",
            "bluealsa:DEV=AA:BB:CC:DD:EE:FF,PROFILE=sco",
        ] {
            assert_eq!(parse_device(route), None);
        }
    }
}
