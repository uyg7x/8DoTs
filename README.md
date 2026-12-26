<p align="center">
  <a href="https://uyg7x.github.io/8DoTs/"><picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/8dots-static.svg">
    <img src="docs/assets/8dots.svg" width="100%" alt="8DoTs — Software energy profiler. Measure the energy behind each run.">
  </picture></a>
</p>

<p align="center">
  <a href="https://uyg7x.github.io/8DoTs/"><strong>Website</strong></a> ·
  <a href="https://www.youtube.com/watch?v=1Yq9ke75LEI"><strong>Watch the overview</strong></a> ·
  <a href="https://uyg7x.github.io/8DoTs/#install"><strong>Download &amp; install</strong></a> ·
  <a href="https://uyg7x.github.io/8DoTs/#docs"><strong>Documentation</strong></a> ·
  <a href="RELEASE_NOTES.md"><strong>Release notes</strong></a>
</p>

<p align="center">
  <a href="https://github.com/uyg7x/8DoTs/actions/workflows/dol8-gate.yml"><img alt="Build and test status on main" src="https://github.com/uyg7x/8DoTs/actions/workflows/dol8-gate.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/uyg7x/8DoTs/releases/tag/0.10.0-rc.1"><img alt="Pre-release 0.10.0 RC1" src="https://img.shields.io/badge/pre--release-0.10.0%20RC1-14786b"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-2563ad"></a>
</p>

# 8DoTs

**8DoTs helps you compare the energy, runtime and quality of software workloads.** The project is called **8DoTs** and the command you type is `dol8`. The tool profiles scripts and executables, compares two versions of a project and checks for regressions. The Python agent reporter adds AI usage, task scores and local session history.

Start with `dol8 doctor`. It tells you whether your machine exposes energy counters, a power estimate or timing alone. That distinction matters before you decide which version to ship.

