use std::fmt;
use std::sync::Arc;

use super::ring::Ring;

#[derive(Debug)]
pub enum AudioError {
    NoDevice,
    Config(String),
    Device(String),
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AudioError::NoDevice => write!(f, "no default output device"),
            AudioError::Config(m) => write!(f, "unusable output config: {m}"),
            AudioError::Device(m) => write!(f, "audio device: {m}"),
        }
    }
}

impl std::error::Error for AudioError {}

pub trait AudioSink: Send {
    fn open(&mut self, sample_rate: u32) -> Result<(), AudioError>;
    fn ring(&self) -> Arc<Ring>;
    fn hold_open(&self, _held: bool) {}
    /// Close the output device (and keep it closed) before the system sleeps; `false` lets it
    /// open again. Returns once the device is closed, or after a short wait.
    fn park(&self, _parked: bool) {}
    fn shutdown(&mut self) {
        self.hold_open(false);
        self.ring().set_warm(false);
        self.ring().set_muted(true);
    }
}
