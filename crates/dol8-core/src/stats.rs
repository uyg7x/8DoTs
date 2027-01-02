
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
    pub gate_action: String,
    pub reason: String,
    /// Standardized effect size (Cohen's d) of the mean shift.
    pub effect_size: f64,
    /// Approximate 95% confidence interval for the raw delta (new - old).
    pub delta_ci95_low: f64,
    pub delta_ci95_high: f64,
}

/// True once at least `min_runs` samples exist and their CoV is at or below
/// `target_cov` (a fraction, e.g. 0.05 for 5%). All-zero samples never meet
/// the target because they cannot produce a valid verdict.
pub fn cov_target_met(samples: &[f64], min_runs: usize, target_cov: f64) -> bool {
    if samples.len() < min_runs.max(2) || target_cov <= 0.0 {
        return false;
    }
    let s = compute_stats(samples);
    s.mean.abs() > 1e-12 && s.cov.is_finite() && s.cov <= target_cov
}

fn effect_and_interval(old: &SampleStats, new: &SampleStats, delta: f64) -> (f64, f64, f64) {
    let pooled_var = if old.n + new.n > 2 {
        (((old.n.saturating_sub(1)) as f64) * old.stddev.powi(2)
            + ((new.n.saturating_sub(1)) as f64) * new.stddev.powi(2))
            / (old.n + new.n - 2) as f64
    } else {
        0.0
    };
    let pooled_sd = pooled_var.sqrt();
    let effect_size = if pooled_sd > 1e-12 { delta / pooled_sd } else { 0.0 };
    // Standard error of the difference between two independent means. The
    // gate's 2*sigma noise band stays unchanged for backwards compatibility;
    // this interval is reported alongside it as effect-size context.
    let se = (old.stddev.powi(2) / old.n as f64 + new.stddev.powi(2) / new.n as f64).sqrt();
    let half = 1.96 * se;
    (effect_size, delta - half, delta + half)
}

pub fn regression_verdict(
    old: &SampleStats,
    new: &SampleStats,
    threshold_pct: f64,
    min_confidence: &str,
    tier_confidence: &str,
) -> RegressionVerdict {
    let delta = new.mean - old.mean;
    let delta_pct = delta / old.mean * 100.0;
    let combined_stddev = old.stddev.hypot(new.stddev);
    if !threshold_pct.is_finite() || threshold_pct < 0.0
        || !delta_pct.is_finite() || !combined_stddev.is_finite()
        || [old, new].iter().any(|s| s.n < 2 || s.mean <= 1e-12
            || !s.mean.is_finite() || s.stddev < 0.0 || !s.cov.is_finite() || s.cov < 0.0)
    {
        return RegressionVerdict {
            delta: 0.0, delta_pct: 0.0, combined_stddev: 0.0,
            is_inconclusive: true, confidence: "LOW".into(), gate_action: "refuse".into(),
            reason: "invalid threshold, insufficient samples or unresolved energy".into(),
            effect_size: 0.0, delta_ci95_low: 0.0, delta_ci95_high: 0.0,
        };
    }
    let is_inconclusive = delta.abs() < 2.0 * combined_stddev;
    let confidence = classify_confidence(old.cov.max(new.cov), tier_confidence).to_string();
    let (effect_size, delta_ci95_low, delta_ci95_high) = effect_and_interval(old, new, delta);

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
            effect_size,
            delta_ci95_low,
            delta_ci95_high,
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
            effect_size,
            delta_ci95_low,
            delta_ci95_high,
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
            effect_size,
            delta_ci95_low,
            delta_ci95_high,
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
        effect_size,
        delta_ci95_low,
        delta_ci95_high,
    }
}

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

pub struct Baseline {
    pub seconds: f64,
    pub energy_joules: f64,
    pub idle_watts: f64,
}

pub fn subtract_baseline(gross_j: f64, duration_s: f64, idle_watts: f64) -> (f64, f64, f64) {
    let removed = idle_watts * duration_s;
    ((gross_j - removed).max(0.0), gross_j, removed)
}
