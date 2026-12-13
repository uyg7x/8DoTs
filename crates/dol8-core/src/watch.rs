//! `dol8 watch` — machine energy + CPU-time app share. Port of watch.py.
//! Machine energy comes from the Meter (any tier). When `--attach PID` is
//! given, the process's CPU-time share prorates the machine energy and the
//! result is always labeled ESTIMATED.

use crate::backend::Backend;
use crate::detect;
use std::time::Duration;

pub struct WatchSample {
    pub machine_watts: f64,
    pub machine_joules: f64,
    pub app_share: Option<f64>,
    pub app_joules_estimated: Option<f64>,
    pub temp_c: Option<f32>,
}

/// Read the machine's aggregate CPU utilization delta (Linux only; other
/// OSes use their estimate backend's internal state and return None here).
#[cfg(target_os = "linux")]
fn machine_cpu_times() -> Option<(u64, u64)> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    let first = stat.lines().next()?;
    let f: Vec<u64> = first
        .split_whitespace()
        .skip(1)
        .filter_map(|t| t.parse().ok())
        .collect();
    if f.len() < 5 {
        return None;
    }
    let idle = f[3] + f.get(4).copied().unwrap_or(0);
    Some((idle, f.iter().sum()))
}

#[cfg(not(target_os = "linux"))]
fn machine_cpu_times() -> Option<(u64, u64)> {
    None
}

/// Cumulative CPU time (user+system, ticks) of a process. Linux only in v0.5.
#[cfg(target_os = "linux")]
fn process_cpu_ticks(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // Fields after the comm field (which may contain spaces inside parens).
    let rest = stat.rsplit(')').next()?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    // After rsplit(')'), fields[0] is the state char; utime=11, stime=12
    // in 1-based proc(5) numbering (14, 15) => index 13, 14 here.
    let utime: u64 = fields.get(12)?.parse().ok()?;
    let stime: u64 = fields.get(13)?.parse().ok()?;
    Some(utime + stime)
}

#[cfg(not(target_os = "linux"))]
fn process_cpu_ticks(_pid: u32) -> Option<u64> {
    None
}

/// Take ONE watch sample over `window`: measure machine energy for that
/// long and, if `attach` is set, prorate by CPU-time share.
pub fn sample_once(
    factory: &dyn Fn() -> Backend,
    window: Duration,
    attach: Option<u32>,
) -> Result<WatchSample, String> {
    let pid_before = attach.and_then(process_cpu_ticks);
    let mach_before = machine_cpu_times();

    let meas = crate::meter::measure_for(factory(), || std::thread::sleep(window))
        .map_err(|e| e.to_string())?;

    let pid_after = attach.and_then(process_cpu_ticks);
    let mach_after = machine_cpu_times();

    let app_share = match (pid_before, pid_after, mach_before, mach_after) {
        (Some(p0), Some(p1), Some((i0, t0)), Some((i1, t1))) => {
            let d_pid = p1.saturating_sub(p0) as f64;
            let d_idle = i1.saturating_sub(i0) as f64;
            let d_total = t1.saturating_sub(t0) as f64;
            let d_busy = (d_total - d_idle).max(1.0);
            Some((d_pid / d_busy).clamp(0.0, 1.0))
        }
        _ => None,
    };

    let app_joules = app_share.map(|s| meas.total_joules * s);

    Ok(WatchSample {
        machine_watts: meas.average_watts,
        machine_joules: meas.total_joules,
        app_share,
        app_joules_estimated: app_joules,
        temp_c: crate::thermal::cpu_temp_c(),
    })
}

/// Print one sample line, same vocabulary as watch.py.
pub fn format_sample(s: &WatchSample) -> String {
    let mut line = format!("machine: {:7.3} W", s.machine_watts);
    if let (Some(share), Some(app_j)) = (s.app_share, s.app_joules_estimated) {
        line.push_str(&format!(
            " | attached app share: {:5.1}% -> ESTIMATED {:7.3} J",
            share * 100.0,
            app_j
        ));
    }
    if let Some(t) = s.temp_c {
        line.push_str(&format!(" | temp: {t:.1}C"));
    }
    line
}

/// Detect info helper for the CLI's tier banner.
pub fn tier_banner() -> (char, String, &'static str) {
    let info = detect::machine_info();
    let (_, tier) = detect::best_backend(&info);
    (tier.tier, tier.name.clone(), tier.confidence)
}
