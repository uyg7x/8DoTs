//! `dol8 doctor` — environment readiness, same check names as v0.4.

use crate::detect;
use crate::thermal;

pub fn run() -> i32 {
    let info = detect::machine_info();
    let (_, tier) = detect::best_backend(&info);
    let mut checks: Vec<(&str, &str, String)> = Vec::new();

    let ok = tier.confidence != "LOW_PROXY";
    checks.push((
        "energy backend",
        if ok { "PASS" } else { "FAIL" },
        format!("{} ({})", tier.name, tier.source),
    ));
    checks.push((
        "VM detection",
        if info.is_vm { "WARN" } else { "PASS" },
        if info.is_vm {
            "hypervisor detected; expect proxy tiers".into()
        } else {
            "bare metal".into()
        },
    ));
    let temp = thermal::cpu_temp_c();
    checks.push((
        "thermal sensor",
        if temp.is_some() { "PASS" } else { "SKIP" },
        match temp {
            Some(t) => format!("{t:.1} C"),
            None => "no driverless temperature source on this OS".into(),
        },
    ));
    let batt = thermal::battery();
    checks.push((
        "battery",
        if batt.is_some() { "PASS" } else { "SKIP" },
        match batt {
            Some(b) => format!("{:.0}% {}", b.percent, if b.plugged { "plugged" } else { "on battery" }),
            None => "no battery or unreadable".into(),
        },
    ));
    checks.push(("timing source", "PASS", "Instant is monotonic".into()));

    let mut fails = 0;
    println!("DoL8 environment diagnostics");
    for (name, status, detail) in &checks {
        if *status == "FAIL" {
            fails += 1;
        }
        println!("[{status}] {name}: {detail}");
    }
    println!(
        "{}",
        if fails == 0 {
            "ENVIRONMENT: READY".to_string()
        } else {
            format!("ENVIRONMENT: {fails} ISSUES FOUND")
        }
    );
    if fails == 0 {
        0
    } else {
        1
    }
}
