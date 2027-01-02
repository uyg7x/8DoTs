import pytest

from dol8 import compare as compare_module
from dol8 import report, stats


def _stats(mean, stddev, n=5):
    return stats.SampleStats(
        mean=mean,
        stddev=stddev,
        cov=stddev / abs(mean) if mean else 0.0,
        n=n,
        samples=[mean] * n,
        dropped=[],
    )


def test_regression_verdict_has_effect_size_and_ci():
    old = _stats(100.0, 1.0)
    new = _stats(120.0, 1.0)
    v = stats.regression_verdict(old, new, 5.0, "MEDIUM", "EXACT")
    assert v.gate_action == "fail"
    assert v.effect_size > 10.0
    assert v.delta_ci95_low < v.delta < v.delta_ci95_high
    data = v.as_dict()
    assert data["effect_size"] == v.effect_size
    assert data["delta_ci95"]["low"] == v.delta_ci95_low


def test_compare_sequential_stops_at_minimum_and_marks_nominal():
    calls = []

    def run_target(target):
        calls.append(target)
        return {"energy_joules": 10.0}

    result = compare_module.compare(
        "a", "b", run_target, runs=3, target_cov=0.05, max_runs=10
    )
    assert len(calls) == 6  # 3 runs per side, both already stable
    assert result["sequential"] is True
    assert result["cov_target_met"] is True
    assert result["verdict"]["ci_nominal"] is True
    assert "not adjusted for optional stopping" in result["verdict"]["ci_note"]
    assert "effect_size" in result["verdict"]
    assert "delta_ci95" in result["verdict"]


def test_compare_sequential_enforces_minimum_runs_and_max_runs():
    with pytest.raises(ValueError, match="runs >= 3"):
        compare_module.compare("a", "b", lambda t: {"energy_joules": 1.0}, runs=2, target_cov=0.05)
    with pytest.raises(ValueError, match="max_runs"):
        compare_module.compare(
            "a", "b", lambda t: {"energy_joules": 1.0}, runs=3, target_cov=0.05, max_runs=2
        )


def test_run_json_includes_sequential_metadata():
    payload = report.to_json(
        {
            "energy_joules": 10.0,
            "target_cov_pct": 5.0,
            "max_runs": 30,
            "sequential": True,
            "ci_nominal": True,
            "statistics": {
                "runs": 4,
                "mean_j": 10.0,
                "stdev_j": 0.1,
                "cov_pct": 1.0,
                "confidence": "HIGH",
            },
        }
    )
    assert payload["statistics"]["sequential"] is True
    assert payload["statistics"]["target_cov_pct"] == 5.0
    assert payload["statistics"]["max_runs"] == 30
    assert payload["statistics"]["ci_nominal"] is True
    assert "optional stopping" in payload["statistics"]["ci_note"]


def test_python_and_rust_verdict_field_names_align():
    v = stats.regression_verdict(_stats(10.0, 0.1), _stats(11.0, 0.1), 5.0, "MEDIUM", "EXACT")
    data = v.as_dict()
    for key in ("effect_size", "delta_ci95", "gate_action", "is_inconclusive"):
        assert key in data
    verdict = compare_module._verdict_dict(
        stats.ab_compare(stats.aggregate([{"energy_joules": 10.0}]), stats.aggregate([{"energy_joules": 11.0}])),
        sequential=True,
    )
    for key in ("effect_size", "delta_ci95", "ci_nominal", "ci_note"):
        assert key in verdict
