from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def test_action_gate_uses_result_verdict():
    action = (ROOT / "action.yml").read_text(encoding="utf-8")
    assert ".gate.verdict" in action
    assert "REGRESSION) action=fail; code=1" in action


def test_install_script_keeps_release_asset_name_for_checksum():
    script = (ROOT / "install.sh").read_text(encoding="utf-8")
    assert 'fetch "$base/$asset" "$tmp/$asset"' in script
    assert '"$tmp/dol8"' not in script


def test_url_profiler_counts_package_energy_once():
    script = (ROOT / "CheckUrl" / "URL_8DoTs.py").read_text(encoding="utf-8")
    assert "total_energy_joules(delta)" in script
    assert "sum(delta.values())" not in script
