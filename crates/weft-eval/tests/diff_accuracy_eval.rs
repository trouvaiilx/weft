use std::collections::BTreeSet;

use weft_eval::diff_accuracy::{
    run_diff_accuracy_corpus, AmbiguityCategory, AuxOracleKind, FacetLabel, ScenarioCategory,
};

const EXPECTED_SCENARIO_IDS: [&str; 41] = [
    "SC-A01", "SC-A02", "SC-A03", "SC-A04", "SC-A05", "SC-A06", "SC-B01", "SC-B02", "SC-B03",
    "SC-B04", "SC-C01", "SC-C02", "SC-C03", "SC-C04", "SC-C05", "SC-D01", "SC-D02", "SC-E01",
    "SC-E02", "SC-E03", "SC-F01", "SC-F02", "SC-F03", "SC-F04", "SC-G01", "SC-G02", "SC-G03",
    "SC-G04", "SC-H01", "SC-H02", "SC-H03", "SC-H04", "SC-H05", "SC-I01", "SC-I02", "SC-I03",
    "SC-I04", "SC-I05", "SC-I06", "SC-I07", "SC-I08",
];

#[test]
fn ground_truth_corpus_f1_and_auxiliary_oracles_meet_targets() {
    let report = run_diff_accuracy_corpus();
    println!("{}", report.format_summary());

    let observed_ids: Vec<&str> = report.scenarios.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(
        observed_ids, EXPECTED_SCENARIO_IDS,
        "corpus must execute all 41 ground-truth scenarios SC-A01..SC-I08"
    );

    // Every scenario must evaluate at least one ground-truth or predicted label pair.
    for s in &report.scenarios {
        assert!(
            s.ground_truth_pairs > 0,
            "scenario {} must have > 0 ground-truth pairs",
            s.id
        );
        assert_eq!(
            s.aux_oracles_passed,
            s.aux_oracles_total,
            "scenario {} failed auxiliary oracles: {:?}",
            s.id,
            s.aux_checks
                .iter()
                .filter(|c| !c.passed)
                .collect::<Vec<_>>()
        );
    }

    // Per-class TP/FP/FN/P/R/F1 emitted for all 7 SemanticFacet classes.
    let observed_classes: Vec<FacetLabel> = report.per_class.iter().map(|c| c.label).collect();
    assert_eq!(observed_classes, FacetLabel::ALL);

    let sum_class_tp: usize = report.per_class.iter().map(|c| c.tp).sum();
    let sum_class_fp: usize = report.per_class.iter().map(|c| c.fp).sum();
    let sum_class_fn: usize = report.per_class.iter().map(|c| c.fn_count).sum();
    assert_eq!(sum_class_tp, report.micro_tp);
    assert_eq!(sum_class_fp, report.micro_fp);
    assert_eq!(sum_class_fn, report.micro_fn);
    assert!(report.micro_tp > 0, "corpus must record true positives");

    for cls in &report.per_class {
        assert!(
            cls.tp + cls.fn_count > 0,
            "facet class {:?} must be covered in ground-truth corpus",
            cls.label
        );
        assert!(
            cls.f1 >= 0.85,
            "per-class F1 for {:?} dropped below 0.85: {:.4}",
            cls.label,
            cls.f1
        );
    }

    // Primary aggregate thresholds (`Diff-Accuracy-Evaluation.md` / Task 6 spec).
    assert!(
        report.micro_f1 >= 0.90,
        "micro-F1 must be >= 0.90, got {:.4}",
        report.micro_f1
    );
    assert!(
        report.conflict_flag.tp > 0 && report.conflict_flag.tn > 0,
        "conflict-flag evaluation must cover both positive and negative examples"
    );
    assert!(
        report.conflict_flag.f1 >= 0.85,
        "conflict-flag F1 must be >= 0.85, got {:.4}",
        report.conflict_flag.f1
    );

    // Ambiguity categories 1..=4 preserved and represented.
    let observed_amb: Vec<u8> = report.ambiguity_breakdown.iter().map(|a| a.code).collect();
    assert_eq!(observed_amb, vec![1, 2, 3, 4]);
    for amb in &report.ambiguity_breakdown {
        assert!(
            !amb.scenario_ids.is_empty(),
            "ambiguity category {:?} must tag at least one scenario",
            amb.category
        );
        assert_eq!(amb.aux_oracles_passed, amb.aux_oracles_total);
    }
    assert!(
        report.ambiguity_breakdown.iter().any(|a| a.category
            == AmbiguityCategory::LwwOverriddenConcurrentWrite
            && a.scenario_ids.iter().any(|id| id == "SC-C03")),
        "SC-C03 must be tagged with AmbiguityCategory 1"
    );
    assert!(
        report.ambiguity_breakdown.iter().any(|a| a.category
            == AmbiguityCategory::IntraWindowEditRevertCancellation
            && a.scenario_ids.iter().any(|id| id == "SC-C04")),
        "SC-C04 must be tagged with AmbiguityCategory 4"
    );

    // Category G (Stage 6d): document renames are scored against the document target.
    let category_g: Vec<_> = report
        .scenarios
        .iter()
        .filter(|s| s.category == ScenarioCategory::G)
        .collect();
    assert_eq!(category_g.len(), 4);
    for s in &category_g {
        assert_eq!(
            (s.tp, s.fp, s.fn_count),
            (s.ground_truth_pairs, 0, 0),
            "Category G scenario {} must detect its document rename exactly",
            s.id
        );
        assert_eq!(
            (s.conflict_fp, s.conflict_fn),
            (0, 0),
            "{} conflict flag",
            s.id
        );
    }
    for (amb, id) in [
        (AmbiguityCategory::LwwOverriddenConcurrentWrite, "SC-G02"),
        (
            AmbiguityCategory::IntraWindowEditRevertCancellation,
            "SC-G03",
        ),
    ] {
        assert!(
            report
                .ambiguity_breakdown
                .iter()
                .any(|a| a.category == amb && a.scenario_ids.iter().any(|s| s == id)),
            "{id} must be tagged with {amb:?}"
        );
    }
    // Category H (Stage 6e) and I (clashing edits) are `edit`, scored exactly, flag checked.
    for (category, count) in [(ScenarioCategory::H, 5), (ScenarioCategory::I, 8)] {
        let scenarios: Vec<_> = report
            .scenarios
            .iter()
            .filter(|s| s.category == category)
            .collect();
        assert_eq!(scenarios.len(), count, "{category:?}");
        for s in &scenarios {
            assert_eq!(
                (s.tp, s.fp, s.fn_count),
                (s.ground_truth_pairs, 0, 0),
                "scenario {} must detect its edits exactly",
                s.id
            );
            assert_eq!(
                (s.conflict_fp, s.conflict_fn),
                (0, 0),
                "{} conflict flag",
                s.id
            );
        }
    }

    assert_eq!(
        report.move_vs_anomaly_confusions, 0,
        "automatic rescue/cycle displacement must not be confused with Move"
    );

    // Auxiliary payload oracles across all required categories.
    assert!(report.aux_oracles_total > 0);
    assert_eq!(report.aux_oracles_passed, report.aux_oracles_total);
    assert_eq!(report.total_solo_local_nodes_leaked, 0);
    assert!(
        report.total_solo_local_nodes_excluded >= 1,
        "at least one solo local node must be excluded in SC-C01"
    );

    let covered_aux_kinds: BTreeSet<AuxOracleKind> = report
        .scenarios
        .iter()
        .flat_map(|s| s.aux_checks.iter().map(|c| c.kind))
        .collect();
    for required_kind in [
        AuxOracleKind::MovePath,
        AuxOracleKind::RenameTitle,
        AuxOracleKind::EditExcerpt,
        AuxOracleKind::RescuedPayload,
        AuxOracleKind::CycleResolvedPayload,
        AuxOracleKind::ContributorLabels,
        AuxOracleKind::RationaleStatus,
        AuxOracleKind::SoloLocalExclusion,
        AuxOracleKind::TombstoneContext,
        AuxOracleKind::DagBoundaryIsolation,
        AuxOracleKind::FormattingChanged,
        AuxOracleKind::Clashes,
    ] {
        assert!(
            covered_aux_kinds.contains(&required_kind),
            "missing auxiliary oracle coverage for {required_kind:?}"
        );
    }

    // Reproducibility: running corpus twice yields identical metrics.
    let second = run_diff_accuracy_corpus();
    assert_eq!(report.micro_tp, second.micro_tp);
    assert_eq!(report.micro_fp, second.micro_fp);
    assert_eq!(report.micro_fn, second.micro_fn);
    assert_eq!(report.conflict_flag, second.conflict_flag);
    assert_eq!(report.per_class, second.per_class);
}
