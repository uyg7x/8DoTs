from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def test_output_page_has_interactive_energy_demo():
    html = (ROOT / "docs" / "index.html").read_text(encoding="utf-8")
    script = (ROOT / "docs" / "script.js").read_text(encoding="utf-8")
    styles = (ROOT / "docs" / "styles.css").read_text(encoding="utf-8")

    assert "Same output, different cost" in html
    assert "Run old version" in html
    assert "Run new version" in html
    assert "Illustrative example, not a measurement." in html
    assert 'min="1" max="50"' in html
    assert 'min="1" max="30"' in html
    assert "13 J" in html and "26 J" in html

    assert "OLD_JOULES = 13" in script and "NEW_JOULES = 26" in script
    assert "Math.hypot" in script
    assert "prefers-reduced-motion" in script
    assert "INCONCLUSIVE" in script and "REGRESSION" in script and "PASS" in script
    assert "inside normal run-to-run noise" in script
    assert "energy-demo" in styles
    assert "prefers-reduced-motion: reduce" in styles
