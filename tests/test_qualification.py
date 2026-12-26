"""Synthetic contract checks. No electrical measurements are produced here."""

import os
import json
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

from dol8 import cli, dashboard, devices, qualification as q
from dol8.agent import trace
from dol8.rapl import RAPLReader, RaplUnavailable


@pytest.mark.skipif(os.name == "nt", reason="Linux sysfs names contain ':'")
def test_incomplete_and_changed_package_inventory(tmp_path):
    zone = tmp_path / "intel-rapl:0"
    zone.mkdir()
    for key, value in dict(
        name="package-0", max_energy_range_uj="10000000000", energy_uj="1"
    ).items():
        (zone / key).write_text(value)
    for i in range(2):
        cpu = tmp_path / f"cpu{i}/topology"
        cpu.mkdir(parents=True)
        (cpu / "physical_package_id").write_text(str(i))
    online = tmp_path / "online"
    online.write_text("0-1")
    with devices.SessionMeter(root=tmp_path, topology=tmp_path) as m:
        assert m.rows["CPU"]["reason"] == "package_inventory_unavailable"
    online.write_text("0")
    with devices.SessionMeter(root=tmp_path, topology=tmp_path) as m:
        (zone / "energy_uj").write_text("500000")
        online.write_text("0,1")
    row = m.rows["CPU package-0@intel-rapl:0"]
    assert row["reason"] == "package_inventory_changed" and row["joules"] is None


@pytest.mark.parametrize("end,elapsed", [(2, 0.001), (6, 1), (6, 3)])
def test_timed_reset_or_ambiguous_wrap(end, elapsed):
    with pytest.raises(RaplUnavailable):
        RAPLReader.delta(
            {"package-0": 5}, {"package-0": end}, {"package-0": 2_000_000_000}, elapsed
        )


def test_session_multiwrap(monkeypatch):
    meter = devices.SessionMeter()
    meter.start = 0
    meter.register("cpu", "RAPL", iter([1, 2]).__next__, limit=2000)
    monkeypatch.setattr(
        devices, "time", SimpleNamespace(monotonic=iter([0, 2]).__next__)
    )
    meter.sample()
    meter.sample()
    assert meter.rows["cpu"]["reason"] == "reset_or_ambiguous_wrap"


def test_only_unsupported_nvml_uses_advisory_power(monkeypatch):
    class NV:
        class NVMLError_NotSupported(Exception):
            pass

        nvmlInit = lambda: None
        nvmlDeviceGetHandleByUUID = nvmlDeviceGetUUID = lambda uid: uid
        nvmlDeviceGetPowerUsage = lambda uid: 100000

        def nvmlDeviceGetTotalEnergyConsumption(uid):
            if uid == "sampled":
                raise NV.NVMLError_NotSupported()
            raise RuntimeError("lost")

    monkeypatch.setitem(sys.modules, "pynvml", NV)
    monkeypatch.setattr(
        devices, "time", SimpleNamespace(monotonic=iter([0, 0.1, 0.7]).__next__)
    )
    meter = devices.SessionMeter(["sampled", "lost"])
    meter.start = 0
    meter.gpu()
    meter.sample()
    meter.sample()
    row = meter.rows["GPU sampled"]
    assert row["joules"] is None and row["sampled_j"] == pytest.approx(10)
    assert "sampled_j" not in meter.rows["GPU lost"]
    meter.sample()
    assert row["sampled_j"] is None and row["reason"] == "counter_read_failed"


def test_trace_and_selected_deletion(tmp_path):
    events = [
        dict(kind=k, start=s, end=s + 1, id="secret")
        for k, s in [("tool", 0), ("execution", 0.25)]
    ]
    exported = trace(events)
    assert "secret" not in json.dumps(exported)
    assert [(e["ts"], e["dur"]) for e in exported["traceEvents"]] == [
        (0, 1000000),
        (250000, 1000000),
    ]
    db = tmp_path / "db"
    report = json.loads(Path("examples/results/base.json").read_text())
    dashboard.history(db, report)
    dashboard.history(db, dict(report, task_id="other"))
    args = ["forget-session", "--history", str(db), "other"]
    assert cli.main(args) == 0 and len(dashboard.history(db)) == 1
    assert cli.main(args) == 1 and len(dashboard.history(db)) == 1


