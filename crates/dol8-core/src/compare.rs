//! Folder A/B engine. Port of rust_core/src/compare.rs with three changes:
//!   1. measurement goes through the Backend/Meter (works on all OSes/tiers)
//!   2. tier is chosen by detect::best_backend(), overridable for CI
//!   3. JSON schema v3 is preserved byte-for-byte (same keys as compareJ.py)

use crate::backend::BackendError;
use crate::detect::{self, MachineInfo};
use crate::meter;
use crate::stats;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct FolderComparison {
    pub old_samples: Vec<f64>,
    pub new_samples: Vec<f64>,
    pub tier: char,
    /// ("old"|"new", diagnosis) when a side died on a missing dependency.
    /// A missing library is a definite answer — the side is marked invalid,
    /// never folded into an energy "inconclusive".
    pub invalid: Option<(&'static str, crate::deps::Diagnostic)>,
}

/// Measure one run of `entry` inside `folder`. A FRESH backend is probed per
/// run (sampled backends own threads + state; reusing them double-counts).
fn measure_once(
    info: &MachineInfo,
    folder: &Path,
    entry: &str,
    timeout: Duration,
) -> Result<f64, BackendError> {
    let script = folder.join(entry);
    let (backend, _tier) = detect::best_backend(info);

    // The perf proxy is a per-run counter wrapper, not a Meter source.
    if backend.name() == "perf" {
        #[cfg(all(target_os = "linux", feature = "perf"))]
        {
            return crate::backend::perf::run_perf_proxy(
                &script,
                folder,
                timeout.as_secs(),
            );
        }
        #[cfg(not(all(target_os = "linux", feature = "perf")))]
        {
            let _ = &script;
            return Err(BackendError::Unavailable(
                "perf backend selected but the perf feature is not compiled in".into(),
            ));
        }
    }

    let py = std::env::var("PYTHON").unwrap_or_else(|_| {
        if cfg!(windows) { "python".into() } else { "python3".into() }
    });
    let cmd = vec![py, script.to_string_lossy().into_owned()];
    let (outcome, m, stderr) = meter::measure_target_captured_interval(
        &|| detect::best_backend(info).0,
        &cmd,
        Some(folder),
        timeout,
        Duration::from_millis(20), // fast ticks: sampled backends resolve short entries
    )
    .map_err(BackendError::Io)?;
    if outcome.status != 0 {
        // Dependency Error Advisor: a missing library is a definite answer.
        let diags = crate::deps::diagnose_stderr(&stderr.join("\n"));
        if let Some(d) = diags.into_iter().next() {
            return Err(BackendError::Dependency(d));
        }
        return Err(BackendError::Unavailable(format!(
            "script exited {}",
            outcome.status
        )));
    }
    Ok(m.total_joules)
}

pub fn compare_folders(
    old_dir: &str,
    new_dir: &str,
    entry: &str,
    runs: u32,
    info: &MachineInfo,
    tier: char,
    timeout: Duration,
) -> Result<FolderComparison, BackendError> {
    let old_path: PathBuf = Path::new(old_dir)
        .canonicalize()
        .map_err(|e| BackendError::Parse(format!("invalid old path: {e}")))?;
    let new_path: PathBuf = Path::new(new_dir)
        .canonicalize()
        .map_err(|e| BackendError::Parse(format!("invalid new path: {e}")))?;
    if !old_path.join(entry).exists() || !new_path.join(entry).exists() {
        return Err(BackendError::Parse(
            "entry file missing in one or both folders".into(),
        ));
    }

    println!("\n=== dol8 COMPARISON ENGINE (Tier {tier}) ===");
    println!("Old: {}", old_path.display());
    println!("New: {}", new_path.display());
    println!("Runs: {runs} per side | timeout: {}s/child", timeout.as_secs());

    let mut invalid: Option<(&'static str, crate::deps::Diagnostic)> = None;
    let (old_samples, old_error) = measure_side(info, &old_path, entry, runs, timeout)?;
    if let Some(d) = old_error {
        invalid = Some(("old", d));
    }
    println!("\n[COOLDOWN] 5s thermal normalization...");
    std::thread::sleep(Duration::from_secs(5));
    if invalid.is_none() {
        let (new_samples, new_error) = measure_side(info, &new_path, entry, runs, timeout)?;
        if let Some(d) = new_error {
            invalid = Some(("new", d));
        }
        Ok(FolderComparison { old_samples, new_samples, tier, invalid })
    } else {
        // A side with a missing dependency is a definite answer: skip the
        // other side's measured runs entirely (nothing to compare against).
        Ok(FolderComparison {
            old_samples,
            new_samples: vec![],
            tier,
            invalid,
        })
    }
}

/// Returns (samples, dependency_diagnostic). A non-dependency error aborts
/// the comparison; a dependency error is recorded and the side stops early.
fn measure_side(
    info: &MachineInfo,
    folder: &Path,
    entry: &str,
    runs: u32,
    timeout: Duration,
) -> Result<(Vec<f64>, Option<crate::deps::Diagnostic>), BackendError> {
    let mut samples = Vec::with_capacity(runs as usize);
    for i in 0..runs {
        print!("  -> Run {}/{} ... ", i + 1, runs);
        match measure_once(info, folder, entry, timeout) {
            Ok(v) => {
                println!("{v:.4}");
                samples.push(v);
            }
            Err(BackendError::Dependency(d)) => {
                println!("MISSING DEPENDENCY {}", d.missing);
                return Ok((samples, Some(d)));
            }
            Err(e) => {
                println!("ERROR {e}");
                return Err(e);
            }
        }
    }
    Ok((samples, None))
}

/// Full verdict report — same JSON schema v3 keys as compareJ.py emits today.
pub fn verdict_json(
    cmp: &FolderComparison,
    threshold_pct: f64,
    min_confidence: &str,
    tier_confidence: &str,
) -> serde_json::Value {
    let old = stats::compute_stats(&cmp.old_samples);
    let new = stats::compute_stats(&cmp.new_samples);
    let side = |s: &stats::SampleStats, energy: Option<f64>| {
        serde_json::json!({
            "samples": s.samples,
            "mean": s.mean,
            "stddev": s.stddev,
            "cov_pct": s.cov * 100.0,
            "n": s.n,
            "dropped_outliers": s.dropped,
            "energy_joules": energy, // null unless Tier A actually ran — same honesty rule
        })
    };
    let mut old_json = side(&old, (cmp.tier == 'A').then_some(old.mean));
    let mut new_json = side(&new, (cmp.tier == 'A').then_some(new.mean));

    // A missing dependency is a definite answer, not an energy inconclusive:
    // mark the side invalid with the fix, refuse the verdict, stay honest.
    let v = if let Some((failed_side, d)) = &cmp.invalid {
        let obj = if *failed_side == "old" { &mut old_json } else { &mut new_json };
        obj["invalid"] = serde_json::json!("missing_dependency");
        obj["diagnostics"] = serde_json::json!([d.to_json(0.0)]);
        stats::RegressionVerdict {
            delta: 0.0,
            delta_pct: 0.0,
            combined_stddev: 0.0,
            is_inconclusive: false,
            confidence: "EXACT".into(),
            gate_action: "refuse".into(),
            reason: format!(
                "missing dependency on {failed_side} side: {}{} — fix the dependency and re-run",
                d.missing,
                if d.suggested_fix.is_empty() {
                    String::new()
                } else {
                    format!(" -> fix: {}", d.suggested_fix)
                }
            ),
        }
    } else {
        stats::regression_verdict(&old, &new, threshold_pct, min_confidence, tier_confidence)
    };
    let gate_action = if v.gate_action == "fail" {
        "fail"
    } else if v.is_inconclusive {
        "pass"
    } else {
        &v.gate_action
    };
    let mut out = serde_json::json!({
        "schema_version": 3,
        "tool": "8DoTs",
        "version": env!("CARGO_PKG_VERSION"),
        "tier": cmp.tier.to_string(),
        "os": std::env::consts::OS,
        "commit_sha": std::env::var("GITHUB_SHA").unwrap_or_default(),
        "timestamp": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        "old": old_json,
        "new": new_json,
        "verdict": {
            "delta": v.delta,
            "delta_pct": v.delta_pct,
            "combined_stddev": v.combined_stddev,
            "inconclusive": v.is_inconclusive,
            "confidence": v.confidence,
            "gate_action": gate_action,
            "reason": v.reason,
        },
        "inconclusive": v.is_inconclusive,
        "confidence": v.confidence,
        "gate_action": gate_action,
        "reason": v.reason,
    });
    if cmp.invalid.is_some() {
        out["invalid"] = serde_json::json!("missing_dependency");
    }
    out
}
