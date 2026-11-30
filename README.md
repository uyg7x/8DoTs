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

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Python 3.9+](https://img.shields.io/badge/python-3.9+-blue.svg)](https://www.python.org/downloads/)
[![Platform](https://img.shields.io/badge/platform-Linux_Bare_Metal-green.svg)](https://www.linux.org/)
[![Backend Profiling](https://img.shields.io/badge/Backend-Profiling-2783DE)](https://github.com/uyg7x/8DoTs)
[![Folder A/B Testing](https://img.shields.io/badge/Folder-A%2FB_Testing-D5803B)](https://github.com/uyg7x/8DoTs)
[![Web Profiling](https://img.shields.io/badge/Web-Profiling-46A171)](https://github.com/uyg7x/8DoTs)

> [!TIP]
> Measure energy in joules, detect thermal impact, compare implementations, and uncover frontend bloat.

---

## Video Tutorial

<!-- Replace YOUTUBE_VIDEO_ID below with your actual YouTube video ID, then uncomment the next line. -->
<!-- [![Watch the 8DoTs Usage Tutorial](https://img.youtube.com/vi/YOUTUBE_VIDEO_ID/maxresdefault.jpg)](https://www.youtube.com/watch?v=YOUTUBE_VIDEO_ID) -->

> A complete video walkthrough showing how to install and use the 8DoTs modules will appear here.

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
15. [Visualizing the Output](#visualizing-the-output)
16. [Testing and Demo Video](#testing-and-demo-video)
17. [Use Cases](#use-cases)
18. [Future Vision](#future-vision)
19. [Limitations and Solutions](#limitations-and-solutions)
20. [FAQ](#faq)
21. [Contributing](#contributing)
22. [License](#license)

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

- **Enterprise example:** If a data-processing microservice runs 10,000 times a day per instance across a fleet of 500 cloud instances, reducing its energy footprint by just 800 joules per run saves approximately 1.46 terajoules per year. That equals roughly 405,000 kWh of wasted electricity, translating to over $60,000 saved annually (at $0.15/kWh) on pure compute waste for a single service. Multiply this across a typical microservice estate and the numbers become one of the easiest cost-reduction wins available to a platform team.

- **Sustainability reporting.** Each measurement carries an SCI-aligned CO2 estimate derived from the measured energy - not a guess based on averages - ready to feed carbon reporting, sustainability dashboards, and science-based target tracking.

- **Green procurement and ESG.** Export auditable energy reports (TXT, Markdown, PDF) to back efficiency claims in RFPs, procurement questionnaires, and ESG conversations. Claims like "our new release is 40% more energy-efficient" become verifiable, documented facts.

- **Hardware longevity.** Less energy per unit of work means less heat, less thermal stress, and longer hardware life - further reducing total cost of ownership for on-premise fleets.

### For end users

- **Longer battery life.** Frontend optimizations (lazy loading images, reducing concurrent CSS animations, eliminating third-party script bloat) directly translate into less drain on laptops and phones. A website optimized with 8DoTs is literally gentler on its visitors' devices.

- **Better web experience.** In a demo analysis, 8DoTs flagged a landing page consuming 211 joules per session, caused by 10 large unoptimized images and 233 concurrent CSS animations. Fixing these issues reduced frontend energy consumption by up to 40% - which also improves Core Web Vitals scores, reduces bounce rates, and improves conversion.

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

RAPL counters live inside the CPU itself and are updated by hardware, which makes them far more trustworthy than software estimation models. However, they are only exposed to the host operating system. Hypervisors - including the one underlying WSL2 and most cloud VMs - virtualize the hardware and hide these counters from guests. This is why 8DoTs requires bare-metal Linux: it is a hardware requirement, not a software limitation. The tool's `doctor` command checks this for you before you waste time on a machine that cannot measure.

### Fair comparison methodology

Comparing two implementations fairly is harder than it sounds. CPU boost states, background daemons, and residual heat all introduce bias. The Folder Comparison Engine addresses this with three mechanisms:

- **Pre-flight thermal check.** If the CPU exceeds 60°C before testing starts, you are warned, because a hot CPU behaves differently from a cool one.
- **Automatic cooldown.** Between the old-version runs and the new-version runs, the engine pauses for five seconds to let the CPU temperature normalize, eliminating order-dependent bias.
- **Multi-run averaging with CoV.** Each side is run multiple times and compared on means with a combined standard deviation, producing a verdict that is statistically defensible rather than anecdotal.

### Frontend measurement

The Web Energy Profiler takes a different route because a browser page cannot be "run" like a Python script. It launches headless Chromium via Playwright, injects a custom DOM analyzer written in JavaScript, and measures the browser's CPU energy while the page renders. The DOM analyzer counts energy-relevant patterns: oversized images, concurrent CSS animations, layout thrashing, third-party script weight, and more. These are combined with the measured energy to produce findings such as "10 large image(s) found. Use responsive images" or "233 CSS animations running. Reduce or use prefers-reduced-motion."

---

## Languages and Technologies Used

| Component | Language / Technology | Purpose |
| --- | --- | --- |
| Core profiling engine and CLI | Python 3.9+ | RAPL counter reading, statistical analysis, report generation |
| DOM analyzer and browser automation | JavaScript (injected) + Playwright | Frontend energy profiling, interactive element discovery |
| Demo site and reports | HTML / CSS | Project website and generated report styling |
| Report exports | Markdown, TXT, PDF (fpdf2) | Auditable energy reports for ESG and procurement |
| OS integration | Linux udev rules, sysfs (`/sys/class/powercap`) | Read-only access to hardware energy counters |
| Measurement targets | Python, Java, C++, compiled binaries | The profiler measures code written in any of these languages |
| CI/CD | GitHub Actions | Automated energy regression gate on pull requests |
| Testing | Python `tests/` suite with mocked counters | Cross-platform development without hardware access |

**Key hardware and statistical interfaces:**

- **Intel / AMD RAPL** (Running Average Power Limit) - exposes per-domain energy counters at the CPU socket level through the Linux `powercap` interface
- **Thermal sensors** (`thermal_zone*`) - CPU temperature monitoring for throttling detection
- **Coefficient of Variation (CoV)** - statistical confidence scoring across multiple runs

---

## Repository Structure

```
8DoTs/
├── dol8/                  # Core profiling engine and CLI (Pillar 1)
│   └── cli.py             # Entry point: run, doctor commands
├── Compare_8DoTs/         # Folder Comparison Engine (Pillar 2)
│   └── compareJ.py        # A/B testing of entire project directories
├── URL_8DoTs/             # Web Energy Profiler (Pillar 3)
│   └── URL_8DoTs.py       # Headless-browser frontend profiling
├── tests/                 # Mocked test suite (runs on any OS)
├── reports/               # Generated TXT / MD / PDF reports
├── docs/images/           # Screenshots for the README
└── README.md              # You are here
```

---

## System Requirements

Before installing, ensure your environment meets these hardware and software requirements:

- **Operating System:** Bare-metal Linux (for example, Ubuntu, Fedora, or Linux Mint).
- **Hardware:** An Intel or AMD CPU that exposes RAPL (Running Average Power Limit) counters through the Linux `powercap` interface.
- **Software:** Python 3.9 or higher.

> [!NOTE]
> Virtual machines (VMs) and Windows Subsystem for Linux (WSL2) are not supported for energy profiling because hypervisors hide physical hardware counters. However, the codebase includes a mocked test suite in the `tests/` directory so development and testing can occur on any OS.

**Optional (Pillar 3 only):** Playwright with Chromium, and `fpdf2` for PDF exports. See the Pillar 3 section for exact installation commands.

---

## Installation and Setup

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

**3. Install the core 8DoTs tool:**

```bash
python -m pip install -e .
```

**4. Fix RAPL permissions (crucial for Linux):**

If your system restricts access to powercap counters, apply this udev rule to make them **read-only** (0444 means read-only for everyone, including your profiling user):

```bash
sudo bash -c 'echo SUBSYSTEM=="powercap", MODE="0444" > /etc/udev/rules.d/99-rapl.rules'
sudo udevadm control --reload
sudo udevadm trigger
```

Read-only access is deliberate: 8DoTs never needs to write to powercap, and restricting it to read-only follows the principle of least privilege for a measurement tool.

**5. Verify system readiness:**

```bash
python -m dol8.cli doctor
```

**Expected healthy output:**

```text
[DoL8 Doctor] System Check
[OK] Python 3.9+ detected
[OK] RAPL interface accessible (read-only)
[OK] Thermal sensors detected (thermal_zone0)
[OK] All systems ready for profiling.
```

If the doctor reports a missing RAPL interface, your machine is likely a VM or has RAPL disabled in BIOS. Refer to the [Limitations and Solutions](#limitations-and-solutions) table.

---

<!-- Add your Core File Profiler screenshot at docs/images/core-file-profiler.png, then uncomment the next line. -->
<!-- ![8DoTs Core File Profiler](docs/images/core-file-profiler.png) -->

## Pillar 1: Core File Profiler (Backend)

**What it is:** A high-resolution, multi-run backend profiler for Python, Java, C++, and compiled binaries. It measures energy, power, and thermal impact with statistical confidence scoring.

**When to use it:** When you need to measure the energy footprint of a single script, algorithm, or backend microservice. Typical scenarios include comparing two sorting implementations, validating the energy cost of a parsing library upgrade, or establishing a baseline for a service before refactoring.

**Installation:** No additional dependencies are required beyond the core setup.

### How to Use

```bash
# Basic single run
python -m dol8.cli run my_script.py

# Professional run: three runs, one warmup, and JSON export for CI/CD
python -m dol8.cli run my_script.py --runs 3 --warmup 1 --json results.json
```

**Why multiple runs?** A single execution can be skewed by background operating-system noise. Multiple runs calculate the coefficient of variation (CoV). If the CoV is under 5%, 8DoTs labels the result as **HIGH CONFIDENCE**. A high CoV is itself useful information: it tells you the machine is too noisy to trust and you should close applications, stop background services, or increase the run count.

**Why a warmup run?** Modern CPUs boost aggressively on sudden load, which inflates early measurements. A warmup run absorbs this transient state so the measured runs reflect steady-state behavior.

---

<!-- Add your Folder Comparison Engine screenshot at docs/images/folder-comparison-engine.png, then uncomment the next line. -->
<!-- ![8DoTs Folder Comparison Engine](docs/images/folder-comparison-engine.png) -->

## Pillar 2: Folder Comparison Engine (A/B Testing)

**What it is:** An enterprise-grade A/B testing tool for entire project directories. It uses a black-box measurement approach with automatic CPU cooldown periods to enable statistically valid comparisons.

**When to use it:** When you have refactored an entire project (for example, `old_version/` versus `new_version/`) and need mathematical evidence that the new codebase is more energy-efficient. It answers the question stakeholders actually ask: "Is the new version measurably better, and by how much?"

**Installation:** No additional dependencies are required.

> [!NOTE]
> The directory is named `Compare_8DoTs/` for legacy repository compatibility.

### How to Use

```bash
python Compare_8DoTs/compareJ.py old_version/ new_version/ --entry main.py --runs 3
```

**How it works under the hood:**

1. **Pre-flight check:** Reads CPU temperature. If it exceeds 60°C, it warns you to cool down to prevent thermal throttling from skewing results.
2. **Test old:** Enters the `old_version/` directory, runs the entry file three times, and measures total energy.
3. **CPU cooldown:** Pauses for five seconds to let the CPU temperature normalize, ensuring a fair comparison and removing order-dependent bias.
4. **Test new:** Enters the `new_version/` directory, runs the entry file three times, and calculates the exact delta percentage saved.

**Example verdict output:**

```text
=== VERDICT ===
old mean = 12.4013 (stddev=0.1502, CoV=1.21%, n=3)
new mean = 11.8427 (stddev=0.1187, CoV=1.00%, n=3)
delta = -0.5586 (-4.49%)
combined_stddev = 0.1915  inconclusive=False
confidence = EXACT  gate_action = pass
reason: regression -4.49% within threshold 15.00%
[PASSED] regression -4.49% within threshold 15.00%
```

**Reading the verdict:**

- **delta** - the signed difference in mean energy between old and new. Negative means the new version consumes less energy (good). The percentage puts it in business terms.
- **CoV values** - consistency of measurement on each side. Values near 1% (as above) indicate a quiet, trustworthy environment; values above 5% suggest system noise and warrant more runs.
- **inconclusive** - when measurement noise is too large relative to the delta, the engine refuses to declare a winner. This is by design: 8DoTs refuses to lie about what it measured.
- **gate_action / threshold** - the verdict can drive an automated pass/fail decision, where regressions beyond your allowed threshold (for example 15%) fail.

---

<!-- Add your Web Energy Profiler screenshot at docs/images/web-energy-profiler.png, then uncomment the next line. -->
<!-- ![8DoTs Web Energy Profiler](docs/images/web-energy-profiler.png) -->

## Pillar 3: Web Energy Profiler (Frontend/JS)

**What it is:** A headless-browser automation tool with JavaScript injection. It measures frontend energy, scans the DOM for bloat, and calculates real-world cloud costs and CO2 emissions.

**When to use it:** When you want to measure the battery drain of HTML/CSS/JavaScript websites or identify why your frontend is draining user-device batteries. Ideal for landing pages, dashboards, and any site where mobile traffic matters.

**Installation:** Requires Playwright and the PDF export library.

```bash
python -m pip install playwright fpdf2
sudo playwright install-deps chromium
playwright install chromium
```

### How to Use

```bash
# Run the interactive web profiler
python URL_8DoTs/URL_8DoTs.py
```

> [!WARNING]
> The auto-explorer clicks up to 10 interactive elements. Only run this against localhost URLs or read-only staging pages - live production URLs risk accidental form submissions, logouts, or purchases.

**Workflow:**

1. Prompts you for a URL, such as `http://localhost:3000`.
2. Launches headless Chromium and injects a custom DOM analyzer.
3. Automatically discovers and clicks interactive elements such as tabs and buttons, mimicking real user behavior.
4. Generates a color-coded terminal report and saves `.txt`, `.md`, and `.pdf` files in the `reports/` directory.
5. **Intelligent Advisor:** Highlights specific issues such as "10 large image(s) found. Use responsive images" or "233 CSS animations running. Reduce or use prefers-reduced-motion."

**Why it matters for business:** Frontend energy is paid by your visitors, not by you - and they repay you with shorter sessions, higher bounce rates, and worse search rankings. The profiler converts abstract "performance" into joules per session, a metric that connects engineering work directly to user experience and SEO.

---

## CI/CD Energy Regression Gate

**Blocks PRs that increase CPU energy. Refuses to lie about what it measured.**

The GitHub Actions energy gate compares your pull request against a recorded baseline and fails the check when energy use exceeds your threshold. This makes energy efficiency an enforceable quality gate in the same way test coverage or linting already is.

**How a team adopts it:**

1. Run Pillar 1 with `--json` on your main branch and commit the result as the baseline.
2. Add the energy gate workflow to your repository, pointing at the baseline file and your threshold (for example 15%).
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
| **gate_action** | The pass/fail decision used by CI/CD, based on your configured threshold. |
| **CO2 estimate** | An SCI-aligned figure derived from measured energy, for sustainability reporting. |

---

## Visualizing the Output

Add screenshots of the real 8DoTs terminal reports below. Save the three images in `docs/images/`, then remove the comment markers around the image links.

### Pillar 1: Core File Profiler

<!-- Add: docs/images/core-file-profiler.png -->
<!-- ![8DoTs Core File Profiler](docs/images/core-file-profiler.png) -->

### Pillar 2: Folder Comparison Engine

<!-- Add: docs/images/folder-comparison-engine.png -->
<!-- ![8DoTs Folder Comparison Engine](docs/images/folder-comparison-engine.png) -->

### Pillar 3: Web Energy Profiler

<!-- Add: docs/images/web-energy-profiler.png -->
<!-- ![8DoTs Web Energy Profiler](docs/images/web-energy-profiler.png) -->

---

## Testing and Demo Video

A complete video walkthrough demonstrating installation, usage of all three engines, and sample test runs will be attached here.

<!-- [VIDEO PLACEHOLDER - attach demo/testing video here] -->

**Planned video sections:**

1. Environment setup and `dol8 doctor` system check
2. Pillar 1: Profiling a single script with multi-run statistics and reading the confidence labels
3. Pillar 2: A/B comparison of two project versions with the verdict output and threshold gate
4. Pillar 3: Web energy profiling of a sample site with the Intelligent Advisor findings
5. CI/CD energy gate demonstration on a pull request, showing a pass and a fail

**Testing without hardware:** The `tests/` directory contains a mocked test suite that simulates RAPL counters, so the full logic - statistics, verdicts, report generation - can be developed and verified on any operating system, including Windows, macOS, and VMs.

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

As software systems grow, so does their computational carbon footprint. 8DoTs is building toward a future where energy efficiency is a first-class citizen in software quality assurance.

Our roadmap includes:

1. **Unified CLI Experience.** Consolidating all pillars under a single, intuitive command structure, such as `dol8 compare` and `dol8 web`, with consistent flags, output formats, and configuration files.

2. **Native CI/CD Integration.** Providing out-of-the-box GitHub Actions to automatically fail pull requests that introduce energy regressions beyond a defined threshold, including baseline management, trend dashboards, and PR comment summaries.

3. **Expanded Hardware Support.** Adding detailed GPU and specialized accelerator energy profiling for machine-learning and high-performance-computing workloads, where energy per training run is becoming a primary cost and sustainability metric.

4. **Enhanced Resource Tracking.** Correlating energy spikes with specific file I/O or memory-allocation patterns to help developers optimize storage and memory efficiency, completing the picture of resource-aware profiling.

5. **Historical Trend Analysis.** Storing measurements over time so teams can watch their energy efficiency improve (or regress) across releases, and attribute changes to specific pull requests.

---

## Limitations and Solutions

We believe in transparent engineering. Below are the current limitations of the tool and the practical solutions we have implemented or recommend.

| Limitation | Impact | The 8DoTs Solution |
| --- | --- | --- |
| **Platform Restriction** | Requires bare-metal Linux. Windows and macOS do not expose RAPL. | Designate a dedicated Linux machine or CI runner specifically for energy profiling. The codebase includes a mocked test suite in the `tests/` directory so development can occur on any OS. |
| **Thermal Throttling** | Overheated CPUs slow down, artificially inflating energy metrics. | The Folder Comparison Engine includes a pre-flight thermal check and an automatic five-second cooldown between tests to ensure fair, thermally stable A/B comparisons. |
| **Frontend vs. Backend** | HTML/CSS cannot be run directly via Python like backend scripts. | Use the Web Profiler (Pillar 3). It hosts the site locally and measures the browser's CPU energy while rendering the DOM, providing frontend metrics. |
| **Multi-tenant Noise** | RAPL measures at the CPU-socket level, not per individual process. | Run 8DoTs on a dedicated, idle machine. Use the `--runs` flag to average out background operating-system noise. Disable unnecessary background services during measurement. |
| **Measurement Uncertainty** | Noisy results can tempt tools to hide uncertainty. | 8DoTs refuses to lie: high CoV values and inconclusive verdicts are reported openly rather than smoothed over. |
| **CO2 Estimation** | Carbon intensity of electricity varies by region and time. | The SCI-aligned estimate is derived from measured energy with clearly stated assumptions, suitable for reporting with your own grid factors applied. |

---

## FAQ

**Why does 8DoTs require Linux bare metal?**

RAPL energy counters are hardware registers inside Intel and AMD CPUs. The Linux kernel exposes them via `/sys/class/powercap`, but hypervisors (VMs, WSL2, most cloud instances) intercept and hide this interface from guests. There is no software workaround for missing hardware access, which is why the `doctor` command verifies it before you start.

**Can I profile code written in languages other than Python?**

Yes. Pillar 1 profiles Python scripts, Java programs, C++ programs, and compiled binaries. Anything that can be executed as a process can be measured, because measurement happens at the hardware counter level, not by code instrumentation.

**How accurate are the measurements?**

The energy figures come directly from the CPU's own RAPL counters, which are the same source used by Intel's own power analysis tools. Accuracy of the comparison between two implementations is further protected by multi-run averaging, CoV confidence labels, thermal pre-checks, and automatic cooldowns. The one derived number is CO2, which is an estimation from measured energy using stated grid-carbon assumptions.

**What does "refuses to lie about what it measured" mean?**

When measurement noise is too large relative to a delta, 8DoTs reports the result as inconclusive instead of declaring a winner. It never rounds away uncertainty, fabricates precision, or passes a regression that exceeds the configured threshold.

**My CoV is high. What should I do?**

Close browsers and background applications, stop unneeded services, ensure the machine is on AC power with a cool CPU, and increase `--runs`. If CoV remains high, another process is consuming CPU - find it with `top` or move profiling to a dedicated machine.

**Is it safe to apply the udev rule?**

Yes. The rule sets powercap access to read-only (0444). 8DoTs only ever reads counters; it never writes to them. Read-only access follows the principle of least privilege.

---

## Contributing

Contributions are welcome. A few guidelines:

- **Energy measurements** submitted in issues or PRs should include the `dol8 doctor` output and the CoV of the runs, so results can be reproduced.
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
