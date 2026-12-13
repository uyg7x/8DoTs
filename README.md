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

[![CI Energy Gate](https://github.com/uyg7x/8DoTs/actions/workflows/dol8-gate.yml/badge.svg)](https://github.com/uyg7x/8DoTs/actions/workflows/dol8-gate.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Python 3.9+](https://img.shields.io/badge/python-3.9+-blue.svg)](https://www.python.org/downloads/)
[![Platform](https://img.shields.io/badge/platform-Linux_Bare_Metal-green.svg)](https://www.kernel.org/)

> [!TIP]
> Measure energy in joules, detect thermal impact, compare implementations, and uncover frontend bloat.

---

## Table of Contents

1. [Overview](#overview)
2. [Why We Built This](#why-we-built-this)
3. [The Problems 8DoTs Solves](#the-problems-8dots-solves)
4. [How It Helps Users, Server Owners and Developers](#how-it-helps-users-server-owners-and-developers)
5. [How It Works Under the Hood](#how-it-works-under-the-hood)
6. [Languages and Technologies Used](#languages-and-technologies-used)
7. [Repository Structure](#repository-structure)
8. [System Requirements](#system-requirements)
9. [Installation and Setup](#installation-and-setup)
10. [Pillar 1: Core File Profiler (Backend)](#pillar-1-core-file-profiler-backend)
11. [Pillar 2: Folder Comparison Engine (A/B Testing)](#pillar-2-folder-comparison-engine-ab-testing)
12. [Pillar 3: Web Energy Profiler (Frontend/JS)](#pillar-3-web-energy-profiler-frontendjs)
13. [CI/CD Energy Regression Gate](#cicd-energy-regression-gate)
14. [Understanding the Output](#understanding-the-output)
15. [Measurement Tiers](#measurement-tiers)
16. [More dol8 Commands](#more-dol8-commands)
17. [Dependency Error Advisor](#dependency-error-advisor)
18. [Use Cases](#use-cases)
19. [Future Vision](#future-vision)
20. [Limitations and Solutions](#limitations-and-solutions)
21. [FAQ](#faq)
22. [Contributing](#contributing)
23. [License](#license)

---

## Overview

8DoTs (internally codenamed **DoL8**) is a comprehensive, hardware-level energy profiling suite designed to measure, compare, and optimize the energy consumption of software. It reads Intel and AMD RAPL (Running Average Power Limit) energy counters and thermal sensors directly from the bare-metal Linux kernel, converts the counter deltas into exact joules and watts for your run, and reports the results with statistical confidence labels.

Traditional profilers answer one question: "How long did it take?" 8DoTs answers a fundamentally different and equally important question: "How much work did it actually do, and at what energy cost?" These two questions produce very different answers. Two implementations of the same algorithm can finish within milliseconds of each other while one draws two or three times the power. Until now, that difference has been invisible. 8DoTs makes it measurable, repeatable, and actionable.

Every line of the output is read straight from the silicon. The tool queries `/sys/class/powercap` on Linux and translates raw hardware counters into:

- **Energy consumed per run**, reported in joules and kWh
- **Average and peak power draw**, reported in watts
- **Thermal context**, including CPU temperature and throttling events
- **Confidence labels** derived from multi-run statistical analysis (coefficient of variation)
- **An SCI-aligned CO2 estimate** derived from the measured energy, ready for sustainability reporting

The toolkit is built around three engines (pillars), each addressing a distinct profiling need:

1. **Core File Profiler** - backend energy profiling for single scripts, algorithms and binaries
2. **Folder Comparison Engine** - A/B energy testing of entire project versions with statistical verdicts
3. **Web Energy Profiler** - frontend energy and DOM bloat analysis in a headless browser

Together they form an end-to-end energy observability pipeline: profile a single function, validate a full project refactor, and audit the energy cost your website imposes on every visitor's device.

---

## Why We Built This

### Speed is not the same as efficiency

For decades, the software industry has been obsessed with one metric: speed. We constantly ask, "How fast does this code run?" Benchmarks, complexity analysis, and profiler flame graphs all revolve around time. But speed is not the same as efficiency, and conflating the two has real, measurable costs.

Imagine two cars driving to the same destination in exactly 10 minutes. Car A guzzles fuel, overheats its engine, and wears down its parts. Car B arrives just as fast, but uses half the fuel and runs perfectly cool. If we only measured arrival time, both cars would look identical. One of them is silently destroying itself and burning money on every trip.

Software is in exactly this situation. We have historically only measured the "10 minutes" (execution time), completely ignoring the hidden fuel and engine wear. Two programs can finish a task in the exact same timeframe, yet one might force the CPU to work significantly harder. This hidden inefficiency:

- **Generates excess heat**, which triggers silent thermal throttling and shortens hardware lifespan
- **Wastes electricity at scale**, inflating cloud and data-center bills in a way that no amount of runtime optimization will fix
- **Drains end-user batteries** on laptops and mobile devices, directly degrading the experience of every visitor to a bloated website
- **Adds unnecessary CO2 emissions** to the global software carbon footprint, at a time when the tech industry is under increasing pressure to report and reduce its environmental impact

Faster code is not always greener code. A program can finish twice as fast while drawing several times the power. Conversely, a slightly slower but far more efficient implementation can win on total energy consumed - and on cloud bills, on battery life, and on heat.

### The measurement gap

Hardware has been able to report its own energy consumption for years. Intel's RAPL interface and AMD's equivalent energy counters have been built into mainstream CPUs since roughly 2012, and the Linux kernel exposes them through the `powercap` sysfs interface. Yet almost no developer has ever looked at them. The data was there, sitting in `/sys/class/powercap`, waiting for someone to build a tool that turned raw counter deltas into something a developer could act on.

That is the gap 8DoTs fills. You cannot optimize what you cannot measure. 8DoTs makes the invisible visible. It transforms energy efficiency from an abstract concept into a clear, measurable metric that anyone - from a solo developer to a massive enterprise - can track, understand, and optimize. It acts as a high-precision fuel gauge and engine monitor for your software.

### Why it matters now

Software runs the modern world, and every line of code executed on a processor consumes energy. Three forces make energy-aware engineering urgent rather than optional:

1. **Scale.** A single inefficient microservice is a curiosity. That same microservice running 10,000 times a day across a fleet of 500 cloud instances is a five-figure annual cost in wasted electricity alone.
2. **Sustainability regulation.** Carbon reporting requirements, green procurement criteria, and ESG expectations are reaching the software industry. Organizations increasingly need auditable energy data, not estimates.
3. **User experience.** Battery life is a feature. Every joule your frontend wastes is battery drained from a visitor's phone and heat generated on their lap.

As systems scale, small inefficiencies compound into enormous waste. Energy-aware engineering is no longer a niche concern; it is a cost, reliability and sustainability imperative.

---

## The Problems 8DoTs Solves

1. **Invisible Energy Costs.** Traditional profilers measure time but not energy. 8DoTs exposes the hidden metric of joules, proving that speed is not the same as efficiency and giving developers a new dimension to optimize.

2. **Silent Thermal Throttling.** Overheated processors silently reduce their frequency to manage heat, causing mysterious, intermittent performance degradation that never shows up in development. 8DoTs detects and reports these thermal events, turning "why is the server slow every afternoon?" into a measurable question.

3. **Unreliable Single-Run Measurements.** System noise, background tasks, and CPU boost states can make single-run energy measurements misleading - sometimes off by 20% or more. 8DoTs employs statistical methods, including the coefficient of variation, to quantify measurement confidence and tell you when a result can be trusted.

4. **No Way to Compare Implementations.** Developers refactoring for efficiency previously had no rigorous way to prove the new code was better. The Folder Comparison Engine produces a statistical verdict: exact delta percentage, combined standard deviation, and a pass/fail gate decision.

5. **Frontend Bloat.** Web applications can drain user-device batteries through unoptimized assets, and this cost is paid by visitors, not by the team that shipped the site. 8DoTs scans the DOM to identify and report specific energy-draining patterns with concrete remediation advice.

6. **Energy Regressions Reach Production.** A pull request can double a service's energy footprint while all its tests still pass. The CI/CD energy gate treats energy like test coverage: a regression that exceeds your threshold fails the build.

---

## How It Helps Users, Server Owners and Developers

### For developers

- **Catch energy regressions in CI/CD.** The GitHub Actions energy gate compares each pull request against a recorded baseline and fails the check when energy use exceeds your defined threshold. Energy bugs get caught before they reach production, in the same way test failures and lint errors already do.

- **A/B test refactors with mathematical evidence.** Compare an old version of a project against a new one in a single command and get a statistical verdict (delta percentage, combined standard deviation, confidence label) on which version is measurably more energy-efficient. No more "it feels faster."

- **Audit the frontend.** Profile any URL in a headless browser and surface the energy leaks: DOM bloat, heavy unoptimized images, excessive CSS animations, and third-party scripts. The Intelligent Advisor translates findings into specific fixes.

- **Measure what time-based profilers hide.** Traditional profilers answer "how long?" 8DoTs answers "how much work?", revealing hidden inefficiency that execution time completely misses. This opens a whole new class of optimizations: choosing algorithms that do less work, not just the same work faster.

- **Validate optimization claims.** Vendor libraries, ORM configurations, serialization formats - claims about efficiency can now be checked on your own hardware with your own workload.

### For server owners and businesses

Energy inefficiency in software is a silent budget killer at scale. 8DoTs provides a measurable return on investment (ROI):

- **Lower cloud bills.** Every run reports its energy in joules and kWh with an estimated cost, so fleet-level savings become a number you can act on rather than a vague aspiration. Energy is one of the few cloud cost levers that requires no architecture change - just better code.

- **Illustrative scenario (not a measured case study).** With stated assumptions - a data-processing microservice that runs 10,000 times a day per instance across a fleet of 500 cloud instances, and an 800-joules-per-run reduction - the arithmetic works out to roughly 405,000 kWh per year, or about $60,800 annually at $0.15/kWh. These are stated assumptions multiplied out, not measured results; run 8DoTs on your own workload to get real numbers for your fleet.

- **Sustainability reporting.** Each measurement carries an SCI-aligned CO2 estimate derived from the measured energy - not a guess based on averages - ready to feed carbon reporting, sustainability dashboards, and science-based target tracking.

- **Green procurement and ESG.** Export auditable energy reports (TXT, Markdown, PDF) to back efficiency claims in RFPs, procurement questionnaires, and ESG conversations. Claims like "our new release is 40% more energy-efficient" become verifiable, documented facts.

- **Hardware longevity.** Less energy per unit of work means less heat, less thermal stress, and longer hardware life - further reducing total cost of ownership for on-premise fleets.

### For end users

- **Longer battery life.** Frontend optimizations (lazy loading images, reducing concurrent CSS animations, eliminating third-party script bloat) directly translate into less drain on laptops and phones. A website optimized with 8DoTs is literally gentler on its visitors' devices.

- **Cooler, quieter devices.** Efficient software generates less heat, meaning less fan noise, less thermal throttling, and a better experience on thermally constrained hardware such as thin laptops and fanless devices.

---

## How It Works Under the Hood

### The measurement pipeline

8DoTs performs energy measurement in five stages:

1. **Counter snapshot.** Immediately before launching the target program, 8DoTs reads every available RAPL energy domain (package, cores, uncore, DRAM where exposed) through `/sys/class/powercap/intel-rapl:*/energy_uj`, along with the current CPU temperature from `/sys/class/thermal/thermal_zone*/temp`.

2. **Execution.** The target program runs in a black-box manner - 8DoTs does not instrument or modify the code being measured. This keeps the measurement honest: what is measured is what a real user would experience.

3. **Counter snapshot.** When the program exits, the counters are read again. The delta in microjoules is the energy consumed during that run.

4. **Statistical validation.** If multiple runs were requested, 8DoTs computes the mean, standard deviation, and coefficient of variation (CoV = standard deviation / mean). A CoV under 5% earns a **HIGH CONFIDENCE** label. Higher CoV values flag that system noise dominated the measurement and more runs or a quieter machine are needed.

5. **Reporting.** Results are rendered as a color-coded terminal report and optionally exported to JSON for CI/CD consumption, or to TXT / Markdown / PDF for audits and documentation.

### Why RAPL and why bare metal

RAPL counters live inside the CPU itself and are updated by hardware, which makes them far more trustworthy than software estimation models. However, they are only exposed to the host operating system. Hypervisors - including the one underlying WSL2 and most cloud VMs - virtualize the hardware and hide these counters from guests. On machines without RAPL access, 8DoTs falls back to honest proxy tiers (see [Measurement Tiers](#measurement-tiers)) instead of pretending to have hardware data. The `doctor` command checks what your machine can do before you waste time on it.

### Fair comparison methodology

Comparing two implementations fairly is harder than it sounds. CPU boost states, background daemons, and residual heat all introduce bias. The Folder Comparison Engine addresses this with three mechanisms:

- **Pre-flight thermal check.** If the CPU exceeds 60°C before testing starts, you are warned, because a hot CPU behaves differently from a cool one.
- **Automatic cooldown.** Between the old-version runs and the new-version runs, the engine pauses for five seconds to let the CPU temperature normalize, eliminating order-dependent bias.
- **Multi-run averaging with CoV.** Each side is run multiple times and compared on means with a combined standard deviation, producing a verdict that is statistically defensible rather than anecdotal.

### Frontend measurement

The Web Energy Profiler takes a different route because a browser page cannot be "run" like a Python script. It launches headless Chromium via Playwright, injects a custom DOM analyzer written in JavaScript, and measures the browser's CPU energy while the page renders. The DOM analyzer counts energy-relevant patterns: oversized images, concurrent CSS animations, layout thrashing, third-party script weight, and more. These are combined with the measured energy to produce findings such as "8 large image(s) found. Use responsive images" or "47 CSS animations running. Reduce or use prefers-reduced-motion."

---

## Languages and Technologies Used

| Component | Language / Technology | Purpose |
| --- | --- | --- |
| Core profiling engine and CLI | Python 3.9+ | RAPL counter reading, statistical analysis, report generation |
| Rust extension (`dol8_core`) | Rust (built with maturin) | Fast counter sampling and the comparison engine core |
| DOM analyzer and browser automation | JavaScript (injected) + Playwright | Frontend energy profiling, interactive element discovery |
| Demo site and reports | HTML / CSS | Project website and generated report styling |
| Report exports | Markdown, TXT, PDF (fpdf2) | Auditable energy reports for ESG and procurement |
| OS integration | Linux udev rules, sysfs (`/sys/class/powercap`) | Read-only access to hardware energy counters |
| Measurement targets | Any executable process | Python scripts, compiled binaries, or wrapped commands such as `bash -c 'java App'` |
| CI/CD | GitHub Actions | Automated energy regression gate on pull requests |
| Testing | Python `tests/` suite with mocked counters | Cross-platform development without hardware access |

**Key hardware and statistical interfaces:**

- **Intel / AMD RAPL** (Running Average Power Limit) - exposes per-domain energy counters at the CPU socket level through the Linux `powercap` interface
- **Thermal sensors** (`thermal_zone*`) - CPU temperature monitoring for throttling detection
- **Coefficient of Variation (CoV)** - statistical confidence scoring across multiple runs

---

## Repository Structure

```text
8DoTs/
├── dol8/                  # Core profiling engine and CLI (Pillar 1) - 14 modules
│   ├── cli.py             # Entry point: run, compare, watch, boot-energy, doctor, gate
│   ├── rapl.py            # RAPL counter reader
│   ├── runner.py          # Target execution and exit-code mapping
│   ├── stats.py           # Statistical layer: CoV, verdicts, gate decisions
│   ├── capabilities.py    # Measurement tier detection (A/B/D/E)
│   ├── report.py          # Terminal, JSON, and CSV report rendering
│   ├── thermal.py         # Thermal zone monitoring
│   ├── poller.py          # Background sampling thread
│   ├── gate.py            # Baseline management for the CI gate
│   ├── compare.py         # dol8 compare implementation
│   ├── watch.py           # dol8 watch implementation
│   ├── dashboard.py       # Local web dashboard (FastAPI + SQLite history)
│   ├── doctor.py          # Environment readiness checks
│   ├── calibration.json   # Stored Tier D calibration coefficients
│   └── __init__.py
├── rust_core/             # Rust source for the dol8_core extension (maturin)
├── CompareFolder/         # Folder Comparison Engine (Pillar 2)
│   └── compareJ.py        # A/B testing of entire project directories
├── CheckUrl/              # Web Energy Profiler (Pillar 3)
│   └── URL_8DoTs.py       # Headless-browser frontend profiling
├── calibrate.py           # Tier D calibration: perf+RAPL regression over 12 workloads (needs numpy)
├── 99-dol8.rules          # udev rule granting the powercap group read access
├── tests/                 # Mocked test suite (runs on any OS)
├── docs/                  # Project website (GitHub Pages)
├── reports/               # Runtime-generated TXT / MD / PDF reports (not committed)
└── README.md              # You are here
```

The compiled `dol8_core` extension is built from `rust_core/` during installation and placed inside `dol8/`. The `reports/` directory is created by profiling runs at runtime; no reports are shipped with the repository. If you publish benchmark results, commit the actual `reports/8DoTs_Report_*` file so others can verify them.

---

## System Requirements

Before installing, ensure your environment meets these hardware and software requirements:

- **Operating System:** Bare-metal Linux (for example, Ubuntu, Fedora, or Linux Mint) for hardware-accurate (Tier A) measurement. Proxy tiers degrade gracefully elsewhere - see [Measurement Tiers](#measurement-tiers).
- **Hardware:** An Intel or AMD CPU that exposes RAPL (Running Average Power Limit) counters through the Linux `powercap` interface.
- **Software:** Python 3.9 or higher, and a Rust toolchain (the `dol8_core` extension is compiled - there is no pure-Python fallback).

> [!NOTE]
> Virtual machines (VMs) and Windows Subsystem for Linux (WSL2) cannot read physical RAPL counters. On such machines 8DoTs automatically falls back to proxy tiers (perf counters or wall-clock CPU time) with clearly capped confidence labels, and the Folder Comparison Engine refuses comparisons made across different tiers. The mocked test suite in `tests/` lets you develop and test the full logic on any OS.

### v0.5: single cross-platform Rust binary

Starting with v0.5 the tool ships as **one Rust binary (`dol8`) that auto-detects the OS** and picks the right energy backend — no Python or Rust toolchain needed to run it (install = download the binary from GitHub Releases):

| OS | Setup | Tier | Metric |
| --- | --- | --- | --- |
| Linux bare metal | RAPL readable via `powercap` | A | exact joules |
| Linux VM / WSL2 | no RAPL | D | util x TDP estimate (labeled) |
| macOS | `powermetrics` available (sudo) | A | sampled watts integrated to joules |
| Windows | Intel PCM driver running (admin) | A | exact joules |
| Windows | no PCM driver | D | util x TDP estimate (labeled MEDIUM_PROXY) |
| any | nothing usable | E | honest refusal, exit 2 — no number invented |

| Platform | Tier A (EXACT) source | One-time setup |
| --- | --- | --- |
| Linux bare metal | RAPL sysfs counters (`/sys/class/powercap`) | `sudo groupadd powercap && sudo usermod -aG powercap $USER`, install `99-dol8.rules`, re-login |
| macOS | `powermetrics` (sampled, integrated at 100 ms) | `sudo tee /etc/sudoers.d/dol8 <<< "$USER ALL=(root) NOPASSWD: /usr/bin/powermetrics"` |
| Windows | Intel PCM (RAPL MSRs via kernel driver) | Install [Intel PCM](https://github.com/intel/pcm); admin shell: `pcm-driver.exe -install` |
| VM / WSL / cloud | none — util×TDP estimate (Tier D) or wall time (Tier E) | nothing; reports carry MEDIUM_PROXY / LOW_PROXY labels |

`dol8 doctor` prints which backend was detected and exactly what to fix if Tier A is unavailable. macOS `boot-energy` refuses honestly (no cumulative counters exist); cross-tier gate comparisons are refused with exit code 3.

**Validated platforms (v0.5 status):**

| Platform | Status |
| --- | --- |
| Windows (Tier D estimate) | tested by the v0.5 developer; CI green |
| Linux bare metal (Tier A) | compiles in CI; **not yet hardware-validated** — golden test pending |
| macOS (Tier A) | compiles in CI; **not yet hardware-validated** — golden test pending |

Until the golden tests (dol8 vs raw RAPL counters, +/-2% on Linux; vs `powermetrics`, +/-10% on macOS; vs PCM's own counter, +/-5% on Windows) pass, Linux and macOS backends compile in CI but are not yet hardware-validated. Do not treat their numbers as joules yet. The full procedure is in [`TESTING.md`](TESTING.md).

To build from source: `cargo build --release --workspace` (Rust 1.75+). The Python package (`pip install -e .` + `maturin develop`) remains available during the v0.5 transition for parity verification.

### Dependencies

| Dependency | Required for | How it is installed |
| --- | --- | --- |
| Rust toolchain + maturin | Building the `dol8_core` extension (always required) | See installation step 3 |
| psutil | Core engine (process sampling) | Automatically, as a declared dependency |
| rich, playwright, fpdf2 | Pillar 3 (Web Energy Profiler) | Manual - see Pillar 3 section |
| fastapi, uvicorn | `dol8` web dashboard | Manual - see [More dol8 Commands](#more-dol8-commands) |
| numpy | `calibrate.py` (Tier D calibration) | Manual, Linux only |
| pytest | Running the `tests/` suite | `pip install pytest` or `pip install -e .[test]` |

---

## Installation and Setup

### Which do I install?

| I want... | Install |
| --- | --- |
| One binary, 3 OSes, CI energy gate | Prebuilt binary from [Releases](https://github.com/uyg7x/8DoTs/releases) or `cargo install` (Rust v0.5 engine) |
| Python API / dashboard / web profiler extras | `pip install dol8` (Python v0.4 engine + v0.4 Rust extension, abi3 wheel) |

> [!NOTE]
> Two generations share this repository and one version line. The **Rust
> workspace (v0.5)** ships as the standalone `dol8` binary. The **pip package**
> currently ships the Python v0.4 engine plus the v0.4 `dol8_core` Rust
> extension — it is not the v0.5 engine. This is stated deliberately: we refuse
> to claim otherwise until it is true.

**One command (after the first v0.5 release exists):**

```bash
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/uyg7x/8DoTs/rust-cross-platform/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://raw.githubusercontent.com/uyg7x/8DoTs/rust-cross-platform/install.ps1 | iex
```

The script downloads the latest release, verifies the sha256 checksum against
`checksums.txt` before executing anything, installs to `~/.local/bin`
(Linux), `/usr/local/bin` (macOS, asks first if elevation is needed), or
`%LOCALAPPDATA%\Programs\dol8` (Windows), then runs `dol8 doctor` so you can
see what your machine can measure.

**A. cargo (works today, no release needed):**

```bash
cargo install --git https://github.com/uyg7x/8DoTs --branch rust-cross-platform dol8-cli
```

**B. Prebuilt binary:**

Download the matching `dol8-*` asset from
[Releases](https://github.com/uyg7x/8DoTs/releases), verify it, and put it on
PATH:

```bash
sha256sum -c checksums.txt
```

Windows: add the download folder to PATH via Settings > Environment Variables.

**C. pip (Python engine + web profiler tooling):**

> [!WARNING]
> The pip package is wired for PyPI but not yet published. Do not trust a
> `pip install dol8` instruction until <https://pypi.org/project/dol8/> exists;
> until then use the binary or the cargo path above.

```bash
pip install dol8        # Python engine + web profiler tooling
```

### Build from source

**1. Clone the repository:**

```bash
git clone https://github.com/uyg7x/8DoTs.git
cd 8DoTs
```

**2. Create and activate a virtual environment:**

```bash
python3 -m venv .venv
source .venv/bin/activate
python -m pip install --upgrade pip
```

**3. Install the Rust toolchain and build the `dol8_core` extension (required):**

The engine and `CompareFolder/compareJ.py` hard-require the compiled `dol8_core` Rust extension. There is no pure-Python fallback, so this step is mandatory.

```bash
# Install rustup (see https://rustup.rs for alternatives)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"

# Build and install the extension into the current virtualenv
python -m pip install maturin
maturin develop --release

# Install the Python package and its dependencies
python -m pip install -e .
```

**4. Fix RAPL permissions (crucial for Linux):**

The repository ships a ready-made udev rule, [`99-dol8.rules`](99-dol8.rules), which grants read access (0640) to RAPL counters for members of a `powercap` group. Apply it with:

```bash
sudo groupadd powercap
sudo usermod -aG powercap "$USER"   # log out and back in afterwards
sudo cp 99-dol8.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
sudo udevadm trigger
```

Group-scoped read access is deliberate: 8DoTs never needs to write to powercap, and restricting it to the `powercap` group follows the principle of least privilege for a measurement tool.

**5. Verify system readiness:**

```bash
dol8 doctor
```

**Expected healthy output:**

```text
[DoL8 Doctor] System Check
[OK] Python 3.9+ detected
[OK] RAPL interface accessible (read-only)
[OK] Thermal sensors detected (thermal_zone0)
[OK] All systems ready for profiling.
```

If the doctor reports a missing RAPL interface, your machine is likely a VM or has RAPL disabled in BIOS. 8DoTs will fall back to a proxy tier - see [Measurement Tiers](#measurement-tiers) and the [Limitations and Solutions](#limitations-and-solutions) table.

**6. Run the smoke test:**

```bash
# after cargo build --release
```

[`TESTING.md`](TESTING.md) is the 10-minute, checkbox-by-checkbox "works on my machine" checklist (doctor, one run, a comparison, the gate, and the Dependency Error Advisor) with expected output pasted in.

---

## Pillar 1: Core File Profiler (Backend)

**What it is:** A high-resolution, multi-run backend profiler for any executable process - Python scripts, compiled binaries, or wrapped commands. It measures energy, power, and thermal impact with statistical confidence scoring.

**When to use it:** When you need to measure the energy footprint of a single script, algorithm, or backend microservice. Typical scenarios include comparing two sorting implementations, validating the energy cost of a parsing library upgrade, or establishing a baseline for a service before refactoring.

**Installation:** No additional dependencies beyond the core setup (Rust + psutil).

### How to Use

```bash
# Basic single run
dol8 run my_script.py

# Professional run: ten runs, one warmup, and JSON export for CI/CD
dol8 run my_script.py --runs 10 --warmup 1 --json results.json
```

**Why multiple runs?** A single execution can be skewed by background operating-system noise. Multiple runs calculate the coefficient of variation (CoV). If the CoV is under 5%, 8DoTs labels the result as **HIGH CONFIDENCE**. A high CoV is itself useful information: it tells you the machine is too noisy to trust and you should close applications, stop background services, or increase the run count. Use at least 5 runs for anything you intend to act on.

**Why a warmup run?** Modern CPUs boost aggressively on sudden load, which inflates early measurements. A warmup run absorbs this transient state so the measured runs reflect steady-state behavior.

---

## Pillar 2: Folder Comparison Engine (A/B Testing)

**What it is:** An enterprise-grade A/B testing tool for entire project directories. It uses a black-box measurement approach with automatic CPU cooldown periods to enable statistically valid comparisons.

**When to use it:** When you have refactored an entire project (for example, `old_version/` versus `new_version/`) and need mathematical evidence that the new codebase is more energy-efficient. It answers the question stakeholders actually ask: "Is the new version measurably better, and by how much?"

**Installation:** No additional dependencies beyond the core setup (Rust + psutil).

### How to Use

```bash
python CompareFolder/compareJ.py old_version/ new_version/ --entry main.py --runs 10
```

> [!NOTE]
> The default is `--runs 10`, and you should not go below 5 - fewer runs cannot separate the signal from system noise.

**How it works under the hood:**

1. **Pre-flight check:** Reads CPU temperature. If it exceeds 60°C, it warns you to cool down to prevent thermal throttling from skewing results.
2. **Test old:** Enters the `old_version/` directory, runs the entry file `--runs` times, and measures total energy.
3. **CPU cooldown:** Pauses for five seconds to let the CPU temperature normalize, ensuring a fair comparison and removing order-dependent bias.
4. **Test new:** Enters the `new_version/` directory, runs the entry file `--runs` times, and calculates the exact delta percentage saved.

**Example verdict output:**

```text
=== VERDICT ===
old mean = 12.4013 (stddev=0.1502, CoV=1.21%, n=10)
new mean = 11.8427 (stddev=0.1187, CoV=1.00%, n=10)
delta = -0.5586 (-4.49%)
combined_stddev = 0.1915  inconclusive=False
confidence = EXACT  gate_action = pass
reason: regression -4.49% within threshold 5.00%
[PASSED] regression -4.49% within threshold 5.00%
```

**Reading the verdict:**

- **delta** - the signed difference in mean energy between old and new. Negative means the new version consumes less energy (good). The percentage puts it in business terms.
- **CoV values** - consistency of measurement on each side. Values near 1% (as above) indicate a quiet, trustworthy environment; values above 5% suggest system noise and warrant more runs.
- **inconclusive** - when measurement noise is too large relative to the delta, the engine refuses to declare a winner. This is by design: 8DoTs refuses to lie about what it measured.
- **gate_action / threshold** - the verdict can drive an automated pass/fail decision, where regressions beyond your allowed threshold (default 5%) fail.

---

## Pillar 3: Web Energy Profiler (Frontend/JS)

**What it is:** A headless-browser automation tool with JavaScript injection. It measures frontend energy, scans the DOM for bloat, and calculates real-world cloud costs and CO2 emissions.

**When to use it:** When you want to measure the battery drain of HTML/CSS/JavaScript websites or identify why your frontend is draining user-device batteries. Ideal for landing pages, dashboards, and any site where mobile traffic matters.

**Installation:** Pillar 3 requires the `rich` reporting library plus Playwright and the PDF export library, on top of the core setup:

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
> The auto-explorer clicks up to 10 interactive elements. Only run this against localhost URLs or read-only staging pages - live production URLs risk accidental form submissions, logouts, or purchases.

**Workflow:**

1. Prompts you for a URL, such as `http://localhost:3000`.
2. Launches headless Chromium and injects a custom DOM analyzer.
3. Automatically discovers and clicks interactive elements such as tabs and buttons, mimicking real user behavior.
4. Generates a color-coded terminal report and saves `.txt`, `.md`, and `.pdf` files in the `reports/` directory.
5. **Intelligent Advisor:** Highlights specific issues such as "8 large image(s) found. Use responsive images" or "47 CSS animations running. Reduce or use prefers-reduced-motion."

**Why it matters for business:** Frontend energy is paid by your visitors, not by you - and they repay you with shorter sessions, higher bounce rates, and worse search rankings. The profiler converts abstract "performance" into joules per session, a metric that connects engineering work directly to user experience and SEO.

---

## CI/CD Energy Regression Gate

**Blocks PRs that increase CPU energy. Refuses to lie about what it measured.**

The GitHub Actions energy gate (see [`dol8-gate.yml`](.github/workflows/dol8-gate.yml)) compares your pull request against a recorded baseline and fails the check when energy use exceeds your threshold. This makes energy efficiency an enforceable quality gate in the same way test coverage or linting already is.

**How a team adopts it:**

1. Run Pillar 1 with `--json` on your main branch and save the baseline:

   ```bash
   dol8 run my_script.py --runs 10 --json results.json
   dol8 gate save results.json --out baseline.json
   ```

2. Add the energy gate workflow to your repository, pointing at the baseline file and your threshold (default 5% for `dol8 run --gate-baseline`).
3. Every subsequent pull request is measured against the baseline. A regression beyond the threshold fails the check, with the verdict output posted to the PR for review.

The gate output uses the same verdict format as Pillar 2, so the engineering decision is explicit: pass, or fail with the exact delta and the threshold that was exceeded.

---

## Understanding the Output

8DoTs reports share a consistent vocabulary:

| Term | Meaning |
| --- | --- |
| **Joules (J)** | Total energy consumed by the run. The primary metric. |
| **kWh** | Energy in kilowatt-hours, for translating measurements into electricity cost. |
| **Watts (W)** | Power draw: average and peak, showing how hard the CPU worked, not just for how long. |
| **CoV** | Coefficient of variation across runs. Below 5% means HIGH CONFIDENCE; above it means measurement noise dominates. |
| **Delta (%)** | Signed percentage difference between two implementations. Negative is an improvement. |
| **confidence** | EXACT when the measurement environment is clean and consistent; otherwise lower tiers with an explanation. |
| **tier** | Which measurement mechanism was used (A/B/D/E) - see [Measurement Tiers](#measurement-tiers). |
| **gate_action** | The pass/fail decision used by CI/CD, based on your configured threshold. |
| **CO2 estimate** | An SCI-aligned figure derived from measured energy, for sustainability reporting. |

---

## Measurement Tiers

8DoTs never fabricates hardware data. Before every measurement it detects what the machine can actually provide and selects the best available tier:

| Tier | Label | Mechanism | Environment | Confidence ceiling |
| --- | --- | --- | --- | --- |
| **A** | EXACT | RAPL via `/sys/class/powercap` | Bare-metal Linux | Highest - hardware counters |
| **B** | HIGH_PROXY | IPMI / Redfish (BMC) | Bare-metal cloud hosts | Reserved; not yet implemented |
| **D** | MEDIUM_PROXY | `perf` hardware counters | CI runners, VMs | Capped below Tier A |
| **E** | LOW_PROXY | Wall-clock CPU time | Last resort | Capped below Tier D |

How this behaves in practice:

- On bare-metal Linux with RAPL access you get Tier A - the numbers in this README's methodology sections.
- On VMs or CI runners without RAPL, the engine degrades to Tier D or E and the confidence label reflects the proxy, so a Tier E result can never masquerade as a hardware measurement.
- The Folder Comparison Engine checks both sides before comparing: if the two folders were measured on different tiers, it **refuses the comparison and exits with code 3** rather than produce a verdict that mixes apples and oranges.
- To recalibrate Tier D coefficients on your own hardware, run `calibrate.py` (Linux, requires numpy): it executes 12 distinct workloads under a single perf+RAPL run and fits new regression coefficients.

---

## More dol8 Commands

The unified `dol8` CLI ships more than the three pillars:

| Command | What it does |
| --- | --- |
| `dol8 run SCRIPT...` | Profile one or more scripts sequentially, with optional JSON/CSV export |
| `dol8 compare A B` | Compare two targets with the statistical verdict layer |
| `dol8 watch [--attach PID]` | Observe machine energy live and estimate each process's share |
| `dol8 boot-energy` | Estimate cumulative energy consumption since boot |
| `dol8 gate save RESULT.json [--out baseline.json]` | Save a result JSON as the CI gate baseline |
| `dol8 doctor` | Check measurement environment readiness |
| `python -m dol8.dashboard` | Launch the local web dashboard (FastAPI) at `http://127.0.0.1:8000`; stores run history in SQLite (`fastapi`, `uvicorn` required) |
| `python calibrate.py` | Recalibrate Tier D coefficients on Linux (numpy required) |

---

## Dependency Error Advisor

Large projects fail at runtime on missing libraries — after burning energy getting there. `dol8 run` and `dol8 compare-folders` scan the target's imports before measuring (`--check-deps`, on by default) and name the exact fix:

    MISSING: pandas -> fix: pip install pandas (source: pypi.org/project/pandas)

If the database doesn't know a package, 8DoTs says so and gives you a search link — it never invents an install command:

    MISSING: somepkg -> not in fix database - search: https://pypi.org/search/?q=somepkg

A near-miss name gets a "did you mean" suggestion plus a typosquatting warning; nothing is ever auto-installed, so you stay in control of your supply chain.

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

In `compare-folders`, a side that dies on a missing dependency is marked `"invalid": "missing_dependency"` with the fix — a missing library is a definite answer, never an energy "inconclusive". Disable the preflight with `--no-check-deps`. The fix database ships embedded in the binary and can be extended or replaced with the `DOL8_FIXMAP` environment variable.

---

## Use Cases

- **Algorithm selection.** Compare sorting, parsing, or compression implementations on real hardware and pick the one that does the least work, not just the one with the best Big-O on paper.
- **Dependency upgrades.** Prove that upgrading a library reduced (or did not increase) energy per request before rolling it out fleet-wide.
- **Refactor validation.** Quantify the energy savings of a caching layer, a query optimization, or a batching change.
- **Capacity planning.** Convert measured joules-per-request into fleet-level electricity cost and right-size instances with real data.
- **Frontend audits.** Find and fix the images, animations, and scripts that drain your mobile visitors' batteries.
- **Green claims with evidence.** Attach measured energy deltas to release notes and ESG reports instead of unverifiable assertions.
- **Code review culture.** Add joules-per-run to your team's definition of done, alongside milliseconds and memory.

---

## Future Vision

As software systems grow, so does their computational carbon footprint. 8DoTs is building toward a future where energy efficiency is a first-class citizen in software quality assurance. The unified CLI, the CI/CD energy gate, and local trend storage (the dashboard's SQLite history) already exist; what is genuinely next:

1. **Expanded Hardware Support.** Adding detailed GPU and specialized accelerator energy profiling for machine-learning and high-performance-computing workloads, where energy per training run is becoming a primary cost and sustainability metric.

2. **Enhanced Resource Tracking.** Correlating energy spikes with specific file I/O or memory-allocation patterns to help developers optimize storage and memory efficiency, completing the picture of resource-aware profiling.

3. **PyPI Distribution.** Publishing prebuilt wheels so users can `pip install dol8` without installing a Rust toolchain.

---

## Limitations and Solutions

We believe in transparent engineering. Below are the current limitations of the tool and the practical solutions we have implemented or recommend.

| Limitation | Impact | The 8DoTs Solution |
| --- | --- | --- |
| **RAPL Needs Bare Metal** | Windows and macOS do not expose RAPL; VMs and WSL2 hide it behind the hypervisor. | The engine falls back to proxy tiers (perf counters or wall-clock CPU time) with honestly capped confidence labels, and `doctor` tells you which tier you are on before you start. The mocked test suite in `tests/` enables development on any OS. |
| **Cross-Tier Comparisons** | Comparing a Tier A measurement against a Tier D proxy would produce a meaningless verdict. | The Folder Comparison Engine detects the mismatch and refuses to compare across tiers (exit code 3) instead of reporting a fake result. |
| **Thermal Throttling** | Overheated CPUs slow down, artificially inflating energy metrics. | The Folder Comparison Engine includes a pre-flight thermal check and an automatic five-second cooldown between tests to ensure fair, thermally stable A/B comparisons. |
| **Frontend vs. Backend** | HTML/CSS cannot be run directly via Python like backend scripts. | Use the Web Profiler (Pillar 3). It launches the page in a headless browser and measures the browser's CPU energy while rendering the DOM, providing frontend metrics. |
| **Multi-tenant Noise** | RAPL measures at the CPU-socket level, not per individual process. | Run 8DoTs on a dedicated, idle machine. Use the `--runs` flag to average out background operating-system noise. Disable unnecessary background services during measurement. |
| **Measurement Uncertainty** | Noisy results can tempt tools to hide uncertainty. | 8DoTs refuses to lie: high CoV values and inconclusive verdicts are reported openly rather than smoothed over. |
| **Short Scripts on Estimate Tiers** | A script under ~100 ms cannot be reliably measured on sampled (estimate) backends such as Windows Tier D: the signal is below one tick and below idle-baseline noise, so net energy will read near zero. That is an honest answer, not a bug. | Use a longer, CPU-bound workload (see `busy.py`) and more `--runs`, or measure short scripts on Tier A (Linux RAPL / Intel PCM). Net energy = gross − idle: for I/O-bound scripts that mostly sleep, net staying near zero is the correct result. |
| **CO2 Estimation** | Carbon intensity of electricity varies by region and time. | The SCI-aligned estimate is derived from measured energy with clearly stated assumptions, suitable for reporting with your own grid factors applied. |

---

## FAQ

**Why does 8DoTs prefer Linux bare metal?**

RAPL energy counters are hardware registers inside Intel and AMD CPUs. The Linux kernel exposes them via `/sys/class/powercap`, but hypervisors (VMs, WSL2, most cloud instances) intercept and hide this interface from guests. Rather than fabricate numbers, 8DoTs degrades to an honest proxy tier (perf counters or wall-clock CPU time) with capped confidence labels, and the `doctor` command tells you which tier your machine qualifies for before you start.

**Can I profile code written in languages other than Python?**

Yes - anything that runs as an executable process. Measurement happens at the hardware counter level, not by code instrumentation, so the target language does not matter. The runner executes `.py` files, directories (via pytest), and executables directly; for languages without a direct entry point, wrap the command, for example `dol8 run bash -c 'java App'` or `dol8 run bash -c './a.out'`.

**How accurate are the measurements?**

On bare metal (Tier A), the energy figures come directly from the CPU's own RAPL counters, which are the same source used by Intel's own power analysis tools. Accuracy of the comparison between two implementations is further protected by multi-run averaging, CoV confidence labels, thermal pre-checks, and automatic cooldowns. On proxy tiers, the confidence label is capped so a proxy result can never be mistaken for a hardware measurement. The one derived number is CO2, which is an estimation from measured energy using stated grid-carbon assumptions.

**What does "refuses to lie about what it measured" mean?**

When measurement noise is too large relative to a delta, 8DoTs reports the result as inconclusive instead of declaring a winner. When two measurements come from different tiers, the comparison is refused outright (exit code 3). It never rounds away uncertainty, fabricates precision, or passes a regression that exceeds the configured threshold.

**My CoV is high. What should I do?**

Close browsers and background applications, stop unneeded services, ensure the machine is on AC power with a cool CPU, and increase `--runs` (never below 5). If CoV remains high, another process is consuming CPU - find it with `top` or move profiling to a dedicated machine.

**Is it safe to apply the udev rule?**

Yes. The shipped `99-dol8.rules` grants read access (0640) to RAPL counters for members of the `powercap` group only. 8DoTs only ever reads counters; it never writes to them. Group-scoped access follows the principle of least privilege.

---

## Contributing

Contributions are welcome. A few guidelines:

- **Energy measurements** submitted in issues or PRs should include the `dol8 doctor` output, the tier used, and the CoV of the runs, so results can be reproduced.
- **Cross-platform changes** must keep the mocked test suite in `tests/` passing, since it is the only way many contributors can run tests at all.
- **New features** should follow the existing philosophy: report uncertainty honestly, never hide inconclusive results, and prefer real hardware counters over estimation models.

Please open an issue before large changes so the approach can be discussed first.

---

## License

Distributed under the **MIT License**. See [LICENSE](LICENSE) for more information.

---

<p align="center">
  <b>Built for a greener, more efficient software future.</b>
</p>
