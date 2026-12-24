"""Run an instrumented workload and report only evidence available for its window."""

from __future__ import annotations

import argparse
import json
import math
import os
import platform
import re
import tempfile
import time
import uuid
from datetime import datetime, timezone
from pathlib import Path

from . import __version__
from .devices import SessionMeter
from .runner import TargetRunner, map_exit
from .usage import collect


def configure(commands):
    p = commands.add_parser("agent", help="Profile a local or remote AI client")
    p.set_defaults(handler=run)
    p.add_argument("--json", type=Path)
    p.add_argument("--html", type=Path)
    p.add_argument(
        "--trace", type=Path, help="Export a Chrome trace without prompt text or IDs"
    )
    p.add_argument(
        "--history", type=Path, help="Append a summary to this SQLite database"
    )
    p.add_argument("--timeout", type=float, default=600)
    g = p.add_mutually_exclusive_group()
    g.add_argument("--gpu", action="append", default=[], metavar="GPU-UUID")
    g.add_argument(
        "--cpu-only", action="store_true", help="exclude GPU from declared scope"
    )
    p.add_argument(
        "--local-only", action="store_true", help="declare no remote inference"
    )
    p.add_argument("--factors", type=Path, help="local electricity assumptions JSON")
    p.add_argument("--min-accuracy", type=float)
    p.add_argument("--max-seconds", type=float)
    p.add_argument("--expected-prompts", type=int)
    p.add_argument(
        "cmd", nargs=argparse.REMAINDER, help="-- executable [arguments ...]"
    )


def factors(path):
    if not path:
        return {}
    data = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(data, dict):
        raise ValueError("expected electricity assumptions")
    out = {}
    for key in ("region", "effective_date", "source_url"):
        if not isinstance(data.get(key), str) or not data[key].strip():
            raise ValueError(f"missing {key}")
        out[key] = data[key]
    datetime.strptime(out["effective_date"], "%Y-%m-%d")
    if not out["source_url"].startswith("https://"):
        raise ValueError("expected an HTTPS source")
    for key in ("price_per_kwh", "grams_co2e_per_kwh"):
        if key in data:
            v = data[key]
            if type(v) not in (int, float) or not math.isfinite(v) or v < 0:
                raise ValueError(f"invalid {key}")
            out[key] = v
    if "price_per_kwh" in out:
        if not re.fullmatch("[A-Z]{3}", str(data.get("currency", ""))):
            raise ValueError("expected three-letter currency")
        out["currency"] = data["currency"]
    return out


def complete_sum(values):
    return sum(values) if values and None not in values else None


def summarize(events, devices, duration, status, args, assumptions):
    calls = [e for e in events if e["kind"] == "request"]
    remote = [e for e in calls if e["provider"] != "local"]
    if remote and args.local_only:
        raise ValueError("remote calls conflict with --local-only")
    final = {}
    for call in sorted(calls, key=lambda c: c["end"]):
        final[call["prompt"]] = call
    n = len(final)
    scores = [c["correct"] if c["success"] else False for c in final.values()]
    correct = complete_sum(scores)
    expected = args.expected_prompts
    accuracy = (
        correct / (expected or n)
        if correct is not None and (not expected or n <= expected)
        else None
    )
    checks = []
    if status:
        checks.append("execution_failed")
    if args.max_seconds is not None and not n:
        checks.append("missing_request_telemetry")
    if expected and n != expected:
        checks.append("prompt_count_mismatch")
    if any(not c["success"] for c in final.values()):
        checks.append("incomplete_requests")
    if args.min_accuracy is not None and (
        accuracy is None or accuracy < args.min_accuracy
    ):
        checks.append("accuracy_missing_or_low")
    if args.max_seconds is not None and duration > args.max_seconds:
        checks.append("latency_exceeded")
    tokens = {
        k: complete_sum([c[k] for c in calls]) for k in ("input", "output", "cached")
    }
    tokens["total"] = complete_sum([tokens["input"], tokens["output"]])
    latencies = sorted(c["end"] - c["start"] for c in calls)
    local = complete_sum(
        [row["joules"] if not row.get("reason") else None for row in devices.values()]
    )
    cloud = complete_sum(
        [c["energy"]["joules"] if c["energy"] else None for c in remote]
    )
    combined = local if args.local_only else complete_sum([local, cloud])
    wh = combined / 3600 if combined is not None else None
    derived = {}
    if local is not None:
        if "price_per_kwh" in assumptions:
            derived["electricity_cost"] = local / 3600000 * assumptions["price_per_kwh"]
        if "grams_co2e_per_kwh" in assumptions:
            derived["operational_g_co2e"] = (
                local / 3600000 * assumptions["grams_co2e_per_kwh"]
            )
    tips = []
    if local is None:
        tips.append(
            "Check package counter access and GPU selection before comparing energy."
        )
    if len(calls) > n:
        tips.append(
            "Inspect repeated attempts and retry rules before increasing concurrency."
        )
    if not args.local_only and cloud is None:
        tips.append("Request per-attempt energy evidence from the provider.")
    if tokens["total"] is None:
        tips.append("Record final usage for each attempt, including failures.")
    if checks:
        tips.append(
            "Resolve execution and quality failures before comparing efficiency."
        )
    return dict(
        prompts=n or None,
        attempts=len(calls) or None,
        retries=len(calls) - n if calls else None,
        tokens=tokens,
        correct=correct,
        accuracy=accuracy,
        expected_prompts=expected,
        p95_attempt_seconds=(
            latencies[math.ceil(0.95 * len(latencies)) - 1] if latencies else None
        ),
        quality_gate=(
            "FAIL"
            if checks
            else "PASS" if args.min_accuracy is not None else "UNASSESSED"
        ),
        quality_failures=checks,
        timing_gate=(
            "UNASSESSED"
            if args.max_seconds is None
            else "FAIL" if duration > args.max_seconds or status else "PASS"
        ),
        min_accuracy=args.min_accuracy,
        max_seconds=args.max_seconds,
        local_j=local,
        provider_estimate_j=cloud,
        remote_status=(
            "excluded"
            if args.local_only
            else (
                "provider_estimate"
                if cloud is not None
                else "provider_energy_unavailable"
            )
        ),
        coverage="partial" if wh is None else "declared scope",
        scope_wh=wh,
        led_10w_hours=wh / 10 if wh is not None else None,
        joules_per_correct=(
            combined / correct
            if combined is not None and correct and not checks
            else None
        ),
        joules_per_output_token=(
            combined / tokens["output"]
            if combined is not None and tokens["output"]
            else None
        ),
        local_factors=assumptions,
        local_estimates=derived,
        recommendations=tips,
    )


