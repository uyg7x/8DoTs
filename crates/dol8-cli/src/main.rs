use clap::{Parser, Subcommand};
use dol8_core::{
    backend, compare, deps, detect, doctor, gate, meter, report, runner, stats, watch,
};
use std::path::Path;
use std::time::Duration;

#[derive(Parser)]
#[command(
    name = "dol8",
    version,
    about = "Hardware-level energy profiling suite"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run the matching installed Python agent reporter.
    #[command(disable_help_flag = true)]
    Agent {
        /// Pass these arguments to the Python reporter.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<std::ffi::OsString>,
    },
    /// Measure energy use for one or more targets.
    Run {
        /// Run scripts, executables or test directories.
        #[arg(required = true)]
        scripts: Vec<String>,
        /// Set the number of measured runs per target.
        #[arg(long, default_value_t = 1)]
        runs: u32,
        /// Set the number of warmup runs per target.
        #[arg(long, default_value_t = 1)]
        warmup: u32,
        /// Skip warmup runs.
        #[arg(long)]
        no_warmup: bool,
        /// Write the measurement report to a JSON file.
        #[arg(long)]
        json: Option<String>,
        /// Write per-run energy in joules to a CSV file for one target.
        #[arg(long)]
        csv: Option<String>,
        /// Limit each run to this many seconds.
        #[arg(long, default_value_t = 600.0)]
        timeout: f64,
        /// Estimate cost using this electricity price per kWh.
        #[arg(long)]
        price: Option<f64>,
        /// Set the grid emissions factor in kg of CO2 per kWh.
        #[arg(long)]
        grid_factor: Option<f64>,
        /// Compare measurements against a saved baseline file.
        #[arg(long)]
        gate_baseline: Option<String>,
        /// Set the energy increase threshold for the gate as a percentage.
        #[arg(long, default_value_t = 5.0)]
        threshold: f64,
        /// Fail on a refused comparison or a clear energy regression.
        #[arg(long, requires = "gate_baseline")]
        strict_gate: bool,
        /// Sequential statistics: keep running until CoV <= this percent
        #[arg(long)]
        target_cov: Option<f64>,
        /// Maximum runs when --target-cov is set
        #[arg(long)]
        max_runs: Option<u32>,
        /// Check imports before measuring (enabled by default).
        #[arg(long, overrides_with = "no_check_deps")]
        check_deps: bool,
        /// Skip the import check before measuring.
        #[arg(long)]
        no_check_deps: bool,
    },
    /// Compare energy use between two targets.
    Compare {
        /// Run this target first as the reference.
        first: String,
        /// Compare this target with the first.
        second: String,
        /// Set the number of runs per target.
        #[arg(long, default_value_t = 5)]
        runs: u32,
        /// Limit each run to this many seconds.
        #[arg(long, default_value_t = 600.0)]
        timeout: f64,
        /// Estimate the second target's cost using this price per kWh.
        #[arg(long)]
        price: Option<f64>,
        /// Estimate the second target's emissions using kg of CO2 per kWh.
        #[arg(long)]
        grid_factor: Option<f64>,
        /// Write the comparison to a JSON file.
        #[arg(long, default_value = "compare.json")]
        json: String,
    },
    /// Compare the same Python entry point in two directories.
    CompareFolders {
        /// Use this directory as the reference.
        old_dir: String,
        /// Compare this directory with the reference.
        new_dir: String,
        /// Run this Python file relative to each directory.
        #[arg(long, default_value = "main.py")]
        entry: String,
        /// Set the number of runs per directory.
        #[arg(long, default_value_t = 10)]
        runs: u32,
        /// Limit each run to this many seconds.
        #[arg(long, default_value_t = 60)]
        timeout: u64,
        /// Set the energy increase threshold as a percentage.
        #[arg(long, default_value_t = 5.0)]
        threshold: f64,
        /// Treat results below this confidence level as advisory.
        #[arg(long, default_value = "MEDIUM")]
        min_confidence: String,
        /// Check the measurement tier against this baseline file.
        #[arg(long)]
        baseline_tier_check: Option<String>,
        /// Write the comparison and verdict to a JSON file.
        #[arg(long)]
        json: Option<String>,
        /// Sequential statistics: keep running each side until CoV <= this percent
        #[arg(long)]
        target_cov: Option<f64>,
        /// Maximum runs per side when --target-cov is set
        #[arg(long)]
        max_runs: Option<u32>,
        /// Check imports in both directories before measuring (enabled by default).
        #[arg(long, overrides_with = "no_check_deps")]
        check_deps: bool,
        /// Skip the import check before measuring.
        #[arg(long)]
        no_check_deps: bool,
    },
    /// Sample machine energy use once per second.
    Watch {
        /// Estimate energy for this process ID from its CPU share on Linux.
        #[arg(long)]
        attach: Option<u32>,
        /// Write the samples to a JSON file.
        #[arg(long, default_value = "dol8_session.json")]
        out: String,
        /// Set the monitoring duration in seconds.
        #[arg(long, default_value_t = 60)]
        duration: u64,
    },
    /// Report uptime, cumulative energy and estimated average power.
    BootEnergy {
        /// Write the boot energy report to a JSON file.
        #[arg(long, default_value = "boot.json")]
        json: String,
    },
    /// Check the measurement backend and system sensors.
    Doctor {
        /// Apply the suggested fixes with confirmation.
        #[arg(long)]
        fix: bool,
        /// Skip the confirmation prompt when applying fixes.
        #[arg(long, short = 'y')]
        yes: bool,
        /// Show the commands that would run without changing the system.
        #[arg(long)]
        dry_run: bool,
    },
    /// Manage energy baselines for regression checks.
    Gate {
        #[command(subcommand)]
        gate: GateCommands,
    },
}

