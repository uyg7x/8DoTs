# FOUND_BUGS.md

Bugs found while executing FIXES.md that are not part of any task, logged per ground rule 4.

## Found during Phase 1 (Task 1.1)

- `dol8/compare.py` had a stray block above the module docstring: an
  unconditional `import dol8_core` and a `compare_folders_rust()` wrapper, with
  `from __future__ import annotations` at line 15 (SyntaxError). Fixed as part
  of Task 1.1 so the package imports at all: `from __future__` moved to the
  top, `dol8_core` import made lazy inside `compare_folders_rust`.
- `dol8/compare.py::compare_folders_rust` calls `dol8_core.compare_folders`,
  which does not exist in the Rust module (the real API is `run_comparison`).
  The function would raise AttributeError on every call. No caller found.
  Follow-up: wire it to `run_comparison` or delete the function.

## Found during Phase 3 (Task 3.1)

- Real CPU time is still unimplemented (FIXES.md Phase 8): Tier E measures
  wall time via `Instant::now()`. Follow-up: `wait4`/`rusage` on Linux,
  `GetProcessTimes` on Windows. `calibrate.py` also stores wall time in a
  variable named `cpu_time` when building calibration features — same
  mislabeling, left alone per ground rule 1.

## Deviation from the FIXES.md plan (Phase 5)

- FIXES.md Task 2.3's guard snippet only refuses on empty or all-zero
  samples, but its own Task 5.2 test (`test_single_sample_refuses`) requires
  a single non-zero sample to refuse too. A one-sample set has no variance
  estimate, so refusing is correct. Implemented the guard as
  `n < 2` (covers empty) plus the all-zero checks, and widened the reason
  string accordingly. All other behavior of `regression_verdict` unchanged.
