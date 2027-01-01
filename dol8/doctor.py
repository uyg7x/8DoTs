
from __future__ import annotations

import math
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Callable, List, Optional

from .rapl import RAPLReader, RaplUnavailable, UDEV_FIX
from .thermal import ThermalMonitor, psutil

# Mirrors /etc/udev/rules.d/99-dol8.rules from the repository root so the
# installed Python package can apply the same fix without shipping the file.
INTERNAL_UDEV_RULES = """# /etc/udev/rules.d/99-dol8.rules
# Grant the 'powercap' group read access to all RAPL energy counters.
SUBSYSTEM=="powercap", ACTION=="add", RUN+="/bin/sh -c 'chgrp powercap /sys/class/powercap/intel-rapl*/* 2>/dev/null; chmod 0640 /sys/class/powercap/intel-rapl*/* 2>/dev/null'"
"""


@dataclass(frozen=True)
class FixAction:
    """One suggested or automatically applicable remediation."""

    title: str
    detail: str
    command: Optional[str] = None


@dataclass(frozen=True)
class DoctorCheck:
    """One named diagnostic with a status and human-readable detail."""

    name: str
    status: str
    detail: str


@dataclass(frozen=True)
class DoctorResult:
    """Aggregate doctor checks and determine whether required checks passed."""

    checks: List[DoctorCheck]

    @property
    def issue_count(self) -> int:
        """Count failed checks; skipped optional hardware does not block readiness."""
        return sum(1 for check in self.checks if check.status == "FAIL")

    @property
    def ready(self) -> bool:
        """Return whether every required diagnostic passed."""
        return self.issue_count == 0

    def render(self) -> str:
        """Format checks and the final readiness line for terminal output."""
        lines = ["8DoTs environment diagnostics"]
        lines.extend("[{}] {}: {}".format(check.status, check.name, check.detail) for check in self.checks)
        lines.append(
            "ENVIRONMENT: READY" if self.ready
            else "ENVIRONMENT: {} ISSUES FOUND".format(self.issue_count)
        )
        return "\n".join(lines)


def run_doctor(
    reader: Optional[RAPLReader] = None,
    thermal: Optional[ThermalMonitor] = None,
    output_directory: str = ".",
    probe_seconds: float = 1.0,
) -> DoctorResult:
    """Run RAPL, sensor, clock, wrap-math, and output-permission checks."""
    if probe_seconds < 0:
        raise ValueError("probe_seconds must be non-negative")
    rapl = reader or RAPLReader()
    monitor = thermal or ThermalMonitor()
    checks: List[DoctorCheck] = []
    try:
        rapl_available = rapl.available()
    except (OSError, RaplUnavailable, ValueError) as error:
        rapl_available = False
        rapl.unavailable_reason = str(error)
    if rapl_available:
        checks.append(DoctorCheck("RAPL sysfs", "PASS", "powercap counters are readable"))
        try:
            ranges = rapl.ranges()
            start = rapl.read_all()
            time.sleep(probe_seconds)
            end = rapl.read_all()
            deltas = RAPLReader.delta(start, end, ranges)
            moved = any(value > 0.0 for value in deltas.values())
            checks.append(DoctorCheck(
                "Counter movement",
                "PASS" if moved else "FAIL",
                "counter advanced during {:.3f}s probe".format(probe_seconds)
                if moved else "no counter movement during {:.3f}s probe".format(probe_seconds),
            ))
        except (OSError, RaplUnavailable, ValueError) as error:
            checks.append(DoctorCheck("Counter movement", "FAIL", str(error)))
    else:
        checks.append(DoctorCheck(
            "RAPL sysfs", "FAIL",
            "{} If counters exist but access is denied, try: {}".format(
                getattr(rapl, "unavailable_reason", "RAPL counters are unavailable")
                or "RAPL counters are unavailable",
                UDEV_FIX,
            ),
        ))
        checks.append(DoctorCheck("Counter movement", "SKIP", "requires readable RAPL counters"))

    synthetic = RAPLReader.delta({"TEST": 900}, {"TEST": 50}, {"TEST": 1000})["TEST"]
    wrap_ok = math.isclose(synthetic, 0.00015, rel_tol=0.0, abs_tol=1e-12)
    checks.append(DoctorCheck(
        "Wrap math", "PASS" if wrap_ok else "FAIL",
        "synthetic wrapped delta is {:.8f} J".format(synthetic),
    ))

    temperature = monitor.current()
    sensor_key = getattr(monitor, "_sensor_key", None)
    if monitor.available():
        zone = sensor_key or "selected zone"
        detail = "zone {} selected".format(zone)
        if temperature is None:
            detail += "; current reading unavailable"
        checks.append(DoctorCheck("Thermal sensor", "PASS", detail))
    else:
        checks.append(DoctorCheck("Thermal sensor", "SKIP", "no temperature sensors available"))

    battery = monitor.battery()
    checks.append(DoctorCheck(
        "Battery sensor", "PASS" if battery is not None else "SKIP",
        "{}% {}".format(battery["percent"], "plugged in" if battery["plugged"] else "on battery")
        if battery is not None else "not present (desktop or unsupported sensor)",
    ))

    frequency = None
    if psutil is not None:
        try:
            frequency = psutil.cpu_freq()
        except (AttributeError, OSError, RuntimeError):
            frequency = None
    checks.append(DoctorCheck(
        "CPU frequency", "PASS" if frequency and frequency.current else "SKIP",
        "throttle detection available" if frequency and frequency.current
        else "unavailable; throttle events will be reported as unknown",
    ))

    first_tick = time.perf_counter()
    time.sleep(0)
    second_tick = time.perf_counter()
    monotonic = math.isfinite(first_tick) and math.isfinite(second_tick) and second_tick >= first_tick
    checks.append(DoctorCheck(
        "Timing source", "PASS" if monotonic else "FAIL",
        "perf_counter is finite and monotonic" if monotonic else "perf_counter failed monotonicity probe",
    ))

    directory = Path(output_directory)
    try:
        if not directory.is_dir():
            raise OSError("output directory does not exist: {}".format(directory))
        with tempfile.NamedTemporaryFile(
            mode="w", encoding="ascii", prefix=".dol8-doctor-", suffix=".tmp",
            dir=str(directory), delete=False,
        ) as output:
            output.write("ok")
            temporary_path = Path(output.name)
        temporary_path.unlink()
        checks.append(DoctorCheck("Output directory", "PASS", "{} is writable".format(directory)))
    except OSError as error:
        checks.append(DoctorCheck("Output directory", "FAIL", str(error)))
    return DoctorResult(checks)


