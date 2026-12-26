#!/usr/bin/env python3
"""Download the pinned 8DoTs release, verify SHA-256, install for this user."""
import hashlib, os, platform, sys, tempfile, urllib.request
from pathlib import Path

VERSION = "v0.9.1"
BASE = f"https://github.com/uyg7x/8DoTs/releases/download/{VERSION}/"
ASSETS = {
    ("Linux", "amd64"): "dol8-linux-amd64",
    ("Darwin", "amd64"): "dol8-macos-amd64",
    ("Darwin", "arm64"): "dol8-macos-arm64",
    ("Windows", "amd64"): "dol8-windows-amd64.exe",
}

def install_path():
    if os.name == "nt":
        return Path(os.environ["LOCALAPPDATA"]) / "Programs" / "dol8" / "dol8.exe"
    return Path.home() / ".local" / "bin" / "dol8"

def get(name):
    with urllib.request.urlopen(BASE + name, timeout=60) as r:
        return r.read()

def main():
    machine = platform.machine().lower()
    arch = {"x86_64": "amd64", "amd64": "amd64", "arm64": "arm64", "aarch64": "arm64"}.get(machine)
    asset = ASSETS.get((platform.system(), arch))
    if not asset:
        sys.exit(f"No 8DoTs binary for {platform.system()} {machine}.")
    sums = dict(reversed(line.split()) for line in get("checksums.txt").decode().splitlines() if line.strip())
    data = get(asset)
    if hashlib.sha256(data).hexdigest() != sums.get(asset):
        sys.exit("Checksum mismatch. Nothing was installed.")
    dest = install_path()
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(data)
    dest.chmod(0o755)
    print(f"Installed 8DoTs {VERSION} to {dest}")

if __name__ == "__main__":
    main()
