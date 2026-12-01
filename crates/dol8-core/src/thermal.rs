//! Thermal + battery, cross-platform, honest degradation:
//!   Linux  /sys/class/thermal + /sys/class/hwmon, power_supply
//!   macOS  powermetrics stream (wired by the CLI when the Meter runs) / pmset
//!   Windows GetSystemPowerStatus; CPU temp only with a driver (else SKIP)

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct BatteryInfo {
    pub percent: f32,
    pub plugged: bool,
}

pub fn cpu_temp_c() -> Option<f32> {
    #[cfg(target_os = "linux")]
    {
        // Prefer hwmon coretemp/k10temp, then any thermal_zone (see SENSOR_PRIORITY).
        if let Ok(rd) = std::fs::read_dir("/sys/class/hwmon") {
            for e in rd.flatten() {
                let name = std::fs::read_to_string(e.path().join("name")).unwrap_or_default();
                let name = name.trim().to_lowercase();
                if !["coretemp", "k10temp", "cpu_thermal", "acpitz"]
                    .iter()
                    .any(|p| name.contains(p))
                {
                    continue;
                }
                if let Ok(inputs) = std::fs::read_dir(e.path()) {
                    for f in inputs.flatten() {
                        let f = f.path();
                        let keep = f
                            .file_name()
                            .and_then(|s| s.to_str())
                            .map(|s| s.starts_with("temp") && s.ends_with("_input"))
                            .unwrap_or(false);
                        if keep {
                            if let Ok(v) = std::fs::read_to_string(&f) {
                                if let Ok(c) = v.trim().parse::<f32>() {
                                    if c > 0.0 {
                                        return Some(c / 1000.0);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        // fallback: first thermal_zone
        if let Ok(v) =
            std::fs::read_to_string("/sys/class/thermal/thermal_zone0/temp")
        {
            if let Ok(c) = v.trim().parse::<f32>() {
                if c > 0.0 {
                    return Some(c / 1000.0);
                }
            }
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
                if t.trim() != "Battery" {
                    continue;
                }
                let pct = std::fs::read_to_string(e.path().join("capacity"))
                    .ok()
                    .and_then(|s| s.trim().parse::<f32>().ok())?;
                let status =
                    std::fs::read_to_string(e.path().join("status")).unwrap_or_default();
                return Some(BatteryInfo {
                    percent: pct,
                    plugged: status.contains("Charging") || status.contains("Full"),
                });
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        if unsafe { GetSystemPowerStatus(&mut s) } != 0 {
            if s.BatteryLifePercent <= 100 {
                return Some(BatteryInfo {
                    percent: s.BatteryLifePercent as f32,
                    plugged: s.ACLineStatus == 1,
                });
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("pmset").args(["-g", "batt"]).output() {
            let t = String::from_utf8_lossy(&out.stdout);
            let pct: f32 = t
                .split('%')
                .next()?
                .trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.')
                .parse()
                .ok()?;
            let plugged = t.contains("AC Power");
            return Some(BatteryInfo { percent: pct, plugged });
        }
    }
    None
}
