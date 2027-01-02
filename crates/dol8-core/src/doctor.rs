use crate::detect;
use crate::thermal;
use std::io::{self, Write};

const UDEV_RULES: &str = include_str!("../../../99-dol8.rules");

/// One suggested remediation printed by `dol8 doctor` and optionally applied
/// by `dol8 doctor --fix`. Commands are static strings built from this source
/// tree, never from user input.
pub struct FixAction {
    pub title: &'static str,
    pub detail: String,
    pub command: Option<String>,
}

/// Build the Linux udev remediation command. Writes to a temporary file,
/// syntax-checks it when `udevadm verify` is available, installs atomically,
/// and rolls the rule back if the reload/trigger step fails.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn udev_fix_command() -> String {
    format!(
        "tmp=$(mktemp) || exit 1; trap 'rm -f \"$tmp\"' EXIT; cat > \"$tmp\" <<'DOL8_RULES'\n{UDEV_RULES}\nDOL8_RULES\nif udevadm verify --help >/dev/null 2>&1; then udevadm verify \"$tmp\" || exit 1; fi\nsudo mkdir -p /etc/udev/rules.d && sudo install -m 0644 \"$tmp\" /etc/udev/rules.d/99-dol8.rules && {{ sudo udevadm control --reload-rules && sudo udevadm trigger --subsystem-match=powercap || {{ sudo rm -f /etc/udev/rules.d/99-dol8.rules; exit 1; }}; }}"
    )
}

/// Build the macOS sudoers remediation command. The candidate file is
/// validated with `visudo -cf` *before* touching `/etc/sudoers.d/dol8`, and
/// removed again if post-install validation fails.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn sudoers_fix_command() -> &'static str {
    "tmp=$(mktemp) || exit 1; trap 'rm -f \"$tmp\"' EXIT; printf '%s ALL=(root) NOPASSWD: /usr/bin/powermetrics\\n' \"$USER\" > \"$tmp\"; sudo visudo -cf \"$tmp\" || exit 1; sudo install -m 0440 \"$tmp\" /etc/sudoers.d/dol8 && sudo visudo -cf /etc/sudoers.d/dol8 || { sudo rm -f /etc/sudoers.d/dol8; exit 1; }"
}

