# 8DoTs release notes

## 0.10.0 release candidate

- **Compatibility change.** Rust and Python `run` now use a 5% default and an advisory policy. Use `--strict-gate` for blocking. Regenerate baselines with schema 2. Single-target and folder comparison commands have distinct contracts.
- **Failed runs.** The Rust CLI excludes failed and timed-out samples, records failures and refuses incomplete baselines. Schema 2 preserves per-target decisions.
- **AI reporting.** A passing timing check alone cannot establish quality. OpenAI, Anthropic and Gemini usage adapters process final responses locally. No server joules are inferred. The Rust agent bridge requires the matching Python wheel.
- **Live dashboard.** Run `python -m dol8.cli dashboard --history sessions.sqlite` and add `--history sessions.sqlite` to agent runs. This replaces the FastAPI dashboard and its start/stop API. Existing legacy history is not migrated.
- **Reproducibility.** The [classification exercise](examples/README.md) reached 9/12 on its development set. The paired workflow compares the real PR revisions. [Independent meter comparison](docs/measurement.md) needs readings from external equipment. Calibration is pending.

## v0.9.1 · 16 December 2026

[Published release](https://github.com/uyg7x/8DoTs/releases/tag/v0.9.1) · [source](https://github.com/uyg7x/8DoTs/tree/92beea908a59d660fb8bc26ff82be017a2bef5e3)

GitHub lists this tag as a regular release. Its original text refers to v0.5.0 and lists different filenames. The actual downloadable binaries are below.

| System | Asset |
| --- | --- |
| Linux x86-64 | `dol8-linux-amd64` |
| macOS Intel | `dol8-macos-amd64` |
| macOS Apple silicon | `dol8-macos-arm64` |
| Windows x86-64 | `dol8-windows-amd64.exe` |

All four downloads matched the published `checksums.txt` during this review. On Linux x86-64, `--version` printed `dol8 0.9.1`. The binary lists `run`, `compare`, `compare-folders`, `watch`, `boot-energy`, `doctor`, `gate` and `help`. The new Python agent reporter is outside this release. Checksums confirm file integrity. They say nothing about sensor accuracy.
