//! dol8 v0.5 — cross-platform energy profiler CLI.
//! Exit codes preserved from v0.4: 0 pass / 1 regression / 2 error /
//! 3 cross-tier comparison refused.

use clap::{Parser, Subcommand};
use dol8_core::{
    backend, compare, deps, detect, doctor, gate, meter, report, runner, stats, watch,
};
use std::path::Path;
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
        #[arg(required = true)]
        scripts: Vec<String>,
        #[arg(long, default_value_t = 1)]
        runs: u32,
        #[arg(long, default_value_t = 1)]
        warmup: u32,
        #[arg(long)]
        no_warmup: bool,
        #[arg(long)]
        json: Option<String>,
        #[arg(long)]
        csv: Option<String>,
        #[arg(long, default_value_t = 600.0)]
        timeout: f64,
        #[arg(long)]
        price: Option<f64>,
        #[arg(long)]
        grid_factor: Option<f64>,
        #[arg(long)]
        gate_baseline: Option<String>,
        #[arg(long, default_value_t = 15.0)]
        threshold: f64,
        /// Dependency preflight (default on): scan imports, refuse a doomed run
        #[arg(long, overrides_with = "no_check_deps")]
        check_deps: bool,
        /// Disable the dependency preflight
        #[arg(long)]
        no_check_deps: bool,
    },
    /// Compare two targets with the statistical verdict layer
    Compare {
        first: String,
        second: String,
        #[arg(long, default_value_t = 5)]
        runs: u32,
        #[arg(long, default_value_t = 600.0)]
        timeout: f64,
        #[arg(long)]
        price: Option<f64>,
        #[arg(long)]
        grid_factor: Option<f64>,
        #[arg(long, default_value = "compare.json")]
        json: String,
    },
    /// A/B test two project folders (replaces CompareFolder/compareJ.py)
    CompareFolders {
        old_dir: String,
        new_dir: String,
        #[arg(long, default_value = "main.py")]
        entry: String,
        #[arg(long, default_value_t = 10)]
        runs: u32,
        #[arg(long, default_value_t = 60)]
        timeout: u64,
        #[arg(long, default_value_t = 5.0)]
        threshold: f64,
        #[arg(long, default_value = "MEDIUM")]
        min_confidence: String,
        #[arg(long)]
        baseline_tier_check: Option<String>,
        #[arg(long)]
        json: Option<String>,
        /// Dependency preflight (default on): scan imports, refuse a doomed run
        #[arg(long, overrides_with = "no_check_deps")]
        check_deps: bool,
        /// Disable the dependency preflight
        #[arg(long)]
        no_check_deps: bool,
    },
    /// Observe machine energy live
    Watch {
        #[arg(long)]
        attach: Option<u32>,
        #[arg(long, default_value = "dol8_session.json")]
        out: String,
        #[arg(long, default_value_t = 60)]
        duration: u64,
    },
    /// Estimate energy since boot (refuses honestly where impossible)
    BootEnergy {
        #[arg(long, default_value = "boot.json")]
        json: String,
    },
    /// Check measurement environment readiness
    Doctor,
    /// Manage an energy baseline
    Gate {
        #[command(subcommand)]
        gate: GateCommands,
    },
}

#[derive(Subcommand)]
enum GateCommands {
    /// Save a result JSON as a gate baseline
    Save {
        result_json: String,
        #[arg(long, default_value = "baseline.json")]
        out: String,
    },
}

fn python_bin() -> String {
    std::env::var("PYTHON").unwrap_or_else(|_| {
        if cfg!(windows) { "python".into() } else { "python3".into() }
    })
}

fn command_for(script: &str) -> Vec<String> {
    let p = Path::new(script);
    if p.is_dir() {
        vec![
            python_bin(),
            "-m".into(),
            "pytest".into(),
            script.into(),
        ]
    } else if p.extension().map(|e| e == "py").unwrap_or(false) {
        vec![python_bin(), script.into()]
    } else if p
        .extension()
        .map(|e| matches!(e.to_str(), Some("js") | Some("mjs") | Some("cjs")))
        .unwrap_or(false)
    {
        vec!["node".into(), script.into()]
    } else {
        vec![script.into()]
    }
}

