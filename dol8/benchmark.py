"""Advisory paired runs of a fixed workload against two clean Git checkouts."""

import argparse
import hashlib
import json
import os
import statistics
import subprocess
import sys
import time
from pathlib import Path

from .devices import SessionMeter

# Run the actual statistics implementation in each checkout over one shared input.
# Loading a file by path avoids accidentally importing the installed copy.
PROGRAM = """
import json,runpy,sys
compute=runpy.run_path("dol8/stats.py")["compute_stats"]
values=json.load(sys.stdin)
for i in range(25000):
    stats=compute(values)
print(json.dumps([stats.mean,stats.stddev,stats.n]))
"""


def revision(path):
    def git(*args):
        return subprocess.check_output(
            ["git", "-C", str(path), *args], text=True
        ).strip()

    if git("status", "--porcelain", "--untracked-files=no"):
        raise ValueError(f"modified checkout: {path}")
    return git("rev-parse", "HEAD")


def trial(folder, values):
    with SessionMeter() as meter:
        started = time.monotonic()
        try:
            proc = subprocess.run(
                [sys.executable, "-I", "-B", "-c", PROGRAM],
                cwd=folder,
                env={
                    k: v
                    for k, v in os.environ.items()
                    if k in ("PATH", "SystemRoot", "LANG")
                },
                input=values,
                capture_output=True,
                timeout=60,
            )
            output = (
                hashlib.sha256(proc.stdout).hexdigest() if proc.stdout.strip() else None
            )
            code = proc.returncode
        except subprocess.TimeoutExpired:
            output, code = None, 124
        duration = time.monotonic() - started
    cpu = {name: row for name, row in meter.rows.items() if name.startswith("CPU")}
    readings = [row["joules"] for row in cpu.values()]
    total = sum(readings) if readings and None not in readings else None
    return dict(
        duration_s=duration, devices=cpu, cpu_j=total, exit=code, output_digest=output
    )


def compare(trials):
    first = trials[0]
    if not first["output_digest"] or any(
        t["exit"] or t["output_digest"] != first["output_digest"] for t in trials
    ):
        return dict(verdict="REFUSED", reason="execution failure or different output")
    rows = [t for t in trials if not t["warmup"]]
    if any(
        t["cpu_j"] is None or t["devices"].keys() != first["devices"].keys()
        for t in trials
    ):
        return dict(verdict="REFUSED", reason="missing or inconsistent CPU counters")
    means = {
        side: statistics.mean(r["cpu_j"] for r in rows if r["side"] == side)
        for side in ("base", "candidate")
    }
    return dict(
        verdict="ADVISORY",
        mean_cpu_j=means,
        delta_pct=100 * (means["candidate"] / means["base"] - 1),
        reason="unqualified device and workload",
    )


def run():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("base", type=Path)
    p.add_argument("candidate", type=Path)
    p.add_argument("--pairs", type=int, default=4)
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    if args.pairs < 2 or args.pairs % 2:
        p.error("use an even number of pairs, at least two")
    dirs = {"base": args.base, "candidate": args.candidate}
    commits = {name: revision(folder) for name, folder in dirs.items()}
    trace = json.loads(
        (args.base / "examples/results/base.json").read_text(encoding="utf8")
    )
    values = json.dumps(
        [e["end"] - e["start"] for e in trace["events"] if e["kind"] == "request"]
    ).encode()
    rows = []
    for pair in range(args.pairs + 1):
        for side in (
            ("base", "candidate") if pair == 0 or pair % 2 else ("candidate", "base")
        ):
            rows.append(
                dict(
                    pair=pair, side=side, warmup=pair == 0, **trial(dirs[side], values)
                )
            )
    if commits != {name: revision(folder) for name, folder in dirs.items()}:
        raise ValueError("checkout changed during benchmark")
    decision = compare(rows)
    report = dict(
        commits=commits,
        protocol="python-stats/1",
        python=sys.version,
        harness_sha256=hashlib.sha256(PROGRAM.encode()).hexdigest(),
        input_sha256=hashlib.sha256(values).hexdigest(),
        decision=decision,
        trials=rows,
    )
    args.out.write_text(
        json.dumps(report, indent=2, allow_nan=False) + "\n", encoding="utf8"
    )
    print(json.dumps(dict(commits=commits, decision=decision)))
    return int(
        any(
            t["exit"]
            or not t["output_digest"]
            or t["output_digest"] != rows[0]["output_digest"]
            for t in rows
        )
    )


if __name__ == "__main__":
    raise SystemExit(run())
