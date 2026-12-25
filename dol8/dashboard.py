"""Local, read-only dashboard for gross counters and opt-in session summaries."""

from __future__ import annotations

import json
import sqlite3
import time
from contextlib import closing
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from .devices import SessionMeter


def history(path, report=None):
    """Keep at most 200 summaries. No prompts, commands or individual request IDs."""
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    if not path.exists():
        path.touch(mode=0o600, exist_ok=True)
    with closing(sqlite3.connect(path)) as db, db:
        db.execute(
            "CREATE TABLE IF NOT EXISTS sessions (id TEXT UNIQUE, summary TEXT NOT NULL)"
        )
        if report:
            s = report["summary"]
            w = report.get("workload") or {}
            row = dict(
                time=report["started_utc"],
                name=w.get("name", "Unspecified"),
                variant=w.get("variant", ""),
                dataset=w.get("dataset_sha256"),
                devices=sorted(report["devices"]),
                seconds=report["duration_s"],
                gate=s["quality_gate"],
                accuracy=s["accuracy"],
                tokens=s["tokens"]["total"],
                energy=s["local_j"],
                prompts=s["prompts"],
                coverage=s["coverage"],
                missing=[
                    name + " · " + (d.get("reason") or "unknown")
                    for name, d in report["devices"].items()
                    if d["joules"] is None
                ],
                remote=s["remote_status"],
                runtime=w.get("runtime"),
                models=sorted(
                    {e["model"] for e in report["events"] if e["kind"] == "request"}
                ),
                scope=report.get("scope"),
                protocol=report.get("schema"),
                status=report.get("execution_status"),
            )
            db.execute(
                "INSERT OR IGNORE INTO sessions VALUES (?,?)",
                (report["task_id"], json.dumps(row, allow_nan=False)),
            )
            db.execute(
                "DELETE FROM sessions WHERE rowid NOT IN (SELECT rowid FROM sessions ORDER BY rowid DESC LIMIT 200)"
            )
        return [
            json.loads(r[0])
            for r in db.execute("SELECT summary FROM sessions ORDER BY rowid DESC")
        ]


def forget(args):
    """Delete only the requested task from an existing local history."""
    try:
        uri = args.history.resolve().as_uri() + "?mode=rw"
        with closing(sqlite3.connect(uri, uri=True)) as db, db:
            deleted = db.execute("DELETE FROM sessions WHERE id = ?", (args.task_id,))
            if not deleted.rowcount:
                raise ValueError("unknown task ID")
    except sqlite3.Error as exc:
        raise ValueError("unable to delete session from history") from exc
    print("Deleted session summary")
    return 0


def server(port, path, meter):
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.headers.get("Host") not in (
                f"127.0.0.1:{self.server.server_port}",
                f"localhost:{self.server.server_port}",
            ):
                self.send_error(403)
                return
            if self.path == "/":
                kind = "text/html"
                data = PAGE.encode()
            elif self.path == "/data":
                kind = "application/json"
                data = json.dumps(
                    dict(
                        live=meter.snapshot(),
                        seconds=time.monotonic() - meter.start,
                        history=history(path),
                    ),
                    allow_nan=False,
                ).encode()
            else:
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Type", kind + "; charset=utf-8")
            self.send_header("Cache-Control", "no-store")
            self.send_header("X-Content-Type-Options", "nosniff")
            self.send_header(
                "Content-Security-Policy",
                "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'",
            )
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def log_message(self, *args):
            pass

    return ThreadingHTTPServer(("127.0.0.1", port), Handler)


def run(args):
    history(args.history)
    with (
        SessionMeter(args.gpu) as meter,
        server(args.port, args.history, meter) as http,
    ):
        print(f"Dashboard http://127.0.0.1:{http.server_port}", flush=True)
        try:
            http.serve_forever()
        except KeyboardInterrupt:
            pass
    return 0


