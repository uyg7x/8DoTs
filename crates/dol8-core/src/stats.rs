//! Statistical layer: 3*IQR outlier rejection, CoV confidence, 2-sigma
//! inconclusive band, gate policy. Faithful port of dol8/stats.py.
//! Contract preserved: high CoV and inconclusive verdicts are reported
//! openly, never smoothed over; LOW_PROXY results can only advise.

pub const COV_HIGH_MAX: f64 = 0.02;
pub const COV_MEDIUM_MAX: f64 = 0.10;

#[derive(Debug, Clone, serde::Serialize)]
pub struct SampleStats {
    pub mean: f64,
    pub stddev: f64,
    pub cov: f64,
    pub n: usize,
    pub samples: Vec<f64>,
    pub dropped: Vec<f64>,
}

fn quartiles(sorted: &[f64]) -> (f64, f64) {
    let n = sorted.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    if n == 1 {
        return (sorted[0], sorted[0]);
    }
    let pct = |p: f64| {
        let pos = p * (n - 1) as f64;
        let lo = pos.floor() as usize;
        let hi = pos.ceil() as usize;
        if lo == hi {
            sorted[lo]
        } else {
            let frac = pos - lo as f64;
            sorted[lo] * (1.0 - frac) + sorted[hi] * frac
        }
    };
    (pct(0.25), pct(0.75))
}

pub fn compute_stats(samples: &[f64]) -> SampleStats {
    if samples.is_empty() {
        return SampleStats {
            mean: 0.0,
            stddev: 0.0,
            cov: 0.0,
            n: 0,
            samples: vec![],
            dropped: vec![],
        };
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let (q1, q3) = quartiles(&sorted);
    let iqr = q3 - q1;
    let (lower, upper) = (q1 - 3.0 * iqr, q3 + 3.0 * iqr);
    let mut kept = vec![];
    let mut dropped = vec![];
    for &x in samples {
        if x < lower || x > upper {
            dropped.push(x)
        } else {
            kept.push(x)
        }
    }
    if kept.is_empty() {
        kept = samples.to_vec();
        dropped.clear();
    }

    let n = kept.len();
    let mean: f64 = kept.iter().sum::<f64>() / n as f64;
    let variance = if n > 1 {
        kept.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64
    } else {
        0.0
    };
    let stddev = variance.sqrt();
    let cov = if mean.abs() > 1e-12 {
        stddev / mean.abs()
    } else {
        0.0
    };
    SampleStats {
        mean,
        stddev,
        cov,
        n,
        samples: kept,
        dropped,
    }
}

fn confidence_rank(c: &str) -> i32 {
    match c {
        "LOW" | "LOW_PROXY" => 0,
        "MEDIUM" | "MEDIUM_PROXY" => 1,
        "HIGH" | "HIGH_PROXY" => 2,
        "EXACT" => 3,
        _ => 0,
    }
}
fn rank_to_confidence(r: i32) -> &'static str {
    match r {
        3 => "EXACT",
        2 => "HIGH",
        1 => "MEDIUM",
        _ => "LOW",
    }
}

pub fn classify_confidence(cov: f64, tier_confidence: &str) -> &'static str {
    let measured = if cov <= COV_HIGH_MAX {
        "HIGH"
    } else if cov <= COV_MEDIUM_MAX {
        "MEDIUM"
    } else {
        "LOW"
    };
    if tier_confidence == "EXACT" && measured == "HIGH" {
        return "EXACT";
    }
    let r = confidence_rank(tier_confidence).min(confidence_rank(measured));
    rank_to_confidence(r)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct RegressionVerdict {
    pub delta: f64,
    pub delta_pct: f64,
    pub combined_stddev: f64,
    pub is_inconclusive: bool,
    pub confidence: String,
    pub gate_action: String, // "pass" | "fail" | "advisory" | "refuse"
    pub reason: String,
}

