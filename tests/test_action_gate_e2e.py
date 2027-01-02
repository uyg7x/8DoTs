"""End-to-end replay of the Action measure-step decision using the real dolphin binary.

The Action runs `dol8 run --gate-baseline ...` without `--strict-gate`, then
decodes `.gate` from the result JSON. This test runs the real CLI and replays
that decode logic for same-speed, 3x-slower, and cross-tier baseline scenarios.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent

WORKLOAD = """\
import multiprocessing as mp
import os
import time


def burn(seconds):
    end = time.perf_counter() + seconds
    value = 0
    while time.perf_counter() < end:
        for i in range(100000):
            value += i * i
    return value


if __name__ == "__main__":
    seconds = float(os.environ.get("WORK_SECONDS", "1.0"))
    count = max(1, os.cpu_count() or 1)
    procs = [mp.Process(target=burn, args=(seconds,)) for _ in range(count)]
    for proc in procs:
        proc.start()
    for proc in procs:
        proc.join()
"""


def _find_dol8() -> Path | None:
    configured = os.environ.get("DOL8_BIN")
    if configured:
        path = Path(configured)
        if path.exists():
            return path
    for name in ("dol8.exe", "dol8"):
        candidate = ROOT / "target" / "release" / name
        if candidate.exists():
            return candidate
    return None


DOL8 = _find_dol8()
pytestmark = pytest.mark.skipif(
    DOL8 is None, reason="set DOL8_BIN or build target/release/dol8 first"
)


def replay_action(result_path: Path, cli_exit: int, *, block_on_estimate: bool = False, strict: bool = False):
    """Mirror the measure-step verdict decode in action.yml."""
    action = ""
    code = cli_exit
    messages: list[str] = []
    if code == 0:
        data = json.loads(result_path.read_text(encoding="utf-8"))
        gate = data.get("gate", {})
        verdict = gate.get("verdict", "")
        if verdict in ("PASS", "INCONCLUSIVE"):
            action = "pass"
        elif verdict == "REGRESSION":
            action = "fail"
            code = 1
        elif verdict == "ADVISORY":
            clear_regression = (
                gate.get("beyond_noise") is True
                and gate.get("delta_pct", float("-inf"))
                > gate.get("threshold_pct", float("inf"))
            )
            if clear_regression:
                if block_on_estimate:
                    messages.append(
                        "error::dol8 reported an estimate-tier regression (ADVISORY); block-on-estimate is enabled"
                    )
                    action = "fail"
                    code = 1
                else:
                    messages.append(
                        "warning::dol8 reported an estimate-tier regression (ADVISORY); treating as a warning (set block-on-estimate: true to fail)"
                    )
                    action = "advisory"
                    code = 0
            else:
                action = "pass"
                code = 0
        elif verdict == "REFUSED":
            action = "refuse"
            if strict:
                messages.append(
                    "error::dol8 refused the comparison (cross-tier/invalid); strict mode is enabled"
                )
                code = 3
            else:
                messages.append(
                    "warning::dol8 refused the comparison (cross-tier/invalid); treating as a warning (set strict: true to fail)"
                )
                code = 0
        else:
            action = "error"
            code = 2
    elif code == 3:
        action = "refuse"
        if strict:
            messages.append(
                "error::dol8 refused the comparison (cross-tier/invalid); strict mode is enabled"
            )
        else:
            messages.append(
                "warning::dol8 refused the comparison (cross-tier/invalid); treating as a warning (set strict: true to fail)"
            )
            code = 0
    else:
        action = "error"
    return action, code, messages


def _run(args: list[str], cwd: Path, env: dict[str, str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [str(DOL8), *args],
        cwd=cwd,
        env=env,
        capture_output=True,
        text=True,
        timeout=300,
    )


def _gate(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8")).get("gate", {})


def test_action_measure_step_replay_with_real_binary(tmp_path, capsys):
    workload = tmp_path / "workload.py"
    workload.write_text(WORKLOAD, encoding="utf-8")
    env = os.environ.copy()
    env["PYTHON"] = sys.executable
    env["WORK_SECONDS"] = "1.0"

    baseline_run = _run(
        ["run", "workload.py", "--runs", "3", "--no-warmup", "--json", "baseline-result.json"],
        tmp_path,
        env,
    )
    assert baseline_run.returncode == 0, baseline_run.stdout + baseline_run.stderr
    save = _run(["gate", "save", "baseline-result.json", "--out", "baseline.json"], tmp_path, env)
    assert save.returncode == 0, save.stdout + save.stderr

    # Same-speed target: on estimate tiers (Tier D) the CLI always returns
    # ADVISORY because confidence is LOW. Use a deliberately wide threshold so
    # host noise cannot turn the same-speed control into a clear regression;
    # the Action must still map ADVISORY without a clear regression to pass.
    same = _run(
        [
            "run",
            "workload.py",
            "--runs",
            "3",
            "--no-warmup",
            "--gate-baseline",
            "baseline.json",
            "--threshold",
            "1000",
            "--json",
            "same.json",
        ],
        tmp_path,
        env,
    )
    assert same.returncode == 0, same.stdout + same.stderr
    same_gate = _gate(tmp_path / "same.json")
    action, code, messages = replay_action(tmp_path / "same.json", same.returncode)
    print(
        "SAME-SPEED:",
        json.dumps(
            {
                "cli_exit": same.returncode,
                "verdict": same_gate.get("verdict"),
                "beyond_noise": same_gate.get("beyond_noise"),
                "delta_pct": same_gate.get("delta_pct"),
                "action": action,
                "action_exit": code,
                "messages": messages,
            }
        ),
    )
    assert action == "pass" and code == 0

    # Deliberately 3x slower target.
    env_slow = dict(env, WORK_SECONDS="4.5")
    slow = _run(
        [
            "run",
            "workload.py",
            "--runs",
            "2",
            "--no-warmup",
            "--gate-baseline",
            "baseline.json",
            "--threshold",
            "5",
            "--json",
            "slow.json",
        ],
        tmp_path,
        env_slow,
    )
    assert slow.returncode == 0, slow.stdout + slow.stderr
    slow_gate = _gate(tmp_path / "slow.json")
    baseline_json = json.loads((tmp_path / "baseline-result.json").read_text(encoding="utf-8"))
    slow_json = json.loads((tmp_path / "slow.json").read_text(encoding="utf-8"))
    base_duration = sum(t["duration_seconds"] for t in baseline_json["traces"]) / len(
        baseline_json["traces"]
    )
    slow_duration = sum(t["duration_seconds"] for t in slow_json["traces"]) / len(
        slow_json["traces"]
    )
    default_action, default_code, default_messages = replay_action(
        tmp_path / "slow.json", slow.returncode, block_on_estimate=False
    )
    blocked_action, blocked_code, blocked_messages = replay_action(
        tmp_path / "slow.json", slow.returncode, block_on_estimate=True
    )
    print(
        "3X-SLOWER:",
        json.dumps(
            {
                "cli_exit": slow.returncode,
                "verdict": slow_gate.get("verdict"),
                "beyond_noise": slow_gate.get("beyond_noise"),
                "delta_pct": slow_gate.get("delta_pct"),
                "duration_ratio": round(slow_duration / base_duration, 2),
                "block_on_estimate_false": {
                    "action": default_action,
                    "action_exit": default_code,
                    "messages": default_messages,
                },
                "block_on_estimate_true": {
                    "action": blocked_action,
                    "action_exit": blocked_code,
                    "messages": blocked_messages,
                },
            }
        ),
    )
    assert slow_duration >= base_duration * 2.5, (
        f"expected ~3x slower fixture, got {base_duration:.2f}s vs {slow_duration:.2f}s"
    )
    assert slow_gate.get("beyond_noise") is True
    assert slow_gate.get("delta_pct") > slow_gate.get("threshold_pct")
    assert slow_gate.get("verdict") in ("ADVISORY", "REGRESSION")
    if slow_gate.get("verdict") == "REGRESSION":
        assert default_action == "fail" and default_code == 1
    else:
        assert default_action == "advisory" and default_code == 0
        assert any(m.startswith("warning::") for m in default_messages)
    assert blocked_action == "fail" and blocked_code == 1
    assert any(m.startswith("error::") for m in blocked_messages)

    # Cross-tier baseline: alter the saved baseline's backend so the real gate
    # refuses the comparison, then replay Action strict=false and strict=true.
    baseline = json.loads((tmp_path / "baseline.json").read_text(encoding="utf-8"))
    baseline["targets"]["workload.py"]["backend"] = "linux-rapl"
    (tmp_path / "cross-baseline.json").write_text(json.dumps(baseline), encoding="utf-8")
    cross = _run(
        [
            "run",
            "workload.py",
            "--runs",
            "2",
            "--no-warmup",
            "--gate-baseline",
            "cross-baseline.json",
            "--threshold",
            "5",
            "--json",
            "cross.json",
        ],
        tmp_path,
        env,
    )
    assert cross.returncode == 0, cross.stdout + cross.stderr
    cross_gate = _gate(tmp_path / "cross.json")
    refuse_action, refuse_code, refuse_messages = replay_action(
        tmp_path / "cross.json", cross.returncode, strict=False
    )
    strict_action, strict_code, strict_messages = replay_action(
        tmp_path / "cross.json", cross.returncode, strict=True
    )
    print(
        "CROSS-TIER:",
        json.dumps(
            {
                "cli_exit": cross.returncode,
                "verdict": cross_gate.get("verdict"),
                "reason": cross_gate.get("reason"),
                "strict_false": {
                    "action": refuse_action,
                    "action_exit": refuse_code,
                    "messages": refuse_messages,
                },
                "strict_true": {
                    "action": strict_action,
                    "action_exit": strict_code,
                    "messages": strict_messages,
                },
            }
        ),
    )
    captured = capsys.readouterr().out
    print(captured, end="")
    assert cross_gate.get("verdict") == "REFUSED"
    assert refuse_action == "refuse" and refuse_code == 0
    assert any(m.startswith("warning::") for m in refuse_messages)
    assert strict_action == "refuse" and strict_code == 3
    assert any(m.startswith("error::") for m in strict_messages)
