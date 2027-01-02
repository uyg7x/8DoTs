import importlib.util
import json
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent


def _load_render():
    path = ROOT / "packaging" / "render.py"
    spec = importlib.util.spec_from_file_location("dol8_packaging_render", path)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


render = _load_render()

CHECKSUMS = "\n".join(
    "{}  {}".format(char * 64, asset)
    for char, asset in (
        ("a", "dol8-linux-amd64"),
        ("b", "dol8-macos-arm64"),
        ("c", "dol8-macos-amd64"),
        ("d", "dol8-windows-amd64.exe"),
    )
)


def test_parse_checksums_accepts_sha256sum_format():
    parsed = render.parse_checksums(CHECKSUMS + "\n")
    assert parsed["dol8-linux-amd64"] == "a" * 64
    assert parsed["dol8-windows-amd64.exe"] == "d" * 64


def test_parse_checksums_rejects_garbage():
    with pytest.raises(ValueError):
        render.parse_checksums("not a checksum line")


def test_render_replaces_placeholders_and_emits_valid_json():
    files = render.render("0.10.2", render.parse_checksums(CHECKSUMS), ROOT / "packaging")
    assert set(files) == {"dol8.rb", "dol8-scoop.json", "uyg7x.8DoTs.yaml"}
    assert "{{" not in "".join(files.values())
    scoop = json.loads(files["dol8-scoop.json"])
    assert scoop["version"] == "0.10.2"
    assert scoop["architecture"]["64bit"]["hash"] == "d" * 64
    assert 'sha256 "' + "a" * 64 + '"' in files["dol8.rb"]
    assert "InstallerSha256: " + "d" * 64 in files["uyg7x.8DoTs.yaml"]


def test_render_requires_all_assets():
    partial = "{}  dol8-linux-amd64\n".format("a" * 64)
    with pytest.raises(ValueError, match="missing required assets"):
        render.render("0.10.2", render.parse_checksums(partial), ROOT / "packaging")


def test_render_strips_leading_v_from_version():
    files = render.render("v0.10.2", render.parse_checksums(CHECKSUMS), ROOT / "packaging")
    assert 'version "0.10.2"' in files["dol8.rb"]
