//! Backend abstraction: one energy source per OS / tier.
//!
//! Two fundamentally different kinds of hardware interface exist, and the
//! trait mirrors that instead of hiding it:
//!
//!   * Counter backends (Linux RAPL, Intel PCM): the hardware accumulates
//!     microjoules in a register; we diff start/end and handle wraparound.
//!   * Sampled backends (macOS powermetrics, VM util×TDP): the OS reports
//!     instantaneous milliwatts; the Meter integrates power × time.
//!
//! Both produce the same `Measurement`. Confidence labels follow the same
//! ladder as capabilities.py so a proxy can never wear an EXACT badge.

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
    /// The target died on a missing dependency — a definite answer, not
    /// noise. Carries the advisor's diagnosis for the report.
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

/// Source-quality ladder. `Ord` matters: results are capped at the lower
/// of (source quality, measured stability) exactly like classify_confidence().
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Confidence {
    Low,    // LOW_PROXY    - wall clock or worse
    Medium, // MEDIUM_PROXY - perf counters / util×TDP estimate
    High,   // HIGH_PROXY   - reserved (IPMI/BMC)
    Exact,  // EXACT        - hardware energy (RAPL counters, PCM, powermetrics)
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

/// One completed measurement, whatever the backend.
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

/// Cumulative-counter backends: hardware counts microjoules for us.
pub trait CounterBackend: Send {
    fn name(&self) -> &'static str;
    fn confidence(&self) -> Confidence;
    /// Lifecycle hook for backends that need a child process (Intel PCM).
    fn activate(&self) -> Result<(), BackendError> {
        Ok(())
    }
    fn snapshot_uj(&self) -> Result<BTreeMap<String, u64>, BackendError>;
    fn max_range_uj(&self, domain: &str) -> Option<u64>;
    /// Vendor-aware summation: package-* always, plus dram on Intel.
    /// Summing core/uncore on top of package double-counts (see lib.rs).
    fn total_joules_between(
        &self,
        start: &BTreeMap<String, u64>,
        end: &BTreeMap<String, u64>,
    ) -> Result<f64, BackendError>;
    /// Lifecycle hook to shut down helper processes.
    fn deactivate(&self) {}
}

/// Sampled-power backends: OS streams instantaneous mW; the Meter integrates.
pub trait SampledBackend: Send {
    fn name(&self) -> &'static str;
    fn confidence(&self) -> Confidence;
    fn start_sampling(&mut self) -> Result<(), BackendError>;
    fn current_power_mw(&self) -> Result<BTreeMap<String, f64>, BackendError>;
    fn stop_sampling(&mut self) -> Result<(), BackendError>;
}

/// Runtime-selected backend. Created once by detect::best_backend().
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

/// Wraparound-safe counter delta. NEVER hardcode a counter width:
/// Intel client ~262143328850 uJ (~2^38), DRAM ~65000000 uJ.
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
