use crate::stats;
use serde_json::json;
use std::path::Path;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GateBaseline {
    pub mean_j: f64,
    pub stdev_j: f64,
    pub runs: u32,
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub threshold_pct: Option<f64>,
    #[serde(default)]
    pub saved_at: Option<String>,
}

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(serde::Deserialize, serde::Serialize, Debug)]
pub struct Record {
    pub target: String,
    cpu: String,
    backend: String,
    scope: Vec<String>,
    energy_basis: String,
    source_confidence: String,
    valid: bool,
    partial: bool,
    returncode: i32,
    mean_j: f64,
    stdev_j: f64,
    runs: u32,
}

impl Record {
    fn validate(&self) -> Result<(), String> {
        if !self.valid || self.partial || self.returncode != 0 {
            return Err("failed, partial or unresolved measurement".into());
        }
        if self.runs < 2
            || !self.mean_j.is_finite()
            || self.mean_j <= 1e-12
            || !self.stdev_j.is_finite()
            || self.stdev_j < 0.0
        {
            return Err("need two retained runs, positive mean and nonnegative deviation".into());
        }
        if [&self.target, &self.cpu, &self.backend, &self.energy_basis]
            .iter()
            .any(|s| s.trim().is_empty() || s.trim().eq_ignore_ascii_case("unknown"))
            || self.scope.is_empty()
            || self.scope.iter().any(|s| s.trim().is_empty())
            || self.scope.iter().collect::<BTreeSet<_>>().len() != self.scope.len()
            || !matches!(
                self.source_confidence.as_str(),
                "LOW" | "LOW_PROXY" | "MEDIUM" | "MEDIUM_PROXY" | "HIGH" | "HIGH_PROXY" | "EXACT"
            )
        {
            return Err("invalid provenance or scope".into());
        }
        Ok(())
    }

    fn stats(&self) -> stats::SampleStats {
        stats::SampleStats {
            mean: self.mean_j,
            stddev: self.stdev_j,
            cov: self.stdev_j / self.mean_j,
            n: self.runs as usize,
            samples: vec![],
            dropped: vec![],
        }
    }
}

fn record(report: &Value) -> Result<Record, String> {
    let mut row = report.clone();
    for key in ["mean_j", "stdev_j", "runs"] {
        row[key] = report["statistics"][key].clone();
    }
    let row: Record =
        serde_json::from_value(row).map_err(|e| format!("invalid schema 2 report: {e}"))?;
    row.validate()?;
    Ok(row)
}

pub type Targets = BTreeMap<String, Record>;

pub fn save_baseline(report: &Value, out: &Path) -> Result<usize, String> {
    if report["schema_version"] != 2 || report["partial"] == true {
        return Err("need complete schema 2 run report; regenerate legacy measurements".into());
    }
    let files = match report.get("files") {
        Some(v) => v.as_array().ok_or("invalid files")?.as_slice(),
        None => std::slice::from_ref(report),
    };
    if files.is_empty() {
        return Err("empty report".into());
    }
    let mut targets = Targets::new();
    for f in files {
        if !f.is_object() {
            return Err("invalid file record".into());
        }
        let row = record(f)?;
        if targets.insert(row.target.clone(), row).is_some() {
            return Err("duplicate workload".into());
        }
    }
    let data = json!({"schema_version":2,"targets":targets});
    std::fs::write(
        out,
        serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(targets.len())
}

#[derive(serde::Deserialize)]
struct Envelope {
    schema_version: u32,
    #[serde(default)]
    partial: bool,
    #[serde(deserialize_with = "unique_targets")]
    targets: Targets,
}
fn unique_targets<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Targets, D::Error> {
    struct Visitor;
    impl<'de> serde::de::Visitor<'de> for Visitor {
        type Value = Targets;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("unique workload IDs")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Targets, A::Error> {
            let mut targets = Targets::new();
            while let Some((key, row)) = map.next_entry::<String, Record>()? {
                row.validate().map_err(serde::de::Error::custom)?;
                if key != row.target || targets.insert(key, row).is_some() {
                    return Err(serde::de::Error::custom("duplicate or mismatched target"));
                }
            }
            Ok(targets)
        }
    }
    deserializer.deserialize_map(Visitor)
}

pub fn load_targets(path: &Path) -> Result<Targets, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let env: Envelope = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    if env.schema_version != 2 || env.partial {
        return Err("need complete schema 2 baseline".into());
    }
    Ok(env.targets)
}

