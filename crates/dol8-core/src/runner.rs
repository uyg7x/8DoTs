//! Cross-platform target execution with honest timeout and kill-tree.
//!
//! Unix:    new process group + killpg(SIGKILL); prctl(PR_SET_CHILD_SUBREAPER)
//!          on Linux so orphaned grandchildren cannot escape measurement.
//! Windows: Job Object with JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE; the child is
//!          assigned immediately after spawn — TerminateJobObject kills all,
//!          and closing the job handle kills anything still in the job.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct RunOutcome {
    pub status: i32, // 0 ok, 124 timeout-killed, negative = -signal (unix)
    pub duration_s: f64,
    pub killed_by_timeout: bool,
}

#[cfg(target_os = "linux")]
static SUBREAPER_WARNED: Mutex<bool> = Mutex::new(false);

fn enable_subreaper_linux() {
    #[cfg(target_os = "linux")]
    {
        let r = unsafe { libc::prctl(36 /* PR_SET_CHILD_SUBREAPER */, 1, 0, 0, 0) };
        if r != 0 {
            let mut w = SUBREAPER_WARNED.lock().unwrap();
            if !*w {
                eprintln!(
                    "[dol8] warning: could not enable child subreaper: {}",
                    std::io::Error::last_os_error()
                );
                *w = true;
            }
        }
    }
}

/// Stream one pipe line-by-line, prefixing like the Python tool did.
fn pump<R: Read + Send + 'static>(stream: R, prefix: &'static str, sink: Option<Sender<String>>) {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {
                    let t = line.trim_end_matches(['\r', '\n']);
                    if t.is_empty() {
                        continue;
                    }
                    eprintln!("{prefix} {t}");
                    if let Some(s) = &sink {
                        let _ = s.send(t.to_string());
                    }
                }
                Err(_) => break,
            }
        }
    });
}

#[cfg(unix)]
fn kill_tree(child: &mut Child) {
    let pid = child.id() as i32;
    unsafe {
        libc::killpg(pid, libc::SIGKILL); // group was created with process_group(0)
    }
    let _ = child.wait();
    reap_orphans();
}

#[cfg(unix)]
fn reap_orphans() {
    // Reap adopted grandchildren (subreaper) — best effort, same as v0.4.
    unsafe {
        while libc::waitpid(-1, std::ptr::null_mut(), libc::WNOHANG) > 0 {}
    }
}

#[cfg(windows)]
fn kill_tree(child: &mut Child, job: windows_sys::Win32::Foundation::HANDLE) {
    unsafe {
        windows_sys::Win32::System::JobObjects::TerminateJobObject(job, 1);
    }
    let _ = child.wait();
}

/// Run `cmd` in `cwd` with a hard timeout, streaming prefixed output.
/// Mirrors TargetRunner.run() from runner.py.
pub fn run_target(
    cmd: &[String],
    cwd: Option<&Path>,
    timeout: Duration,
) -> std::io::Result<RunOutcome> {
    // The stderr receiver is dropped: nothing captures, nothing changes.
    run_target_inner(cmd, cwd, timeout).map(|(outcome, _rx)| outcome)
}

/// Same as run_target, but also returns the child's stderr lines so the
/// Dependency Error Advisor can diagnose a non-zero exit. Lines are still
/// streamed to the terminal as they arrive.
pub fn run_target_captured(
    cmd: &[String],
    cwd: Option<&Path>,
    timeout: Duration,
) -> std::io::Result<(RunOutcome, Vec<String>)> {
    let (outcome, rx) = run_target_inner(cmd, cwd, timeout)?;
    let lines = drain_stderr(rx);
    Ok((outcome, lines))
}

/// Wait up to a short deadline for the stderr pump thread to finish, then
/// return whatever it captured. A grandchild holding stderr must not hang
/// us, so the drain is bounded.
fn drain_stderr(rx: std::sync::mpsc::Receiver<String>) -> Vec<String> {
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut lines = vec![];
    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(l) => lines.push(l),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                while let Ok(l) = rx.try_recv() {
                    lines.push(l);
                }
                if Instant::now() >= deadline {
                    break;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                while let Ok(l) = rx.try_recv() {
                    lines.push(l);
                }
                break;
            }
        }
    }
    lines
}

fn run_target_inner(
    cmd: &[String],
    cwd: Option<&Path>,
    timeout: Duration,
) -> std::io::Result<(RunOutcome, std::sync::mpsc::Receiver<String>)> {
    assert!(!cmd.is_empty(), "cmd must contain an executable");
    enable_subreaper_linux();

    let mut command = Command::new(&cmd[0]);
    command
        .args(&cmd[1..])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("PYTHONUNBUFFERED", "1");
    if let Some(d) = cwd {
        command.current_dir(d);
    }

    #[cfg(unix)]
    command.process_group(0);

    // Windows: create the job first, spawn, then assign the child to it.
    // (Simple pattern: a child that spawns its own child within microseconds
    // of start could escape the job; the suspended-spawn variant needs
    // toolhelp32 walk and is deliberately avoided to stay dependency-light.)
    #[cfg(windows)]
    let job = {
        use windows_sys::Win32::System::JobObjects::*;
        let j = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if j.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        unsafe {
            SetInformationJobObject(
                j,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *mut _,
                std::mem::size_of_val(&info) as u32,
            );
        }
        j
    };

    let mut child: Child = command.spawn()?;

    #[cfg(windows)]
    unsafe {
        use std::os::windows::io::AsRawHandle;
        windows_sys::Win32::System::JobObjects::AssignProcessToJobObject(
            job,
            child.as_raw_handle() as *mut _,
        );
    }

    if let Some(out) = child.stdout.take() {
        pump(out, "[target-out]", None);
    }
    let (err_tx, err_rx) = std::sync::mpsc::channel();
    if let Some(err) = child.stderr.take() {
        pump(err, "[target-err]", Some(err_tx));
    } else {
        drop(err_tx);
    }

    let start = Instant::now();
    let status: Option<ExitStatus> = loop {
        if let Some(s) = child.try_wait()? {
            break Some(s);
        }
        if start.elapsed() >= timeout {
            #[cfg(unix)]
            kill_tree(&mut child);
            #[cfg(windows)]
            kill_tree(&mut child, job);
            return Ok((
                RunOutcome {
                    status: 124,
                    duration_s: start.elapsed().as_secs_f64(),
                    killed_by_timeout: true,
                },
                err_rx,
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    };

    let code = match status {
        Some(s) if s.success() => 0,
        Some(s) => {
            #[cfg(unix)]
            let c = s.code().unwrap_or_else(|| {
                -std::os::unix::process::ExitStatusExt::signal(&s).unwrap_or(9)
            });
            #[cfg(windows)]
            let c = s.code().unwrap_or(1);
            c
        }
        None => 124,
    };
    #[cfg(windows)]
    unsafe {
        // KILL_ON_JOB_CLOSE: closing the handle also kills any grandchildren
        // still living in the job.
        windows_sys::Win32::Foundation::CloseHandle(job);
    }
    Ok((
        RunOutcome {
            status: code,
            duration_s: start.elapsed().as_secs_f64(),
            killed_by_timeout: false,
        },
        err_rx,
    ))
}
