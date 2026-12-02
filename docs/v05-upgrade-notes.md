# 8DoTs v0.5 upgrade notes — placeholders replaced during the AI-assisted port

This file records what the v0.5 cross-platform upgrade changed relative to the
original upgrade guide, so future contributors (and future AI sessions) can
tell original guide text from completed code. v0.5 lives on the
`rust-cross-platform` branch as one Rust workspace:

- `crates/dol8-core` — detection, backends, meter, stats, runner, compare
- `crates/dol8-cli` — the `dol8` binary (clap CLI)

## Placeholders the guide left, and what replaced them

### 1. Windows `cpu_utilization`

The guide referenced a `cpu_utilization` quantity without defining where it
comes from. Replaced by `backend/windows.rs`:

- Tier D: `CallNtPowerInformation(ProcessorInformation)` for per-processor
  frequency + `GetSystemTimes` for idle/total deltas. Estimate model:
  `P = util x TDP x (CurrentMhz / MaxMhz)`.
- Honest note added in the module header: the NT power API exposes no watts.
  Real joules on Windows come from Intel PCM only. Reports are labeled
  `MEDIUM_PROXY` for the estimate — never "joules".

### 2. Transmute placeholder

The guide's raw-pointer sketch contained an unsafe transmute placeholder for
cross-thread state. Replaced with safe concurrency primitives —
`Mutex`/`Arc`/`AtomicBool` (e.g. `PcmBackend.child`, `PcmBackend.latest`) —
so the crate compiles without `unsafe` shared-state tricks. Remaining
`unsafe` blocks are limited to FFI/OS calls (`prctl`, Job Objects, Job Object
assignment) where a transmute would be both wrong and unnecessary.

### 3. `WallTimeBackend`

The guide named a wall-time backend but left it unimplemented. Implemented as
the Tier E backend in `backend/estimate.rs`: reports elapsed time only, claims
zero joules, confidence `LOW_PROXY`. It is the last-resort fallback when not
even utilization sampling is possible.

### 4. PCM lifecycle hooks

The guide called for Intel PCM integration without lifecycle semantics. Now:

- `CounterBackend::activate()` / `deactivate()` lifecycle hooks in
  `backend/mod.rs` (defaults are no-ops, so RAPL needs none).
- `backend/windows.rs::PcmBackend::activate()` spawns `pcm -csv` as a child,
  a reader thread keeps the latest cumulative per-socket Package/DRAM energy,
  and `deactivate()` terminates the child. The Meter drives these hooks
  (`meter.rs`), so PCM is started/stopped once per measurement, not leaked.
- Probe (`probe_pcm`) fails honestly when the `pcm` binary or driver is
  missing, which is how `dol8 doctor` and the Tier D fallback decide.

### 5. Process containment (guide promised "no orphan processes")

`runner.rs` replaces the guide's TODO with:

- Unix: new process group + `killpg(SIGKILL)`, and
  `prctl(PR_SET_CHILD_SUBREAPER)` so orphaned grandchildren are reaped.
- Windows: Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, assigned
  immediately after spawn; `TerminateJobObject` plus closing the job handle
  kills the whole tree.

### 6. Counter wraparound

The guide flagged RAPL counter wraparound as an open problem. `delta_uj()`
handles it, requires `max_energy_range_uj` to be readable (refuses to guess
otherwise), and never hardcodes counter widths. Ported test:
`delta_wraparound` / `delta_wraparound_refuses_without_range`.

### 7. Tier detection

`detect.rs` replaces Python `capabilities.py::get_current_tier()`:
OS/VM/hypervisor detection, CPU vendor/model, TDP probing, then
`best_backend()` picks the best honest tier per machine.

## Deviations from the guide

- Exit codes are preserved from v0.4 (0 pass / 1 regression / 2 error /
  3 cross-tier refusal). `run`/`compare-folders` additionally exit 2 from the
  dependency preflight before any measurement (see below).
- The JSON schema stays at `schema_version: 3` with the same keys as
  `compareJ.py`; the Dependency Error Advisor adds an optional
  `diagnostics` array.

## Dependency Error Advisor (new in v0.5, not in the guide)

Spec source: the v0.5 test plan document. Implemented in
`crates/dol8-core/src/deps.rs`:

- Preflight (`--check-deps`, on by default; `--no-check-deps` disables):
  statically scans Python imports (line-based scan, no code execution) and
  resolves them with the interpreter's own `importlib.util.find_spec`; Node
  targets are checked against `node_modules`/`package.json` walking upward
  from the script. A doomed run is refused with exit 2 before any joules are
  spent.
- Post-run: if the child exits non-zero, stderr is matched for Python
  (`ModuleNotFoundError`/`ImportError`), Node (`Cannot find module`), Rust
  (`E0432`, `use of undeclared crate or module`, `unresolved import`), Java
  (`ClassNotFoundException`/`NoClassDefFoundError`), and generic loader
  errors (`error while loading shared libraries`, `DLL load failed`,
  `command not found`).
- Fixes come only from the curated `dol8/data/fixmap.json` (embedded at
  compile time, override with `DOL8_FIXMAP`). Unknown names get a search
  URL, never an invented install command. Close typos get a "did you mean"
  suggestion plus a one-line typosquatting warning. Nothing is ever
  auto-installed.
- Failed runs report `wasted_energy_j` in the `diagnostics` array — the
  joules burned producing nothing.
- `compare-folders` marks a side `invalid: "missing_dependency"` with the
  fix instead of reporting an energy "inconclusive"; a missing library is a
  definite answer.

## Test and validation status

- `cargo test` — 28 unit tests, OS-independent (wrap math, stats, fail-closed
  verdicts, advisor matching/lookup, preflight fixture). Green on Windows;
  ubuntu + macOS runners run the same suite in CI.
- Golden hardware validation (RAPL within +/-2% on bare-metal Linux,
  powermetrics +/-10% on macOS, PCM +/-5% on Windows) is NOT yet done.
  Until then: Linux and macOS backends compile in CI but are not yet
  hardware-validated. Do not claim parity.
- Python v0.4 (`dol8/` + `rust_core/`) is kept side by side until the golden
  tests and the compareJ.py parity check pass; deletion is a separate,
  revertible commit after that.
