"""Manual, non-blocking Linux CPU trials for the pinned README classifier."""

import hashlib
import json
import math
import platform
import re
import statistics
import subprocess
import sys
import tempfile
from importlib.metadata import PackageNotFoundError, version
from pathlib import Path

from .devices import package_ids

DATASET = "d261000fa6e9724291c8bb2a6515c165df70a47815b1c2e63b8612e063ffa68d"
TRAINING = "48f6e43caa24e433de150eb0a2a517aaf90bb4d11c58a72ab536bf6755bb79f2"
MODEL = "0fab87142e3eb1fcacb881f8282e7473e62ad66920c347b81f088da6fda2da37"
TOKENIZER = "7d27c493c729a66ecefc837280b05d948b1ed50d130eebdbf911b1b36cf38ed7"
TASK = "README command classification"
PROTOCOL = "readme-cpu/1"
ROOT = Path(__file__).resolve().parents[1]


def configure(commands):
    parser = commands.add_parser(
        "qualify-ai",
        help="Run reviewed classifier revisions on a disposable Linux host",
    )
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--model-dir", type=Path, required=True)
    for side in ("base", "candidate"):
        parser.add_argument("--" + side, required=True, metavar="FULL_SHA")
        parser.add_argument(
            "--" + side + "-variant",
            default="centroid",
            choices=["base", "category", "guided", "centroid"],
        )
    parser.add_argument("--pairs", type=int, default=4)
    parser.add_argument("--out", type=Path, required=True)
    parser.set_defaults(handler=run)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def extract(repo, sha, folder):
    """Read only committed inputs. Never import a checkout's collector or use its working tree."""
    if not re.fullmatch("[0-9a-f]{40}", sha):
        raise ValueError("expected a reviewed full commit SHA")

    def git(*args):
        try:
            return subprocess.check_output(
                ["git", "--no-replace-objects", "-C", str(repo), *args]
            )
        except subprocess.CalledProcessError as exc:
            raise ValueError("missing reviewed revision or classifier files") from exc

    if git("cat-file", "-t", sha).strip() != b"commit":
        raise ValueError("expected a commit")
    for name, expected in [
        ("examples/readme.json", DATASET),
        ("CONTRIBUTING.md", TRAINING),
        ("examples/classify_readme.py", None),
    ]:
        data = git("cat-file", "blob", sha + ":" + name)
        if expected and digest(data) != expected:
            raise ValueError(f"mismatched inputs at {sha}: {name}")
        path = folder / name
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_bytes(data)
    return digest((folder / "examples/classify_readme.py").read_bytes())


def host():
    """Missing policy metadata is evidence against making a comparison."""
    cpu = Path("/sys/devices/system/cpu")
    try:
        policies = {
            p.name: {
                key: (p / key).read_text().strip()
                for key in (
                    "scaling_driver",
                    "scaling_governor",
                    "scaling_min_freq",
                    "scaling_max_freq",
                )
            }
            for p in sorted((cpu / "cpufreq").glob("policy*"))
        }
        limits = {
            str(p): int(p.read_text())
            for p in Path("/sys/class/powercap").glob(
                "*-rapl:*/constraint_*_power_limit_uw"
            )
            if p.parent.name.count(":") == 1
        }
        models = sorted(
            {
                line.split(":", 1)[1].strip()
                for line in Path("/proc/cpuinfo").read_text().splitlines()
                if line.startswith("model name")
            }
        )
        return dict(
            kernel=platform.release(),
            cpu=models,
            online=(cpu / "online").read_text().strip(),
            packages=sorted(package_ids(cpu)),
            policies=policies,
            limits=limits,
        )
    except (OSError, ValueError):
        return None


def schedule(pairs):
    if type(pairs) is not int or pairs < 2 or pairs % 2:
        raise ValueError("use an even number of pairs, at least two")
    sides = ("base", "candidate")
    for pair in range(pairs + 1):
        for side in (sides if pair == 0 or pair % 2 else sides[::-1]):
            yield pair, side


def complete_host(machine):
    if not machine or not all(
        machine.get(field)
        for field in ("kernel", "cpu", "online", "packages", "policies", "limits")
    ):
        return False
    return all(
        all(
            policy.get(key)
            for key in (
                "scaling_driver",
                "scaling_governor",
                "scaling_min_freq",
                "scaling_max_freq",
            )
        )
        for policy in machine["policies"].values()
    ) and all(positive(n) for n in machine["limits"].values())