/// Build the platform-appropriate fix plan from the detected tier and sources.
pub fn plan_fixes(info: &detect::MachineInfo, tier: &detect::TierInfo) -> Vec<FixAction> {
    if tier.confidence == "EXACT" {
        return Vec::new();
    }

    let sources = detect::available_sources(info);
    let available = |name: &str| -> bool {
        sources
            .iter()
            .any(|(n, ok, _)| *n == name && *ok)
    };
    let mut fixes = Vec::new();

    #[cfg(target_os = "linux")]
    {
        if !available("rapl") {
            if info.is_vm {
                fixes.push(FixAction {
                    title: "VM / container detected",
                    detail: "RAPL counters are hidden by the hypervisor; Tier D estimate is the \
                             honest maximum here. Use a bare-metal runner for Tier A."
                        .into(),
                    command: None,
                });
            } else if std::path::Path::new("/sys/class/powercap").exists() {
                fixes.push(FixAction {
                    title: "Install udev rule for RAPL access",
                    detail: "validates and installs /etc/udev/rules.d/99-dol8.rules, then reloads udev (rolls back on failure)".into(),
                    command: Some(udev_fix_command()),
                });
                fixes.push(FixAction {
                    title: "Add user to the powercap group",
                    detail: "creates the powercap group and adds $USER (log out and back in afterwards)"
                        .into(),
                    command: Some(
                        "(getent group powercap >/dev/null || sudo groupadd powercap) && sudo usermod -aG powercap \"$USER\""
                            .into(),
                    ),
                });
            } else {
                fixes.push(FixAction {
                    title: "RAPL interface not exposed",
                    detail: "no /sys/class/powercap on this machine; Tier D estimate is the best \
                             available source"
                        .into(),
                    command: None,
                });
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if !available("powermetrics") {
            fixes.push(FixAction {
                title: "Grant passwordless powermetrics access",
                detail: "validates a candidate rule with visudo before installing /etc/sudoers.d/dol8; removes it again if post-install validation fails"
                    .into(),
                command: Some(sudoers_fix_command().into()),
            });
        }
    }

    #[cfg(target_os = "windows")]
    {
        if !available("intel-pcm") {
            if info.is_vm {
                fixes.push(FixAction {
                    title: "VM / CI runner detected",
                    detail: "Intel PCM counters are unavailable inside a VM; Tier D estimate is the \
                             honest maximum here. Use a bare-metal runner for Tier A."
                        .into(),
                    command: None,
                });
            } else {
                fixes.push(FixAction {
                    title: "Enable Tier A on Windows (manual)",
                    detail: "install Intel PCM (https://github.com/intel/pcm), then run \
                             `pcm-driver.exe -install` from an elevated prompt and re-run dol8 doctor"
                        .into(),
                    command: None,
                });
            }
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        fixes.push(FixAction {
            title: "Unsupported platform",
            detail: "only Linux, macOS, and Windows backends are implemented".into(),
            command: None,
        });
    }

    let _ = (&sources, &available);
    fixes
}

fn confirm(prompt: &str, yes: bool) -> bool {
    if yes {
        return true;
    }
    print!("{prompt} [y/N] ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().read_line(&mut line).is_err() {
        return false;
    }
    matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

fn run_fix_command(command: &str) -> bool {
    let status = if cfg!(windows) {
        std::process::Command::new("cmd")
            .args(["/C", command])
            .status()
    } else {
        std::process::Command::new("sh")
            .args(["-c", command])
            .status()
    };
    matches!(status, Ok(s) if s.success())
}

pub fn run(fix: bool, yes: bool, dry_run: bool) -> i32 {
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
    println!("8DoTs environment diagnostics");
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

    let fixes = plan_fixes(&info, &tier);
    if !fixes.is_empty() {
        println!();
        if fails == 0 {
            println!("Optional higher-tier upgrades (environment is already READY):");
        } else {
            println!("Suggested fixes:");
        }
        for (i, action) in fixes.iter().enumerate() {
            println!("  {}. {}", i + 1, action.title);
            println!("     {}", action.detail);
        }
    }

    if fails == 0 {
        if dry_run {
            println!();
            println!("Dry run: environment is already READY; nothing to apply.");
        }
        return 0;
    }

    if !fix && !dry_run {
        if fixes.iter().any(|f| f.command.is_some()) {
            println!();
            println!("Run `dol8 doctor --fix` to apply the suggested fixes with confirmation.");
        }
        return 1;
    }

    let actionable: Vec<&FixAction> = fixes.iter().filter(|f| f.command.is_some()).collect();
    if dry_run {
        println!();
        if actionable.is_empty() {
            println!("Dry run: no automatic fix is available on this machine; follow the manual steps above.");
        } else {
            println!("Dry run: the following commands would be shown and executed with confirmation:");
            for (i, action) in actionable.iter().enumerate() {
                println!("  {}. {}:", i + 1, action.title);
                println!("     {}", action.command.as_deref().unwrap_or_default());
            }
            println!("No changes applied.");
        }
        return 1;
    }

    if actionable.is_empty() {
        println!();
        println!("No automatic fix is available on this machine; follow the manual steps above.");
        return 1;
    }

    let mut applied = 0usize;
    let mut failed = 0usize;
    let mut skipped = fixes.len() - actionable.len();
    for action in &actionable {
        let command = action.command.as_deref().unwrap_or_default();
        println!();
        println!("Fix: {}", action.title);
        println!("  command: {command}");
        if !confirm("Apply this fix?", yes) {
            println!("  skipped");
            skipped += 1;
            continue;
        }
        if run_fix_command(command) {
            println!("  applied: {}", action.title);
            applied += 1;
        } else {
            eprintln!("  failed: {}", action.title);
            failed += 1;
        }
    }
    println!();
    println!("Fix summary: {applied} applied, {failed} failed, {skipped} skipped/manual");

    // Re-check after applying so the user does not have to guess whether it worked.
    let info_after = detect::machine_info();
    let (_, tier_after) = detect::best_backend(&info_after);
    let ready_after = tier_after.confidence != "LOW_PROXY";
    println!(
        "Post-fix check: energy backend {} ({}) -> {}",
        tier_after.name,
        tier_after.source,
        if ready_after { "READY" } else { "STILL NOT READY" }
    );
    if !ready_after {
        println!(
            "If you just added yourself to the powercap group, log out and back in (or open a new login session) and re-run `dol8 doctor`."
        );
    } else {
        println!("Re-run `dol8 doctor` to confirm.");
    }
    if failed == 0 && applied > 0 {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::{confirm, sudoers_fix_command, udev_fix_command};

    #[test]
    fn confirm_accepts_yes_flag() {
        assert!(confirm("apply?", true));
    }

    #[test]
    fn udev_fix_validates_and_rolls_back() {
        let cmd = udev_fix_command();
        assert!(cmd.contains("/etc/udev/rules.d/99-dol8.rules"));
        assert!(cmd.contains("udevadm verify"));
        assert!(cmd.contains("udevadm trigger"));
        assert!(cmd.contains("sudo rm -f /etc/udev/rules.d/99-dol8.rules"));
    }

    #[test]
    fn sudoers_fix_validates_before_install_and_rolls_back() {
        let cmd = sudoers_fix_command();
        let validate = cmd.find("visudo -cf").expect("visudo validation present");
        let install = cmd.find("/etc/sudoers.d/dol8").expect("install target present");
        assert!(validate < install, "candidate must be validated before install");
        assert!(cmd.contains("sudo rm -f /etc/sudoers.d/dol8"));
        assert!(cmd.contains("install -m 0440"));
    }
}