def trace(events):
    """Separate tracks preserve overlapping intervals without summing their energy."""
    return {
        "traceEvents": [
            dict(
                name=e["kind"],
                cat=e.get("provider", "local"),
                ph="X",
                pid=1,
                tid=i,
                ts=round(e["start"] * 1e6),
                dur=round((e["end"] - e["start"]) * 1e6),
                args={
                    k: e[k] for k in ("success", "input", "output", "cached") if k in e
                },
            )
            for i, e in enumerate(events, 1)
        ]
    }


def run(args):
    from .agent_report import render, rows

    command = args.cmd[1:] if args.cmd[:1] == ["--"] else args.cmd
    if not command:
        raise ValueError("provide -- followed by a workload command")
    if args.min_accuracy is not None and (
        not args.expected_prompts or not 0 <= args.min_accuracy <= 1
    ):
        raise ValueError("accuracy needs --expected-prompts and a fraction in [0,1]")
    for v in (args.timeout, args.max_seconds, args.expected_prompts):
        if v is not None and (v <= 0 or not math.isfinite(v)):
            raise ValueError("limits must be finite and positive")
    if len(set(args.gpu)) != len(args.gpu) or any(
        not re.fullmatch(r"GPU-[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}", u)
        for u in args.gpu
    ):
        raise ValueError("expected distinct full physical GPU UUIDs")
    paths = [
        p.resolve()
        for p in (args.html, args.json, args.history, args.factors, args.trace)
        if p
    ]
    if len(set(paths)) != len(paths):
        raise ValueError("choose distinct report paths")
    assumptions = factors(args.factors)
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "events.jsonl"
        path.touch(mode=0o600)
        env = dict(os.environ, DOL8_EVENTS=str(path))
        with SessionMeter(args.gpu) as meter:
            timestamp = datetime.now(timezone.utc).isoformat()
            start = time.monotonic()
            result = TargetRunner().run(command, args.timeout, env=env, quiet=True)
            end = time.monotonic()
        events, metadata = collect(path, start, end)
    if args.cpu_only:
        meter.rows.pop("GPU", None)
    status = map_exit(result) or (2 if result.survivors else 0)
    summary = summarize(events, meter.rows, end - start, status, args, assumptions)
    report = dict(
        schema="dol8.agent/1",
        version=__version__,
        task_id=str(uuid.uuid4()),
        workload=metadata,
        platform=platform.system() + " " + platform.machine(),
        started_utc=timestamp,
        duration_s=end - start,
        command_offset_s=start - meter.start,
        returncode=result.returncode,
        timed_out=result.killed_by_timeout,
        execution_status=status,
        survivor_count=len(result.survivors),
        energy_basis="gross_device_counters",
        scope=dict(cpu=True, gpu=not args.cpu_only, remote=not args.local_only),
        devices=meter.rows,
        summary=summary,
        events=events,
    )
    data = json.dumps(report, allow_nan=False, indent=2)
    if args.json:
        args.json.write_text(data + "\n", encoding="utf-8")
    if args.html:
        args.html.write_text(render(report, data), encoding="utf-8")
    if args.trace:
        args.trace.write_text(
            json.dumps(trace(events), allow_nan=False) + "\n", encoding="utf-8"
        )
    if args.history:
        from .dashboard import history

        history(args.history, report)
    print("AI Agent Energy Report")
    for label, value in rows(report):
        print(f"{label}: {value}")
    for tip in summary["recommendations"]:
        print(tip)
    return status or int(summary["quality_gate"] == "FAIL")