def valid_counter(d, report):
    # Require a positive cumulative reading that brackets the whole command.
    start, end = d["start_s"], d["end_s"]
    offset = report["command_offset_s"]
    first, last = d["initial_j"], d["final_j"]
    return (
        not d["reason"]
        and d["source"] == "RAPL"
        and positive(d["joules"])
        and positive(d["range_j"])
        and all(
            type(n) in (int, float) and math.isfinite(n)
            for n in (first, last, start, end, offset)
        )
        and 0 <= first < last < d["range_j"]
        and d["joules"] == last - first
        and 0 <= start <= offset
        and end + 1e-9 >= offset + report["duration_s"]
    )


def assess(rows, pairs, prompts):
    try:
        return _assess(rows, pairs, prompts)
    except (AttributeError, ValueError, KeyError, TypeError, OverflowError):
        return dict(verdict="REFUSED", reasons=["invalid trial record"])


def _assess(rows, pairs, prompts):
    """Compare every trial, including warmups for validity. Never enforce a threshold."""
    reasons = set()
    expected = list(schedule(pairs))
    if [(row["pair"], row["side"]) for row in rows] != expected:
        return dict(verdict="REFUSED", reasons=["incomplete or out-of-order pairs"])
    reference = None
    totals = {"base": [], "candidate": []}
    for row in rows:
        report = row["report"]
        machine = row["host"]
        if not complete_host(machine) or row["stable"] is not True:
            reasons.add("missing or changed hardware or power policy")
        if (
            not report
            or type(row["exit"]) is not int
            or row["exit"]
            or row["warmup"] is not (row["pair"] == 0)
        ):
            reasons.add("execution or quality failure")
        if not report:
            continue
        info = report.get("workload") or {}
        summary = report["summary"]
        devices = report["devices"]
        calls = [e for e in report["events"] if e["kind"] == "request"]
        scores = {e["prompt"]: e["correct"] for e in calls}
        if (
            report["schema"] != "dol8.agent/1"
            or type(report["execution_status"]) is not int
            or report["execution_status"]
            or type(report["returncode"]) is not int
            or report["returncode"]
            or report["timed_out"] is not False
            or type(report["survivor_count"]) is not int
            or report["survivor_count"]
            or report["scope"] != dict(cpu=True, gpu=False, remote=False)
            or report["energy_basis"] != "gross_device_counters"
            or not positive(report["duration_s"])
            or report["duration_s"] > 30
            or summary["prompts"] != 12
            or summary["attempts"] != 12
            or summary["remote_status"] != "excluded"
            or summary["quality_gate"] != "PASS"
            or summary["quality_failures"]
            or summary["timing_gate"] != "PASS"
            or summary["expected_prompts"] != 12
            or summary["min_accuracy"] != 0.75
            or summary["max_seconds"] != 30
            or len(prompts) != 12
            or len(calls) != 12
            or scores.keys() != prompts
            or any(
                e["provider"] != "local"
                or e["success"] is not True
                or type(e["correct"]) is not bool
                for e in calls
            )
            or summary["correct"] != sum(scores.values())
            or sum(scores.values()) < 9
            or summary["accuracy"] != sum(scores.values()) / 12
        ):
            reasons.add("invalid execution, prompts or quality")
        models = sorted({e["model"] for e in calls})
        if (
            info.get("name") != TASK
            or info.get("dataset_sha256") != DATASET
            or not info.get("runtime")
            or info.get("variant") != row["variant"]
            or len(models) != 1
            or not models[0].strip()
        ):
            reasons.add("workload or model mismatch")
        domains = {
            key: (value["source"], value["range_j"]) for key, value in devices.items()
        }
        identity = (machine, domains, info.get("runtime"), models, scores)
        if reference is None:
            reference = identity
        elif reference != identity:
            reasons.add("different device, runtime, model, policy or scored answers")
        packages = {
            name.split("@")[0][4:]
            for name in devices
            if name.startswith("CPU package-")
        }
        if (
            not devices
            or len(packages) != len(devices)
            or not machine
            or packages != set(machine["packages"])
            or summary["coverage"] != "declared scope"
            or any(
                not valid_counter(d, report)
                or not any(
                    Path(path).parent.name == name.partition("@")[2]
                    for path in machine["limits"]
                )
                for name, d in devices.items()
            )
            or not positive(summary["local_j"])
            or summary["local_j"] != sum(d["joules"] for d in devices.values())
        ):
            reasons.add("missing or inconsistent CPU energy")
        elif row["pair"]:
            totals[row["side"]].append(summary["local_j"])
    if reasons:
        return dict(verdict="REFUSED", reasons=sorted(reasons))
    changes = [100 * (b / a - 1) for a, b in zip(totals["base"], totals["candidate"])]
    return dict(
        verdict="ADVISORY",
        paired_delta_pct=changes,
        median_delta_pct=statistics.median(changes),
        reasons=["unqualified error rates"],
    )