> **Release guide** · [0.10.0 RC1](https://github.com/uyg7x/8DoTs/releases/tag/0.10.0-rc.1) includes the new agent reports, dashboard and baseline format. [v0.9.1](https://github.com/uyg7x/8DoTs/releases/tag/v0.9.1) is the latest stable release. The commands below target RC1.

[Why 8DoTs](#why-we-built-8dots) · [Quick start](#quick-start) · [Features](#feature-guide) · [AI reports](#ai-agent-reports) · [Dashboard](#live-dashboard) · [CI](#energy-checks-in-ci) · [Measurement](#measurement-and-validation) · [Tests](#test-results) · [FAQ](#troubleshooting) · [Contributing](#project-map-and-contributing)

## Watch the overview

<p align="center">
  <a href="https://www.youtube.com/watch?v=1Yq9ke75LEI">
    <img src="https://github.com/user-attachments/assets/55cf7bc0-60e7-4b84-91dd-d9cbaf52ec7e" width="620" alt="Watch Measure the Work, Not Just the Runtime — the original 8DoTs / DoL8 overview on YouTube">
  </a>
</p>

[▶ Watch the original 8DoTs overview on YouTube](https://www.youtube.com/watch?v=1Yq9ke75LEI) · [Explore the interactive examples](https://uyg7x.github.io/8DoTs/#output)

## Why we built 8DoTs

Two versions of a program can finish at the same time while drawing different amounts of power. A parallel implementation might draw more watts and still use fewer joules if it finishes sooner. To decide whether a change helps, you need to know the work completed, the energy used and the uncertainty in the measurement.

AI makes the comparison harder. A coding agent might answer quickly because it skipped the tests. Another might pass every test after several retries. Counting only seconds or tokens hides part of that trade-off. With 8DoTs you can keep the task fixed, score the outcome and review the resources used by each attempt.

### Who can use it?

| If you are… | A question worth testing | How to use the result |
| --- | --- | --- |
| A user or student | Which of two tools completes my usual task with less local energy? | Run the same input on one machine. Check the output and repeat before choosing. |
| A software developer | Did a new library make a batch job faster at the expense of energy? | Compare two folders and review runtime, variation and energy together. |
| An AI engineer | Does a shorter prompt still produce correct answers? | Score a fixed evaluation set. Inspect accuracy, retries, tokens and energy per correct answer when available. |
| A business or product team | Which recurring job merits optimization first? | Combine measured energy per successful job with actual job volume and a documented electricity rate. |
| A platform or sustainability team | Can we track regressions across releases? | Establish baselines on controlled runners. Retain hardware, workload and conversion assumptions with each report. |

**For planning**, multiply representative Wh per successful job by the number of jobs, then divide by 1,000 to get kWh. Multiply by the local rate for an electricity estimate or by grid intensity in gCO₂e/kWh for an operational emissions estimate. Keep cloud invoices, cooling, unmeasured equipment and hardware manufacturing outside that calculation unless separately accounted for.

## Quick start

### 1. Choose your download

The standalone Rust CLI handles native profiling without a Rust installation. The program you profile still needs its own runtime. For AI sessions, see [Python setup](#python-setup).

| Platform | RC1 download | How to choose |
| --- | --- | --- |
| macOS · Apple Silicon | [dol8-macos-arm64](https://github.com/uyg7x/8DoTs/releases/download/0.10.0-rc.1/dol8-macos-arm64) | About This Mac shows an Apple M-series chip |
| macOS · Intel | [dol8-macos-amd64](https://github.com/uyg7x/8DoTs/releases/download/0.10.0-rc.1/dol8-macos-amd64) | About This Mac shows an Intel processor |
| Linux · x86-64 | [dol8-linux-amd64](https://github.com/uyg7x/8DoTs/releases/download/0.10.0-rc.1/dol8-linux-amd64) | `uname -m` prints `x86_64` |
| Windows · x64 | [dol8-windows-amd64.exe](https://github.com/uyg7x/8DoTs/releases/download/0.10.0-rc.1/dol8-windows-amd64.exe) | Intel or AMD 64-bit Windows |

Follow the [platform installation instructions](https://uyg7x.github.io/8DoTs/#install) to verify the [SHA-256 checksums](https://github.com/uyg7x/8DoTs/releases/download/0.10.0-rc.1/checksums.txt) and put `dol8` on your PATH. Stop if the hash differs. The guide adds the CLI to the current terminal session.

**pip:** `python -m pip install dol8` installs the older [0.9.1 package](https://pypi.org/project/dol8/0.9.1/), not RC1. Its PyPI description was written before publication and still says the package is unpublished.

### 2. Check your machine

```sh
dol8 --version
dol8 doctor
```

The RC1 binary reports `dol8 0.10.0`. Read the backend line even if the environment says `READY`. A virtual machine may be ready to collect estimates while hardware counters remain inaccessible.

### 3. Run a workload

From the repository root, with Python available, run the included [CPU workload](busy.py). You can substitute a trusted executable or your own script.

```sh
dol8 run busy.py --runs 5 --json run.json
```

Open `run.json`. Look at `measurement.source`, `energy_basis`, `runs` and `partial` before comparing `mean_joules`. Use `--csv timeline.csv` to inspect the timeline.

**A real Linux VM run** produced the following [saved report](docs/assets/linux-vm-run.json). The five retained runs had a 5.67% coefficient of variation. The 120.895 J mean was a **Tier D estimate** based on CPU utilization and a power model, with an estimated idle baseline removed. It is unsuitable for a hardware budget or a claim about energy savings.

<details>
<summary>Build the CLI from source or get the example files</summary>

Clone the release tag or download the [source ZIP](https://github.com/uyg7x/8DoTs/archive/refs/tags/0.10.0-rc.1.zip). Building the native CLI requires a current stable Rust toolchain.

```sh
git clone --branch 0.10.0-rc.1 https://github.com/uyg7x/8DoTs.git
cd 8DoTs
cargo build --release --locked
./target/release/dol8 doctor
```

In Windows PowerShell, use `.\target\release\dol8.exe doctor`. For a development checkout, clone the default branch instead of pinning the release tag.

</details>

## Feature guide

| Task | Command or tool | What to inspect |
| --- | --- | --- |
| Check readiness | `dol8 doctor` | Backend availability, virtualization and available sensors |
| Profile a workload | `dol8 run busy.py --runs 5` | Samples, warmup, variation, execution failures and energy basis |
| Compare two files | `dol8 compare before.py after.py --runs 10` | Repeated measurements for two versions of the same task |
| Compare projects | `dol8 compare-folders old/ new/ --entry main.py` | Entry point, dependencies, variability and verdict |
| Watch a machine | `dol8 watch --duration 30 --out session.json` | Activity during a time window. Process attribution, where available, is approximate. |
| Check cumulative energy | `dol8 boot-energy` | Counter availability and platform limits. macOS lacks the required cumulative counter. |
| Check a baseline | `dol8 gate save run.json --out baseline.json` | Whether the run has enough valid evidence to serve as a reference |
| Evaluate AI tasks | `python -m dol8.cli agent --help` | Requests, retries, quality, timing and energy coverage |
| Browse history | `python -m dol8.cli dashboard --help` | Live device counters and comparable saved sessions |
| Validate a meter | `python -m dol8.cli verify-meter --help` | Aligned reference readings and signed percentage differences |

### Compare two versions

Run the included [old](tests/baseline/old_project/main.py) and [new](tests/baseline/new_project/main.py) fixture programs on the same machine.

```sh
dol8 compare-folders tests/baseline/old_project tests/baseline/new_project --entry main.py --runs 10 --threshold 5
```

Check that both programs produce the intended output. Hold input, machine, power mode and background activity as constant as possible. If the difference is inside the noise band, report it as inconclusive. More runs can reduce uncertainty but cannot fix mismatched hardware or inputs.

<details>
<summary>Explore the web profiler, folder utility and coding agent skill</summary>

- [Web Energy Profiler](CheckUrl/URL_8DoTs.py) runs a browser workload and collects page and network activity. Its energy path requires access to Linux RAPL. The browser host cannot measure the electricity used by a remote web server.
- [Python folder comparison](CompareFolder/compareJ.py) provides a separate comparison utility. Its options and reports differ from those of the Rust CLI.
- [Coding agent skill](dol8-skills/README.md) includes setup instructions and [command references](dol8-skills/references/commands.md) for using 8DoTs from a coding assistant.

For the web profiler, use a Python environment with the repository available and a local application you control. Replace the URL with your running application.

```sh
python -m pip install rich playwright fpdf2
python -m playwright install chromium
python CheckUrl/URL_8DoTs.py http://127.0.0.1:8000
```

</details>

## AI agent reports

### Python setup

The agent and dashboard can run from the source checkout. For a full install with the native extension, use Python 3.9+ and a Rust toolchain. From the repository root on Linux or macOS run the following.

```sh
python3 -m venv .venv
source .venv/bin/activate
python -m pip install .
python -m dol8.cli agent --help
```

In Windows PowerShell, create the environment with `py -m venv .venv` and activate it with `.\.venv\Scripts\Activate.ps1`. For NVIDIA support, install `python -m pip install ".[gpu]"`.

Both installations provide a command named `dol8`. Use `python -m dol8.cli` to select Python explicitly. The native `dol8 agent` bridge requires the matching Python package installed in its interpreter. Set `DOL8_PYTHON` to that interpreter's path if needed.

### Record your first session

Start with a local CPU-only smoke test. This runs the included script without a cloud account or model download.

```sh
python -m dol8.cli agent --local-only --cpu-only --history sessions.sqlite --json session.json --html session.html -- python busy.py
```

Open `session.html` in your browser and inspect `session.json` for automation. This script does no AI inference, so prompt and token counts should stay unknown. The test checks the reporting path. For a real model evaluation, follow the [reproducible local inference guide](examples/README.md).

### Connect an AI client

Wrap an instrumented application with the same reporter. Replace `your_agent.py` with your program and declare only the devices and services it actually uses.

```sh
python -m dol8.cli agent --history sessions.sqlite --json agent.json --html agent.html -- python your_agent.py
```

| Source | Function in [dol8.usage](dol8/usage.py) | What to pass |
| --- | --- | --- |
| OpenAI Responses | `openai_response` | Final response object |
| Anthropic Messages | `anthropic_message` | Completed message with usage |
| Gemini generateContent | `gemini_response` | Final REST JSON with usage metadata |
| Local inference or failed attempts | `request` | Unique attempt ID, logical prompt ID, timing and any known scores or counts |

For example, in an existing OpenAI client, record a completed attempt with a stable opaque prompt ID. The client, model and message come from your application.

```python
import time
from dol8.usage import openai_response

started = time.monotonic()
response = client.responses.create(model=model, input=message)
openai_response(response, prompt_id=prompt_id, started=started)
```

Use the same prompt ID across retries and a unique attempt ID for each attempt. Retries hidden inside an SDK need separate instrumentation. The adapters read usage locally. Token counts and billing data alone cannot establish provider energy.

### Read the report

- **Quality and timing** are separate decisions. Set `--expected-prompts`, `--min-accuracy` and `--max-seconds` for a scored workload. A latency limit alone cannot produce a quality pass. Missing request telemetry can fail the check.
- **CPU and GPU scope** covers shared device activity. Use `--cpu-only` to exclude GPU work and `--local-only` to exclude remote inference. For supported NVIDIA devices, pass `--gpu` with the full physical UUID from `nvidia-smi -L`. Synchronize accelerator work before exit.
- **Totals** require evidence for all declared components. A report can include Wh, equivalent hours for a 10 W bulb and joules per correct result when coverage permits. Unknown energy stays unknown.
- **Local cost and carbon** require documented electricity assumptions via `--factors`. Provider charges and lifecycle emissions are outside this estimate. See the [factor and evidence requirements](examples/README.md#instrument-a-real-agent).

**From the current Python source checkout** you can export overlapping spans with `agent --trace spans.json` and remove a saved summary with `python -m dol8.cli forget-session --history sessions.sqlite TASK_ID`. Use the task ID from the agent JSON. Delete exported files separately.

## Live dashboard

Run the dashboard in a second terminal from the same directory, using the same Python environment and history file.

```sh
python -m dol8.cli dashboard --history sessions.sqlite
```

Open [127.0.0.1:8765](http://127.0.0.1:8765). The live counters cover device activity since monitoring began. The table shows individual sessions. Filter by workload to inspect the latest comparable runs. The dashboard keeps up to 200 local summaries.

![8DoTs dashboard showing the recorded classifier sessions with accuracy, elapsed time, tokens and unavailable CPU and GPU readings](docs/assets/session-history.png)

The two centroid sessions above both scored 75%. Their elapsed times differ by 1.13 seconds. Without energy counters, the dashboard leaves the energy difference unknown.

**Privacy.** Use opaque identifiers and review reports before sharing. The agent suppresses child output and uses a temporary event file. JSON, HTML and optional SQLite history persist separately. The dashboard listens on loopback. Legacy FastAPI history is left untouched.

## Energy checks in CI

### Save a reference and compare a candidate

Run the first two commands on the reference revision. Keep the resulting baseline outside files replaced by checkout. Then run the final command on the candidate with the same workload path and inputs.

```sh
dol8 run busy.py --runs 10 --json base.json
dol8 gate save base.json --out baseline.json
dol8 run busy.py --runs 10 --gate-baseline baseline.json --threshold 5 --json candidate.json
```

Rust and Python `run` share **schema 2**, per-target baselines, a 5% default threshold and advisory behavior. Regenerate older baselines. Use one engine per experiment and match the CPU, backend, measurement domains and energy basis.

| Situation | What to do |
| --- | --- |
| Failed, timed-out or partial run | Inspect the execution trace. Fix the workload before saving a reference. |
| Fewer than two retained samples or unresolved energy | Collect valid measurements before establishing a baseline. |
| Inconclusive comparison | Check background activity and variation. Avoid declaring a winner. |
| Qualified runner with an enforcement policy | Add `--strict-gate`. A regression or refusal returns 1. Execution errors take precedence. |

### What the repository checks on pull requests

For local inference, the source checkout adds [a scored Linux CPU experiment](docs/measurement.md#scored-local-inference-on-linux). Run `python -m dol8.cli qualify-ai --help` for the reviewed revision inputs. It refuses energy comparisons when coverage or quality differs. All results are advisory pending hardware qualification.

The [paired benchmark](.github/workflows/paired.yml) runs the base and candidate Python statistics implementations against the same recorded input on one runner. It alternates the order and checks output agreement. Its result covers that workload only. Fork PRs are skipped.

```sh
python -m dol8.benchmark /path/to/base /path/to/head --pairs 4 --out paired.json
```

Use isolated checkouts of trusted revisions. Inspect the [benchmark protocol](docs/measurement.md#compare-reviewed-revisions) before interpreting the results. On the [RC1 development run](https://github.com/uyg7x/8DoTs/actions/runs/51266566991), the outputs agreed. Missing CPU counters caused the benchmark to refuse an energy verdict.

## Measurement and validation

| Source | Scope and limits |
| --- | --- |
| Linux RAPL | Package or domain counters shared across processes. Access depends on the kernel and permissions. |
| macOS `powermetrics` | The native CLI integrates sampled power when access is available. Sampling can miss brief bursts. |
| Windows Intel PCM | The native CLI needs the supported tool and driver. Confirm the selected backend with `doctor`. |
| NVIDIA NVML | The Python agent needs cumulative energy support for the selected physical GPU. Shared work affects readings. |
| Utilization × TDP | A model-based estimate. Its output depends on assumptions about the processor and workload. |
| Timing only | Use elapsed time for latency analysis. Energy remains unresolved. |

**Hardware accuracy is still under evaluation.** For independent validation, use a calibrated meter covering the same device and time interval. A whole-system wall meter includes components outside a CPU package or GPU. Follow the [meter protocol](docs/measurement.md) to build a reference file, then run the comparison.

```sh
python -m dol8.cli verify-meter session.json reference.json
```

## Test results

### Local AI evaluation

Can a small model distinguish shell commands from prose? The [classification exercise](examples/README.md) uses a pinned quantized SmolLM2-135M-Instruct model and [12 labeled lines](examples/readme.json) from an earlier README. The acceptance criteria were at least 9 correct answers within 30 seconds.

| Method and raw report | Correct | Accuracy | Quality |
| --- | ---: | ---: | --- |
| [Original prompt](examples/results/base.json) | 6/12 | 50.0% | Fail |
| [Few-shot prompt](examples/results/fewshot.json) | 8/12 | 66.7% | Fail |
| [Likelihood scoring](examples/results/likelihood.json) | 8/12 | 66.7% | Fail |
| [Nearest centroid](examples/results/centroid.json) | 9/12 | 75.0% | Pass |

The centroid method used frozen model features and 16 separate training lines. It processed 633 scored input tokens and generated no output tokens. These methods were evaluated on the same small development set. A larger independent test set is needed to estimate generalization. No hardware energy comparison was possible.

### Software checks

| Check | Observed result | Evidence |
| --- | --- | --- |
| Rust workspace | 39 tests passed locally | [Core tests](crates/dol8-core/src/tests.rs) |
| Python suite | 75 tests passed locally with the native extension and Linux CLI | [Tests](tests/) |
| Failed execution regression | Two failed executions retained zero samples and could not create a baseline | [Integration test](tests/test_workflows.py) |
| Usage and quality | Missing telemetry and provider response formats checked with offline fixtures | [Agent tests](tests/test_agent.py) and [workflow tests](tests/test_workflows.py) |
| Release build | Linux x86-64, Windows x64 and both Mac architectures built. SHA-256 checks passed. | [RC1 release workflow](https://github.com/uyg7x/8DoTs/actions/runs/51346326497) |

<details>
<summary>Run the test suite locally</summary>

From a Linux checkout, activate a virtual environment with Python and a Rust toolchain available. Building the extension in place makes it available to the source checkout.

```sh
python -m pip install maturin pytest psutil
maturin develop --release --locked
cargo test --workspace --locked
cargo build --release --locked
DOL8_BIN="$PWD/target/release/dol8" python -m pytest -q tests
```

Some integration tests require the Linux release binary. Device fixtures exercise failure handling without requiring a physical meter. Live provider calls and independent calibration are separate checks.

</details>

## Troubleshooting

**Why do I see two different `dol8` commands?** The Rust executable and the Python entry point share the same name. Use `which -a dol8` on macOS or Linux, or `Get-Command dol8 -All` in PowerShell. Run the native executable by path when testing a specific build.

**Why does the CLI show an estimate while the dashboard says unknown?** The Rust CLI can fall back to a proxy. The Python agent requires supported device counters for local joules. Check the declared scope, device IDs and permissions.

**Can an agent finish successfully with no energy reading?** Yes. Check the execution status, quality decision and energy coverage separately. A successful process does not establish that every component was measured.

**Can I use RC1 for production enforcement?** Start in advisory mode. Validate the workload, noise level and measurement source on dedicated hardware before making energy checks blocking.

## Project map and contributing

| Area | Where to start |
| --- | --- |
| Native engine and command line | [Rust workspace](crates/) |
| Python package and native extension | [dol8](dol8/) · [PyO3 extension](rust_core/) |
| Measurement methodology | [Independent validation and paired benchmarks](docs/measurement.md) |
| Agent integration | [Examples and recorded sessions](examples/) · [Coding agent skill](dol8-skills/) |
| Automation | [Workflows](.github/workflows/) · [Release notes](RELEASE_NOTES.md) |

Read [CONTRIBUTING.md](CONTRIBUTING.md) to get started. For a [bug report](https://github.com/uyg7x/8DoTs/issues), include the version, OS, CPU or GPU, `dol8 doctor` output, command and a redacted report. Hardware validation contributions are especially useful when they include reference equipment, measurement scope and repeat runs.

Released under the [MIT License](LICENSE).
