
#[cfg(test)]
mod tests {
    use crate::backend::delta_uj;
    use crate::stats;

    #[test]
    fn delta_simple() {
        assert_eq!(delta_uj(100, 250, 1000).unwrap(), 150);
    }
    #[test]
    fn delta_wraparound() {
        assert_eq!(delta_uj(900, 50, 1000).unwrap(), 150);
    }
    #[test]
    fn delta_wraparound_refuses_without_range() {
        assert!(delta_uj(900, 50, 0).is_err());
    }

    #[test]
    fn stats_empty() {
        let s = stats::compute_stats(&[]);
        assert_eq!(s.n, 0);
        assert_eq!(s.mean, 0.0);
    }
    #[test]
    fn iqr_rejects_single_wrecked_run() {
        let s = stats::compute_stats(&[
            10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 1000.0,
        ]);
        assert_eq!(s.n, 9);
        assert_eq!(s.samples, vec![10.0; 9]);
        assert_eq!(s.dropped, vec![1000.0]);
    }
    #[test]
    fn cov_confidence_ceiling() {
        assert_eq!(stats::classify_confidence(0.001, "LOW_PROXY"), "LOW");
        assert_eq!(stats::classify_confidence(0.001, "EXACT"), "EXACT");
        assert_eq!(stats::classify_confidence(0.5, "EXACT"), "LOW");
    }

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
        assert_eq!(v.gate_action, "pass");
    }
    #[test]
    fn low_proxy_never_fails_ci() {
        let a = stats::compute_stats(&[100.0, 100.1, 99.9, 100.0, 100.2]);
        let b = stats::compute_stats(&[500.0, 500.2, 499.8, 500.1, 500.3]);
        let v = stats::regression_verdict(&a, &b, 5.0, "HIGH", "LOW_PROXY");
        assert_eq!(v.gate_action, "advisory");
    }

    #[test]
    fn gate_fails_on_regression_beyond_threshold() {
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
        let v = crate::compare::verdict_json(&cmp, 5.0, "MEDIUM", "MEDIUM_PROXY", false);
        assert_eq!(v["old"]["invalid"], "missing_dependency");
        assert_eq!(v["old"]["diagnostics"][0]["missing"], "pandas");
        assert_eq!(v["verdict"]["gate_action"], "refuse");
        assert_eq!(v["verdict"]["inconclusive"], false);
        assert_eq!(v["invalid"], "missing_dependency");
    }

    #[test]
    fn sequential_cov_target_met_after_enough_stable_runs() {
        // Two samples are too few even if they agree; the target needs min_runs.
        assert!(!stats::cov_target_met(&[10.0, 10.0], 3, 0.05));
        assert!(stats::cov_target_met(&[10.0, 10.02, 9.98], 3, 0.05));
        // A noisy series does not meet a tight target.
        assert!(!stats::cov_target_met(&[10.0, 14.0, 8.0], 3, 0.05));
        // All-zero data is invalid, never a "perfect" CoV.
        assert!(!stats::cov_target_met(&[0.0, 0.0, 0.0], 3, 0.05));
    }

    #[test]
    fn verdict_reports_effect_size_and_confidence_interval() {
        let a = stats::compute_stats(&[10.0, 10.1, 9.9, 10.0, 10.05]);
        let b = stats::compute_stats(&[15.0, 15.1, 14.9, 15.0, 15.05]);
        let v = stats::regression_verdict(&a, &b, 5.0, "MEDIUM", "EXACT");
        assert_eq!(v.gate_action, "fail");
        assert!(v.effect_size > 10.0, "large effect expected, got {}", v.effect_size);
        assert!(v.delta_ci95_low < v.delta && v.delta < v.delta_ci95_high);
        assert!((v.delta_ci95_high - v.delta_ci95_low) > 0.0);
    }

    #[test]
    fn sequential_verdict_marks_ci_as_nominal() {
        let cmp = crate::compare::FolderComparison {
            old_samples: vec![10.0, 10.1, 9.9, 10.0],
            new_samples: vec![10.0, 10.1, 9.9, 10.0],
            tier: 'A',
            invalid: None,
        };
        let sequential = crate::compare::verdict_json(&cmp, 5.0, "MEDIUM", "EXACT", true);
        assert_eq!(sequential["ci_nominal"], true);
        assert_eq!(sequential["verdict"]["ci_nominal"], true);
        assert!(sequential["verdict"]["ci_note"]
            .as_str()
            .unwrap()
            .contains("not adjusted for optional stopping"));
        let fixed = crate::compare::verdict_json(&cmp, 5.0, "MEDIUM", "EXACT", false);
        assert_eq!(fixed["ci_nominal"], false);
    }
}
