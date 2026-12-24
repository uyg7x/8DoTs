from __future__ import annotations

import json
import math
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Dict, Mapping, Optional

from .rapl import RAPLReader
from .stats import SampleStats, regression_verdict, _CONFIDENCE_RANK


@dataclass(frozen=True)
class GateResult:
    verdict: str
    reason: str
    baseline_j: Optional[float] = None
    current_j: Optional[float] = None
    delta_pct: Optional[float] = None
    threshold_pct: Optional[float] = None
    beyond_noise: bool = False

    @property
    def passed(self):
        return self.verdict == "PASS"


def number(value, field):
    if type(value) not in (float, int) or not math.isfinite(value) or value < 0:
        raise ValueError(f"{field} must be finite and nonnegative")
    return value


def sample(row):
    if not isinstance(row, Mapping):
        raise ValueError("expected a measurement record")
    if (
        type(row.get("returncode")) is not int
        or row.get("partial") is not False
        or row.get("returncode") != 0
        or row.get("valid") is not True
        or row.get("timed_out")
        or row.get("survivors")
    ):
        raise ValueError("incomplete, failed or unresolved measurement")
    for key in ("target", "cpu", "backend", "energy_basis", "source_confidence"):
        if not isinstance(row.get(key), str) or row[key].strip().lower() in (
            "",
            "unknown",
        ):
            raise ValueError(f"missing {key}")
    if row["source_confidence"] not in _CONFIDENCE_RANK:
        raise ValueError("unknown source confidence")
    scope = row.get("scope")
    if (
        not isinstance(scope, list)
        or not scope
        or not all(isinstance(x, str) and x.strip() for x in scope)
        or len(set(scope)) != len(scope)
    ):
        raise ValueError("missing or duplicate measurement domains")
    n = row.get("runs")
    if type(n) is not int or n < 2:
        raise ValueError("need at least two retained runs")
    mean = number(row.get("mean_j"), "mean_j")
    deviation = number(row.get("stdev_j"), "stdev_j")
    if mean <= 1e-12:
        raise ValueError("energy unresolved, increase workload duration")
    return SampleStats(mean, deviation, deviation / mean, n, [], [])


def evaluate_gate(current, baseline, threshold_pct=5.0) -> GateResult:
    try:
        number(threshold_pct, "threshold_pct")
        old, new = sample(baseline), sample(current)
        for field in ("target", "cpu", "backend", "scope", "energy_basis"):
            if current[field] != baseline[field]:
                raise ValueError(f"incompatible {field}")
        tier = min(
            (r["source_confidence"] for r in (baseline, current)),
            key=_CONFIDENCE_RANK.get,
        )
        decision = regression_verdict(old, new, threshold_pct, "MEDIUM", tier)
    except (ValueError, OverflowError) as error:
        return GateResult("REFUSED", str(error))
    if decision.gate_action == "refuse":
        return GateResult("REFUSED", decision.reason)
    label = {
        "advisory": "ADVISORY",
        "fail": "REGRESSION",
        "pass": "INCONCLUSIVE" if decision.is_inconclusive else "PASS",
    }[decision.gate_action]
    return GateResult(
        label,
        decision.reason,
        old.mean,
        new.mean,
        decision.delta_pct,
        threshold_pct,
        not decision.is_inconclusive,
    )


