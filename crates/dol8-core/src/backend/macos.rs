
use super::{BackendError, Confidence, SampledBackend};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

#[derive(Default)]
struct PmState {
    pending: BTreeMap<String, f64>,
    last: Option<(std::time::Instant, BTreeMap<String, f64>)>,
    last_temp_c: Option<f32>,
    prefer_combined: bool,
    saw_samples: bool,
}

pub struct PowermetricsBackend {
    child: Option<Child>,
    reader: Option<JoinHandle<()>>,
    state: Arc<Mutex<PmState>>,
}

fn command_exists(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn sudo_ok() -> bool {
    Command::new("sudo")
        .args(["-n", "true"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn samplers_for_arch() -> &'static str {
    if std::env::consts::ARCH == "aarch64" {
        "cpu_power,gpu_power"
    } else {
        "smc,cpu_power,gpu_power"
    }
}

pub fn probe() -> Result<PowermetricsBackend, BackendError> {
    if std::env::consts::OS != "macos" {
        return Err(BackendError::Unavailable(
            "powermetrics exists only on macOS".into(),
        ));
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
    Ok(PowermetricsBackend {
        child: None,
        reader: None,
        state: Arc::new(Mutex::new(PmState::default())),
    })
}

fn absorb_line(line: &str, state: &mut PmState) {
    let trimmed = line.trim_end();
    if trimmed.is_empty() {
        flush_block(state);
        return;
    }
    // A new sample header also finalizes the previous block: the last block
    // before the sampler dies has no trailing blank line to flush it.
    if trimmed.starts_with("*** Sampled system activity") {
        flush_block(state);
        return;
    }
    if let Some(rest) = trimmed.strip_prefix("CPU die temperature:") {
        state.last_temp_c = rest.trim().trim_end_matches('C').trim().parse::<f32>().ok();
        return;
    }
    let (domain, mw): (String, f64) = if let Some(rest) =
        trimmed.strip_prefix("Combined Power (CPU + GPU + ANE):")
    {
        state.prefer_combined = true;
        ("package".into(), parse_mw(rest))
    } else if trimmed.starts_with("CPU package power:") {
        if state.prefer_combined {
            return;
        }
        ("package".into(), parse_w_or_mw(trimmed.rsplit(':').next().unwrap_or("0")))
    } else if trimmed.starts_with("Package Power:")
        || trimmed.starts_with("Intel energy model derived package power")
    {
        if state.prefer_combined {
            return;
        }
        ("package".into(), parse_w_or_mw(trimmed.rsplit(':').next().unwrap_or("0")))
    } else if trimmed.starts_with("CPU Power:") {
        if state.prefer_combined {
            return;
        }
        ("package".into(), parse_mw(trimmed.rsplit(':').next().unwrap_or("0")))
    } else if trimmed.starts_with("GPU Power:") {
        if state.prefer_combined {
            return;
        }
        ("gpu".into(), parse_mw(trimmed.rsplit(':').next().unwrap_or("0")))
    } else if trimmed.starts_with("ANE Power:") {
        if state.prefer_combined {
            return;
        }
        ("ane".into(), parse_mw(trimmed.rsplit(':').next().unwrap_or("0")))
    } else if trimmed.starts_with("DRAM Power:") {
        if state.prefer_combined {
            return;
        }
        ("dram".into(), parse_mw(trimmed.rsplit(':').next().unwrap_or("0")))
    } else {
        return;
    };
    if mw.is_nan() || mw < 0.0 {
        return;
    }
    state.pending.insert(domain, mw);
}

fn flush_block(state: &mut PmState) {
    if state.pending.is_empty() {
        return;
    }
    if state.prefer_combined {
        // "Combined Power (CPU + GPU + ANE)" already includes the component
        // lines, which powermetrics prints BEFORE the combined line (and GPU
        // twice). Keep only the combined total (plus DRAM, which the combined
        // line does not cover) so the meter's per-domain sum cannot double-count.
        let keep: Vec<(String, f64)> = state
            .pending
            .iter()
            .filter(|(k, _)| k.as_str() == "package" || k.as_str() == "dram")
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        state.pending.clear();
        for (k, v) in keep {
            state.pending.insert(k, v);
        }
    }
    let now = std::time::Instant::now();
    state.saw_samples = true;
    state.last = Some((now, std::mem::take(&mut state.pending)));
}

fn parse_mw(s: &str) -> f64 {
    let s = s.trim();
    if let Some(v) = s.strip_suffix("mW") {
        v.trim().parse().unwrap_or(f64::NAN)
    } else if let Some(v) = s.strip_suffix('W') {
        v.trim().parse::<f64>().map(|w| w * 1000.0).unwrap_or(f64::NAN)
    } else {
        s.parse().unwrap_or(f64::NAN)
    }
}

fn parse_w_or_mw(s: &str) -> f64 {
    parse_mw(s)
}

fn wait_up_to(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let start = std::time::Instant::now();
    while !done() {
        if start.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

impl SampledBackend for PowermetricsBackend {
    fn name(&self) -> &'static str {
        "powermetrics"
    }
    fn confidence(&self) -> Confidence {
        Confidence::Exact
    }

    fn start_sampling(&mut self) -> Result<(), BackendError> {
        let mut command = Command::new("sudo");
        // Its own process group: sudo does not forward signals that come from
        // the command's process group, and we need it to stop powermetrics.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command
            .args([
                "-n",
                "powermetrics",
                // Line-buffer stdout over the pipe (CRITICAL): without -b,
                // powermetrics block-buffers ~4 KB and emits nothing for the
                // whole measurement window on short runs.
                "-b",
                "1",
                "--samplers",
                samplers_for_arch(),
                "-i",
                "100",
                "--format",
                "text",
            ])
            // No terminal input: it now runs outside the foreground group.
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdout: ChildStdout = child
            .stdout
            .take()
            .ok_or_else(|| BackendError::Unavailable("powermetrics stdout".into()))?;
        let state = self.state.clone();
        let handle = std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) => {
                        if let Ok(mut s) = state.lock() {
                            absorb_line(&line, &mut s);
                        }
                    }
                    Err(_) => break,
                }
            }
            // The child is gone: finalize the last in-flight sample block so
            // the final partial sample is not discarded.
            if let Ok(mut s) = state.lock() {
                flush_block(&mut s);
            }
        });
        self.child = Some(child);
        self.reader = Some(handle);
        Ok(())
    }

    fn current_power_mw(&self) -> Result<BTreeMap<String, f64>, BackendError> {
        let s = self
            .state
            .lock()
            .map_err(|_| BackendError::Parse("pm state poisoned".into()))?;
        if let Some((_, p)) = &s.last {
            return Ok(p.clone());
        }
        Ok(s.pending.clone())
    }

    fn stop_sampling(&mut self) -> Result<(), BackendError> {
        // Grace period: powermetrics may still have an in-flight sample block
        // in flight; give the reader time to drain it before killing the child.
        let already_exited = self
            .child
            .as_mut()
            .and_then(|c| c.try_wait().ok())
            .flatten()
            .is_some();
        if !already_exited {
            std::thread::sleep(Duration::from_millis(300));
        }
        if let Some(mut c) = self.child.take() {
            // SIGTERM, which sudo forwards. SIGKILL would end only sudo and
            // leave powermetrics running with our pipe open.
            #[cfg(target_os = "macos")]
            unsafe {
                libc::kill(c.id() as libc::pid_t, libc::SIGTERM);
            }
            if !wait_up_to(Duration::from_secs(3), || !matches!(c.try_wait(), Ok(None))) {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
        if let Some(h) = self.reader.take() {
            // Never block forever on the pipe; an unfinished reader is detached.
            if wait_up_to(Duration::from_secs(2), || h.is_finished()) {
                let _ = h.join();
            }
        }
        let saw_samples = self.state.lock().map(|s| s.saw_samples).unwrap_or(true);
        if !saw_samples {
            return Err(BackendError::Parse(
                "powermetrics produced no samples; refusing to report 0 J as EXACT \
                 (verify with: sudo -n powermetrics -b 1 -i 100 -n 1 --samplers cpu_power,gpu_power)"
                    .into(),
            ));
        }
        Ok(())
    }
}

impl PowermetricsBackend {
    pub fn last_temp_c(&self) -> Option<f32> {
        self.state.lock().ok().and_then(|s| s.last_temp_c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(state: &mut PmState, lines: &[&str]) {
        for l in lines {
            absorb_line(l, state);
        }
    }

    /// Real Apple Silicon sample block: GPU Power is printed twice (once under
    /// the CPU section, once under the GPU section) and Combined Power arrives
    /// after the component lines. The combined total must win and components
    /// must not double-count.
    #[test]
    fn apple_silicon_block_combined_wins_no_double_count() {
        let mut s = PmState::default();
        feed(
            &mut s,
            &[
                "*** Sampled system activity (2026-12-16 10:00:00 +0000) (500.02ms elapsed)",
                "",
                "CPU Power: 85 mW",
                "GPU Power: 40 mW",
                "ANE Power: 0 mW",
                "Combined Power (CPU + GPU + ANE): 125 mW",
                "GPU Power: 40 mW",
                "",
            ],
        );
        let (_, power) = s.last.expect("block flushed");
        assert_eq!(power.len(), 1, "only the combined total survives: {power:?}");
        assert_eq!(power.get("package"), Some(&125.0));
        assert!(s.saw_samples);
    }

    /// The next sample's header line must finalize the previous block even
    /// when powermetrics emits no blank line between blocks.
    #[test]
    fn sample_header_finalizes_previous_block() {
        let mut s = PmState::default();
        feed(
            &mut s,
            &[
                "CPU Power: 100 mW",
                "*** Sampled system activity (2026-12-16 10:00:01 +0000) (100.01ms elapsed)",
            ],
        );
        let (_, power) = s.last.expect("previous block flushed by new header");
        assert_eq!(power.get("package"), Some(&100.0));
    }

    /// The reader's EOF final flush must keep the last in-flight partial block.
    #[test]
    fn final_partial_block_is_flushable() {
        let mut s = PmState::default();
        feed(&mut s, &["CPU Power: 90 mW"]);
        assert!(s.last.is_none(), "not flushed yet");
        flush_block(&mut s);
        let (_, power) = s.last.expect("EOF flush keeps the final partial block");
        assert_eq!(power.get("package"), Some(&90.0));
    }

    #[test]
    fn intel_package_power_watts() {
        let mut s = PmState::default();
        feed(&mut s, &["Package Power: 4.25 W", ""]);
        let (_, power) = s.last.expect("block flushed");
        assert_eq!(power.get("package"), Some(&4250.0)); // stored in mW
    }

    #[test]
    fn intel_energy_model_line_watts() {
        let mut s = PmState::default();
        feed(
            &mut s,
            &["Intel energy model derived package power (CPUs+GT+SA): 6.50 W", ""],
        );
        let (_, power) = s.last.expect("block flushed");
        assert_eq!(power.get("package"), Some(&6500.0));
    }

    #[test]
    fn parse_mw_units() {
        assert_eq!(parse_mw(" 85 mW"), 85.0);
        assert_eq!(parse_mw(" 4.25 W"), 4250.0);
        assert!(parse_mw(" garbage").is_nan());
    }

    #[test]
    fn cpu_die_temperature_parsed() {
        let mut s = PmState::default();
        feed(&mut s, &["CPU die temperature: 45.12 C"]);
        assert_eq!(s.last_temp_c, Some(45.12));
    }
}
