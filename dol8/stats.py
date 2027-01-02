
from __future__ import annotations

import math
from dataclasses import dataclass
from typing import List, Tuple


# Confidence thresholds on the coefficient of variation (stddev / |mean|).
# Empirical and deliberately conservative; tighten only with calibration data.
COV_HIGH_MAX = 0.02   # <= 2% noise  -> HIGH stability
COV_MEDIUM_MAX = 0.10  # <= 10% noise -> MEDIUM stability; above -> LOW

# Unified rank ladder for confidence labels. Both the PROXY-suffixed
# tier labels and the plain measured-stability labels map onto the same
# ladder so they can be compared directly.
_CONFIDENCE_RANK = {
    "LOW": 0,
    "LOW_PROXY": 0,
    "MEDIUM": 1,
    "MEDIUM_PROXY": 1,
    "HIGH": 2,
    "HIGH_PROXY": 2,
    "EXACT": 3,
}
_RANK_TO_CONFIDENCE = {3: "EXACT", 2: "HIGH", 1: "MEDIUM", 0: "LOW"}


@dataclass
class SampleStats:
    """Per-side statistics after outlier rejection."""

    mean: float
    stddev: float
    cov: float
    n: int
    samples: List[float]
    dropped: List[float]

    def as_dict(self) -> dict:
        return {
            "mean": self.mean,
            "stddev": self.stddev,
            "cov": self.cov,
            "n": self.n,
            "samples": self.samples,
            "dropped_outliers": self.dropped,
        }


def compute_stats(samples: List[float]) -> SampleStats:
    """Compute mean/stddev/CoV with 3*IQR outlier rejection.

    The 3*IQR fence (Q1 - 3*IQR, Q3 + 3*IQR) is more conservative than the
    classic 1.5*IQR Tukey fence, which is important for the small sample
    sizes (N=10-30) we run - we want to drop only runs that are clearly
    wrecked (GC pause, thermal spike), not legitimate variance.

    When IQR==0 (more than half the samples are identical, e.g. nine 10.0
    readings plus one 1000.0) the fence collapses to the identical value
    and any deviation is correctly flagged as an outlier. This is the case
    that broke the previous MAD-based modified-z-score approach, because
    MAD==0 caused it to skip rejection entirely.
    """
    if not samples:
        return SampleStats(0.0, 0.0, 0.0, 0, [], [])

    sorted_samples = sorted(samples)
    q1, q3 = _quartiles(sorted_samples)
    iqr = q3 - q1
    lower = q1 - 3.0 * iqr
    upper = q3 + 3.0 * iqr

    kept: List[float] = []
    dropped: List[float] = []
    for x in samples:
        if x < lower or x > upper:
            dropped.append(x)
        else:
            kept.append(x)

    if not kept:
        # Pathological: every sample flagged as an outlier. Keep them all
        # rather than returning an empty result.
        kept = list(samples)
        dropped = []

    n = len(kept)
    mean = sum(kept) / n
    if n > 1:
        variance = sum((x - mean) ** 2 for x in kept) / (n - 1)
    else:
        variance = 0.0
    stddev = math.sqrt(variance)
    cov = (stddev / abs(mean)) if abs(mean) > 1e-12 else 0.0

    return SampleStats(
        mean=mean, stddev=stddev, cov=cov, n=n, samples=kept, dropped=dropped
    )


def _quartiles(sorted_vals: List[float]) -> Tuple[float, float]:
    """Linear-interpolation Q1 and Q3 (numpy-default method)."""
    n = len(sorted_vals)
    if n == 0:
        return 0.0, 0.0
    if n == 1:
        v = sorted_vals[0]
        return v, v

    def _percentile(p: float) -> float:
        pos = p * (n - 1)
        lo = int(math.floor(pos))
        hi = int(math.ceil(pos))
        if lo == hi:
            return sorted_vals[lo]
        frac = pos - lo
        return sorted_vals[lo] * (1.0 - frac) + sorted_vals[hi] * frac

    return _percentile(0.25), _percentile(0.75)


def classify_confidence(cov: float, tier_confidence: str) -> str:
    """Map a CoV onto a confidence label.

    The tier's intrinsic confidence is a ceiling: a Tier E (LOW_PROXY)
    result can never be promoted above LOW no matter how stable the
    samples are, because the metric itself is a weak proxy for energy.
    The one special case is an EXACT source (RAPL Joules) with a
    HIGH-stability measurement - that reports EXACT, because we measured
    real energy consistently.
    """
    if cov <= COV_HIGH_MAX:
        measured = "HIGH"
    elif cov <= COV_MEDIUM_MAX:
        measured = "MEDIUM"
    else:
        measured = "LOW"

    if tier_confidence == "EXACT" and measured == "HIGH":
        return "EXACT"

    tier_rank = _CONFIDENCE_RANK.get(tier_confidence, 0)
    measured_rank = _CONFIDENCE_RANK[measured]
    return _RANK_TO_CONFIDENCE[min(tier_rank, measured_rank)]