def record(result):
    if not isinstance(result, dict) or not isinstance(result.get("statistics"), dict):
        raise ValueError("expected a schema 2 run report, regenerate legacy data")
    if result.get("timed_out") or result.get("survivors"):
        raise ValueError("timed out or surviving child processes")
    if "samples" in result:
        samples = result["samples"]
        if not isinstance(samples, list) or not samples:
            raise ValueError("empty or invalid run evidence")
        # Rust exports retained values and separate traces. Python keeps one
        # execution record per attempt, including rejected outliers.
        rust = "traces" in result
        trials = result["traces"] if rust else samples
        if not isinstance(trials, list) or not trials:
            raise ValueError("no execution records")
        for trial in trials:
            if (
                not isinstance(trial, dict)
                or type(trial.get("returncode")) is not int
                or trial["returncode"] != 0
                or trial.get("timed_out") is not False
                or trial.get("survivors")
                or trial.get("domains_match" if rust else "valid") is not True
                or number(trial.get("energy_joules"), "energy_joules") <= 1e-12
            ):
                raise ValueError("failed or unresolved run evidence")
        retained = (
            samples
            if rust
            else [t["energy_joules"] for t in trials if t.get("retained") is True]
        )
        if (
            len(retained) != result["statistics"].get("runs")
            or len(retained) > len(trials)
            or any(number(j, "sample") <= 1e-12 for j in retained)
        ):
            raise ValueError("inconsistent retained samples")
    return {
        **result["statistics"],
        **{
            k: result.get(k)
            for k in (
                "target",
                "cpu",
                "backend",
                "scope",
                "energy_basis",
                "source_confidence",
                "valid",
                "partial",
                "returncode",
            )
        },
    }


def save_baseline(path: str, report: dict) -> None:
    if (
        not isinstance(report, dict)
        or report.get("partial", False) is not False
        or report.get("skipped_targets")
        or report.get("schema_version") != 2
    ):
        raise ValueError("need a complete schema 2 report, rerun legacy measurements")
    files = report.get("files", [report])
    if not isinstance(files, list) or not files:
        raise ValueError("no measurements")
    targets = {}
    for result in files:
        row = record(result)
        sample(row)
        if row["target"] in targets:
            raise ValueError("duplicate workload ID")
        targets[row["target"]] = row
    data = json.dumps(
        {"schema_version": 2, "targets": targets}, indent=2, allow_nan=False
    )
    target = Path(path)
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(data + "\n", encoding="utf-8")


def unique_keys(pairs):
    obj = {}
    for key, value in pairs:
        if key in obj:
            raise ValueError(f"duplicate baseline key {key}")
        obj[key] = value
    return obj


def load_baseline(path):
    with open(path, encoding="utf-8") as source:
        data = json.load(source, object_pairs_hook=unique_keys)
    if (
        not isinstance(data, dict)
        or data.get("schema_version") != 2
        or not isinstance(data.get("targets"), dict)
        or not data["targets"]
    ):
        raise ValueError("regenerate baseline with gate save from a schema 2 report")
    if data.get("partial"):
        raise ValueError("partial baseline")
    for target, row in data["targets"].items():
        sample(row)
        if row["target"] != target:
            raise ValueError("mismatched workload ID")
    return data["targets"]


def boot_energy(
    reader: RAPLReader, uptime_path: str = "/proc/uptime"
) -> Dict[str, Any]:
    """Estimate energy since boot from current counters and report wrap risk."""
    with open(uptime_path, "r", encoding="ascii") as uptime_file:
        uptime = float(uptime_file.read().split()[0])
    readings = reader.read_all()
    ranges = reader.ranges()
    per_domain = {name: value / 1_000_000.0 for name, value in readings.items()}
    energy = sum(per_domain.values())
    average_watts = energy / uptime if uptime > 0 else 0.0
    measure = getattr(reader, "measure", None)
    if measure is not None:
        current_watts = float(measure(seconds=0.1)["average_watts"])
    else:
        current_watts = average_watts
    wrap_windows = {
        name: (
            (ranges[name] / 1_000_000.0 / current_watts)
            if current_watts > 0
            else float("inf")
        )
        for name in per_domain
        if name in ranges
    }
    warning = any(uptime > window for window in wrap_windows.values())
    return {
        "energy_joules": energy,
        "energy_kwh": energy / 3_600_000.0,
        "uptime_seconds": uptime,
        "average_watts": average_watts,
        "current_watts_estimate": current_watts,
        "per_domain": per_domain,
        "wrap_warning": warning,
        "wrap_window_seconds": wrap_windows,
    }