pub fn decide(report: &Value, baseline: &Result<Targets, String>, threshold: f64) -> Value {
    let refused = |reason: &str| json!({"verdict":"REFUSED","reason":reason});
    let current = match record(report) {
        Ok(v) => v,
        Err(e) => return refused(&e),
    };
    let targets = match baseline {
        Ok(v) => v,
        Err(e) => return refused(e),
    };
    let Some(old) = targets.get(&current.target) else {
        return refused("missing workload baseline");
    };
    if old.cpu != current.cpu
        || old.backend != current.backend
        || old.scope != current.scope
        || old.energy_basis != current.energy_basis
    {
        return refused("incompatible CPU, backend, scope or basis");
    }
    let tier = [&old.source_confidence, &current.source_confidence]
        .into_iter()
        .min_by_key(|v| crate::detect::confidence_rank(v))
        .unwrap();
    let v = stats::regression_verdict(&old.stats(), &current.stats(), threshold, "MEDIUM", tier);
    let label = match v.gate_action.as_str() {
        "refuse" => return refused(&v.reason),
        "advisory" => "ADVISORY",
        "fail" => "REGRESSION",
        "pass" if v.is_inconclusive => "INCONCLUSIVE",
        "pass" => "PASS",
        _ => return refused("unknown verdict"),
    };
    json!({"verdict":label,"reason":v.reason,"delta_pct":v.delta_pct,"baseline_j":old.mean_j,
        "current_j":current.mean_j,"threshold_pct":threshold,"beyond_noise":!v.is_inconclusive})
}

pub fn load_baseline(path: &Path) -> Result<GateBaseline, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("parse {}: {e}", path.display()))
}

pub fn evaluate(
    baseline: &GateBaseline,
    current: &stats::SampleStats,
    threshold_pct: f64,
    min_confidence: &str,
    tier_confidence: &str,
) -> stats::RegressionVerdict {
    let base_stats = stats::SampleStats {
        mean: baseline.mean_j,
        stddev: baseline.stdev_j,
        cov: if baseline.mean_j.abs() > 1e-12 {
            baseline.stdev_j / baseline.mean_j.abs()
        } else {
            0.0
        },
        n: baseline.runs as usize,
        samples: vec![],
        dropped: vec![],
    };
    stats::regression_verdict(
        &base_stats,
        current,
        threshold_pct,
        min_confidence,
        tier_confidence,
    )
}

