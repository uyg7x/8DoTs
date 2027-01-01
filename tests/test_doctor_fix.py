from types import SimpleNamespace

from dol8.doctor import (
    DoctorCheck,
    DoctorResult,
    apply_fixes,
    build_fixes,
)


def _failed_rapl_result():
    return DoctorResult([
        DoctorCheck("RAPL sysfs", "FAIL", "permission denied"),
        DoctorCheck("Counter movement", "SKIP", "requires readable RAPL counters"),
    ])


def test_ready_result_has_no_fixes():
    ready = DoctorResult([DoctorCheck("RAPL sysfs", "PASS", "ok")])
    assert build_fixes(ready, platform_name="linux", is_vm=False) == []


def test_linux_bare_metal_rapl_fix_plan(tmp_path):
    fixes = build_fixes(
        _failed_rapl_result(),
        platform_name="linux",
        powercap_dir=str(tmp_path),
        is_vm=False,
    )
    assert [fix.title for fix in fixes] == [
        "Install udev rule for RAPL access",
        "Add user to the powercap group",
    ]
    assert "/etc/udev/rules.d/99-dol8.rules" in fixes[0].command
    assert "udevadm trigger" in fixes[0].command
    assert "powercap" in fixes[1].command


def test_vm_gets_honest_manual_note_not_commands(tmp_path):
    fixes = build_fixes(
        _failed_rapl_result(),
        platform_name="linux",
        powercap_dir=str(tmp_path),
        is_vm=True,
    )
    assert len(fixes) == 1
    assert fixes[0].command is None
    assert "VM" in fixes[0].title


def test_missing_powercap_interface_is_manual(tmp_path):
    missing = tmp_path / "does-not-exist"
    fixes = build_fixes(
        _failed_rapl_result(),
        platform_name="linux",
        powercap_dir=str(missing),
        is_vm=False,
    )
    assert len(fixes) == 1
    assert fixes[0].command is None
    assert "not exposed" in fixes[0].title


def test_apply_fixes_runs_only_confirmed_commands(tmp_path):
    fixes = build_fixes(
        _failed_rapl_result(),
        platform_name="linux",
        powercap_dir=str(tmp_path),
        is_vm=False,
    )
    calls = []

    def fake_runner(command, shell, check):
        calls.append(command)
        return SimpleNamespace(returncode=0)

    applied, failed, skipped = apply_fixes(
        fixes, yes=False, confirm=lambda _title: True, runner=fake_runner
    )
    assert (applied, failed, skipped) == (2, 0, 0)
    assert len(calls) == 2


def test_apply_fixes_respects_declined_confirmation(tmp_path):
    fixes = build_fixes(
        _failed_rapl_result(),
        platform_name="linux",
        powercap_dir=str(tmp_path),
        is_vm=False,
    )
    applied, failed, skipped = apply_fixes(
        fixes, yes=False, confirm=lambda _title: False, runner=lambda *a, **k: SimpleNamespace(returncode=0)
    )
    assert (applied, failed, skipped) == (0, 0, 2)


def test_apply_fixes_reports_failures(tmp_path):
    fixes = build_fixes(
        _failed_rapl_result(),
        platform_name="linux",
        powercap_dir=str(tmp_path),
        is_vm=False,
    )
    applied, failed, skipped = apply_fixes(
        fixes, yes=True, runner=lambda *a, **k: SimpleNamespace(returncode=1)
    )
    assert (applied, failed, skipped) == (0, 2, 0)


def test_apply_fixes_dry_run_never_launches_runner(tmp_path):
    fixes = build_fixes(
        _failed_rapl_result(),
        platform_name="linux",
        powercap_dir=str(tmp_path),
        is_vm=False,
    )
    calls = []

    def fail_runner(*args, **kwargs):
        calls.append(args)
        raise AssertionError("dry-run must not execute commands")

    applied, failed, skipped = apply_fixes(
        fixes, yes=True, dry_run=True, runner=fail_runner
    )
    assert (applied, failed, skipped) == (0, 0, 2)
    assert calls == []


def test_udev_rule_command_validates_and_rolls_back(tmp_path):
    fixes = build_fixes(
        _failed_rapl_result(),
        platform_name="linux",
        powercap_dir=str(tmp_path),
        is_vm=False,
    )
    command = fixes[0].command
    assert "udevadm verify" in command
    assert "sudo install -m 0644" in command
    assert "sudo rm -f /etc/udev/rules.d/99-dol8.rules" in command
