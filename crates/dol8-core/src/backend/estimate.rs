//! Tier D fallback for VMs, WSL, and cloud instances: no hardware counters
//! exist, so we estimate P = util × TDP, integrated over time.
//! TDP comes from the RAPL power limit when readable, else a small CPU
//! model table, else 65 W — and the report must say which one was used.
//!
//! Also hosts the Tier E wall-time backend (time only, zero joules claimed).

use super::{BackendError, Confidence, SampledBackend};
use std::collections::BTreeMap;
use std::sync::Mutex;

pub struct UtilTdpBackend {
    pub tdp_w: f64,
    pub tdp_source: &'static str, // "rapl-power-limit" | "model-table" | "default-65w"
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    prev: Mutex<CpuSnapshot>,
}

#[derive(Default, Clone, Copy)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
struct CpuSnapshot {
    idle: u64,
    total: u64,
}

pub fn probe(tdp_hint: Option<(f64, &'static str)>) -> UtilTdpBackend {
    let (tdp_w, tdp_source) = tdp_hint.unwrap_or((65.0, "default-65w"));
    UtilTdpBackend {
        tdp_w,
        tdp_source,
        prev: Mutex::new(CpuSnapshot::default()),
    }
}

/// Linux/WSL: aggregate CPU line of /proc/stat.
#[cfg(target_os = "linux")]
fn read_cpu_times() -> Result<CpuSnapshot, BackendError> {
    let stat = std::fs::read_to_string("/proc/stat")?;
    let first = stat
        .lines()
        .next()
        .ok_or_else(|| BackendError::Parse("empty /proc/stat".into()))?;
    let f: Vec<u64> = first
        .split_whitespace()
        .skip(1)
        .filter_map(|t| t.parse().ok())
        .collect();
    if f.len() < 5 {
        return Err(BackendError::Parse("short /proc/stat cpu line".into()));
    }
    let idle = f[3] + f.get(4).copied().unwrap_or(0); // idle + iowait
    let total: u64 = f.iter().sum();
    Ok(CpuSnapshot { idle, total })
}

/// TDP from the RAPL long-term power limit when exposed (bare metal), else
/// from a small model table keyed on /proc/cpuinfo "model name".
#[cfg(target_os = "linux")]
pub fn linux_tdp_hint() -> Option<(f64, &'static str)> {
    if let Ok(lim) = std::fs::read_to_string(
        "/sys/class/powercap/intel-rapl:0/constraint_0_power_limit_uw",
    ) {
        if let Ok(uw) = lim.trim().parse::<f64>() {
            if uw > 0.0 {
                return Some((uw / 1_000_000.0, "rapl-power-limit"));
            }
        }
    }
    if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
        for line in cpuinfo.lines() {
            let Some(name) = line.strip_prefix("model name") else {
                continue;
            };
            let name = name.to_lowercase();
            let t = if name.contains("i9-13") || name.contains("i9-14") {
                125.0
            } else if name.contains("i7-13") || name.contains("i7-14") {
                65.0
            } else if name.contains("ryzen 9") {
                105.0
            } else if name.contains("ryzen 7") {
                65.0
            } else {
                continue;
            };
            return Some((t, "model-table"));
        }
    }
    None
}

impl SampledBackend for UtilTdpBackend {
    fn name(&self) -> &'static str {
        "util-x-tdp"
    }
    fn confidence(&self) -> Confidence {
        Confidence::Medium
    }

    fn start_sampling(&mut self) -> Result<(), BackendError> {
        // Prime the delta baseline.
        #[cfg(target_os = "linux")]
        {
            *self
                .prev
                .lock()
                .map_err(|_| BackendError::Parse("lock".into()))? = read_cpu_times()?;
        }
        Ok(())
    }

    fn current_power_mw(&self) -> Result<BTreeMap<String, f64>, BackendError> {
        #[cfg(target_os = "linux")]
        {
            let cur = read_cpu_times()?;
            let mut prev = self
                .prev
                .lock()
                .map_err(|_| BackendError::Parse("lock".into()))?;
            let d_total = cur.total.saturating_sub(prev.total);
            let d_idle = cur.idle.saturating_sub(prev.idle);
            *prev = cur;
            if d_total == 0 {
                return Ok(BTreeMap::from([("package".into(), 0.0)]));
            }
            let util = (1.0 - d_idle as f64 / d_total as f64).clamp(0.0, 1.0);
            return Ok(BTreeMap::from([("package".into(), util * self.tdp_w * 1000.0)]));
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = self.tdp_w;
            Err(BackendError::Unavailable(
                "util×TDP native sampling is Linux-only; use the NT backend on Windows, Tier E elsewhere"
                    .into(),
            ))
        }
    }

    fn stop_sampling(&mut self) -> Result<(), BackendError> {
        Ok(())
    }
}

// ------------------------------------------------------------ Tier E: wall

/// Tier E: wall time only. Reports zero power — the Meter's elapsed time is
/// the only honest number, and reports must never dress it up as energy.
pub struct WallTimeBackend;

impl SampledBackend for WallTimeBackend {
    fn name(&self) -> &'static str {
        "wall-time"
    }
    fn confidence(&self) -> Confidence {
        Confidence::Low
    }
    fn start_sampling(&mut self) -> Result<(), BackendError> {
        Ok(())
    }
    fn current_power_mw(&self) -> Result<BTreeMap<String, f64>, BackendError> {
        Ok(BTreeMap::new())
    }
    fn stop_sampling(&mut self) -> Result<(), BackendError> {
        Ok(())
    }
}

/// True when running under WSL (no RAPL even if /sys/class/powercap exists).
#[cfg(target_os = "linux")]
pub fn is_wsl() -> bool {
    if std::env::var_os("WSL_DISTRO_NAME").is_some() {
        return true;
    }
    std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| {
            let s = s.to_lowercase();
            s.contains("microsoft") || s.contains("wsl")
        })
        .unwrap_or(false)
}

#[cfg(not(target_os = "linux"))]
pub fn is_wsl() -> bool {
    false
}