pub fn check_tier_compatible(
    baseline: &GateBaseline,
    tier: &crate::detect::TierInfo,
) -> Result<(), String> {
    if let Some(base_tier) = &baseline.tier {
        if base_tier != &tier.tier.to_string() {
            return Err(format!(
                "CROSS-TIER COMPARISON REFUSED: baseline tier {base_tier} != this machine's tier {}",
                tier.tier
            ));
        }
    }
    if let Some(base_src) = &baseline.source {
        let counter = base_src.contains("sysfs") || base_src.contains("pcm");
        let this_counter = tier.source.contains("sysfs") || tier.source.contains("pcm");
        if counter != this_counter {
            return Err(format!(
                "CROSS-TIER COMPARISON REFUSED: baseline source '{base_src}' vs this machine's '{}' \
                 (counter vs sampled integration are not interchangeable)",
                tier.source
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct BootEnergy {
    pub uptime_s: f64,
    pub energy_joules: f64,
    pub avg_watts: f64,
    pub source: String,
    pub notes: String,
}

pub fn boot_energy(info: &crate::detect::MachineInfo) -> Result<BootEnergy, String> {
    // Silence unused variable warning on Linux/macOS where `info` isn't used
    #[cfg(not(target_os = "windows"))]
    let _ = info;

    match std::env::consts::OS {
        #[cfg(target_os = "linux")]
        "linux" => boot_energy_linux(),
        #[cfg(target_os = "windows")]
        "windows" => boot_energy_windows(info),
        "macos" => {
            Err("boot-energy is not supported on macOS (no cumulative energy counters)".into())
        }
        _ => Err("boot-energy is not supported on this OS".into()),
    }
}

#[cfg(target_os = "linux")]
fn boot_energy_linux() -> Result<BootEnergy, String> {
    let uptime: f64 = std::fs::read_to_string("/proc/uptime")
        .map_err(|e| format!("read /proc/uptime: {e}"))?
        .split_whitespace()
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or("unparseable /proc/uptime")?;
    let (backend, tier) = crate::detect::best_backend(&crate::detect::machine_info());
    let b = match backend {
        crate::backend::Backend::Counter(b) => b,
        crate::backend::Backend::Sampled(_) => {
            return Err(
                "boot-energy needs a cumulative counter (Tier A); this machine only has a proxy tier"
                    .into(),
            );
        }
    };
    let snap = b.snapshot_uj().map_err(|e| e.to_string())?;
    let total_uj: u64 = snap.values().sum();
    let energy = total_uj as f64 / 1_000_000.0;
    Ok(BootEnergy {
        uptime_s: uptime,
        energy_joules: energy,
        avg_watts: energy / uptime.max(1e-9),
        source: tier.source,
        notes: "cumulative counter snapshot; if the counter wrapped since boot \
                this underestimates — see max_energy_range_uj window"
            .into(),
    })
}

#[cfg(target_os = "windows")]
fn boot_energy_windows(info: &crate::detect::MachineInfo) -> Result<BootEnergy, String> {
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    let uptime_ms = unsafe { GetTickCount64() };
    let uptime = uptime_ms as f64 / 1000.0;
    match crate::backend::windows::probe_pcm() {
        Ok(pcm) => {
            use crate::backend::CounterBackend;
            pcm.activate().map_err(|e| e.to_string())?;
            let snap = pcm.snapshot_uj().map_err(|e| e.to_string())?;
            pcm.deactivate();
            let total_uj: u64 = snap.values().sum();
            let energy = total_uj as f64 / 1_000_000.0;
            Ok(BootEnergy {
                uptime_s: uptime,
                energy_joules: energy,
                avg_watts: energy / uptime.max(1e-9),
                source: "intel-pcm-rapl-msr".into(),
                notes: "PCM cumulative counters since boot; requires the PCM driver".into(),
            })
        }
        Err(_) => Err(format!(
            "boot-energy needs Intel PCM (Tier A); this machine only has the Tier D \
             estimate (TDP {} W) which cannot reconstruct pre-boot energy",
            info.tdp_w.unwrap_or(65.0)
        )),
    }
}

pub fn boot_energy_json(b: &BootEnergy) -> serde_json::Value {
    json!({
        "tool": "8DoTs",
        "schema_version": 3,
        "uptime_seconds": b.uptime_s,
        "energy_joules": b.energy_joules,
        "avg_watts": b.avg_watts,
        "source": b.source,
        "notes": b.notes,
    })
}

#[cfg(test)]
mod evidence_tests {
    use super::*;

    fn report() -> Value {
        json!({"schema_version":2,"target":"task.py","backend":"linux-rapl",
            "scope":["package-0"],"cpu":"test","energy_basis":"net_of_idle_estimate",
            "valid":true,"partial":false,"returncode":0,"source_confidence":"MEDIUM",
            "statistics":{"runs":3,"mean_j":10.0,"stdev_j":0.05}})
    }

    #[test]
    fn reject_failed_or_incomplete_records() {
        for (key, value) in [
            ("partial", json!(true)),
            ("valid", json!(false)),
            ("returncode", json!(1)),
            ("scope", json!([])),
            ("cpu", json!("unknown")),
        ] {
            let mut bad = report();
            bad[key] = value;
            assert!(record(&bad).is_err());
        }
        for (key, value) in [
            ("runs", json!(1)),
            ("stdev_j", Value::Null),
            ("stdev_j", json!(-1)),
            ("mean_j", json!(0)),
        ] {
            let mut bad = report();
            bad["statistics"][key] = value;
            assert!(record(&bad).is_err());
        }
    }

    #[test]
    fn compare_matching_records_only() {
        let mut current = report();
        let baseline = Ok(Targets::from([(
            "task.py".into(),
            record(&current).unwrap(),
        )]));
        assert_eq!(decide(&current, &baseline, 5.)["verdict"], "INCONCLUSIVE");
        current["statistics"]["mean_j"] = json!(12.);
        assert_eq!(decide(&current, &baseline, 5.)["verdict"], "REGRESSION");
        for threshold in [-1., f64::NAN, f64::INFINITY] {
            assert_eq!(decide(&current, &baseline, threshold)["verdict"], "REFUSED");
        }
        current["source_confidence"] = json!("LOW");
        assert_eq!(decide(&current, &baseline, 5.)["verdict"], "ADVISORY");
        current["scope"] = json!(["other"]);
        assert_eq!(decide(&current, &baseline, 5.)["verdict"], "REFUSED");
    }

    #[test]
    fn duplicate_baseline_keys_refused() {
        let row = serde_json::to_string(&record(&report()).unwrap()).unwrap();
        let text =
            format!(r#"{{"schema_version":2,"targets":{{"task.py":{row},"task.py":{row}}}}}"#);
        assert!(serde_json::from_str::<Envelope>(&text).is_err());
    }
}
