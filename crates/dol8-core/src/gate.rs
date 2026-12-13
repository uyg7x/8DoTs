//! Gate baselines: save/evaluate, plus boot-energy.
//! Port of dol8/gate.py. Baselines carry their tier + source so a cross-tier
//! comparison can be refused (exit 3) instead of silently comparing apples
//! to oranges.

use crate::stats;
use serde_json::json;
use std::path::Path;

/// Baseline record saved by `dol8 gate save`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GateBaseline {
    pub mean_j: f64,
    pub stdev_j: f64,
    pub runs: u32,
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub threshold_pct: Option<f64>,
    #[serde(default)]
    pub saved_at: Option<String>,
}

pub fn save_baseline(result: &serde_json::Value, out: &Path) -> Result<GateBaseline, String> {
    // Accept either a run result (mean over samples) or a compare verdict.
    let (mean, stdev, runs) = if let Some(s) = result.get("samples").and_then(|s| s.as_array()) {
        let vals: Vec<f64> = s.iter().filter_map(|v| v.as_f64()).collect();
        let st = stats::compute_stats(&vals);
        (st.mean, st.stddev, st.n.max(1) as u32)
    } else if let Some(m) = result.get("energy_joules").and_then(|v| v.as_f64()) {
        (m, 0.0, 1)
    } else if let Some(m) = result
        .get("verdict")
        .and_then(|v| v.get("delta"))
        .and_then(|v| v.as_f64())
    {
        (m, 0.0, 1)
    } else {
        return Err("result JSON has no samples or energy_joules to gate on".into());
    };

    let baseline = GateBaseline {
        mean_j: mean,
        stdev_j: stdev,
        runs,
        tier: result
            .get("measurement")
            .and_then(|m| m.get("tier"))
            .and_then(|t| t.as_str())
            .map(String::from),
        source: result
            .get("measurement")
            .and_then(|m| m.get("source"))
            .and_then(|t| t.as_str())
            .map(String::from),
        threshold_pct: None,
        saved_at: Some(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
    };

    let text = serde_json::to_string_pretty(&baseline)
        .map_err(|e| format!("baseline serialize: {e}"))?;
    std::fs::write(out, text).map_err(|e| format!("write {}: {e}", out.display()))?;
    Ok(baseline)
}

pub fn load_baseline(path: &Path) -> Result<GateBaseline, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("read {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("parse {}: {e}", path.display()))
}

/// Evaluate a fresh run against a saved baseline.
/// Fail-closed: refuse on missing/invalid data, never pass by default.
pub fn evaluate(
    baseline: &GateBaseline,
    current: &stats::SampleStats,
    threshold_pct: f64,
    min_confidence: &str,
    tier_confidence: &str,
) -> stats::RegressionVerdict {
    let base_stats = stats::SampleStats {
        mean: baseline.mean_j,
        stddev: baseline.stdev_j,
        cov: if baseline.mean_j.abs() > 1e-12 {
            baseline.stdev_j / baseline.mean_j.abs()
        } else {
            0.0
        },
        n: baseline.runs as usize,
        samples: vec![],
        dropped: vec![],
    };
    stats::regression_verdict(&base_stats, current, threshold_pct, min_confidence, tier_confidence)
}

/// Cross-tier refusal: the baseline's tier/source must match this machine's.
/// Returns Err(reason) when the comparison must be refused (exit 3).
pub fn check_tier_compatible(baseline: &GateBaseline, tier: &crate::detect::TierInfo) -> Result<(), String> {
    if let Some(base_tier) = &baseline.tier {
        if base_tier != &tier.tier.to_string() {
            return Err(format!(
                "CROSS-TIER COMPARISON REFUSED: baseline tier {base_tier} != this machine's tier {}",
                tier.tier
            ));
        }
    }
    if let Some(base_src) = &baseline.source {
        // A counter source (Linux RAPL) can never be compared to a sampled
        // source (macOS powermetrics) even when both are labelled Tier A.
        let counter = base_src.contains("sysfs") || base_src.contains("pcm");
        let this_counter = tier.source.contains("sysfs") || tier.source.contains("pcm");
        if counter != this_counter {
            return Err(format!(
                "CROSS-TIER COMPARISON REFUSED: baseline source '{base_src}' vs this machine's '{}' \
                 (counter vs sampled integration are not interchangeable)",
                tier.source
            ));
        }
    }
    Ok(())
}

// ------------------------------------------------------------ boot-energy

#[derive(Debug, Clone, serde::Serialize)]
pub struct BootEnergy {
    pub uptime_s: f64,
    pub energy_joules: f64,
    pub avg_watts: f64,
    pub source: String,
    pub notes: String,
}

/// Boot energy since machine start. Only honest where a cumulative counter
/// exists. macOS REFUSES: powermetrics has no cumulative counter, and
/// inventing one would violate the tool's core rule.
pub fn boot_energy(info: &crate::detect::MachineInfo) -> Result<BootEnergy, String> {
    match std::env::consts::OS {
        #[cfg(target_os = "linux")]
        "linux" => boot_energy_linux(),
        #[cfg(target_os = "windows")]
        "windows" => boot_energy_windows(info),
        "macos" => Err("boot-energy is not supported on macOS (no cumulative energy counters)".into()),
        _ => Err("boot-energy is not supported on this OS".into()),
    }
}

#[cfg(target_os = "linux")]
fn boot_energy_linux() -> Result<BootEnergy, String> {
    let uptime: f64 = std::fs::read_to_string("/proc/uptime")
        .map_err(|e| format!("read /proc/uptime: {e}"))?
        .split_whitespace()
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or("unparseable /proc/uptime")?;
    let (backend, tier) = crate::detect::best_backend(&crate::detect::machine_info());
    let b = match backend {
        crate::backend::Backend::Counter(b) => b,
        crate::backend::Backend::Sampled(_) => {
            return Err(
                "boot-energy needs a cumulative counter (Tier A); this machine only has a proxy tier"
                    .into(),
            );
        }
    };
    let snap = b.snapshot_uj().map_err(|e| e.to_string())?;
    let total_uj: u64 = snap.values().sum();
    let energy = total_uj as f64 / 1_000_000.0;
    Ok(BootEnergy {
        uptime_s: uptime,
        energy_joules: energy,
        avg_watts: energy / uptime.max(1e-9),
        source: tier.source,
        notes: "cumulative counter snapshot; if the counter wrapped since boot \
                this underestimates — see max_energy_range_uj window"
            .into(),
    })
}

#[cfg(target_os = "windows")]
fn boot_energy_windows(info: &crate::detect::MachineInfo) -> Result<BootEnergy, String> {
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    let uptime_ms = unsafe { GetTickCount64() };
    let uptime = uptime_ms as f64 / 1000.0;
    match crate::backend::windows::probe_pcm() {
        Ok(pcm) => {
            use crate::backend::CounterBackend;
            pcm.activate().map_err(|e| e.to_string())?;
            let snap = pcm.snapshot_uj().map_err(|e| e.to_string())?;
            pcm.deactivate();
            let total_uj: u64 = snap.values().sum();
            let energy = total_uj as f64 / 1_000_000.0;
            Ok(BootEnergy {
                uptime_s: uptime,
                energy_joules: energy,
                avg_watts: energy / uptime.max(1e-9),
                source: "intel-pcm-rapl-msr".into(),
                notes: "PCM cumulative counters since boot; requires the PCM driver".into(),
            })
        }
        Err(_) => Err(format!(
            "boot-energy needs Intel PCM (Tier A); this machine only has the Tier D \
             estimate (TDP {} W) which cannot reconstruct pre-boot energy",
            info.tdp_w.unwrap_or(65.0)
        )),
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn boot_energy_windows(_info: &crate::detect::MachineInfo) -> Result<BootEnergy, String> {
    Err("boot-energy is not supported on this OS".into())
}

/// JSON payload for `dol8 boot-energy --json out.json`.
pub fn boot_energy_json(b: &BootEnergy) -> serde_json::Value {
    json!({
        "tool": "8DoTs",
        "schema_version": 3,
        "uptime_seconds": b.uptime_s,
        "energy_joules": b.energy_joules,
        "avg_watts": b.avg_watts,
        "source": b.source,
        "notes": b.notes,
    })
}
