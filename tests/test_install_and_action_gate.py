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


def test_action_summary_table_uses_gate_result_fields_and_collapses_raw_output():
    action = (ROOT / "action.yml").read_text(encoding="utf-8")
    for header in (
        "Baseline energy (J)",
        "This run (J)",
        "Change (%)",
        "Threshold (%)",
        "Energy source tier",
        "Verdict",
    ):
        assert header in action
    for field in (".gate.baseline_j", ".gate.current_j", ".gate.delta_pct", ".gate.threshold_pct", ".gate.verdict"):
        assert field in action
    assert ".measurement.tier" in action and ".source_confidence" in action
    assert "write_gate_summary()" in action
    assert "jq -r --arg action" in action
    assert "<details>" in action and "<summary>Raw dol8 output</summary>" in action
    assert "normal run-to-run noise" in action


def test_action_pr_comment_documents_permissions_and_uses_rest_api():
    action = (ROOT / "action.yml").read_text(encoding="utf-8")
    example = (ROOT / "examples" / "dol8-action.yml").read_text(encoding="utf-8")
    assert "pr-comment:" in action
    assert "default: 'false'" in action
    assert "pull-requests: write" in action
    assert "issues/${PR_NUMBER}/comments" in action
    assert "--rawfile body" in action
    assert "pr-comment: 'true'" in example
    assert "pull-requests: write" in example
    assert "advisory" in action.split("gate-action:", 1)[1].split("baseline-saved:", 1)[0]
