
use super::{BackendError, Confidence, SampledBackend};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

#[derive(Default)]
struct PmState {
    pending: BTreeMap<String, f64>,
    last: Option<(std::time::Instant, BTreeMap<String, f64>)>,
    last_temp_c: Option<f32>,
    prefer_combined: bool,
}

pub struct PowermetricsBackend {
    child: Option<Child>,
    reader: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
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
        stop: Arc::new(AtomicBool::new(false)),
        state: Arc::new(Mutex::new(PmState::default())),
    })
}

fn absorb_line(line: &str, state: &mut PmState) {
    let trimmed = line.trim_end();
    if trimmed.is_empty() {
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
    let now = std::time::Instant::now();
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

impl SampledBackend for PowermetricsBackend {
    fn name(&self) -> &'static str {
        "powermetrics"
    }
    fn confidence(&self) -> Confidence {
        Confidence::Exact
    }

    fn start_sampling(&mut self) -> Result<(), BackendError> {
        let mut child = Command::new("sudo")
            .args([
                "-n",
                "powermetrics",
                "--samplers",
                samplers_for_arch(),
                "-i",
                "100",
                "--format",
                "text",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdout: ChildStdout = child
            .stdout
            .take()
            .ok_or_else(|| BackendError::Unavailable("powermetrics stdout".into()))?;
        let state = self.state.clone();
        let stop = self.stop.clone();
        let handle = std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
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
        self.stop.store(true, Ordering::Relaxed);
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        if let Some(h) = self.reader.take() {
            let _ = h.join();
        }
        Ok(())
    }
}

impl PowermetricsBackend {
    pub fn last_temp_c(&self) -> Option<f32> {
        self.state.lock().ok().and_then(|s| s.last_temp_c)
    }
}
