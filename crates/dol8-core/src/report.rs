//! Report rendering: terminal (same vocabulary as report.py), JSON, CSV.

use crate::backend::Measurement;
use serde_json::json;

pub fn terminal(meas: &Measurement, target: &str, tier_confidence: &str, cov_pct: f64) -> String {
    let bar = |w: f64| {
        let n = ((w / meas.peak_watts.max(1e-9)) * 30.0).round() as usize;
        format!("[{}{}]", "#".repeat(n), ".".repeat(30usize.saturating_sub(n)))
    };
    format!(
        "DoL8 high-resolution estimates\n\
         target: {target}\n\
         tier confidence: {tier_confidence}\n\
         duration: {:.3}s | energy: {:.3}J ({:.8}kWh)\n\
         avg: {:.3}W {}\n\
         peak: {:.3}W {}\n\
         run CoV: {:.2}%  ({})\n",
        meas.elapsed_s,
        meas.total_joules,
        meas.total_joules / 3_600_000.0,
        meas.average_watts,
        bar(meas.average_watts),
        meas.peak_watts,
        bar(meas.peak_watts),
        cov_pct,
        if cov_pct < 5.0 {
            "HIGH CONFIDENCE"
        } else {
            "noisy — increase --runs or quiet the machine"
        },
    )
}

/// JSON schema compatible with v0.4's to_json() keys.
pub fn json(meas: &Measurement, target: &str, tier: &serde_json::Value) -> serde_json::Value {
    json!({
        "tool": "8DoTs",
        "schema_version": 3,
        "target": target,
        "duration_seconds": meas.elapsed_s,
        "energy_joules": meas.total_joules,
        "avg_watts": meas.average_watts,
        "peak_watts": meas.peak_watts,
        "per_domain": meas.per_domain_joules,
        "measurement": {
            "tier": tier["tier"],
            "source": tier["source"],
            "confidence": tier["confidence"],
        }
    })
}

/// Timeline CSV identical in spirit to to_csv_timeline().
pub fn csv_timeline(samples: &[(f64, f64, f64)]) -> String {
    // (t, watts, temp_c)
    let mut s = String::from("t_seconds,watts,temp_c\n");
    for (t, w, c) in samples {
        s.push_str(&format!("{t:.3},{w:.3},{c:.1}\n"));
    }
    s
}
