from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def test_action_cache_key_includes_cpu_tier_and_age():
    action = (ROOT / "action.yml").read_text(encoding="utf-8")
    assert "cpu-" in action and "tier-" in action and "age" in action
    assert "Get-CimInstance Win32_Processor" in action
    assert "/proc/cpuinfo" in action
    assert "baseline-max-age-days" in action


def test_action_requires_pinned_hash_or_provenance_attestation():
    action = (ROOT / "action.yml").read_text(encoding="utf-8")
    assert "action-checksums.txt" in action
    assert "gh attestation verify" in action
    assert "pinned checksum" in action


def test_action_treats_cross_tier_refusal_as_warning_unless_strict():
    action = (ROOT / "action.yml").read_text(encoding="utf-8")
    assert "action=refuse" in action
    assert 'STRICT' in action
    assert "strict: true" in action


def test_dockerfile_does_not_claim_container_udev_works():
    dockerfile = (ROOT / "Dockerfile").read_text(encoding="utf-8")
    assert "99-dol8.rules /usr/local/share" not in dockerfile
    assert "bind-mounted read-only" in dockerfile
    assert "udev rules are intentionally NOT shipped" in dockerfile


def test_release_attests_binaries():
    release = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
    assert "attest-build-provenance" in release
    assert "attestations: write" in release


def test_action_selftest_fails_wasteful_fixture_against_saved_baseline():
    workflow = (ROOT / ".github" / "workflows" / "dol8-gate.yml").read_text(encoding="utf-8")
    job = workflow.split("  action-selftest:", 1)[1]

    assert "target: tests/baseline/old_project/main.py" in job
    assert "save-baseline: 'true'" in job
    assert "target: tests/baseline/new_project/main.py" in job
    assert job.count("baseline-key: dol8-action-selftest") >= 2
    assert job.count("version: source") == 2
    assert "id: gate-new" in job
    assert "continue-on-error: true" in job
    assert "block-on-estimate: 'true'" in job
    assert "steps.gate-new.outputs.gate-action" in job
    assert '"$GATE_ACTION" = "fail"' in job
    assert "steps.gate-new.outcome" in job
    assert '"$STEP_OUTCOME" = "failure"' in job
    assert '.gate.beyond_noise == true' in job
    assert ".gate.delta_pct > .gate.threshold_pct" in job
    assert "pass|advisory|no-baseline" in job
    assert "jq '.gate'" in job
    assert "exit 1" in job
    assert "test -s .dol8/baseline.json" in job
    assert "sha256sum .dol8/baseline.json" in job
    assert "cache-restore" in job
