"""Offline, script-free session dashboard and shared terminal labels."""

from base64 import b64encode
from html import escape


def fmt(value, unit=""):
    if value is None:
        return "Unknown"
    return (f"{value:.6g}" if isinstance(value, float) else str(value)) + unit


def rows(report):
    s = report["summary"]
    yield "Coverage", s["coverage"]
    if report.get("workload"):
        yield "Workload", report["workload"]["name"] + " · " + report["workload"][
            "variant"
        ]
    yield "Quality gate", s["quality_gate"]
    yield "Timing gate", s.get("timing_gate", "UNASSESSED")
    if s["quality_failures"]:
        yield "Failed checks", ", ".join(s["quality_failures"])
    yield "Session duration", fmt(report["duration_s"], " s")
    yield "AI prompts", fmt(s["prompts"])
    yield "Attempts", fmt(s["attempts"])
    yield "Retries", fmt(s["retries"])
    yield "Tokens processed", fmt(s["tokens"]["total"])
    for key in ("input", "output", "cached"):
        yield key.title() + " tokens", fmt(s["tokens"][key])
    yield "Correct tasks", fmt(s["correct"])
    yield "Accuracy", "Unknown" if s["accuracy"] is None else f'{s["accuracy"]:.1%}'
    yield "P95 attempt time", fmt(s["p95_attempt_seconds"], " s")
    for name, row in report["devices"].items():
        yield name + " · " + row["source"], (
            "Unknown · " + row["reason"]
            if row["reason"]
            else fmt(row["joules"] / 3600, " Wh")
        )
        if row.get("sampled_j") is not None:
            yield name + " · sampled power (advisory only, excluded)", fmt(
                row["sampled_j"], " J"
            )
    yield "Cloud inference estimate", (
        s["remote_status"]
        if s["provider_estimate_j"] is None
        else fmt(s["provider_estimate_j"] / 3600, " Wh")
    )
    yield "Declared scope total", fmt(s["scope_wh"], " Wh")
    yield "10 W LED equivalent", fmt(s["led_10w_hours"], " h")
    yield "Energy per correct task", fmt(s["joules_per_correct"], " J")
    yield "Energy per output token", fmt(s["joules_per_output_token"], " J")
    for key, value in s["local_estimates"].items():
        yield "Local " + key.replace("_", " "), fmt(
            value,
            (
                " " + s["local_factors"].get("currency", "")
                if key == "electricity_cost"
                else " g CO₂e"
            ),
        )


def render(report, data):
    cells = "".join(
        f"<tr><th>{escape(k)}</th><td>{escape(v)}</td></tr>" for k, v in rows(report)
    )
    tips = "".join(
        f"<li>{escape(t)}</li>" for t in report["summary"]["recommendations"]
    )
    link = b64encode(data.encode()).decode()
    return (
        """<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>8DoTs · Session report</title>
<style>
*{box-sizing:border-box}body{background:#f3f5f1;color:#132e2a;font:16px/1.5 system-ui;margin:0}
main{max-width:880px;margin:auto;padding:5vw}header{background:#103933;color:white;padding:30px;border-radius:18px}
b{color:#93e7bd;letter-spacing:.14em;font-size:13px}h1{font-size:clamp(26px,5vw,45px);letter-spacing:-.04em;margin:10px 0}
table{background:white;border-collapse:collapse;width:100%;margin:22px 0;table-layout:fixed}
td,th{padding:12px 16px;border-bottom:1px solid #dee8e3;overflow-wrap:anywhere}th{text-align:left;font-weight:500}td{text-align:right;font-variant-numeric:tabular-nums;font-weight:650}
tr:first-child{background:#dcebe1}a{color:#09674b}p,li{max-width:68ch}summary{cursor:pointer}
pre{white-space:pre-wrap;overflow-wrap:anywhere;font-size:13px}
</style><main><header><b>8DoTs / SESSION</b><h1>AI Agent Energy Report</h1>"""
        + escape(report["started_utc"])
        + """
</header><p>Local counters cover entire devices during this session, including other processes.
Remote estimates require provider evidence. Missing components keep the total unknown.</p>
<table>"""
        + cells
        + "</table>"
        + ("<h2>Next checks</h2><ul>" + tips + "</ul>" if tips else "")
        + f"""
<p><a download="session.json" href="data:application/json;base64,{link}">Download session JSON</a></p>
<details><summary>Device readings, assumptions and attempt trace</summary><pre>{escape(data)}</pre></details>
</main></html>"""
    )
