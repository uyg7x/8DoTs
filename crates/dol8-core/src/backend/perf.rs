
use super::{BackendError, Confidence, CounterBackend};
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static PERF_OUTPUT_COUNTER: AtomicU64 = AtomicU64::new(0);

fn perf_output_path() -> std::path::PathBuf {
    let sequence = PERF_OUTPUT_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        ".dol8_perf_{}_{}.out",
        std::process::id(),
        sequence
    ))
}

pub struct PerfProxyBackend;

pub fn probe() -> Result<PerfProxyBackend, BackendError> {
    if Command::new("perf").arg("--version").output().is_err() {
        return Err(BackendError::Unavailable("perf binary not found".into()));
    }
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
    let _ = timeout;
    let out = perf_output_path();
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

#[cfg(test)]
mod tests {
    use super::perf_output_path;

    #[test]
    fn perf_output_paths_are_unique() {
        let first = perf_output_path();
        let second = perf_output_path();

        assert_ne!(first, second);
        assert!(first
            .file_name()
            .unwrap()
            .to_string_lossy()
            .contains(&std::process::id().to_string()));
    }
}
