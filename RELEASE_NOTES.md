# 8DoTs release notes

## Unreleased · Python source

- Run an instrumented command with `python -m dol8.cli agent`. Terminal, local JSON and offline HTML reports show usage, device coverage and quality checks. Provider energy needs independent request-level evidence.
- Linux RAPL package and explicitly selected NVIDIA cumulative energy counters cover shared devices. Physical calibration is pending. There is no measured energy result for the [local classification exercise](examples/README.md).
- Python `run` now evaluates each target and excludes failed executions from aggregation. Recreate legacy baselines using schema 2 reports. The default comparison is advisory. Use `--strict-gate` only on qualified hardware.
- Hosted checks exercise correctness and fixtures. They do not measure PR energy savings.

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
