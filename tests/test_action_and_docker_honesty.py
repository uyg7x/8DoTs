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
