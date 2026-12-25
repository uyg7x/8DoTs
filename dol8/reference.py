"""Compare matched device windows with independently supplied meter exports."""

import json
import math
from datetime import datetime
from pathlib import Path


def compare(report, reference):
    if (
        report.get("schema") != "dol8.agent/1"
        or type(report.get("returncode")) is not int
        or report.get("returncode") != 0
        or report.get("execution_status", 0) != 0
        or report.get("survivor_count", 0)
        or report.get("timed_out")
    ):
        raise ValueError("need a completed agent report")
    if not report.get("task_id") or reference.get("task_id") != report["task_id"]:
        raise ValueError("reference task mismatch")
    epoch = (
        datetime.fromisoformat(report["started_utc"]).timestamp()
        - report["command_offset_s"]
    )
    results = {}
    for item in reference["readings"]:
        name = item["device"]
        row = report["devices"].get(name)
        if name in results or not row or row["joules"] is None or row.get("reason"):
            raise ValueError("missing or duplicate device measurement")
        for field in ("meter", "calibration_id"):
            if not isinstance(item.get(field), str) or not item[field].strip():
                raise ValueError("missing independent meter metadata")
        if item["meter"] == row["source"] or item.get("scope") != name:
            raise ValueError(
                "require independent same-scope data, not whole-system energy"
            )
        if (
            not math.isfinite(epoch)
            or not 0 <= row["start_s"] < row["end_s"]
            or not math.isfinite(row["end_s"])
        ):
            raise ValueError("invalid device window")
        for key in ("start_s", "end_s"):
            stamp = item[key.replace("_s", "_unix_s")]
            if not math.isfinite(stamp) or abs(stamp - (epoch + row[key])) > 0.01:
                raise ValueError("reference window mismatch (10 ms tolerance)")
        actual = row["joules"]
        expected = item["joules"]
        if not all(
            type(v) in (float, int) and math.isfinite(v) and v > 0
            for v in (expected, actual)
        ):
            raise ValueError("need positive finite energy")
        results[name] = dict(
            device_j=actual,
            reference_j=expected,
            difference_pct=100 * (actual - expected) / expected,
            meter=item["meter"],
            calibration_id=item["calibration_id"],
        )
    if not results:
        raise ValueError("no matched windows")
    return dict(task_id=report["task_id"], comparisons=results)


def run(args):
    try:
        data = compare(
            *(
                json.loads(Path(p).read_text(encoding="utf8"))
                for p in (args.report, args.reference)
            )
        )
        print(json.dumps(data, indent=2, allow_nan=False))
    except (KeyError, TypeError, AttributeError, OverflowError) as e:
        raise ValueError("invalid reference or report") from e
    return 0
