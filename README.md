<p align="center">
  <a href="https://uyg7x.github.io/8DoTs/"><picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/8dots-static.svg">
    <img src="docs/assets/8dots.svg" width="100%" alt="8DoTs: software energy profiler">
  </picture></a>
</p>

<p align="center">
  <a href="https://uyg7x.github.io/8DoTs/"><strong>Website</strong></a> ·
  <a href="https://www.youtube.com/watch?v=1Yq9ke75LEI"><strong>Video</strong></a> ·
  <a href="#install"><strong>Install</strong></a> ·
  <a href="#try-it-in-5-minutes"><strong>Try it</strong></a> ·
  <a href="#tested-for-real"><strong>Test results</strong></a> ·
  <a href="#known-limits"><strong>Known limits</strong></a>
</p>

<p align="center">
  <a href="https://github.com/uyg7x/8DoTs/actions/workflows/dol8-gate.yml"><img alt="Build and test status on main" src="https://github.com/uyg7x/8DoTs/actions/workflows/dol8-gate.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/uyg7x/8DoTs/releases/tag/v0.10.0"><img alt="v0.10.0 release" src="https://img.shields.io/badge/release-v0.10.0-14786b"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-2563ad"></a>
</p>

# 8DoTs

**Your tests tell you the code still works. 8DoTs helps you see what it now costs to run.**

The project is **8DoTs**. The command you type is **`dol8`**.

Listed in the Green Software Foundation's [awesome-green-software](https://github.com/Green-Software-Foundation/awesome-green-software) list, under General Purpose — Energy.

![Old version used about 13 joules, new version about 26 joules, with the same output](docs/assets/old-vs-new.svg)

## The problem

Two versions of a program can print the same answer while one does twice the work. Tests pass. Code review may miss it. You pay for it in battery, electricity, server time and heat.

| Without a check | With 8DoTs |
| --- | --- |
| "It works, merge it." | "It works, and the estimate says it uses twice the energy. Look again." |
| One timing on a busy laptop | Repeated runs, with the variation shown |
| A number with no origin | Every number says whether it was read from hardware or estimated |

## Why it matters in the AI era

AI assistants can write and rewrite code very quickly. That makes it easy to accept a change that is correct but wasteful. AI applications also retry, call tools and re-run prompts, so the cost of one correct answer is not obvious.

8DoTs gives you a repeatable question to ask: **did this change do the same job with less, or more?**

