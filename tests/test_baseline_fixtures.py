"""Guard: baseline fixtures must agree on output and stay ~2x apart in energy."""
import json
import subprocess
import sys
from pathlib import Path

BASELINE = Path(__file__).parent / "baseline"


def _run(proj: str) -> tuple[dict, float]:
    import time
    script = BASELINE / proj / "main.py"
    start = time.perf_counter()
    proc = subprocess.run([sys.executable, str(script)], capture_output=True, text=True, timeout=120)
    elapsed = time.perf_counter() - start
    assert proc.returncode == 0, f"{proj} failed: {proc.stderr}"
    return json.loads(proc.stdout), elapsed


def test_fixtures_produce_identical_checksum():
    old, _ = _run("old_project")
    new, _ = _run("new_project")
    assert old == new, "fixtures diverged - gate demo is invalid"


def test_new_project_is_slower():
    # Best of three: a single busy moment must not fail the guard.
    old_t = min(_run("old_project")[1] for _ in range(3))
    new_t = min(_run("new_project")[1] for _ in range(3))
    assert new_t > old_t * 1.5, f"regression fixture too weak: {old_t:.2f}s vs {new_t:.2f}s"