def _is_vm() -> bool:
    """Best-effort hypervisor detection used to avoid suggesting impossible fixes."""
    try:
        with open("/proc/cpuinfo", "r", encoding="utf-8", errors="ignore") as cpuinfo:
            if "hypervisor" in cpuinfo.read().lower():
                return True
    except OSError:
        pass
    try:
        product = Path("/sys/class/dmi/id/product_name").read_text(encoding="utf-8").strip().lower()
        if any(marker in product for marker in ("vmware", "virtualbox", "kvm", "xen", "qemu", "hyper-v", "docker")):
            return True
    except OSError:
        pass
    return False


def build_fixes(
    result: DoctorResult,
    platform_name: Optional[str] = None,
    powercap_dir: Optional[str] = None,
    is_vm: Optional[bool] = None,
) -> List[FixAction]:
    """Derive concrete fixes from failed doctor checks.

    The keyword overrides exist for tests; production callers rely on the
    detected platform, filesystem, and hypervisor state.
    """
    if result.ready:
        return []
    platform_name = platform_name or sys.platform
    powercap_dir = powercap_dir or "/sys/class/powercap"
    is_vm = _is_vm() if is_vm is None else is_vm

    rapl_failed = any(
        check.name == "RAPL sysfs" and check.status == "FAIL"
        for check in result.checks
    )
    if not rapl_failed:
        return []
    if not platform_name.startswith("linux"):
        return [FixAction(
            "Tier A needs Linux bare metal",
            "The Python engine reads RAPL through Linux sysfs; use the Rust binary for macOS/Windows backends.",
        )]
    if is_vm:
        return [FixAction(
            "VM / container detected",
            "RAPL counters are hidden by the hypervisor; Tier D estimates are the honest maximum here. Use a bare-metal runner for Tier A.",
        )]
    if not Path(powercap_dir).exists():
        return [FixAction(
            "RAPL interface not exposed",
            "No /sys/class/powercap on this machine; Tier D/estimates are the best available source.",
        )]
    rule_command = (
        "tmp=$(mktemp) || exit 1; trap 'rm -f \"$tmp\"' EXIT; "
        "cat > \"$tmp\" <<'DOL8_RULES'\n"
        f"{INTERNAL_UDEV_RULES}"
        "DOL8_RULES\n"
        "if udevadm verify --help >/dev/null 2>&1; then udevadm verify \"$tmp\" || exit 1; fi; "
        "sudo mkdir -p /etc/udev/rules.d && "
        "sudo install -m 0644 \"$tmp\" /etc/udev/rules.d/99-dol8.rules && "
        "{ sudo udevadm control --reload-rules && "
        "sudo udevadm trigger --subsystem-match=powercap || "
        "{ sudo rm -f /etc/udev/rules.d/99-dol8.rules; exit 1; }; }"
    )
    return [
        FixAction(
            "Install udev rule for RAPL access",
            "validates and installs /etc/udev/rules.d/99-dol8.rules, then reloads udev (rolls back on failure)",
            rule_command,
        ),
        FixAction(
            "Add user to the powercap group",
            "creates the powercap group and adds $USER (log out and back in afterwards)",
            '(getent group powercap >/dev/null || sudo groupadd powercap) && sudo usermod -aG powercap "$USER"',
        ),
    ]


def apply_fixes(
    fixes: List[FixAction],
    *,
    yes: bool = False,
    dry_run: bool = False,
    confirm: Optional[Callable[[str], bool]] = None,
    runner: Optional[Callable[..., object]] = None,
) -> tuple[int, int, int]:
    """Apply actionable fixes with confirmation; return (applied, failed, skipped)."""
    if confirm is None:
        confirm = _prompt_confirm
    if runner is None:
        runner = subprocess.run
    applied = failed = skipped = 0
    for action in fixes:
        if action.command is None:
            skipped += 1
            continue
        print()
        print("Fix: {}".format(action.title))
        print("  command: {}".format(action.command))
        if dry_run:
            print("  dry-run: not executed")
            skipped += 1
            continue
        if not yes and not confirm(action.title):
            print("  skipped")
            skipped += 1
            continue
        try:
            completed = runner(action.command, shell=True, check=False)
            code = getattr(completed, "returncode", 1)
        except OSError as error:
            print("  failed: {}".format(error), file=sys.stderr)
            failed += 1
            continue
        if code == 0:
            print("  applied: {}".format(action.title))
            applied += 1
        else:
            print("  failed: {} (exit {})".format(action.title, code), file=sys.stderr)
            failed += 1
    return applied, failed, skipped


def _prompt_confirm(_title: str) -> bool:
    try:
        answer = input("Apply this fix? [y/N] ")
    except (EOFError, KeyboardInterrupt):
        return False
    return answer.strip().lower() in ("y", "yes")