pub fn regression_verdict(
    old: &SampleStats,
    new: &SampleStats,
    threshold_pct: f64,
    min_confidence: &str,
    tier_confidence: &str,
) -> RegressionVerdict {
    // Fail-closed: no valid measurement -> refuse, never pass.
    if old.n < 2
        || new.n < 2
        || (old.mean.abs() < 1e-12 && old.stddev == 0.0)
        || (new.mean.abs() < 1e-12 && new.stddev == 0.0)
    {
        return RegressionVerdict {
            delta: 0.0,
            delta_pct: 0.0,
            combined_stddev: 0.0,
            is_inconclusive: true,
            confidence: "LOW".into(),
            gate_action: "refuse".into(),
            reason:
                "no valid measurement (empty, single-sample, or all-zero samples); refusing verdict"
                    .into(),
        };
    }
    let delta = new.mean - old.mean;
    let delta_pct = if old.mean.abs() > 1e-12 {
        delta / old.mean.abs() * 100.0
    } else {
        0.0
    };
    let combined_stddev = (old.stddev.powi(2) + new.stddev.powi(2)).sqrt();
    let is_inconclusive = delta.abs() < 2.0 * combined_stddev;
    let confidence = classify_confidence(old.cov.max(new.cov), tier_confidence).to_string();

    if confidence_rank(&confidence) < confidence_rank(min_confidence) {
        return RegressionVerdict {
            delta,
            delta_pct,
            combined_stddev,
            is_inconclusive,
            confidence: confidence.clone(),
            gate_action: "advisory".into(),
            reason: format!(
                "confidence {confidence} below --min-confidence {min_confidence}; advisory only, CI not blocked"
            ),
        };
    }
    if is_inconclusive {
        return RegressionVerdict {
            delta,
            delta_pct,
            combined_stddev,
            is_inconclusive: true,
            confidence: confidence.clone(),
            gate_action: "pass".into(),
            reason: format!(
                "delta {delta:+.4} inside 2*sigma noise band (combined_stddev={combined_stddev:.4}); cannot claim regression"
            ),
        };
    }
    if delta_pct > threshold_pct {
        return RegressionVerdict {
            delta,
            delta_pct,
            combined_stddev,
            is_inconclusive: false,
            confidence,
            gate_action: "fail".into(),
            reason: format!(
                "regression {delta_pct:+.2}% exceeds threshold {threshold_pct:.2}%"
            ),
        };
    }
    RegressionVerdict {
        delta,
        delta_pct,
        combined_stddev,
        is_inconclusive: false,
        confidence,
        gate_action: "pass".into(),
        reason: format!(
            "regression {delta_pct:+.2}% within threshold {threshold_pct:.2}%"
        ),
    }
}

/// Legacy v0.1 shape used by `dol8 compare` terminal output.
pub struct Verdict {
    pub delta_j: f64,
    pub delta_pct: f64,
    pub label: String,
}

pub fn ab_compare(
    old: &SampleStats,
    new: &SampleStats,
    threshold_pct: f64,
    min_confidence: &str,
    tier_confidence: &str,
) -> Verdict {
    let v = regression_verdict(old, new, threshold_pct, min_confidence, tier_confidence);
    let label = match (
        v.gate_action.as_str(),
        v.is_inconclusive,
        v.delta > 0.0,
    ) {
        ("refuse", _, _) => "REFUSED (no valid measurement)",
        (_, true, _) => "INCONCLUSIVE (inside noise band)",
        ("advisory", _, _) => "ADVISORY (confidence below floor)",
        ("fail", _, true) => "SIGNIFICANT REGRESSION",
        (_, _, true) => "REGRESSION WITHIN THRESHOLD",
        _ => "IMPROVEMENT",
    }
    .to_string();
    Verdict {
        delta_j: v.delta,
        delta_pct: v.delta_pct,
        label,
    }
}

/// Idle-power baseline: a RATE, not a fixed amount (see stats.py docstring).
pub struct Baseline {
    pub seconds: f64,
    pub energy_joules: f64,
    pub idle_watts: f64,
}

pub fn subtract_baseline(gross_j: f64, duration_s: f64, idle_watts: f64) -> (f64, f64, f64) {
    let removed = idle_watts * duration_s;
    ((gross_j - removed).max(0.0), gross_j, removed) // (net, gross, removed)
}
