
# 8DoTs

                     **Hardware-level energy profiling suite for software. Measure the work, not just the runtime.**

                                           Every program leaves a delta. Measure it.

                        > To measure time is to see the form. To measure energy is to know the truth.

                                **समय मापने से रूप दिखता है, ऊर्जा मापने से सत्य ज्ञात होता है।**

                                                **测时见形，测能知真**

```text
                                   ██████╗  ██████╗ ██╗
                                   ██╔══██╗██╔══██╗██║
                                   ██║  ██║██║  ██║██║
                                   ██║  ██║██║  ██║██║
                                   ██████╔╝╚██████╔╝██████╗
                                    ╚═════╝ ╚═════╝ ╚═════╝
                                          ██████╗
                                          ██╔═══██╗
                                          ██║   ██║
                                          ╚██████╔╝
                                          ██╔═══██╗
                                          ╚██████╔╝
```

[![CI](https://github.com/uyg7x/8DoTs/actions/workflows/dol8-gate.yml/badge.svg)](https://github.com/uyg7x/8DoTs/actions/workflows/dol8-gate.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/uyg7x/8DoTs?include_prereleases)](https://github.com/uyg7x/8DoTs/releases)
[![Rust](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org/)
[![Python](https://img.shields.io/badge/python-3.9%2B-blue.svg)](https://www.python.org/)

## AI Agent Energy Report

**Unreleased Python feature.** The [v0.9.1 download](RELEASE_NOTES.md) contains the Rust CLI. For agent reporting, run from this source checkout.

```bash
python -m dol8.cli agent --help
python -m dol8.cli agent --json session.json --html session.html -- python your_agent.py
```

[Instrument your agent and reproduce the local test](examples/README.md) · [Raw session JSON](examples/results/base.json) · [Release notes](RELEASE_NOTES.md)

The report shows each local counter, provider estimates when documented, tokens, retries, latency and quality. Missing evidence leaves energy and its 10 W LED equivalent unknown. Local electricity costs and operational carbon need explicit factors. Without instrumentation the tool cannot see prompts or usage.

**What we tested.** SmolLM2-135M-Instruct classified 12 lines from this repository. The base session processed 803 input tokens and produced 12 label tokens. It scored 6/12 and failed the 75% requirement. Two other prompts also scored 6/12. The test host exposed no CPU energy counters. These runs support no energy savings claim.

```mermaid
flowchart TD
  A[Application or agent] --> B[Python session monitor]
  B --> C[CPU package counters]
  B --> D[Selected NVIDIA GPU counters]
  B --> E[Instrumented calls and provider evidence]
  C --> F[Session report]
  D --> F
  E --> F
  F --> G[Offline HTML and JSON]
  F --> H[Optional electricity cost and carbon]
  F --> I[Recommendations]
  F --> J[CI quality checks]
```

## Table of Contents

1. [Overview](#overview)
2. [Why We Built This](#why-we-built-this)
3. [The Problems 8DoTs Solves](#the-problems-8dots-solves)
4. [Who It's For](#who-its-for)
5. [How It Works Under the Hood](#how-it-works-under-the-hood)
6. [Languages and Technologies](#languages-and-technologies)
7. [Quick Start](#quick-start)
8. [Installation](#installation)
9. [Measurement Tiers](#measurement-tiers)
10. [Pillar 1: Core Profiler](#pillar-1-core-profiler)
11. [Pillar 2: Folder Comparison Engine (A/B Testing)](#pillar-2-folder-comparison-engine-ab-testing)
12. [Pillar 3: Web Energy Profiler](#pillar-3-web-energy-profiler)
13. [CI/CD Energy Regression Gate](#cicd-energy-regression-gate)
14. [Dependency Error Advisor](#dependency-error-advisor)
15. [Understanding the Output](#understanding-the-output)
16. [Repository Structure](#repository-structure)
17. [Testing](#testing)
18. [CI/CD Workflows](#cicd-workflows)
19. [Validation Status](#validation-status)
20. [Use Cases](#use-cases)
21. [Future Vision](#future-vision)
22. [Limitations and Solutions](#limitations-and-solutions)
23. [FAQ](#faq)
24. [Contributing](#contributing)
25. [License](#license)

---

  <a href="https://www.youtube.com/watch?v=1Yq9ke75LEI">
  <img src="https://github.com/user-attachments/assets/55cf7bc0-60e7-4b84-91dd-d9cbaf52ec7e" width="600" height="338" alt="Measure the Work, Not Just the Runtime | 8DoTs / DoL8" />
</a>



## Overview

8DoTs (internally codenamed **DoL8**) is a comprehensive, hardware-level energy profiling suite designed to measure, compare, and optimize the energy consumption of software. It reads Intel and AMD RAPL (Running Average Power Limit) energy counters, Apple `powermetrics`, and Windows Intel PCM directly from the hardware, converts the counter deltas into exact joules and watts for your run, adds thermal context, and reports the results with statistical confidence labels.

Traditional profilers answer one question: **"How long did it take?"** 8DoTs answers a fundamentally different and equally important question: **"How much work did it actually do, and at what energy cost?"** These two questions produce very different answers. Two implementations of the same algorithm can finish within milliseconds of each other while one draws two or three times the power. Until now, that difference has been invisible. 8DoTs makes it measurable, repeatable, and enforceable in CI.

Every Tier A number is read straight from the silicon. The tool queries `/sys/class/powercap` on Linux, `powermetrics` on macOS, and Intel PCM on Windows, then translates the raw hardware data into:

- **Energy consumed per run**, reported in joules and kWh
- **Average and peak power draw**, reported in watts
- **Thermal context**, including CPU temperature and throttling events
- **Confidence labels** derived from multi-run statistical analysis (coefficient of variation, outlier rejection)
- **An SCI-aligned CO₂ estimate** derived from measured energy — ready for sustainability reporting

The toolkit is built around three engines (pillars), each addressing a distinct profiling need:

1. **Core Profiler** — backend energy profiling for single scripts, algorithms, and binaries
2. **Folder Comparison Engine** — A/B energy testing of entire project versions with statistical verdicts
3. **Web Energy Profiler** — frontend energy and DOM bloat analysis in a headless browser

Together they form an end-to-end energy observability pipeline: profile a single function, validate a full project refactor, and audit the energy cost your website imposes on every visitor's device.

### Choose an engine

 testing2
This repository deliberately carries **two engine generations** side by side. We refuse to pretend otherwise:

| Engine | Lives in | Ships as | Status |
| --- | --- | --- | --- |
| **Rust v0.5** | `crates/` | One standalone `dol8` binary — auto-detects the OS, zero runtime dependencies | **Current generation**, cross-platform |
 testing2
| **Python v0.4** | `dol8/` + `rust_core/` | `pip install dol8` package (Python engine + v0.4 Rust extension, abi3 wheels) | Kept for **parity verification** until the Rust engine is validated on all three platforms; also powers the web dashboard and GPU (NVML) sampling, which the Rust engine does not have yet |

| **Python v0.4** | `dol8/` + `rust_core/` | `pip install dol8` package (Python engine + v0.4 Rust extension, abi3 wheels) | Kept for **parity verification** until the Rust engine is fully hardware-validated; also powers the web dashboard and GPU (NVML) sampling, which the Rust engine does not have yet |
 main

The pip package currently ships the Python v0.4 engine — **not** the v0.5 engine. That is stated deliberately: we will not claim otherwise until it is true.

| Engine | How to use it | Scope |
| --- | --- | --- |
| Rust | Download the v0.9.1 binary or build `crates/` | Cross-platform profiling, folder comparisons and diagnostics |
| Python | Run `python -m dol8.cli` from source | Agent reporting, Linux RAPL profiling and Python gates. The classic profiler uses the PyO3 extension in `rust_core/`. |
 main

---

## Why We Built This

### Speed is not the same as efficiency

For decades, the software industry has been obsessed with one metric: speed. We constantly ask, "How fast does this code run?" Benchmarks, complexity analysis, and profiler flame graphs all revolve around time. But speed is not the same as efficiency, and conflating the two has real, measurable costs.

Imagine two cars driving to the same destination in exactly 10 minutes. Car A guzzles fuel, overheats its engine, and wears down its parts. Car B arrives just as fast, but uses half the fuel and runs perfectly cool. If we only measured arrival time, both cars would look identical. One of them is silently destroying itself and burning money on every trip.

Software is in exactly this situation. We have historically only measured the "10 minutes" (execution time), completely ignoring the hidden fuel and engine wear. Two programs can finish a task in the exact same timeframe, yet one might force the CPU to work significantly harder. This hidden inefficiency:

- **Generates excess heat**, which triggers silent thermal throttling and shortens hardware lifespan
- **Wastes electricity at scale**, inflating cloud and data-center bills in a way that no amount of runtime optimization will fix
- **Drains end-user batteries** on laptops and mobile devices, directly degrading the experience of every visitor to a bloated website
- **Adds unnecessary CO₂ emissions** to the global software carbon footprint, at a time when the tech industry is under increasing pressure to report and reduce its environmental impact

Faster code is not always greener code. A program can finish twice as fast while drawing several times the power. Conversely, a slightly slower but far more efficient implementation can win on total energy consumed — and on cloud bills, on battery life, and on heat.

### The measurement gap

Hardware has been able to report its own energy consumption for years. Intel's RAPL interface and AMD's equivalent energy counters have been built into mainstream CPUs since roughly 2012, and the Linux kernel exposes them through the `powercap` sysfs interface. macOS ships `powermetrics`, and Intel maintains PCM for Windows. Yet almost no developer has ever looked at this data. It was there, sitting in the hardware, waiting for someone to build a tool that turned raw counter deltas into something a developer could act on.

That is the gap 8DoTs fills. **You cannot optimize what you cannot measure.** 8DoTs makes the invisible visible. It transforms energy efficiency from an abstract concept into a clear, measurable metric that anyone — from a solo developer to a massive enterprise — can track, understand, and optimize. It acts as a high-precision fuel gauge and engine monitor for your software.

### Why it matters now

Software runs the modern world, and every line of code executed on a processor consumes energy. Three forces make energy-aware engineering urgent rather than optional:

1. **Scale.** A single inefficient microservice is a curiosity. That same microservice running 10,000 times a day across a fleet of 500 cloud instances is a five-figure annual cost in wasted electricity alone.
2. **Sustainability regulation.** Carbon reporting requirements, green procurement criteria, and ESG expectations are reaching the software industry. Organizations increasingly need auditable energy data, not estimates.
3. **User experience.** Battery life is a feature. Every joule your frontend wastes is battery drained from a visitor's phone and heat generated on their lap.

As systems scale, small inefficiencies compound into enormous waste. Energy-aware engineering is no longer a niche concern; it is a cost, reliability, and sustainability imperative.

---

## The Problems 8DoTs Solves

1. **Invisible Energy Costs.** Traditional profilers measure time but not energy. 8DoTs exposes the hidden metric of joules, proving that speed is not the same as efficiency and giving developers a new dimension to optimize.

2. **Silent Thermal Throttling.** Overheated processors silently reduce their frequency to manage heat, causing mysterious, intermittent performance degradation that never shows up in development. 8DoTs detects and reports these thermal events (frequency drop > 20% while ≥ 85 °C), turning "why is the server slow every afternoon?" into a measurable question.

3. **Unreliable Single-Run Measurements.** System noise, background tasks, and CPU boost states can make single-run energy measurements misleading — sometimes off by 20% or more. 8DoTs employs multi-run statistics, 3×IQR outlier rejection, and the coefficient of variation to quantify measurement confidence and tell you when a result can be trusted.

4. **No Way to Compare Implementations.** Developers refactoring for efficiency previously had no rigorous way to prove the new code was better. The Folder Comparison Engine produces a statistical verdict: exact delta percentage, combined standard deviation, and a pass/fail gate decision.

5. **Frontend Bloat.** Web applications can drain user-device batteries through unoptimized assets, and this cost is paid by visitors, not by the team that shipped the site. 8DoTs scans the DOM to identify and report specific energy-draining patterns with concrete remediation advice.

6. **Energy Regressions Reach Production.** A pull request can double a service's energy footprint while all its tests still pass. The CI/CD energy gate treats energy like test coverage: a regression that exceeds your threshold fails the build.

---

## Who It's For

### For developers

- **Catch energy regressions in CI/CD.** Compare a local candidate against a recorded baseline. Hosted CI exercises fixtures only.

- **A/B test refactors with mathematical evidence.** Compare an old version of a project against a new one in a single command and get a statistical verdict (delta percentage, combined standard deviation, confidence label) on which version is measurably more energy-efficient. No more "it feels faster."

- **Audit the frontend.** Profile any URL in a headless browser and surface the energy leaks: DOM bloat, heavy unoptimized images, excessive CSS animations, and third-party scripts. The Intelligent Advisor translates findings into specific fixes.

- **Measure what time-based profilers hide.** Traditional profilers answer "how long?" 8DoTs answers "how much work?", revealing hidden inefficiency that execution time completely misses. This opens a whole new class of optimizations: choosing algorithms that do less work, not just the same work faster.

- **Validate optimization claims.** Vendor libraries, ORM configurations, serialization formats — claims about efficiency can now be checked on your own hardware with your own workload.

### For server owners and businesses

Energy inefficiency in software is a silent budget killer at scale. 8DoTs provides a measurable return on investment (ROI):

- **Lower cloud bills.** Every run reports its energy in joules and kWh with an estimated cost, so fleet-level savings become a number you can act on rather than a vague aspiration. Energy is one of the few cloud cost levers that requires no architecture change — just better code.

- **Illustrative scenario (not a measured case study).** With stated assumptions — a data-processing microservice that runs 10,000 times a day per instance across a fleet of 500 cloud instances, and an 800-joules-per-run reduction — the arithmetic works out to roughly 405,000 kWh per year, or about $60,800 annually at $0.15/kWh. These are stated assumptions multiplied out, not measured results; run 8DoTs on your own workload to get real numbers for your fleet.

- **Sustainability reporting.** Each measurement carries an SCI-aligned CO₂ estimate derived from the measured energy — not a guess based on averages — ready to feed carbon reporting, sustainability dashboards, and science-based target tracking.

- **Green procurement and ESG.** Export auditable energy reports (TXT, Markdown, PDF) to back efficiency claims in RFPs, procurement questionnaires, and ESG conversations. Claims like "our new release is 40% more energy-efficient" become verifiable, documented facts.

- **Hardware longevity.** Less energy per unit of work means less heat, less thermal stress, and longer hardware life — further reducing total cost of ownership for on-premise fleets.

### For end users

- **Longer battery life.** Frontend optimizations (lazy loading images, reducing concurrent CSS animations, eliminating third-party script bloat) directly translate into less drain on laptops and phones. A website optimized with 8DoTs is literally gentler on its visitors' devices.

- **Cooler, quieter devices.** Efficient software generates less heat, meaning less fan noise, less thermal throttling, and a better experience on thermally constrained hardware such as thin laptops and fanless devices.

---

## How It Works Under the Hood

### The measurement pipeline

```text
detect machine → pick backend → snapshot counters → run target → snapshot again → statistics → report/gate
```

1. **Detection.** The engine identifies the OS, VM status, CPU vendor, and a TDP hint, then probes backends in priority order until it finds the best one your machine can support.

2. **Counter snapshot.** Immediately before launching the target, 8DoTs reads every available energy domain. On Linux that is `/sys/class/powercap/intel-rapl:*/energy_uj` (with `max_energy_range_uj` read for counter-wraparound math). On macOS, a `powermetrics` sampler starts reading watts at 100 ms intervals. On Windows with Intel PCM, it parses the `pcm -csv` stream.

3. **Black-box execution.** The target program runs uninstrumented — 8DoTs never modifies the code being measured. This keeps the measurement honest: what is measured is what a real user would experience. A hard timeout and full kill-tree (Unix process groups plus subreaper, Windows Job Objects) guarantee no orphan processes.

4. **Delta.** Counter backends diff the two snapshots (with wraparound handling, since RAPL counters wrap at `max_energy_range_uj`). Sampled backends integrate power over time to obtain joules. Counter backends honestly report peak = average — counters give no intra-run peak, and we refuse to invent one.

5. **Statistical validation.** For multi-run measurements, 8DoTs computes mean, standard deviation, and the coefficient of variation (CoV = σ / mean) after 3×IQR outlier rejection. A CoV under 2% earns **HIGH CONFIDENCE**, under 10% **MEDIUM**. The verdict ladder is: **refuse** (fewer than 2 samples, or all-zero energy) → **inconclusive** (delta inside the 2σ noise band) → **advisory** (below `--min-confidence`) → **fail/pass** against your threshold. Noise can never block CI; only proven regressions can.

6. **Reporting and gating.** Results render as a color-coded terminal report, or export to JSON/CSV for CI consumption. Baselines carry their measurement tier; cross-tier comparisons are refused with exit code 3 instead of producing a meaningless verdict.

### Why hardware counters — and why honesty about their absence

RAPL counters live inside the CPU itself and are updated by hardware, which makes them far more trustworthy than software estimation models. However, they are only exposed to the host operating system. Hypervisors — including the one underlying WSL2 and most cloud VMs — virtualize the hardware and hide these counters from guests. On machines without counter access, 8DoTs falls back to honest proxy tiers (see [Measurement Tiers](#measurement-tiers)) with capped confidence labels, instead of pretending to have hardware data. The `doctor` command checks what your machine can do before you waste time on it, and tells you the exact fix if Tier A is available but not enabled.

### Fair comparison methodology

Comparing two implementations fairly is harder than it sounds. CPU boost states, background daemons, and residual heat all introduce bias. The Folder Comparison Engine addresses this with three mechanisms:

- **Pre-flight thermal check.** If the CPU exceeds 60 °C before testing starts, you are warned, because a hot CPU behaves differently from a cool one.
- **Automatic cooldown.** Between the old-version runs and the new-version runs, the engine pauses for five seconds to let the CPU temperature normalize, eliminating order-dependent bias.
- **Multi-run averaging with CoV.** Each side is run multiple times and compared on means with a combined standard deviation, producing a verdict that is statistically defensible rather than anecdotal.

### Idle baseline and net energy

For sampled/estimate backends, `dol8 run` measures a 5-second idle baseline before the target and subtracts it (net = gross − idle). This matters: for I/O-bound scripts that mostly sleep, net energy near zero is the *correct* answer, not a bug. For CPU-bound work the baseline is a small correction; for mostly-idle work it prevents the machine's background draw from being attributed to your program.

### Frontend measurement

The Web Energy Profiler takes a different route because a browser page cannot be "run" like a Python script. It launches headless Chromium via Playwright, injects a custom DOM analyzer written in JavaScript, and measures the browser's CPU energy while the page renders and while it auto-clicks up to 10 interactive elements (tabs, buttons — mimicking a real user). The DOM analyzer counts energy-relevant patterns: oversized images, concurrent CSS animations, layout thrashing, third-party script weight, and more. These are combined with per-action measured energy — any action costing more than 2 J gets a screenshot — to produce findings such as "8 large image(s) found. Use responsive images" or "47 CSS animations running. Reduce or use prefers-reduced-motion."

---

## Languages and Technologies

| Component | Language / Technology | Purpose |
| --- | --- | --- |
| Core engine + CLI | **Rust** (workspace: `dol8-core`, `dol8-cli`) | Standalone `dol8` binary: OS backends, statistics, gate, dep advisor |
| Python engine | **Python 3.9+** | CLI, runner, poller, stats, FastAPI dashboard, web profiler |
| Rust extension (v0.4) | **Rust + PyO3** (maturin, abi3-py39) | Compiled `dol8_core` extension: RAPL I/O from Python |
| DOM analyzer | **JavaScript** (injected) | In-browser energy-relevant pattern detection |
| Browser automation | **Playwright** (headless Chromium) | Pillar 3 web profiling |
| Website | **HTML/CSS/JS** (hand-authored) | GitHub Pages docs site — no build step |
| Report exports | JSON, CSV, TXT, Markdown, PDF | CI consumption and auditable reports |
| OS integration | Linux udev rules, sysfs (`/sys/class/powercap`), `powermetrics`, Intel PCM | Hardware energy counter access |
| CI/CD | **GitHub Actions** | 4 workflows: tests + advisory gate, release, PyPI publish, version sync |
| Testing | Rust unit tests + Python `tests/` suite (mocked) | Cross-platform development without hardware access |

**Key hardware and statistical interfaces:**

- **Intel / AMD RAPL** — per-domain energy counters at the CPU socket level (Linux `powercap` interface)
- **Apple `powermetrics`** — sampled watts on Apple Silicon and Intel Macs (100 ms, integrated to joules)
- **Intel PCM** — RAPL MSRs via kernel driver on Windows
- **Thermal sensors** — temperature monitoring for throttling detection
- **Coefficient of Variation (CoV)** and **3×IQR outlier rejection** — statistical confidence scoring

---

## Quick Start

Five commands from install to a working CI-gate demo:

```bash
# 1. See what your machine can measure (backend, tier, exact fix if Tier A is missing)
dol8 doctor

# 2. Profile a script: 10 runs, 1 warmup, JSON export for CI
dol8 run my_script.py --runs 10 --warmup 1 --json results.json

# 3. A/B test two versions of a project with a statistical verdict
dol8 compare-folders old_version/ new_version/ --entry main.py --runs 10 --threshold 5

# 4. Watch live machine energy (optionally prorate one process on Linux)
dol8 watch
dol8 watch --attach 1234

# 5. Run the built-in regression demo — compare two fixture projects
dol8 compare-folders tests/baseline/old_project tests/baseline/new_project --runs 10 --threshold 50
```

Step 5 exercises the comparison code on repository fixtures. Output equality is testable. Energy and the verdict depend on the host.

---

## Installation

### Which do I install?

| I want... | Install |
| --- | --- |
| One binary, 3 OSes, CI energy gate — **no clone, no Python, no Rust toolchain** | **One-command installer** below, or prebuilt binary from [Releases](https://github.com/uyg7x/8DoTs/releases) |
 testing2
| Build from source today (no release needed) | `cargo install --git https://github.com/uyg7x/8DoTs --branch rust-cross-platform dol8-cli` |
 testing2
| Python API / web dashboard / GPU sampling | `pip install dol8` (v0.4 engine) — see the note below |

| Python API / web dashboard / GPU sampling | `pip install dol8` (v0.4 engine) — see the warning below |
 main

| Build from source today (no release needed) | `cargo install --git https://github.com/uyg7x/8DoTs --branch main dol8` |
| Python API and GPU sampling | See Python from source below |
 main

### One command (recommended)

The script downloads the latest release binary for your OS and architecture, **verifies the sha256 checksum before executing anything**, installs it to a standard location (`~/.local/bin` on Linux, `/usr/local/bin` on macOS — asking first if elevation is needed — `%LOCALAPPDATA%\Programs\dol8` on Windows), and then runs `dol8 doctor` so you immediately see what your machine can measure.

```bash
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/uyg7x/8DoTs/main/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://raw.githubusercontent.com/uyg7x/8DoTs/main/install.ps1 | iex
```

> [!NOTE]
 testing2
testing2
> Releases are published as **prerelease** until Windows Tier A hardware validation passes (see [Validation Status](#validation-status)). The installers work identically with prereleases.

### Prebuilt binary (manual)

Download the matching asset from [Releases](https://github.com/uyg7x/8DoTs/releases): `dol8-linux-amd64`, `dol8-macos-arm64`, `dol8-macos-amd64` or `dol8-windows-amd64.exe`, plus `checksums.txt`. Then verify it and place it on PATH:

```bash
sha256sum --ignore-missing -c checksums.txt   # macOS: grep ' dol8-macos-arm64$' checksums.txt | shasum -a 256 -c -
chmod +x dol8-linux-amd64                     # Linux/macOS only
sudo mv dol8-linux-amd64 /usr/local/bin/dol8

> Releases are published as **prerelease** until the golden hardware validation passes (see [Validation Status](#validation-status)). The installers work identically with prereleases.

> See the [release notes](RELEASE_NOTES.md) for v0.9.1 filenames and hardware validation limits.
 main

### Prebuilt binary (manual)

Download your binary and `checksums.txt` from [v0.9.1](https://github.com/uyg7x/8DoTs/releases/tag/v0.9.1). On Linux x86-64, verify the selected entry before installation.

```bash
 testing2
sha256sum -c checksums.txt        # or: certutil -hashfile dol8.exe SHA256 on Windows
chmod +x dol8-linux-x86_64        # Linux/macOS only
sudo mv dol8-linux-x86_64 /usr/local/bin/dol8
 main
```

On Windows: add the download folder to PATH via Settings → Environment Variables.

### pip (Python engine + web profiler tooling)

testing2
> [!NOTE]
> The pip package is the Python engine. Its CLI differs from the binary: it has `compare`, not `compare-folders`.

```bash
pip install dol8        # Python v0.4 engine + web profiler tooling

> [!WARNING]
> The pip package is wired for PyPI (`publish-pypi.yml`, OIDC trusted publishing — no stored tokens) but **not yet published**. Do not trust a `pip install dol8` instruction until <https://pypi.org/project/dol8/> exists; until then use the binary or the cargo path above.

```bash
pip install dol8        # Python v0.4 engine + web profiler tooling (once published)
 main
```

grep '  dol8-linux-amd64$' checksums.txt | sha256sum -c -
chmod +x dol8-linux-amd64
./dol8-linux-amd64 --version
```

### Python from source

Use `python -m dol8.cli agent --help` from the checkout. Building the native extension for classic profiling requires Rust and maturin.
 main

### Tier A one-time setup (exact measurement)

The binary auto-detects everything, but hardware-exact (Tier A) measurement needs read access to the counters:

| Platform | Tier A (EXACT) source | One-time setup |
| --- | --- | --- |
| Linux bare metal | RAPL sysfs counters (`/sys/class/powercap`) | `sudo groupadd powercap && sudo usermod -aG powercap $USER`, install [`99-dol8.rules`](99-dol8.rules), re-login |
| macOS | `powermetrics` (sampled, integrated at 100 ms) | grant passwordless sudo for `powermetrics` |
| Windows | Intel PCM (RAPL MSRs via kernel driver) | install [Intel PCM](https://github.com/intel/pcm); admin shell: `pcm-driver.exe -install` |
| VM / WSL / cloud | none — Tier D estimate or Tier E wall time | nothing; reports carry MEDIUM_PROXY / LOW_PROXY labels |
 testing2

`dol8 doctor` prints which backend was detected and exactly what to fix if Tier A is unavailable. Two honest special cases: macOS `boot-energy` **refuses** (no cumulative counter exists on Apple Silicon), and cross-tier gate comparisons are **refused with exit code 3** — no apples-to-oranges verdicts.



`dol8 doctor` prints which backend was detected and exactly what to fix if Tier A is unavailable. Two honest special cases: macOS `boot-energy` **refuses** (no cumulative counter exists on Apple Silicon), and cross-tier gate comparisons are **refused with exit code 3** — no apples-to-oranges verdicts.

 main
### Build from source (developers)

**Rust engine** (any OS; Rust 1.75+):

```bash
git clone https://github.com/uyg7x/8DoTs.git && cd 8DoTs
cargo build --release --workspace     # → target/release/dol8
```

On Windows, WSL2 builds a real Linux binary with the same command — handy for testing the Linux backend without a second machine.

**Python engine + Rust extension** (for the dashboard, web profiler, GPU sampling):

```bash
python3 -m venv .venv && source .venv/bin/activate   # Windows: .venv\Scripts\Activate.ps1
pip install --upgrade pip maturin
maturin develop --release
pip install -e .
```

**RAPL permissions (crucial on Linux):** the shipped [`99-dol8.rules`](99-dol8.rules) grants read access (0640) to RAPL counters for a `powercap` group — least privilege, read-only:

```bash
sudo groupadd powercap
sudo usermod -aG powercap "$USER"   # log out and back in afterwards
sudo cp 99-dol8.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

### Dependencies (pip engine extras)

| Dependency | Required for | How installed |
| --- | --- | --- |
| Rust toolchain + maturin | Building the `dol8_core` extension (mandatory for the Python engine) | rustup + `pip install maturin` |
| psutil | Core engine process sampling | Declared dependency, automatic |
| rich, playwright, fpdf2 | Pillar 3 web profiler | Manual — see Pillar 3 |
 testing2
| fastapi, uvicorn | Web dashboard | Manual — `dol8/dashboard.py` |

| fastapi, uvicorn | Web dashboard | Manual — see [More Commands](#more-dol8-commands) |
 main
| numpy | `calibrate.py` (Tier D calibration, Linux only) | Manual |
| pytest | Running the `tests/` suite | `pip install pytest` |

---

## Measurement Tiers

8DoTs never fabricates hardware data. Before every measurement it detects what the machine can actually provide and selects the best available tier:

| Tier | Label | Mechanism | Environment | Confidence ceiling |
| --- | --- | --- | --- | --- |
| **A** | EXACT | RAPL sysfs (Linux) / `powermetrics` (macOS) / Intel PCM (Windows) | bare metal, sudo Mac, PCM Windows | Highest — hardware counters |
| **B** | HIGH_PROXY | IPMI / Redfish (BMC) | bare-metal cloud hosts | Reserved — detected but **not implemented**; never claimed |
| **D** | MEDIUM_PROXY | `perf` counters (Linux feature-gated) or utilization × TDP × frequency ratio | CI runners, VMs, Windows without PCM | Capped below Tier A |
| **E** | LOW_PROXY | honest zero-joules wall-clock | last resort | Capped below Tier D |

How this behaves in practice:

- On bare-metal Linux with RAPL, a sudo Mac, or Windows with PCM, you get Tier A — the numbers in this README's methodology sections.
- On VMs or CI runners without counter access, the engine degrades to Tier D or E and the confidence label reflects the proxy — **a Tier E result can never masquerade as a hardware measurement.**
- The Folder Comparison Engine checks both sides before comparing: different tiers → **refused, exit code 3**.
- To recalibrate Tier D coefficients on your own hardware, run `calibrate.py` (Linux, numpy): 12 distinct workloads under a simultaneous perf+RAPL run, least-squares regression into `dol8/calibration.json`.

---

## Pillar 1: Core Profiler

**What it is:** a high-resolution, multi-run profiler for any executable process — Python scripts, compiled binaries, or wrapped commands. It measures energy, power, and thermal impact with statistical confidence scoring.

**When to use it:** when you need the energy footprint of a single script, algorithm, or backend microservice. Typical scenarios: comparing two sorting implementations, validating the energy cost of a library upgrade, or establishing a baseline for a service before refactoring.

**Installation:** no additional dependencies beyond the binary itself.

### How to Use

```bash
# Basic single run
dol8 run my_script.py

# Professional run: ten runs, one warmup, JSON export for CI/CD
dol8 run my_script.py --runs 10 --warmup 1 --json results.json

# Multi-target sequential scan with CSV timeline export
dol8 run a.py b.py c.py --csv timeline.csv

# Cost + SCI-aligned CO2 per run
dol8 run my_script.py --price 0.15 --grid-factor 475
```

**Why multiple runs?** A single execution can be skewed by background operating-system noise — sometimes by 20% or more. Multiple runs (never below 5 for anything you act on) let the engine compute the coefficient of variation. CoV under 2% earns **HIGH CONFIDENCE**; under 10% **MEDIUM**. A high CoV is itself useful information: the machine is too noisy to trust — close applications, stop background services, or raise the run count.
 testing2

**Why a warmup run?** Modern CPUs boost aggressively on sudden load, which inflates early measurements. A warmup absorbs this transient so measured runs reflect steady-state behavior.



**Why a warmup run?** Modern CPUs boost aggressively on sudden load, which inflates early measurements. A warmup absorbs this transient so measured runs reflect steady-state behavior.

 main
**Honest accounting:** a 5-second idle baseline is subtracted (net = gross − idle), and failed runs report the **joules wasted producing nothing** in the JSON diagnostics.

---

## Pillar 2: Folder Comparison Engine (A/B Testing)

**What it is:** an enterprise-grade A/B testing tool for entire project directories, using black-box measurement with automatic thermal normalization to produce statistically valid comparisons.

**When to use it:** when you have refactored an entire project (`old_version/` vs `new_version/`) and need mathematical evidence that the new codebase is measurably better. It answers the question stakeholders actually ask: "Is the new version better, and by how much?"

### How to Use

```bash
# Rust engine (recommended)
dol8 compare-folders old_version/ new_version/ --entry main.py --runs 10 --threshold 5

# Python engine (same methodology, CI-oriented exit codes 0/1/2/3)
python CompareFolder/compareJ.py old_version/ new_version/ --entry main.py --runs 10
```

> [!NOTE]
> The default is `--runs 10`, and you should not go below 5 — fewer runs cannot separate signal from system noise.

**How it works under the hood:**

1. **Dependency preflight.** Both folders are scanned for imports/requires before anything runs. A side missing a dependency is marked `"invalid": "missing_dependency"` with the exact fix — a missing library is a definite answer, never an energy "inconclusive."
2. **Pre-flight thermal check.** CPU temperature above 60 °C triggers a warning; a hot CPU behaves differently from a cool one.
3. **Test old.** Enters `old_version/`, runs the entry file `--runs` times, measures energy per run.
4. **CPU cooldown.** A five-second pause normalizes temperature, eliminating order-dependent bias.
5. **Test new + verdict.** Same measurement, then the statistical verdict.

See [Testing](#testing) for fixture checks. No fixed energy ratio is expected.

**Reading the verdict:**

- **delta / delta_pct** — the signed difference in mean energy between old and new. Negative means the new version consumes less (good).
- **combined_stddev** — pooled uncertainty of the comparison; the verdict is inconclusive when the delta falls inside the 2σ noise band. By design: *8DoTs refuses to lie about what it measured.*
- **confidence** — min(tier ceiling, measured stability). On estimate tiers it is capped below what hardware counters would earn.
- **gate_action / threshold** — pass, or fail when the regression exceeds your threshold (default 5%).

---

## Pillar 3: Web Energy Profiler

**What it is:** headless-browser automation with JavaScript injection. It measures frontend energy per user action, scans the DOM for bloat, and calculates real-world cost and CO₂.

**When to use it:** when you want to measure the battery drain of HTML/CSS/JavaScript websites or find out why your frontend is draining user devices. Ideal for landing pages, dashboards, and any site where mobile traffic matters.

**Installation:** on top of the pip engine:

```bash
python -m pip install rich playwright fpdf2
sudo playwright install-deps chromium
playwright install chromium
```

### How to Use

```bash
# Run the interactive web profiler
python CheckUrl/URL_8DoTs.py
```

> [!WARNING]
> The auto-explorer clicks up to 10 interactive elements. Only run against localhost or read-only staging — never a production site with forms, logouts, or purchases.

**Workflow:**

1. Prompts for a URL, such as `http://localhost:3000`.
2. Launches headless Chromium and injects the custom DOM analyzer.
3. Discovers and clicks interactive elements (tabs, buttons), mimicking a real user.
4. Generates a color-coded terminal report and saves `.txt`, `.md`, and `.pdf` files.
5. **Intelligent Advisor:** highlights specific issues — "8 large image(s) found. Use responsive images", "47 CSS animations running. Reduce or use prefers-reduced-motion" — and screenshots any action costing > 2 J.
testing2

**Why it matters for business:** frontend energy is paid by your visitors, not by you — and they repay you with shorter sessions, higher bounce rates, and worse search rankings. The profiler converts abstract "performance" into joules per session, connecting engineering work directly to user experience.

---

## AI Agent Skill

`skills/dol8-energy/` lets AI coding agents measure and compare code energy. See its [README](skills/dol8-energy/README.md).


**Why it matters for business:** frontend energy is paid by your visitors, not by you — and they repay you with shorter sessions, higher bounce rates, and worse search rankings. The profiler converts abstract "performance" into joules per session, connecting engineering work directly to user experience.
 main

---

## CI/CD Energy Regression Gate

The hosted [workflow](.github/workflows/dol8-gate.yml) runs correctness checks and a folder fixture demonstration. It does not measure the energy impact of a pull request.

For a local Python comparison on the same dedicated Linux machine, run the first two commands on the base revision and the third on the candidate. Keep workload paths, inputs, device configuration and power settings unchanged.

```bash
python -m dol8.cli run my_script.py --runs 10 --json results.json
python -m dol8.cli gate save results.json --out baseline.json
python -m dol8.cli run my_script.py --runs 10 --gate-baseline baseline.json --json candidate.json
```

 testing2
testing2
2. Add the energy gate workflow to your repository, pointing at the baseline file and your threshold (`dol8 run --gate-baseline` defaults to 15%; `compare-folders` defaults to 5%).

2. Add the energy gate workflow to your repository, pointing at the baseline file and your threshold (default 5% for `dol8 run --gate-baseline`).
 main
3. Every subsequent pull request is measured against the baseline. A regression beyond the threshold fails the check, with the verdict output posted to the PR.

Schema 2 uses the exact target argument as its workload ID. Supply multiple targets together before the flags. Regenerate older baselines because they lack provenance. Each target needs two or more retained runs, matching CPU, backend, domains and energy basis. Reports include gross RAPL energy, idle subtraction and signed residuals. GPU samples are excluded from these totals.
 main

The default is advisory. Read the per-target JSON `gate` and terminal reason. Invalid evidence yields REFUSED, low confidence yields ADVISORY and changes within combined noise yield INCONCLUSIVE. Eligible increases above 5% (configurable with `--threshold`) yield REGRESSION, otherwise PASS. Opting into `--strict-gate` returns 1 for REFUSED or REGRESSION. Execution errors still take precedence. Qualify the hardware and workload before enabling enforcement. See #58 for remaining validation.

---

## Dependency Error Advisor

Large projects fail at runtime on missing libraries — after burning energy getting there. `dol8 run` and `dol8 compare-folders` scan the target's imports **before** measuring (`--check-deps`, on by default) and name the exact fix from an embedded 32-entry database (shared between the Rust and Python engines; extend or replace with the `DOL8_FIXMAP` environment variable):

```text
MISSING: pandas -> fix: pip install pandas (source: pypi.org/project/pandas)
```

If the database doesn't know a package, 8DoTs says so and gives you a search link — it never invents an install command:

```text
MISSING: somepkg -> not in fix database - search: https://pypi.org/search/?q=somepkg
```

A near-miss name gets a Levenshtein "did you mean" suggestion **plus a typosquatting warning**; nothing is ever auto-installed, so you stay in control of your supply chain.

If a target still fails at runtime (an import hidden inside a function, a DLL problem, a missing system library), the advisor parses the child's stderr and diagnoses it — Python `ModuleNotFoundError`, Node `Cannot find module`, Rust `E0432`, Java `NoClassDefFoundError`, and generic loader errors. Failed runs also report the joules they wasted producing nothing, in the JSON report's `diagnostics` array:

```json
"diagnostics": [{
  "error_type": "ModuleNotFoundError",
  "missing": "pandas",
  "suggested_fix": "pip install pandas",
  "fix_source": "pypi.org/project/pandas",
  "confidence": "EXACT",
  "wasted_energy_j": 3.42
}]
```

Disable the preflight with `--no-check-deps`.

---

## Understanding the Output

8DoTs reports share a consistent vocabulary:

| Term | Meaning |
| --- | --- |
| **Joules (J)** | Total energy consumed by the run. The primary metric. |
| **kWh** | Energy in kilowatt-hours — translates measurements into electricity cost. |
| **Watts (W)** | Power draw: average and peak — how hard the CPU worked, not just how long. |
| **CoV** | Coefficient of variation across runs. ≤ 2% HIGH, ≤ 10% MEDIUM; above that, noise dominates. |
| **Delta (%)** | Signed percentage difference between two implementations. Negative is an improvement. |
| **Confidence** | min(tier ceiling, measured stability) — a proxy result can never claim EXACT. |
| **Tier** | Which measurement mechanism produced the number (A/B/D/E). |
| **gate_action** | The pass/fail/advisory/refuse decision used by CI/CD. |
| **CO₂ estimate** | An SCI-aligned figure derived from measured energy with stated grid factors — not an average-based guess. |

---

## Repository Structure

```text
8DoTs/                                (branch: main)
│
├── Cargo.toml / Cargo.lock        Rust workspace v0.9.1 (members: dol8-core, dol8-cli)
├── pyproject.toml                 Python package config (pip, maturin, entrypoint)
├── README.md / CONTRIBUTING.md    You are here / contribution guidelines
 testing2
 testing2

├── TESTING.md                     10-minute hardware verification checklist
 main

├── RELEASE_NOTES.md               Asset list and unreleased changes
 main
├── LICENSE                        MIT
├── .gitignore                     deduped; ignores *.exe/*.pyd/*.pdb/target-next//*_result.json
├── 99-dol8.rules                  udev rule: powercap group reads RAPL counters
├── busy.py                        5-line CPU-bound smoke-test workload
├── calibrate.py                   Tier D calibration (perf+RAPL regression, 12 workloads)
├── install.sh                     Linux/macOS installer (sha256-verify-before-run)
├── install.ps1                    Windows installer (sha256-verify-before-run)
│
├── crates/                        ★ RUST ENGINE (current generation)
│   ├── dol8-cli/
│   │   └── src/main.rs            the `dol8` binary: run, compare, compare-folders,
│   │                              watch, boot-energy, doctor, gate save (exit 0/1/2/3)
│   └── dol8-core/
│       ├── src/backend/           ★ the OS energy backends
│       │   ├── linux.rs           Tier A: RAPL sysfs (Intel + AMD)
│       │   ├── macos.rs           Tier A: powermetrics sampler
│       │   ├── windows.rs         Tier A: Intel PCM | Tier D: NT util×TDP estimate
│       │   ├── estimate.rs        Tier D: /proc/stat | Tier E: wall-time (honest zero J)
│       │   └── perf.rs            Tier D Linux: perf stat proxy (feature-gated)
│       ├── detect.rs              OS + VM + backend detection, tier selection
│       ├── meter.rs               snapshot → integrate → delta (wraparound math)
│       ├── runner.rs              child spawn, timeout, kill-tree (jobs/subreaper)
│       ├── stats.rs               3×IQR outliers, CoV, confidence, verdict ladder
│       ├── compare.rs             compare-folders A/B engine
│       ├── gate.rs                CI baselines, cross-tier refusal, boot-energy
│       ├── deps.rs                Dependency Error Advisor + fixmap.json
│       ├── thermal.rs / watch.rs / doctor.rs / report.rs
│       └── tests.rs               28 unit tests (CI: 3 OSes)
│
├── rust_core/                     RUST PyO3 EXTENSION for the Python engine (maturin, abi3-py39)
│   └── src/                       RaplReader: RAPL sysfs I/O + wrap math → Python
│
├── dol8/                          ★ PYTHON ENGINE (pip package)
│   ├── cli.py                     unified CLI (run/compare/watch/boot-energy/doctor/gate)
│   ├── rapl.py                    RAPL façade over the Rust extension
│   ├── runner.py                  TargetRunner + PowerProfiler context manager
│   ├── poller.py                  10 Hz sampler, throttle detection, GPU via NVML
│   ├── stats.py                   statistics layer (mirrors the Rust logic)
│   ├── capabilities.py            tier detection A/B/D/E
│   ├── report.py / gate.py / compare.py / watch.py / thermal.py / doctor.py
│   ├── dashboard.py               FastAPI + SQLite live dashboard (127.0.0.1:8000)
│   └── data/fixmap.json           32-entry package→fix database (shared with Rust deps.rs)
│
├── CompareFolder/
│   └── compareJ.py                Pillar 2 — Python A/B engine (CI exit codes 0/1/2/3)
│
├── CheckUrl/
│   └── URL_8DoTs.py               Pillar 3 — Playwright web energy profiler
│
├── tests/                         mocked suite (runs on any OS)
│   ├── test_stats.py              outliers, confidence tiers, verdicts
│   ├── test_rapl_math.py          RAPL wraparound + vendor summation (mirrors Rust math)
│   ├── test_fail_closed.py        all-zero/empty/single-sample must refuse
│   └── baseline/                  CI-gate demo fixtures
│       ├── old_project/main.py    efficient reference implementation
│       └── new_project/main.py    identical output, additional work
│
├── docs/                          GitHub Pages site (hand-authored, no build step)
│   ├── index.html                 home / features / docs / install views
│   ├── features/                  6 feature pages
│   └── assets/                    content-hashed CSS, JS
│
└── .github/workflows/
    ├── dol8-gate.yml              cargo test (3 OSes) + advisory energy gate
    ├── release.yml                v* tags → 4 binaries + sha256 → prerelease
    ├── publish-pypi.yml           maturin abi3 wheels → PyPI (OIDC trusted publishing)
    └── version-sync.yml           fails if Cargo/pyproject/__init__ versions disagree
```

The compiled `dol8_core` extension is built from `rust_core/` during installation and placed inside `dol8/` — it is never committed. Runtime outputs (`result.json`, CSVs, reports) are gitignored; if you publish benchmark results, commit the actual report files so others can verify them.

---

## Testing

 testing2
- **Rust:** 28 unit tests in `crates/dol8-core/src/tests.rs`, run on Linux / macOS / Windows in CI.
- **Python (mocked, any OS):**
  - `test_stats.py` — outliers, confidence tiers, verdict ladder
  - `test_rapl_math.py` — wraparound math reference model (real-Rust cases skip if the extension isn't built)
  - `test_fail_closed.py` — **the honesty guarantee**: all-zero / empty / single-sample inputs must *refuse*; Tier B is never claimed
- **Baseline fixtures:** `tests/baseline/old_project` vs `new_project` — bit-identical output, deliberate ~2× energy regression. Verified on real hardware: **+105.65%** delta, conclusive FAIL at a 50% threshold.
 testing2


[`TESTING.md`](TESTING.md) is the 10-minute, checkbox-by-checkbox "works on my machine" checklist — doctor, one run, a comparison, the gate, and the Dependency Error Advisor — with expected output pasted in.
 main

```bash
cargo test --workspace --locked
python -m pip install pytest
python -m pytest -q tests
```

Python tests cover statistics, failed runs, multi-target baselines, domain tracking, agent usage and coverage. Three native tests skip without the PyO3 extension. Counter and provider fixtures exercise accounting only. The [local model exercise](examples/README.md) records actual inference results separately.
 main

---

## CI/CD Workflows

| Workflow | Trigger | What it does |
| --- | --- | --- |
| [`dol8-gate.yml`](.github/workflows/dol8-gate.yml) | PR / push | `cargo test` on a 3-OS matrix + Python tests and a fixture smoke test |
| [`release.yml`](.github/workflows/release.yml) | `v*` tags | builds 4 release binaries + sha256 checksums, publishes a GitHub **prerelease** |
| [`publish-pypi.yml`](.github/workflows/publish-pypi.yml) | release | maturin abi3 wheels → PyPI via OIDC trusted publishing (no stored tokens) |
| [`version-sync.yml`](.github/workflows/version-sync.yml) | PR | fails the build if Cargo / pyproject / `__init__` versions disagree |
 testing2

---

## Validation Status

Stated plainly, because overselling measurement is the one thing this project refuses to do:



---

## Validation Status

Stated plainly, because overselling measurement is the one thing this project refuses to do:

 main
| Platform | Status |
| --- | --- |
| Windows (Tier D estimate) | **Tested by the developer**; CI green |
| Windows (Tier A, Intel PCM) | Compiles in CI; hardware validation pending (target ±5% vs PCM's own counter) |
 testing2
| Linux bare metal (Tier A, RAPL) | **Validated by the developer** |
| macOS (Tier A, powermetrics) | **Validated by the developer** |

Linux and macOS validation is complete. Windows Tier A (Intel PCM) is still pending, so releases remain marked **prerelease**.

| Linux bare metal (Tier A, RAPL) | Compiles in CI; **not yet hardware-validated** — golden test pending (target ±2% vs raw counters) |
| macOS (Tier A, powermetrics) | Compiles in CI; **not yet hardware-validated** — golden test pending (target ±10%) |

 testing2
Until those golden tests pass, treat Linux/macOS Tier A numbers as prerelease. Releases are marked **prerelease** for exactly this reason, and [`TESTING.md`](TESTING.md) contains the full validation procedure.
 main

Treat energy accuracy as unqualified until matched hardware tests are published. A GitHub release label does not certify a backend.
 main

---

## Use Cases

- **Algorithm selection.** Compare sorting, parsing, or compression implementations on real hardware and pick the one that does the least work — not just the best Big-O on paper.
- **Dependency upgrades.** Prove that upgrading a library reduced (or did not increase) energy per request before rolling it out fleet-wide.
- **Refactor validation.** Quantify the energy savings of a caching layer, a query optimization, or a batching change.
- **Capacity planning.** Convert measured joules-per-request into fleet-level electricity cost and right-size instances with real data.
- **Frontend audits.** Find and fix the images, animations, and scripts that drain your mobile visitors' batteries.
- **Green claims with evidence.** Attach measured energy deltas to release notes and ESG reports instead of unverifiable assertions.
- **Code review culture.** Add joules-per-run to your team's definition of done, alongside milliseconds and memory.

---

## Future Vision

As software systems grow, so does their computational carbon footprint. 8DoTs is building toward a future where energy efficiency is a first-class citizen in software quality assurance. What is genuinely next:
 testing2

1. **Windows hardware validation.** Completing the Windows Intel PCM golden test (±5%).

2. **Expanded hardware support.** GPU and accelerator energy profiling (the Python poller already samples NVIDIA GPUs via NVML; the Rust engine will follow), where energy per training run is becoming a primary cost and sustainability metric.

3. **Enhanced resource tracking.** Correlating energy spikes with file I/O and memory-allocation patterns to complete the picture of resource-aware profiling.

4. **One CLI everywhere.** Bringing the pip package and the standalone binary to the same commands.


1. **Hardware validation.** Completing the golden tests (Linux RAPL ±2%, macOS powermetrics ±10%, Windows PCM ±5%) so Tier A numbers on all three platforms earn the EXACT label without a prerelease caveat.

2. **Expanded hardware support.** GPU and accelerator energy profiling (the Python poller already samples NVIDIA GPUs via NVML; the Rust engine will follow), where energy per training run is becoming a primary cost and sustainability metric.

3. **Enhanced resource tracking.** Correlating energy spikes with file I/O and memory-allocation patterns to complete the picture of resource-aware profiling.

4. **PyPI distribution.** Publishing prebuilt abi3 wheels so `pip install dol8` works without a Rust toolchain.
 main

---

## Limitations and Solutions

We believe in transparent engineering. Below are the current limitations and the practical solutions implemented or recommended.

| Limitation | Impact | The 8DoTs Solution |
| --- | --- | --- |
| **RAPL needs bare metal** | Windows/macOS don't expose RAPL via powercap; VMs and WSL2 hide it behind the hypervisor | Honest proxy tiers (perf counters, util×TDP) with capped confidence labels; `doctor` tells you your tier before you start; mocked test suite develops on any OS |
| **Cross-tier comparisons** | Comparing Tier A against a Tier D proxy produces a meaningless verdict | Refused outright — exit code 3 |
| **Thermal throttling** | Overheated CPUs slow down, inflating energy metrics | Pre-flight thermal check + automatic 5 s cooldown between sides in comparisons |
| **Socket-level counters** | RAPL measures the whole socket, not one process | `dol8 watch --attach PID` prorates on Linux; run on a dedicated idle machine; multi-run averaging |
| **Frontend vs. backend** | HTML/CSS can't be "run" like a script | Pillar 3: headless browser + DOM analyzer + per-action energy |
| **Short scripts on estimate tiers** | A script under ~100 ms reads near zero on Tier D — one sample tick is below idle-noise floor | Honest answer, not a bug: use CPU-bound workloads (`busy.py`), more `--runs`, or measure on Tier A; net = gross − idle keeps sleeping scripts honest |
 testing2
| **Comparison with 0 J samples** | Can report `inconclusive: true` together with `gate_action: pass` and exit code 0 | Check `inconclusive` in CI; make each run last 1–2 seconds |

 main
| **GPU support** | The Rust engine has no GPU backend | Python `poller.py` samples NVML; the Rust `gpu` feature is declared and planned |
| **Tier D calibration** | Generic coefficients fit every machine imperfectly | `calibrate.py` fits your own hardware (Linux, numpy) |
| **CO₂ estimation** | Grid carbon intensity varies by region and time | SCI-aligned estimate from *measured* energy with clearly stated grid factors — apply your own |
| **Measurement uncertainty** | Noisy results tempt tools to hide uncertainty | Reported openly: high CoV, inconclusive verdicts, and refused comparisons are first-class outputs, never smoothed over |

---

## FAQ

**Why does 8DoTs prefer Linux bare metal?**

RAPL energy counters are hardware registers inside Intel and AMD CPUs. The Linux kernel exposes them via `/sys/class/powercap`, but hypervisors (VMs, WSL2, most cloud instances) intercept and hide this interface from guests. Rather than fabricate numbers, 8DoTs degrades to an honest proxy tier with capped confidence labels, and `doctor` tells you which tier your machine qualifies for — plus the exact fix — before you start.

**Can I profile code written in languages other than Python?**

Yes — anything that runs as an executable process. Measurement happens at the hardware counter level, not by code instrumentation, so the target language doesn't matter. The runner executes `.py` files and executables directly; for languages without a direct entry point, wrap the command: `dol8 run bash -c 'java App'` or `dol8 run bash -c './a.out'`.

**How accurate are the measurements?**

On Tier A, energy figures come directly from the CPU's own counters — the same source Intel's own power analysis tools use. Accuracy of *comparisons* is further protected by multi-run averaging, 3×IQR outlier rejection, CoV confidence labels, thermal pre-checks, and automatic cooldowns. On proxy tiers, the confidence label is capped so a proxy result can never be mistaken for a hardware measurement. The one derived number is CO₂ — an estimation from measured energy using stated grid-carbon assumptions.

**What does "refuses to lie about what it measured" mean?**

When measurement noise is too large relative to a delta, 8DoTs reports *inconclusive* instead of declaring a winner. When two measurements come from different tiers, the comparison is *refused* (exit code 3). Empty, zero, or single-sample inputs *refuse* rather than fabricate an average. And on noisy shared CI runners, the gate *advises* rather than blocks — only proven regressions can fail a build.

**My CoV is high. What should I do?**

Close browsers and background applications, stop unneeded services, ensure the machine is cool and on AC power, and increase `--runs` (never below 5). If CoV remains high, another process is consuming CPU — find it with `top`/`Task Manager`, or move profiling to a dedicated machine.

**Is it safe to apply the udev rule?**

Yes. The shipped `99-dol8.rules` grants read access (0640) to RAPL counters for members of the `powercap` group only. 8DoTs only ever reads counters — it never writes to them. Group-scoped access follows the principle of least privilege.

**Windows user here — what do I download?**

 testing2
 testing2
`dol8-windows-amd64.exe` from [Releases](https://github.com/uyg7x/8DoTs/releases), or run the one-line `install.ps1`. No Python, no clone. You'll get Tier D estimates out of the box; `dol8 doctor` shows the Intel PCM setup for Tier A.

`dol8.exe` (x86_64) from [Releases](https://github.com/uyg7x/8DoTs/releases), or run the one-line `install.ps1`. No Python, no clone. You'll get Tier D estimates out of the box; `dol8 doctor` shows the Intel PCM setup for Tier A.
 main

`dol8-windows-amd64.exe` (x86_64) from [Releases](https://github.com/uyg7x/8DoTs/releases), or run the one-line `install.ps1`. No Python, no clone. You'll get Tier D estimates out of the box; `dol8 doctor` shows the Intel PCM setup for Tier A.
 main

**Where is the CI gate demo?**

The two fixtures perform different amounts of work. Run the comparison locally.

```bash
dol8 compare-folders tests/baseline/old_project tests/baseline/new_project --runs 10 --threshold 50
```

Inspect the confidence and coverage before interpreting the verdict.

---

## Contributing

Contributions are welcome. A few guidelines:

- **Energy measurements** submitted in issues or PRs should include the `dol8 doctor` output, the tier used, and the CoV of the runs — reproducible or it didn't happen.
- **Cross-platform changes** must keep the mocked test suite in `tests/` and the Rust unit tests passing, since they are the only way many contributors can verify at all.
- **New features** should follow the existing philosophy: report uncertainty honestly, never hide inconclusive results, and prefer real hardware counters over estimation models.

Please open an issue before large changes so the approach can be discussed first. See [CONTRIBUTING.md](CONTRIBUTING.md).

---

## License

Distributed under the **MIT License**. See [LICENSE](LICENSE) for more information.

---

<p align="center">
  <b>Built for a greener, more efficient software future.</b><br>
  <i>Every program leaves a delta. Measure it.</i>
</p>
