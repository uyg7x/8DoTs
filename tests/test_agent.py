"""Synthetic inputs verify accounting only. The model run lives in examples/."""

import os
import json
import sys
import time
from types import SimpleNamespace

import pytest

from dol8 import cli, usage
from dol8.agent import summarize, factors
from dol8.devices import SessionMeter


def execute(tmp_path, code, *opts):
    path = tmp_path / "report.json"
    html = tmp_path / "report.html"
    status = cli.main(
        [
            "agent",
            "--json",
            str(path),
            "--html",
            str(html),
            *opts,
            "--",
            sys.executable,
            "-c",
            code,
        ]
    )
    data = json.loads(path.read_text())
    assert data["summary"]["quality_gate"] in html.read_text()
    return status, data


def test_uninstrumented(tmp_path):
    status, report = execute(tmp_path, 'print("private")')
    assert status == 0 and report["summary"]["prompts"] is None
    assert report["summary"]["scope_wh"] is None
    assert "private" not in json.dumps(report)


@pytest.mark.parametrize(
    "code,rc",
    [("raise SystemExit(8)", 2), ("import time; time.sleep(3)", 2), ("pass", 1)],
)
def test_incomplete(tmp_path, code, rc):
    status, report = execute(
        tmp_path, code, "--timeout", "0.5", "--expected-prompts", "1"
    )
    assert status == rc and report["summary"]["quality_gate"] == "FAIL"


def test_adapter(tmp_path):
    status, report = execute(
        tmp_path,
        """
import time
from dol8.usage import openai_response,span
start=time.monotonic()
response=dict(id='sensitive',model='test',status='completed',output='secret',usage=dict(input_tokens=4,output_tokens=2,input_tokens_details=dict(cached_tokens=3)))
for key in ('sensitive','sensitive','second'):
    response['id']=key
    openai_response(response,prompt_id='sensitive',started=start)
span("tool","child",start)
span("retrieval","other",start)
""",
    )
    s = report["summary"]
    assert (
        status == 0 and s["prompts"] == 1 and s["attempts"] == 2 and s["retries"] == 1
    )
    assert len(report["events"]) == 4
    assert s["tokens"] == dict(input=8, output=4, total=12, cached=6)
    assert s["provider_estimate_j"] is None and s["scope_wh"] is None
    assert "sensitive" not in json.dumps(report) and "secret" not in json.dumps(report)


def test_unknown_usage(tmp_path):
    _, report = execute(
        tmp_path,
        """
import time
from dol8.usage import openai_response
openai_response(dict(id='a',model='test',status='completed'),prompt_id='p',started=time.monotonic())
""",
    )
    assert report["summary"]["tokens"]["total"] is None


def test_accounting(tmp_path, monkeypatch):
    path = tmp_path / "events"
    monkeypatch.setenv("DOL8_EVENTS", str(path))
    start = time.monotonic()
    evidence = dict(
        scope="request",
        source="test",
        equipment="device",
        method="allocated",
        attempt_id="a",
        start_unix_s=1,
        end_unix_s=2,
        value=1,
        unit="Wh",
    )
    call = dict(
        prompt_id="p",
        attempt_id="a",
        provider="openai",
        started=start,
        model="test",
        correct=True,
    )
    usage.request(**call, energy=evidence)
    events, _ = usage.collect(path, start, time.monotonic())
    args = SimpleNamespace(
        local_only=False, min_accuracy=1, expected_prompts=1, max_seconds=None
    )
    s = summarize(
        events,
        {"CPU": {"joules": 3600}},
        1,
        0,
        args,
        dict(price_per_kwh=1, grams_co2e_per_kwh=100),
    )
    assert s["scope_wh"] == 2 and s["led_10w_hours"] == 0.2
    assert s["local_estimates"] == dict(electricity_cost=0.001, operational_g_co2e=0.1)
    assert s["joules_per_correct"] == 7200 and s["quality_gate"] == "PASS"
    for bad in [
        dict(unit="W"),
        dict(scope="monthly"),
        dict(attempt_id="b"),
        dict(value=float("nan")),
    ]:
        with pytest.raises(ValueError):
            usage.request(**call, energy={**evidence, **bad})


def test_factors(tmp_path):
    path = tmp_path / "factors"
    path.write_text('{"price_per_kwh":3}')
    with pytest.raises(ValueError):
        factors(path)


@pytest.mark.skipif(os.name == "nt", reason="Linux sysfs names contain ':'")
@pytest.mark.parametrize("end,expected", [(2000000, 1), (1000000, None), (0, None)])
def test_counter(tmp_path, end, expected):
    p = tmp_path / "intel-rapl:0"
    p.mkdir()
    (p / "name").write_text("package-0")
    (p / "max_energy_range_uj").write_text("10000000000")
    (p / "energy_uj").write_text("1000000")
    (tmp_path / "online").write_text("0")
    topology = tmp_path / "cpu0/topology"
    topology.mkdir(parents=True)
    (topology / "physical_package_id").write_text("0")
    with SessionMeter(root=tmp_path, topology=tmp_path) as m:
        (p / "energy_uj").write_text(str(end))
    assert m.rows["CPU package-0@intel-rapl:0"]["joules"] == expected


def test_nvml_uuid_and_loss(tmp_path, monkeypatch):
    class FakeNVML:
        nvmlInit = nvmlShutdown = lambda: None
        nvmlDeviceGetHandleByUUID = nvmlDeviceGetUUID = lambda uid: uid

        def nvmlDeviceGetTotalEnergyConsumption(uid):
            if uid == "lost":
                raise RuntimeError()
            return FakeNVML.value

        value = 1000

    monkeypatch.setitem(sys.modules, "pynvml", FakeNVML)
    with SessionMeter(["second", "lost"], tmp_path) as meter:
        FakeNVML.value = 1500
    assert meter.rows["GPU second"]["joules"] == 0.5
    assert meter.rows["GPU lost"]["joules"] is None