/// Fresh backend per meter (sampled backends own threads + state; reusing
/// them across runs double-counts joules).
fn rebuild(info: &detect::MachineInfo) -> backend::Backend {
    detect::best_backend(info).0
}

fn tier_banner(tier: &detect::TierInfo) {
    println!(
        "[tier {} via {} | confidence {} | {}]",
        tier.tier, tier.name, tier.confidence, tier.source
    );
    if tier.confidence != "EXACT" {
        println!("[note] {}", tier.notes);
    }
}

fn cost_lines(price: Option<f64>, grid_factor: Option<f64>, kwh: f64) {
    if let Some(p) = price {
        println!("cost @ {p:.4}/kWh: {:.6}", kwh * p);
    }
    if let Some(g) = grid_factor {
        println!("CO2 @ {g:.3} kg/kWh: {:.6} kg", kwh * g);
    }
}

// ------------------------------------------------------------------- run

fn cmd_run(
    scripts: Vec<String>,
    runs: u32,
    warmup: u32,
    no_warmup: bool,
    json: Option<String>,
    csv: Option<String>,
    timeout: f64,
    price: Option<f64>,
    grid_factor: Option<f64>,
    gate_baseline: Option<String>,
    threshold: f64,
    no_check_deps: bool,
) -> i32 {
    let info = detect::machine_info();
    let (_backend, tier) = detect::best_backend(&info);
    println!("DoL8 high-resolution estimates");
    tier_banner(&tier);
    let check = !no_check_deps;

    let mut all_status = 0;
    for script in &scripts {
        // 0) dependency preflight (default on): a doomed run wastes joules.
        if check {
            let rep = deps::preflight(Path::new(script));
            if let Some(note) = &rep.skipped_note {
                println!("[check-deps] {note}");
            }
            if !rep.diagnostics.is_empty() {
                deps::print_diagnostics(&rep.diagnostics);
                eprintln!(
                    "DoL8: dependency preflight failed - the run would die on a missing module. Nothing was measured, no joules wasted."
                );
                return 2;
            }
            if rep.skipped_note.is_none() {
                println!("[check-deps] all imports resolvable");
            }
        }

        // 1) 5 s idle baseline (a RATE, subtracted later — same as v0.4).
        //    Ticked so sampled backends (NT estimate, powermetrics) integrate
        //    during the sleep; the tick is a no-op for counter backends, so
        //    Linux RAPL numbers are unchanged.
        let mut base_meter = meter::Meter::new(rebuild(&info));
        let baseline_m = {
            let measured: Result<backend::Measurement, backend::BackendError> = (|| {
                base_meter.begin()?;
                for _ in 0..50 {
                    // 50 * 100ms = 5s
                    let _ = base_meter.tick();
                    std::thread::sleep(Duration::from_millis(100));
                }
                base_meter.end()
            })();
            match measured {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("DoL8 error: idle baseline failed: {e}");
                    return 2;
                }
            }
        };
        let idle_watts = baseline_m.total_joules / baseline_m.elapsed_s.max(1e-9);
        println!(
            "[idle baseline] {:.3} W over {:.1}s",
            idle_watts, baseline_m.elapsed_s
        );

        // 2) warmup (absorbs CPU boost transients)
        if !no_warmup {
            for _ in 0..warmup.max(0) {
                match runner::run_target(
                    &command_for(script),
                    None,
                    Duration::from_secs_f64(timeout),
                ) {
                    Ok(w) => {
                        if w.status == 130 {
                            return 130;
                        }
                    }
                    Err(e) => {
                        eprintln!("DoL8 error: warmup failed: {e}");
                        return 2;
                    }
                }
            }
        }

        // 3) measured runs
        let mut energies = vec![];
        let mut diagnostics: Vec<deps::Diagnostic> = vec![];
        let mut last_meas = None;
        for _ in 0..runs.max(1) {
            let cmd = command_for(script);
            let factory = || rebuild(&info);
            let (outcome, meas, stderr_lines) = match meter::measure_target_captured_interval(
                &factory,
                &cmd,
                None,
                Duration::from_secs_f64(timeout),
                Duration::from_millis(20), // fast ticks resolve short scripts
            ) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("DoL8 error: {e}");
                    return 2;
                }
            };
            let (net, _gross, _removed) =
                stats::subtract_baseline(meas.total_joules, meas.elapsed_s, idle_watts);
            println!(
                "[run] status {} | {:.3}s | gross {:.3} J | net {:.3} J",
                outcome.status, meas.elapsed_s, meas.total_joules, net
            );
            last_meas = Some(meas);
            energies.push(net);
            if outcome.status == 130 {
                return 130;
            }
            if outcome.status != 0 {
                all_status = 2;
                // Dependency Error Advisor: name the missing module and the
                // joules the failed run wasted producing nothing.
                let diags = deps::diagnose_stderr(&stderr_lines.join("\n"));
                if !diags.is_empty() {
                    deps::print_diagnostics(&diags);
                    println!(
                        "[dep-advisor] this failed run wasted {:.3} J producing nothing",
                        last_meas.as_ref().map(|m| m.total_joules).unwrap_or(0.0)
                    );
                    diagnostics.extend(diags);
                }
            }
        }

        let s = stats::compute_stats(&energies);
        let meas = last_meas.unwrap_or_default();
        println!(
            "{}",
            report::terminal(
                &backend::Measurement {
                    elapsed_s: meas.elapsed_s,
                    total_joules: s.mean,
                    per_domain_joules: meas.per_domain_joules.clone(),
                    average_watts: if meas.elapsed_s > 0.0 { s.mean / meas.elapsed_s } else { 0.0 },
                    peak_watts: meas.peak_watts,
                },
                script,
                tier.confidence,
                s.cov * 100.0,
            )
        );
        let kwh = s.mean / 3_600_000.0;
        cost_lines(price, grid_factor, kwh);

        // JSON result
        let payload = serde_json::json!({
            "tool": "8DoTs",
            "schema_version": 3,
            "target": script,
            "samples": s.samples,
            "mean_joules": s.mean,
            "stddev_joules": s.stddev,
            "cov_pct": s.cov * 100.0,
            "runs": s.n,
            "dropped_outliers": s.dropped,
            "idle_watts": idle_watts,
            "measurement": tier,
            "diagnostics": diagnostics
                .iter()
                .map(|d| d.to_json(s.mean))
                .collect::<Vec<_>>(),
        });
        if let Some(jp) = &json {
            if let Err(e) = std::fs::write(jp, serde_json::to_string_pretty(&payload).unwrap()) {
                eprintln!("DoL8 error: write {jp}: {e}");
                return 2;
            }
            println!("Saved: {jp}");
        }
        if let Some(cp) = &csv {
            let mut out = String::from("run,energy_joules\n");
            for (i, e) in energies.iter().enumerate() {
                out.push_str(&format!("{},{e:.6}\n", i + 1));
            }
            if let Err(e) = std::fs::write(cp, out) {
                eprintln!("DoL8 error: write {cp}: {e}");
                return 2;
            }
            println!("Saved: {cp}");
        }

        // Gate evaluation
        if let Some(bp) = &gate_baseline {
            match gate::load_baseline(Path::new(bp)) {
                Ok(base) => {
                    if let Err(reason) = gate::check_tier_compatible(&base, &tier) {
                        eprintln!("{reason}");
                        return 3;
                    }
                    let v = gate::evaluate(&base, &s, threshold, "MEDIUM", tier.confidence);
                    println!("[gate] {}: {}", v.gate_action, v.reason);
                    match v.gate_action.as_str() {
                        "fail" => return 1,
                        "refuse" => return 2,
                        _ => {}
                    }
                }
                Err(e) => {
                    eprintln!("DoL8 error: {e}");
                    return 2;
                }
            }
        }
    }
    all_status
}