#[derive(Subcommand)]
enum GateCommands {
    /// Save a baseline from a measurement report.
    Save {
        /// Read measurements from a JSON report produced by dol8 run.
        result_json: String,
        /// Write the baseline to a JSON file.
        #[arg(long, default_value = "baseline.json")]
        out: String,
    },
}

fn python_bin() -> String {
    std::env::var("PYTHON").unwrap_or_else(|_| {
        if cfg!(windows) {
            "python".into()
        } else {
            "python3".into()
        }
    })
}

fn command_for(script: &str) -> Vec<String> {
    let p = Path::new(script);
    if p.is_dir() {
        vec![python_bin(), "-m".into(), "pytest".into(), script.into()]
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
    strict_gate: bool,
    target_cov: Option<f64>,
    max_runs: Option<u32>,
    no_check_deps: bool,
) -> i32 {
    let info = detect::machine_info();
    let (_backend, tier) = detect::best_backend(&info);
    println!("8DoTs high-resolution estimates");
    tier_banner(&tier);
    let check = !no_check_deps;

    if runs == 0
        || !timeout.is_finite()
        || timeout <= 0.0
        || timeout >= u64::MAX as f64
        || scripts
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != scripts.len()
        || (csv.is_some() && scripts.len() > 1)
    {
        eprintln!("Require positive runs and timeout, distinct targets and one target for CSV");
        return 2;
    }
    if let Some(tc) = target_cov {
        if !(tc > 0.0) || !tc.is_finite() {
            eprintln!("8DoTs error: --target-cov must be a positive percentage");
            return 2;
        }
        if runs.max(1) < 3 {
            eprintln!("8DoTs error: --target-cov requires --runs >= 3 (minimum sample size)");
            return 2;
        }
        if max_runs.map(|m| m < runs.max(1)).unwrap_or(false) {
            eprintln!("8DoTs error: --max-runs must be >= --runs");
            return 2;
        }
    }
    let min_runs = runs.max(1);
    let run_limit = match target_cov {
        Some(_) => max_runs.unwrap_or(min_runs.saturating_mul(5)).max(min_runs),
        None => min_runs,
    };
    let baselines = gate_baseline
        .as_ref()
        .map(|p| gate::load_targets(Path::new(p)));
    let mut reports = vec![];
    let mut blocked = false;
    let mut all_status = 0;
    for script in &scripts {
        if check {
            let rep = deps::preflight(Path::new(script));
            if let Some(note) = &rep.skipped_note {
                println!("[check-deps] {note}");
            }
            if !rep.diagnostics.is_empty() {
                deps::print_diagnostics(&rep.diagnostics);
                eprintln!(
                    "8DoTs: dependency preflight failed - the run would die on a missing module. Nothing was measured, no joules wasted."
                );
                return 2;
            }
            if rep.skipped_note.is_none() {
                println!("[check-deps] all imports resolvable");
            }
        }

        let mut base_meter = meter::Meter::new(rebuild(&info));
        let baseline_m = {
            let measured: Result<backend::Measurement, backend::BackendError> = (|| {
                base_meter.begin()?;
                for _ in 0..50 {
                    base_meter.tick()?;
                    std::thread::sleep(Duration::from_millis(100));
                }
                base_meter.end()
            })();
            match measured {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("8DoTs error: idle baseline failed: {e}");
                    return 2;
                }
            }
        };
        let idle_watts = baseline_m.total_joules / baseline_m.elapsed_s.max(1e-9);
        println!(
            "[idle baseline] {:.3} W over {:.1}s",
            idle_watts, baseline_m.elapsed_s
        );

        let mut failed = false;
        let mut traces = vec![];
        if !no_warmup {
            for _ in 0..warmup.max(0) {
                match runner::run_target(
                    &command_for(script),
                    None,
                    Duration::from_secs_f64(timeout),
                ) {
                    Ok(w) => {
                        if w.status != 0 || w.killed_by_timeout {
                            failed = true;
                            traces.push(serde_json::json!({"warmup":true,"returncode":w.status,"timed_out":w.killed_by_timeout}));
                        }
                        if w.status == 130 {
                            return 130;
                        }
                    }
                    Err(e) => {
                        eprintln!("8DoTs error: warmup failed: {e}");
                        return 2;
                    }
                }
            }
        }

        let mut resolved = true;
        let mut scope: Vec<_> = baseline_m.per_domain_joules.keys().cloned().collect();
        if tier.source == "intel-rapl-sysfs" {
            scope.retain(|key| {
                key.starts_with("package")
                    || (info.cpu_vendor.as_deref() == Some("intel") && key.starts_with("dram@"))
            });
            resolved = scope.iter().any(|key| key.starts_with("package"));
        }
        if target_cov.is_some() {
            println!(
                "[stats] sequential stopping enabled: confidence intervals and CoV verdicts are nominal and not adjusted for optional stopping"
            );
        }
        let mut energies = vec![];
        let mut diagnostics: Vec<deps::Diagnostic> = vec![];
        let mut last_meas = None;
        for run_index in 0..run_limit {
            let cmd = command_for(script);
            let factory = || rebuild(&info);
            let (outcome, meas, stderr_lines) = match meter::measure_target_captured_interval(
                &factory,
                &cmd,
                None,
                Duration::from_secs_f64(timeout),
                Duration::from_millis(20),
            ) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("8DoTs error: {e}");
                    return 2;
                }
            };
            let (net, gross, removed) =
                stats::subtract_baseline(meas.total_joules, meas.elapsed_s, idle_watts);
            println!(
                "[run] status {} | {:.3}s | gross {:.3} J | net {:.3} J",
                outcome.status, meas.elapsed_s, meas.total_joules, net
            );
            let success = outcome.status == 0 && !outcome.killed_by_timeout;
            let same_domains = baseline_m
                .per_domain_joules
                .keys()
                .eq(meas.per_domain_joules.keys());
            traces.push(serde_json::json!({"returncode":outcome.status,"timed_out":outcome.killed_by_timeout,
                "energy_joules_gross":meas.total_joules,"duration_seconds":meas.elapsed_s,
                "energy_joules":net,"baseline_removed_joules":removed,"residual_joules":gross-removed,"domains_match":same_domains}));
            if success {
                resolved &= same_domains && net.is_finite() && net > 1e-12;
                last_meas = Some(meas);
                energies.push(net);
            }
            if outcome.status == 130 {
                return 130;
            }
            if !success {
                failed = true;
                let diags = deps::diagnose_stderr(&stderr_lines.join("\n"));
                if !diags.is_empty() {
                    deps::print_diagnostics(&diags);
                    println!(
                        "[dep-advisor] this failed run wasted {:.3} J producing nothing",
                        gross
                    );
                    diagnostics.extend(diags);
                }
            }
            if let Some(tc) = target_cov {
                let count = run_index + 1;
                if count >= min_runs
                    && stats::cov_target_met(&energies, min_runs as usize, tc / 100.0)
                {
                    println!(
                        "[stats] CoV target {:.2}% met after {} runs",
                        tc,
                        energies.len()
                    );
                    break;
                }
                if count == run_limit {
                    println!(
                        "[stats] reached max-runs {} without meeting CoV target {:.2}%",
                        run_limit, tc
                    );
                }
            }
        }

        if failed {
            all_status = 2;
        }
        let s = stats::compute_stats(&energies);
        let meas = last_meas.unwrap_or_default();
        if energies.is_empty() {
            eprintln!("No successful measurements for {script}");
        } else {
            println!(
                "{}",
                report::terminal(
                    &backend::Measurement {
                        elapsed_s: meas.elapsed_s,
                        total_joules: s.mean,
                        per_domain_joules: meas.per_domain_joules.clone(),
                        average_watts: if meas.elapsed_s > 0.0 {
                            s.mean / meas.elapsed_s
                        } else {
                            0.0
                        },
                        peak_watts: meas.peak_watts,
                    },
                    script,
                    tier.confidence,
                    s.cov * 100.0,
                )
            );
            let kwh = s.mean / 3_600_000.0;
            cost_lines(price, grid_factor, kwh);
        }
        let mut payload = serde_json::json!({
            "tool":"8DoTs", "version":env!("CARGO_PKG_VERSION"),"schema_version":2,
            "cpu":info.cpu_model,"backend":if tier.source=="intel-rapl-sysfs" {"linux-rapl"} else {&tier.source},
            "scope":scope,"energy_basis":"net_of_idle_estimate",
            "source_confidence":if tier.tier=='A' {"MEDIUM"} else {"LOW"},
            "partial":failed,"returncode":if failed {2} else {0},
            "valid":!failed && resolved && !scope.is_empty() && s.n>0,
            "statistics":{
                "mean_j":s.mean,"stdev_j":s.stddev,"runs":s.n,
                "target_cov_pct":target_cov,
                "max_runs":if target_cov.is_some() { Some(run_limit) } else { None },
                "sequential":target_cov.is_some(),
                "ci_nominal":target_cov.is_some(),
                "ci_note":if target_cov.is_some() {
                    Some("95% intervals and CoV-based verdicts are nominal (normal approximation); not adjusted for optional stopping")
                } else {
                    None
                },
            },
            "traces":traces,
            "target": script,
            "samples": s.samples,
            "mean_joules": s.mean,
            "stddev_joules": s.stddev,
            "cov_pct": s.cov * 100.0,
            "runs": s.n,
            "dropped_outliers": s.dropped,
            "idle_watts": idle_watts,
            "target_cov_pct": target_cov,
            "max_runs": if target_cov.is_some() { Some(run_limit) } else { None },
            "sequential": target_cov.is_some(),
            "ci_nominal": target_cov.is_some(),
            "ci_note": if target_cov.is_some() {
                Some("95% intervals and CoV-based verdicts are nominal (normal approximation); not adjusted for optional stopping")
            } else {
                None
            },
            "measurement": tier,
            "diagnostics": diagnostics
                .iter()
                .map(|d| d.to_json(s.mean))
                .collect::<Vec<_>>(),
        });
        if energies.is_empty() {
            payload["statistics"] = serde_json::json!({
                "runs":0,
                "target_cov_pct":target_cov,
                "max_runs":if target_cov.is_some() { Some(run_limit) } else { None },
                "sequential":target_cov.is_some(),
                "ci_nominal":target_cov.is_some(),
                "ci_note":if target_cov.is_some() {
                    Some("95% intervals and CoV-based verdicts are nominal (normal approximation); not adjusted for optional stopping")
                } else {
                    None
                },
            });
            for key in ["mean_joules", "stddev_joules", "cov_pct"] {
                payload[key] = serde_json::Value::Null;
            }
        }
        if let Some(bases) = &baselines {
            let decision = gate::decide(&payload, bases, threshold);
            let label = decision["verdict"].as_str().unwrap_or("REFUSED");
            println!("ENERGY GATE {script}: {label} ({})", decision["reason"]);
            // A clear increase on a low-confidence source stays ADVISORY, but
            // --strict-gate must not let it through.
            blocked |= matches!(label, "REFUSED" | "REGRESSION")
                || (label == "ADVISORY"
                    && decision["beyond_noise"] == true
                    && decision["delta_pct"].as_f64().is_some_and(|d| d > threshold));
            payload["gate"] = decision;
        }
        reports.push(payload);
        if let Some(cp) = &csv {
            let mut out = String::from("run,energy_joules\n");
            for (i, e) in energies.iter().enumerate() {
                out.push_str(&format!("{},{e:.6}\n", i + 1));
            }
            if let Err(e) = std::fs::write(cp, out) {
                eprintln!("8DoTs error: write {cp}: {e}");
                return 2;
            }
            println!("Saved: {cp}");
        }
    }
    if let Some(jp) = json {
        let payload = if reports.len() == 1 {
            reports.remove(0)
        } else {
            serde_json::json!({"schema_version":2,"files":reports,"partial":all_status!=0})
        };
        if let Err(e) = std::fs::write(&jp, serde_json::to_string_pretty(&payload).unwrap()) {
            eprintln!("8DoTs error: write {jp}: {e}");
            return 2;
        }
        println!("Saved: {jp}");
    }
    if all_status != 0 {
        all_status
    } else {
        i32::from(strict_gate && blocked)
    }
}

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
    println!("8DoTs A/B comparison");
    tier_banner(&tier);

    let base_m = match meter::measure_for(rebuild(&info), || {
        std::thread::sleep(Duration::from_secs(5))
    }) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("8DoTs error: idle baseline failed: {e}");
            return 2;
        }
    };
    let idle_watts = base_m.total_joules / base_m.elapsed_s.max(1e-9);

    let measure_side = |target: &String| -> Result<Vec<f64>, String> {
        let mut vals = vec![];
        for _ in 0..runs.max(1) {
            let cmd = command_for(target);
            let factory = || rebuild(&info);
            let (outcome, meas) =
                meter::measure_target(&factory, &cmd, None, Duration::from_secs_f64(timeout))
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
            eprintln!("8DoTs error: {e}");
            return 2;
        }
    };
    println!("[COOLDOWN] 2s...");
    std::thread::sleep(Duration::from_secs(2));
    let b = match measure_side(&second) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("8DoTs error: {e}");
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
        eprintln!("8DoTs error: write {json}: {e}");
        return 2;
    }
    println!("Saved: {json}");

    match verdict.label.as_str() {
        "SIGNIFICANT REGRESSION" => 1,
        "REFUSED (no valid measurement)" => 2,
        _ => 0,
    }
}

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
    target_cov: Option<f64>,
    max_runs: Option<u32>,
    no_check_deps: bool,
) -> i32 {
    let info = detect::machine_info();
    let (_backend, tier) = detect::best_backend(&info);
    if let Some(tc) = target_cov {
        if !(tc > 0.0) || !tc.is_finite() {
            eprintln!("8DoTs error: --target-cov must be a positive percentage");
            return 2;
        }
        if runs.max(1) < 3 {
            eprintln!("8DoTs error: --target-cov requires --runs >= 3 (minimum sample size)");
            return 2;
        }
        if max_runs.map(|m| m < runs.max(1)).unwrap_or(false) {
            eprintln!("8DoTs error: --max-runs must be >= --runs");
            return 2;
        }
    }
    let cov_limit = match target_cov {
        Some(_) => max_runs.unwrap_or(runs.max(1).saturating_mul(5)).max(runs.max(1)),
        None => runs.max(1),
    };
    let cov_fraction = target_cov.map(|pct| pct / 100.0);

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
                "8DoTs: {side} side would die on a missing module - comparison refused, no joules wasted."
            );
            if let Some(jp) = &json {
                let cmp = compare::FolderComparison {
                    old_samples: vec![],
                    new_samples: vec![],
                    tier: tier.tier,
                    invalid: Some((side, d)),
                };
                let v = compare::verdict_json(
                    &cmp,
                    threshold,
                    &min_confidence,
                    tier.confidence,
                    target_cov.is_some(),
                );
                if let Err(e) = std::fs::write(jp, serde_json::to_string_pretty(&v).unwrap()) {
                    eprintln!("8DoTs error: write {jp}: {e}");
                    return 2;
                }
                println!("Saved: {jp}");
            }
            return 2;
        }
    }

    if let Some(base) = &baseline_tier_check {
        match gate::load_baseline(Path::new(base)) {
            Ok(b) => {
                if let Err(reason) = gate::check_tier_compatible(&b, &tier) {
                    eprintln!("{reason}");
                    return 3;
                }
            }
            Err(_) => {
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
        cov_fraction,
        cov_limit,
    ) {
        Ok(cmp) => {
            let v = compare::verdict_json(
                &cmp,
                threshold,
                &min_confidence,
                tier.confidence,
                target_cov.is_some(),
            );
            println!(
                "=== VERDICT ===\n{}",
                serde_json::to_string_pretty(&v["verdict"]).unwrap()
            );
            if let Some(jp) = json {
                if let Err(e) = std::fs::write(&jp, serde_json::to_string_pretty(&v).unwrap()) {
                    eprintln!("8DoTs error: write {jp}: {e}");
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
            eprintln!("8DoTs error: {e}");
            2
        }
    }
}

fn cmd_watch(attach: Option<u32>, out: String, duration: u64) -> i32 {
    let info = detect::machine_info();
    let (_backend, tier) = detect::best_backend(&info);
    println!("8DoTs live machine energy (Ctrl+C to stop)");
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
                eprintln!("8DoTs error: {e}");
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
        eprintln!("8DoTs error: write {out}: {e}");
        return 2;
    }
    println!("Saved: {out}");
    0
}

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
            if let Err(e) = std::fs::write(&json, serde_json::to_string_pretty(&payload).unwrap()) {
                eprintln!("8DoTs error: write {json}: {e}");
                return 2;
            }
            println!("Saved: {json}");
            0
        }
        Err(reason) => {
            eprintln!("8DoTs: {reason}");
            2
        }
    }
}

