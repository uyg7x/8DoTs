"""Run every dol8 command for real and record exit codes. Usage: python tools/real_run.py BINARY LABEL"""
import json, os, shutil, signal, subprocess, sys, tempfile
from pathlib import Path

exe, label = os.path.abspath(sys.argv[1]), sys.argv[2]
root = Path(__file__).resolve().parent.parent
work = Path(tempfile.mkdtemp())
old, new = root / "tests/baseline/old_project", root / "tests/baseline/new_project"
demo = work / "demo.py"
rows = {}
sys.stdout.reconfigure(encoding="utf-8", errors="replace")

def run(name, *args, cwd=work, keep=("[tier", "tier", "energy:", "duration:", "CoV", "GATE", "delta", "gate_action", "reason", "Saved", "rror", "machine:", "[PASS]", "[WARN]", "[SKIP]", "[FAIL]", "ENVIRONMENT", "dol8 ", "passed", "Coverage", "Total", "FAILED", "uptime", "energy_joules")):
    with tempfile.TemporaryFile() as log:
        try:
            p = subprocess.Popen(args, cwd=cwd, stdin=subprocess.DEVNULL, stdout=log, stderr=log,
                                 start_new_session=os.name != "nt")
            try:
                code = p.wait(timeout=180)
            except subprocess.TimeoutExpired:
                code = "hung, stopped after 180 s"
                if os.name == "nt":
                    p.kill()
                else:
                    subprocess.run(["sudo", "-n", "pkill", "-9", "powermetrics"])
                    try:
                        os.killpg(p.pid, signal.SIGKILL)
                    except OSError:
                        pass
        except Exception as e:
            code = f"not run: {e}"
        log.seek(0)
        out = log.read().decode("utf-8", "replace")
    print(f"\n===== {name} (exit {code}) =====\n{out}", flush=True)
    lines = [l.strip() for l in out.splitlines() if any(k in l for k in keep) and "[target-out]" not in l]
    rows[name] = {"exit": code, "out": [l[:150] for l in lines[-6:]] or out.strip().splitlines()[-3:]}

run("version", exe, "--version")
run("doctor", exe, "doctor")
run("run", exe, "run", str(root / "busy.py"), "--runs", "5", "--json", "run.json")
run("compare-folders", exe, "compare-folders", str(old), str(new), "--entry", "main.py", "--runs", "7", "--threshold", "5")
shutil.copy(old / "main.py", demo)
run("baseline-run", exe, "run", "demo.py", "--runs", "7", "--json", "base.json")
run("gate-save", exe, "gate", "save", "base.json", "--out", "baseline.json")
shutil.copy(new / "main.py", demo)
run("gate-slow-strict", exe, "run", "demo.py", "--runs", "7", "--gate-baseline", "baseline.json", "--strict-gate")
load = subprocess.Popen([sys.executable, "-c", "import time\nt=time.time()\nwhile time.time()-t<8: pass"])
run("watch", exe, "watch", "--duration", "3", "--out", "watch.json")
load.wait()
if (work / "watch.json").exists():
    print((work / "watch.json").read_text()[:600])
    rows["watch"]["out"] = [(work / "watch.json").read_text()[:200]]
pipe = subprocess.Popen([exe, "doctor"], cwd=work, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
pipe.stdout.readline()
pipe.stdout.close()
err = pipe.stderr.read().decode("utf-8", "replace")
rows["closed-pipe"] = {"exit": pipe.wait(timeout=60), "out": ["panicked" if "panicked" in err else "no panic"]}
run("boot-energy", exe, "boot-energy")
py = sys.executable
run("python-agent", py, "-m", "dol8.cli", "agent", "--local-only", "--cpu-only", "--", py, str(root / "busy.py"))
os.environ["DOL8_BIN"] = exe
run("pytest", py, "-m", "pytest", "-q", "-p", "no:cacheprovider", str(root / "tests"), cwd=root)

text = json.dumps(rows, separators=(",", ":"))
for i in range(0, len(text), 3500):
    print(f"::notice title={label} {i // 3500}::{text[i:i + 3500]}")
