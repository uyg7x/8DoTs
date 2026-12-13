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

#[cfg(target_os = "windows")]
use windows_sys::Win32::System::Power::{
    CallNtPowerInformation, ProcessorInformation, PROCESSOR_POWER_INFORMATION,
};
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::Threading::GetSystemTimes;

// ---------------------------------------------------------------- PCM Tier A

pub struct PcmBackend {
    // PCM runs `pcm -csv` as a child; the reader thread keeps the latest
    // cumulative per-socket Package/DRAM energy (Joules) from its CSV lines.
    child: Mutex<Option<std::process::Child>>,
    latest: std::sync::Arc<Mutex<Option<(f64, f64)>>>, // (package_j_sum, dram_j_sum)
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

fn which(bin: &str) -> bool {
    std::process::Command::new("where")
        .arg(bin)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn probe_pcm() -> Result<PcmBackend, BackendError> {
    if std::env::consts::OS != "windows" {
        return Err(BackendError::Unavailable(
            "PCM backend is Windows-only".into(),
        ));
    }
    if !(which("pcm") || which("pcm.exe")) {
        return Err(BackendError::Unavailable(
            "Intel PCM not found. Install Intel PCM and its driver \
             (pcm-driver.exe -install, admin + test-signing) for Tier A on Windows."
                .into(),
        ));
    }
    Ok(PcmBackend {
        child: Mutex::new(None),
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
            if h.contains("Package energy (Joules)") {
                pkg += v;
                any = true;
            } else if h.contains("DRAM energy (Joules)") {
                dram += v;
            }
        }
    }
    any.then_some((pkg, dram))
}

impl CounterBackend for PcmBackend {
    fn name(&self) -> &'static str {
        "intel-pcm"
    }
    fn confidence(&self) -> Confidence {
        Confidence::Exact
    }

    fn activate(&self) -> Result<(), BackendError> {
        let mut guard = self.child.lock().map_err(|_| BackendError::Parse("pcm lock poisoned".into()))?;
        if guard.is_some() {
            return Ok(()); // already running
        }
        let mut child = std::process::Command::new("pcm")
            .args(["-csv"])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| BackendError::Unavailable("pcm stdout".into()))?;
        let latest = self.latest.clone();
        let stop = self.stop.clone();
        std::thread::spawn(move || {
            use std::io::BufRead;
            let mut lines = std::io::BufReader::new(stdout).lines();
            let mut header: Vec<String> = Vec::new();
            while let Some(Ok(line)) = lines.next() {
                if stop.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                if line.starts_with('\u{feff}') || (line.contains("SYSTEM;") && header.is_empty()) {
                    header = line.split(';').map(|s| s.trim().to_string()).collect();
                    continue;
                }
                if !header.is_empty() {
                    let hrefs: Vec<&str> = header.iter().map(|s| s.as_str()).collect();
                    if let Some(v) = parse_pcm_csv(&hrefs, &line) {
                        if let Ok(mut g) = latest.lock() {
                            *g = Some(v);
                        }
                    }
                }
            }
        });
        *guard = Some(child);
        Ok(())
    }

