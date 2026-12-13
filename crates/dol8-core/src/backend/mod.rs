
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt;

pub mod estimate;
pub mod linux;
pub mod macos;
pub mod perf;
pub mod windows;

#[derive(Debug)]
pub enum BackendError {
    Unavailable(String),
    Io(std::io::Error),
    Parse(String),
    Dependency(crate::deps::Diagnostic),
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BackendError::Unavailable(s) => write!(f, "backend unavailable: {s}"),
            BackendError::Io(e) => write!(f, "io error: {e}"),
            BackendError::Parse(s) => write!(f, "parse error: {s}"),
            BackendError::Dependency(d) => {
                write!(f, "missing dependency: {}", d.missing)?;
                if !d.suggested_fix.is_empty() {
                    write!(f, " -> fix: {}", d.suggested_fix)?;
                }
                Ok(())
            }
        }
    }
}
impl std::error::Error for BackendError {}
impl From<std::io::Error> for BackendError {
    fn from(e: std::io::Error) -> Self {
        BackendError::Io(e)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Confidence {
    Low,
    Medium,
    High,
    Exact,
}

impl Confidence {
    pub fn as_str(&self) -> &'static str {
        match self {
            Confidence::Low => "LOW_PROXY",
            Confidence::Medium => "MEDIUM_PROXY",
            Confidence::High => "HIGH_PROXY",
            Confidence::Exact => "EXACT",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Measurement {
    pub elapsed_s: f64,
    pub total_joules: f64,
    pub per_domain_joules: BTreeMap<String, f64>,
    pub average_watts: f64,
    pub peak_watts: f64,
}

impl Default for Measurement {
    fn default() -> Self {
        Measurement {
            elapsed_s: 0.0,
            total_joules: 0.0,
            per_domain_joules: BTreeMap::new(),
            average_watts: 0.0,
            peak_watts: 0.0,
        }
    }
}

pub trait CounterBackend: Send {
    fn name(&self) -> &'static str;
    fn confidence(&self) -> Confidence;
    fn activate(&self) -> Result<(), BackendError> {
        Ok(())
    }
    fn snapshot_uj(&self) -> Result<BTreeMap<String, u64>, BackendError>;
    fn max_range_uj(&self, domain: &str) -> Option<u64>;
    fn total_joules_between(
        &self,
        start: &BTreeMap<String, u64>,
        end: &BTreeMap<String, u64>,
    ) -> Result<f64, BackendError>;
    fn deactivate(&self) {}
}

pub trait SampledBackend: Send {
    fn name(&self) -> &'static str;
    fn confidence(&self) -> Confidence;
    fn start_sampling(&mut self) -> Result<(), BackendError>;
    fn current_power_mw(&self) -> Result<BTreeMap<String, f64>, BackendError>;
    fn stop_sampling(&mut self) -> Result<(), BackendError>;
}

pub enum Backend {
    Counter(Box<dyn CounterBackend>),
    Sampled(Box<dyn SampledBackend>),
}

impl Backend {
    pub fn name(&self) -> &'static str {
        match self {
            Backend::Counter(b) => b.name(),
            Backend::Sampled(b) => b.name(),
        }
    }
    pub fn confidence(&self) -> Confidence {
        match self {
            Backend::Counter(b) => b.confidence(),
            Backend::Sampled(b) => b.confidence(),
        }
    }
}

pub fn delta_uj(start: u64, end: u64, max_range: u64) -> Result<u64, BackendError> {
    if end >= start {
        Ok(end - start)
    } else if max_range > 0 {
        Ok((max_range - start) + end)
    } else {
        Err(BackendError::Parse(
            "counter wrapped but max_energy_range_uj is unreadable; refusing to guess".into(),
        ))
    }
}
