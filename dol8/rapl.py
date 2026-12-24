import math
import sys
import time
from pathlib import Path
from typing import Dict, Optional

from .devices import package_ids

UDEV_FIX = "Check your permissions. Try: sudo chmod -R a+r /sys/class/powercap/"

class RaplUnavailable(Exception):
    """Exception raised when RAPL cannot be accessed."""
    pass

# Try to import the Rust engine
try:
    from . import dol8_core
    HAS_RUST = True
except ImportError:
    HAS_RUST = False

class RAPLReader:
    def __init__(self, root: str = "/sys/class/powercap"):
        self.root = root
        self.unavailable_reason = ""

        if not sys.platform.startswith("linux"):
            self.unavailable_reason = "RAPL is only available on Linux bare metal systems."
            self._rust_reader = None
        elif not HAS_RUST:
            self.unavailable_reason = "Rust backend (dol8_core) is not compiled."
            self._rust_reader = None
        else:
            try:
                self._rust_reader = dol8_core.RaplReader(root)
            except Exception as e:
                self._rust_reader = None
                self.unavailable_reason = f"Failed to initialize Rust RAPL reader: {e}"

    def available(self) -> bool:
        if not self._rust_reader:
            return False
        try:
            readings = self.read_all()
            if not readings:
                self.unavailable_reason = "No RAPL counters found. Access denied."
                return False
            return True
        except Exception as e:
            self.unavailable_reason = str(e)
            return False

    def read_all(self) -> Dict[str, int]:
        if not self._rust_reader:
            return {}
        raw = self._rust_reader.read_all()
        if not hasattr(self, "_labels"):
            self._labels = {}
            for directory in Path(self.root).glob("intel-rapl:*"):
                for zone in [directory, *directory.glob("intel-rapl:*")]:
                    if zone.name in self._labels:
                        continue
                    name = (zone / "name").read_text().strip()
                    self._labels[zone.name] = f"{name}@{zone.name}"
        if raw.keys() != self._labels.keys():
            raise RaplUnavailable("RAPL domain inventory changed")
        return {self._labels[key]: value for key, value in raw.items()}

    def measure(self, seconds: float) -> Dict:
        if not self._rust_reader:
            raise RaplUnavailable(self.unavailable_reason)

        start_time = time.perf_counter()
        start_readings = self.read_all()
        time.sleep(seconds) 
        end_readings = self.read_all()
        elapsed = time.perf_counter() - start_time

        ranges = self.ranges()
        per_domain = self.delta(start_readings, end_readings, ranges, elapsed)
        total_joules = total_energy_joules(per_domain)
        avg_watts = total_joules / elapsed if elapsed > 0 else 0.0

        return {
            "elapsed_seconds": elapsed,
            "per_domain_joules": per_domain,
            "average_watts": avg_watts
        }

    def ranges(self) -> Dict[str, int]:
        """Read max_energy_range_uj per domain. NEVER hardcode a width:
        Intel client ~262143328850 uJ (~2^38), DRAM ~65000000 uJ."""
        out: Dict[str, int] = {}
        base = Path(self.root)
        for pkg in sorted(base.glob("intel-rapl:*")):
            if pkg.name.count(":") > 1:
                continue
            for d in [pkg] + sorted(pkg.glob("intel-rapl:*")):
                name_f, max_f = d / "name", d / "max_energy_range_uj"
                name = name_f.read_text().strip() if name_f.exists() else d.name
                if not max_f.exists():
                    raise RaplUnavailable(f"max_energy_range_uj missing for {d}")
                out[f"{name}@{d.name}"] = int(max_f.read_text().strip())
        if not out:
            raise RaplUnavailable("no RAPL domains found")
        if self.root == "/sys/class/powercap":
            packages = [name.split("@")[0] for name in out if name.startswith("package")]
            try:
                expected = package_ids(Path("/sys/devices/system/cpu"))
            except (ValueError, OSError) as error:
                raise RaplUnavailable("CPU inventory unavailable") from error
            if len(packages) != len(expected) or set(packages) != expected:
                raise RaplUnavailable("incomplete or duplicate package counters")
        return out

    @staticmethod
    def delta(start: Dict[str, int], end: Dict[str, int], ranges: Dict[str, int], elapsed_s: Optional[float] = None) -> Dict[str, float]:
        if not start or start.keys() != end.keys():
            raise RaplUnavailable("missing or changed RAPL domains")
        # A timed measurement cannot distinguish a reset from a wrap. Refuse
        # an entire ambiguous window, even if its final value increased.
        if elapsed_s is not None:
            if not math.isfinite(elapsed_s) or elapsed_s <= 0:
                raise RaplUnavailable("invalid counter window")
            for key in energy_scope(start):
                limit = ranges.get(key, 0)
                if not 0 <= start[key] <= end[key] < limit or elapsed_s * 2_000_000_000 >= limit:
                    raise RaplUnavailable("reset or ambiguous RAPL wrap: " + key)
        deltas = {}
        for domain, start_val in start.items():
            if domain in end:
                end_val = end[domain]
                if end_val < start_val: # Wraparound
                    # Fail closed: never guess a counter width. The Rust backend
                    # refuses too (RaplReader::delta_uj returns an error for max_range=0).
                    if domain not in ranges or ranges[domain] <= 0:
                        raise RaplUnavailable(
                            f"counter wraparound in '{domain}' but max_energy_range_uj is unknown; refusing to guess"
                        )
                    max_val = ranges[domain]
                    delta_uj = (max_val - start_val) + end_val
                else:
                    delta_uj = end_val - start_val
                deltas[domain] = delta_uj / 1_000_000.0
        return deltas

def _vendor() -> str:
    try:
        for line in Path("/proc/cpuinfo").read_text().splitlines():
            if line.lower().startswith("vendor_id"):
                v = line.split(":", 1)[1].strip().lower()
                return ("amd" if "amd" in v else "intel" if "intel" in v else "unknown")
    except OSError:
        pass
    return "unknown"


def total_energy_joules(per_domain_joules: Dict[str, float], vendor: Optional[str] = None) -> float:
    """Mirror lib.rs: package-* plus dram on Intel only. Summing core/uncore
    on top of package double-counts."""
    vendor = vendor or _vendor()
    return sum(per_domain_joules[key] for key in energy_scope(per_domain_joules, vendor))


def energy_scope(domains, vendor=None):
    packages = [key for key in domains if key.startswith("package")]
    if not packages:
        raise RaplUnavailable("no CPU package counter")
    if (vendor or _vendor()) == "intel":
        packages.extend(key for key in domains if key.split("@")[0] == "dram")
    return sorted(packages)
