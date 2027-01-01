#!/usr/bin/env python3
"""Render Homebrew, Scoop, and winget manifests from a release checksums.txt.

Usage:
    python packaging/render.py --version 0.10.0 --checksums dist/checksums.txt --out-dir dist/packaging
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path
from typing import Dict

ASSET_KEYS = {
    "dol8-linux-amd64": "SHA256_LINUX_AMD64",
    "dol8-macos-arm64": "SHA256_MACOS_ARM64",
    "dol8-macos-amd64": "SHA256_MACOS_AMD64",
    "dol8-windows-amd64.exe": "SHA256_WINDOWS_AMD64",
}

TEMPLATES = {
    "dol8.rb": "homebrew/dol8.rb.in",
    "dol8-scoop.json": "scoop/dol8.json.in",
    "uyg7x.8DoTs.yaml": "winget/uyg7x.8DoTs.yaml.in",
}


def parse_checksums(text: str) -> Dict[str, str]:
    """Parse `sha256sum` output into {asset: lowercase hex digest}."""
    checksums: Dict[str, str] = {}
    for raw_line in text.splitlines():
        line = raw_line.strip()
        if not line:
            continue
        match = re.match(r"^([0-9a-fA-F]{64})\s+\*?(.+)$", line)
        if not match:
            raise ValueError("unparseable checksum line: {!r}".format(raw_line))
        digest, name = match.group(1).lower(), match.group(2).strip()
        checksums[name] = digest
    return checksums


def render(version: str, checksums: Dict[str, str], templates_dir: Path) -> Dict[str, str]:
    """Return {output filename: rendered text}."""
    version = version.lstrip("v")
    if not version:
        raise ValueError("version must not be empty")
    fields: Dict[str, str] = {"VERSION": version}
    missing = []
    for asset, key in ASSET_KEYS.items():
        digest = checksums.get(asset)
        if not digest:
            missing.append(asset)
        else:
            fields[key] = digest
    if missing:
        raise ValueError("checksums.txt is missing required assets: {}".format(", ".join(missing)))

    rendered: Dict[str, str] = {}
    for output_name, template_name in TEMPLATES.items():
        template = (templates_dir / template_name).read_text(encoding="utf-8")
        text = template
        for key, value in fields.items():
            text = text.replace("{{" + key + "}}", value)
        if "{{" in text:
            raise ValueError("unresolved placeholder in {}".format(template_name))
        rendered[output_name] = text
    return rendered


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", required=True, help="Release version (without leading v)")
    parser.add_argument("--checksums", required=True, help="Path to checksums.txt")
    parser.add_argument(
        "--templates-dir",
        default=str(Path(__file__).resolve().parent),
        help="Directory containing homebrew/, scoop/, winget/ templates",
    )
    parser.add_argument("--out-dir", required=True, help="Directory for rendered manifests")
    args = parser.parse_args(argv)

    checksums = parse_checksums(Path(args.checksums).read_text(encoding="utf-8"))
    files = render(args.version, checksums, Path(args.templates_dir))
    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    for name, text in files.items():
        target = out_dir / name
        target.write_text(text, encoding="utf-8", newline="\n")
        print("wrote {}".format(target))
    return 0


if __name__ == "__main__":
    sys.exit(main())
