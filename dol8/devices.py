"""Session-wide gross energy. Read-only, no device selection by index."""

from __future__ import annotations

import threading
import time
from pathlib import Path


class SessionMeter:
    """Poll cumulative counters. A lost device or reset invalidates its whole window."""

    def __init__(self, gpu_ids=(), root="/sys/class/powercap"):
        self.root = Path(root)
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

    def cpu(self):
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
        if not packages:
            self.register("CPU", "RAPL", reason="no_package_counter")
        for name, (path, limit) in packages.items():
            self.register(
                "CPU " + name + "@" + path.name,
                "RAPL",
                lambda p=path: int((p / "energy_uj").read_text()) / 1e6,
                limit=limit / 1e6,
            )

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

            def read(uid=uuid):
                handle = nv.nvmlDeviceGetHandleByUUID(uid)
                if nv.nvmlDeviceGetUUID(handle) != uid:
                    raise ValueError("device changed")
                return nv.nvmlDeviceGetTotalEnergyConsumption(handle) / 1000

            self.register("GPU " + uuid, "NVML", read)

    def snapshot(self):
        """Independent snapshot for the dashboard, without mutating final readings."""
        with self.lock:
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
                if value < 0 or (limit and value >= limit):
                    raise ValueError("invalid counter")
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
        for name in self.readers:
            row = self.rows[name]
            delta = row["final_j"] - row["initial_j"]
            if delta > 0:
                row["joules"] = delta
            else:
                row["reason"] = "below_counter_resolution"
        if self.nvml:
            self.nvml.nvmlShutdown()
