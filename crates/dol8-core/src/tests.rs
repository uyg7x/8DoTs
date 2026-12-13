//! Tests run on ANY OS (the repo's existing philosophy): the wrap math and
//! statistics are pure functions; hardware tests are integration-only.

#[cfg(test)]
mod tests {
    use crate::backend::delta_uj;
    use crate::stats;

    // ---- from tests/test_rapl_math.py ----
    #[test]
    fn delta_simple() {
        assert_eq!(delta_uj(100, 250, 1000).unwrap(), 150);
    }
    #[test]
    fn delta_wraparound() {
        // synthetic: 900 -> 50 with max_range 1000  => 150 uJ = 0.00015 J
        assert_eq!(delta_uj(900, 50, 1000).unwrap(), 150);
    }
    #[test]
    fn delta_wraparound_refuses_without_range() {
        assert!(delta_uj(900, 50, 0).is_err()); // refuse to guess, like lib.rs
    }

    // ---- from tests/test_stats.py ----
    #[test]
    fn stats_empty() {
        let s = stats::compute_stats(&[]);
        assert_eq!(s.n, 0);
        assert_eq!(s.mean, 0.0);
    }
    #[test]
    fn iqr_rejects_single_wrecked_run() {
        // nine identical + one wrecked (the MAD==0 case that broke v0.2)
        let s = stats::compute_stats(&[
            10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 1000.0,
        ]);
        assert_eq!(s.n, 9);
        assert_eq!(s.samples, vec![10.0; 9]);
        assert_eq!(s.dropped, vec![1000.0]);
    }
    #[test]
    fn cov_confidence_ceiling() {
        // Tier E source with perfectly stable samples can never be EXACT
        assert_eq!(stats::classify_confidence(0.001, "LOW_PROXY"), "LOW");
        assert_eq!(stats::classify_confidence(0.001, "EXACT"), "EXACT");
        assert_eq!(stats::classify_confidence(0.5, "EXACT"), "LOW");
    }

    // ---- from tests/test_fail_closed.py ----
    #[test]
    fn all_zero_refuses() {
        let z = stats::compute_stats(&[0.0, 0.0, 0.0]);
        let v = stats::regression_verdict(&z, &z, 5.0, "MEDIUM", "EXACT");
        assert_eq!(v.gate_action, "refuse");
    }
    #[test]
    fn single_sample_refuses() {
        let a = stats::compute_stats(&[1.0]);
        let b = stats::compute_stats(&[1.0, 1.1]);
        let v = stats::regression_verdict(&a, &b, 5.0, "MEDIUM", "EXACT");
        assert_eq!(v.gate_action, "refuse");
    }
    #[test]
    fn inside_noise_band_is_inconclusive() {
        let a = stats::compute_stats(&[10.0, 10.1, 9.9, 10.0, 10.05]);
        let b = stats::compute_stats(&[10.2, 10.1, 10.3, 10.15, 10.25]);
        let v = stats::regression_verdict(&a, &b, 5.0, "MEDIUM", "EXACT");
        assert!(v.is_inconclusive);
        assert_eq!(v.gate_action, "pass"); // cannot claim regression inside 2-sigma
    }
    #[test]
    fn low_proxy_never_fails_ci() {
        let a = stats::compute_stats(&[100.0, 100.1, 99.9, 100.0, 100.2]);
        let b = stats::compute_stats(&[500.0, 500.2, 499.8, 500.1, 500.3]);
        let v = stats::regression_verdict(&a, &b, 5.0, "HIGH", "LOW_PROXY");
        assert_eq!(v.gate_action, "advisory"); // big delta but proxy source: advise, not fail
    }

    #[test]
    fn gate_fails_on_regression_beyond_threshold() {
        // The CI path: baseline from stable runs, current runs ~2x the mean,
        // low CoV -> MEDIUM confidence -> hard fail (exit 1 mapping in CLI).
        use crate::gate::GateBaseline;
        let b = GateBaseline {
            mean_j: 1.0,
            stdev_j: 0.01,
            runs: 5,
            tier: Some("D".into()),
            source: Some("nt-util-x-tdp".into()),
            threshold_pct: None,
            saved_at: None,
        };
        let cur = stats::compute_stats(&[2.0, 2.01, 1.99, 2.0, 2.02]);
        let v = crate::gate::evaluate(&b, &cur, 0.0001, "MEDIUM", "MEDIUM_PROXY");
        assert_eq!(v.gate_action, "fail");
    }

    // ---- gate baselines ----
    #[test]
    fn gate_refuses_zero_baseline() {
        use crate::gate::GateBaseline;
        let b = GateBaseline {
            mean_j: 0.0,
            stdev_j: 0.0,
            runs: 5,
            tier: Some("A".into()),
            source: Some("intel-rapl-sysfs".into()),
            threshold_pct: None,
            saved_at: None,
        };
        let cur = stats::compute_stats(&[10.0, 10.1, 9.9, 10.0, 10.2]);
        let v = crate::gate::evaluate(&b, &cur, 5.0, "MEDIUM", "EXACT");
        assert_eq!(v.gate_action, "refuse");
    }

    // ---- dependency advisor / compare-folders interaction ----
    #[test]
    fn missing_dependency_side_is_invalid_not_inconclusive() {
        let cmp = crate::compare::FolderComparison {
            old_samples: vec![],
            new_samples: vec![],
            tier: 'D',
            invalid: Some((
                "old",
                crate::deps::Diagnostic {
                    error_type: "ModuleNotFoundError".into(),
                    missing: "pandas".into(),
                    suggested_fix: "pip install pandas".into(),
                    fix_source: "pypi.org/project/pandas".into(),
                    confidence: "EXACT".into(),
                    suggestion: String::new(),
                },
            )),
        };
        let v = crate::compare::verdict_json(&cmp, 5.0, "MEDIUM", "MEDIUM_PROXY");
        assert_eq!(v["old"]["invalid"], "missing_dependency");
        assert_eq!(v["old"]["diagnostics"][0]["missing"], "pandas");
        assert_eq!(v["verdict"]["gate_action"], "refuse");
        assert_eq!(v["verdict"]["inconclusive"], false);
        assert_eq!(v["invalid"], "missing_dependency");
    }
}
