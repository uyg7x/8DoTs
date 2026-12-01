//! Machine detection: OS, VM/hypervisor, CPU vendor/model, TDP.
//! Then choose the best available backend — the v0.5 replacement for
//! capabilities.py's get_current_tier().

use crate::backend::{self, Backend};

#[derive(Debug, Clone)]
pub struct MachineInfo {
    pub os: &'static str, // std::env::consts::OS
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
    {
        info.tdp_w = backend::estimate::linux_tdp_hint().map(|(w, _)| w);
    }
    if info.tdp_w.is_none() {
        info.tdp_w = Some(65.0);
    }
    info
}

fn cpu_vendor(os: &str) -> Option<String> {
    #[cfg(target_os = "linux")]
    if os == "linux" {
        if let Ok(c) = std::fs::read_to_string("/proc/cpuinfo") {
            let c = c.to_lowercase();
            if c.contains("amd") {
                return Some("amd".into());
            }
            if c.contains("intel") {
                return Some("intel".into());
            }
        }
    }
    #[cfg(target_os = "windows")]
    if os == "windows" {
        if let Ok(p) = std::env::var("PROCESSOR_IDENTIFIER") {
            let p = p.to_lowercase();
            if p.contains("amd") {
                return Some("amd".into());
            }
            if p.contains("intel") {
                return Some("intel".into());
            }
        }
    }
    #[cfg(target_os = "macos")]
    if os == "macos" {
        if let Ok(out) = std::process::Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output()
        {
            let s = String::from_utf8_lossy(&out.stdout).to_lowercase();
            if s.contains("amd") {
                return Some("amd".into());
            }
            if s.contains("intel") {
                return Some("intel".into());
            }
        }
        return Some("apple".into()); // Apple Silicon reports no vendor string
    }
    let _ = os;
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
        if let Ok(out) = std::process::Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output()
        {
            return String::from_utf8_lossy(&out.stdout).trim().to_string();
        }
    }
    #[cfg(target_os = "windows")]
    if os == "windows" {
        if let Ok(p) = std::env::var("PROCESSOR_IDENTIFIER") {
            return p;
        }
    }
    let _ = os;
    String::new()
}

