# 8DoTs v0.5 — developer smoke test

Run these after cloning, before trusting the tool on your machine. Everything
uses the committed fixtures in `tests/baseline/` — total time under 10 minutes.
Build first: `cargo build --release` (Rust 1.75+), binary at
`target/release/dol8` (`dol8.exe` on Windows).

Exit codes: 0 pass, 1 regression, 2 error / refused (incl. dependency
preflight), 3 cross-tier comparison refused.

## Automated suite

- [ ] `cargo test` — all green (28 tests: wrap math, stats, fail-closed
      verdicts, dependency advisor, preflight fixture). Runs on any OS.

## Manual checklist

### 1. `dol8 doctor`

- [ ] The tier line matches this machine (see the platform/tier matrix in the
      README). No invented numbers: proxy tiers are labeled
      `MEDIUM_PROXY`/`LOW_PROXY`, never "exact joules".

```text
[tier D via nt-util-x-tdp | confidence MEDIUM_PROXY | callntpowerinformation-x-tdp]
[note] frequency+utilization model; estimate only, do not hard-gate
```

(Windows without the Intel PCM driver — a Tier D machine reports exactly this.)

### 2. Single run with CoV label

- [ ] `dol8 run tests/baseline/old_project/main.py --runs 3` prints a report
      with a run CoV label and exits 0.

```text
[check-deps] all imports resolvable
[idle baseline] 0.000 W over 5.0s
[run] status 0 | 0.101s | gross 0.000 J | net 0.000 J
...
run CoV: 0.00%  (HIGH CONFIDENCE)
```

### 3. Folder comparison verdict JSON

- [ ] `dol8 compare-folders tests/baseline/old_project tests/baseline/new_project --runs 5 --json out.json`
      produces `out.json` containing `schema_version: 3`, `delta_pct`,
      `confidence`, `gate_action`.

### 4. Gate baseline saves

- [ ] `dol8 gate save out.json --out baseline.json` saves the baseline.

### 5. Hard gate fires

- [ ] Re-run step 2 with `--gate-baseline baseline.json --threshold 0.0001`
      (artificially low) — exit code 1, `[gate] fail`.

### 6. Cross-tier refusal

- [ ] Point `--gate-baseline` (or `compare-folders --baseline-tier-check`) at
      a baseline whose tier differs from this machine — exit code 3,
      `CROSS-TIER COMPARISON REFUSED`.

### 7. Honest refusal where measurement is impossible

- [ ] On Windows without the PCM driver: `dol8 boot-energy` exits 2 with an
      honest message instead of a fabricated number.

### 8. No orphan processes

- [ ] Create `spawn_children.py` that spawns subprocesses and sleeps past
      `--timeout 5`. Run `dol8 run spawn_children.py --timeout 5`, then check
      Task Manager (Windows) or `ps` (Linux/macOS): no orphans left after the
      timeout kill.

## Dependency Error Advisor

- [ ] `dol8 run` on a script with a missing top-level import exits 2
      **before measuring** (no idle-baseline lines in the output):

```text
MISSING: definitely_not_a_module_xyz -> not in fix database - search: https://pypi.org/search/?q=definitely_not_a_module_xyz
[warn] verify the exact package name before installing - misspellings are a typosquatting risk
DoL8: dependency preflight failed - the run would die on a missing module. Nothing was measured, no joules wasted.
```

- [ ] A typo (`import pandass`) gets a suggestion, never an invented package:

```text
MISSING: pandass -> not in fix database; did you mean 'pandas'? fix: pip install pandas (source: pypi.org/project/pandas)
```

- [ ] Install the missing package, re-run — preflight prints
      `all imports resolvable` and the measured run proceeds.
- [ ] A runtime-only failure (import inside a function) with
      `--no-check-deps` still gets diagnosed after the run; `--json` output
      contains a `diagnostics` array with `error_type`, `missing`,
      `suggested_fix`, `fix_source`, `confidence`, `wasted_energy_j`.
- [ ] `compare-folders` with one broken side writes
      `"invalid": "missing_dependency"` on that side in the verdict JSON,
      `gate_action: "refuse"`, exit 2 — never an energy "inconclusive".

## Hardware validation (ignored tests — not CI)

Golden tests run with `cargo test -- --ignored` on real machines. Status:

- [ ] Linux bare metal: dol8 joules vs raw
      `/sys/class/powercap/intel-rapl:0/energy_uj` deltas, +/-2%
- [ ] Windows + Intel PCM: dol8 joules vs PCM's own energy column, +/-5%
- [ ] macOS: dol8 joules vs a manual `powermetrics` sample, +/-10%
- [ ] Thermal: sustained load triggers throttle-event detection
- [ ] 1-hour soak: `dol8 watch` memory stable, no baseline drift

Until these pass, Linux and macOS backends compile in CI but are **not
hardware-validated**.
