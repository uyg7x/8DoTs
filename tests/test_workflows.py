"""Contract tests. Meter and provider unit examples are not hardware observations."""

import json
import os
import subprocess
import sys
import threading
import time
from urllib.request import urlopen

import pytest

from dol8 import benchmark, cli, dashboard, gate, reference, usage
from dol8.devices import SessionMeter


def test_timing_cannot_establish_quality(tmp_path):
    out = tmp_path / "session.json"
    status = cli.main(
        [
            "agent",
            "--max-seconds",
            "20",
            "--json",
            str(out),
            "--",
            sys.executable,
            "-c",
            "pass",
        ]
    )
    s = json.loads(out.read_text())["summary"]
    assert status == 1 and s["quality_gate"] == "FAIL" and s["timing_gate"] == "PASS"
    assert "missing_request_telemetry" in s["quality_failures"]


def test_provider_accounting(monkeypatch, tmp_path):
    start = time.monotonic()
    path = tmp_path / "events"
    monkeypatch.setenv("DOL8_EVENTS", str(path))
    for _ in range(2):
        usage.anthropic_message(
            dict(
                id="a",
                model="test",
                stop_reason="end_turn",
                usage=dict(
                    input_tokens=2,
                    cache_creation_input_tokens=3,
                    cache_read_input_tokens=4,
                    output_tokens=1,
                ),
            ),
            started=start,
            prompt_id="a",
        )
    usage.gemini_response(
        dict(
            responseId="a",
            modelVersion="test",
            candidates=[{"finishReason": "STOP"}],
            usageMetadata=dict(
                promptTokenCount=8,
                cachedContentTokenCount=2,
                candidatesTokenCount=3,
                thoughtsTokenCount=4,
            ),
        ),
        started=start,
        prompt_id="b",
    )
    usage.anthropic_message(dict(id="c", model="test"), started=start, prompt_id="c")
    events, _ = usage.collect(path, start, time.monotonic())
    assert [(e["input"], e["cached"], e["output"]) for e in events] == [
        (9, 4, 1),
        (8, 2, 7),
        (None, None, None),
    ]
    assert all(e["energy"] is None for e in events)


def test_reference_alignment():
    report = dict(
        schema="dol8.agent/1",
        task_id="a",
        started_utc="1970-01-01T00:00:00+00:00",
        returncode=0,
        command_offset_s=0,
        devices={"CPU": dict(start_s=0, end_s=1, joules=11, source="RAPL")},
    )
    row = dict(
        device="CPU",
        scope="CPU",
        start_unix_s=0,
        end_unix_s=1,
        joules=10,
        meter="lab",
        calibration_id="unit-test",
    )
    data = dict(task_id="a", readings=[row])
    assert reference.compare(report, data)["comparisons"]["CPU"]["difference_pct"] == 10
    for change in [
        dict(scope="wall"),
        dict(joules=0),
        dict(end_unix_s=1.2),
        dict(meter="RAPL"),
    ]:
        with pytest.raises(ValueError):
            reference.compare(report, dict(data, readings=[dict(row, **change)]))


def test_dashboard_deduplicates_and_redacts(tmp_path):
    from pathlib import Path

    db = tmp_path / "sessions"
    report = json.loads(Path("examples/results/base.json").read_text())
    dashboard.history(db, report)
    rows = dashboard.history(db, report)
    assert len(rows) == 1 and "events" not in rows[0] and rows[0]["energy"] is None
    with SessionMeter(root=tmp_path) as meter, dashboard.server(0, db, meter) as http:
        thread = threading.Thread(target=http.serve_forever, daemon=True)
        thread.start()
        try:
            with urlopen(
                f"http://127.0.0.1:{http.server_port}/data", timeout=4
            ) as response:
                data = json.load(response)
                assert data["history"] == rows
                assert data["live"]["CPU"]["joules"] is None
        finally:
            http.shutdown()
            thread.join()


def test_benchmark_needs_evidence_and_same_output():
    row = dict(
        warmup=False,
        exit=0,
        cpu_j=1,
        output_digest="same",
        devices={"cpu": {}},
        side="base",
    )
    other = dict(row, side="candidate", cpu_j=2)
    assert benchmark.compare([row, other])["delta_pct"] == 100
    for change in [
        dict(exit=1),
        dict(output_digest="different"),
        dict(cpu_j=None),
        dict(devices={}),
    ]:
        assert benchmark.compare([row, dict(other, **change)])["verdict"] == "REFUSED"


@pytest.mark.skipif(
    not os.environ.get("DOL8_BIN"), reason="set DOL8_BIN to a built Rust CLI"
)
def test_schema_exchange(tmp_path):
    cmd = [
        os.environ["DOL8_BIN"],
        "gate",
        "save",
        str(tmp_path / "run.json"),
        "--out",
        str(tmp_path / "rust.json"),
    ]
    report = dict(
        schema_version=2,
        target="task",
        cpu="test",
        backend="linux-rapl",
        scope=["package-0"],
        energy_basis="net_of_idle_estimate",
        source_confidence="MEDIUM",
        valid=True,
        partial=False,
        returncode=0,
        statistics=dict(runs=4, mean_j=15.0, stdev_j=1.0),
    )
    (tmp_path / "run.json").write_text(json.dumps(report))
    subprocess.run(cmd, check=True)
    gate.save_baseline(tmp_path / "python.json", report)
    assert gate.load_baseline(tmp_path / "rust.json") == gate.load_baseline(
        tmp_path / "python.json"
    )
    (tmp_path / "run.json").write_text(json.dumps(dict(report, partial=True)))
    previous = (tmp_path / "rust.json").read_bytes()
    assert subprocess.run(cmd).returncode != 0
    assert (tmp_path / "rust.json").read_bytes() == previous


@pytest.mark.skipif(
    not os.environ.get("DOL8_BIN") or sys.platform != "linux",
    reason="Linux release CLI required",
)
def test_failed_real_executable(tmp_path):
    binary = os.environ["DOL8_BIN"]
    out = tmp_path / "failed.json"
    baseline = tmp_path / "baseline.json"
    assert (
        subprocess.run(
            [
                binary,
                "run",
                "/usr/bin/false",
                "--runs",
                "2",
                "--no-warmup",
                "--json",
                str(out),
            ]
        ).returncode
        == 2
    )
    record = json.loads(out.read_text())
    assert record["samples"] == [] and record["partial"] and record["runs"] == 0
    assert (
        subprocess.run(
            [binary, "gate", "save", str(out), "--out", str(baseline)]
        ).returncode
        != 0
    )
    assert not baseline.exists()
