import os
import json
import math

import pytest

from dol8 import __version__, cli, stats
from dol8.gate import evaluate_gate, save_baseline
from dol8.report import to_json
from dol8.runner import RunResult

ROW = dict(
    cpu="test-cpu",
    mean_j=10,
    stdev_j=0.1,
    runs=5,
    target="a.py",
    backend="rapl",
    scope=["package-0"],
    energy_basis="gross",
    source_confidence="HIGH",
    valid=True,
    returncode=0,
    partial=False,
)


@pytest.mark.parametrize(
    "change",
    [
        {"mean_j": 0},
        {"mean_j": math.nan},
        {"runs": 1},
        {"runs": 2.5},
        {"stdev_j": -1},
        {"stdev_j": math.inf},
        {"partial": True},
        {"scope": ["dram"]},
        {"valid": False},
        {"returncode": 2},
    ],
)
def test_invalid(change):
    bad = dict(ROW, **change)
    for a, b in [(bad, ROW), (ROW, bad)]:
        assert not evaluate_gate(a, b).passed
        assert evaluate_gate(a, b).verdict == "REFUSED"


def test_policy():
    for field in ROW:
        assert (
            evaluate_gate(ROW, {k: v for k, v in ROW.items() if k != field}).verdict
            == "REFUSED"
        )
    for threshold in [-1, math.nan, math.inf, True]:
        assert evaluate_gate(ROW, ROW, threshold).verdict == "REFUSED"
    assert evaluate_gate(ROW, ROW).verdict == "INCONCLUSIVE"
    assert evaluate_gate(dict(ROW, mean_j=12), ROW).verdict == "REGRESSION"
    assert evaluate_gate(dict(ROW, mean_j=8), ROW).passed
    assert evaluate_gate(ROW, dict(ROW, source_confidence="LOW")).verdict == "ADVISORY"


@pytest.fixture
def run(monkeypatch, tmp_path):
    monkeypatch.setattr(cli, "_cpu_name", lambda: "test-cpu")
    monkeypatch.setattr(
        cli,
        "RAPLReader",
        lambda: type("Reader", (), {"available": lambda self: True})(),
    )
    monkeypatch.setattr(
        cli,
        "measure_baseline",
        lambda *a, **kw: dict(idle_watts=1, domains=["package-0"]),
    )

    def execute(values, *options):
        iterator = iter(values)

        def measure(script, *args):
            value = next(iterator)
            status = RunResult(int(value == "crash"), "", "", 1, value == "timeout")
            gross = 11 if isinstance(value, str) else value
            return (
                dict(
                    energy_joules=gross,
                    duration_seconds=1,
                    per_domain={"package-0": gross},
                    peak_watts=gross,
                    thermal={},
                ),
                status,
            )

        monkeypatch.setattr(cli, "_measure_target", measure)
        path = tmp_path / "report.json"
        code = cli.main(
            ["run", "a.py", *options, "--no-warmup", "--runs", "2", "--json", str(path)]
        )
        return code, json.loads(path.read_text())

    return execute


def test_scan_gate(run, tmp_path, capsys):
    _, report = run([11] * 4, "b.py")
    path = tmp_path / "baseline"
    save_baseline(path, report)
    for mode, expected in [([], 0), (["--strict-gate"], 1)]:
        code, report = run(
            [11, 11, 13, 13], "b.py", "--gate-baseline", str(path), *mode
        )
        assert code == expected
        assert [f["gate"]["verdict"] for f in report["files"]] == ["PASS", "REGRESSION"]
        assert "b.py: REGRESSION" in capsys.readouterr().out
    code, report = run(
        [11, 11], "--gate-baseline", str(path), "--threshold", "nan", "--strict-gate"
    )
    assert code == 1 and report["gate"]["verdict"] == "REFUSED"


@pytest.mark.parametrize(
    "values", [[11, "crash"], ["timeout", 11], ["crash", "timeout"]]
)
def test_failed_execution(run, values, tmp_path, capsys):
    code, report = run(values, "--gate-baseline", "missing")
    assert code == 2 and report["partial"] and len(report["samples"]) == 2
    assert report["statistics"].get("runs", 0) == values.count(11)
    assert report["gate"]["verdict"] == "REFUSED"
    assert "REFUSED" in capsys.readouterr().out
    with pytest.raises(ValueError):
        save_baseline(tmp_path / "bad", report)