- **Code written by an assistant:** compare the old and new folders before you merge.
- **Your own AI app:** record attempts, retries, tokens and accuracy with the [agent reporter](#ai-tools-and-agents).
- **Local models:** compare energy per correct answer, when your hardware exposes counters.

It cannot see the energy used inside a cloud AI provider's servers, and it does not guess it.

## How it solves it

![Run, measure, compare, decide](docs/assets/how-it-works.svg)

### Why there is an engine

A single stopwatch reading is easy to get wrong. The engine, written in Rust, does the careful part the same way each time:

1. Runs your program several times and drops failed runs.
2. Picks the best energy source the machine offers and labels it.
3. Compares old and new against the noise between runs.
4. Refuses some comparisons, such as a baseline from a different CPU or energy source.

It ships as one binary, so profiling a native program needs no Python or Rust install.

```mermaid
flowchart LR
    A[Your program] --> B{Hardware counters?}
    B -- yes --> C[Tier A: read them]
    B -- no --> D[Tier D: estimate from CPU use]
    B -- neither --> E[Tier E: time only]
    C --> F[Report with source label]
    D --> F
    E --> F
```

> [!IMPORTANT]
> A **tier D** number is a model: CPU busy time multiplied by an assumed chip power. It is useful for spotting a large change in CPU work. It is not a meter reading. Virtual machines and most cloud CI runners are tier D or cannot measure at all.

## Install

Download the v0.10.0 binary for your machine from the [v0.10.0 release](https://github.com/uyg7x/8DoTs/releases/tag/v0.10.0). The [checksums](https://github.com/uyg7x/8DoTs/releases/tag/v0.10.0) let you confirm the file is intact.

| System | File |
| --- | --- |
| Linux x86-64 | [dol8-linux-amd64](https://github.com/uyg7x/8DoTs/releases/download/v0.10.0/dol8-linux-amd64) |
| Windows x64 | [dol8-windows-amd64.exe](https://github.com/uyg7x/8DoTs/releases/download/v0.10.0/dol8-windows-amd64.exe) |
| macOS Apple silicon | [dol8-macos-arm64](https://github.com/uyg7x/8DoTs/releases/download/v0.10.0/dol8-macos-arm64) |
| macOS Intel | [dol8-macos-amd64](https://github.com/uyg7x/8DoTs/releases/download/v0.10.0/dol8-macos-amd64) |

On Linux, rename it and check your machine:

```sh
chmod +x dol8-linux-amd64 && mv dol8-linux-amd64 dol8
./dol8 doctor
```

On Windows PowerShell, run `.\dol8-windows-amd64.exe doctor`. The [website guide](https://uyg7x.github.io/8DoTs/#install) covers PATH setup. Read the [known limits](#known-limits) first.

`python -m pip install dol8` installs the older [0.9.1 package](https://pypi.org/project/dol8/0.9.1/), not v0.10.0.

> [!NOTE]
> Release pins are waiting for the next tag. After `v0.10.1` is tagged, move these README download links and the `action-checksums.txt` pins to `v0.10.1` in the same PR that prepares the tag.

### Fixing measurement access

`dol8 doctor` reports the best available energy source and, when Tier A hardware is present but inaccessible, prints concrete fixes. Preview them without changing the system:

```sh
dol8 doctor --dry-run
```

Apply them with confirmation (`-y` skips the prompt):

```sh
dol8 doctor --fix
```

On Linux, the udev rule is syntax-checked before installation and rolled back if reloading or triggering udev fails. On macOS, the `sudoers` candidate is validated with `visudo -cf` before installation and removed again if post-install validation fails. Virtual machines and containers are told honestly that host counters cannot be enabled from inside the guest.

## Try it in 5 minutes

You need Python for the example programs.

```sh
git clone https://github.com/uyg7x/8DoTs.git
cd 8DoTs
dol8 compare-folders tests/baseline/old_project tests/baseline/new_project --entry main.py --runs 7 --threshold 5
```

The two folders print the same result, but the new one wastes work on purpose.

![Replay of an earlier recorded run that fails with a 99 percent regression](docs/assets/terminal-demo.svg)

| You see | Meaning |
| --- | --- |
| `delta_pct` | How much more (+) or less (-) energy the new version used |
| `gate_action: fail` and exit code 1 | The increase is above your threshold and the noise |
| Tier and confidence | Where the number came from and how far to trust it |

Measure one script, or save a baseline:

```sh
dol8 run busy.py --runs 5 --json run.json
dol8 gate save run.json --out baseline.json
dol8 run busy.py --runs 5 --gate-baseline baseline.json --threshold 5
```

## Checks in CI

On Linux and Windows, `compare-folders` exits 1 on a clear regression, including with estimates. Start with it as an advisory step. Make it blocking only after you have seen how noisy your runner is.

`run --gate-baseline --strict-gate` exits 1 on a clear increase. On tier D machines the verdict still says `ADVISORY`, because the number is an estimate. Without `--strict-gate` it exits 0.

For noisy runners, add sequential stopping to `run` or `compare-folders`:

```sh
dol8 compare-folders old new --entry main.py --runs 3 --target-cov 5 --max-runs 20
```

The engine keeps running until both sides meet the CoV target (or reaches `--max-runs`). Verdicts report Cohen's `effect_size` and a 95% `delta_ci95` interval; when sequential stopping is enabled, `ci_nominal` and `ci_note` make clear that the interval is not adjusted for optional stopping.

The v0.10.0 downloads include this behaviour.

## Action, containers and packages

The repository also ships a composite GitHub Action (`action.yml`) and a container image definition (`Dockerfile`):

- The Action caches baselines scoped by CPU, tier and age, verifies release downloads against pinned checksums or GitHub build provenance attestations, and gates on the result's `.gate.verdict`: `PASS`/`INCONCLUSIVE` pass, `REGRESSION` fails, and `REFUSED` warns unless `strict: true` is set (then it fails with exit 3). An estimate-tier `ADVISORY` that is a clear regression (`.gate.beyond_noise == true` and `.gate.delta_pct > .gate.threshold_pct`) is a warning with `gate-action=advisory` by default; set `block-on-estimate: true` to make that clear estimate-tier regression fail instead. Non-regression advisories pass. Its job summary includes a Markdown verdict table and collapsed raw output; set `pr-comment: true` (with workflow permission `pull-requests: write`) to post the same table on the pull request.
- The container reports Tier D estimates unless the host's `/sys/class/powercap` is bind-mounted read-only. udev rules are intentionally not shipped inside the image; install them on the Linux host.
- Release builds attest each binary's provenance, publish SHA-256 checksums, and render Homebrew, Scoop and winget manifests from the same checksums. See [`packaging/README.md`](packaging/README.md).

## AI tools and agents

Install the Python package from your checkout (needs Python 3.9+ and Rust), then wrap any program:

```sh
python -m pip install .
python -m dol8.cli agent --local-only --cpu-only --history sessions.sqlite --json session.json --html session.html -- python busy.py
python -m dol8.cli dashboard --history sessions.sqlite
```

The report shows `Unknown` for anything it could not measure or was not told. To record model usage, call one of these from your app ([dol8/usage.py](dol8/usage.py)):

| Your client | Function |
| --- | --- |
| OpenAI Responses | `openai_response` |
| Anthropic Messages | `anthropic_message` |
| Gemini generateContent | `gemini_response` |
| Local model or failed attempt | `request` |

For coding assistants there is a [skill folder](dol8-skills/README.md). Its installer currently downloads v0.9.1.

![Dashboard with recorded classifier sessions](docs/assets/session-history.png)

## Tested for real

Binaries built from this source were run on GitHub-hosted machines on 26 December 2026 ([workflow run](https://github.com/uyg7x/8DoTs/actions/runs/51936494507), [script](tools/real_run.py)). All are **virtual machines**.

Local verification on Windows (2 January 2027): **46 Rust tests passing** (`cargo test --workspace --locked`) and **133 Python tests passing**, 7 skipped (`python -m pytest -q`).

*Current local counts: 46 Rust / 133 Python tests (7 skipped).*

| Check | Linux | Windows | macOS Apple silicon | macOS Intel |
| --- | --- | --- | --- | --- |
| Energy source | estimate | estimate | time only | time only |
| `run` | ✅ | ✅ | ✅ time only | ✅ time only |
| `compare-folders` (2x slower code) | ✅ caught | ✅ caught | refuses: no energy | refuses: no energy |
| Strict gate on 2x slower code | ✅ exit 1 | ✅ exit 1 | refuses, exit 1 | refuses, exit 1 |
| `watch` | ✅ | ✅ | time only | time only |
| Python tests | 102 passed, 3 skipped | 96 passed, 9 skipped | 101 passed, 4 skipped | 101 passed, 4 skipped |

Not tested: physical machines, hardware energy counters, an external power meter, GPUs, live AI provider calls and third-party coding assistants.

## Known limits

- **Accuracy:** no platform has been checked against a calibrated meter. See the [meter protocol](docs/measurement.md).
- **Estimates:** tier D numbers follow CPU use. They are not meter readings.
- **macOS:** physical Macs have not been verified. A virtual Mac reports time only, so energy gates refuse.
- **AI skill and PyPI:** both still install 0.9.1.

## More

| Topic | Link |
| --- | --- |
| Web page energy profiler (Linux RAPL) | [CheckUrl/URL_8DoTs.py](CheckUrl/URL_8DoTs.py) |
| AI evaluation example with scored prompts | [examples/README.md](examples/README.md) |
| Method and paired benchmarks | [docs/measurement.md](docs/measurement.md) |
| Calibration protocol | [CALIBRATION.md](CALIBRATION.md) |
| Testing and verification | [TESTING.md](TESTING.md) |
| Distribution packaging | [packaging/README.md](packaging/README.md) |
| Release notes | [RELEASE_NOTES.md](RELEASE_NOTES.md) |
| Good first issues | [Issues](https://github.com/uyg7x/8DoTs/labels/good%20first%20issue) |
| Contributing | [CONTRIBUTING.md](CONTRIBUTING.md) |

Testing on a real Linux, Windows or Mac machine is the most useful contribution right now. Include your `dol8 doctor` output.

Released under the [MIT License](LICENSE).