fn cmd_gate_save(result_json: String, out: String) -> i32 {
    let text = match std::fs::read_to_string(&result_json) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("8DoTs error: read {result_json}: {e}");
            return 2;
        }
    };
    let value: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("8DoTs error: parse {result_json}: {e}");
            return 2;
        }
    };
    match gate::save_baseline(&value, Path::new(&out)) {
        Ok(b) => {
            println!("baseline saved: {b} target(s) -> {out}");
            0
        }
        Err(e) => {
            eprintln!("8DoTs error: {e}");
            2
        }
    }
}

fn main() {
    // Rust ignores SIGPIPE, so printing into a closed pipe (`| head`) panics.
    // Restore the usual Unix behaviour: exit quietly. 13 = SIGPIPE, 0 = SIG_DFL.
    // Windows has no SIGPIPE: catch the print panic. Exit 1, never 0, so a
    // cut-off run cannot look like a passing gate.
    #[cfg(windows)]
    {
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let message = info.payload().downcast_ref::<String>();
            if message.is_some_and(|m| m.starts_with("failed printing to std")) {
                std::process::exit(1);
            }
            default_hook(info);
        }));
    }
    #[cfg(unix)]
    {
        extern "C" {
            fn signal(signum: i32, handler: usize) -> usize;
        }
        unsafe {
            signal(13, 0);
        }
    }
    let cli = Cli::parse();
    let code = match cli.command {
        Commands::Agent { args } => {
            let python = std::env::var_os("DOL8_PYTHON").unwrap_or_else(|| {
                if cfg!(windows) {
                    "python".into()
                } else {
                    "python3".into()
                }
            });
            let bridge="import sys,dol8; from dol8.cli import main; sys.exit(main(['agent']+sys.argv[2:]) if dol8.__version__==sys.argv[1] else 'Install the matching dol8 wheel')";
            match std::process::Command::new(python)
                .args(["-I", "-c", bridge, env!("CARGO_PKG_VERSION")])
                .args(args)
                .status()
            {
                Ok(status) => status.code().unwrap_or(2),
                Err(e) => {
                    eprintln!("Python agent unavailable: {e}");
                    2
                }
            }
        }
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
            strict_gate,
            target_cov,
            max_runs,
            check_deps: _,
            no_check_deps,
        } => cmd_run(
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
            strict_gate,
            target_cov,
            max_runs,
            no_check_deps,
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
            target_cov,
            max_runs,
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
            target_cov,
            max_runs,
            no_check_deps,
        ),
        Commands::Watch {
            attach,
            out,
            duration,
        } => cmd_watch(attach, out, duration),
        Commands::BootEnergy { json } => cmd_boot_energy(json),
        Commands::Doctor { fix, yes, dry_run } => doctor::run(fix, yes, dry_run),
        Commands::Gate { gate } => match gate {
            GateCommands::Save { result_json, out } => cmd_gate_save(result_json, out),
        },
    };
    std::process::exit(code);
}