@dataclass
class RegressionVerdict:
    """Final verdict on whether the change is a real regression."""

    delta: float
    delta_pct: float
    combined_stddev: float
    is_inconclusive: bool  # True if delta is inside the 2*sigma noise band
    confidence: str  # LOW / MEDIUM / HIGH / EXACT
    gate_action: str  # "pass" | "fail" | "advisory"
    reason: str
    effect_size: float = 0.0  # Cohen's d, matching Rust RegressionVerdict
    delta_ci95_low: float = 0.0
    delta_ci95_high: float = 0.0

    def as_dict(self) -> dict:
        return {
            "delta": self.delta,
            "delta_pct": self.delta_pct,
            "combined_stddev": self.combined_stddev,
            "is_inconclusive": self.is_inconclusive,
            "confidence": self.confidence,
            "gate_action": self.gate_action,
            "reason": self.reason,
            "effect_size": self.effect_size,
            "delta_ci95": {
                "low": self.delta_ci95_low,
                "high": self.delta_ci95_high,
            },
        }


def _effect_and_interval(
    old: SampleStats, new: SampleStats, delta: float
) -> tuple[float, float, float]:
    """Cohen's d and the nominal 95% CI for the raw delta (mirrors Rust)."""
    if old.n + new.n > 2:
        pooled_var = (
            (max(old.n - 1, 0) * old.stddev ** 2 + max(new.n - 1, 0) * new.stddev ** 2)
            / (old.n + new.n - 2)
        )
    else:
        pooled_var = 0.0
    pooled_sd = math.sqrt(pooled_var)
    effect_size = delta / pooled_sd if pooled_sd > 1e-12 else 0.0
    se = math.sqrt(old.stddev ** 2 / old.n + new.stddev ** 2 / new.n)
    half = 1.96 * se
    return effect_size, delta - half, delta + half


def regression_verdict(
    old: SampleStats,
    new: SampleStats,
    threshold_pct: float,
    min_confidence: str,
    tier_confidence: str,
) -> RegressionVerdict:
    """Decide whether the regression is real and whether to gate on it.

    Two-stage logic:

      1. Statistical reality. If |delta| < 2 * sqrt(std_old^2 + std_new^2)
         the change is inside the combined noise band -> INCONCLUSIVE, and
         we refuse to claim a regression even if the percentage looks big.
      2. Gate policy. If measured confidence is below `min_confidence`,
         the gate is ADVISORY (never fails CI), regardless of threshold.
         This is what prevents a Windows Tier E runner from blocking a PR
         on noise.
    """
    if (
        type(threshold_pct) not in (int, float)
        or not math.isfinite(threshold_pct) or threshold_pct < 0
        or any(type(side.n) is not int or side.n < 2 or side.mean <= 1e-12
               or any(not math.isfinite(x) or x < 0 for x in (side.mean, side.stddev, side.cov))
               for side in (old, new))
    ):
        return RegressionVerdict(
            delta=0.0,
            delta_pct=0.0,
            combined_stddev=0.0,
            is_inconclusive=True,
            confidence="LOW",
            gate_action="refuse",
            reason="no valid measurement (empty, single-sample, or all-zero samples); refusing verdict",
        )

    delta = new.mean - old.mean
    delta_pct = (delta / old.mean * 100.0) if abs(old.mean) > 1e-12 else 0.0

    combined_stddev = math.hypot(old.stddev, new.stddev)
    if not math.isfinite(delta_pct) or not math.isfinite(combined_stddev):
        return RegressionVerdict(0, 0, 0, True, "LOW", "refuse", "numeric overflow")
    is_inconclusive = abs(delta) < 2.0 * combined_stddev

    confidence = classify_confidence(max(old.cov, new.cov), tier_confidence)
    effect_size, ci_low, ci_high = _effect_and_interval(old, new, delta)

    min_rank = _CONFIDENCE_RANK.get(min_confidence, 0)
    conf_rank = _CONFIDENCE_RANK.get(confidence, 0)

    if conf_rank < min_rank:
        return RegressionVerdict(
            delta=delta,
            delta_pct=delta_pct,
            combined_stddev=combined_stddev,
            is_inconclusive=is_inconclusive,
            confidence=confidence,
            gate_action="advisory",
            reason=(
                f"confidence {confidence} below --min-confidence "
                f"{min_confidence}; advisory only, CI not blocked"
            ),
            effect_size=effect_size,
            delta_ci95_low=ci_low,
            delta_ci95_high=ci_high,
        )

    if is_inconclusive:
        return RegressionVerdict(
            delta=delta,
            delta_pct=delta_pct,
            combined_stddev=combined_stddev,
            is_inconclusive=True,
            confidence=confidence,
            gate_action="pass",
            reason=(
                f"delta {delta:+.4g} inside 2*sigma noise band "
                f"(combined_stddev={combined_stddev:.4g}); cannot claim "
                f"regression"
            ),
            effect_size=effect_size,
            delta_ci95_low=ci_low,
            delta_ci95_high=ci_high,
        )

    if delta_pct > threshold_pct:
        return RegressionVerdict(
            delta=delta,
            delta_pct=delta_pct,
            combined_stddev=combined_stddev,
            is_inconclusive=False,
            confidence=confidence,
            gate_action="fail",
            reason=(
                f"regression {delta_pct:+.2f}% exceeds threshold "
                f"{threshold_pct:.2f}%"
            ),
            effect_size=effect_size,
            delta_ci95_low=ci_low,
            delta_ci95_high=ci_high,
        )

    return RegressionVerdict(
        delta=delta,
        delta_pct=delta_pct,
        combined_stddev=combined_stddev,
        is_inconclusive=False,
        confidence=confidence,
        gate_action="pass",
        reason=(
            f"regression {delta_pct:+.2f}% within threshold "
            f"{threshold_pct:.2f}%"
        ),
        effect_size=effect_size,
        delta_ci95_low=ci_low,
        delta_ci95_high=ci_high,
    )


