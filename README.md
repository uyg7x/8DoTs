# 8DoTs

Measure software energy use, check AI task quality and compare runs on the same hardware.

[![CI](https://github.com/uyg7x/8DoTs/actions/workflows/dol8-gate.yml/badge.svg)](https://github.com/uyg7x/8DoTs/actions/workflows/dol8-gate.yml)
[Release notes](RELEASE_NOTES.md) · [AI examples](examples/README.md) · [Coding agent skill](dol8-skills/README.md) · [Website](https://uyg7x.github.io/8DoTs/)

**0.10.0 release candidate.** The published [v0.9.1 binaries](https://github.com/uyg7x/8DoTs/releases/tag/v0.9.1) predate these changes. Use this checkout for the new gates, dashboard and classifier.

## Start here

| Goal | Command from the repository root | Requirements |
| --- | --- | --- |
| See agent options | `python -m dol8.cli agent --help` | Python 3.9+ |
| Monitor devices and session history | `python -m dol8.cli dashboard --history sessions.sqlite` | Python, modern browser |
| Profile a script | `dol8 run busy.py --runs 5 --json run.json` | Rust CLI or Python package with classic Linux RAPL support |
| Compare folders | `dol8 compare-folders old/ new/ --entry main.py` | Rust CLI |

### Python

The agent and local dashboard can run directly from source. To install the full package in a virtual environment, use a compatible wheel or build with Rust installed.

```bash
python -m venv .venv
source .venv/bin/activate  # Windows PowerShell uses .venv\Scripts\Activate.ps1
python -m pip install .
python -m dol8.cli agent --help
```

For NVIDIA support use `python -m pip install '.[gpu]'`. The Python and Rust installations both provide a command named `dol8`. Use `python -m dol8.cli` to select Python explicitly.

### Rust

```bash
cargo build --locked --release
./target/release/dol8 doctor
./target/release/dol8 run busy.py --runs 5 --json run.json
```

On Windows use `target\release\dol8.exe`. The Rust `agent` command launches the matching Python package in isolated mode. Set `DOL8_PYTHON` to the interpreter in the environment where you installed the wheel. Other native commands work without Python unless the target needs it.

## AI Agent Energy Report

Run the dashboard and the monitored application in separate terminals using the same history path.

```bash
python -m dol8.cli dashboard --history sessions.sqlite
python -m dol8.cli agent --history sessions.sqlite --json run.json --html run.html -- python your_agent.py
```

Open <http://127.0.0.1:8765>. The live counters cover the entire device since the monitor started. Saved rows represent individual workload sessions. The dashboard can compare matching successful sessions and keeps up to 200 local summaries. It replaces the older FastAPI monitor. The legacy database stays untouched.

[Instrument your client](examples/README.md) to count attempts, tokens and scored prompts. Final responses from OpenAI, Anthropic and Gemini are supported. Remote energy remains unknown without provider evidence. Missing counters leave the total, electricity cost and LED equivalent unavailable.

**Reproducible example.** On the same 12 README lines, the original classifier scored 6/12. A nearest-centroid classifier using frozen SmolLM2 features and separate training text scored [9/12](examples/results/centroid.json). The host exposed no CPU energy counters. This small exercise tests quality and reporting only.

## Energy gates

Use one engine per experiment. Run the first two commands on the base revision and the third on the candidate using the same target path and inputs.

```bash
dol8 run busy.py --runs 10 --json base.json
dol8 gate save base.json --out baseline.json
dol8 run busy.py --runs 10 --gate-baseline baseline.json --threshold 5 --json candidate.json
```

Both `run` commands use a 5% default threshold, advisory mode and schema 2 baselines keyed by workload. Regenerate legacy baselines. The CPU, backend, domains and energy basis must match. Failed executions, timeouts, unresolved measurements and fewer than two retained samples cannot establish a baseline. Read each target's verdict and reason in JSON.

Use `--strict-gate` only after qualification. It returns 1 on a regression or refusal. Execution errors take precedence. Inconclusive and advisory comparisons do not prove an improvement.

The [paired workflow](.github/workflows/paired.yml) compares the actual PR base and head statistics code with identical inputs. Hosted runners often lack energy counters. In that case the comparison records elapsed times and refuses an energy verdict. See [measurement and benchmark guidance](docs/measurement.md).

## Coverage and limitations

- **CPU** uses shared Linux package counters for agent sessions. Allow read access to the relevant powercap files. Hypervisors may hide them.
- **GPU** requires an explicit physical UUID and NVML cumulative energy support. Shared GPU use affects the results.
- **Rust** also provides macOS and Windows backends, estimation tiers, `watch`, `boot-energy` and dependency diagnostics. Check the backend with `doctor`. A proxy is unsuitable for enforcing hardware energy budgets.
- **Other tools** include the [web profiler](CheckUrl/) and [Python folder comparison](CompareFolder/). Their formats and dependencies differ.

## Development

```bash
cargo test --workspace --locked
python -m pip install pytest
DOL8_BIN="$PWD/target/release/dol8" python -m pytest -q tests
```

The Linux executable integration test requires a release build. Native Python tests require the PyO3 extension. See [CONTRIBUTING.md](CONTRIBUTING.md), [issue #58](https://github.com/uyg7x/8DoTs/issues/58) and the [MIT license](LICENSE).
