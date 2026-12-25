"""Session-wide gross energy. Read-only, no device selection by index."""

from __future__ import annotations

import math
import threading
import time
from pathlib import Path


def package_ids(topology):
    """Require an inventory for every online logical CPU, independent of powercap."""
    packages = set()
    for chunk in (topology / "online").read_text().strip().split(","):
        lo, _, hi = chunk.partition("-")
        for cpu in range(int(lo), int(hi or lo) + 1):
            package = int(
                (topology / f"cpu{cpu}/topology/physical_package_id").read_text()
            )
            if package < 0:
                raise ValueError("unknown package ID")
            packages.add(f"package-{package}")
    if not packages:
        raise ValueError("empty CPU inventory")
    return packages


class SessionMeter:
    """Poll cumulative counters. A lost device or reset invalidates its whole window."""

    def __init__(
        self, gpu_ids=(), root="/sys/class/powercap", topology="/sys/devices/system/cpu"
    ):
        self.root = Path(root)
        self.topology = Path(topology)
        self.packages = {}
        self.gpu_ids = gpu_ids
        self.rows = {}
        self.readers = {}
        self.stop = threading.Event()
        self.nvml = None
        self.lock = threading.Lock()

    def register(self, name, source, reader=None, reason=None, limit=None):
        self.rows[name] = dict(source=source, reason=reason, joules=None, range_j=limit)
        if reader:
            self.readers[name] = reader

    def inventory(self):
        packages = {}
        for path in self.root.glob("*-rapl:*"):
            if path.name.count(":") != 1:
                continue
            name = (path / "name").read_text().strip()
            if not name.startswith("package"):
                continue
            if name in packages:
                raise ValueError("duplicate package")
            limit = int((path / "max_energy_range_uj").read_text())
            if limit <= 0:
                raise ValueError("unknown range")
            packages[name] = (path, limit)
        if packages and set(packages) != package_ids(self.topology):
            raise ValueError("incomplete CPU package inventory")
        return packages

    def cpu(self):
        self.packages = self.inventory()
        if not self.packages:
            self.register("CPU", "RAPL", reason="no_package_counter")
        for name, (path, limit) in self.packages.items():
            self.register(
                "CPU " + name + "@" + path.name,
                "RAPL",
                lambda p=path: int((p / "energy_uj").read_text()) / 1e6,
                limit=limit / 1e6,
            )

    def verify_inventory(self):
        if not self.packages:
            return
        try:
            if self.inventory() == self.packages:
                return
        except (ValueError, OSError):
            pass
        for name, row in self.rows.items():
            if row["source"] == "RAPL":
                row.update(joules=None, reason="package_inventory_changed")
                self.readers.pop(name, None)
        self.packages = {}

    def gpu(self):
        if not self.gpu_ids:
            self.register("GPU", "NVML", reason="no_gpu_uuid_selected")
            return
        try:
            import pynvml as nv

            nv.nvmlInit()
            self.nvml = nv
        except (ImportError, OSError, RuntimeError):
            for uuid in self.gpu_ids:
                self.register("GPU " + uuid, "NVML", reason="nvml_unavailable")
            return
        for uuid in self.gpu_ids:
            name = "GPU " + uuid

            def handle(uid=uuid):
                device = nv.nvmlDeviceGetHandleByUUID(uid)
                if nv.nvmlDeviceGetUUID(device) != uid:
                    raise ValueError("device changed")
                return device

            try:
                device = handle()
                try:
                    nv.nvmlDeviceGetTotalEnergyConsumption(device)
                except nv.NVMLError_NotSupported:
                    # Never switch to samples after losing a cumulative reading.
                    self.register(
                        name,
                        "NVML power",
                        lambda get=handle: nv.nvmlDeviceGetPowerUsage(get) / 1000,
                    )
                    self.rows[name].update(
                        reason="advisory_power_samples", sampled_j=None
                    )
                else:
                    self.register(
                        name,
                        "NVML",
                        lambda get=handle: nv.nvmlDeviceGetTotalEnergyConsumption(get)
                        / 1000,
                    )
            except Exception:
                self.register(name, "NVML", reason="counter_read_failed")

    @staticmethod
    def integrate(row, watts, now):
        if "last_w" in row:
            elapsed = now - row["end_s"]
            if not 0 < elapsed <= 0.5:
                raise ValueError("power sampling gap")
            delta = (watts + row["last_w"]) * 0.5 * elapsed
            row["sampled_j"] = (row["sampled_j"] or 0) + delta
        else:
            row["start_s"] = now
        row.update(last_w=watts, end_s=now)

    def snapshot(self):
        """Independent snapshot for the dashboard, without mutating final readings."""
        with self.lock:
            self.verify_inventory()
            result = {}
            for name, row in self.rows.items():
                value = dict(row)
                if not row["reason"]:
                    delta = row["final_j"] - row["initial_j"]
                    if delta > 0:
                        value["joules"] = delta
                    else:
                        value["reason"] = "below_counter_resolution"
                result[name] = value
            return result

    def sample(self):
        with self.lock:
            self._sample()

    def _sample(self):
        for name, read in list(self.readers.items()):
            row = self.rows[name]
            try:
                value = read()
                now = time.monotonic() - self.start
                limit = row["range_j"]
                if not math.isfinite(value) or value < 0 or (limit and value >= limit):
                    raise ValueError("invalid counter")
                if "sampled_j" in row:
                    self.integrate(row, value, now)
                    continue
                if "initial_j" not in row:
                    row.update(initial_j=value, start_s=now)
                elif value < row["final_j"] or (
                    limit and (now - row["end_s"]) * 2000 >= limit
                ):
                    row["reason"] = "reset_or_ambiguous_wrap"
                    del self.readers[name]
                    continue
                row.update(final_j=value, end_s=now)
            except Exception:
                # Different NVML bindings expose different device error classes.
                if "sampled_j" in row:
                    row["sampled_j"] = None
                row["reason"] = "counter_read_failed"
                del self.readers[name]

    def poll(self):
        while not self.stop.wait(0.1):
            self.sample()

    def __enter__(self):
        try:
            self.cpu()
        except (OSError, ValueError):
            self.register("CPU", "RAPL", reason="package_inventory_unavailable")
        try:
            self.gpu()
        except Exception:
            self.register("GPU", "NVML", reason="nvml_unavailable")
        self.start = time.monotonic()
        self.sample()
        self.worker = threading.Thread(target=self.poll, daemon=True)
        self.worker.start()
        return self

    def __exit__(self, *exc):
        self.stop.set()
        self.worker.join()
        self.sample()
        self.verify_inventory()
        for name in self.readers:
            row = self.rows[name]
            if row["reason"]:
                continue
            delta = row["final_j"] - row["initial_j"]
            if delta > 0:
                row["joules"] = delta
            else:
                row["reason"] = "below_counter_resolution"
        if self.nvml:
            self.nvml.nvmlShutdown()