def test_cli_trace(tmp_path):
    out = tmp_path / "trace.json"
    assert (
        cli.main(["agent", "--trace", str(out), "--", sys.executable, "-c", "pass"])
        == 0
    )
    assert json.loads(out.read_text()) == {"traceEvents": []}
    assert cli.main(["agent", "--trace", str(out), "--json", str(out), "--", "x"]) == 1


def test_revision_must_be_pinned(tmp_path):
    with pytest.raises(ValueError, match="full commit"):
        q.extract(tmp_path, "main", tmp_path)


@pytest.fixture
def trials():
    rows = []
    for pair, side in q.schedule(2):
        report = json.loads(Path("examples/results/centroid.json").read_text())
        j = 10 if side == "base" else 8
        report.update(
            execution_status=0,
            survivor_count=0,
            energy_basis="gross_device_counters",
            scope=dict(cpu=True, gpu=False, remote=False),
            devices={
                "CPU package-0@intel-rapl:0": dict(
                    joules=j,
                    source="RAPL",
                    range_j=2000,
                    reason=None,
                    initial_j=2,
                    final_j=2 + j,
                    start_s=0,
                    end_s=32,
                )
            },
        )
        report["summary"].update(coverage="declared scope", local_j=j)
        policy = dict(
            scaling_driver="test",
            scaling_governor="performance",
            scaling_min_freq="1",
            scaling_max_freq="2",
        )
        machine = dict(
            kernel="test",
            cpu=["test"],
            online="0",
            packages=["package-0"],
            policies={"policy0": policy},
            limits={"intel-rapl:0/constraint_0_power_limit_uw": 100},
        )
        rows.append(
            dict(
                pair=pair,
                warmup=pair == 0,
                side=side,
                variant="centroid",
                exit=0,
                host=machine,
                stable=True,
                report=report,
            )
        )
    return rows, {e["prompt"] for e in rows[0]["report"]["events"]}


def test_matched_can_only_be_advisory(trials):
    rows, prompts = trials
    decision = q.assess(rows, 2, prompts)
    assert decision["verdict"] == "ADVISORY"
    assert decision["paired_delta_pct"] == pytest.approx([-20, -20])
    assert q.assess(rows[:-1], 2, prompts)["verdict"] == "REFUSED"


@pytest.mark.parametrize(
    "field",
    [
        "model",
        "prompt",
        "driver",
        "dataset",
        "status",
        "policy",
        "energy",
        "counter",
        "window",
        "answers",
        "missing",
        "warmup",
        "runtime",
        "power",
        "scope",
        "gate",
    ],
)
def test_refuse_bad_evidence_even_on_final_pair(trials, field):
    rows, prompts = trials
    row = rows[-1]
    r = row["report"]
    if field == "model":
        for e in r["events"]:
            e["model"] = "other"
    elif field == "prompt":
        r["events"][0]["prompt"] = "different"
    elif field == "driver":
        row["host"]["policies"]["policy0"]["scaling_driver"] = "changed"
    elif field == "dataset":
        r["workload"]["dataset_sha256"] = "other"
    elif field == "status":
        r["survivor_count"] = 1
    elif field == "policy":
        row["stable"] = False
    elif field == "energy":
        r["summary"]["local_j"] = None
    elif field == "counter":
        next(iter(r["devices"].values()))["final_j"] = 1
    elif field == "window":
        next(iter(r["devices"].values()))["end_s"] = 0
    elif field == "answers":
        first = next(e for e in r["events"] if e["correct"])
        second = next(e for e in r["events"] if not e["correct"])
        first["correct"], second["correct"] = False, True
    elif field == "missing":
        del r["devices"]
    elif field == "warmup":
        rows[0]["exit"] = 1
    elif field == "runtime":
        r["workload"]["runtime"] = "changed"
    elif field == "power":
        row["host"]["limits"]["limit"] = 110
    elif field == "scope":
        r["scope"]["gpu"] = True
    elif field == "gate":
        r["summary"]["quality_gate"] = "UNASSESSED"
    assert q.assess(rows, 2, prompts)["verdict"] == "REFUSED"