def positive(value):
    return type(value) in (int, float) and math.isfinite(value) and value > 0


def run(args):
    if sys.platform != "linux":
        raise ValueError("qualify-ai requires Linux")
    order = list(schedule(args.pairs))
    if args.out.exists():
        raise ValueError("choose a new output file for each experiment")
    for name, expected in [
        ("model_quantized.onnx", MODEL),
        ("tokenizer.json", TOKENIZER),
    ]:
        if digest((args.model_dir / name).read_bytes()) != expected:
            raise ValueError(f"unexpected {name}")
    try:
        dependencies = {
            pkg: version(pkg) for pkg in ("numpy", "onnxruntime", "tokenizers")
        }
    except PackageNotFoundError as exc:
        raise ValueError(f"install the pinned classifier dependencies: {exc}") from exc

    def harness():
        return {
            p.name: digest(p.read_bytes())
            for p in sorted(Path(__file__).parent.glob("*.py"))
        }

    trusted = harness()
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        variants = {"base": args.base_variant, "candidate": args.candidate_variant}
        commits = {"base": args.base, "candidate": args.candidate}
        scripts = {
            side: extract(args.repo, sha, root / side) for side, sha in commits.items()
        }
        data = json.loads((root / "base/examples/readme.json").read_bytes())
        prompts = {digest(str(entry["line"]).encode()) for entry in data}
        trials = []
        for pair, side in order:
            path = root / f"{pair}-{side}.json"
            # The caller must review both commits and isolate the entire machine.
            # Use the trusted collector and never add a candidate checkout to sys.path.
            cmd = [
                sys.executable,
                "-B",
                "-m",
                "dol8.cli",
                "agent",
                "--local-only",
                "--cpu-only",
                "--expected-prompts",
                "12",
                "--min-accuracy",
                "0.75",
                "--max-seconds",
                "30",
                "--timeout",
                "60",
                "--json",
                str(path),
                "--",
                sys.executable,
                "-B",
                "-c",
                "import runpy,sys; sys.argv=sys.argv[1:]; runpy.run_path(sys.argv[0],run_name='__main__')",
                str(root / side / "examples/classify_readme.py"),
                str(args.model_dir.resolve()),
                variants[side],
            ]
            before = host()
            result = subprocess.run(cmd, cwd=ROOT, stdout=subprocess.DEVNULL)
            after = host()
            if result.returncode == 130:
                raise KeyboardInterrupt
            trials.append(
                dict(
                    pair=pair,
                    side=side,
                    warmup=pair == 0,
                    variant=variants[side],
                    host=before,
                    stable=before == after,
                    exit=result.returncode,
                    report=json.loads(path.read_bytes()) if path.exists() else None,
                )
            )
        decision = assess(trials, args.pairs, prompts)
        if trusted != harness():
            decision = dict(
                verdict="REFUSED", reasons=["collector changed during trials"]
            )
        result = dict(
            schema="dol8.qualification/1",
            protocol=PROTOCOL,
            blocking=False,
            commits=commits,
            variants=variants,
            script_sha256=scripts,
            harness_sha256=trusted,
            dataset_sha256=DATASET,
            training_sha256=TRAINING,
            model_sha256=MODEL,
            tokenizer_sha256=TOKENIZER,
            dependencies=dependencies,
            python=sys.version,
            decision=decision,
            trials=trials,
        )
        with args.out.open("x", encoding="utf8") as stream:
            json.dump(result, stream, indent=2, allow_nan=False)
            stream.write("\n")
        print(json.dumps(decision))
    return 0