/// Best-effort VM detection per OS. None of the heuristics are perfect
/// alone, so each OS combines at least two signals (same philosophy as
/// capabilities.py's _is_vm).
fn detect_vm(os: &str) -> bool {
    match os {
        #[cfg(target_os = "linux")]
        "linux" => {
            if backend::estimate::is_wsl() {
                return true;
            }
            if let Ok(c) = std::fs::read_to_string("/proc/cpuinfo") {
                if c.to_lowercase().contains("hypervisor") {
                    return true;
                }
            }
            if let Ok(name) = std::fs::read_to_string("/sys/class/dmi/id/product_name") {
                let n = name.to_lowercase();
                if ["vmware", "virtualbox", "kvm", "xen", "qemu", "hyper-v", "docker"]
                    .iter()
                    .any(|v| n.contains(v))
                {
                    return true;
                }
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
                libc::sysctlbyname(
                    name.as_ptr(),
                    &mut val as *mut _ as *mut _,
                    &mut len,
                    std::ptr::null_mut(),
                    0,
                ) == 0 && val == 1
            }
        }
        #[cfg(target_os = "windows")]
        "windows" => {
            use windows_sys::Win32::System::Registry::{
                RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ,
            };
            let read = |subkey: &str, val: &str| -> Option<String> {
                let subkey: Vec<u16> =
                    subkey.encode_utf16().chain(std::iter::once(0)).collect();
                let vname: Vec<u16> = val.encode_utf16().chain(std::iter::once(0)).collect();
                let mut ty = 0u32;
                let mut buf = [0u8; 512];
                let mut len = buf.len() as u32;
                let ok = unsafe {
                    RegGetValueW(
                        HKEY_LOCAL_MACHINE,
                        subkey.as_ptr(),
                        vname.as_ptr(),
                        RRF_RT_REG_SZ,
                        &mut ty,
                        buf.as_mut_ptr() as *mut _,
                        &mut len,
                    )
                } == 0;
                if !ok {
                    return None;
                }
                // len includes the trailing NUL; decode UTF-16 pairs.
                let units: Vec<u16> = buf[..len as usize]
                    .chunks_exact(2)
                    .map(|c| u16::from_ne_bytes([c[0], c[1]]))
                    .take_while(|&u| u != 0)
                    .collect();
                Some(String::from_utf16_lossy(&units))
            };
            let subkey = "SYSTEM\\CurrentControlSet\\Control\\SystemInformation";
            let manufacturer = read(subkey, "SystemManufacturer").unwrap_or_default().to_lowercase();
            let product = read(subkey, "SystemProductName").unwrap_or_default().to_lowercase();
            ["vmware", "virtualbox", "kvm", "xen", "hyper-v"]
                .iter()
                .any(|v| manufacturer.contains(v))
                || product.contains("virtual")
        }
        _ => false,
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TierInfo {
    pub tier: char, // 'A' | 'D' | 'E'
    pub name: String,
    pub confidence: &'static str,
    pub source: String, // detailed source string for JSON
    pub is_vm: bool,
    pub notes: String,
}

/// Select the best backend for this machine. Order per OS:
///   Linux  : RAPL → perf → util×TDP → wall time
///   macOS  : powermetrics → wall time
///   Windows: Intel PCM → NT util×TDP → wall time
/// A VM on Linux skips RAPL/perf (hypervisor hides counters) and lands on
/// util×TDP; on WSL this is guaranteed by the is_wsl() check.
pub fn best_backend(info: &MachineInfo) -> (Backend, TierInfo) {
    #[cfg(target_os = "linux")]
    {
        if !info.is_vm {
            if let Ok(b) = backend::linux::probe("/sys/class/powercap") {
                return (
                    Backend::Counter(Box::new(b)),
                    TierInfo {
                        tier: 'A',
                        name: "rapl".into(),
                        confidence: "EXACT",
                        source: "intel-rapl-sysfs".into(),
                        is_vm: info.is_vm,
                        notes: "bare-metal Linux RAPL; exact Joules".into(),
                    },
                );
            }
        }
        #[cfg(feature = "perf")]
        if let Ok(_b) = backend::perf::probe() {
            return (
                Backend::Counter(Box::new(backend::perf::PerfProxyBackend)),
                TierInfo {
                    tier: 'D',
                    name: "perf".into(),
                    confidence: "MEDIUM_PROXY",
                    source: "perf-stat-instructions+cache-misses".into(),
                    is_vm: info.is_vm,
                    notes: "perf hardware counters; calibration required for Joules".into(),
                },
            );
        }
        let hint = backend::estimate::linux_tdp_hint();
        let b = backend::estimate::probe(hint.or(Some((65.0, "default-65w"))));
        return (
            Backend::Sampled(Box::new(b)),
            TierInfo {
                tier: 'D',
                name: "util-x-tdp".into(),
                confidence: "MEDIUM_PROXY",
                source: "cpu-utilization-x-tdp".into(),
                is_vm: info.is_vm,
                notes: "no hardware counters; estimate only, do not hard-gate".into(),
            },
        );
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(b) = backend::macos::probe() {
            return (
                Backend::Sampled(Box::new(b)),
                TierInfo {
                    tier: 'A',
                    name: "powermetrics".into(),
                    confidence: "EXACT",
                    source: "powermetrics-cpu_power-gpu_power".into(),
                    is_vm: info.is_vm,
                    notes: "sampled power integrated to Joules; requires sudo".into(),
                },
            );
        }
        return wall_tier(info, "macOS without powermetrics sudo access");
    }
    #[cfg(target_os = "windows")]
    {
        if !info.is_vm {
            if let Ok(b) = backend::windows::probe_pcm() {
                return (
                    Backend::Counter(Box::new(b)),
                    TierInfo {
                        tier: 'A',
                        name: "intel-pcm".into(),
                        confidence: "EXACT",
                        source: "intel-pcm-rapl-msr".into(),
                        is_vm: info.is_vm,
                        notes: "RAPL MSRs via PCM driver; exact Joules".into(),
                    },
                );
            }
        }
        let b = backend::windows::probe_nt(info.tdp_w.unwrap_or(65.0));
        return (
            Backend::Sampled(Box::new(b)),
            TierInfo {
                tier: 'D',
                name: "nt-util-x-tdp".into(),
                confidence: "MEDIUM_PROXY",
                source: "callntpowerinformation-x-tdp".into(),
                is_vm: info.is_vm,
                notes: "frequency+utilization model; estimate only, do not hard-gate".into(),
            },
        );
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        wall_tier(info, "unsupported OS")
    }
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
fn wall_tier(info: &MachineInfo, why: &str) -> (Backend, TierInfo) {
    (
        Backend::Sampled(Box::new(backend::estimate::WallTimeBackend)),
        TierInfo {
            tier: 'E',
            name: "wall_time".into(),
            confidence: "LOW_PROXY",
            source: "wall-clock-time".into(),
            is_vm: info.is_vm,
            notes: format!("{why}; advisory only"),
        },
    )
}

/// Diagnostic listing for `dol8 doctor` (mirror of available_sources()).
pub fn available_sources(info: &MachineInfo) -> Vec<(&'static str, bool, String)> {
    let mut out = Vec::new();
    #[cfg(target_os = "linux")]
    {
        out.push((
            "rapl",
            backend::linux::probe("/sys/class/powercap").is_ok(),
            "sysfs".into(),
        ));
        #[cfg(feature = "perf")]
        out.push((
            "perf",
            backend::perf::probe().is_ok(),
            "perf_event_paranoid".into(),
        ));
        out.push((
            "wsl",
            backend::estimate::is_wsl(),
            "/proc/sys/kernel/osrelease".into(),
        ));
    }
    #[cfg(target_os = "macos")]
    {
        out.push((
            "powermetrics",
            backend::macos::probe().is_ok(),
            "sudo NOPASSWD".into(),
        ));
    }
    #[cfg(target_os = "windows")]
    {
        out.push((
            "intel-pcm",
            backend::windows::probe_pcm().is_ok(),
            "pcm + driver".into(),
        ));
        out.push(("nt-power-api", true, "always present".into()));
    }
    out.push(("vm", info.is_vm, "heuristics".into()));
    out
}

/// Rank helper used by the CLI's cross-tier refusal logic.
pub fn confidence_rank(c: &str) -> i32 {
    match c {
        "LOW" | "LOW_PROXY" => 0,
        "MEDIUM" | "MEDIUM_PROXY" => 1,
        "HIGH" | "HIGH_PROXY" => 2,
        "EXACT" => 3,
        _ => 0,
    }
}