# ======================================================================
# Legacy v0.1 API — adapters over the v0.3 core above.
# Required by cli.py, compare.py, gate.py. Do not reimplement statistics
# here; delegate to compute_stats / regression_verdict.
# ======================================================================
import time as _time
from typing import Any, Mapping, Sequence


@dataclass
class Stats:
    mean_j: float
    stdev_j: float
    coefficient_of_variation: float
    confidence: str
    runs: int


@dataclass
class Verdict:
    delta_j: float
    delta_pct: float
    significant: bool
    label: str
    effect_size: float = 0.0
    delta_ci95_low: float = 0.0
    delta_ci95_high: float = 0.0


def aggregate(runs: Sequence[Mapping[str, Any]]) -> Stats:
    values = [float(r["energy_joules"]) for r in runs]
    s = compute_stats(values)
    tiers = [r.get("source_confidence", "LOW") for r in runs]
    tier = min(tiers, key=lambda t: _CONFIDENCE_RANK.get(t, 0), default="LOW")
    confidence = classify_confidence(s.cov, tier) if s.mean > 0 and s.n >= 2 else "LOW"
    return Stats(s.mean, s.stddev, s.cov, confidence, s.n)


def _as_sample(st: Stats) -> SampleStats:
    return SampleStats(st.mean_j, st.stdev_j, st.coefficient_of_variation, st.runs, [], [])


def ab_compare(
    old: Stats,
    new: Stats,
    threshold_pct: float = 5.0,
    min_confidence: str = "MEDIUM",
    tier_confidence: str = "EXACT",
) -> Verdict:
    v = regression_verdict(_as_sample(old), _as_sample(new), threshold_pct, min_confidence, tier_confidence)
    if v.gate_action == "refuse":
        label = "REFUSED (no valid measurement)"
    elif v.is_inconclusive:
        label = "INCONCLUSIVE (inside noise band)"
    elif v.gate_action == "advisory":
        label = "ADVISORY (confidence below floor)"
    elif v.delta > 0 and v.gate_action == "fail":
        label = "SIGNIFICANT REGRESSION"
    elif v.delta > 0:
        label = "REGRESSION WITHIN THRESHOLD"
    else:
        label = "IMPROVEMENT"
    return Verdict(
        v.delta,
        v.delta_pct,
        not v.is_inconclusive,
        label,
        effect_size=v.effect_size,
        delta_ci95_low=v.delta_ci95_low,
        delta_ci95_high=v.delta_ci95_high,
    )


def measure_baseline(reader, thermal=None, seconds: float = 5.0) -> dict:
    """Idle power reference. Returns a RATE, not a fixed energy amount."""
    from .rapl import total_energy_joules
    t0 = _time.perf_counter()
    start = reader.read_all()
    _time.sleep(seconds)
    end = reader.read_all()
    elapsed = max(_time.perf_counter() - t0, 1e-9)
    idle_j = total_energy_joules(reader.delta(start, end, reader.ranges(), elapsed))
    return {"domains": sorted(start), "seconds": elapsed, "energy_joules": idle_j, "idle_watts": idle_j / elapsed}


def subtract_baseline(result: Mapping[str, Any], baseline: Mapping[str, Any]) -> dict:
    """Report BOTH gross and net. Idle power is not strictly additive: loading
    the CPU changes C-state residency. Never publish net alone."""
    out = dict(result)
    gross = float(out["energy_joules"])
    duration = float(out["duration_seconds"])
    idle = float(baseline["idle_watts"])
    removed = idle * duration
    if duration <= 0 or not all(math.isfinite(v) and v >= 0 for v in (gross, duration, idle, removed)):
        raise ValueError("invalid energy, duration or idle power")
    out["idle_watts"] = idle
    out["residual_joules"] = gross - removed
    out["valid"] = gross - removed > 1e-12
    out["source_confidence"] = "MEDIUM" if out["valid"] else "LOW"
    out["energy_joules_gross"] = gross
    out["baseline_removed_joules"] = removed
    out["energy_joules"] = max(0.0, gross - removed)
    out["energy_basis"] = "net_of_idle_estimate"
    return out
