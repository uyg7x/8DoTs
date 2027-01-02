from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def test_action_gate_uses_result_verdict():
    action = (ROOT / "action.yml").read_text(encoding="utf-8")
    assert ".gate.verdict" in action
    assert ".gate.beyond_noise" in action
    assert ".gate.delta_pct" in action
    assert ".gate.threshold_pct" in action
    assert "PASS|INCONCLUSIVE) action=pass" in action
    assert "REGRESSION) action=fail; code=1" in action
    assert "ADVISORY)" in action and "REFUSED)" in action
    assert "action=error; code=2" in action


def test_action_block_on_estimate_defaults_false_and_only_gates_clear_advisory_regressions():
    action = (ROOT / "action.yml").read_text(encoding="utf-8")
    block_input = action.split("  block-on-estimate:", 1)[1].split("  target-cov:", 1)[0]
    assert "default: 'false'" in block_input
    assert "BLOCK_ON_ESTIMATE" in action
    assert 'if [ "$BLOCK_ON_ESTIMATE" = "true" ]' in action
    assert "action=advisory" in action
    assert "::warning::dol8 reported an estimate-tier regression (ADVISORY)" in action
    assert "::error::dol8 reported an estimate-tier regression (ADVISORY)" in action
    assert "Estimate-tier result with no clear regression" in action
    assert 'STRICT' in action and 'code=3' in action


def test_report_schema_v2_preserves_gate_fields_for_action_jq_paths():
    from dol8.report import to_json

    gate = {
        "verdict": "ADVISORY",
        "reason": "confidence LOW below --min-confidence MEDIUM; advisory only, CI not blocked",
        "baseline_j": 10.0,
        "current_j": 20.0,
        "delta_pct": 100.0,
        "threshold_pct": 5.0,
        "beyond_noise": True,
    }
    payload = to_json(
        {
            "target": "workload.py",
            "cpu": "test-cpu",
            "backend": "test-backend",
            "scope": ["package"],
            "energy_basis": "net_of_idle_estimate",
            "source_confidence": "LOW",
            "valid": True,
            "partial": False,
            "returncode": 0,
            "energy_joules": 20.0,
            "gate": gate,
        }
    )
    assert payload["schema_version"] == 2
    assert payload["gate"] == gate
    assert payload["gate"]["verdict"] in {
        "PASS",
        "REGRESSION",
        "ADVISORY",
        "INCONCLUSIVE",
        "REFUSED",
    }
    for key in ("verdict", "beyond_noise", "delta_pct", "threshold_pct"):
        assert key in payload["gate"]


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
