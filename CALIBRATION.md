# 8DoTs Physical-Meter Calibration Protocol

This document defines how to validate the numbers 8DoTs reports against an
independent physical measurement. It is a **protocol and reporting template** —
as of this writing the study has **not yet been run**, so no calibration
claims are made anywhere in this repository.

## Why this exists

8DoTs reads hardware counters (RAPL, `powermetrics`, Intel PCM) and, where
those are hidden, falls back to a clearly labeled estimate tier. A counter can
be wrong or virtualized; the only way to know how close the reported joules are
to wall energy is to measure the same workload with an external meter and
publish both traces.

## Equipment

- A wall-plug power meter with at least 0.1 W resolution and logging,
  for example a Yokogawa WT310, a Zes Zimmer LMG95, or a calibrated smart plug
  with ≥1 Hz logging for coarser checks.
- A machine that can idle with the workload isolated to one CPU package.
- The release binary for the platform under test (record the version/commit).
- `dol8 doctor` output and the raw `--json` result for every run.

## Procedure

1. **Record the environment.** Platform, CPU model, kernel/OS version, number
   of active cores, background load, ambient temperature, power plan
   (`balanced`/`performance`), and `dol8 doctor` output.
2. **Idle baseline.** Measure idle wall power for 5 minutes with the meter and
   the `dol8` idle reading. Report idle offset separately; `dol8` subtracts an
   idle baseline from measured energy.
3. **Workloads.** Use at least the built-in suite (`busy.py`,
   `tests/baseline/old_project/main.py`, `tests/baseline/new_project/main.py`)
   plus 2–3 representative workloads. Keep each run ≥10 s so the meter's
   integration error is small.
4. **Paired runs.** For each workload run `dol8 run --runs N` (N ≥ 10, or use
   `--target-cov 2` with `--max-runs 50`) and simultaneously log the wall
   meter. Interleave at least 3 meter runs and 3 `dol8` runs with cool-down
   gaps; reject any run whose ambient temperature or background load drifted.
5. **Compare.** For each run compute the relative error
   `(dol8_joules - meter_joules) / meter_joules`. Report mean, standard
   deviation, and 95% CI of the relative error across runs.
6. **Report honestly.** Publish the raw meter logs, the raw `dol8` JSON, the
   command lines, and the exact binary checksum. If a target is missed, say so.

## Acceptance targets

| Platform | Tier | Source | Target agreement vs. independent meter |
| --- | --- | --- | --- |
| Linux bare metal | A | RAPL sysfs | ±2% on package power |
| macOS (Apple silicon / Intel) | A | `powermetrics` | ±10% |
| Windows bare metal | A | Intel PCM | ±5% |
| Any (fallback) | D | NT util × TDP / `psutil` model | Not calibrated — estimates only; never reported as measured |

Tier A counters measure the CPU package/SoC, not the whole machine; include
displays, VRMs, and peripherals in the meter-side accounting when comparing,
or restrict the comparison to CPU package energy and state that clearly.

## Current status

| Study | Status | Result |
| --- | --- | --- |
| Linux RAPL vs. wall meter | **Not run** | — |
| macOS `powermetrics` vs. wall meter | **Not run** | — |
| Windows Intel PCM vs. wall meter | **Not run** | — |

When a study runs, add a row with the date, hardware, binary SHA-256, mean
relative error, 95% CI, and links to the raw traces (stored under
`calibration/<platform>/<date>/`). Until then, README language stays
"hardware validation pending" and releases remain **prerelease**.

## Reporting template

```markdown
### <Platform> — <date>
- Hardware: <CPU>, <kernel/OS>, <cores>, <power plan>
- Binary: dol8 <version>, sha256 <digest>
- Meter: <make/model>, <sample rate>
- Workloads: <list>
- Result: mean error <x>% (95% CI <a>%–<b>%), n=<runs>; target ±<t>% -> <PASS/MISS>
- Raw data: <path or artifact link>
- Notes/caveats: <thermal drift, background load, missing domains>
```