// --------------------------------------------------------------- compare

fn cmd_compare(
    first: String,
    second: String,
    runs: u32,
    timeout: f64,
    price: Option<f64>,
    grid_factor: Option<f64>,
    json: String,
) -> i32 {
    let info = detect::machine_info();
    let (_backend, tier) = detect::best_backend(&info);
    println!("DoL8 A/B comparison");
    tier_banner(&tier);

    let base_m = match meter::measure_for(rebuild(&info), || {
        std::thread::sleep(Duration::from_secs(5))
    }) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("DoL8 error: idle baseline failed: {e}");
            return 2;
        }
    };
    let idle_watts = base_m.total_joules / base_m.elapsed_s.max(1e-9);

    let measure_side = |target: &String| -> Result<Vec<f64>, String> {
        let mut vals = vec![];
        for _ in 0..runs.max(1) {
            let cmd = command_for(target);
            let factory = || rebuild(&info);
            let (outcome, meas) = meter::measure_target(
                &factory,
                &cmd,
                None,
                Duration::from_secs_f64(timeout),
            )
            .map_err(|e| e.to_string())?;
            if outcome.status != 0 {
                return Err(format!("target {target} exited {}", outcome.status));
            }
            let (net, _g, _r) =
                stats::subtract_baseline(meas.total_joules, meas.elapsed_s, idle_watts);
            vals.push(net);
        }
        Ok(vals)
    };

    let a = match measure_side(&first) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("DoL8 error: {e}");
            return 2;
        }
    };
    println!("[COOLDOWN] 2s...");
    std::thread::sleep(Duration::from_secs(2));
    let b = match measure_side(&second) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("DoL8 error: {e}");
            return 2;
        }
    };

    let sa = stats::compute_stats(&a);
    let sb = stats::compute_stats(&b);
    let verdict = stats::ab_compare(&sa, &sb, 15.0, "MEDIUM", tier.confidence);
    println!(
        "delta: {:+.4} J ({:+.2}%) -> {}",
        verdict.delta_j, verdict.delta_pct, verdict.label
    );
    let kwh = sb.mean / 3_600_000.0;
    cost_lines(price, grid_factor, kwh);

    let payload = serde_json::json!({
        "tool": "8DoTs",
        "schema_version": 3,
        "first": { "target": first, "mean_joules": sa.mean, "stddev_joules": sa.stddev, "samples": sa.samples },
        "second": { "target": second, "mean_joules": sb.mean, "stddev_joules": sb.stddev, "samples": sb.samples },
        "measurement": tier,
    });
    if let Err(e) = std::fs::write(&json, serde_json::to_string_pretty(&payload).unwrap()) {
        eprintln!("DoL8 error: write {json}: {e}");
        return 2;
    }
    println!("Saved: {json}");

    match verdict.label.as_str() {
        "SIGNIFICANT REGRESSION" => 1,
        "REFUSED (no valid measurement)" => 2,
        _ => 0,
    }
}

