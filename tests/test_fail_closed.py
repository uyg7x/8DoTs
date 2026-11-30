"""Fail-closed behavior tests: bad inputs must refuse, never pass.

Covers the FIXES.md Phase 2 contract:
  * empty / all-zero / single-sample inputs -> gate_action "refuse"
  * Tier B is never detected (engine has no IPMI implementation)

Run:

    python -m pytest tests/test_fail_closed.py -q
"""

import os
import sys

sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(__file__), "..")))

from dol8 import stats


def test_all_zero_refuses():
    z = stats.compute_stats([0.0] * 10)
    assert stats.regression_verdict(z, z, 5.0, "MEDIUM", "MEDIUM_PROXY").gate_action == "refuse"


def test_empty_refuses():
    e = stats.compute_stats([])
    assert stats.regression_verdict(e, e, 5.0, "MEDIUM", "EXACT").gate_action == "refuse"


def test_single_sample_refuses():
    s = stats.compute_stats([5.0])
    assert stats.regression_verdict(s, s, 5.0, "MEDIUM", "EXACT").gate_action == "refuse"


def test_tier_b_never_detected():
    from dol8.capabilities import get_current_tier
    assert get_current_tier().tier != "B"


if __name__ == "__main__":
    test_all_zero_refuses()
    test_empty_refuses()
    test_single_sample_refuses()
    test_tier_b_never_detected()
    print("all fail-closed checks passed")
