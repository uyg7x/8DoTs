//! Tier A on Linux: RAPL via /sys/class/powercap (Intel AND AMD — the kernel
//! driver registers AMD Zen under the same intel-rapl:* names).

use super::{BackendError, Confidence, CounterBackend, delta_uj};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq)]
pub enum Vendor {
    Intel,
    Amd,
    Unknown,
}

pub struct Domain {
    /// Pretty name from the `name` file, e.g. "package-0" or "dram".
    pub pretty: String,
    /// Sysfs directory name, unique per domain, e.g. "intel-rapl:0:2".
    pub key: String,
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

    let mut domains: Vec<Domain> = Vec::new();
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
        let m = fs::read_to_string(Path::new(&d.energy_uj).with_file_name("max_energy_range_uj"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        max_range_uj.insert(d.key.clone(), m);
    }

    // Readability probe: file exists != readable (the v0.1 bug from
    // capabilities.py's docstring). One real read must succeed.
    let backend = RaplSysfsBackend {
        domains,
        max_range_uj,
        vendor: detect_vendor(),
    };
    backend.snapshot_uj().map_err(|_| {
        BackendError::Unavailable(
            "RAPL counters exist but are not readable. Fix permissions: \
             sudo chmod -R a+r /sys/class/powercap/  or install 99-dol8.rules"
                .into(),
        )
    })?;
    Ok(backend)
}

fn add_domain(domains: &mut Vec<Domain>, dir: &Path, key: String) {
    let pretty = fs::read_to_string(dir.join("name"))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| key.clone());
    domains.push(Domain {
        pretty,
        key,
        energy_uj: dir.join("energy_uj"),
    });
}

fn detect_vendor() -> Vendor {
    let Ok(cpuinfo) = fs::read_to_string("/proc/cpuinfo") else {
        return Vendor::Unknown;
    };
    let lower = cpuinfo.to_lowercase();
    if lower.contains("amd") {
        Vendor::Amd
    } else if lower.contains("intel") {
        Vendor::Intel
    } else {
        Vendor::Unknown
    }
}

impl CounterBackend for RaplSysfsBackend {
    fn name(&self) -> &'static str {
        "rapl-sysfs"
    }
    fn confidence(&self) -> Confidence {
        Confidence::Exact
    }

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
            if !d.pretty.starts_with("package") {
                continue;
            }
            let k = format!("{}@{}", d.pretty, d.key);
            total_uj += delta_uj(
                *start
                    .get(&k)
                    .ok_or_else(|| BackendError::Parse(format!("missing start for {k}")))?,
                *end
                    .get(&k)
                    .ok_or_else(|| BackendError::Parse(format!("missing end for {k}")))?,
                self.max_range_uj.get(&d.key).copied().unwrap_or(0),
            )?;
        }
        if self.vendor == Vendor::Intel {
            for d in &self.domains {
                if d.pretty != "dram" {
                    continue;
                }
                let k = format!("{}@{}", d.pretty, d.key);
                if let (Some(s), Some(e)) = (start.get(&k), end.get(&k)) {
                    total_uj += delta_uj(
                        *s,
                        *e,
                        self.max_range_uj.get(&d.key).copied().unwrap_or(0),
                    )?;
                }
            }
        }
        Ok(total_uj as f64 / 1_000_000.0)
    }
}