// -------------------------------------------------------- compare-folders

#[allow(clippy::too_many_arguments)]
fn cmd_compare_folders(
    old_dir: String,
    new_dir: String,
    entry: String,
    runs: u32,
    timeout: u64,
    threshold: f64,
    min_confidence: String,
    baseline_tier_check: Option<String>,
    json: Option<String>,
    no_check_deps: bool,
) -> i32 {
    let info = detect::machine_info();
    let (_backend, tier) = detect::best_backend(&info);

    // Dependency preflight (default on): a side that would die on a missing
    // module is a definite answer, not an energy inconclusive.
    if !no_check_deps {
        let mut invalid: Option<(&'static str, deps::Diagnostic)> = None;
        for (side, dir) in [("old", &old_dir), ("new", &new_dir)] {
            let rep = deps::preflight(&Path::new(dir).join(&entry));
            if let Some(note) = &rep.skipped_note {
                println!("[check-deps] {side}: {note}");
            }
            if !rep.diagnostics.is_empty() {
                println!("[check-deps] {side} side:");
                deps::print_diagnostics(&rep.diagnostics);
                invalid = Some((side, rep.diagnostics[0].clone()));
                break;
            }
        }
        if let Some((side, d)) = invalid {
            eprintln!(
                "DoL8: {side} side would die on a missing module - comparison refused, no joules wasted."
            );
            if let Some(jp) = &json {
                let cmp = compare::FolderComparison {
                    old_samples: vec![],
                    new_samples: vec![],
                    tier: tier.tier,
                    invalid: Some((side, d)),
                };
                let v = compare::verdict_json(&cmp, threshold, &min_confidence, tier.confidence);
                if let Err(e) = std::fs::write(jp, serde_json::to_string_pretty(&v).unwrap()) {
                    eprintln!("DoL8 error: write {jp}: {e}");
                    return 2;
                }
                println!("Saved: {jp}");
            }
            return 2;
        }
    }

    // Cross-tier baseline check: refuse exit 3, same as compareJ.py
    if let Some(base) = &baseline_tier_check {
        match gate::load_baseline(Path::new(base)) {
            Ok(b) => {
                if let Err(reason) = gate::check_tier_compatible(&b, &tier) {
                    eprintln!("{reason}");
                    return 3;
                }
            }
            Err(_) => {
                // Fall back to the raw tier-string check for foreign baselines.
                let data = std::fs::read_to_string(base).unwrap_or_default();
                let tier_a = format!("\"tier\": \"{}\"", tier.tier);
                let tier_b = format!("\"tier\":\"{}\"", tier.tier);
                if !data.contains(&tier_a) && !data.contains(&tier_b) {
                    eprintln!(
                        "CROSS-TIER COMPARISON REFUSED: baseline tier != this machine's tier ({})",
                        tier.tier
                    );
                    return 3;
                }
            }
        }
    }

    match compare::compare_folders(
        &old_dir,
        &new_dir,
        &entry,
        runs,
        &info,
        tier.tier,
        Duration::from_secs(timeout),
    ) {
        Ok(cmp) => {
            let v = compare::verdict_json(&cmp, threshold, &min_confidence, tier.confidence);
            println!(
                "=== VERDICT ===\n{}",
                serde_json::to_string_pretty(&v["verdict"]).unwrap()
            );
            if let Some(jp) = json {
                if let Err(e) = std::fs::write(&jp, serde_json::to_string_pretty(&v).unwrap()) {
                    eprintln!("DoL8 error: write {jp}: {e}");
                    return 2;
                }
                println!("Saved: {jp}");
            }
            match v["verdict"]["gate_action"].as_str().unwrap_or("pass") {
                "fail" => 1,
                "refuse" => 2,
                _ => 0,
            }
        }
        Err(e) => {
            eprintln!("DoL8 error: {e}");
            2
        }
    }
}

// ----------------------------------------------------------------- watch

fn cmd_watch(attach: Option<u32>, out: String, duration: u64) -> i32 {
    let info = detect::machine_info();
    let (_backend, tier) = detect::best_backend(&info);
    println!("DoL8 live machine energy (Ctrl+C to stop)");
    tier_banner(&tier);
    if attach.is_some() && std::env::consts::OS != "linux" {
        println!("[note] --attach CPU-share proration is Linux-only in v0.5; machine energy only");
    }

    let mut samples_json = vec![];
    let deadline = std::time::Instant::now() + Duration::from_secs(duration.max(1));
    while std::time::Instant::now() < deadline {
        let factory = || rebuild(&info);
        match watch::sample_once(&factory, Duration::from_secs(1), attach) {
            Ok(s) => {
                println!("{}", watch::format_sample(&s));
                samples_json.push(serde_json::json!({
                    "machine_watts": s.machine_watts,
                    "machine_joules": s.machine_joules,
                    "app_share": s.app_share,
                    "app_joules_estimated": s.app_joules_estimated,
                    "temp_c": s.temp_c,
                }));
            }
            Err(e) => {
                eprintln!("DoL8 error: {e}");
                return 2;
            }
        }
    }
    let payload = serde_json::json!({
        "tool": "8DoTs",
        "schema_version": 3,
        "measurement": tier,
        "samples": samples_json,
    });
    if let Err(e) = std::fs::write(&out, serde_json::to_string_pretty(&payload).unwrap()) {
        eprintln!("DoL8 error: write {out}: {e}");
        return 2;
    }
    println!("Saved: {out}");
    0
}

// ------------------------------------------------------------ boot-energy

fn cmd_boot_energy(json: String) -> i32 {
    let info = detect::machine_info();
    match gate::boot_energy(&info) {
        Ok(b) => {
            println!(
                "uptime: {:.0}s | energy: {:.3} J | avg: {:.3} W | source: {}",
                b.uptime_s, b.energy_joules, b.avg_watts, b.source
            );
            println!("[note] {}", b.notes);
            let payload = gate::boot_energy_json(&b);
            if let Err(e) = std::fs::write(&json, serde_json::to_string_pretty(&payload).unwrap())
            {
                eprintln!("DoL8 error: write {json}: {e}");
                return 2;
            }
            println!("Saved: {json}");
            0
        }
        Err(reason) => {
            eprintln!("DoL8: {reason}");
            2
        }
    }
}

// ------------------------------------------------------------------ gate

fn cmd_gate_save(result_json: String, out: String) -> i32 {
    let text = match std::fs::read_to_string(&result_json) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("DoL8 error: read {result_json}: {e}");
            return 2;
        }
    };
    let value: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("DoL8 error: parse {result_json}: {e}");
            return 2;
        }
    };
    match gate::save_baseline(&value, Path::new(&out)) {
        Ok(b) => {
            println!(
                "baseline saved: mean {:.4} J, stdev {:.4} J, {} runs -> {out}",
                b.mean_j, b.stdev_j, b.runs
            );
            0
        }
        Err(e) => {
            eprintln!("DoL8 error: {e}");
            2
        }
    }
}

