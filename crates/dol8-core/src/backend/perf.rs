//! Linux Tier D: perf hardware counters as an energy proxy.
//! Same events and same proxy formula as the v0.4 engine:
//!     proxy = instructions + 5 * cache-misses

use super::{BackendError, Confidence, CounterBackend};
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

pub struct PerfProxyBackend;

pub fn probe() -> Result<PerfProxyBackend, BackendError> {
    if Command::new("perf").arg("--version").output().is_err() {
        return Err(BackendError::Unavailable("perf binary not found".into()));
    }
    // perf_event_paranoid <= 2 permits unprivileged use (see capabilities.py)
    let paranoid = fs::read_to_string("/proc/sys/kernel/perf_event_paranoid")
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok());
    if let Some(p) = paranoid {
        if p > 2 {
            return Err(BackendError::Unavailable(format!(
                "perf_event_paranoid={p} (>2); run: sudo sysctl kernel.perf_event_paranoid=2"
            )));
        }
    }
    Ok(PerfProxyBackend)
}

pub fn run_perf_proxy(
    script: &std::path::Path,
    cwd: &std::path::Path,
    timeout: u64,
) -> Result<f64, BackendError> {
    let _ = timeout; // enforced by the caller's runner timeout in the full flow
    let out = std::env::temp_dir().join(".dol8_perf.out");
    let status = Command::new("perf")
        .args(["stat", "-e", "instructions,cache-misses,cycles", "-x", ",", "-o"])
        .arg(&out)
        .arg("--")
        .arg("python3")
        .arg(script)
        .current_dir(cwd)
        .status()?;

    if !status.success() {
        let _ = fs::remove_file(&out);
        return Err(BackendError::Unavailable(
            "script under perf exited non-zero".into(),
        ));
    }
    let content = fs::read_to_string(&out).unwrap_or_default();
    let _ = fs::remove_file(&out);

    let (mut ins, mut cm) = (None, None);
    for line in content.lines() {
        let p: Vec<&str> = line.split(',').collect();
        if p.len() < 3 {
            continue;
        }
        let raw = p[0].trim();
        if raw.contains("<not supported>") || raw.contains("<not counted>") {
            return Err(BackendError::Parse(format!(
                "perf event unavailable ({}) — no vPMU? Refusing to report a proxy.",
                p[2].trim()
            )));
        }
        let val: u64 = raw
            .parse()
            .map_err(|_| BackendError::Parse(format!("unparseable perf value {raw:?}")))?;
        let ev = p[2].trim().to_lowercase();
        if ev.contains("instructions") {
            ins = Some(val);
        } else if ev.contains("cache-misses") {
            cm = Some(val);
        }
    }
    match (ins, cm) {
        (Some(i), Some(c)) if i > 0 => Ok(i as f64 + c as f64 * 5.0),
        _ => Err(BackendError::Parse(
            "perf returned no usable instruction count".into(),
        )),
    }
}

// PerfProxyBackend measures whole child runs, so it is not a CounterBackend in
// the Meter sense; the compare engine calls run_perf_proxy() directly, exactly
// like the v0.4 flow. Confidence: Medium proxy. This impl exists only so
// detect.rs can report it in available_sources().
impl CounterBackend for PerfProxyBackend {
    fn name(&self) -> &'static str {
        "perf"
    }
    fn confidence(&self) -> Confidence {
        Confidence::Medium
    }
    fn snapshot_uj(&self) -> Result<BTreeMap<String, u64>, BackendError> {
        Err(BackendError::Unavailable(
            "perf is a per-run proxy, not a counter source".into(),
        ))
    }
    fn max_range_uj(&self, _: &str) -> Option<u64> {
        None
    }
    fn total_joules_between(
        &self,
        _: &BTreeMap<String, u64>,
        _: &BTreeMap<String, u64>,
    ) -> Result<f64, BackendError> {
        Err(BackendError::Unavailable("see run_perf_proxy".into()))
    }
}