    fn snapshot_uj(&self) -> Result<BTreeMap<String, u64>, BackendError> {
        // PCM emits one CSV line per second; wait briefly for the first sample.
        for _ in 0..20 {
            {
                let guard = self
                    .latest
                    .lock()
                    .map_err(|_| BackendError::Parse("pcm state poisoned".into()))?;
                if guard.is_some() {
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let guard = self
            .latest
            .lock()
            .map_err(|_| BackendError::Parse("pcm state poisoned".into()))?;
        let (pkg, dram) = guard.ok_or_else(|| {
            BackendError::Parse("PCM has not produced a sample yet (driver loaded? admin?)".into())
        })?;
        let mut out = BTreeMap::new();
        out.insert("package@pcm".into(), (pkg * 1_000_000.0) as u64);
        out.insert("dram@pcm".into(), (dram * 1_000_000.0) as u64);
        Ok(out)
    }

    fn max_range_uj(&self, _: &str) -> Option<u64> {
        None // u64::MAX wrap is unreachable for f64-scaled joule snapshots
    }

    fn total_joules_between(
        &self,
        start: &BTreeMap<String, u64>,
        end: &BTreeMap<String, u64>,
    ) -> Result<f64, BackendError> {
        let s_pkg = *start.get("package@pcm").unwrap_or(&0) as f64 / 1e6;
        let e_pkg = *end.get("package@pcm").unwrap_or(&0) as f64 / 1e6;
        let s_dram = *start.get("dram@pcm").unwrap_or(&0) as f64 / 1e6;
        let e_dram = *end.get("dram@pcm").unwrap_or(&0) as f64 / 1e6;
        Ok((e_pkg - s_pkg).max(0.0) + (e_dram - s_dram).max(0.0))
    }

    fn deactivate(&self) {
        self.stop
            .store(true, std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut guard) = self.child.lock() {
            if let Some(mut c) = guard.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
    }
}

// ------------------------------------------------------- Tier D: NT estimate

#[cfg(target_os = "windows")]
#[derive(Default, Clone, Copy)]
struct CpuTimes {
    idle: u64,
    kernel: u64,
    user: u64,
}

pub struct NtEstimateBackend {
    tdp_w: f64,
    #[cfg(target_os = "windows")]
    prev: Mutex<CpuTimes>,
}

pub fn probe_nt(tdp_w: f64) -> NtEstimateBackend {
    NtEstimateBackend {
        tdp_w,
        #[cfg(target_os = "windows")]
        prev: Mutex::new(CpuTimes::default()),
    }
}

#[cfg(target_os = "windows")]
fn filetime_u64(ft: windows_sys::Win32::Foundation::FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

#[cfg(target_os = "windows")]
fn cpu_utilization(prev: &mut CpuTimes) -> Option<f64> {
    let cur = prime_cpu_times()?;
    let d_idle = cur.idle.saturating_sub(prev.idle);
    let d_total = cur.kernel.saturating_sub(prev.kernel) + cur.user.saturating_sub(prev.user);
    *prev = cur;
    if d_total == 0 {
        return None;
    }
    Some((1.0 - d_idle as f64 / d_total as f64).clamp(0.0, 1.0))
}

/// One real GetSystemTimes reading, or None if the API fails. Used to prime
/// the delta baseline so the FIRST current_power_mw() call diffs against
/// reality instead of (0,0,0); without priming the first sample is garbage
/// and short runs under-report. Callers must fail closed on None — priming
/// with a zero baseline would reintroduce the garbage first delta.
#[cfg(target_os = "windows")]
fn prime_cpu_times() -> Option<CpuTimes> {
    let mut idle = windows_sys::Win32::Foundation::FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut kernel = windows_sys::Win32::Foundation::FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut user = windows_sys::Win32::Foundation::FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if ok == 0 {
        return None;
    }
    Some(CpuTimes {
        idle: filetime_u64(idle),
        kernel: filetime_u64(kernel),
        user: filetime_u64(user),
    })
}

#[cfg(target_os = "windows")]
fn avg_freq_ratio() -> Option<f64> {
    let mut sysinfo: SYSTEM_INFO = unsafe { std::mem::zeroed() };
    unsafe { GetSystemInfo(&mut sysinfo) };
    let n = sysinfo.dwNumberOfProcessors as usize;
    if n == 0 {
        return None;
    }
    let mut buf = vec![0u8; n * std::mem::size_of::<PROCESSOR_POWER_INFORMATION>()];
    let status = unsafe {
        CallNtPowerInformation(
            ProcessorInformation,
            std::ptr::null(),
            0,
            buf.as_mut_ptr() as *mut _,
            buf.len() as u32,
        )
    };
    if status < 0 {
        return None; // NTSTATUS: negative = error
    }
    let infos: &[PROCESSOR_POWER_INFORMATION] = unsafe {
        std::slice::from_raw_parts(buf.as_ptr() as *const _, n)
    };
    let cur: u64 = infos.iter().map(|i| i.CurrentMhz as u64).sum();
    let max: u64 = infos.iter().map(|i| i.MaxMhz as u64).sum();
    if max == 0 {
        None
    } else {
        Some(cur as f64 / max as f64)
    }
}

impl SampledBackend for NtEstimateBackend {
    fn name(&self) -> &'static str {
        "nt-util-x-tdp"
    }
    fn confidence(&self) -> Confidence {
        Confidence::Medium
    }

    fn start_sampling(&mut self) -> Result<(), BackendError> {
        #[cfg(target_os = "windows")]
        {
            // Prime the delta baseline so the FIRST tick diffs against a real
            // reading instead of (0,0,0). Fail closed if GetSystemTimes fails:
            // priming with a zero baseline would produce a garbage first delta
            // and short runs would under-report.
            let mut guard = self.prev.lock().map_err(|_| BackendError::Parse("lock poisoned".into()))?;
            *guard = prime_cpu_times().ok_or_else(|| {
                BackendError::Unavailable("GetSystemTimes failed during start_sampling".into())
            })?;
            // Let a little real time pass so the next tick has a measurable delta.
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Ok(())
    }

    fn current_power_mw(&self) -> Result<BTreeMap<String, f64>, BackendError> {
        #[cfg(target_os = "windows")]
        {
            let mut prev = self
                .prev
                .lock()
                .map_err(|_| BackendError::Parse("lock".into()))?;
            let util = cpu_utilization(&mut prev)
                .ok_or_else(|| BackendError::Unavailable("GetSystemTimes failed".into()))?;
            let freq = avg_freq_ratio().unwrap_or(1.0);
            let mw = util * self.tdp_w * freq * 1000.0;
            let mut m = BTreeMap::new();
            m.insert("package".into(), mw);
            Ok(m)
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = self.tdp_w;
            Err(BackendError::Unavailable(
                "NT estimate backend is Windows-only".into(),
            ))
        }
    }

    fn stop_sampling(&mut self) -> Result<(), BackendError> {
        Ok(())
    }
}
