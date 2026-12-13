//! Meter: wraps any Backend and produces a Measurement.
//! Sampled backends are ticked at a fixed interval by the driver.

use crate::backend::{Backend, BackendError, Measurement, delta_uj};
use crate::runner::{self, RunOutcome};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

pub struct Meter {
    backend: Backend,
    interval: Duration,
    start_t: Option<Instant>,
    start_counters: Option<BTreeMap<String, u64>>,
    last_sample: Option<(Instant, BTreeMap<String, f64>)>,
    acc_joules: f64,
    peak_watts: f64,
}

impl Meter {
    pub fn new(backend: Backend) -> Self {
        Meter {
            backend,
            interval: Duration::from_millis(100),
            start_t: None,
            start_counters: None,
            last_sample: None,
            acc_joules: 0.0,
            peak_watts: 0.0,
        }
    }

    pub fn set_interval(&mut self, d: Duration) {
        self.interval = d;
    }
    pub fn interval(&self) -> Duration {
        self.interval
    }
    pub fn backend_name(&self) -> &'static str {
        self.backend.name()
    }
    pub fn backend_confidence(&self) -> crate::backend::Confidence {
        self.backend.confidence()
    }

    pub fn begin(&mut self) -> Result<(), BackendError> {
        self.start_t = Some(Instant::now());
        match &mut self.backend {
            Backend::Counter(b) => {
                b.activate()?;
                self.start_counters = Some(b.snapshot_uj()?);
            }
            Backend::Sampled(b) => b.start_sampling()?,
        }
        Ok(())
    }

    /// Called by the driver every `interval` while the target runs.
    /// Counter backends are free no-ops; sampled backends integrate here.
    pub fn tick(&mut self) -> Result<(), BackendError> {
        if let Backend::Sampled(b) = &mut self.backend {
            let now = Instant::now();
            let power = b.current_power_mw()?; // mW per domain
            if let Some((t_prev, _)) = self.last_sample {
                let dt = now.duration_since(t_prev).as_secs_f64().max(1e-9);
                let total_mw: f64 = power.values().sum();
                self.acc_joules += total_mw / 1000.0 * dt;
                self.peak_watts = self.peak_watts.max(total_mw / 1000.0);
            }
            self.last_sample = Some((now, power));
        }
        Ok(())
    }

    pub fn end(&mut self) -> Result<Measurement, BackendError> {
        let elapsed = self
            .start_t
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0);
        let elapsed = elapsed.max(1e-9);
        match &mut self.backend {
            Backend::Counter(b) => {
                let end = b.snapshot_uj()?;
                let start = self.start_counters.take().ok_or_else(|| {
                    BackendError::Unavailable("meter.end() before begin()".into())
                })?;
                let mut per_domain = BTreeMap::new();
                for (domain, s) in &start {
                    if let Some(e) = end.get(domain) {
                        let d = delta_uj(*s, *e, b.max_range_uj(domain).unwrap_or(0))?;
                        per_domain.insert(domain.clone(), d as f64 / 1_000_000.0);
                    }
                }
                let total = b.total_joules_between(&start, &end)?;
                let avg = total / elapsed;
                let out = Measurement {
                    elapsed_s: elapsed,
                    total_joules: total,
                    average_watts: avg,
                    // Counters give no intra-run peak; documented honestly.
                    peak_watts: avg,
                    per_domain_joules: per_domain,
                };
                b.deactivate();
                Ok(out)
            }
            Backend::Sampled(b) => {
                b.stop_sampling()?;
                let out = Measurement {
                    elapsed_s: elapsed,
                    total_joules: self.acc_joules,
                    average_watts: self.acc_joules / elapsed,
                    peak_watts: self.peak_watts,
                    per_domain_joules: self
                        .last_sample
                        .take()
                        .map(|(_, p)| {
                            p.into_iter()
                                .map(|(k, mw)| (k, mw / 1000.0 * elapsed))
                                .collect()
                        })
                        .unwrap_or_default(),
                };
                Ok(out)
            }
        }
    }
}

/// Convenience: measure one closure (used by `watch`, baselines, boot).
pub fn measure_for<F: FnMut()>(backend: Backend, mut f: F) -> Result<Measurement, BackendError> {
    let mut m = Meter::new(backend);
    m.begin()?;
    f();
    m.end()
}

/// Measure one target run: begin the meter, run the child in a worker
/// thread, tick the meter at its interval until the child exits, then end.
/// `factory` must return a FRESH backend — sampled backends own threads and
/// state, and reusing them across runs double-counts joules.
pub fn measure_target(
    factory: &dyn Fn() -> Backend,
    cmd: &[String],
    cwd: Option<&Path>,
    timeout: Duration,
) -> std::io::Result<(RunOutcome, Measurement)> {
    measure_target_captured(factory, cmd, cwd, timeout)
        .map(|(o, m, _stderr)| (o, m))
}

/// Same as measure_target, plus the child's captured stderr lines for the
/// Dependency Error Advisor.
pub fn measure_target_captured(
    factory: &dyn Fn() -> Backend,
    cmd: &[String],
    cwd: Option<&Path>,
    timeout: Duration,
) -> std::io::Result<(RunOutcome, Measurement, Vec<String>)> {
    measure_target_captured_interval(factory, cmd, cwd, timeout, Duration::from_millis(100))
}

/// Same as measure_target_captured, but the meter ticks every `tick_interval`
/// while the child runs. Sampled backends (NT estimate, powermetrics) need a
/// fast tick to resolve short scripts; counter backends ignore ticks, so a
/// small interval only costs idle loop wakeups there.
pub fn measure_target_captured_interval(
    factory: &dyn Fn() -> Backend,
    cmd: &[String],
    cwd: Option<&Path>,
    timeout: Duration,
    tick_interval: Duration,
) -> std::io::Result<(RunOutcome, Measurement, Vec<String>)> {
    let mut meter = Meter::new(factory());
    meter.set_interval(tick_interval);
    meter.begin().map_err(|e| {
        std::io::Error::new(
            std::io::ErrorKind::Other,
            format!("backend failed to start: {e}"),
        )
    })?;

    let cmd_owned: Vec<String> = cmd.to_vec();
    let cwd_owned = cwd.map(|p| p.to_path_buf());
    let (tx, rx) = channel();
    let worker = std::thread::spawn(move || {
        let result = runner::run_target_captured(&cmd_owned, cwd_owned.as_deref(), timeout);
        let _ = tx.send(result);
    });

    let (outcome, stderr_lines) = loop {
        match rx.recv_timeout(meter.interval()) {
            Ok(res) => break res?,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                let _ = meter.tick();
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    "target worker died unexpectedly",
                ));
            }
        }
    };
    worker.join().map_err(|_| {
        std::io::Error::new(std::io::ErrorKind::Other, "target worker panicked")
    })?;

    let meas = meter.end().map_err(|e| {
        std::io::Error::new(std::io::ErrorKind::Other, format!("meter end failed: {e}"))
    })?;
    Ok((outcome, meas, stderr_lines))
}
