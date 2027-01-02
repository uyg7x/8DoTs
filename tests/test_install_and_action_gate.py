from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def test_action_gate_uses_result_verdict():
    action = (ROOT / "action.yml").read_text(encoding="utf-8")
    assert ".gate.verdict" in action
    assert "REGRESSION) action=fail; code=1" in action