// ------------------------------------------------------------------ main

fn main() {
    let cli = Cli::parse();
    let code = match cli.command {
        Commands::Run {
            scripts,
            runs,
            warmup,
            no_warmup,
            json,
            csv,
            timeout,
            price,
            grid_factor,
            gate_baseline,
            threshold,
            check_deps: _,
            no_check_deps,
        } => cmd_run(
            scripts, runs, warmup, no_warmup, json, csv, timeout, price, grid_factor,
            gate_baseline, threshold, no_check_deps,
        ),
        Commands::Compare {
            first,
            second,
            runs,
            timeout,
            price,
            grid_factor,
            json,
        } => cmd_compare(first, second, runs, timeout, price, grid_factor, json),
        Commands::CompareFolders {
            old_dir,
            new_dir,
            entry,
            runs,
            timeout,
            threshold,
            min_confidence,
            baseline_tier_check,
            json,
            check_deps: _,
            no_check_deps,
        } => cmd_compare_folders(
            old_dir,
            new_dir,
            entry,
            runs,
            timeout,
            threshold,
            min_confidence,
            baseline_tier_check,
            json,
            no_check_deps,
        ),
        Commands::Watch { attach, out, duration } => cmd_watch(attach, out, duration),
        Commands::BootEnergy { json } => cmd_boot_energy(json),
        Commands::Doctor => doctor::run(),
        Commands::Gate { gate } => match gate {
            GateCommands::Save { result_json, out } => cmd_gate_save(result_json, out),
        },
    };
    std::process::exit(code);
}
