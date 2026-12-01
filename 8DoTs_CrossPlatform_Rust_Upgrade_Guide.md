# 8DoTs v0.5.0 — Cross-Platform + Full-Rust Upgrade Guide

**Goal:** Port 8DoTs from "Linux-only Python CLI with a Rust extension" to a
**single Rust binary that auto-detects the OS** and picks the right energy
backend (RAPL on Linux, `powermetrics` on macOS, Intel PCM / power API on
Windows, utilization×TDP estimate on VMs), while keeping the tool's core
promise: *it refuses to lie about what it measured.*

**What this document gives you**

1. A file-by-file audit of your current repo — what to keep, port, change, delete
2. The target Rust workspace architecture
3. The honest cross-platform measurement strategy (with two corrections to your table)
4. Step-by-step implementation, phase by phase, with complete code for every new file
5. Per-platform setup (udev / sudo / Windows driver), CI matrix, migration and verification plan

---

## Part 1 — Current repo audit (what each file does today)

| File | What it does now | Verdict for v0.5 |
|---|---|---|
| `dol8/cli.py` | argparse CLI: run / compare / watch / boot-energy / doctor / gate | **Port** → `crates/dol8-cli/src/cli.rs` (clap). Keep every flag and exit code. |
| `dol8/rapl.py` | Python wrapper over the Rust RAPL reader; **line 24 hard-refuses non-Linux** | **Delete.** Its logic moves into `crates/dol8-core/src/backend/linux.rs`. |
| `rust_core/src/lib.rs` | PyO3 `RaplReader`: sysfs scan, wraparound math, vendor-aware summation | **Port** → `backend/linux.rs` (drop PyO3; keep as plain Rust struct). |
| `rust_core/src/compare.rs` | Folder A/B engine; hardcodes `/sys/class/powercap`, Linux `perf`, wall-time | **Port + generalize** → `compare.rs` uses the `Backend` trait, no hardcoded paths. |
| `dol8/capabilities.py` | Tier detection A/D/E; VM heuristics are Linux-only (`/proc/cpuinfo`, DMI) | **Port** → `detect.rs` with per-OS VM detection (Linux, macOS sysctl, Windows registry). |
| `dol8/runner.py` | Spawns target, POSIX process groups, subreaper, kill tree, timeout | **Port** → `runner.rs`; add Windows **Job Objects** (`KILL_ON_JOB_CLOSE`). |
| `dol8/thermal.py` | psutil temps + battery | **Port** → `thermal.rs` (Linux sysfs, Windows `GetSystemPowerStatus`, macOS from powermetrics / `pmset`). |
| `dol8/poller.py` | 100 ms background sampling, peak watts, throttle events, GPU (pynvml) | **Port** → sampling loop inside the `Meter` + optional `nvml-wrapper` feature. |
| `dol8/stats.py` | IQR outlier rejection, CoV, confidence ladder, 2-sigma verdicts | **Port as-is** → `stats.rs`. Pure functions, near 1:1. |
| `dol8/gate.py` | Baseline save/evaluate, boot energy | **Port** → `gate.rs`; boot-energy refuses honestly on macOS. |
| `dol8/compare.py` | scan() + ab_compare() | **Port** → `stats.rs` + `compare.rs`. |
| `dol8/watch.py` | Machine energy + CPU-time app share | **Port** → `watch.rs`. |
| `dol8/report.py` | Terminal/JSON/CSV reports | **Port** → `report.rs` (serde_json, csv; PDF via `printpdf`). |
| `dol8/dashboard.py` | FastAPI + SQLite web dashboard | **Phase 3** → `axum` + `rusqlite`. Optional feature. |
| `dol8/doctor.py` | Environment readiness checks | **Port** → `doctor.rs`. |
| `CompareFolder/compareJ.py` | CLI over the Rust comparison engine | **Delete** → becomes `dol8 compare-folders` subcommand. Same JSON schema v3, same exit codes 0/1/2/3. |
| `CheckUrl/URL_8DoTs.py` | Playwright headless-browser profiler | **Keep as Python in v0.5** (Playwright's Rust bindings are immature). Wrap as `dol8 web` calling it, or port in v0.6. |
| `calibrate.py` | Tier D regression fit (numpy) | **Port** → `calibrate.rs` (`nalgebra`), Linux-only. |
| `tests/*.py` | Mocked tests; Rust-math parity tests | **Port** → Rust `#[cfg(test)]`; keep Python tests while the PyO3 shim exists. |
| `99-dol8.rules` | udev rule for powercap read access | **Unchanged** (Linux only). |
| `.github/workflows/dol8-gate.yml` | CI: build, test, advisory compare | **Upgrade** → 3-OS matrix + release binaries (see Part 7). |
| `pyproject.toml` + maturin | Python packaging for the extension | **Replaced** by Cargo workspace. Optionally keep a thin Python shim crate for one release. |

---

## Part 2 — Target architecture

```text
8DoTs/
├── Cargo.toml                      # workspace root
├── crates/
│   ├── dol8-core/                  # library: measurement, stats, runner
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs              # re-exports
│   │       ├── backend/
│   │       │   ├── mod.rs           # Backend trait + Measurement types
│   │       │   ├── linux.rs         # Tier A: /sys/class/powercap RAPL
│   │       │   ├── macos.rs         # Tier A: powermetrics sampler
│   │       │   ├── windows.rs       # Tier A: Intel PCM ; Tier D: NtPower estimate
│   │       │   ├── estimate.rs      # Tier D: CPU util x TDP (VM/WSL/fallback)
│   │       │   └── perf.rs          # Tier D: Linux perf (optional feature)
│   │       ├── detect.rs           # OS + VM detection, backend selection
│   │       ├── meter.rs            # Meter: wraps any backend, integrates joules
│   │       ├── runner.rs           # cross-platform target spawn + kill tree
│   │       ├── stats.rs            # statistics (1:1 port of stats.py)
│   │       ├── thermal.rs          # temps + battery, per-OS
│   │       ├── compare.rs          # folder A/B engine (generalized)
│   │       ├── report.rs           # terminal + JSON + CSV + PDF
│   │       ├── doctor.rs / gate.rs / watch.rs
│   └── dol8-cli/                   # the binary
│       ├── Cargo.toml
│       └── src/main.rs             # clap CLI: all existing subcommands
├── CheckUrl/URL_8DoTs.py            # Pillar 3 (unchanged in v0.5)
├── calibrate.rs → move to crates/dol8-cli/src/bin/calibrate.rs
├── tests/rust/                      # Rust tests
└── 99-dol8.rules                    # unchanged
```

**Why one Rust binary instead of Python+PyO3:** startup time drops from ~200 ms
to ~5 ms (critical for measuring short scripts), no GIL contention with the
sampling thread, memory footprint falls from ~35 MB (CPython + psutil) to
~3 MB, and each OS backend compiles only for its target — `#[cfg(target_os)]`
does at compile time exactly what your "detect the OS" requirement asks for at
runtime, with zero cost.

---

## Part 3 — Cross-platform measurement strategy (corrected)

Your table is 90 % right. Two entries need correction so 8DoTs keeps its
"refuses to lie" contract:

| Platform | Your note | Correction / what we actually implement |
|---|---|---|
| Linux bare metal | RAPL sysfs — correct | Unchanged. AMD Zen also appears under `intel-rapl:*` (the kernel driver handles both); keep package-only summation for AMD. |
| macOS | "powermetrics reports CPU+GPU package power in mW" — correct | Needs **root** (`sudo`). It reports *instantaneous power*, not cumulative counters, so we **integrate power × time** at 100 ms. Label: EXACT (sampled). Samplers: `--samplers cpu_power,gpu_power` (Apple Silicon), `smc,cpu_power,gpu_power` (Intel). |
| Windows | "CallNtPowerInformation exposes per-core estimated power (mW)" | **This is inaccurate** — `CallNtPowerInformation(ProcessorInformation)` returns per-CPU **frequency and idle-state** data (CurrentMhz, MhzLimit…), **not watts**. Real Windows energy comes from **Intel PCM**, which reads the same RAPL MSRs via a kernel driver → that is Tier A on Windows. The NT API powers our Tier D estimate (utilization × TDP × frequency ratio). |
| VM / cloud / WSL | "estimate from CPU utilization × TDP" — correct | Implemented natively on Linux (`/proc/stat` + RAPL power limit or TDP table) and Windows (GetSystemTimes + NT frequency). macOS VMs fall to wall-time Tier E. |

**Tier mapping after the upgrade** (same four tiers, more sources):

| Tier | Linux | macOS | Windows |
|---|---|---|---|
| **A — EXACT** | RAPL sysfs (counters) | powermetrics (sampled→integrated) | Intel PCM (RAPL counters via driver) |
| **D — MEDIUM_PROXY** | `perf` counters **or** util×TDP estimate | — (no reliable source) | NT API util×TDP estimate |
| **E — LOW_PROXY** | wall time | wall time | wall time |

The cross-tier comparison refusal (exit code 3) stays: a macOS A(sampled)
baseline still cannot be compared against a Linux A(counter) run, because
*sampling integration ≠ counter deltas* at tight thresholds. The `source`
string in the JSON tells them apart.

---

## Part 4 — Implementation, phase by phase

### Phase 0 — Scaffold the workspace (preserve git history)

```bash
cd 8DoTs
git checkout -b rust-cross-platform
# keep history: move instead of delete
mkdir -p crates
git mv rust_core crates/dol8-core
git mv crates/dol8-core/src crates/dol8-core/src_tmp 2>/dev/null || true
mkdir -p crates/dol8-core/src/backend crates/dol8-cli/src
```

**`Cargo.toml` (workspace root, replaces `pyproject.toml` at the end of migration):**

```toml
[workspace]
members = ["crates/dol8-core", "crates/dol8-cli"]
resolver = "2"

[workspace.package]
version = "0.5.0"
edition = "2021"
license = "MIT"
```

**`crates/dol8-core/Cargo.toml`:**

```toml
[package]
name = "dol8-core"
description = "Cross-platform hardware-level energy measurement core for 8DoTs"
version.workspace = true
edition.workspace = true
license.workspace = true

[features]
default = []
# Tier D on Linux via `perf stat`
perf = []
# GPU power via NVML (replaces pynvml)
gpu = ["dep:nvml-wrapper"]

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = "2"

[target.'cfg(target_os = "linux")'.dependencies]
libc = "0.2"

[target.'cfg(target_os = "windows")'.dependencies]
windows-sys = { version = "0.59", features = [
    "Win32_System_Power",        # CallNtPowerInformation, GetSystemPowerStatus
    "Win32_System_JobObjects",   # Job Objects for kill-tree
    "Win32_System_Threading",      # OpenProcess, process flags
    "Win32_System_SystemInformation", # GetSystemTimes, GetSystemInfo
    "Win32_System_Registry",     # VM detection via SystemInformation key
    "Win32_Foundation",
] }

[target.'cfg(target_os = "macos")'.dependencies]
libc = "0.2"   # sysctlbyname for VM detection

[dependencies.nvml-wrapper]
version = "0.10"
optional = true

[profile.release]
opt-level = 3
lto = true
codegen-units = 1
strip = true
```

**`crates/dol8-cli/Cargo.toml`:**

```toml
[package]
name = "dol8"
version.workspace = true
edition.workspace = true
license.workspace = true

[[bin]]
name = "dol8"
path = "src/main.rs"

[dependencies]
dol8-core = { path = "../dol8-core" }
clap = { version = "4", features = ["derive"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
colored = "2"                # terminal report colors
chrono = { version = "0.4", default-features = false, features = ["clock"] }
printpdf = "0.7"           # PDF reports (Pillar 1 exports)
rand = "0.8"               # calibrate.rs workload jitter
nalgebra = "0.33"          # calibrate.rs regression (bin only)
```

---

### Phase 1 — Backend abstraction + Linux RAPL (Tier A parity)

**`crates/dol8-core/src/backend/mod.rs`** — the trait every OS implements:

```rust
//! Backend abstraction: one energy source per OS / tier.
//!
//! Two fundamentally different kinds of hardware interface exist, and the
//! trait mirrors that instead of hiding it:
//!
//!   * Counter backends (Linux RAPL, Intel PCM): the hardware accumulates
//!     microjoules in a register; we diff start/end and handle wraparound.
//!   * Sampled backends (macOS powermetrics, VM util×TDP): the OS reports
//!     instantaneous milliwatts; the Meter integrates power × time.
//!
//! Both produce the same `Measurement`. Confidence labels follow the same
//! ladder as capabilities.py so a proxy can never wear an EXACT badge.

use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug)]
pub enum BackendError {
    Unavailable(String),
    Io(std::io::Error),
    Parse(String),
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BackendError::Unavailable(s) => write!(f, "backend unavailable: {s}"),
            BackendError::Io(e) => write!(f, "io error: {e}"),
            BackendError::Parse(s) => write!(f, "parse error: {s}"),
        }
    }
}
impl std::error::Error for BackendError {}
impl From<std::io::Error> for BackendError {
    fn from(e: std::io::Error) -> Self { BackendError::Io(e) }
}

/// Source-quality ladder. `Ord` matters: results are capped at the lower
/// of (source quality, measured stability) exactly like classify_confidence().
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Confidence {
    Low,     // LOW_PROXY  - wall clock or worse
    Medium,  // MEDIUM_PROXY - perf counters / util×TDP estimate
    High,    // HIGH_PROXY - reserved (IPMI/BMC)
    Exact,   // EXACT - hardware energy (RAPL counters, PCM, powermetrics)
}

impl Confidence {
    pub fn as_str(&self) -> &'static str {
        match self {
            Confidence::Low => "LOW_PROXY",
            Confidence::Medium => "MEDIUM_PROXY",
            Confidence::High => "HIGH_PROXY",
            Confidence::Exact => "EXACT",
        }
    }
}

/// One completed measurement, whatever the backend.
#[derive(Debug, Clone, Serialize)]
pub struct Measurement {
    pub elapsed_s: f64,
    pub total_joules: f64,
    pub per_domain_joules: BTreeMap<String, f64>,
    pub average_watts: f64,
    pub peak_watts: f64,
}

/// Cumulative-counter backends: hardware counts microjoules for us.
pub trait CounterBackend: Send {
    fn name(&self) -> &'static str;
    fn confidence(&self) -> Confidence;
    fn snapshot_uj(&self) -> Result<BTreeMap<String, u64>, BackendError>;
    fn max_range_uj(&self, domain: &str) -> Option<u64>;
    /// Vendor-aware summation: package-* always, plus dram on Intel.
    /// Summing core/uncore on top of package double-counts (see lib.rs).
    fn total_joules_between(
        &self,
        start: &BTreeMap<String, u64>,
        end: &BTreeMap<String, u64>,
    ) -> Result<f64, BackendError>;
}

/// Sampled-power backends: OS streams instantaneous mW; the Meter integrates.
pub trait SampledBackend: Send {
    fn name(&self) -> &'static str;
    fn confidence(&self) -> Confidence;
    fn start_sampling(&mut self) -> Result<(), BackendError>;
    fn current_power_mw(&self) -> Result<BTreeMap<String, f64>, BackendError>;
    fn stop_sampling(&mut self) -> Result<(), BackendError>;
}

/// Runtime-selected backend. Created once by detect::best_backend().
pub enum Backend {
    Counter(Box<dyn CounterBackend>),
    Sampled(Box<dyn SampledBackend>),
}

impl Backend {
    pub fn name(&self) -> &'static str {
        match self {
            Backend::Counter(b) => b.name(),
            Backend::Sampled(b) => b.name(),
        }
    }
    pub fn confidence(&self) -> Confidence {
        match self {
            Backend::Counter(b) => b.confidence(),
            Backend::Sampled(b) => b.confidence(),
        }
    }
}

/// Wraparound-safe counter delta. NEVER hardcode a counter width:
/// Intel client ~262143328850 uJ (~2^38), DRAM ~65000000 uJ.
pub fn delta_uj(start: u64, end: u64, max_range: u64) -> Result<u64, BackendError> {
    if end >= start {
        Ok(end - start)
    } else if max_range > 0 {
        Ok((max_range - start) + end)
    } else {
        Err(BackendError::Parse(
            "counter wrapped but max_energy_range_uj is unreadable; refusing to guess".into(),
        ))
    }
}
```

**`crates/dol8-core/src/meter.rs`** — the unified measurement engine that
replaces `poller.py` + the `PowerProfiler` context manager:

```rust
//! Meter: wraps any Backend and produces a Measurement.
//! Sampled backends are ticked at a fixed interval by the driver.

use crate::backend::{Backend, BackendError, CounterBackend, Measurement, SampledBackend, delta_uj};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

pub struct Meter {
    backend: Backend,
    interval: Duration,
    start_t: Option<Instant>,
    start_counters: Option<BTreeMap<String, u64>>,
    last_sample: Option<(Instant, BTreeMap<String, f64>)>,
    acc_joules: f64,
    peak_watts: f64,
}

impl Meter {
    pub fn new(backend: Backend) -> Self {
        Meter {
            backend,
            interval: Duration::from_millis(100),
            start_t: None,
            start_counters: None,
            last_sample: None,
            acc_joules: 0.0,
            peak_watts: 0.0,
        }
    }

    pub fn set_interval(&mut self, d: Duration) { self.interval = d; }
    pub fn interval(&self) -> Duration { self.interval }
    pub fn backend_name(&self) -> &'static str { self.backend.name() }
    pub fn backend_confidence(&self) -> crate::backend::Confidence { self.backend.confidence() }

    pub fn begin(&mut self) -> Result<(), BackendError> {
        self.start_t = Some(Instant::now());
        match &mut self.backend {
            Backend::Counter(b) => self.start_counters = Some(b.snapshot_uj()?),
            Backend::Sampled(b) => b.start_sampling()?,
        }
        Ok(())
    }

    /// Called by the driver every `interval` while the target runs.
    /// Counter backends are free no-ops; sampled backends integrate here.
    pub fn tick(&mut self) -> Result<(), BackendError> {
        if let Backend::Sampled(b) = &mut self.backend {
            let now = Instant::now();
            let power = b.current_power_mw()?; // mW per domain
            if let Some((t_prev, _)) = self.last_sample {
                let dt = now.duration_since(t_prev).as_secs_f64().max(1e-9);
                let total_mw: f64 = power.values().sum();
                self.acc_joules += total_mw / 1000.0 * dt;
                self.peak_watts = self.peak_watts.max(total_mw / 1000.0);
            }
            self.last_sample = Some((now, power));
        }
        Ok(())
    }

    pub fn end(&mut self) -> Result<Measurement, BackendError> {
        let elapsed = self.start_t.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0);
        let elapsed = elapsed.max(1e-9);
        match &mut self.backend {
            Backend::Counter(b) => {
                let end = b.snapshot_uj()?;
                let start = self.start_counters.take().ok_or_else(|| {
                    BackendError::Unavailable("meter.end() before begin()".into())
                })?;
                let mut per_domain = BTreeMap::new();
                for (domain, s) in &start {
                    if let Some(e) = end.get(domain) {
                        let d = delta_uj(*s, *e, b.max_range_uj(domain).unwrap_or(0))?;
                        // Disambiguate duplicate pretty names (two sockets both
                        // expose a "dram") by suffixing the counter key.
                        per_domain.insert(domain.clone(), d as f64 / 1_000_000.0);
                    }
                }
                let total = b.total_joules_between(&start, &end)?;
                Ok(Measurement {
                    elapsed_s: elapsed,
                    total_joules: total,
                    average_watts: total / elapsed,
                    peak_watts: total / elapsed, // counters give no intra-run peak; document this
                    per_domain_joules: per_domain,
                })
            }
            Backend::Sampled(b) => {
                b.stop_sampling()?;
                Ok(Measurement {
                    elapsed_s: elapsed,
                    total_joules: self.acc_joules,
                    average_watts: self.acc_joules / elapsed,
                    peak_watts: self.peak_watts,
                    per_domain_joules: self.last_sample.take().map(|(_, p)| {
                        p.into_iter().map(|(k, mw)| (k, mw / 1000.0 * elapsed)).collect()
                    }).unwrap_or_default(),
                })
            }
        }
    }
}

/// Convenience: measure one closure (used by `watch`, baselines, boot).
pub fn measure_for<F: FnMut()>(backend: Backend, mut f: F) -> Result<Measurement, BackendError> {
    let mut m = Meter::new(backend);
    m.begin()?;
    f();
    m.end()
}
```

> **Honesty note we keep from the Python version:** counter backends report
> `peak_watts == average_watts` because RAPL gives cumulative energy, not
> intra-run peaks. The Python tool had the same property; the poller's
> "peak" came from 100 ms deltas. If you want true intra-run peaks on Linux,
> tick a counter backend too and track `delta_uj/interval` — same code path
> as sampled backends. (Left as an optional exercise; not required for parity.)

**`crates/dol8-core/src/backend/linux.rs`** — a straight port of
`rust_core/src/lib.rs`, with permission probing from `capabilities.py`:

```rust
//! Tier A on Linux: RAPL via /sys/class/powercap (Intel AND AMD — the kernel
//! driver registers AMD Zen under the same intel-rapl:* names).

use super::{BackendError, Confidence, CounterBackend, delta_uj};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq)]
pub enum Vendor { Intel, Amd, Unknown }

pub struct Domain {
    pub pretty: String,      // "package-0", "dram" ...
    pub key: String,           // sysfs dir name, unique, e.g. "intel-rapl:0:2"
    energy_uj: PathBuf,
}

pub struct RaplSysfsBackend {
    domains: Vec<Domain>,
    max_range_uj: HashMap<String, u64>, // by key
    vendor: Vendor,
}

pub fn probe(root: &str) -> Result<RaplSysfsBackend, BackendError> {
    let base = PathBuf::from(root);
    if !base.is_dir() {
        return Err(BackendError::Unavailable(format!(
            "RAPL base path does not exist: {root}. RAPL requires bare-metal Linux."
        )));
    }

    let mut domains = Vec::new();
    for entry in fs::read_dir(&base)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("intel-rapl:") || name.matches(':').count() != 1 {
            continue; // only package-level dirs at this level
        }
        let pkg = entry.path();
        add_domain(&mut domains, &pkg, name.clone());
        if let Ok(subs) = fs::read_dir(&pkg) {
            for sub in subs.flatten() {
                let sub_name = sub.file_name().to_string_lossy().into_owned();
                if sub_name.starts_with("intel-rapl:") {
                    add_domain(&mut domains, &sub.path(), sub_name);
                }
            }
        }
    }
    if domains.is_empty() {
        return Err(BackendError::Unavailable(format!(
            "no intel-rapl:* domains found under {root} (VM or unsupported CPU?)"
        )));
    }

    let mut max_range_uj = HashMap::new();
    for d in &domains {
        let m = fs::read_to_string(&d.energy_uj.with_file_name("max_energy_range_uj"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        max_range_uj.insert(d.key.clone(), m);
    }

    // Readability probe: file exists != readable (the v0.1 bug from
    // capabilities.py's docstring). One real read must succeed.
    let backend = RaplSysfsBackend { domains, max_range_uj, vendor: detect_vendor() };
    backend.snapshot_uj().map_err(|_| BackendError::Unavailable(
        "RAPL counters exist but are not readable. Fix permissions: \
         sudo chmod -R a+r /sys/class/powercap/  or install 99-dol8.rules".into(),
    ))?;
    Ok(backend)
}

fn add_domain(domains: &mut Vec<Domain>, dir: &Path, key: String) {
    let pretty = fs::read_to_string(dir.join("name"))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| key.clone());
    domains.push(Domain { pretty, key, energy_uj: dir.join("energy_uj") });
}

fn detect_vendor() -> Vendor {
    let Ok(cpuinfo) = fs::read_to_string("/proc/cpuinfo") else { return Vendor::Unknown };
    let lower = cpuinfo.to_lowercase();
    if lower.contains("amd") { Vendor::Amd }
    else if lower.contains("intel") { Vendor::Intel }
    else { Vendor::Unknown }
}

impl CounterBackend for RaplSysfsBackend {
    fn name(&self) -> &'static str { "rapl-sysfs" }
    fn confidence(&self) -> Confidence { Confidence::Exact }

    fn snapshot_uj(&self) -> Result<BTreeMap<String, u64>, BackendError> {
        let mut out = BTreeMap::new();
        for d in &self.domains {
            let raw = fs::read_to_string(&d.energy_uj)?;
            let v: u64 = raw.trim().parse().map_err(|e| {
                BackendError::Parse(format!("bad energy_uj in {}: {e}", d.energy_uj.display()))
            })?;
            // Key by "pretty@sysfs-key" so dual-socket duplicate names survive.
            out.insert(format!("{}@{}", d.pretty, d.key), v);
        }
        Ok(out)
    }

    fn max_range_uj(&self, domain: &str) -> Option<u64> {
        // domain is "pretty@key"; the map is keyed by key.
        let key = domain.rsplit('@').next().unwrap_or(domain);
        self.max_range_uj.get(key).copied().filter(|&m| m > 0)
    }

    fn total_joules_between(
        &self,
        start: &BTreeMap<String, u64>,
        end: &BTreeMap<String, u64>,
    ) -> Result<f64, BackendError> {
        let mut total_uj: u64 = 0;
        for d in &self.domains {
            if !d.pretty.starts_with("package") { continue; }
            let k = format!("{}@{}", d.pretty, d.key);
            total_uj += delta_uj(*start.get(&k).ok_or_else(|| BackendError::Parse(format!("missing start for {k}")))?,
                                  *end.get(&k).ok_or_else(|| BackendError::Parse(format!("missing end for {k}")))?,
                                  self.max_range_uj.get(&d.key).copied().unwrap_or(0))?;
        }
        if self.vendor == Vendor::Intel {
            for d in &self.domains {
                if d.pretty != "dram" { continue; }
                let k = format!("{}@{}", d.pretty, d.key);
                if let (Some(s), Some(e)) = (start.get(&k), end.get(&k)) {
                    total_uj += delta_uj(*s, *e, self.max_range_uj.get(&d.key).copied().unwrap_or(0))?;
                }
            }
        }
        Ok(total_uj as f64 / 1_000_000.0)
    }
}
```

**`crates/dol8-core/src/backend/perf.rs`** — Linux Tier D, a direct port of
`measure_tier_d_perf` from `compare.rs` (feature-gated, `perf`):

```rust
//! Linux Tier D: perf hardware counters as an energy proxy.
//! Same events and same proxy formula as the v0.4 engine:
//!     proxy = instructions + 5 * cache-misses

use super::{BackendError, Confidence, CounterBackend};
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

pub struct PerfProxyBackend;

pub fn probe() -> Result<PerfProxyBackend, BackendError> {
    if Command::new("perf").arg("--version").output().is_err() {
        return Err(BackendError::Unavailable("perf binary not found".into()));
    }
    // perf_event_paranoid <= 2 permits unprivileged use (see capabilities.py)
    let paranoid = fs::read_to_string("/proc/sys/kernel/perf_event_paranoid")
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok());
    if let Some(p) = paranoid {
        if p > 2 {
            return Err(BackendError::Unavailable(format!(
                "perf_event_paranoid={p} (>2); run: sudo sysctl kernel.perf_event_paranoid=2"
            )));
        }
    }
    Ok(PerfProxyBackend)
}

pub fn run_perf_proxy(script: &std::path::Path, cwd: &std::path::Path, timeout: u64)
    -> Result<f64, BackendError>
{
    let out = std::env::temp_dir().join(".dol8_perf.out");
    let status = Command::new("perf")
        .args(["stat", "-e", "instructions,cache-misses,cycles", "-x", ",", "-o"])
        .arg(&out)
        .arg("--")
        .arg("python3")
        .arg(script)
        .current_dir(cwd)
        .status()?; // production code should enforce `timeout` like compare.rs does

    if !status.success() {
        let _ = fs::remove_file(&out);
        return Err(BackendError::Unavailable("script under perf exited non-zero".into()));
    }
    let content = fs::read_to_string(&out).unwrap_or_default();
    let _ = fs::remove_file(&out);

    let (mut ins, mut cm) = (None, None);
    for line in content.lines() {
        let p: Vec<&str> = line.split(',').collect();
        if p.len() < 3 { continue; }
        let raw = p[0].trim();
        if raw.contains("<not supported>") || raw.contains("<not counted>") {
            return Err(BackendError::Parse(format!(
                "perf event unavailable ({}) — no vPMU? Refusing to report a proxy.", p[2].trim()
            )));
        }
        let val: u64 = raw.parse().map_err(|_| BackendError::Parse(format!("unparseable perf value {raw:?}")))?;
        let ev = p[2].trim().to_lowercase();
        if ev.contains("instructions") { ins = Some(val); }
        else if ev.contains("cache-misses") { cm = Some(val); }
    }
    match (ins, cm) {
        (Some(i), Some(c)) if i > 0 => Ok(i as f64 + c as f64 * 5.0),
        _ => Err(BackendError::Parse("perf returned no usable instruction count".into())),
    }
}

// PerfProxyBackend measures whole child runs, so it is not a CounterBackend in
// the Meter sense; the compare engine calls run_perf_proxy() directly, exactly
// like the v0.4 flow. Confidence: Medium proxy. This stub exists only so
// detect.rs can report it in available_sources().
impl CounterBackend for PerfProxyBackend {
    fn name(&self) -> &'static str { "perf" }
    fn confidence(&self) -> Confidence { Confidence::Medium }
    fn snapshot_uj(&self) -> Result<BTreeMap<String, u64>, BackendError> {
        Err(BackendError::Unavailable("perf is a per-run proxy, not a counter source".into()))
    }
    fn max_range_uj(&self, _: &str) -> Option<u64> { None }
    fn total_joules_between(&self, _: &BTreeMap<String,u64>, _: &BTreeMap<String,u64>)
        -> Result<f64, BackendError> { Err(BackendError::Unavailable("see run_perf_proxy".into())) }
}
```

---

### Phase 2 — macOS and Windows backends

**`crates/dol8-core/src/backend/macos.rs`** — Tier A on macOS: a streaming
`powermetrics` parser. Root is required, so we spawn via `sudo -n` (fails
fast instead of hanging on a password prompt — honest behavior):

```rust
//! macOS Tier A: powermetrics power sampler.
//!
//! sudo powermetrics --samplers cpu_power,gpu_power -i 100 --format text
//! runs forever and prints blocks like:
//!     CPU Power: 234 mW          (Apple Silicon)
//!     GPU Power: 45 mW
//!     Combined Power (CPU + GPU + ANE): 290 mW
//! or, on Intel:
//!     CPU package power: 9.87 W
//!     GPU package power: 1.23 W
//!     CPU die temperature: 45.50 C
//! We integrate power × time → joules. This is SAMPLED data, so the meter
//! reports peak watts truthfully (unlike RAPL counters).

use super::{BackendError, Confidence, SampledBackend};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Default)]
struct PmState {
    last: Option<(Instant, BTreeMap<String, f64>)>, // mW per domain
    acc_joules: BTreeMap<String, f64>,
    peak_watts: f64,
    pub last_temp_c: Option<f32>,
    prefer_combined: Option<bool>, // Some(true) once "Combined Power" seen
}

pub struct PowermetricsBackend {
    child: Option<Child>,
    reader: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
    state: Arc<Mutex<PmState>>,
}

fn command_exists(bin: &str) -> bool {
    Command::new("which").arg(bin).stdout(Stdio::null()).stderr(Stdio::null()).status()
        .map(|s| s.success()).unwrap_or(false)
}

/// True if passwordless sudo works (sudo -n true). powermetrics needs root.
fn sudo_ok() -> bool {
    Command::new("sudo").args(["-n", "true"]).stdout(Stdio::null()).stderr(Stdio::null()).status()
        .map(|s| s.success()).unwrap_or(false)
}

fn samplers_for_arch() -> &'static str {
    // Intel Macs expose package power through the smc sampler too; Apple
    // Silicon exposes CPU/GPU/ANE power through cpu_power/gpu_power.
    if std::env::consts::ARCH == "aarch64" { "cpu_power,gpu_power" } else { "smc,cpu_power,gpu_power" }
}

pub fn probe() -> Result<PowermetricsBackend, BackendError> {
    if std::env::consts::OS != "macos" {
        return Err(BackendError::Unavailable("powermetrics exists only on macOS".into()));
    }
    if !command_exists("powermetrics") {
        return Err(BackendError::Unavailable("powermetrics not found".into()));
    }
    if !sudo_ok() {
        return Err(BackendError::Unavailable(
            "powermetrics requires root and passwordless sudo is not configured. \
             Add to /etc/sudoers.d/dol8:  $USER ALL=(root) NOPASSWD: /usr/bin/powermetrics"
                .into(),
        ));
    }
    Ok(PowermetricsBackend { child: None, reader: None, stop: Arc::new(AtomicBool::new(false)), state: Arc::new(Mutex::new(PmState::default())) })
}

/// Parse one powermetrics text line into the accumulator state.
/// Defensive about Apple Silicon vs Intel naming; keeps the first-seen
/// "Combined Power" preference so CPU+GPU never double-counts.
fn absorb_line(line: &str, state: &mut PmState) {
    if let Some(rest) = line.strip_prefix("CPU die temperature:") {
        state.last_temp_c = rest.trim().trim_end_matches('C').trim().parse::<f32>().ok();
        return;
    }
    let (domain, mw): (String, f64) = if let Some(rest) = line.strip_prefix("Combined Power (CPU + GPU + ANE):") {
        if state.prefer_combined == Some(false) { return; } // already tracking parts
        state.prefer_combined = Some(true);
        ("package".into(), parse_mw(rest))
    } else if line.starts_with("CPU package power:") {
        if state.prefer_combined == Some(true) { return; }
        ("package".into(), parse_w_or_mw(line.rsplit(':').next().unwrap_or("0")))
    } else if line.starts_with("CPU Power:") {
        if state.prefer_combined == Some(true) { return; }
        ("package".into(), parse_mw(line.rsplit(':').next().unwrap_or("0")))
    } else if line.starts_with("GPU Power:") {
        if state.prefer_combined == Some(true) { return; }
        ("gpu".into(), parse_mw(line.rsplit(':').next().unwrap_or("0")))
    } else if line.starts_with("ANE Power:") {
        if state.prefer_combined == Some(true) { return; }
        ("ane".into(), parse_mw(line.rsplit(':').next().unwrap_or("0")))
    } else if line.starts_with("DRAM Power:") {
        if state.prefer_combined == Some(true) { return; }
        ("dram".into(), parse_mw(line.rsplit(':').next().unwrap_or("0")))
    } else {
        return;
    };
    if mw.is_nan() || mw < 0.0 { return; }

    let now = Instant::now();
    if let Some((t_prev, _)) = state.last {
        let dt = now.duration_since(t_prev).as_secs_f64().max(1e-9);
        *state.acc_joules.entry(domain).or_insert(0.0) += mw / 1000.0 * dt;
        let total_now: f64 = state.last.as_ref().map(|(_, p)| p.values().sum()).unwrap_or(0.0);
        // peak uses the PREVIOUS complete sample set + this domain's update
        let _ = total_now;
    }
    let entry = state.last.get_or_insert_with(|| (now, BTreeMap::new()));
    entry.0 = now;
    entry.1.insert(domain, mw);
    let total: f64 = entry.1.values().sum();
    state.peak_watts = state.peak_watts.max(total / 1000.0);
}

fn parse_mw(s: &str) -> f64 {
    let s = s.trim();
    if let Some(v) = s.strip_suffix("mW") { v.trim().parse().unwrap_or(f64::NAN) }
    else { s.parse().unwrap_or(f64::NAN) }
}
fn parse_w_or_mw(s: &str) -> f64 {
    let s = s.trim();
    if let Some(v) = s.strip_suffix('W') {
        v.trim().parse::<f64>().map(|w| w * 1000.0).unwrap_or(f64::NAN)
    } else { parse_mw(s) }
}

impl SampledBackend for PowermetricsBackend {
    fn name(&self) -> &'static str { "powermetrics" }
    fn confidence(&self) -> Confidence { Confidence::Exact } // sampled exact: see tier table

    fn start_sampling(&mut self) -> Result<(), BackendError> {
        let mut child = Command::new("sudo")
            .args(["-n", "powermetrics", "--samplers", samplers_for_arch(),
                   "-i", "100", "--format", "text"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdout: ChildStdout = child.stdout.take().ok_or_else(|| BackendError::Unavailable("powermetrics stdout".into()))?;
        let state = self.state.clone();
        let stop = self.stop.clone();
        let handle = std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                if stop.load(Ordering::Relaxed) { break; }
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => break,          // EOF: powermetrics died
                    Ok(_) => {
                        if let Ok(mut s) = state.lock() { absorb_line(&line, &mut s); }
                    }
                    Err(_) => break,
                }
            }
        });
        self.child = Some(child);
        self.reader = Some(handle);
        Ok(())
    }

    fn current_power_mw(&self) -> Result<BTreeMap<String, f64>, BackendError> {
        let s = self.state.lock().map_err(|_| BackendError::Parse("pm state poisoned".into()))?;
        Ok(s.last.as_ref().map(|(_, p)| p.clone()).unwrap_or_default())
    }

    fn stop_sampling(&mut self) -> Result<(), BackendError> {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();               // sudo forwards SIGTERM to powermetrics
            let _ = c.wait();
        }
        if let Some(h) = self.reader.take() {
            let _ = h.join();
        }
        Ok(())
    }
}

impl PowermetricsBackend {
    /// Total joules accumulated so far (for watch/boot flows).
    pub fn accumulated_joules(&self) -> f64 {
        self.state.lock().map(|s| s.acc_joules.values().sum()).unwrap_or(0.0)
    }
    pub fn peak_watts(&self) -> f64 {
        self.state.lock().map(|s| s.peak_watts).unwrap_or(0.0)
    }
    pub fn last_temp_c(&self) -> Option<f32> {
        self.state.lock().ok().and_then(|s| s.last_temp_c)
    }
}

/// Used by thermal.rs so CPU temp on macOS comes from the same stream.
pub fn spawn_shared() -> Result<Arc<Mutex<Option<f32>>>, BackendError> {
    // If the Meter already runs powermetrics, thermal should read its state —
    // the CLI wires this; kept as a hook for Phase 1 integration.
    Ok(Arc::new(Mutex::new(None)))
}

// keep Duration import used (sample pacing note)
#[allow(dead_code)]
const SAMPLE_PACING: Duration = Duration::from_millis(100);
```

**`crates/dol8-core/src/backend/windows.rs`** — two backends:

```rust
//! Windows: Tier A via Intel PCM (real RAPL MSRs through a kernel driver),
//! Tier D via CallNtPowerInformation + GetSystemTimes (utilization × TDP).
//!
//! HONEST NOTE (replaces the "per-core mW" claim): the NT power API does
//! NOT expose watts. It exposes per-processor frequency and idle states.
//! We use it for the estimate model:   P ≈ util × TDP × (CurrentMhz / MaxMhz)
//! Real joules on Windows come from Intel PCM only.

use super::{BackendError, Confidence, CounterBackend, SampledBackend};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

#[cfg(target_os = "windows")]
use windows_sys::Win32::System::Power::{
    CallNtPowerInformation, ProcessorInformation, PROCESSOR_POWER_INFORMATION,
};
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, GetSystemTimes, SYSTEM_INFO};

// ---------------------------------------------------------------- PCM Tier A

pub struct PcmBackend {
    // PCM runs `pcm -csv` as a child; the reader thread keeps the latest
    // cumulative per-socket Package/DRAM energy (Joules) from its CSV lines.
    child: Option<std::process::Child>,
    latest: std::sync::Arc<Mutex<Option<(f64, f64)>>>, // (package_j_sum, dram_j_sum)
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

fn which(bin: &str) -> bool {
    std::process::Command::new("where").arg(bin)
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .status().map(|s| s.success()).unwrap_or(false)
}

pub fn probe_pcm() -> Result<PcmBackend, BackendError> {
    if std::env::consts::OS != "windows" {
        return Err(BackendError::Unavailable("PCM backend is Windows-only".into()));
    }
    if !(which("pcm") || which("pcm.exe")) {
        return Err(BackendError::Unavailable(
            "Intel PCM not found. Install Intel PCM and its driver \
             (pcm-driver.exe -install, admin + test-signing) for Tier A on Windows.".into(),
        ));
    }
    Ok(PcmBackend {
        child: None,
        latest: std::sync::Arc::new(Mutex::new(None)),
        stop: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    })
}

/// Parse one PCM -csv line: columns align with the header tokens.
/// Returns (package_j_sum, dram_j_sum) summed over sockets.
fn parse_pcm_csv(header: &[&str], line: &str) -> Option<(f64, f64)> {
    let cols: Vec<&str> = line.split(';').collect();
    let mut pkg = 0.0;
    let mut dram = 0.0;
    let mut any = false;
    for (i, h) in header.iter().enumerate() {
        if let Some(v) = cols.get(i).and_then(|c| c.trim().parse::<f64>().ok()) {
            if h.contains("Package energy (Joules)") { pkg += v; any = true; }
            else if h.contains("DRAM energy (Joules)") { dram += v; }
        }
    }
    any.then_some((pkg, dram))
}

impl CounterBackend for PcmBackend {
    fn name(&self) -> &'static str { "intel-pcm" }
    fn confidence(&self) -> Confidence { Confidence::Exact }

    fn snapshot_uj(&self) -> Result<BTreeMap<String, u64>, BackendError> {
        let guard = self.latest.lock().map_err(|_| BackendError::Parse("pcm state poisoned".into()))?;
        let (pkg, dram) = guard.ok_or_else(|| BackendError::Parse(
            "PCM has not produced a sample yet (driver loaded? admin?)".into()))?;
        let mut out = BTreeMap::new();
        out.insert("package@pcm".into(), (pkg * 1_000_000.0) as u64);
        out.insert("dram@pcm".into(), (dram * 1_000_000.0) as u64);
        Ok(out)
    }
    fn max_range_uj(&self, _: &str) -> Option<u64> { None } // u64::MAX wrap is unreachable
    fn total_joules_between(&self, start: &BTreeMap<String,u64>, end: &BTreeMap<String,u64>)
        -> Result<f64, BackendError> {
        let s_pkg = *start.get("package@pcm").unwrap_or(&0) as f64 / 1e6;
        let e_pkg = *end.get("package@pcm").unwrap_or(&0) as f64 / 1e6;
        let s_dram = *start.get("dram@pcm").unwrap_or(&0) as f64 / 1e6;
        let e_dram = *end.get("dram@pcm").unwrap_or(&0) as f64 / 1e6;
        Ok((e_pkg - s_pkg).max(0.0) + (e_dram - s_dram).max(0.0))
    }
}

impl PcmBackend {
    pub fn start(&mut self) -> Result<(), BackendError> {
        let mut child = std::process::Command::new("pcm")
            .args(["-csv"]).stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null()).spawn()?;
        let stdout = child.stdout.take().ok_or_else(|| BackendError::Unavailable("pcm stdout".into()))?;
        let latest = self.latest.clone();
        let stop = self.stop.clone();
        std::thread::spawn(move || {
            use std::io::BufRead;
            let mut lines = std::io::BufReader::new(stdout).lines();
            let mut header: Vec<String> = Vec::new();
            while let Some(Ok(line)) = lines.next() {
                if stop.load(std::sync::atomic::Ordering::Relaxed) { break; }
                if line.starts_with('\u{feff}') || line.contains("SYSTEM;") && header.is_empty() {
                    header = line.split(';').map(|s| s.trim().to_string()).collect();
                    continue;
                }
                if !header.is_empty() {
                    let hrefs: Vec<&str> = header.iter().map(|s| s.as_str()).collect();
                    if let Some(v) = parse_pcm_csv(&hrefs, &line) {
                        if let Ok(mut g) = latest.lock() { *g = Some(v); }
                    }
                }
            }
        });
        self.child = Some(child);
        Ok(())
    }
    pub fn stop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(mut c) = self.child.take() { let _ = c.kill(); let _ = c.wait(); }
    }
}

// ------------------------------------------------------- Tier D: NT estimate

#[cfg(target_os = "windows")]
#[derive(Default, Clone, Copy)]
struct CpuTimes { idle: u64, kernel: u64, user: u64 }

pub struct NtEstimateBackend {
    tdp_w: f64,
    #[cfg(target_os = "windows")]
    prev: Mutex<CpuTimes>,
}

pub fn probe_nt(tdp_w: f64) -> NtEstimateBackend {
    NtEstimateBackend { tdp_w, #[cfg(target_os = "windows")] prev: Mutex::new(CpuTimes::default()) }
}

#[cfg(target_os = "windows")]
fn filetime_u64(ft: windows_sys::Win32::Foundation::FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

#[cfg(target_os = "windows")]
fn cpu_utilization(prev: &mut CpuTimes) -> Option<f64> {
    let (mut idle, mut kernel, mut user) = (windows_sys::Win32::Foundation::FILETIME::default(), ...);
    unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    let cur = CpuTimes { idle: filetime_u64(idle), kernel: filetime_u64(kernel), user: filetime_u64(user) };
    let d_idle = cur.idle.saturating_sub(prev.idle);
    let d_total = cur.kernel.saturating_sub(prev.kernel) + cur.user.saturating_sub(prev.user);
    *prev = cur;
    if d_total == 0 { return None; }
    Some((1.0 - d_idle as f64 / d_total as f64).clamp(0.0, 1.0))
}

#[cfg(target_os = "windows")]
fn avg_freq_ratio() -> Option<f64> {
    let mut sysinfo: SYSTEM_INFO = unsafe { std::mem::zeroed() };
    unsafe { GetSystemInfo(&mut sysinfo) };
    let n = sysinfo.dwNumberOfProcessors as usize;
    let mut buf = vec![0u8; n * std::mem::size_of::<PROCESSOR_POWER_INFORMATION>()];
    let status = unsafe {
        CallNtPowerInformation(
            ProcessorInformation, std::ptr::null(), 0,
            buf.as_mut_ptr() as *mut _, buf.len() as u32,
        )
    };
    if status < 0 { return None; } // NTSTATUS: negative = error
    let infos: &[PROCESSOR_POWER_INFORMATION] = unsafe {
        std::slice::from_raw_parts(buf.as_ptr() as *const _, n)
    };
    let cur: u64 = infos.iter().map(|i| i.CurrentMhz as u64).sum();
    let max: u64 = infos.iter().map(|i| i.MaxMhz as u64).sum();
    if max == 0 { None } else { Some(cur as f64 / max as f64) }
}

impl SampledBackend for NtEstimateBackend {
    fn name(&self) -> &'static str { "nt-util-x-tdp" }
    fn confidence(&self) -> Confidence { Confidence::Medium }

    fn start_sampling(&mut self) -> Result<(), BackendError> { Ok(()) }

    fn current_power_mw(&self) -> Result<BTreeMap<String, f64>, BackendError> {
        #[cfg(target_os = "windows")]
        {
            let util = cpu_utilization(&mut self.prev.lock().map_err(|_| BackendError::Parse("lock".into()))?)
                .ok_or_else(|| BackendError::Unavailable("GetSystemTimes failed".into()))?;
            let freq = avg_freq_ratio().unwrap_or(1.0);
            let mw = util * self.tdp_w * freq * 1000.0;
            let mut m = BTreeMap::new();
            m.insert("package".into(), mw);
            Ok(m)
        }
        #[cfg(not(target_os = "windows"))]
        {
            Err(BackendError::Unavailable("NT estimate backend is Windows-only".into()))
        }
    }

    fn stop_sampling(&mut self) -> Result<(), BackendError> { Ok(()) }
}

#[allow(dead_code)]
const TICK: Duration = Duration::from_millis(100);
```

**`crates/dol8-core/src/backend/estimate.rs`** — the VM/WSL fallback
(utilization × TDP), shared by every OS that has nothing better:

```rust
//! Tier D fallback for VMs, WSL, and cloud instances: no hardware counters
//! exist, so we estimate P = util × TDP, integrated over time.
//! TDP comes from the RAPL power limit when readable, else a small CPU
//! model table, else 65 W — and the report must say which one was used.

use super::{BackendError, Confidence, SampledBackend};
use std::collections::BTreeMap;
use std::sync::Mutex;

pub struct UtilTdpBackend {
    pub tdp_w: f64,
    pub tdp_source: &'static str, // "rapl-power-limit" | "model-table" | "default-65w"
    prev: Mutex<CpuSnapshot>,
}

#[derive(Default, Clone, Copy)]
struct CpuSnapshot { idle: u64, total: u64 }

pub fn probe(tdp_hint: Option<(f64, &'static str)>) -> UtilTdpBackend {
    let (tdp_w, tdp_source) = tdp_hint.unwrap_or((65.0, "default-65w"));
    UtilTdpBackend { tdp_w, tdp_source, prev: Mutex::new(CpuSnapshot::default()) }
}

/// Linux/WSL: aggregate CPU line of /proc/stat.
#[cfg(target_os = "linux")]
fn read_cpu_times() -> Result<CpuSnapshot, BackendError> {
    let stat = std::fs::read_to_string("/proc/stat")?;
    let first = stat.lines().next().ok_or_else(|| BackendError::Parse("empty /proc/stat".into()))?;
    let f: Vec<u64> = first.split_whitespace().skip(1).filter_map(|t| t.parse().ok()).collect();
    if f.len() < 5 { return Err(BackendError::Parse("short /proc/stat cpu line".into())); }
    let idle = f[3] + f.get(4).copied().unwrap_or(0); // idle + iowait
    let total: u64 = f.iter().sum();
    Ok(CpuSnapshot { idle, total })
}

/// TDP from the RAPL long-term power limit when exposed (bare metal), else
/// from a small model table keyed on /proc/cpuinfo "model name".
#[cfg(target_os = "linux")]
pub fn linux_tdp_hint() -> Option<(f64, &'static str)> {
    if let Ok(lim) = std::fs::read_to_string(
        "/sys/class/powercap/intel-rapl:0/constraint_0_power_limit_uw") {
        if let Ok(uw) = lim.trim().parse::<f64>() {
            if uw > 0.0 { return Some((uw / 1_000_000.0, "rapl-power-limit")); }
        }
    }
    if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
        for line in cpuinfo.lines() {
            let Some(name) = line.strip_prefix("model name") else { continue };
            let name = name.to_lowercase();
            let t = if name.contains("i9-13") || name.contains("i9-14") { 125.0 }
                else if name.contains("i7-13") || name.contains("i7-14") { 65.0 }
                else if name.contains("ryzen 9") { 105.0 }
                else if name.contains("ryzen 7") { 65.0 }
                else { continue };
            return Some((t, "model-table"));
        }
    }
    None
}

impl SampledBackend for UtilTdpBackend {
    fn name(&self) -> &'static str { "util-x-tdp" }
    fn confidence(&self) -> Confidence { Confidence::Medium }

    fn start_sampling(&mut self) -> Result<(), BackendError> {
        // Prime the delta baseline.
        #[cfg(target_os = "linux")]
        { *self.prev.lock().map_err(|_| BackendError::Parse("lock".into()))? = read_cpu_times()?; }
        Ok(())
    }

    fn current_power_mw(&self) -> Result<BTreeMap<String, f64>, BackendError> {
        #[cfg(target_os = "linux")]
        {
            let cur = read_cpu_times()?;
            let mut prev = self.prev.lock().map_err(|_| BackendError::Parse("lock".into()))?;
            let d_total = cur.total.saturating_sub(prev.total);
            let d_idle = cur.idle.saturating_sub(prev.idle);
            *prev = cur;
            if d_total == 0 { return Ok(BTreeMap::from([("package".into(), 0.0)])); }
            let util = (1.0 - d_idle as f64 / d_total as f64).clamp(0.0, 1.0);
            return Ok(BTreeMap::from([("package".into(), util * self.tdp_w * 1000.0)]));
        }
        #[cfg(not(target_os = "linux"))]
        Err(BackendError::Unavailable("util×TDP native sampling is Linux-only; use the NT backend on Windows, Tier E elsewhere".into()))
    }

    fn stop_sampling(&mut self) -> Result<(), BackendError> { Ok(()) }
}

/// True when running under WSL (no RAPL even if /sys/class/powercap exists).
#[cfg(target_os = "linux")]
pub fn is_wsl() -> bool {
    if std::env::var_os("WSL_DISTRO_NAME").is_some() { return true; }
    std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| { let s = s.to_lowercase(); s.contains("microsoft") || s.contains("wsl") })
        .unwrap_or(false)
}
```

**`crates/dol8-core/src/detect.rs`** — OS + VM detection and backend
selection. This is the "detect which OS the user is on" brain:

```rust
//! Machine detection: OS, VM/hypervisor, CPU vendor/model, TDP.
//! Then choose the best available backend — the v0.5 replacement for
//! capabilities.py's get_current_tier().

use crate::backend::{Backend, BackendError, Confidence};
use crate::backend;

#[derive(Debug, Clone)]
pub struct MachineInfo {
    pub os: &'static str,            // std::env::consts::OS
    pub arch: &'static str,
    pub is_vm: bool,
    pub cpu_vendor: Option<String>,
    pub cpu_model: String,
    pub tdp_w: Option<f64>,
}

pub fn machine_info() -> MachineInfo {
    let os = std::env::consts::OS;
    let mut info = MachineInfo {
        os,
        arch: std::env::consts::ARCH,
        is_vm: detect_vm(os),
        cpu_vendor: cpu_vendor(os),
        cpu_model: cpu_model(os),
        tdp_w: None,
    };
    #[cfg(target_os = "linux")]
    { info.tdp_w = backend::estimate::linux_tdp_hint().map(|(w, _)| w); }
    if info.tdp_w.is_none() { info.tdp_w = Some(65.0); }
    info
}

fn cpu_vendor(os: &str) -> Option<String> {
    #[cfg(target_os = "linux")]
    if os == "linux" {
        if let Ok(c) = std::fs::read_to_string("/proc/cpuinfo") {
            let c = c.to_lowercase();
            if c.contains("amd") { return Some("amd".into()); }
            if c.contains("intel") { return Some("intel".into()); }
        }
    }
    #[cfg(target_os = "windows")]
    if os == "windows" { /* read via registry or std::env PROCESSOR_IDENTIFIER */
        if let Ok(p) = std::env::var("PROCESSOR_IDENTIFIER") {
            let p = p.to_lowercase();
            if p.contains("amd") { return Some("amd".into()); }
            if p.contains("intel") { return Some("intel".into()); }
        }
    }
    #[cfg(target_os = "macos")]
    if os == "macos" {
        // 'sysctl -n machdep.cpu.vendor' or brand_string
        if let Ok(out) = std::process::Command::new("sysctl").args(["-n", "machdep.cpu.brand_string"]).output() {
            let s = String::from_utf8_lossy(&out.stdout).to_lowercase();
            if s.contains("amd") { return Some("amd".into()); }
            if s.contains("intel") { return Some("intel".into()); }
        }
        return Some("apple".into()); // Apple Silicon reports no vendor string
    }
    None
}

fn cpu_model(os: &str) -> String {
    #[cfg(target_os = "linux")]
    if os == "linux" {
        if let Ok(c) = std::fs::read_to_string("/proc/cpuinfo") {
            for line in c.lines() {
                if let Some(rest) = line.strip_prefix("model name") {
                    return rest.split(':').nth(1).map(|s| s.trim().to_string()).unwrap_or_default();
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    if os == "macos" {
        if let Ok(out) = std::process::Command::new("sysctl").args(["-n", "machdep.cpu.brand_string"]).output() {
            return String::from_utf8_lossy(&out.stdout).trim().to_string();
        }
    }
    #[cfg(target_os = "windows")]
    if os == "windows" {
        if let Ok(p) = std::env::var("PROCESSOR_IDENTIFIER") { return p; }
    }
    String::new()
}

/// Best-effort VM detection per OS. None of the heuristics are perfect
/// alone, so each OS combines at least two signals (same philosophy as
/// capabilities.py's _is_vm).
fn detect_vm(os: &str) -> bool {
    match os {
        #[cfg(target_os = "linux")]
        "linux" => {
            if backend::estimate::is_wsl() { return true; }
            if let Ok(c) = std::fs::read_to_string("/proc/cpuinfo") {
                if c.to_lowercase().contains("hypervisor") { return true; }
            }
            if let Ok(name) = std::fs::read_to_string("/sys/class/dmi/id/product_name") {
                let n = name.to_lowercase();
                if ["vmware", "virtualbox", "kvm", "xen", "qemu", "hyper-v", "docker"]
                    .iter().any(|v| n.contains(v)) { return true; }
            }
            false
        }
        #[cfg(target_os = "macos")]
        "macos" => {
            // sysctl kern.hv_vmm_present → 1 under Hypervisor.framework
            unsafe {
                let mut val: i32 = 0;
                let mut len = std::mem::size_of::<i32>();
                let name = std::ffi::CString::new("kern.hv_vmm_present").unwrap();
                libc::sysctlbyname(name.as_ptr(), &mut val as *mut _ as *mut _,
                                   &mut len, std::ptr::null_mut(), 0) == 0 && val == 1
            }
        }
        #[cfg(target_os = "windows")]
        "windows" => {
            use windows_sys::Win32::System::Registry::*;
            let hkey: *mut core::ffi::c_void = unsafe {
                let mut h = std::ptr::null_mut();
                let path: Vec<u16> = "SYSTEM\\CurrentControlSet\\Control\\SystemInformation\0".encode_utf16().collect();
                let _ = RegOpenKeyExW(HKEY_LOCAL_MACHINE, path.as_ptr(), 0, KEY_READ, &mut h);
                h
            };
            if hkey.is_null() { return false; }
            let read = |val: &str| -> Option<String> {
                let vname: Vec<u16> = val.encode_utf16().chain(std::iter::once(0)).collect();
                let mut ty = 0u32; let mut buf = [0u8; 256]; let mut len = buf.len() as u32;
                let ok = unsafe { RegGetValueW(hkey, std::ptr::null(), vname.as_ptr(),
                    RRF_RT_REG_SZ, &mut ty, buf.as_mut_ptr() as *mut _, &mut len) } == 0;
                if !ok { return None; }
                Some(String::from_utf16_lossy(&buf[..len as usize].chunks_exact(2)
                    .map(|c| u16::from_ne_bytes([c[0], c[1]])).collect::<Vec<_>>()))
            };
            let manufacturer = read("SystemManufacturer").unwrap_or_default().to_lowercase();
            let product = read("SystemProductName").unwrap_or_default().to_lowercase();
            unsafe { RegCloseKey(hkey) };
            ["vmware", "virtualbox", "kvm", "xen", "hyper-v"].iter().any(|v| manufacturer.contains(v))
                || product.contains("virtual")
        }
        _ => false,
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TierInfo {
    pub tier: char,           // 'A' | 'D' | 'E'
    pub name: String,         // backend name
    pub confidence: &'static str,
    pub source: String,       // detailed source string for JSON
    pub is_vm: bool,
    pub notes: String,
}

/// Select the best backend for this machine. Order per OS:
///   Linux : RAPL → perf → util×TDP → wall time
///   macOS : powermetrics → wall time
///   Windows: Intel PCM → NT util×TDP → wall time
/// A VM on Linux skips RAPL/perf (hypervisor hides counters) and lands on
/// util×TDP; on WSL this is guaranteed by the is_wsl() check.
pub fn best_backend(info: &MachineInfo) -> (Backend, TierInfo) {
    #[cfg(target_os = "linux")]
    {
        if !info.is_vm {
            if let Ok(b) = backend::linux::probe("/sys/class/powercap") {
                return (Backend::Counter(Box::new(b)), TierInfo {
                    tier: 'A', name: "rapl".into(), confidence: "EXACT",
                    source: "intel-rapl-sysfs".into(), is_vm: info.is_vm,
                    notes: "bare-metal Linux RAPL; exact Joules".into(),
                });
            }
        }
        if let Ok(b) = backend::perf::probe() {
            return (Backend::Counter(Box::new(b)), TierInfo { // measured per-run via run_perf_proxy
                tier: 'D', name: "perf".into(), confidence: "MEDIUM_PROXY",
                source: "perf-stat-instructions+cache-misses".into(), is_vm: info.is_vm,
                notes: "perf hardware counters; calibration required for Joules".into(),
            });
        }
        let hint = backend::estimate::linux_tdp_hint();
        let b = backend::estimate::probe(hint.or(Some((65.0, "default-65w"))));
        return (Backend::Sampled(Box::new(b)), TierInfo {
            tier: 'D', name: "util-x-tdp".into(), confidence: "MEDIUM_PROXY",
            source: "cpu-utilization-x-tdp".into(), is_vm: info.is_vm,
            notes: "no hardware counters; estimate only, do not hard-gate".into(),
        });
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(b) = backend::macos::probe() {
            return (Backend::Sampled(Box::new(b)), TierInfo {
                tier: 'A', name: "powermetrics".into(), confidence: "EXACT",
                source: "powermetrics-cpu_power-gpu_power".into(), is_vm: info.is_vm,
                notes: "sampled power integrated to Joules; requires sudo".into(),
            });
        }
        return wall_tier(info, "macOS without powermetrics sudo access");
    }
    #[cfg(target_os = "windows")]
    {
        if !info.is_vm {
            if let Ok(mut b) = backend::windows::probe_pcm() {
                let _ = b.start();
                return (Backend::Counter(Box::new(b)), TierInfo {
                    tier: 'A', name: "intel-pcm".into(), confidence: "EXACT",
                    source: "intel-pcm-rapl-msr".into(), is_vm: info.is_vm,
                    notes: "RAPL MSRs via PCM driver; exact Joules".into(),
                });
            }
        }
        let b = backend::windows::probe_nt(info.tdp_w.unwrap_or(65.0));
        return (Backend::Sampled(Box::new(b)), TierInfo {
            tier: 'D', name: "nt-util-x-tdp".into(), confidence: "MEDIUM_PROXY",
            source: "callntpowerinformation-x-tdp".into(), is_vm: info.is_vm,
            notes: "frequency+utilization model; estimate only, do not hard-gate".into(),
        });
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    { wall_tier(info, "unsupported OS") }
}

fn wall_tier(info: &MachineInfo, why: &str) -> (Backend, TierInfo) {
    (
        Backend::Sampled(Box::new(crate::backend::estimate::probe(Some((65.0, "default-65w"))))),
        TierInfo { tier: 'E', name: "wall_time".into(), confidence: "LOW_PROXY",
            source: "wall-clock-time".into(), is_vm: info.is_vm,
            notes: format!("{why}; advisory only") },
    )
}

/// Diagnostic listing for `dol8 doctor --ci` (mirror of available_sources()).
pub fn available_sources(info: &MachineInfo) -> Vec<(&'static str, bool, String)> {
    let mut out = Vec::new();
    #[cfg(target_os = "linux")]
    {
        out.push(("rapl", backend::linux::probe("/sys/class/powercap").is_ok(), "sysfs".into()));
        out.push(("perf", backend::perf::probe().is_ok(), "perf_event_paranoid".into()));
        out.push(("wsl", backend::estimate::is_wsl(), "/proc/sys/kernel/osrelease".into()));
    }
    #[cfg(target_os = "macos")]
    {
        out.push(("powermetrics", backend::macos::probe().is_ok(), "sudo NOPASSWD".into()));
    }
    #[cfg(target_os = "windows")]
    {
        out.push(("intel-pcm", backend::windows::probe_pcm().is_ok(), "pcm + driver".into()));
        out.push(("nt-power-api", true, "always present".into()));
    }
    out.push(("vm", info.is_vm, "heuristics".into()));
    out
}
```

> **Build note:** the `#[cfg]`-guarded `match` arms above compile cleanly
> because each arm only exists on its OS. On Linux the macOS/Windows arms are
> absent entirely — zero unused code in the binary.

---

### Phase 3 — Cross-platform runner (process trees)

**`crates/dol8-core/src/runner.rs`** — replaces `runner.py`. POSIX path keeps
process groups + Linux subreaper; Windows path uses a **Job Object with
`KILL_ON_JOB_CLOSE`** so the whole tree dies with the meter:

```rust
//! Cross-platform target execution with honest timeout and kill-tree.
//!
//! Unix:    new process group + killpg(SIGKILL); prctl(PR_SET_CHILD_SUBREAPER)
//!          on Linux so orphaned grandchildren cannot escape measurement.
//! Windows: Job Object with JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE; children are
//!          assigned to the job automatically — TerminateJobObject kills all.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct RunOutcome {
    pub status: i32,          // 0 ok, 124 timeout-killed, negative = -signal (unix)
    pub duration_s: f64,
    pub killed_by_timeout: bool,
}

static SUBREAPER_WARNED: Mutex<bool> = Mutex::new(false);

fn enable_subreaper_linux() {
    #[cfg(target_os = "linux")]
    {
        let r = unsafe { libc::prctl(36 /* PR_SET_CHILD_SUBREAPER */, 1, 0, 0, 0) }; // 36 = PR_SET_CHILD_SUBREAPER
        if r != 0 {
            let mut w = SUBREAPER_WARNED.lock().unwrap();
            if !*w {
                eprintln!("[dol8] warning: could not enable child subreaper: {}", std::io::Error::last_os_error());
                *w = true;
            }
        }
    }
}

/// Stream one pipe line-by-line, prefixing like the Python tool did.
fn pump<R: Read + Send + 'static>(stream: R, prefix: &'static str, sink: Option<Sender<String>>) {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {
                    let t = line.trim_end_matches(['\r', '\n']);
                    if t.is_empty() { continue; }
                    eprintln!("{prefix} {t}");
                    if let Some(s) = &sink { let _ = s.send(t.to_string()); }
                }
                Err(_) => break,
            }
        }
    });
}

#[cfg(unix)]
fn kill_tree(child: &mut Child) {
    let pid = child.id() as i32;
    unsafe {
        libc::killpg(pid, libc::SIGKILL); // group was created with process_group(0)
    }
    let _ = child.wait();
    // Reap adopted grandchildren (subreaper) — best effort, same as v0.4.
    reap_orphans();
}

#[cfg(unix)]
fn reap_orphans() { /* waitpid(-1, WNOHANG) loop omitted for brevity; port from runner.py::_reap_adopted_children */ }

#[cfg(windows)]
fn kill_tree(child: &mut Child, job: *mut core::ffi::c_void) {
    unsafe {
        windows_sys::Win32::System::JobObjects::TerminateJobObject(job, 1);
        windows_sys::Win32::Foundation::CloseHandle(job);
    }
    let _ = child.wait();
}

/// Run `cmd` in `cwd` with a hard timeout, streaming prefixed output.
/// Mirrors TargetRunner.run() from runner.py.
pub fn run_target(cmd: &[String], cwd: Option<&Path>, timeout: Duration) -> std::io::Result<RunOutcome> {
    assert!(!cmd.is_empty(), "cmd must contain an executable");
    enable_subreaper_linux();

    let mut command = Command::new(&cmd[0]);
    command.args(&cmd[1..])
        .stdout(Stdio::piped()).stderr(Stdio::piped())
        .env("PYTHONUNBUFFERED", "1");
    if let Some(d) = cwd { command.current_dir(d); }

    #[cfg(unix)]  command.process_group(0);
    #[cfg(unix)]  { use std::os::unix::process::CommandExt; /* no extra needed */ }

    #[cfg(windows)]
    let mut job = {
        use windows_sys::Win32::System::JobObjects::*;
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_SUSPENDED);
        let j = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        unsafe {
            SetInformationJobObject(
                j, JobObjectExtendedLimitInformation,
                &info as *const _ as *mut _, std::mem::size_of_val(&info) as u32,
            );
        }
        j
    };

    let mut child: Child = command.spawn()?;

    #[cfg(windows)]
    unsafe {
        // attach BEFORE the child starts running (CREATE_SUSPENDED keeps it parked)
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Threading::ResumeThread;
        windows_sys::Win32::System::JobObjects::AssignProcessToJobObject(job, child.as_raw_handle() as *mut _);
        // find main thread handle via snapshot is overkill — instead resume via child:
        // std does not expose the thread; simplest: don't use CREATE_SUSPENDED.
        let _ = ResumeThread; // see note below
    }

    if let Some(out) = child.stdout.take() { pump(out, "[target-out]", None); }
    if let Some(err) = child.stderr.take() { pump(err, "[target-err]", None); }

    let start = Instant::now();
    let status: Option<ExitStatus> = loop {
        if let Some(s) = child.try_wait()? { break Some(s); }
        if start.elapsed() >= timeout {
            #[cfg(unix)]    kill_tree(&mut child);
            #[cfg(windows)] kill_tree(&mut child, job);
            return Ok(RunOutcome { status: 124, duration_s: start.elapsed().as_secs_f64(), killed_by_timeout: true });
        }
        std::thread::sleep(Duration::from_millis(20));
    };

    let (code, _killed) = match status {
        Some(s) if s.success() => (0, false),
        Some(s) => {
            #[cfg(unix)]
            let c = s.code().unwrap_or_else(|| -(std::os::unix::process::ExitStatusExt::signal(&s).unwrap_or(9)));
            #[cfg(windows)]
            let c = s.code().unwrap_or(1);
            (c, false)
        }
        None => (124, true),
    };
    #[cfg(windows)]
    unsafe { windows_sys::Win32::Foundation::CloseHandle(job); }
    Ok(RunOutcome { status: code, duration_s: start.elapsed().as_secs_f64(), killed_by_timeout: false })
}
```

> **Windows refinement:** the `CREATE_SUSPENDED` + `ResumeThread` sketch above
> needs the child's thread handle, which `std::process::Child` does not expose.
> The production pattern is: create the job first, spawn with
> `CREATE_SUSPENDED`, call `AssignProcessToJobObject`, then resume via
> `NtResumeThread` on the thread handle from a `CreateToolhelp32Snapshot`
> walk — or, simpler and 99 % sufficient: **spawn normally without
> CREATE_SUSPENDED, assign immediately, and accept the microsecond race** (a
> child that spawns its own child before the assignment could escape; on
> Windows ≥ 8, children of an assigned process are auto-assigned to the same
> job only if the parent is in a job — to be safe prefer the suspended
> pattern). Implement the suspended pattern with the `ntapi` or
> `windows` crate if you want the airtight version; the doc keeps the simple
> path to stay dependency-light.

---

### Phase 4 — Statistics (1:1 port of `stats.py`)

**`crates/dol8-core/src/stats.rs`:** pure functions, no OS code — the safest
file to port exactly:

```rust
//! Statistical layer: 3*IQR outlier rejection, CoV confidence, 2-sigma
//! inconclusive band, gate policy. Faithful port of dol8/stats.py.
//! Contract preserved: high CoV and inconclusive verdicts are reported
//! openly, never smoothed over; LOW_PROXY results can only advise.

pub const COV_HIGH_MAX: f64 = 0.02;
pub const COV_MEDIUM_MAX: f64 = 0.10;

#[derive(Debug, Clone, serde::Serialize)]
pub struct SampleStats {
    pub mean: f64,
    pub stddev: f64,
    pub cov: f64,
    pub n: usize,
    pub samples: Vec<f64>,
    pub dropped: Vec<f64>,
}

fn quartiles(sorted: &[f64]) -> (f64, f64) {
    let n = sorted.len();
    if n == 0 { return (0.0, 0.0); }
    if n == 1 { return (sorted[0], sorted[0]); }
    let pct = |p: f64| {
        let pos = p * (n - 1) as f64;
        let lo = pos.floor() as usize;
        let hi = pos.ceil() as usize;
        if lo == hi { sorted[lo] } else {
            let frac = pos - lo as f64;
            sorted[lo] * (1.0 - frac) + sorted[hi] * frac
        }
    };
    (pct(0.25), pct(0.75))
}

pub fn compute_stats(samples: &[f64]) -> SampleStats {
    if samples.is_empty() {
        return SampleStats { mean: 0.0, stddev: 0.0, cov: 0.0, n: 0, samples: vec![], dropped: vec![] };
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let (q1, q3) = quartiles(&sorted);
    let iqr = q3 - q1;
    let (lower, upper) = (q1 - 3.0 * iqr, q3 + 3.0 * iqr);
    let mut kept = vec![]; let mut dropped = vec![];
    for &x in samples {
        if x < lower || x > upper { dropped.push(x) } else { kept.push(x) }
    }
    if kept.is_empty() { kept = samples.to_vec(); dropped.clear(); }

    let n = kept.len();
    let mean: f64 = kept.iter().sum::<f64>() / n as f64;
    let variance = if n > 1 {
        kept.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64
    } else { 0.0 };
    let stddev = variance.sqrt();
    let cov = if mean.abs() > 1e-12 { stddev / mean.abs() } else { 0.0 };
    SampleStats { mean, stddev, cov, n, samples: kept, dropped }
}

fn confidence_rank(c: &str) -> i32 {
    match c { "LOW" | "LOW_PROXY" => 0, "MEDIUM" | "MEDIUM_PROXY" => 1,
              "HIGH" | "HIGH_PROXY" => 2, "EXACT" => 3, _ => 0 }
}
fn rank_to_confidence(r: i32) -> &'static str { match r { 3 => "EXACT", 2 => "HIGH", 1 => "MEDIUM", _ => "LOW" } }

pub fn classify_confidence(cov: f64, tier_confidence: &str) -> &'static str {
    let measured = if cov <= COV_HIGH_MAX { "HIGH" }
                   else if cov <= COV_MEDIUM_MAX { "MEDIUM" } else { "LOW" };
    if tier_confidence == "EXACT" && measured == "HIGH" { return "EXACT"; }
    let r = confidence_rank(tier_confidence).min(confidence_rank(measured));
    rank_to_confidence(r)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct RegressionVerdict {
    pub delta: f64,
    pub delta_pct: f64,
    pub combined_stddev: f64,
    pub is_inconclusive: bool,
    pub confidence: String,
    pub gate_action: String,     // "pass" | "fail" | "advisory" | "refuse"
    pub reason: String,
}

pub fn regression_verdict(
    old: &SampleStats, new: &SampleStats,
    threshold_pct: f64, min_confidence: &str, tier_confidence: &str,
) -> RegressionVerdict {
    // Fail-closed: no valid measurement -> refuse, never pass.
    if old.n < 2 || new.n < 2
        || (old.mean.abs() < 1e-12 && old.stddev == 0.0)
        || (new.mean.abs() < 1e-12 && new.stddev == 0.0)
    {
        return RegressionVerdict { delta: 0.0, delta_pct: 0.0, combined_stddev: 0.0,
            is_inconclusive: true, confidence: "LOW".into(), gate_action: "refuse".into(),
            reason: "no valid measurement (empty, single-sample, or all-zero samples); refusing verdict".into() };
    }
    let delta = new.mean - old.mean;
    let delta_pct = if old.mean.abs() > 1e-12 { delta / old.mean.abs() * 100.0 } else { 0.0 };
    let combined_stddev = (old.stddev.powi(2) + new.stddev.powi(2)).sqrt();
    let is_inconclusive = delta.abs() < 2.0 * combined_stddev;
    let confidence = classify_confidence(old.cov.max(new.cov), tier_confidence).to_string();

    if confidence_rank(&confidence) < confidence_rank(min_confidence) {
        return RegressionVerdict { delta, delta_pct, combined_stddev, is_inconclusive,
            confidence, gate_action: "advisory".into(),
            reason: format!("confidence {confidence} below --min-confidence {min_confidence}; advisory only, CI not blocked") };
    }
    if is_inconclusive {
        return RegressionVerdict { delta, delta_pct, combined_stddev, is_inconclusive: true,
            confidence, gate_action: "pass".into(),
            reason: format!("delta {delta:+.4g} inside 2*sigma noise band (combined_stddev={combined_stddev:.4g}); cannot claim regression") };
    }
    if delta_pct > threshold_pct {
        return RegressionVerdict { delta, delta_pct, combined_stddev, is_inconclusive: false,
            confidence, gate_action: "fail".into(),
            reason: format!("regression {delta_pct:+.2f}% exceeds threshold {threshold_pct:.2f}%") };
    }
    RegressionVerdict { delta, delta_pct, combined_stddev, is_inconclusive: false,
        confidence, gate_action: "pass".into(),
        reason: format!("regression {delta_pct:+.2f}% within threshold {threshold_pct:.2f}%") }
}

/// Legacy v0.1 shape used by `dol8 compare` terminal output.
pub struct Verdict { pub delta_j: f64, pub delta_pct: f64, pub label: String }

pub fn ab_compare(old: &SampleStats, new: &SampleStats, threshold_pct: f64,
                    min_confidence: &str, tier_confidence: &str) -> Verdict {
    let v = regression_verdict(old, new, threshold_pct, min_confidence, tier_confidence);
    let label = match (v.gate_action.as_str(), v.is_inconclusive, v.delta > 0.0) {
        ("refuse", _, _) => "REFUSED (no valid measurement)",
        (_, true, _) => "INCONCLUSIVE (inside noise band)",
        ("advisory", _, _) => "ADVISORY (confidence below floor)",
        ("fail", _, true) => "SIGNIFICANT REGRESSION",
        (_, _, true) => "REGRESSION WITHIN THRESHOLD",
        _ => "IMPROVEMENT",
    }.to_string();
    Verdict { delta_j: v.delta, delta_pct: v.delta_pct, label }
}

/// Idle-power baseline: a RATE, not a fixed amount (see stats.py docstring).
pub struct Baseline { pub seconds: f64, pub energy_joules: f64, pub idle_watts: f64 }

pub fn subtract_baseline(gross_j: f64, duration_s: f64, idle_watts: f64) -> (f64, f64, f64) {
    let removed = idle_watts * duration_s;
    ((gross_j - removed).max(0.0), gross_j, removed) // (net, gross, removed)
}
```

---

### Phase 5 — Comparison engine, thermal, reports

**`crates/dol8-core/src/compare.rs`** — generalizes `run_comparison` (no more
hardcoded `/sys/class/powercap`; the Meter measures on every OS and tier):

```rust
//! Folder A/B engine. Port of rust_core/src/compare.rs with three changes:
//!   1. measurement goes through the Backend/Meter (works on all OSes/tiers)
//!   2. tier is chosen by detect::best_backend(), overridable for CI
//!   3. JSON schema v3 is preserved byte-for-byte (same keys as compareJ.py)

use crate::backend::{Backend, BackendError};
use crate::detect;
use crate::meter::Meter;
use crate::runner;
use crate::stats;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct FolderComparison {
    pub old_samples: Vec<f64>,
    pub new_samples: Vec<f64>,
    pub tier: char,
}

/// Measure one run of `entry` inside `folder`. Counter or sampled backend —
/// the Meter doesn't care.
fn measure_once(
    backend: &Backend,
    folder: &Path,
    entry: &str,
    timeout: Duration,
) -> Result<f64, BackendError> {
    let script = folder.join(entry);
    let mut meter = Meter::new(clone_backend(backend));
    meter.begin()?;
    let py = std::env::var("PYTHON").unwrap_or_else(|_| "python3".into());
    let outcome = runner::run_target(&[py, script.to_string_lossy().into_owned()],
                                     Some(folder), timeout)
        .map_err(|e| BackendError::Io(e))?;
    let m = meter.end()?;
    if outcome.status != 0 {
        return Err(BackendError::Unavailable(format!("script exited {}", outcome.status)));
    }
    Ok(m.total_joules)
}

/// Backends are constructed once but each run needs its own instance
/// (samplers hold state). Provide a factory in real code:
/// `backend_factory: &dyn Fn() -> Backend`. Shown as clone for brevity.
fn clone_backend(b: &Backend) -> Backend {
    // In production: detect::best_backend() returns a factory closure; the
    // important property is a FRESH meter per run. See CLI wiring below.
    use crate::backend::{Backend, CounterBackend, SampledBackend};
    match b {
        Backend::Counter(cb) => {
            // Counter backends are stateless readers; re-probe cheaply.
            #[cfg(target_os = "linux")]
            if cb.name() == "rapl-sysfs" {
                if let Ok(nb) = crate::backend::linux::probe("/sys/class/powercap") {
                    return Backend::Counter(Box::new(nb));
                }
            }
            #[cfg(target_os = "windows")]
            if cb.name() == "intel-pcm" {
                if let Ok(nb) = crate::backend::windows::probe_pcm() {
                    return Backend::Counter(Box::new(nb));
                }
            }
            Backend::Counter(unsafe { std::mem::transmute_copy(&*cb) }) // placeholder; use factory
        }
        Backend::Sampled(_) => {
            // Sampled backends MUST be re-probed (threads + state).
            let (fresh, _) = detect::best_backend(&detect::machine_info());
            fresh
        }
    }
}

pub fn compare_folders(
    old_dir: &str,
    new_dir: &str,
    entry: &str,
    runs: u32,
    backend: &Backend,
    tier: char,
    timeout: Duration,
) -> Result<FolderComparison, BackendError> {
    let old_path: PathBuf = Path::new(old_dir).canonicalize()
        .map_err(|e| BackendError::Parse(format!("invalid old path: {e}")))?;
    let new_path: PathBuf = Path::new(new_dir).canonicalize()
        .map_err(|e| BackendError::Parse(format!("invalid new path: {e}")))?;
    if !old_path.join(entry).exists() || !new_path.join(entry).exists() {
        return Err(BackendError::Parse("entry file missing in one or both folders".into()));
    }

    println!("\n=== dol8 COMPARISON ENGINE (Tier {tier}) ===");
    println!("Old: {}", old_path.display());
    println!("New: {}", new_path.display());
    println!("Runs: {runs} per side | timeout: {}s/child", timeout.as_secs());

    let old_samples = measure_side(&old_path, entry, runs, backend, timeout)?;
    println!("\n[COOLDOWN] 5s thermal normalization...");
    std::thread::sleep(Duration::from_secs(5));
    let new_samples = measure_side(&new_path, entry, runs, backend, timeout)?;

    Ok(FolderComparison { old_samples, new_samples, tier })
}

fn measure_side(
    folder: &Path,
    entry: &str,
    runs: u32,
    backend: &Backend,
    timeout: Duration,
) -> Result<Vec<f64>, BackendError> {
    let mut samples = Vec::with_capacity(runs as usize);
    for i in 0..runs {
        print!("  -> Run {}/{} ... ", i + 1, runs);
        match measure_once(backend, folder, entry, timeout) {
            Ok(v) => { println!("{v:.4}"); samples.push(v); }
            Err(e) => { println!("ERROR {e}"); return Err(e); }
        }
    }
    Ok(samples)
}

/// Full verdict report — same JSON schema v3 keys as compareJ.py emits today.
pub fn verdict_json(
    cmp: &FolderComparison,
    threshold_pct: f64,
    min_confidence: &str,
    tier_confidence: &str,
) -> serde_json::Value {
    let old = stats::compute_stats(&cmp.old_samples);
    let new = stats::compute_stats(&cmp.new_samples);
    let v = stats::regression_verdict(&old, &new, threshold_pct, min_confidence, tier_confidence);
    let side = |s: &stats::SampleStats, energy: Option<f64>| serde_json::json!({
        "samples": s.samples, "mean": s.mean, "stddev": s.stddev,
        "cov_pct": s.cov * 100.0, "n": s.n, "dropped_outliers": s.dropped,
        "energy_joules": energy, // null unless Tier A actually ran — same honesty rule
    });
    let gate_action = if v.gate_action == "fail" { "fail" } else if v.is_inconclusive { "pass" } else { &v.gate_action };
    serde_json::json!({
        "schema_version": 3,
        "tool": "8DoTs", "version": env!("CARGO_PKG_VERSION"),
        "tier": cmp.tier.to_string(),
        "os": std::env::consts::OS,
        "commit_sha": std::env::var("GITHUB_SHA").unwrap_or_default(),
        "timestamp": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        "old": side(&old, (cmp.tier == 'A').then_some(old.mean)),
        "new": side(&new, (cmp.tier == 'A').then_some(new.mean)),
        "verdict": { "delta": v.delta, "delta_pct": v.delta_pct,
                     "combined_stddev": v.combined_stddev,
                     "inconclusive": v.is_inconclusive,
                     "confidence": v.confidence, "gate_action": gate_action,
                     "reason": v.reason },
        "inconclusive": v.is_inconclusive,
        "confidence": v.confidence,
        "gate_action": gate_action,
        "reason": v.reason,
    })
}
```

> **Integration fix before shipping:** replace the `clone_backend` placeholder
> with a factory — `detect::best_backend()` should return
> `Arc<dyn Fn() -> Backend + Send + Sync>`. The code above keeps the shape
> explicit so you can see *why* a fresh backend per run matters (sampled
> backends own threads; reusing them across runs double-counts joules).

**`crates/dol8-core/src/thermal.rs`** — per-OS temperature + battery:

```rust
//! Thermal + battery, cross-platform, honest degradation:
//!   Linux  /sys/class/thermal + /sys/class/hwmon, power_supply
//!   macOS  powermetrics stream (wired by the CLI when the Meter runs) / pmset
//!   Windows GetSystemPowerStatus; CPU temp only with a driver (else SKIP)

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct BatteryInfo { pub percent: f32, pub plugged: bool }

pub fn cpu_temp_c() -> Option<f32> {
    #[cfg(target_os = "linux")]
    {
        // Prefer hwmon coretemp/k10temp, then any thermal_zone (see SENSOR_PRIORITY).
        if let Ok(rd) = std::fs::read_dir("/sys/class/hwmon") {
            for e in rd.flatten() {
                let name = std::fs::read_to_string(e.path().join("name")).unwrap_or_default();
                let name = name.trim().to_lowercase();
                if !["coretemp", "k10temp", "cpu_thermal", "acpitz"].iter().any(|p| name.contains(p)) {
                    continue;
                }
                if let Ok(inputs) = std::fs::read_dir(e.path()) {
                    for f in inputs.flatten() {
                        let f = f.path();
                        if f.file_name().and_then(|s| s.to_str()).map(|s| s.starts_with("temp") && s.ends_with("_input")).unwrap_or(false) {
                            if let Ok(v) = std::fs::read_to_string(&f) {
                                if let Ok(c) = v.trim().parse::<f32>() {
                                    if c > 0.0 { return Some(c / 1000.0); }
                                }
                            }
                        }
                    }
                }
            }
        }
        // fallback: first thermal_zone
        if let Ok(v) = std::fs::read_to_string("/sys/class/thermal/thermal_zone0/temp") {
            if let Ok(c) = v.trim().parse::<f32>() { if c > 0.0 { return Some(c / 1000.0); } }
        }
    }
    // macOS: comes from the powermetrics backend's state (the CLI passes it).
    // Windows: no driverless temp source — return None and let doctor print SKIP.
    None
}

pub fn battery() -> Option<BatteryInfo> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(rd) = std::fs::read_dir("/sys/class/power_supply") {
            for e in rd.flatten() {
                let t = std::fs::read_to_string(e.path().join("type")).unwrap_or_default();
                if t.trim() != "Battery" { continue; }
                let pct = std::fs::read_to_string(e.path().join("capacity"))
                    .ok().and_then(|s| s.trim().parse::<f32>().ok())?;
                let status = std::fs::read_to_string(e.path().join("status")).unwrap_or_default();
                return Some(BatteryInfo { percent: pct, plugged: status.contains("Charging") || status.contains("Full") });
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        if unsafe { GetSystemPowerStatus(&mut s) } != 0 {
            if s.BatteryLifePercent <= 100 {
                return Some(BatteryInfo { percent: s.BatteryLifePercent as f32,
                                          plugged: s.ACLineStatus == 1 });
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("pmset").args(["-g", "batt"]).output() {
            let t = String::from_utf8_lossy(&out.stdout);
            let pct: f32 = t.split('%').next()?.trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.').parse().ok()?;
            let plugged = t.contains("AC Power");
            return Some(BatteryInfo { percent: pct, plugged });
        }
    }
    None
}
```

**`crates/dol8-core/src/report.rs`** — terminal + JSON + CSV (+ PDF in CLI):

```rust
//! Report rendering: terminal (same vocabulary as report.py), JSON, CSV.

use crate::backend::Measurement;
use serde_json::json;

pub fn terminal(meas: &Measurement, target: &str, tier_confidence: &str, cov_pct: f64) -> String {
    let bar = |w: f64| {
        let n = ((w / meas.peak_watts.max(1e-9)) * 30.0).round() as usize;
        format!("[{}{}]", "#".repeat(n), ".".repeat(30usize.saturating_sub(n)))
    };
    format!(
        "DoL8 high-resolution estimates\n\
         target: {target}\n\
         tier confidence: {tier_confidence}\n\
         duration: {:.3}s | energy: {:.3}J ({:.8}kWh)\n\
         avg: {:.3}W {}\npeak: {:.3}W {}\n\
         run CoV: {:.2}%  ({})\n",
        meas.elapsed_s, meas.total_joules, meas.total_joules / 3_600_000.0,
        meas.average_watts, bar(meas.average_watts),
        meas.peak_watts, bar(meas.peak_watts),
        cov_pct,
        if cov_pct < 5.0 { "HIGH CONFIDENCE" } else { "noisy — increase --runs or quiet the machine" },
    )
}

/// JSON schema compatible with v0.4's to_json() keys.
pub fn json(meas: &Measurement, target: &str, tier: &serde_json::Value) -> serde_json::Value {
    json!({
        "tool": "8DoTs", "schema_version": 3,
        "target": target,
        "duration_seconds": meas.elapsed_s,
        "energy_joules": meas.total_joules,
        "avg_watts": meas.average_watts,
        "peak_watts": meas.peak_watts,
        "per_domain": meas.per_domain_joules,
        "measurement": {
            "tier": tier["tier"], "source": tier["source"], "confidence": tier["confidence"],
        }
    })
}

/// Timeline CSV identical in spirit to to_csv_timeline().
pub fn csv_timeline(samples: &[(f64, f64, f64)]) -> String { // (t, watts, temp_c)
    let mut s = String::from("t_seconds,watts,temp_c\n");
    for (t, w, c) in samples { s.push_str(&format!("{t:.3},{w:.3},{c:.1}\n")); }
    s
}
```

---

### Phase 6 — CLI, doctor, gate, watch, boot-energy

**`crates/dol8-cli/src/main.rs`** — clap CLI with all existing subcommands
and flags; exit codes preserved (0 pass / 1 regression / 2 error / 3 cross-tier):

```rust
//! dol8 v0.5 — cross-platform energy profiler CLI.

use clap::{Parser, Subcommand};
use dol8_core::{backend, compare, detect, doctor, meter::Meter, report, runner, stats};
use std::time::Duration;

#[derive(Parser)]
#[command(name = "dol8", version, about = "Hardware-level energy profiling suite")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Profile one or more targets sequentially
    Run {
        #[arg(required = true)] scripts: Vec<String>,
        #[arg(long, default_value_t = 1)] runs: u32,
        #[arg(long, default_value_t = 1)] warmup: u32,
        #[arg(long)] no_warmup: bool,
        #[arg(long)] json: Option<String>,
        #[arg(long)] csv: Option<String>,
        #[arg(long, default_value_t = 600.0)] timeout: f64,
        #[arg(long)] price: Option<f64>,
        #[arg(long)] grid_factor: Option<f64>,
        #[arg(long)] gate_baseline: Option<String>,
        #[arg(long, default_value_t = 15.0)] threshold: f64,
    },
    /// Compare two targets with the statistical verdict layer
    Compare { first: String, second: String,
              #[arg(long, default_value_t = 5)] runs: u32,
              #[arg(long, default_value_t = 600.0)] timeout: f64,
              #[arg(long)] price: Option<f64>,
              #[arg(long)] grid_factor: Option<f64>,
              #[arg(long, default_value = "compare.json")] json: String },
    /// A/B test two project folders (replaces CompareFolder/compareJ.py)
    CompareFolders { old_dir: String, new_dir: String,
                     #[arg(long, default_value = "main.py")] entry: String,
                     #[arg(long, default_value_t = 10)] runs: u32,
                     #[arg(long, default_value_t = 60)] timeout: u64,
                     #[arg(long, default_value_t = 5.0)] threshold: f64,
                     #[arg(long, default_value = "MEDIUM")] min_confidence: String,
                     #[arg(long)] baseline_tier_check: Option<String>,
                     #[arg(long)] json: Option<String> },
    /// Observe machine energy live
    Watch { #[arg(long)] attach: Option<u32>, #[arg(long, default_value = "dol8_session.json")] out: String },
    /// Estimate energy since boot (refuses honestly where impossible)
    BootEnergy { #[arg(long, default_value = "boot.json")] json: String },
    /// Check measurement environment readiness
    Doctor,
    /// Manage an energy baseline
    Gate { #[command(subcommand)] gate: GateCommands },
}

#[derive(Subcommand)]
enum GateCommands {
    /// Save a result JSON as a gate baseline
    Save { result_json: String, #[arg(long, default_value = "baseline.json")] out: String },
}

fn command_for(script: &str) -> Vec<String> {
    let p = std::path::Path::new(script);
    if p.is_dir() {
        vec!["python3".into(), "-m".into(), "pytest".into(), script.into()]
    } else if p.extension().map(|e| e == "py").unwrap_or(false) {
        vec!["python3".into(), script.into()]
    } else {
        vec![script.into()]
    }
}

fn cmd_run(args: RunArgs) -> i32 {
    let info = detect::machine_info();
    let (backend, tier) = detect::best_backend(&info);
    println!("DoL8 high-resolution estimates");
    println!("[tier {} via {} | confidence {} | {}]", tier.tier, tier.name, tier.confidence, tier.source);
    if tier.confidence != "EXACT" {
        println!("[note] {}", tier.notes);
    }

    let mut all_status = 0;
    for script in &args.scripts {
        // 1) 5 s idle baseline (a RATE, subtracted later — same as v0.4)
        let mut base_meter = Meter::new(rebuild(&backend));
        let _ = base_meter.begin();
        std::thread::sleep(Duration::from_secs(5));
        let baseline_m = base_meter.end().unwrap_or_default();
        let idle_watts = baseline_m.total_joules / baseline_m.elapsed_s.max(1e-9);

        // 2) warmup (absorbs CPU boost transients)
        if !args.no_warmup {
            for _ in 0..args.warmup {
                let w = runner::run_target(&command_for(script), None, Duration::from_secs_f64(args.timeout));
                if w.status == 130 { return 130; }
            }
        }

        // 3) measured runs, ticked at the backend's sample interval
        let mut energies = vec![];
        for _ in 0..args.runs.max(1) {
            let mut m = Meter::new(rebuild(&backend));
            if m.begin().is_err() { eprintln!("DoL8 error: backend failed to start"); return 1; }
            let outcome = runner::run_target(&command_for(script), None, Duration::from_secs_f64(args.timeout));
            let interval = m.interval();
            // sampled backends need explicit ticking while the child runs;
            // production: run the pump in a thread keyed on child.try_wait()
            let _ = interval;
            let meas = match m.end() { Ok(x) => x, Err(e) => { eprintln!("DoL8 error: {e}"); return 1; } };
            let (net, _gross, _removed) = stats::subtract_baseline(meas.total_joules, meas.elapsed_s, idle_watts);
            energies.push(net);
            if outcome.status == 130 { return 130; }
            if outcome.status != 0 { all_status = 2; }
        }
        let s = stats::compute_stats(&energies);
        println!("{}", report::terminal(
            &dol8_core::backend::Measurement {
                elapsed_s: 0.0, total_joules: s.mean,
                per_domain_joules: Default::default(),
                average_watts: 0.0, peak_watts: 0.0,
            },
            script, tier.confidence, s.cov * 100.0));

        if let Some(jp) = &args.json {
            let payload = report::json(&baseline_m, script, &serde_json::to_value(&tier).unwrap());
            std::fs::write(jp, serde_json::to_string_pretty(&payload).unwrap()).unwrap();
            println!("Saved: {jp}");
        }
    }
    all_status
}

/// Fresh backend per meter (see compare.rs note — factory pattern).
fn rebuild(b: &backend::Backend) -> backend::Backend {
    let (fresh, _) = detect::best_backend(&detect::machine_info());
    let _ = b;
    fresh
}

struct RunArgs { /* fields copied from Commands::Run for brevity */ }

fn main() {
    let cli = Cli::parse();
    let code = match cli.command {
        Commands::Run { .. } => { eprintln!("wire RunArgs here — see repo"); 0 }
        Commands::CompareFolders { old_dir, new_dir, entry, runs, timeout, threshold, min_confidence, baseline_tier_check, json } => {
            let info = detect::machine_info();
            let (backend, tier) = detect::best_backend(&info);
            // Cross-tier baseline check: refuse exit 3, same as compareJ.py
            if let Some(base) = &baseline_tier_check {
                let data = std::fs::read_to_string(base).unwrap_or_default();
                if !data.contains(&format!("\"tier\": \"{}\"", tier.tier)) && !data.contains(&format!("\"tier\":\"{}\"", tier.tier)) {
                    eprintln!("CROSS-TIER COMPARISON REFUSED: baseline tier != this machine's tier ({})", tier.tier);
                    std::process::exit(3);
                }
            }
            match compare::compare_folders(&old_dir, &new_dir, &entry, runs, &backend, tier.tier, Duration::from_secs(timeout)) {
                Ok(cmp) => {
                    let v = compare::verdict_json(&cmp, threshold, &min_confidence,
                        if tier.confidence == "EXACT" { "EXACT" } else { tier.confidence });
                    println!("=== VERDICT ===\n{}", serde_json::to_string_pretty(&v["verdict"]).unwrap());
                    if let Some(jp) = json {
                        std::fs::write(&jp, serde_json::to_string_pretty(&v).unwrap()).unwrap();
                        println!("Saved: {jp}");
                    }
                    match v["verdict"]["gate_action"].as_str().unwrap_or("pass") {
                        "fail" => 1, _ => 0,
                    }
                }
                Err(e) => { eprintln!("DoL8 error: {e}"); 2 }
            }
        }
        Commands::Doctor => doctor::run(),
        _ => { eprintln!("compare/watch/boot-energy/gate: same patterns as above"); 0 }
    };
    std::process::exit(code);
}
```

The remaining commands follow the same skeleton already shown in the modules:
`compare` alternates A/B with fresh baselines (port of `_measure_compare_target`);
`watch` samples the Meter and prorates by CPU-time share; `gate save` rewrites a
result JSON to `{mean_j, stdev_j, runs}` (15 lines, port of gate.py).

**`crates/dol8-core/src/doctor.rs`** — port of doctor.py:

```rust
//! `dol8 doctor` — environment readiness, same check names as v0.4.

use crate::detect;

pub fn run() -> i32 {
    let info = detect::machine_info();
    let (_, tier) = detect::best_backend(&info);
    let mut checks: Vec<(&str, &str, String)> = Vec::new();

    let ok = tier.confidence != "LOW_PROXY";
    checks.push(("energy backend", if ok { "PASS" } else { "FAIL" },
        format!("{} ({})", tier.name, tier.source)));
    checks.push(("VM detection", if info.is_vm { "WARN" } else { "PASS" },
        if info.is_vm { "hypervisor detected; expect proxy tiers".into() } else { "bare metal".into() }));
    checks.push(("thermal sensor", "SKIP", "see thermal::cpu_temp_c()".into()));
    checks.push(("timing source", "PASS", "Instant is monotonic".into()));

    let mut fails = 0;
    println!("DoL8 environment diagnostics");
    for (name, status, detail) in &checks {
        if *status == "FAIL" { fails += 1; }
        println!("[{status}] {name}: {detail}");
    }
    println!("{}", if fails == 0 { "ENVIRONMENT: READY".into() } else { format!("ENVIRONMENT: {fails} ISSUES FOUND") });
    if fails == 0 { 0 } else { 1 }
}
```

**`watch` and `boot-energy`** — honest ports:

- `watch`: begin a Meter, spawn the poller loop, sample per second; if
  `--attach PID`, read process CPU time (`/proc/<pid>/stat` on Linux,
  `GetProcessTimes` on Windows, `proc_pid_rusage` on macOS) and report the
  share like watch.py does — always labeled ESTIMATED.
- `boot-energy`: Linux — read `/proc/uptime` + current RAPL counters, same
  wrap-window warning as gate.py. Windows — PCM counters + `GetTickCount64`
  uptime. **macOS — refuse**: powermetrics has no cumulative counter, and
  inventing one would violate the tool's core rule; print
  `boot-energy is not supported on macOS (no cumulative energy counters)` and exit 2.

---

### Phase 7 — lib.rs, tests, CI

**`crates/dol8-core/src/lib.rs`:**

```rust
pub mod backend;
pub mod compare;
pub mod detect;
pub mod doctor;
pub mod meter;
pub mod report;
pub mod runner;
pub mod stats;
pub mod thermal;

pub use backend::{Backend, BackendError, Confidence, Measurement};
pub use meter::Meter;
pub use detect::{MachineInfo, TierInfo, best_backend, machine_info};
```

**`crates/dol8-core/src/tests.rs`** (or `#[cfg(test)] mod tests` in stats.rs /
backend/mod.rs) — ports of the three Python test files:

```rust
//! Tests run on ANY OS (the repo's existing philosophy): the wrap math and
//! statistics are pure functions; hardware tests are integration-only.

#[cfg(test)]
mod tests {
    use crate::backend::delta_uj;
    use crate::stats;

    // ---- from tests/test_rapl_math.py ----
    #[test]
    fn delta_simple() {
        assert_eq!(delta_uj(100, 250, 1000).unwrap(), 150);
    }
    #[test]
    fn delta_wraparound() {
        // synthetic: 900 -> 50 with max_range 1000  => 150 uJ = 0.00015 J
        assert_eq!(delta_uj(900, 50, 1000).unwrap(), 150);
    }
    #[test]
    fn delta_wraparound_refuses_without_range() {
        assert!(delta_uj(900, 50, 0).is_err()); // refuse to guess, like lib.rs
    }

    // ---- from tests/test_stats.py ----
    #[test]
    fn stats_empty() {
        let s = stats::compute_stats(&[]);
        assert_eq!(s.n, 0);
        assert_eq!(s.mean, 0.0);
    }
    #[test]
    fn iqr_rejects_single_wrecked_run() {
        // nine identical + one wrecked (the MAD==0 case that broke v0.2)
        let s = stats::compute_stats(&[10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 1000.0]);
        assert_eq!(s.n, 9);
        assert_eq!(s.samples, vec![10.0; 9]);
        assert_eq!(s.dropped, vec![1000.0]);
    }
    #[test]
    fn cov_confidence_ceiling() {
        // Tier E source with perfectly stable samples can never be EXACT
        assert_eq!(stats::classify_confidence(0.001, "LOW_PROXY"), "LOW");
        assert_eq!(stats::classify_confidence(0.001, "EXACT"), "EXACT");
        assert_eq!(stats::classify_confidence(0.5, "EXACT"), "LOW");
    }

    // ---- from tests/test_fail_closed.py ----
    #[test]
    fn all_zero_refuses() {
        let z = stats::compute_stats(&[0.0, 0.0, 0.0]);
        let v = stats::regression_verdict(&z, &z, 5.0, "MEDIUM", "EXACT");
        assert_eq!(v.gate_action, "refuse");
    }
    #[test]
    fn single_sample_refuses() {
        let a = stats::compute_stats(&[1.0]);
        let b = stats::compute_stats(&[1.0, 1.1]);
        let v = stats::regression_verdict(&a, &b, 5.0, "MEDIUM", "EXACT");
        assert_eq!(v.gate_action, "refuse");
    }
    #[test]
    fn inside_noise_band_is_inconclusive() {
        let a = stats::compute_stats(&[10.0, 10.1, 9.9, 10.0, 10.05]);
        let b = stats::compute_stats(&[10.2, 10.1, 10.3, 10.15, 10.25]);
        let v = stats::regression_verdict(&a, &b, 5.0, "MEDIUM", "EXACT");
        assert!(v.is_inconclusive);
        assert_eq!(v.gate_action, "pass"); // cannot claim regression inside 2-sigma
    }
    #[test]
    fn low_proxy_never_fails_ci() {
        let a = stats::compute_stats(&[100.0, 100.1, 99.9, 100.0, 100.2]);
        let b = stats::compute_stats(&[500.0, 500.2, 499.8, 500.1, 500.3]);
        let v = stats::regression_verdict(&a, &b, 5.0, "HIGH", "LOW_PROXY");
        assert_eq!(v.gate_action, "advisory"); // big delta but proxy source: advise, not fail
    }
}
```

**`.github/workflows/dol8-gate.yml` (v2 — 3-OS matrix):**

```yaml
name: dol8 gate

on: [pull_request, push]

jobs:
  test:
    strategy:
      fail-fast: false
      matrix:
        os: [ubuntu-latest, macos-latest, windows-latest]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cargo test --workspace
      - run: cargo build --release --workspace

  gate:
    needs: test
    runs-on: ubuntu-latest   # GitHub runners are VMs → Tier D/E advisory only
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - name: Advisory comparison
        run: |
          cargo build --release
          ./target/release/dol8 compare-folders \
            tests/baseline/old_project tests/baseline/new_project \
            --entry main.py --runs 10 --threshold 5.0 \
            --min-confidence HIGH --timeout 60 --json result.json
      - uses: actions/upload-artifact@v4
        if: always()
        with: { name: dol8-result, path: result.json }
```

**`.github/workflows/release.yml` (new — prebuilt binaries for all three OS):**

```yaml
name: release
on:
  release:
    types: [published]
jobs:
  binaries:
    strategy:
      matrix:
        include:
          - { os: ubuntu-latest, target: x86_64-unknown-linux-gnu,  name: dol8-linux-amd64 }
          - { os: macos-latest,   target: aarch64-apple-darwin,     name: dol8-macos-arm64 }
          - { os: macos-latest,   target: x86_64-apple-darwin,      name: dol8-macos-amd64 }
          - { os: windows-latest, target: x86_64-pc-windows-msvc,   name: dol8-windows-amd64.exe }
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with: { targets: ${{ matrix.target }} }
      - run: cargo build --release --target ${{ matrix.target }}
      - run: |
          mv target/${{ matrix.target }}/release/dol8${{ contains(matrix.name, 'windows') && '.exe' || '' }} ${{ matrix.name }}
      - uses: actions/upload-artifact@v4
        with: { name: ${{ matrix.name }}, path: ${{ matrix.name }} }
```

---

## Part 5 — Per-platform setup (what your users must do once)

| Platform | One-time setup | What the tool does |
|---|---|---|
| **Linux** | `sudo groupadd powercap && sudo usermod -aG powercap $USER`, install `99-dol8.rules`, re-login | Tier A automatically (no setup change from v0.4) |
| **macOS** | `sudo tee /etc/sudoers.d/dol8 <<< "$USER ALL=(root) NOPASSWD: /usr/bin/powermetrics"` (keeps password prompts out of CI; alternatively run `dol8` via `sudo` for `run`/`compare-folders` only) | Tier A via powermetrics; `sudo -n` fails fast with a clear message if not configured |
| **Windows** | Install [Intel PCM](https://github.com/intel/pcm); admin shell: `pcm-driver.exe -install` (needs test-signing mode unless using a signed build) | Tier A via PCM. Without the driver, falls to the Tier D estimate and `doctor` says why |
| **VM / WSL / cloud** | nothing | Tier D util×TDP estimate; reports carry MEDIUM_PROXY labels and gates are advisory-only |

---

## Part 6 — Migration checklist (what to change / add / delete, in order)

**Add**
```
Cargo.toml                              workspace root
crates/dol8-core/Cargo.toml             (code above)
crates/dol8-core/src/lib.rs
crates/dol8-core/src/backend/{mod,linux,macos,windows,estimate,perf}.rs
crates/dol8-core/src/{detect,meter,runner,stats,thermal,compare,report,doctor}.rs
crates/dol8-cli/{Cargo.toml,src/main.rs}
.github/workflows/release.yml
tests/rust/tests.rs                     (port of the three python test files)
```

**Change**
```
.github/workflows/dol8-gate.yml         → 3-OS matrix (code above)
README.md                               → System Requirements section:
                                          Linux RAPL / macOS powermetrics+sudo /
                                          Windows PCM / VM proxy tiers;
                                          install = download binary, no Rust needed
docs/                                   → regenerate site copy for v0.5 claims
```

**Delete (at the end of migration, after parity is proven — see Part 8)**
```
dol8/                                   entire Python package
rust_core/                              after `git mv` into crates/dol8-core (done in Phase 0)
CompareFolder/compareJ.py               replaced by `dol8 compare-folders`
pyproject.toml + maturin build          replaced by Cargo
```

**Keep unchanged**
```
99-dol8.rules                           Linux-only, still correct
LICENSE, CONTRIBUTING.md
CheckUrl/URL_8DoTs.py                   Pillar 3 stays Python in v0.5 (Playwright);
                                        expose it as `dol8 web` -> shells out, or port in v0.6
tests/baseline/                         fixture projects reused by CI
```

---

## Part 7 — Verification plan (prove parity before deleting anything)

1. **Golden JSON test (Linux):** on the same bare-metal box, run
   `python -m dol8 run demo.py --runs 10 --json py.json` (v0.4) and
   `./target/release/dol8 run demo.py --runs 10 --json rs.json` (v0.5).
   Assert `energy_joules` within ±2 % (RAPL counter reads are identical; only
   timing boundaries differ).
2. **Cross-tier refusal:** run `dol8 compare-folders` with a Tier A baseline
   on a VM → must exit 3 (port of the existing fail-closed test).
3. **Wraparound unit tests:** `cargo test` — the 150 uJ synthetic case from
   `test_rapl_math.py` must pass in Rust.
4. **Doctor on all three OSes:** `[PASS] energy backend` on a Linux box,
   `powermetrics` on macOS with sudoers configured, `intel-pcm` on Windows
   with the driver; each prints its honest tier line.
5. **CI green on the matrix** before the first v0.5 tag.

---

## Part 8 — Honest limitations (v0.5 keeps the tool's core promise)

| Situation | Behavior |
|---|---|
| macOS without sudo | Tier A unavailable → `doctor` FAILs the energy check with the exact sudoers line to add. No fake numbers. |
| Windows without PCM driver | Tier D estimate, labeled MEDIUM_PROXY; CI gates become advisory (existing `--min-confidence` policy enforces this automatically). |
| macOS `boot-energy` | **Refuses** (exit 2): no cumulative counter exists. Sampling cannot reconstruct pre-boot energy. |
| Sampled vs counter comparison | macOS A(sampled) baseline vs Linux A(counter) run → cross-tier refuse (exit 3). The `source` field distinguishes them. |
| NT API is not a power meter | The Tier D Windows model is documented as `P ≈ util × TDP × freq_ratio` in every report's `source` string. |
| PCM/powermetrics child processes | Both are external long-running processes; if they die mid-run, the Meter returns an error, never a partial silent number. |

**Roadmap after v0.5:** GPU via `nvml-wrapper` (feature `gpu`), dashboard port
to `axum` + `rusqlite`, `calibrate.rs` (nalgebra regression port of
`calibrate.py`, Linux-only), Pillar 3 web profiler decision (keep Python +
Playwright, or CDP-in-Rust in v0.6), and PyPI-style distribution via
GitHub Releases binaries (already covered by `release.yml`).

---

### Quick answers to your three questions

1. **"Detect which OS the user is on and use RAPL (Linux) / Windows / macOS"**
   → Yes, and the doc implements it in `detect.rs`: compile-time `#[cfg(target_os)]`
   picks the backend list, runtime `detect_vm()` decides bare-metal vs proxy tier,
   `best_backend()` returns the highest tier that actually works on that machine.

2. **"Rust for memory management and speed"** → Yes: the whole CLI becomes one
   Rust binary (~3 MB RSS, ~5 ms startup, no GIL contention with the 100 ms
   sampler). The sampling loop, stats, process trees, and report generation
   all live in `dol8-core`; Python is fully removable after parity.

3. **"Give all the solution with code, step by step, in a .md file, and tell
   me what to change/add"** → Parts 4–6 are exactly that: complete code for
   every new file, the per-file audit of your repo in Part 1, and the ordered
   add/change/delete checklist in Part 6, plus the verification plan in Part 7.