PAGE = """<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>8DoTs · Local monitor</title>
<style>
*{box-sizing:border-box}body{margin:0;background:#f4f5ef;color:#143c37;font:16px/1.5 system-ui}
main{max-width:1150px;margin:auto;padding:4vw}header{background:#103932;color:white;border-radius:18px;padding:28px}
h1{margin:6px 0 20px;font-size:clamp(28px,4vw,44px);letter-spacing:-.045em}
h2{letter-spacing:-.03em;margin-bottom:4px}b{color:#9bf4c6;letter-spacing:.1em;font-size:13px}
#devices{display:flex;gap:12px;flex-wrap:wrap}article{flex:1;min-width:190px;overflow-wrap:anywhere;background:#214c45;border-radius:12px;padding:16px}
strong{display:block;font-size:24px}p{margin:6px 0 18px}section{overflow:auto;background:white;border-radius:14px}
table{width:100%;border-collapse:collapse;font-variant-numeric:tabular-nums}td,th{text-align:left;padding:13px;border-bottom:1px solid #dee6df;white-space:nowrap}
th{font-size:13px;color:#52716a}select{padding:8px;border-radius:6px;background:white;color:inherit;max-width:85%}
#compare{padding:15px;background:#dfebe0;border-radius:10px;margin-top:12px}
</style><main><header><b>8DoTs / LOCAL MONITOR</b><h1>Device energy</h1>
<p id="clock">Connecting…</p><div id="devices"></div></header>
<h2>Session history</h2><p>Local energy includes shared device activity. Unavailable readings remain unknown.</p>
<label>Workload <select id="filter"><option value="">All workloads</option></select></label>
<p id="compare"></p><section><table><thead><tr><th>Coverage</th><th>Started UTC</th><th>Task</th><th>Variant</th><th>Quality</th><th>Accuracy</th><th>Time</th><th>Tokens</th><th>Local J</th></tr></thead><tbody id="list"></tbody></table></section></main>
<script>
const el=id=>document.getElementById(id),fmt=(n,u='')=>n==null?'Unknown':n.toFixed(2)+u
let historyRows=[]
function draw(){
 const rows=historyRows.filter(r=>!el('filter').value||r.name===el('filter').value)
 el('list').replaceChildren()
 for(const r of rows){
  const tr=el('list').insertRow()
  const missing=[...(r.missing||[])]
  if(r.remote==='provider_energy_unavailable') missing.push('remote unknown')
  for (const v of [[r.coverage,...missing].join(' · ').replaceAll('_',' '),r.time.slice(0,19).replace('T',' '),r.name,r.variant,r.gate,r.accuracy==null?'Unknown':fmt(100*r.accuracy,'%'),fmt(r.seconds,' s'),r.tokens??'Unknown',fmt(r.energy)])tr.insertCell().textContent=v
 }
 const [a,b]=rows
 let message='Save a session with agent --history to see it here.'
 if(a) message='Use qualify-ai for reviewed energy comparisons. Session history does not verify power settings.'
 const match=['dataset','name','runtime','protocol','devices','models','scope','prompts','accuracy']
 if(b && a.status===0 && b.status===0 && a.gate==='PASS' && b.gate==='PASS' && a.models?.length && match.every(k=>a[k]!=null && JSON.stringify(a[k])===JSON.stringify(b[k]))){
 message='Latest minus previous · Time '+fmt(a.seconds-b.seconds,' s')+' · Energy comparison requires paired trials'
 }
 el('compare').textContent=message
}
el('filter').onchange=draw
async function refresh(){
 try{
 const data=await (await fetch('/data')).json()
 el('clock').textContent='Live · '+fmt(data.seconds,' s')+' since monitor start · Gross device counters'
 el('devices').replaceChildren()
 for(const [label,r] of Object.entries(data.live)){
 const card=document.createElement('article'),value=document.createElement('strong')
 value.textContent=r.sampled_j==null?fmt(r.joules,' J'):fmt(r.sampled_j,' J estimated · excluded')
 card.append(label,value,r.reason?r.reason.replaceAll('_',' '):r.source)
 el('devices').append(card)
 }
 historyRows=data.history
 const select=el('filter'),prev=select.value
 const names=[...new Set(historyRows.map(r=>r.name))]
 if(JSON.stringify(names)!==select.dataset.names){
 select.replaceChildren(new Option('All workloads',''),...names.map(n=>new Option(n,n)))
 select.dataset.names=JSON.stringify(names);select.value=prev
 }
 draw()
 }catch(e){el('clock').textContent='Disconnected · readings may be stale'}
 setTimeout(refresh,1000)
}
refresh()
</script></html>"""


if __name__ == "__main__":
    from .cli import main
    import sys

    raise SystemExit(main(["dashboard", *sys.argv[1:]]))