def test_reporting(run):
    _, report = run([0.5, 0.5])
    assert report["metadata"]["version"] == __version__
    assert report["metrics"]["residual_joules"] == -0.5
    assert report["metrics"]["energy_joules_gross"] == 0.5
    assert not report["valid"]
    assert stats.aggregate([{"energy_joules": 0}] * 10).confidence == "LOW"
    with pytest.raises(ValueError):
        to_json({"energy_joules": math.nan})


@pytest.mark.skipif(os.name == "nt", reason="Linux sysfs names contain ':'")
def test_rapl_paths(tmp_path):
    from dol8.rapl import RAPLReader, RaplUnavailable, total_energy_joules

    reader = RAPLReader(str(tmp_path))
    values = {}
    for i in range(2):
        pkg = tmp_path / f"intel-rapl:{i}"
        for zone, name in [(pkg, f"package-{i}"), (pkg / f"intel-rapl:{i}:0", "dram")]:
            zone.mkdir()
            (zone / "name").write_text(name)
            (zone / "max_energy_range_uj").write_text("10000000")
            values[zone.name] = 9000000
    reader._rust_reader = type("Fake", (), {"read_all": lambda self: values})()
    start = reader.read_all()
    end = dict.fromkeys(start, 1000000)
    delta = reader.delta(start, end, reader.ranges())
    assert total_energy_joules(delta, "intel") == 8
    assert total_energy_joules(delta, "amd") == 4
    end.popitem()
    with pytest.raises(RaplUnavailable):
        reader.delta(start, end, reader.ranges())


def test_legacy_duplicate_and_missing(run, tmp_path):
    path = tmp_path / "baseline"
    for data in [
        '{"mean_j": 10}',
        '{"schema_version":2,"targets":{}}',
        '{"schema_version":2,"targets":{"a.py":{},"a.py":{}}}',
    ]:
        path.write_text(data)
        code, report = run([11, 11], "--gate-baseline", str(path), "--strict-gate")
        assert code == 1 and report["gate"]["verdict"] == "REFUSED"


def test_shared_policy():
    good = stats.compute_stats([1, 1])
    bad = stats.compute_stats([math.nan, 1])
    assert (
        stats.regression_verdict(good, bad, 5, "MEDIUM", "HIGH").gate_action == "refuse"
    )
    assert (
        stats.regression_verdict(good, good, math.nan, "MEDIUM", "HIGH").gate_action
        == "refuse"
    )


def test_omitted_baseline_workload_refused(run, tmp_path):
    _, result = run([11] * 4, "b.py")
    baseline = tmp_path / "both.json"
    save_baseline(baseline, result)
    code, report = run([11, 11], "--strict-gate", "--gate-baseline", str(baseline))
    assert code == 1 and report["gate"]["verdict"] == "REFUSED"
    assert "b.py" in report["gate"]["reason"]


def test_contradictory_trial_cannot_be_saved(run, tmp_path):
    _, report = run([11, 11])
    report["samples"][0]["timed_out"] = True
    with pytest.raises(ValueError):
        save_baseline(tmp_path / "bad", report)


def test_rust_retained_values_and_traces(tmp_path):
    from dol8.gate import load_baseline

    row = dict(
        ROW,
        schema_version=2,
        statistics=dict(runs=5, mean_j=10, stdev_j=0),
        samples=[10] * 5,
        traces=[
            dict(returncode=0, timed_out=False, domains_match=True, energy_joules=10)
        ]
        * 5,
    )
    path = tmp_path / "rust"
    save_baseline(path, row)
    assert load_baseline(path)["a.py"]["runs"] == 5
    row["traces"][0]["returncode"] = 2
    with pytest.raises(ValueError):
        save_baseline(path, row)


def test_strict_gate_blocks_a_clear_low_confidence_increase(run, tmp_path, monkeypatch):
    # Low-confidence sources stay ADVISORY; only --strict-gate turns a clear
    # increase into a failing exit code.
    real = cli.record
    monkeypatch.setattr(cli, "record", lambda item: dict(real(item), source_confidence="LOW"))
    _, report = run([10, 10])
    path = tmp_path / "baseline"
    save_baseline(path, report)
    for values, mode, expected in [
        ([20, 20], [], 0),
        ([20, 20], ["--strict-gate"], 1),
        ([10, 10], ["--strict-gate"], 0),
    ]:
        code, result = run(values, "--gate-baseline", str(path), *mode)
        assert result["gate"]["verdict"] == "ADVISORY"
        assert code == expected
