#!/usr/bin/env python3
"""Small wrapper: doctor, measure one script, or compare two folders."""
import argparse, shutil, subprocess, sys
from install_dol8 import install_path

def find_dol8():
    local = install_path()
    exe = str(local) if local.exists() else shutil.which("dol8")
    if not exe:
        sys.exit("8DoTs is not installed. Run scripts/install_dol8.py first.")
    return exe

def main():
    p = argparse.ArgumentParser()
    p.add_argument("target", help="'doctor', a script, or the OLD folder")
    p.add_argument("new", nargs="?", help="the NEW folder (for comparison)")
    p.add_argument("--entry", default="main.py")
    p.add_argument("--runs", type=int, default=10)
    p.add_argument("--json", default="energy-result.json")
    a = p.parse_args()
    exe = find_dol8()
    if a.target == "doctor":
        cmd = [exe, "doctor"]
    elif a.new:
        cmd = [exe, "compare-folders", a.target, a.new, "--entry", a.entry,
               "--runs", str(a.runs), "--json", a.json]
    else:
        cmd = [exe, "run", a.target, "--runs", str(a.runs), "--json", a.json]
    code = subprocess.run(cmd).returncode
    print(f"8DoTs exit code: {code}")
    sys.exit(code)

if __name__ == "__main__":
    main()
