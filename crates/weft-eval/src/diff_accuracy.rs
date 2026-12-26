//! Ground-truth semantic diff accuracy corpus (`Categories A–I`, `SC-A01..SC-I08`),
//! multi-label `(target, FacetLabel)` micro-F1 scoring where the target is a section
//! (`NodeId`) or, for Category G, the document itself (`DiffDigest::document_rename`),
//! conflict-flag F1, ambiguity taxonomy (`1..=4`), and auxiliary payload oracles
//! (`Diff-Accuracy-Evaluation.md`, `TEST-038`, `TEST-051`, `TEST-057`). Category H (Stage 6e)
//! scores formatting changes on the same labels, with a `formatting_changed` oracle; Category I
//! (`TEST-075`) scores clashing edits, with an oracle for the words asked about.

mod clashes;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use automerge::sync::{State as SyncState, SyncDoc};
use automerge::transaction::{CommitOptions, Transactable};
use automerge::{ActorId, Author, AutoCommit, ChangeHash, ObjType, ReadDoc, ROOT};
use serde::{Deserialize, Serialize};
use weft_core::{
    BlockType, BodyBlock, CheckpointId, DiffDigest, DiffEntry, DocumentId, InMemoryStore,
    InlineMarks, InlineSpan, NodeId, ParentKind, RationaleStatus, SemanticFacet, SyncRoundHandler,
    WeftDocument, WeftService,
};

use crate::{sync_pair_fresh, SeededJitter};

/// Discrete semantic facet class in `DiffDigest` (`Diff-Accuracy-Evaluation.md` §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FacetLabel {
    Add,
    Delete,
    Rename,
    Edit,
    Move,
    Rescued,
    CycleResolved,
}

impl FacetLabel {
    /// All seven canonical semantic facet classes in display order.
    pub const ALL: [FacetLabel; 7] = [
        FacetLabel::Add,
        FacetLabel::Delete,
        FacetLabel::Rename,
        FacetLabel::Edit,
        FacetLabel::Move,
        FacetLabel::Rescued,
        FacetLabel::CycleResolved,
    ];

    /// Extracts the discrete `FacetLabel` tag from a `SemanticFacet`.
    pub fn from_semantic_facet(facet: &SemanticFacet) -> Self {
        match facet {
            SemanticFacet::Add => Self::Add,
            SemanticFacet::Delete => Self::Delete,
            SemanticFacet::Rename { .. } => Self::Rename,
            SemanticFacet::Edit { .. } => Self::Edit,
            SemanticFacet::Move { .. } => Self::Move,
            SemanticFacet::Rescued { .. } => Self::Rescued,
            SemanticFacet::CycleResolved { .. } => Self::CycleResolved,
        }
    }

    /// Short human-readable label for tables.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Add => "Add",
            Self::Delete => "Delete",
            Self::Rename => "Rename",
            Self::Edit => "Edit",
            Self::Move => "Move",
            Self::Rescued => "Rescued",
            Self::CycleResolved => "CycleResolved",
        }
    }
}

/// Ground-truth scenario category (`Diff-Accuracy-Evaluation.md` §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ScenarioCategory {
    A,
    B,
    C,
    D,
    E,
    F,
    /// Stage 6d document-level renames (`FR-033`).
    G,
    /// Stage 6e formatting changes in section bodies (`FR-036`).
    H,
    /// Words two people changed at once (`FR-053`).
    I,
}

/// Inherent semantic ambiguity category (`Diff-Accuracy-Evaluation.md` §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AmbiguityCategory {
    /// Category 1: LWW-overridden concurrent scalar write (`T_before == T_after`).
    LwwOverriddenConcurrentWrite = 1,
    /// Category 2: Automatic rescue / cycle displacement vs. explicit move.
    AutomaticRescueOrCycleDisplacementVsExplicitMove = 2,
    /// Category 3: Cascade tombstone vs. concurrent rescue (`AC-008` vs. `AC-023` & `SC-E03`).
    CascadeTombstoneVsConcurrentRescue = 3,
    /// Category 4: Intra-window edit-and-revert cancellation.
    IntraWindowEditRevertCancellation = 4,
}

impl AmbiguityCategory {
    /// All four canonical ambiguity categories in numeric order `1..=4`.
    pub const ALL: [AmbiguityCategory; 4] = [
        AmbiguityCategory::LwwOverriddenConcurrentWrite,
        AmbiguityCategory::AutomaticRescueOrCycleDisplacementVsExplicitMove,
        AmbiguityCategory::CascadeTombstoneVsConcurrentRescue,
        AmbiguityCategory::IntraWindowEditRevertCancellation,
    ];

    /// Numeric identifier `1..=4`.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Concise title matching `Diff-Accuracy-Evaluation.md` §4.
    pub const fn title(self) -> &'static str {
        match self {
            Self::LwwOverriddenConcurrentWrite => "LWW-Overridden Concurrent Write",
            Self::AutomaticRescueOrCycleDisplacementVsExplicitMove => {
                "Automatic Rescue/Cycle vs. Explicit Move"
            }
            Self::CascadeTombstoneVsConcurrentRescue => "Cascade Tombstone vs. Concurrent Rescue",
            Self::IntraWindowEditRevertCancellation => "Intra-Window Edit-and-Revert Cancellation",
        }
    }
}

/// Category of auxiliary payload or exclusion oracle checked alongside `(NodeId, FacetLabel)` matching.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AuxOracleKind {
    MovePath,
    RenameTitle,
    EditExcerpt,
    RescuedPayload,
    CycleResolvedPayload,
    ContributorLabels,
    RationaleStatus,
    SoloLocalExclusion,
    TombstoneContext,
    DagBoundaryIsolation,
    /// `SemanticFacet::Edit::formatting_changed` (Stage 6e, `FR-036`).
    FormattingChanged,
    /// `DiffEntry::clashes` (`FR-053`).
    Clashes,
}

/// Result of a single auxiliary payload or exclusion assertion inside a scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuxOracleCheck {
    pub kind: AuxOracleKind,
    pub description: String,
    pub passed: bool,
    pub detail: Option<String>,
}

/// Per-class precision, recall, F1, and raw counts for a single `FacetLabel`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClassMetrics {
    pub label: FacetLabel,
    pub tp: usize,
    pub fp: usize,
    pub fn_count: usize,
    pub precision: f64,
    pub recall: f64,
    pub f1: f64,
}

/// Binary classification metrics for `DiffEntry::is_compound_or_conflict`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConflictFlagMetrics {
    pub tp: usize,
    pub fp: usize,
    pub fn_count: usize,
    pub tn: usize,
    pub precision: f64,
    pub recall: f64,
    pub f1: f64,
    pub accuracy: f64,
}

/// Breakdown of metrics across scenarios tagged with a given `AmbiguityCategory`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AmbiguityMetrics {
    pub category: AmbiguityCategory,
    pub code: u8,
    pub scenario_ids: Vec<String>,
    pub tp: usize,
    pub fp: usize,
    pub fn_count: usize,
    pub precision: f64,
    pub recall: f64,
    pub f1: f64,
    pub conflict_tp: usize,
    pub conflict_fp: usize,
    pub conflict_fn: usize,
    pub conflict_tn: usize,
    pub conflict_f1: f64,
    pub move_vs_anomaly_confusions: usize,
    pub aux_oracles_passed: usize,
    pub aux_oracles_total: usize,
}

/// Per-scenario execution outcome and exact TP/FP/FN counts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioOutcome {
    pub id: String,
    pub category: ScenarioCategory,
    pub name: String,
    pub ambiguity_categories: Vec<AmbiguityCategory>,
    pub tp: usize,
    pub fp: usize,
    pub fn_count: usize,
    pub precision: f64,
    pub recall: f64,
    pub f1: f64,
    pub conflict_tp: usize,
    pub conflict_fp: usize,
    pub conflict_fn: usize,
    pub conflict_tn: usize,
    pub solo_local_nodes_expected: usize,
    pub solo_local_nodes_excluded: usize,
    pub aux_checks: Vec<AuxOracleCheck>,
    pub aux_oracles_passed: usize,
    pub aux_oracles_total: usize,
    pub move_vs_anomaly_confusions: usize,
    pub ground_truth_pairs: usize,
    pub predicted_pairs: usize,
}

/// Raw confusion cell `(expected_label, predicted_label) -> count`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfusionEntry {
    pub expected: Option<FacetLabel>,
    pub predicted: Option<FacetLabel>,
    pub count: usize,
}

/// Aggregate evaluation report emitted by `run_diff_accuracy_corpus()`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiffAccuracyReport {
    pub scenarios: Vec<ScenarioOutcome>,
    pub per_class: Vec<ClassMetrics>,
    pub micro_tp: usize,
    pub micro_fp: usize,
    pub micro_fn: usize,
    pub micro_precision: f64,
    pub micro_recall: f64,
    pub micro_f1: f64,
    pub conflict_flag: ConflictFlagMetrics,
    pub ambiguity_breakdown: Vec<AmbiguityMetrics>,
    pub confusion_matrix: Vec<ConfusionEntry>,
    pub move_vs_anomaly_confusions: usize,
    pub total_solo_local_nodes_excluded: usize,
    pub total_solo_local_nodes_leaked: usize,
    pub aux_oracles_passed: usize,
    pub aux_oracles_total: usize,
}

impl DiffAccuracyReport {
    /// Formats a human-readable diagnostic summary of all scenarios, per-class metrics,
    /// micro-F1, conflict-flag F1, ambiguity categories, and auxiliary payload oracles.
    pub fn format_summary(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "=== Weft Diff Accuracy Corpus Report (SC-A01..SC-I08) ==="
        );
        let _ = writeln!(
            out,
            "Scenarios: {} | Micro-P: {:.4} | Micro-R: {:.4} | Micro-F1: {:.4} (TP={}, FP={}, FN={})",
            self.scenarios.len(),
            self.micro_precision,
            self.micro_recall,
            self.micro_f1,
            self.micro_tp,
            self.micro_fp,
            self.micro_fn
        );
        let _ = writeln!(
            out,
            "Conflict-Flag: P={:.4} | R={:.4} | F1={:.4} | Acc={:.4} (TP={}, FP={}, FN={}, TN={})",
            self.conflict_flag.precision,
            self.conflict_flag.recall,
            self.conflict_flag.f1,
            self.conflict_flag.accuracy,
            self.conflict_flag.tp,
            self.conflict_flag.fp,
            self.conflict_flag.fn_count,
            self.conflict_flag.tn
        );
        let _ = writeln!(
            out,
            "Auxiliary Oracles: {}/{} passed | Solo Local Excluded: {} (Leaked: {}) | Move-vs-Anomaly Confusions: {}",
            self.aux_oracles_passed,
            self.aux_oracles_total,
            self.total_solo_local_nodes_excluded,
            self.total_solo_local_nodes_leaked,
            self.move_vs_anomaly_confusions
        );

        let _ = writeln!(out, "\n-- Per-Class Metrics --");
        let _ = writeln!(
            out,
            "{:<15} {:>4} {:>4} {:>4} {:>8} {:>8} {:>8}",
            "Class", "TP", "FP", "FN", "Prec", "Rec", "F1"
        );
        for c in &self.per_class {
            let _ = writeln!(
                out,
                "{:<15} {:>4} {:>4} {:>4} {:>8.4} {:>8.4} {:>8.4}",
                c.label.as_str(),
                c.tp,
                c.fp,
                c.fn_count,
                c.precision,
                c.recall,
                c.f1
            );
        }

        let _ = writeln!(out, "\n-- Ambiguity Categories (1..=4) --");
        for a in &self.ambiguity_breakdown {
            let _ = writeln!(
                out,
                "Cat {} ({}): scenarios={:?} | F1={:.4} (TP={}, FP={}, FN={}) | Conflict-F1={:.4} | Aux={}/{} | Move/AnomalyConf={}",
                a.code,
                a.category.title(),
                a.scenario_ids,
                a.f1,
                a.tp,
                a.fp,
                a.fn_count,
                a.conflict_f1,
                a.aux_oracles_passed,
                a.aux_oracles_total,
                a.move_vs_anomaly_confusions
            );
        }

        let _ = writeln!(out, "\n-- Scenario Breakdown --");
        for s in &self.scenarios {
            let _ = writeln!(
                out,
                "{:<7} {:<44} TP={:>2} FP={:>2} FN={:>2} F1={:.4} Conf(TP={},FP={},FN={},TN={}) Aux={}/{}",
                s.id,
                s.name,
                s.tp,
                s.fp,
                s.fn_count,
                s.f1,
                s.conflict_tp,
                s.conflict_fp,
                s.conflict_fn,
                s.conflict_tn,
                s.aux_oracles_passed,
                s.aux_oracles_total
            );
        }

        out
    }
}

/// Executes all 41 ground-truth scenarios (`SC-A01..SC-I08`) against `weft-core` and computes
/// honest `(target, FacetLabel)` precision, recall, F1, conflict-flag F1, ambiguity breakdown,
/// and auxiliary payload oracle results.
pub fn run_diff_accuracy_corpus() -> DiffAccuracyReport {
    let node_specs = vec![
        scenario_a01_isolated_add(),
        scenario_a02_delete_leaf_and_subtree(),
        scenario_a03_isolated_rename(),
        scenario_a04_multiline_edit(),
        scenario_a05_cross_parent_move(),
        scenario_a06_sibling_reorder(),
        scenario_b01_add_then_rename(),
        scenario_b02_add_edit_move(),
        scenario_b03_rename_edit_move(),
        scenario_b04_add_edit_delete_transient(),
        scenario_c01_local_remote_conflict_and_solo_exclusion(),
        scenario_c02_concurrent_move_and_edit(),
        scenario_c03_concurrent_lww_overridden_rename(),
        scenario_c04_edit_and_revert_cancellation(),
        scenario_c05_skewed_timestamps(),
        scenario_d01_two_node_cycle(),
        scenario_d02_three_node_cycle(),
        scenario_e01_delete_parent_rescues_new_child(),
        scenario_e02_delete_parent_rescues_moved_child(),
        scenario_e03_delete_subtree_vs_move_preexisting_child(),
        scenario_f01_checkpoint_subset_intersection(),
        scenario_f02_no_checkpoint_not_provided(),
        scenario_f03_unmapped_actor_with_opaque_author(),
        scenario_f04_duplicate_sam_disambiguation(),
    ];
    let formatting_specs = vec![
        scenario_h01_bold_a_word(),
        scenario_h02_heading_and_list_indent(),
        scenario_h03_text_and_formatting_in_one_window(),
        scenario_h04_concurrent_formatting_by_two_peers(),
        scenario_h05_first_formatting_of_a_plain_body(),
    ];
    let mut specs: Vec<CorpusSpec> = node_specs.into_iter().map(CorpusSpec::from).collect();
    specs.extend([
        scenario_g01_isolated_remote_document_rename(),
        scenario_g02_concurrent_lww_overridden_document_rename(),
        scenario_g03_document_rename_and_revert(),
        scenario_g04_document_rename_with_rationale_and_section_edit(),
    ]);
    specs.extend(formatting_specs.into_iter().map(CorpusSpec::from));
    specs.extend(clashes::scenarios().into_iter().map(CorpusSpec::from));

    evaluate_corpus(specs)
}

/// What a ground-truth or predicted label is about: the document itself (`FR-033`) or a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum ScoreTarget {
    Document,
    Node(NodeId),
}

/// A scenario plus its document-level expectations (empty for Categories A–F).
struct CorpusSpec {
    eval: ScenarioEvaluation,
    doc_ground_truth: BTreeSet<FacetLabel>,
    expected_doc_conflict: Option<bool>,
}

impl From<ScenarioEvaluation> for CorpusSpec {
    fn from(eval: ScenarioEvaluation) -> Self {
        Self {
            eval,
            doc_ground_truth: BTreeSet::new(),
            expected_doc_conflict: None,
        }
    }
}

struct ScenarioEvaluation {
    id: &'static str,
    category: ScenarioCategory,
    name: &'static str,
    ambiguity_categories: Vec<AmbiguityCategory>,
    digest: DiffDigest,
    ground_truth: BTreeSet<(NodeId, FacetLabel)>,
    expected_conflicts: BTreeMap<NodeId, bool>,
    expected_solo_excluded: usize,
    solo_node_ids: Vec<NodeId>,
    aux_checks: Vec<AuxOracleCheck>,
}

fn evaluate_corpus(specs: Vec<CorpusSpec>) -> DiffAccuracyReport {
    let mut scenarios = Vec::with_capacity(specs.len());
    let mut class_counts: BTreeMap<FacetLabel, (usize, usize, usize)> = FacetLabel::ALL
        .iter()
        .map(|&l| (l, (0usize, 0usize, 0usize)))
        .collect();
    let mut confusion_counts: BTreeMap<(Option<FacetLabel>, Option<FacetLabel>), usize> =
        BTreeMap::new();

    let mut micro_tp = 0usize;
    let mut micro_fp = 0usize;
    let mut micro_fn = 0usize;
    let mut conflict_tp = 0usize;
    let mut conflict_fp = 0usize;
    let mut conflict_fn = 0usize;
    let mut conflict_tn = 0usize;
    let mut total_move_vs_anomaly = 0usize;
    let mut total_solo_excluded = 0usize;
    let mut total_solo_leaked = 0usize;
    let mut total_aux_passed = 0usize;
    let mut total_aux_total = 0usize;

    let mut ambiguity_accum: BTreeMap<AmbiguityCategory, AmbiguityAccum> = AmbiguityCategory::ALL
        .iter()
        .map(|&c| (c, AmbiguityAccum::default()))
        .collect();

    for corpus_spec in specs {
        let CorpusSpec {
            eval: mut spec,
            doc_ground_truth,
            expected_doc_conflict,
        } = corpus_spec;
        let predicted = extract_predicted_pairs(&spec.digest);
        let ground_truth: BTreeSet<(ScoreTarget, FacetLabel)> = spec
            .ground_truth
            .iter()
            .map(|&(node_id, label)| (ScoreTarget::Node(node_id), label))
            .chain(
                doc_ground_truth
                    .iter()
                    .map(|&label| (ScoreTarget::Document, label)),
            )
            .collect();

        let tp_pairs: BTreeSet<(ScoreTarget, FacetLabel)> =
            predicted.intersection(&ground_truth).copied().collect();
        let fp_pairs: BTreeSet<(ScoreTarget, FacetLabel)> =
            predicted.difference(&ground_truth).copied().collect();
        let fn_pairs: BTreeSet<(ScoreTarget, FacetLabel)> =
            ground_truth.difference(&predicted).copied().collect();

        let tp = tp_pairs.len();
        let fp = fp_pairs.len();
        let fn_count = fn_pairs.len();
        let (precision, recall, f1) = compute_prf(tp, fp, fn_count);

        for &(_, label) in &tp_pairs {
            class_counts.get_mut(&label).expect("class").0 += 1;
        }
        for &(_, label) in &fp_pairs {
            class_counts.get_mut(&label).expect("class").1 += 1;
        }
        for &(_, label) in &fn_pairs {
            class_counts.get_mut(&label).expect("class").2 += 1;
        }

        let scenario_move_vs_anomaly =
            accumulate_node_confusions(&ground_truth, &predicted, &mut confusion_counts);

        let (c_tp, c_fp, c_fn, c_tn) = score_conflict_flags(
            &spec.digest,
            &spec.expected_conflicts,
            expected_doc_conflict,
        );

        let leaked = spec
            .solo_node_ids
            .iter()
            .filter(|id| spec.digest.entries.iter().any(|e| e.node_id == **id))
            .count();
        if !spec.solo_node_ids.is_empty() || spec.expected_solo_excluded > 0 {
            let solo_ok =
                leaked == 0 && spec.digest.solo_local_nodes_excluded == spec.expected_solo_excluded;
            spec.aux_checks.push(AuxOracleCheck {
                kind: AuxOracleKind::SoloLocalExclusion,
                description: format!(
                    "{} solo local exclusion count and zero leaked entries",
                    spec.id
                ),
                passed: solo_ok,
                detail: (!solo_ok).then(|| {
                    format!(
                        "expected excluded={}, actual={}, leaked={}",
                        spec.expected_solo_excluded, spec.digest.solo_local_nodes_excluded, leaked
                    )
                }),
            });
        }

        let aux_oracles_total = spec.aux_checks.len();
        let aux_oracles_passed = spec.aux_checks.iter().filter(|c| c.passed).count();

        micro_tp += tp;
        micro_fp += fp;
        micro_fn += fn_count;
        conflict_tp += c_tp;
        conflict_fp += c_fp;
        conflict_fn += c_fn;
        conflict_tn += c_tn;
        total_move_vs_anomaly += scenario_move_vs_anomaly;
        total_solo_excluded += spec.digest.solo_local_nodes_excluded;
        total_solo_leaked += leaked;
        total_aux_passed += aux_oracles_passed;
        total_aux_total += aux_oracles_total;

        for &amb in &spec.ambiguity_categories {
            let acc = ambiguity_accum.get_mut(&amb).expect("ambiguity cat");
            acc.scenario_ids.push(spec.id.to_string());
            acc.tp += tp;
            acc.fp += fp;
            acc.fn_count += fn_count;
            acc.conflict_tp += c_tp;
            acc.conflict_fp += c_fp;
            acc.conflict_fn += c_fn;
            acc.conflict_tn += c_tn;
            acc.move_vs_anomaly += scenario_move_vs_anomaly;
            acc.aux_passed += aux_oracles_passed;
            acc.aux_total += aux_oracles_total;
        }

        scenarios.push(ScenarioOutcome {
            id: spec.id.to_string(),
            category: spec.category,
            name: spec.name.to_string(),
            ambiguity_categories: spec.ambiguity_categories,
            tp,
            fp,
            fn_count,
            precision,
            recall,
            f1,
            conflict_tp: c_tp,
            conflict_fp: c_fp,
            conflict_fn: c_fn,
            conflict_tn: c_tn,
            solo_local_nodes_expected: spec.expected_solo_excluded,
            solo_local_nodes_excluded: spec.digest.solo_local_nodes_excluded,
            aux_checks: spec.aux_checks,
            aux_oracles_passed,
            aux_oracles_total,
            move_vs_anomaly_confusions: scenario_move_vs_anomaly,
            ground_truth_pairs: ground_truth.len(),
            predicted_pairs: predicted.len(),
        });
    }

    let per_class = FacetLabel::ALL
        .iter()
        .map(|&label| {
            let (tp, fp, fn_count) = class_counts[&label];
            let (precision, recall, f1) = compute_prf(tp, fp, fn_count);
            ClassMetrics {
                label,
                tp,
                fp,
                fn_count,
                precision,
                recall,
                f1,
            }
        })
        .collect();

    let (micro_precision, micro_recall, micro_f1) = compute_prf(micro_tp, micro_fp, micro_fn);
    let (c_prec, c_rec, c_f1) = compute_prf(conflict_tp, conflict_fp, conflict_fn);
    let c_total = conflict_tp + conflict_fp + conflict_fn + conflict_tn;
    let c_acc = if c_total == 0 {
        1.0
    } else {
        (conflict_tp + conflict_tn) as f64 / c_total as f64
    };

    let ambiguity_breakdown = AmbiguityCategory::ALL
        .iter()
        .map(|&category| {
            let acc = &ambiguity_accum[&category];
            let (precision, recall, f1) = compute_prf(acc.tp, acc.fp, acc.fn_count);
            let (_, _, conflict_f1) =
                compute_prf(acc.conflict_tp, acc.conflict_fp, acc.conflict_fn);
            AmbiguityMetrics {
                category,
                code: category.code(),
                scenario_ids: acc.scenario_ids.clone(),
                tp: acc.tp,
                fp: acc.fp,
                fn_count: acc.fn_count,
                precision,
                recall,
                f1,
                conflict_tp: acc.conflict_tp,
                conflict_fp: acc.conflict_fp,
                conflict_fn: acc.conflict_fn,
                conflict_tn: acc.conflict_tn,
                conflict_f1,
                move_vs_anomaly_confusions: acc.move_vs_anomaly,
                aux_oracles_passed: acc.aux_passed,
                aux_oracles_total: acc.aux_total,
            }
        })
        .collect();

    let confusion_matrix = confusion_counts
        .into_iter()
        .map(|((expected, predicted), count)| ConfusionEntry {
            expected,
            predicted,
            count,
        })
        .collect();

    DiffAccuracyReport {
        scenarios,
        per_class,
        micro_tp,
        micro_fp,
        micro_fn,
        micro_precision,
        micro_recall,
        micro_f1,
        conflict_flag: ConflictFlagMetrics {
            tp: conflict_tp,
            fp: conflict_fp,
            fn_count: conflict_fn,
            tn: conflict_tn,
            precision: c_prec,
            recall: c_rec,
            f1: c_f1,
            accuracy: c_acc,
        },
        ambiguity_breakdown,
        confusion_matrix,
        move_vs_anomaly_confusions: total_move_vs_anomaly,
        total_solo_local_nodes_excluded: total_solo_excluded,
        total_solo_local_nodes_leaked: total_solo_leaked,
        aux_oracles_passed: total_aux_passed,
        aux_oracles_total: total_aux_total,
    }
}

#[derive(Default)]
struct AmbiguityAccum {
    scenario_ids: Vec<String>,
    tp: usize,
    fp: usize,
    fn_count: usize,
    conflict_tp: usize,
    conflict_fp: usize,
    conflict_fn: usize,
    conflict_tn: usize,
    move_vs_anomaly: usize,
    aux_passed: usize,
    aux_total: usize,
}

fn extract_predicted_pairs(digest: &DiffDigest) -> BTreeSet<(ScoreTarget, FacetLabel)> {
    let mut predicted = BTreeSet::new();
    for entry in &digest.entries {
        for facet in &entry.facets {
            predicted.insert((
                ScoreTarget::Node(entry.node_id),
                FacetLabel::from_semantic_facet(facet),
            ));
        }
    }
    if digest.document_rename.is_some() {
        predicted.insert((ScoreTarget::Document, FacetLabel::Rename));
    }
    predicted
}

fn compute_prf(tp: usize, fp: usize, fn_count: usize) -> (f64, f64, f64) {
    if tp == 0 && fp == 0 && fn_count == 0 {
        return (1.0, 1.0, 1.0);
    }
    let precision = if tp + fp == 0 {
        0.0
    } else {
        tp as f64 / (tp + fp) as f64
    };
    let recall = if tp + fn_count == 0 {
        0.0
    } else {
        tp as f64 / (tp + fn_count) as f64
    };
    let f1 = if precision + recall == 0.0 {
        0.0
    } else {
        2.0 * precision * recall / (precision + recall)
    };
    (precision, recall, f1)
}

fn score_conflict_flags(
    digest: &DiffDigest,
    expected_conflicts: &BTreeMap<NodeId, bool>,
    expected_doc_conflict: Option<bool>,
) -> (usize, usize, usize, usize) {
    let mut candidates: BTreeSet<ScoreTarget> = expected_conflicts
        .keys()
        .map(|&id| ScoreTarget::Node(id))
        .collect();
    for entry in &digest.entries {
        candidates.insert(ScoreTarget::Node(entry.node_id));
    }
    if expected_doc_conflict.is_some() || digest.document_rename.is_some() {
        candidates.insert(ScoreTarget::Document);
    }

    let mut tp = 0usize;
    let mut fp = 0usize;
    let mut fn_count = 0usize;
    let mut tn = 0usize;

    for target in candidates {
        let (expected, actual) = match target {
            ScoreTarget::Document => (
                expected_doc_conflict.unwrap_or(false),
                digest
                    .document_rename
                    .as_ref()
                    .is_some_and(|d| d.is_conflict),
            ),
            ScoreTarget::Node(node_id) => (
                expected_conflicts.get(&node_id).copied().unwrap_or(false),
                digest
                    .entries
                    .iter()
                    .find(|e| e.node_id == node_id)
                    .is_some_and(|e| e.is_compound_or_conflict),
            ),
        };
        match (actual, expected) {
            (true, true) => tp += 1,
            (true, false) => fp += 1,
            (false, true) => fn_count += 1,
            (false, false) => tn += 1,
        }
    }

    (tp, fp, fn_count, tn)
}

fn accumulate_node_confusions<T: Ord + Copy>(
    ground_truth: &BTreeSet<(T, FacetLabel)>,
    predicted: &BTreeSet<(T, FacetLabel)>,
    counts: &mut BTreeMap<(Option<FacetLabel>, Option<FacetLabel>), usize>,
) -> usize {
    let mut gt_by_node: BTreeMap<T, BTreeSet<FacetLabel>> = BTreeMap::new();
    let mut pred_by_node: BTreeMap<T, BTreeSet<FacetLabel>> = BTreeMap::new();
    let mut all_nodes = BTreeSet::new();

    for &(nid, lbl) in ground_truth {
        gt_by_node.entry(nid).or_default().insert(lbl);
        all_nodes.insert(nid);
    }
    for &(nid, lbl) in predicted {
        pred_by_node.entry(nid).or_default().insert(lbl);
        all_nodes.insert(nid);
    }

    let mut move_vs_anomaly = 0usize;
    for nid in all_nodes {
        let gt = gt_by_node.remove(&nid).unwrap_or_default();
        let pred = pred_by_node.remove(&nid).unwrap_or_default();

        for &lbl in gt.intersection(&pred) {
            *counts.entry((Some(lbl), Some(lbl))).or_insert(0) += 1;
        }

        let missed: Vec<FacetLabel> = gt.difference(&pred).copied().collect();
        let extra: Vec<FacetLabel> = pred.difference(&gt).copied().collect();

        if !missed.is_empty() && !extra.is_empty() {
            for &m in &missed {
                for &e in &extra {
                    *counts.entry((Some(m), Some(e))).or_insert(0) += 1;
                    let is_move_anomaly_pair = (m == FacetLabel::Move
                        && matches!(e, FacetLabel::Rescued | FacetLabel::CycleResolved))
                        || (matches!(m, FacetLabel::Rescued | FacetLabel::CycleResolved)
                            && e == FacetLabel::Move);
                    if is_move_anomaly_pair {
                        move_vs_anomaly += 1;
                    }
                }
            }
        } else {
            for &m in &missed {
                *counts.entry((Some(m), None)).or_insert(0) += 1;
            }
            for &e in &extra {
                *counts.entry((None, Some(e))).or_insert(0) += 1;
            }
        }
    }

    move_vs_anomaly
}

fn lookup_raw_node_obj(raw: &AutoCommit, node_id: NodeId) -> automerge::ObjId {
    let nodes_obj = match raw.get(ROOT, "nodes").expect("nodes") {
        Some((automerge::Value::Object(ObjType::Map), id)) => id,
        other => panic!("unexpected nodes {other:?}"),
    };
    match raw.get(&nodes_obj, node_id.to_string()).expect("node") {
        Some((automerge::Value::Object(ObjType::Map), id)) => id,
        other => panic!("unexpected node {other:?}"),
    }
}

fn actor(byte: u8) -> ActorId {
    ActorId::from([byte; 16])
}

fn init_two_peers(
    title: &str,
    local_name: &str,
    remote_name: &str,
) -> (
    DocumentId,
    ActorId,
    ActorId,
    WeftDocument,
    WeftDocument,
    SeededJitter,
) {
    let doc_id = DocumentId::new();
    let local_actor = actor(0x11);
    let remote_actor = actor(0x22);
    let mut local_doc =
        WeftDocument::create_document(doc_id, local_actor.clone(), title).expect("create doc");
    local_doc
        .upsert_actor(local_name, 100)
        .expect("upsert local");
    local_doc.flush_commit().expect("flush local");
    let mut remote_doc = WeftDocument::empty_for_sync(doc_id, remote_actor.clone());
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync init");
    remote_doc
        .upsert_actor(remote_name, 200)
        .expect("upsert remote");
    remote_doc.flush_commit().expect("flush remote");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync actor");
    let jitter = SeededJitter::new(0x5EED_0001);
    (
        doc_id,
        local_actor,
        remote_actor,
        local_doc,
        remote_doc,
        jitter,
    )
}

fn new_service(name: &str) -> (Arc<Mutex<WeftService<InMemoryStore>>>, ActorId) {
    let mut svc = WeftService::new(InMemoryStore::new()).expect("service init");
    let profile = svc
        .set_local_profile(name.to_string())
        .expect("set local profile");
    let actor_id = parse_actor_hex(&profile.actor_id_hex);
    (Arc::new(Mutex::new(svc)), actor_id)
}

fn parse_actor_hex(hex: &str) -> ActorId {
    let bytes: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("valid actor hex"))
        .collect();
    ActorId::from(bytes.as_slice())
}

fn sync_services(
    outbound: &Arc<Mutex<WeftService<InMemoryStore>>>,
    inbound: &Arc<Mutex<WeftService<InMemoryStore>>>,
    doc_id: DocumentId,
    out_key: &str,
    in_key: &str,
) {
    let mut out_sess =
        WeftService::open_outbound_sync_session(Arc::clone(outbound), out_key.into(), doc_id)
            .expect("open outbound");
    let mut in_sess =
        WeftService::open_inbound_sync_session(Arc::clone(inbound), in_key.into(), doc_id)
            .expect("open inbound");

    let mut peer_quiescent = false;
    for _ in 0..128 {
        if let Some(bytes) = out_sess.generate_next_message().expect("out gen") {
            peer_quiescent = false;
            in_sess.receive_message(&bytes).expect("in recv");
        } else if peer_quiescent && out_sess.is_converged() {
            in_sess.finalize(true).expect("in fin");
            out_sess.finalize(true).expect("out fin");
            return;
        } else {
            peer_quiescent = true;
        }

        if let Some(bytes) = in_sess.generate_next_message().expect("in gen") {
            peer_quiescent = false;
            out_sess.receive_message(&bytes).expect("out recv");
        } else if peer_quiescent && in_sess.is_converged() {
            in_sess.finalize(true).expect("in fin");
            out_sess.finalize(true).expect("out fin");
            return;
        } else {
            peer_quiescent = true;
        }
    }
    panic!("sync_services failed to reach mutual quiescence");
}

fn entry_for(digest: &DiffDigest, node_id: NodeId) -> Option<&DiffEntry> {
    digest.entries.iter().find(|e| e.node_id == node_id)
}

fn bool_check(
    kind: AuxOracleKind,
    description: impl Into<String>,
    passed: bool,
    detail: Option<String>,
) -> AuxOracleCheck {
    AuxOracleCheck {
        kind,
        description: description.into(),
        passed,
        detail: if passed { None } else { detail },
    }
}

fn check_move_payload(
    digest: &DiffDigest,
    node_id: NodeId,
    expected_old_path: &[&str],
    expected_new_path: &[&str],
    expected_old_parent: Option<NodeId>,
    expected_new_parent: Option<NodeId>,
    label: &str,
) -> AuxOracleCheck {
    let expected_old: Vec<String> = expected_old_path.iter().map(|s| (*s).to_string()).collect();
    let expected_new: Vec<String> = expected_new_path.iter().map(|s| (*s).to_string()).collect();
    let found = entry_for(digest, node_id).and_then(|e| {
        e.facets.iter().find_map(|f| match f {
            SemanticFacet::Move {
                old_path,
                new_path,
                old_parent,
                new_parent,
            } => Some((old_path.clone(), new_path.clone(), *old_parent, *new_parent)),
            _ => None,
        })
    });
    match found {
        Some((op, np, opar, npar)) => {
            let ok = op == expected_old
                && np == expected_new
                && opar == expected_old_parent
                && npar == expected_new_parent;
            bool_check(
                AuxOracleKind::MovePath,
                format!("{label} Move path & parent payload"),
                ok,
                Some(format!(
                    "expected old={expected_old:?}({expected_old_parent:?}) new={expected_new:?}({expected_new_parent:?}), got old={op:?}({opar:?}) new={np:?}({npar:?})"
                )),
            )
        }
        None => bool_check(
            AuxOracleKind::MovePath,
            format!("{label} Move path & parent payload"),
            false,
            Some("missing Move facet".into()),
        ),
    }
}

fn check_rename_payload(
    digest: &DiffDigest,
    node_id: NodeId,
    expected_old: &str,
    expected_new: &str,
    label: &str,
) -> AuxOracleCheck {
    let found = entry_for(digest, node_id).and_then(|e| {
        e.facets.iter().find_map(|f| match f {
            SemanticFacet::Rename {
                old_title,
                new_title,
            } => Some((old_title.as_str(), new_title.as_str())),
            _ => None,
        })
    });
    match found {
        Some((o, n)) => bool_check(
            AuxOracleKind::RenameTitle,
            format!("{label} Rename old/new title"),
            o == expected_old && n == expected_new,
            Some(format!(
                "expected ({expected_old:?} -> {expected_new:?}), got ({o:?} -> {n:?})"
            )),
        ),
        None => bool_check(
            AuxOracleKind::RenameTitle,
            format!("{label} Rename old/new title"),
            false,
            Some("missing Rename facet".into()),
        ),
    }
}

fn check_edit_payload<F>(
    digest: &DiffDigest,
    node_id: NodeId,
    label: &str,
    predicate: F,
) -> AuxOracleCheck
where
    F: FnOnce(&str, &str) -> Result<(), String>,
{
    let found = entry_for(digest, node_id).and_then(|e| {
        e.facets.iter().find_map(|f| match f {
            SemanticFacet::Edit {
                before_excerpt,
                after_excerpt,
                ..
            } => Some((before_excerpt.as_str(), after_excerpt.as_str())),
            _ => None,
        })
    });
    match found {
        Some((b, a)) => match predicate(b, a) {
            Ok(()) => bool_check(
                AuxOracleKind::EditExcerpt,
                format!("{label} Edit excerpt"),
                true,
                None,
            ),
            Err(msg) => bool_check(
                AuxOracleKind::EditExcerpt,
                format!("{label} Edit excerpt"),
                false,
                Some(msg),
            ),
        },
        None => bool_check(
            AuxOracleKind::EditExcerpt,
            format!("{label} Edit excerpt"),
            false,
            Some("missing Edit facet".into()),
        ),
    }
}

fn check_rescued_payload(
    digest: &DiffDigest,
    node_id: NodeId,
    expected_deleted_parent: NodeId,
    expected_rescued_parent: Option<NodeId>,
    label: &str,
) -> AuxOracleCheck {
    let found = entry_for(digest, node_id).and_then(|e| {
        e.facets.iter().find_map(|f| match f {
            SemanticFacet::Rescued {
                deleted_parent_id,
                rescued_parent_id,
            } => Some((*deleted_parent_id, *rescued_parent_id)),
            _ => None,
        })
    });
    match found {
        Some((dp, rp)) => bool_check(
            AuxOracleKind::RescuedPayload,
            format!("{label} Rescued parent payload"),
            dp == expected_deleted_parent && rp == expected_rescued_parent,
            Some(format!(
                "expected ({expected_deleted_parent}, {expected_rescued_parent:?}), got ({dp}, {rp:?})"
            )),
        ),
        None => bool_check(
            AuxOracleKind::RescuedPayload,
            format!("{label} Rescued parent payload"),
            false,
            Some("missing Rescued facet".into()),
        ),
    }
}

fn check_cycle_payload(
    digest: &DiffDigest,
    node_id: NodeId,
    expected_broken_parent: NodeId,
    label: &str,
) -> AuxOracleCheck {
    let found = entry_for(digest, node_id).and_then(|e| {
        e.facets.iter().find_map(|f| match f {
            SemanticFacet::CycleResolved {
                broken_parent_id,
                reassigned_parent_id,
            } => Some((*broken_parent_id, *reassigned_parent_id)),
            _ => None,
        })
    });
    match found {
        Some((bp, rp)) => bool_check(
            AuxOracleKind::CycleResolvedPayload,
            format!("{label} CycleResolved payload"),
            bp == expected_broken_parent && rp.is_none(),
            Some(format!(
                "expected ({expected_broken_parent}, None), got ({bp}, {rp:?})"
            )),
        ),
        None => bool_check(
            AuxOracleKind::CycleResolvedPayload,
            format!("{label} CycleResolved payload"),
            false,
            Some("missing CycleResolved facet".into()),
        ),
    }
}

fn check_contributor_labels(
    digest: &DiffDigest,
    node_id: NodeId,
    expected_labels: &[&str],
    label: &str,
) -> AuxOracleCheck {
    let expected: BTreeSet<String> = expected_labels.iter().map(|s| (*s).to_string()).collect();
    match entry_for(digest, node_id) {
        Some(entry) => {
            let actual: BTreeSet<String> = entry
                .contributors
                .iter()
                .map(|c| c.display_label.clone())
                .collect();
            bool_check(
                AuxOracleKind::ContributorLabels,
                format!("{label} contributor labels"),
                actual == expected,
                Some(format!("expected {expected:?}, got {actual:?}")),
            )
        }
        None => bool_check(
            AuxOracleKind::ContributorLabels,
            format!("{label} contributor labels"),
            false,
            Some("missing DiffEntry".into()),
        ),
    }
}

fn check_rationale_not_provided(
    digest: &DiffDigest,
    node_id: NodeId,
    label: &str,
) -> AuxOracleCheck {
    match entry_for(digest, node_id) {
        Some(entry) => bool_check(
            AuxOracleKind::RationaleStatus,
            format!("{label} RationaleStatus::NotProvided"),
            entry.rationales == vec![RationaleStatus::NotProvided],
            Some(format!("got {:?}", entry.rationales)),
        ),
        None => bool_check(
            AuxOracleKind::RationaleStatus,
            format!("{label} RationaleStatus::NotProvided"),
            false,
            Some("missing DiffEntry".into()),
        ),
    }
}

fn check_rationale_provided(
    digest: &DiffDigest,
    node_id: NodeId,
    expected_cp: CheckpointId,
    expected_note: &str,
    expected_author_label: &str,
    expected_created_ms: i64,
    label: &str,
) -> AuxOracleCheck {
    match entry_for(digest, node_id) {
        Some(entry) => {
            let matched = matches!(
                entry.rationales.as_slice(),
                [RationaleStatus::Provided {
                    checkpoint_id,
                    note,
                    author,
                    created_at_ms,
                }] if *checkpoint_id == expected_cp
                    && note == expected_note
                    && author.display_label == expected_author_label
                    && *created_at_ms == expected_created_ms
            );
            bool_check(
                AuxOracleKind::RationaleStatus,
                format!("{label} RationaleStatus::Provided"),
                matched,
                Some(format!("got {:?}", entry.rationales)),
            )
        }
        None => bool_check(
            AuxOracleKind::RationaleStatus,
            format!("{label} RationaleStatus::Provided"),
            false,
            Some("missing DiffEntry".into()),
        ),
    }
}

fn check_tombstone_context(
    digest: &DiffDigest,
    node_id: NodeId,
    expected_title: &str,
    expected_path: &[&str],
    label: &str,
) -> AuxOracleCheck {
    let expected_p: Vec<String> = expected_path.iter().map(|s| (*s).to_string()).collect();
    match entry_for(digest, node_id) {
        Some(entry) => {
            let ok = entry.is_tombstoned
                && entry.display_title == expected_title
                && entry.current_path == expected_p;
            bool_check(
                AuxOracleKind::TombstoneContext,
                format!("{label} tombstone context & prior path"),
                ok,
                Some(format!(
                    "expected tombstoned=true title={expected_title:?} path={expected_p:?}, got tombstoned={} title={:?} path={:?}",
                    entry.is_tombstoned, entry.display_title, entry.current_path
                )),
            )
        }
        None => bool_check(
            AuxOracleKind::TombstoneContext,
            format!("{label} tombstone context & prior path"),
            false,
            Some("missing DiffEntry".into()),
        ),
    }
}

// ============================================================================
// Category A: Isolated Single Operations (SC-A01..SC-A06)
// ============================================================================

fn scenario_a01_isolated_add() -> ScenarioEvaluation {
    // Exercise WeftService<InMemoryStore> end-to-end here.
    let (local_svc, _) = new_service("Alice");
    let (remote_svc, _) = new_service("Bob");

    let (doc_id, parent_a, h0) = {
        let mut l = local_svc.lock().unwrap();
        let doc_id = l.create_document("SC-A01 Add").expect("create");
        let parent_a = l
            .add_node(doc_id, None, "Section A".into(), String::new(), None)
            .expect("add parent");
        let h0 = l.flush_document(doc_id).expect("flush");
        l.mark_reviewed(doc_id, &h0).expect("mark reviewed h0");
        l.set_doc_shared(doc_id, true).expect("share");
        (doc_id, parent_a, h0)
    };

    sync_services(&remote_svc, &local_svc, doc_id, "alice", "bob");

    let (r_new, c_new) = {
        let mut r = remote_svc.lock().unwrap();
        let r_new = r
            .add_node(
                doc_id,
                None,
                "New Root".into(),
                "Initial root\nlines".into(),
                Some(parent_a),
            )
            .expect("add root");
        let c_new = r
            .add_node(
                doc_id,
                Some(parent_a),
                "New Child".into(),
                "Initial child body".into(),
                None,
            )
            .expect("add child");
        r.flush_document(doc_id).expect("flush remote");
        (r_new, c_new)
    };

    sync_services(&remote_svc, &local_svc, doc_id, "alice", "bob");
    let digest = local_svc
        .lock()
        .unwrap()
        .compute_digest(doc_id, None)
        .expect("compute digest");
    let _ = h0;

    let ground_truth = BTreeSet::from([(r_new, FacetLabel::Add), (c_new, FacetLabel::Add)]);
    let expected_conflicts = BTreeMap::from([(r_new, false), (c_new, false)]);
    let aux_checks = vec![
        check_contributor_labels(&digest, r_new, &["Bob"], "SC-A01 R_new"),
        check_contributor_labels(&digest, c_new, &["Bob"], "SC-A01 C_new"),
        check_rationale_not_provided(&digest, r_new, "SC-A01 R_new"),
        bool_check(
            AuxOracleKind::DagBoundaryIsolation,
            "SC-A01 untouched parent excluded",
            entry_for(&digest, parent_a).is_none()
                && entry_for(&digest, c_new).is_some_and(|e| e.current_path == vec!["Section A"]),
            Some("parent_a appeared or C_new path wrong".into()),
        ),
    ];

    ScenarioEvaluation {
        id: "SC-A01",
        category: ScenarioCategory::A,
        name: "Isolated Root & Child Add",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_a02_delete_leaf_and_subtree() -> ScenarioEvaluation {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers("SC-A02 Delete", "Local", "Remote");

    let parent_a = local_doc
        .add_node_with_jitter(None, "Section A".into(), String::new(), None, &mut jitter)
        .expect("parent_a");
    let leaf_del = local_doc
        .add_node_with_jitter(
            Some(parent_a),
            "Leaf Del".into(),
            "leaf body".into(),
            None,
            &mut jitter,
        )
        .expect("leaf");
    let sub_p = local_doc
        .add_node_with_jitter(
            Some(parent_a),
            "Sub P".into(),
            "p body".into(),
            Some(leaf_del),
            &mut jitter,
        )
        .expect("sub_p");
    let sub_c = local_doc
        .add_node_with_jitter(
            Some(sub_p),
            "Sub C".into(),
            "c body".into(),
            None,
            &mut jitter,
        )
        .expect("sub_c");
    let sub_g = local_doc
        .add_node_with_jitter(
            Some(sub_c),
            "Sub G".into(),
            "g body".into(),
            None,
            &mut jitter,
        )
        .expect("sub_g");
    let h0 = local_doc.flush_commit().expect("h0");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");

    remote_doc.delete_node_subtree(leaf_del).expect("del leaf");
    remote_doc.delete_node_subtree(sub_p).expect("del sub_p");
    remote_doc.flush_commit().expect("flush del");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync back");

    let target = local_doc.heads();
    let digest = local_doc
        .compute_digest(&h0, &target, &[local_actor])
        .expect("digest");

    let ground_truth = BTreeSet::from([
        (leaf_del, FacetLabel::Delete),
        (sub_p, FacetLabel::Delete),
        (sub_c, FacetLabel::Delete),
        (sub_g, FacetLabel::Delete),
    ]);
    let expected_conflicts = BTreeMap::from([
        (leaf_del, false),
        (sub_p, false),
        (sub_c, false),
        (sub_g, false),
    ]);
    let aux_checks = vec![
        check_tombstone_context(&digest, leaf_del, "Leaf Del", &["Section A"], "SC-A02 leaf"),
        check_tombstone_context(&digest, sub_p, "Sub P", &["Section A"], "SC-A02 sub_p"),
        check_tombstone_context(
            &digest,
            sub_c,
            "Sub C",
            &["Section A", "Sub P"],
            "SC-A02 sub_c",
        ),
        check_tombstone_context(
            &digest,
            sub_g,
            "Sub G",
            &["Section A", "Sub P", "Sub C"],
            "SC-A02 sub_g",
        ),
        check_contributor_labels(&digest, sub_p, &["Remote"], "SC-A02 sub_p"),
    ];

    ScenarioEvaluation {
        id: "SC-A02",
        category: ScenarioCategory::A,
        name: "Leaf & 3-Node Subtree Cascade Delete",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_a03_isolated_rename() -> ScenarioEvaluation {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers("SC-A03 Rename", "Local", "Remote");

    let n_ren = local_doc
        .add_node_with_jitter(None, "Draft".into(), "keep body".into(), None, &mut jitter)
        .expect("n_ren");
    let child = local_doc
        .add_node_with_jitter(
            Some(n_ren),
            "Child".into(),
            "child body".into(),
            None,
            &mut jitter,
        )
        .expect("child");
    let h0 = local_doc.flush_commit().expect("h0");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");

    remote_doc
        .rename_node(n_ren, "Specification".into())
        .expect("rename");
    remote_doc.flush_commit().expect("flush");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync back");

    let target = local_doc.heads();
    let digest = local_doc
        .compute_digest(&h0, &target, &[local_actor])
        .expect("digest");

    let ground_truth = BTreeSet::from([(n_ren, FacetLabel::Rename)]);
    let expected_conflicts = BTreeMap::from([(n_ren, false)]);
    let aux_checks = vec![
        check_rename_payload(&digest, n_ren, "Draft", "Specification", "SC-A03"),
        check_contributor_labels(&digest, n_ren, &["Remote"], "SC-A03"),
        bool_check(
            AuxOracleKind::DagBoundaryIsolation,
            "SC-A03 untouched child omitted",
            entry_for(&digest, child).is_none(),
            Some("untouched child emitted spurious entry".into()),
        ),
    ];

    ScenarioEvaluation {
        id: "SC-A03",
        category: ScenarioCategory::A,
        name: "Isolated Rename",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_a04_multiline_edit() -> ScenarioEvaluation {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers("SC-A04 Edit", "Local", "Remote");

    let long_body = (1..=30)
        .map(|i| format!("Line {i:02}: stable contextual sentence number {i}."))
        .collect::<Vec<_>>()
        .join("\n");
    let n_edit = local_doc
        .add_node_with_jitter(None, "Spec Body".into(), long_body, None, &mut jitter)
        .expect("n_edit");
    let h0 = local_doc.flush_commit().expect("h0");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");

    let updated = (1..=30)
        .map(|i| {
            if i == 15 {
                "Line 15: REVISED middle paragraph content.".to_string()
            } else {
                format!("Line {i:02}: stable contextual sentence number {i}.")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    remote_doc.edit_node_body(n_edit, &updated).expect("edit");
    remote_doc.flush_commit().expect("flush");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync back");

    let target = local_doc.heads();
    let digest = local_doc
        .compute_digest(&h0, &target, &[local_actor])
        .expect("digest");

    let ground_truth = BTreeSet::from([(n_edit, FacetLabel::Edit)]);
    let expected_conflicts = BTreeMap::from([(n_edit, false)]);
    let full_len = updated.len();
    let aux_checks = vec![
        check_edit_payload(&digest, n_edit, "SC-A04", move |before, after| {
            if before.contains("Line 15: stable contextual")
                && after.contains("REVISED middle paragraph")
                && after.len() < full_len
            {
                Ok(())
            } else {
                Err(format!(
                    "unexpected excerpt before={before:?} after={after:?}"
                ))
            }
        }),
        check_contributor_labels(&digest, n_edit, &["Remote"], "SC-A04"),
    ];

    ScenarioEvaluation {
        id: "SC-A04",
        category: ScenarioCategory::A,
        name: "Isolated Multi-Line Edit",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_a05_cross_parent_move() -> ScenarioEvaluation {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers("SC-A05 Move", "Local", "Remote");

    let sec_a = local_doc
        .add_node_with_jitter(None, "Section A".into(), String::new(), None, &mut jitter)
        .expect("sec_a");
    let sub_1 = local_doc
        .add_node_with_jitter(
            Some(sec_a),
            "Sub 1".into(),
            String::new(),
            None,
            &mut jitter,
        )
        .expect("sub_1");
    let sec_b = local_doc
        .add_node_with_jitter(
            None,
            "Section B".into(),
            String::new(),
            Some(sec_a),
            &mut jitter,
        )
        .expect("sec_b");
    let n_mov = local_doc
        .add_node_with_jitter(
            Some(sub_1),
            "Movable".into(),
            "preserved body".into(),
            None,
            &mut jitter,
        )
        .expect("n_mov");
    let h0 = local_doc.flush_commit().expect("h0");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");

    remote_doc
        .move_node_with_jitter(n_mov, Some(sec_b), None, &mut jitter)
        .expect("move");
    remote_doc.flush_commit().expect("flush");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync back");

    let target = local_doc.heads();
    let digest = local_doc
        .compute_digest(&h0, &target, &[local_actor])
        .expect("digest");

    let ground_truth = BTreeSet::from([(n_mov, FacetLabel::Move)]);
    let expected_conflicts = BTreeMap::from([(n_mov, false)]);
    let aux_checks = vec![
        check_move_payload(
            &digest,
            n_mov,
            &["Section A", "Sub 1"],
            &["Section B"],
            Some(sub_1),
            Some(sec_b),
            "SC-A05",
        ),
        check_contributor_labels(&digest, n_mov, &["Remote"], "SC-A05"),
    ];

    ScenarioEvaluation {
        id: "SC-A05",
        category: ScenarioCategory::A,
        name: "Cross-Parent Move Preserving NodeId",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_a06_sibling_reorder() -> ScenarioEvaluation {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers("SC-A06 Reorder", "Local", "Remote");

    let parent_b = local_doc
        .add_node_with_jitter(None, "Section B".into(), String::new(), None, &mut jitter)
        .expect("parent_b");
    let sib_1 = local_doc
        .add_node_with_jitter(
            Some(parent_b),
            "Sib 1".into(),
            String::new(),
            None,
            &mut jitter,
        )
        .expect("sib_1");
    let sib_2 = local_doc
        .add_node_with_jitter(
            Some(parent_b),
            "Sib 2".into(),
            String::new(),
            Some(sib_1),
            &mut jitter,
        )
        .expect("sib_2");
    let sib_3 = local_doc
        .add_node_with_jitter(
            Some(parent_b),
            "Sib 3".into(),
            String::new(),
            Some(sib_2),
            &mut jitter,
        )
        .expect("sib_3");
    let h0 = local_doc.flush_commit().expect("h0");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");

    remote_doc
        .reorder_node_with_jitter(sib_3, Some(sib_1), Some(sib_2), &mut jitter)
        .expect("reorder");
    remote_doc.flush_commit().expect("flush");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync back");

    let target = local_doc.heads();
    let tree = local_doc.project_tree(Some(&target)).expect("proj");
    let digest = local_doc
        .compute_digest(&h0, &target, &[local_actor])
        .expect("digest");

    let ground_truth = BTreeSet::from([(sib_3, FacetLabel::Move)]);
    let expected_conflicts = BTreeMap::from([(sib_3, false)]);
    let aux_checks = vec![
        check_move_payload(
            &digest,
            sib_3,
            &["Section B"],
            &["Section B"],
            Some(parent_b),
            Some(parent_b),
            "SC-A06",
        ),
        bool_check(
            AuxOracleKind::DagBoundaryIsolation,
            "SC-A06 sibling order updated & untouched siblings omitted",
            tree.nodes[&parent_b].children == vec![sib_1, sib_3, sib_2]
                && entry_for(&digest, sib_1).is_none()
                && entry_for(&digest, sib_2).is_none(),
            Some(format!("children={:?}", tree.nodes[&parent_b].children)),
        ),
    ];

    ScenarioEvaluation {
        id: "SC-A06",
        category: ScenarioCategory::A,
        name: "Sibling Reorder",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

// ============================================================================
// Category B: Multi-Step Sequential Edits (SC-B01..SC-B04)
// ============================================================================

fn scenario_b01_add_then_rename() -> ScenarioEvaluation {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers("SC-B01", "Local", "Remote");
    let sec_a = local_doc
        .add_node_with_jitter(None, "Section A".into(), String::new(), None, &mut jitter)
        .expect("sec_a");
    let h0 = local_doc.flush_commit().expect("h0");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");

    let n = remote_doc
        .add_node_with_jitter(
            Some(sec_a),
            "Draft Title".into(),
            "stable body".into(),
            None,
            &mut jitter,
        )
        .expect("add");
    remote_doc.flush_commit().expect("c1");
    remote_doc
        .rename_node(n, "Final Title".into())
        .expect("rename");
    remote_doc.flush_commit().expect("c2");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync back");

    let target = local_doc.heads();
    let digest = local_doc
        .compute_digest(&h0, &target, &[local_actor])
        .expect("digest");

    let ground_truth = BTreeSet::from([(n, FacetLabel::Add), (n, FacetLabel::Rename)]);
    let expected_conflicts = BTreeMap::from([(n, true)]);
    let aux_checks = vec![
        check_rename_payload(&digest, n, "Draft Title", "Final Title", "SC-B01"),
        check_contributor_labels(&digest, n, &["Remote"], "SC-B01"),
    ];

    ScenarioEvaluation {
        id: "SC-B01",
        category: ScenarioCategory::B,
        name: "Sequential Add + Rename",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_b02_add_edit_move() -> ScenarioEvaluation {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers("SC-B02", "Local", "Remote");
    let sec_a = local_doc
        .add_node_with_jitter(None, "Section A".into(), String::new(), None, &mut jitter)
        .expect("sec_a");
    let sec_b = local_doc
        .add_node_with_jitter(
            None,
            "Section B".into(),
            String::new(),
            Some(sec_a),
            &mut jitter,
        )
        .expect("sec_b");
    let h0 = local_doc.flush_commit().expect("h0");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");

    let n = remote_doc
        .add_node_with_jitter(
            Some(sec_a),
            "New Node".into(),
            "initial draft".into(),
            None,
            &mut jitter,
        )
        .expect("add");
    remote_doc.flush_commit().expect("c1");
    remote_doc.edit_node_body(n, "revised body").expect("edit");
    remote_doc.flush_commit().expect("c2");
    remote_doc
        .move_node_with_jitter(n, Some(sec_b), None, &mut jitter)
        .expect("move");
    remote_doc.flush_commit().expect("c3");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync back");

    let target = local_doc.heads();
    let digest = local_doc
        .compute_digest(&h0, &target, &[local_actor])
        .expect("digest");

    let ground_truth = BTreeSet::from([
        (n, FacetLabel::Add),
        (n, FacetLabel::Edit),
        (n, FacetLabel::Move),
    ]);
    let expected_conflicts = BTreeMap::from([(n, true)]);
    let aux_checks = vec![
        check_edit_payload(&digest, n, "SC-B02", |before, after| {
            if before == "initial draft" && after == "revised body" {
                Ok(())
            } else {
                Err(format!("got before={before:?}, after={after:?}"))
            }
        }),
        check_move_payload(
            &digest,
            n,
            &["Section A"],
            &["Section B"],
            Some(sec_a),
            Some(sec_b),
            "SC-B02",
        ),
    ];

    ScenarioEvaluation {
        id: "SC-B02",
        category: ScenarioCategory::B,
        name: "Sequential Add + Edit + Move",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_b03_rename_edit_move() -> ScenarioEvaluation {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers("SC-B03", "Local", "Remote");
    let sec_a = local_doc
        .add_node_with_jitter(None, "Section A".into(), String::new(), None, &mut jitter)
        .expect("sec_a");
    let sec_b = local_doc
        .add_node_with_jitter(
            None,
            "Section B".into(),
            String::new(),
            Some(sec_a),
            &mut jitter,
        )
        .expect("sec_b");
    let n = local_doc
        .add_node_with_jitter(
            Some(sec_a),
            "Old Heading".into(),
            "old text".into(),
            None,
            &mut jitter,
        )
        .expect("n");
    let h0 = local_doc.flush_commit().expect("h0");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");

    remote_doc
        .rename_node(n, "New Heading".into())
        .expect("rename");
    remote_doc.flush_commit().expect("c1");
    remote_doc.edit_node_body(n, "new text").expect("edit");
    remote_doc.flush_commit().expect("c2");
    remote_doc
        .move_node_with_jitter(n, Some(sec_b), None, &mut jitter)
        .expect("move");
    remote_doc.flush_commit().expect("c3");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync back");

    let target = local_doc.heads();
    let digest = local_doc
        .compute_digest(&h0, &target, &[local_actor])
        .expect("digest");

    let ground_truth = BTreeSet::from([
        (n, FacetLabel::Rename),
        (n, FacetLabel::Edit),
        (n, FacetLabel::Move),
    ]);
    let expected_conflicts = BTreeMap::from([(n, true)]);
    let aux_checks = vec![
        check_rename_payload(&digest, n, "Old Heading", "New Heading", "SC-B03"),
        check_edit_payload(&digest, n, "SC-B03", |b, a| {
            if b == "old text" && a == "new text" {
                Ok(())
            } else {
                Err(format!("got before={b:?}, after={a:?}"))
            }
        }),
        check_move_payload(
            &digest,
            n,
            &["Section A"],
            &["Section B"],
            Some(sec_a),
            Some(sec_b),
            "SC-B03",
        ),
    ];

    ScenarioEvaluation {
        id: "SC-B03",
        category: ScenarioCategory::B,
        name: "Sequential Rename + Edit + Move",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_b04_add_edit_delete_transient() -> ScenarioEvaluation {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers("SC-B04", "Local", "Remote");
    let sec_a = local_doc
        .add_node_with_jitter(None, "Section A".into(), String::new(), None, &mut jitter)
        .expect("sec_a");
    let h0 = local_doc.flush_commit().expect("h0");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");

    let n = remote_doc
        .add_node_with_jitter(
            Some(sec_a),
            "Transient".into(),
            "temp v1".into(),
            None,
            &mut jitter,
        )
        .expect("add");
    remote_doc.flush_commit().expect("c1");
    remote_doc.edit_node_body(n, "temp v2").expect("edit");
    remote_doc.flush_commit().expect("c2");
    remote_doc.delete_node_subtree(n).expect("del");
    remote_doc.flush_commit().expect("c3");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync back");

    let target = local_doc.heads();
    let digest = local_doc
        .compute_digest(&h0, &target, &[local_actor])
        .expect("digest");

    let ground_truth = BTreeSet::from([
        (n, FacetLabel::Add),
        (n, FacetLabel::Edit),
        (n, FacetLabel::Delete),
    ]);
    let expected_conflicts = BTreeMap::from([(n, true)]);
    let aux_checks = vec![
        check_tombstone_context(&digest, n, "Transient", &["Section A"], "SC-B04"),
        check_edit_payload(&digest, n, "SC-B04", |b, a| {
            if b == "temp v1" && a == "temp v2" {
                Ok(())
            } else {
                Err(format!("got before={b:?}, after={a:?}"))
            }
        }),
    ];

    ScenarioEvaluation {
        id: "SC-B04",
        category: ScenarioCategory::B,
        name: "Transient Add + Edit + Delete",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

// ============================================================================
// Category C: Concurrent Multi-Author & DAG Branch Edits (SC-C01..SC-C05)
// ============================================================================

fn scenario_c01_local_remote_conflict_and_solo_exclusion() -> ScenarioEvaluation {
    // Exercise WeftService<InMemoryStore> solo-local exclusion & concurrent conflict.
    let (local_svc, _) = new_service("Local Alice");
    let (remote_svc, _) = new_service("Remote Bob");

    let (doc_id, n_shared, n_solo) = {
        let mut l = local_svc.lock().unwrap();
        let doc_id = l.create_document("SC-C01").expect("create");
        let n_shared = l
            .add_node(doc_id, None, "Shared".into(), "init".into(), None)
            .expect("shared");
        let n_solo = l
            .add_node(
                doc_id,
                None,
                "Solo".into(),
                "solo init".into(),
                Some(n_shared),
            )
            .expect("solo");
        let h0 = l.flush_document(doc_id).expect("flush");
        l.mark_reviewed(doc_id, &h0).expect("mark reviewed h0");
        l.set_doc_shared(doc_id, true).expect("share");
        (doc_id, n_shared, n_solo)
    };

    sync_services(&remote_svc, &local_svc, doc_id, "alice", "bob");

    {
        let mut l = local_svc.lock().unwrap();
        l.edit_node_body(doc_id, n_solo, "solo local update")
            .expect("solo edit");
        l.rename_node(doc_id, n_shared, "Shared by Alice".into())
            .expect("local rename");
        l.flush_document(doc_id).expect("flush local");
    }
    {
        let mut r = remote_svc.lock().unwrap();
        r.edit_node_body(doc_id, n_shared, "remote body update")
            .expect("remote edit");
        r.flush_document(doc_id).expect("flush remote");
    }

    sync_services(&remote_svc, &local_svc, doc_id, "alice", "bob");
    let digest = local_svc
        .lock()
        .unwrap()
        .compute_digest(doc_id, None)
        .expect("compute digest");

    let ground_truth =
        BTreeSet::from([(n_shared, FacetLabel::Rename), (n_shared, FacetLabel::Edit)]);
    let expected_conflicts = BTreeMap::from([(n_shared, true)]);
    let aux_checks = vec![
        check_contributor_labels(
            &digest,
            n_shared,
            &["Local Alice", "Remote Bob"],
            "SC-C01 n_shared",
        ),
        check_rename_payload(&digest, n_shared, "Shared", "Shared by Alice", "SC-C01"),
    ];

    ScenarioEvaluation {
        id: "SC-C01",
        category: ScenarioCategory::C,
        name: "Local+Remote Conflict & Solo Exclusion",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 1,
        solo_node_ids: vec![n_solo],
        aux_checks,
    }
}

fn scenario_c02_concurrent_move_and_edit() -> ScenarioEvaluation {
    let doc_id = DocumentId::new();
    let actor_a = actor(0x11);
    let actor_b = actor(0x22);
    let viewer = actor(0x99);
    let mut jitter = SeededJitter::new(0xC02);

    let mut peer_a =
        WeftDocument::create_document(doc_id, actor_a.clone(), "SC-C02 Move+Edit").expect("create");
    peer_a.upsert_actor("Peer A", 100).expect("up A");
    let sec_a = peer_a
        .add_node_with_jitter(None, "Section A".into(), String::new(), None, &mut jitter)
        .expect("sec_a");
    let sec_b = peer_a
        .add_node_with_jitter(
            None,
            "Section B".into(),
            String::new(),
            Some(sec_a),
            &mut jitter,
        )
        .expect("sec_b");
    let n = peer_a
        .add_node_with_jitter(
            Some(sec_a),
            "Target".into(),
            "before text".into(),
            None,
            &mut jitter,
        )
        .expect("n");
    peer_a.flush_commit().expect("flush init");

    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor_b.clone());
    sync_pair_fresh(&mut peer_a, &mut peer_b).expect("sync A->B");
    peer_b.upsert_actor("Peer B", 200).expect("up B");
    peer_b.flush_commit().expect("flush B");
    sync_pair_fresh(&mut peer_a, &mut peer_b).expect("sync B->A");

    let h0 = peer_a.heads();
    let mut doc_v = WeftDocument::empty_for_sync(doc_id, viewer.clone());
    sync_pair_fresh(&mut peer_a, &mut doc_v).expect("sync V");

    peer_a
        .move_node_with_jitter(n, Some(sec_b), None, &mut jitter)
        .expect("A move");
    peer_a.flush_commit().expect("flush A");

    peer_b
        .edit_node_body(n, "edited by offline B")
        .expect("B edit");
    peer_b.flush_commit().expect("flush B");

    sync_pair_fresh(&mut peer_a, &mut doc_v).expect("sync A->V");
    sync_pair_fresh(&mut peer_b, &mut doc_v).expect("sync B->V");
    let target = doc_v.heads();
    let digest = doc_v
        .compute_digest(&h0, &target, &[viewer])
        .expect("digest");

    let ground_truth = BTreeSet::from([(n, FacetLabel::Move), (n, FacetLabel::Edit)]);
    let expected_conflicts = BTreeMap::from([(n, true)]);
    let aux_checks = vec![
        check_move_payload(
            &digest,
            n,
            &["Section A"],
            &["Section B"],
            Some(sec_a),
            Some(sec_b),
            "SC-C02",
        ),
        check_edit_payload(&digest, n, "SC-C02", |b, a| {
            if b == "before text" && a == "edited by offline B" {
                Ok(())
            } else {
                Err(format!("got before={b:?}, after={a:?}"))
            }
        }),
        check_contributor_labels(&digest, n, &["Peer A", "Peer B"], "SC-C02"),
    ];

    ScenarioEvaluation {
        id: "SC-C02",
        category: ScenarioCategory::C,
        name: "Concurrent Move + Offline Edit",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_c03_concurrent_lww_overridden_rename() -> ScenarioEvaluation {
    let doc_id = DocumentId::new();
    let actor_a = actor(0xFF);
    let actor_b = actor(0x55);
    let actor_c = actor(0x10);

    let mut peer_a =
        WeftDocument::create_document(doc_id, actor_a.clone(), "SC-C03 LWW").expect("create");
    peer_a.upsert_actor("Peer A", 10).expect("up A");
    let n_shared = peer_a
        .add_node(None, "Init".into(), "body".into(), None)
        .expect("add shared");
    let n_pre = peer_a
        .add_node(None, "Pre-Join A".into(), "a".into(), Some(n_shared))
        .expect("add pre");
    peer_a.flush_commit().expect("H0");

    let mut peer_c = WeftDocument::empty_for_sync(doc_id, actor_c.clone());
    sync_pair_fresh(&mut peer_a, &mut peer_c).expect("sync H0->C");
    peer_c.upsert_actor("Peer C", 20).expect("up C");
    peer_c.flush_commit().expect("flush C actor");
    sync_pair_fresh(&mut peer_a, &mut peer_c).expect("sync C actor->A");

    // Peer A bumps op counter above Peer C so "Spec" wins Automerge LWW in T_after.
    peer_a.rename_node(n_shared, "Temp 1".into()).expect("t1");
    peer_a.rename_node(n_shared, "Temp 2".into()).expect("t2");
    peer_a.rename_node(n_shared, "Spec".into()).expect("Spec");
    peer_a
        .edit_node_body(n_pre, "pre-join edit")
        .expect("edit pre");
    let h_a = peer_a.flush_commit().expect("H_A");

    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor_b.clone());
    sync_pair_fresh(&mut peer_a, &mut peer_b).expect("sync H_A->B");

    peer_c.rename_node(n_shared, "Alt".into()).expect("C Alt");
    peer_c.flush_commit().expect("H_C");

    sync_pair_fresh(&mut peer_b, &mut peer_c).expect("sync C->B");
    let h_ac = peer_b.heads();

    let title_before = peer_b.project_tree(Some(&h_a)).expect("tb").nodes[&n_shared]
        .title
        .clone();
    let title_after = peer_b.project_tree(Some(&h_ac)).expect("ta").nodes[&n_shared]
        .title
        .clone();
    let digest = peer_b
        .compute_digest(&h_a, &h_ac, &[actor_b])
        .expect("digest");

    let ground_truth = BTreeSet::from([(n_shared, FacetLabel::Rename)]);
    let expected_conflicts = BTreeMap::from([(n_shared, true)]);
    let aux_checks = vec![
        bool_check(
            AuxOracleKind::DagBoundaryIsolation,
            "SC-C03 LWW kept T_before == T_after == Spec & excluded pre-join A",
            title_before == "Spec" && title_after == "Spec" && entry_for(&digest, n_pre).is_none(),
            Some(format!(
                "before={title_before:?}, after={title_after:?}, pre_present={}",
                entry_for(&digest, n_pre).is_some()
            )),
        ),
        check_rename_payload(&digest, n_shared, "Spec", "Alt", "SC-C03"),
        check_contributor_labels(&digest, n_shared, &["Peer C"], "SC-C03"),
    ];

    ScenarioEvaluation {
        id: "SC-C03",
        category: ScenarioCategory::C,
        name: "Concurrent LWW-Overridden Rename (H_C || H_A)",
        ambiguity_categories: vec![AmbiguityCategory::LwwOverriddenConcurrentWrite],
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_c04_edit_and_revert_cancellation() -> ScenarioEvaluation {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers("SC-C04 Churn", "Local", "Remote");
    let n_churn = local_doc
        .add_node_with_jitter(
            None,
            "Churn Node".into(),
            "steady text".into(),
            None,
            &mut jitter,
        )
        .expect("n_churn");
    let h0 = local_doc.flush_commit().expect("h0");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");

    remote_doc
        .edit_node_body(n_churn, "temporary intermediate rewrite")
        .expect("edit 1");
    remote_doc.flush_commit().expect("c1");
    remote_doc
        .edit_node_body(n_churn, "steady text")
        .expect("revert");
    remote_doc.flush_commit().expect("c2");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync back");

    let target = local_doc.heads();
    let digest = local_doc
        .compute_digest(&h0, &target, &[local_actor])
        .expect("digest");

    let ground_truth = BTreeSet::from([(n_churn, FacetLabel::Edit)]);
    let expected_conflicts = BTreeMap::from([(n_churn, true)]);
    let aux_checks = vec![
        check_edit_payload(&digest, n_churn, "SC-C04", |b, a| {
            if b == "steady text" && a == "steady text" {
                Ok(())
            } else {
                Err(format!("got before={b:?}, after={a:?}"))
            }
        }),
        check_contributor_labels(&digest, n_churn, &["Remote"], "SC-C04"),
    ];

    ScenarioEvaluation {
        id: "SC-C04",
        category: ScenarioCategory::C,
        name: "Intra-Window Edit-and-Revert Cancellation",
        ambiguity_categories: vec![AmbiguityCategory::IntraWindowEditRevertCancellation],
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_c05_skewed_timestamps() -> ScenarioEvaluation {
    let doc_id = DocumentId::new();
    let actor_a = actor(0x11);
    let actor_b = actor(0x22);
    let actor_c = actor(0x33);

    let mut peer_a =
        WeftDocument::create_document(doc_id, actor_a.clone(), "SC-C05 Skewed").expect("create");
    peer_a.upsert_actor("Peer A", 1_000).expect("up A");
    let n_a_only = peer_a
        .add_node(None, "A Only".into(), "a0".into(), None)
        .expect("n_a_only");
    let n_c_ren = peer_a
        .add_node(None, "Before Rename".into(), "keep".into(), Some(n_a_only))
        .expect("n_c_ren");
    let n_c_edit = peer_a
        .add_node(
            None,
            "Edit Target".into(),
            "before body".into(),
            Some(n_c_ren),
        )
        .expect("n_c_edit");
    let h0 = peer_a.flush_commit().expect("H0");

    let mut peer_c = WeftDocument::empty_for_sync(doc_id, actor_c.clone());
    sync_pair_fresh(&mut peer_a, &mut peer_c).expect("sync H0->C");
    peer_c.upsert_actor("Peer C", 100).expect("up C");
    peer_c.flush_commit().expect("flush C actor");
    sync_pair_fresh(&mut peer_a, &mut peer_c).expect("sync C actor->A");

    let h_before_a = peer_a.heads();

    // Peer A commits after H0 with explicit later wall-clock timestamp (1_765_000_000s) -> H_A;
    // Peer B joins at H_A. (Automerge `AutoCommit::commit()` defaults to timestamp 0 unless
    // `CommitOptions::with_time` is supplied.)
    let mut raw_a = AutoCommit::load(&peer_a.save())
        .expect("load raw A")
        .with_actor(actor_a.clone());
    let a_node_obj = lookup_raw_node_obj(&raw_a, n_a_only);
    let a_body_obj = match raw_a.get(&a_node_obj, "body").expect("a body") {
        Some((automerge::Value::Object(ObjType::Text), id)) => id,
        other => panic!("unexpected a body {other:?}"),
    };
    raw_a
        .update_text(&a_body_obj, "pre-join A update")
        .expect("update a text");
    raw_a
        .commit_with(CommitOptions::default().with_time(1_765_000_000))
        .expect("commit A with normal clock");
    peer_a = WeftDocument::open_document(doc_id, &raw_a.save(), actor_a).expect("reload A");
    let h_a = peer_a.heads();
    let a_min_ts = peer_a
        .changes_between(&h_before_a, &h_a)
        .expect("a changes")
        .iter()
        .map(|c| c.timestamp())
        .min()
        .expect("a min ts");
    let _ = h0;

    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor_b.clone());
    sync_pair_fresh(&mut peer_a, &mut peer_b).expect("sync H_A->B");

    // Peer C offline creates concurrent commits with explicitly older wall-clock timestamp (100s).
    let mut raw_c = AutoCommit::load(&peer_c.save())
        .expect("load raw C")
        .with_actor(actor_c.clone());
    let ren_obj = lookup_raw_node_obj(&raw_c, n_c_ren);
    raw_c
        .put(&ren_obj, "title", "After Skewed Rename")
        .expect("put title");
    raw_c
        .commit_with(CommitOptions::default().with_time(100))
        .expect("commit skewed rename");

    let edit_obj = lookup_raw_node_obj(&raw_c, n_c_edit);
    let body_obj = match raw_c.get(&edit_obj, "body").expect("body") {
        Some((automerge::Value::Object(ObjType::Text), id)) => id,
        other => panic!("unexpected body {other:?}"),
    };
    raw_c
        .update_text(&body_obj, "skewed body update")
        .expect("update text");
    raw_c
        .commit_with(CommitOptions::default().with_time(120))
        .expect("commit skewed edit");

    peer_c = WeftDocument::open_document(doc_id, &raw_c.save(), actor_c).expect("reload C");
    sync_pair_fresh(&mut peer_b, &mut peer_c).expect("sync C->B");
    let h_ac = peer_b.heads();

    let c_max_ts = peer_b
        .changes_between(&h_a, &h_ac)
        .expect("delta")
        .iter()
        .map(|c| c.timestamp())
        .max()
        .expect("c max ts");

    let digest = peer_b
        .compute_digest(&h_a, &h_ac, &[actor_b])
        .expect("digest");

    let ground_truth =
        BTreeSet::from([(n_c_ren, FacetLabel::Rename), (n_c_edit, FacetLabel::Edit)]);
    let expected_conflicts = BTreeMap::from([(n_c_ren, false), (n_c_edit, false)]);
    let aux_checks = vec![
        bool_check(
            AuxOracleKind::DagBoundaryIsolation,
            "SC-C05 skewed C.timestamp < A.timestamp and pre-join A excluded",
            c_max_ts < a_min_ts && entry_for(&digest, n_a_only).is_none(),
            Some(format!(
                "c_max_ts={c_max_ts}, a_min_ts={a_min_ts}, n_a_only_present={}",
                entry_for(&digest, n_a_only).is_some()
            )),
        ),
        check_rename_payload(
            &digest,
            n_c_ren,
            "Before Rename",
            "After Skewed Rename",
            "SC-C05",
        ),
        check_contributor_labels(&digest, n_c_ren, &["Peer C"], "SC-C05 n_c_ren"),
        bool_check(
            AuxOracleKind::ContributorLabels,
            "SC-C05 skewed timestamp captured in ContributorInfo",
            entry_for(&digest, n_c_edit)
                .and_then(|e| e.contributors.first())
                .is_some_and(|c| c.latest_timestamp_ms == Some(120_000)),
            Some("expected latest_timestamp_ms == Some(120_000)".into()),
        ),
    ];

    ScenarioEvaluation {
        id: "SC-C05",
        category: ScenarioCategory::C,
        name: "Skewed Timestamps (C.timestamp < A.timestamp)",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

// ============================================================================
// Category D: Concurrent Cyclic Moves (SC-D01..SC-D02)
// ============================================================================

fn scenario_d01_two_node_cycle() -> ScenarioEvaluation {
    let doc_id = DocumentId::new();
    let actor_a = actor(0x11);
    let actor_b = actor(0x22);
    let viewer = actor(0x99);

    let mut peer_a =
        WeftDocument::create_document(doc_id, actor_a.clone(), "SC-D01 2-Cycle").expect("create");
    peer_a.upsert_actor("Peer A", 10).expect("up A");
    let x = peer_a
        .add_node(None, "X".into(), String::new(), None)
        .expect("X");
    let y = peer_a
        .add_node(None, "Y".into(), String::new(), Some(x))
        .expect("Y");
    let y_child = peer_a
        .add_node(Some(y), "Y Child".into(), String::new(), None)
        .expect("Y Child");
    peer_a.flush_commit().expect("flush init");

    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor_b.clone());
    sync_pair_fresh(&mut peer_a, &mut peer_b).expect("sync A->B");
    peer_b.upsert_actor("Peer B", 20).expect("up B");
    peer_b.flush_commit().expect("flush B");
    sync_pair_fresh(&mut peer_a, &mut peer_b).expect("sync B->A");

    let h0 = peer_a.heads();
    let mut doc_v = WeftDocument::empty_for_sync(doc_id, viewer.clone());
    sync_pair_fresh(&mut peer_a, &mut doc_v).expect("sync V");

    // 0x11 < 0x22 with equal move_seq -> Y wins (Y -> X), X -> Y is broken to root!
    peer_a.move_node(x, Some(y), None).expect("X -> Y");
    peer_b.move_node(y, Some(x), None).expect("Y -> X");
    peer_a.flush_commit().expect("fA");
    peer_b.flush_commit().expect("fB");

    sync_pair_fresh(&mut peer_a, &mut doc_v).expect("sync A->V");
    sync_pair_fresh(&mut peer_b, &mut doc_v).expect("sync B->V");
    let target = doc_v.heads();
    let digest = doc_v
        .compute_digest(&h0, &target, &[viewer])
        .expect("digest");

    let ground_truth = BTreeSet::from([
        (x, FacetLabel::Move),
        (x, FacetLabel::CycleResolved),
        (y, FacetLabel::Move),
    ]);
    let expected_conflicts = BTreeMap::from([(x, true), (y, false)]);
    let aux_checks = vec![
        check_cycle_payload(&digest, x, y, "SC-D01 X"),
        check_contributor_labels(&digest, x, &["Peer A", "Peer B"], "SC-D01 X"),
        check_move_payload(&digest, y, &[], &["X"], None, Some(x), "SC-D01 Y"),
        bool_check(
            AuxOracleKind::DagBoundaryIsolation,
            "SC-D01 non-moved child of cycled node omits spurious Move",
            entry_for(&digest, y_child).is_none(),
            Some("y_child emitted unexpected DiffEntry".into()),
        ),
    ];

    ScenarioEvaluation {
        id: "SC-D01",
        category: ScenarioCategory::D,
        name: "2-Node Concurrent Move Cycle (X <-> Y)",
        ambiguity_categories: vec![
            AmbiguityCategory::AutomaticRescueOrCycleDisplacementVsExplicitMove,
        ],
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_d02_three_node_cycle() -> ScenarioEvaluation {
    let doc_id = DocumentId::new();
    let a1 = actor(0x01);
    let a2 = actor(0x02);
    let a3 = actor(0x03);
    let viewer = actor(0x99);

    let mut r1 =
        WeftDocument::create_document(doc_id, a1.clone(), "SC-D02 3-Cycle").expect("create");
    r1.upsert_actor("Peer 1", 10).expect("u1");
    let nx = r1
        .add_node(None, "X".into(), String::new(), None)
        .expect("X");
    let ny = r1
        .add_node(None, "Y".into(), String::new(), Some(nx))
        .expect("Y");
    let nz = r1
        .add_node(None, "Z".into(), String::new(), Some(ny))
        .expect("Z");
    r1.flush_commit().expect("base");

    let mut r2 = WeftDocument::empty_for_sync(doc_id, a2.clone());
    let mut r3 = WeftDocument::empty_for_sync(doc_id, a3.clone());
    sync_pair_fresh(&mut r1, &mut r2).expect("s12");
    sync_pair_fresh(&mut r2, &mut r3).expect("s23");
    r2.upsert_actor("Peer 2", 20).expect("u2");
    r3.upsert_actor("Peer 3", 30).expect("u3");
    r2.flush_commit().expect("f2");
    r3.flush_commit().expect("f3");
    sync_pair_fresh(&mut r1, &mut r2).expect("s12'");
    sync_pair_fresh(&mut r2, &mut r3).expect("s23'");
    sync_pair_fresh(&mut r1, &mut r3).expect("s13'");
    let h0 = r1.heads();

    r1.move_node(nx, Some(ny), None).expect("X -> Y");
    r2.move_node(ny, Some(nz), None).expect("Y -> Z");
    r3.move_node(nz, Some(nx), None).expect("Z -> X");
    r1.flush_commit().expect("fr1");
    r2.flush_commit().expect("fr2");
    r3.flush_commit().expect("fr3");

    let mut doc_v = WeftDocument::empty_for_sync(doc_id, viewer.clone());
    sync_pair_fresh(&mut r1, &mut doc_v).expect("sv1");
    sync_pair_fresh(&mut r2, &mut doc_v).expect("sv2");
    sync_pair_fresh(&mut r3, &mut doc_v).expect("sv3");
    let target = doc_v.heads();
    let digest = doc_v
        .compute_digest(&h0, &target, &[viewer])
        .expect("digest");

    // 0x03 > 0x02 > 0x01 with equal move_seq -> Z -> X and Y -> Z win; X -> Y breaks to root.
    let ground_truth = BTreeSet::from([
        (nx, FacetLabel::Move),
        (nx, FacetLabel::CycleResolved),
        (ny, FacetLabel::Move),
        (nz, FacetLabel::Move),
    ]);
    let expected_conflicts = BTreeMap::from([(nx, true), (ny, false), (nz, false)]);
    let aux_checks = vec![
        check_cycle_payload(&digest, nx, ny, "SC-D02 X"),
        check_contributor_labels(&digest, nx, &["Peer 1", "Peer 2", "Peer 3"], "SC-D02 X"),
        check_move_payload(&digest, ny, &[], &["X", "Z"], None, Some(nz), "SC-D02 Y"),
        check_move_payload(&digest, nz, &[], &["X"], None, Some(nx), "SC-D02 Z"),
    ];

    ScenarioEvaluation {
        id: "SC-D02",
        category: ScenarioCategory::D,
        name: "3-Node Concurrent Move Cycle (X -> Y -> Z -> X)",
        ambiguity_categories: vec![
            AmbiguityCategory::AutomaticRescueOrCycleDisplacementVsExplicitMove,
        ],
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

// ============================================================================
// Category E: Concurrent Delete vs. Child Rescue (SC-E01..SC-E03)
// ============================================================================

struct CategoryEBase {
    doc_id: DocumentId,
    gp: NodeId,
    p: NodeId,
    c_old_stay: NodeId,
    g_old: NodeId,
    c_old_moved: NodeId,
    ext_m: NodeId,
    q: NodeId,
    pa: WeftDocument,
    pb: WeftDocument,
    viewer: WeftDocument,
    viewer_actor: ActorId,
    h0: Vec<ChangeHash>,
}

fn setup_category_e_base(title: &str) -> CategoryEBase {
    let doc_id = DocumentId::new();
    let pa_actor = actor(0x41);
    let pb_actor = actor(0x42);
    let viewer_actor = actor(0x43);

    let mut pa = WeftDocument::create_document(doc_id, pa_actor, title).expect("create");
    pa.upsert_actor("Deleter A", 10).expect("up A");
    let gp = pa
        .add_node(None, "Grandparent".into(), String::new(), None)
        .expect("GP");
    let p = pa
        .add_node(Some(gp), "Parent P".into(), String::new(), None)
        .expect("P");
    let c_old_stay = pa
        .add_node(Some(p), "C_old".into(), String::new(), None)
        .expect("C_old");
    let g_old = pa
        .add_node(Some(c_old_stay), "G_old".into(), String::new(), None)
        .expect("G_old");
    let c_old_moved = pa
        .add_node(
            Some(p),
            "C_old Moved".into(),
            String::new(),
            Some(c_old_stay),
        )
        .expect("C_old Moved");
    let ext_m = pa
        .add_node(None, "External M".into(), String::new(), Some(gp))
        .expect("M");
    let q = pa
        .add_node(None, "Surviving Q".into(), String::new(), Some(ext_m))
        .expect("Q");
    pa.flush_commit().expect("init");

    let mut pb = WeftDocument::empty_for_sync(doc_id, pb_actor);
    sync_pair_fresh(&mut pa, &mut pb).expect("sync A->B");
    pb.upsert_actor("Peer B", 20).expect("up B");
    pb.flush_commit().expect("flush B");
    sync_pair_fresh(&mut pa, &mut pb).expect("sync B->A");

    let h0 = pa.heads();
    let mut viewer = WeftDocument::empty_for_sync(doc_id, viewer_actor.clone());
    sync_pair_fresh(&mut pa, &mut viewer).expect("sync V");

    CategoryEBase {
        doc_id,
        gp,
        p,
        c_old_stay,
        g_old,
        c_old_moved,
        ext_m,
        q,
        pa,
        pb,
        viewer,
        viewer_actor,
        h0,
    }
}

fn scenario_e01_delete_parent_rescues_new_child() -> ScenarioEvaluation {
    let mut base = setup_category_e_base("SC-E01");
    let _ = base.doc_id;

    base.pa.delete_node_subtree(base.p).expect("del P");
    base.pa.flush_commit().expect("fA");

    let c_new = base
        .pb
        .add_node(Some(base.p), "C_new".into(), "fresh".into(), None)
        .expect("add C_new");
    base.pb.flush_commit().expect("fB");

    sync_pair_fresh(&mut base.pa, &mut base.viewer).expect("sync A->V");
    sync_pair_fresh(&mut base.pb, &mut base.viewer).expect("sync B->V");
    let target = base.viewer.heads();
    let digest = base
        .viewer
        .compute_digest(&base.h0, &target, &[base.viewer_actor])
        .expect("digest");

    let ground_truth = BTreeSet::from([
        (base.p, FacetLabel::Delete),
        (base.c_old_stay, FacetLabel::Delete),
        (base.g_old, FacetLabel::Delete),
        (base.c_old_moved, FacetLabel::Delete),
        (c_new, FacetLabel::Add),
        (c_new, FacetLabel::Rescued),
    ]);
    let expected_conflicts = BTreeMap::from([
        (base.p, false),
        (base.c_old_stay, false),
        (base.g_old, false),
        (base.c_old_moved, false),
        (c_new, true),
    ]);
    let aux_checks = vec![
        check_rescued_payload(&digest, c_new, base.p, Some(base.gp), "SC-E01 C_new"),
        check_contributor_labels(&digest, c_new, &["Deleter A", "Peer B"], "SC-E01 C_new"),
        check_tombstone_context(
            &digest,
            base.g_old,
            "G_old",
            &["Grandparent", "Parent P", "C_old"],
            "SC-E01 G_old",
        ),
        bool_check(
            AuxOracleKind::DagBoundaryIsolation,
            "SC-E01 rescued C_new has live path [Grandparent] without spurious Move",
            entry_for(&digest, c_new).is_some_and(|e| {
                e.current_path == vec!["Grandparent"]
                    && !e
                        .facets
                        .iter()
                        .any(|f| matches!(f, SemanticFacet::Move { .. }))
            }),
            Some("C_new path mismatch or spurious Move".into()),
        ),
    ];

    ScenarioEvaluation {
        id: "SC-E01",
        category: ScenarioCategory::E,
        name: "Concurrent Delete P vs. New Child C_new Rescue",
        ambiguity_categories: vec![
            AmbiguityCategory::AutomaticRescueOrCycleDisplacementVsExplicitMove,
            AmbiguityCategory::CascadeTombstoneVsConcurrentRescue,
        ],
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_e02_delete_parent_rescues_moved_child() -> ScenarioEvaluation {
    let mut base = setup_category_e_base("SC-E02");

    base.pa.delete_node_subtree(base.p).expect("del P");
    base.pa.flush_commit().expect("fA");

    base.pb
        .move_node(base.ext_m, Some(base.p), None)
        .expect("move M under P");
    base.pb.flush_commit().expect("fB");

    sync_pair_fresh(&mut base.pa, &mut base.viewer).expect("sync A->V");
    sync_pair_fresh(&mut base.pb, &mut base.viewer).expect("sync B->V");
    let target = base.viewer.heads();
    let digest = base
        .viewer
        .compute_digest(&base.h0, &target, &[base.viewer_actor])
        .expect("digest");

    let ground_truth = BTreeSet::from([
        (base.p, FacetLabel::Delete),
        (base.c_old_stay, FacetLabel::Delete),
        (base.g_old, FacetLabel::Delete),
        (base.c_old_moved, FacetLabel::Delete),
        (base.ext_m, FacetLabel::Move),
        (base.ext_m, FacetLabel::Rescued),
    ]);
    let expected_conflicts = BTreeMap::from([
        (base.p, false),
        (base.c_old_stay, false),
        (base.g_old, false),
        (base.c_old_moved, false),
        (base.ext_m, true),
    ]);
    let aux_checks = vec![
        check_rescued_payload(
            &digest,
            base.ext_m,
            base.p,
            Some(base.gp),
            "SC-E02 External M",
        ),
        check_move_payload(
            &digest,
            base.ext_m,
            &[],
            &["Grandparent"],
            None,
            Some(base.gp),
            "SC-E02 External M",
        ),
        check_contributor_labels(
            &digest,
            base.ext_m,
            &["Deleter A", "Peer B"],
            "SC-E02 External M",
        ),
    ];

    ScenarioEvaluation {
        id: "SC-E02",
        category: ScenarioCategory::E,
        name: "Concurrent Delete P vs. External Move M Rescue",
        ambiguity_categories: vec![
            AmbiguityCategory::AutomaticRescueOrCycleDisplacementVsExplicitMove,
            AmbiguityCategory::CascadeTombstoneVsConcurrentRescue,
        ],
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_e03_delete_subtree_vs_move_preexisting_child() -> ScenarioEvaluation {
    let mut base = setup_category_e_base("SC-E03");

    base.pa.delete_node_subtree(base.p).expect("del P");
    base.pa.flush_commit().expect("fA");

    base.pb
        .move_node(base.c_old_moved, Some(base.q), None)
        .expect("move C_old Moved under Q");
    base.pb.flush_commit().expect("fB");

    sync_pair_fresh(&mut base.pa, &mut base.viewer).expect("sync A->V");
    sync_pair_fresh(&mut base.pb, &mut base.viewer).expect("sync B->V");
    let target = base.viewer.heads();
    let digest = base
        .viewer
        .compute_digest(&base.h0, &target, &[base.viewer_actor])
        .expect("digest");

    let ground_truth = BTreeSet::from([
        (base.p, FacetLabel::Delete),
        (base.c_old_stay, FacetLabel::Delete),
        (base.g_old, FacetLabel::Delete),
        (base.c_old_moved, FacetLabel::Delete),
        (base.c_old_moved, FacetLabel::Move),
    ]);
    let expected_conflicts = BTreeMap::from([
        (base.p, false),
        (base.c_old_stay, false),
        (base.g_old, false),
        (base.c_old_moved, true),
    ]);
    let aux_checks = vec![
        check_tombstone_context(
            &digest,
            base.c_old_moved,
            "C_old Moved",
            &["Surviving Q"],
            "SC-E03 C_old Moved",
        ),
        check_move_payload(
            &digest,
            base.c_old_moved,
            &["Grandparent", "Parent P"],
            &["Surviving Q"],
            Some(base.p),
            Some(base.q),
            "SC-E03 C_old Moved",
        ),
        check_contributor_labels(
            &digest,
            base.c_old_moved,
            &["Deleter A", "Peer B"],
            "SC-E03 C_old Moved",
        ),
    ];

    ScenarioEvaluation {
        id: "SC-E03",
        category: ScenarioCategory::E,
        name: "Concurrent Delete Subtree vs. Pre-Existing Move Out",
        ambiguity_categories: vec![AmbiguityCategory::CascadeTombstoneVsConcurrentRescue],
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

// ============================================================================
// Category F: Rationale & Actor Attribution Edge Cases (SC-F01..SC-F04)
// ============================================================================

fn scenario_f01_checkpoint_subset_intersection() -> ScenarioEvaluation {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers("SC-F01 Checkpoints", "Reviewer", "Alice");

    let n1 = local_doc
        .add_node_with_jitter(None, "Node 1".into(), "v1".into(), None, &mut jitter)
        .expect("n1");
    let n2 = local_doc
        .add_node_with_jitter(None, "Node 2".into(), "v1".into(), Some(n1), &mut jitter)
        .expect("n2");
    let n3 = local_doc
        .add_node_with_jitter(None, "Node 3".into(), "v1".into(), Some(n2), &mut jitter)
        .expect("n3");
    let n4 = local_doc
        .add_node_with_jitter(None, "Node 4".into(), "v1".into(), Some(n3), &mut jitter)
        .expect("n4");
    let h_pre = local_doc.last_committed_heads().to_vec();
    let h0_edits = local_doc.flush_commit().expect("h0_edits");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");

    // Pre-window checkpoint by Alice on unrelated/pre-window edits must NOT leak into [h0..target].
    remote_doc
        .add_rationale_checkpoint(
            &h_pre,
            &h0_edits,
            "Pre-window setup".into(),
            1_765_000_000_100,
        )
        .expect("pre cp");
    let h0 = remote_doc.heads();
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync pre cp");

    // Alice edits N1 and renames N2 inside checkpointed span [h0..h1].
    remote_doc.edit_node_body(n1, "v2").expect("edit n1");
    remote_doc
        .rename_node(n2, "Node 2 Revised".into())
        .expect("rename n2");
    let h1 = remote_doc.flush_commit().expect("h1");
    let cp_ts = 1_765_000_005_432i64;
    let cp_id = remote_doc
        .add_rationale_checkpoint(&h0, &h1, "Refactored sections 1 & 2".into(), cp_ts)
        .expect("add cp");

    // Alice edits N3 outside the checkpointed span [h1..h2]; N4 remains untouched.
    remote_doc
        .edit_node_body(n3, "v2 without note")
        .expect("edit n3");
    remote_doc.flush_commit().expect("h2");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync back");

    let target = local_doc.heads();
    let digest = local_doc
        .compute_digest(&h0, &target, &[local_actor])
        .expect("digest");

    let ground_truth = BTreeSet::from([
        (n1, FacetLabel::Edit),
        (n2, FacetLabel::Rename),
        (n3, FacetLabel::Edit),
    ]);
    let expected_conflicts = BTreeMap::from([(n1, false), (n2, false), (n3, false)]);
    let aux_checks = vec![
        check_rationale_provided(
            &digest,
            n1,
            cp_id,
            "Refactored sections 1 & 2",
            "Alice",
            cp_ts,
            "SC-F01 N1",
        ),
        check_rationale_provided(
            &digest,
            n2,
            cp_id,
            "Refactored sections 1 & 2",
            "Alice",
            cp_ts,
            "SC-F01 N2",
        ),
        check_rationale_not_provided(&digest, n3, "SC-F01 N3"),
        bool_check(
            AuxOracleKind::DagBoundaryIsolation,
            "SC-F01 untouched N4 excluded and pure checkpoint commit adds no spurious entry",
            entry_for(&digest, n4).is_none() && digest.entries.len() == 3,
            Some(format!("entries={}", digest.entries.len())),
        ),
    ];

    ScenarioEvaluation {
        id: "SC-F01",
        category: ScenarioCategory::F,
        name: "Checkpoint Span Subset (start..end] ∩ Δ",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_f02_no_checkpoint_not_provided() -> ScenarioEvaluation {
    // Exercise WeftService<InMemoryStore> for commits with zero checkpoints.
    let (local_svc, _) = new_service("Reviewer");
    let (remote_svc, _) = new_service("Alice");

    let (doc_id, n1) = {
        let mut l = local_svc.lock().unwrap();
        let doc_id = l.create_document("SC-F02 No Checkpoint").expect("create");
        let n1 = l
            .add_node(doc_id, None, "Existing".into(), "v1".into(), None)
            .expect("n1");
        let h0 = l.flush_document(doc_id).expect("flush");
        l.mark_reviewed(doc_id, &h0).expect("mark reviewed h0");
        l.set_doc_shared(doc_id, true).expect("share");
        (doc_id, n1)
    };

    sync_services(&remote_svc, &local_svc, doc_id, "rev", "alice");

    let n2 = {
        let mut r = remote_svc.lock().unwrap();
        r.edit_node_body(doc_id, n1, "v2 without checkpoint")
            .expect("edit");
        let n2 = r
            .add_node(
                doc_id,
                None,
                "Added Without Note".into(),
                "body".into(),
                Some(n1),
            )
            .expect("add");
        r.flush_document(doc_id).expect("flush");
        n2
    };

    sync_services(&remote_svc, &local_svc, doc_id, "rev", "alice");
    let digest = local_svc
        .lock()
        .unwrap()
        .compute_digest(doc_id, None)
        .expect("compute digest");

    let ground_truth = BTreeSet::from([(n1, FacetLabel::Edit), (n2, FacetLabel::Add)]);
    let expected_conflicts = BTreeMap::from([(n1, false), (n2, false)]);
    let aux_checks = vec![
        check_rationale_not_provided(&digest, n1, "SC-F02 N1"),
        check_rationale_not_provided(&digest, n2, "SC-F02 N2"),
        check_contributor_labels(&digest, n1, &["Alice"], "SC-F02 N1"),
        check_contributor_labels(&digest, n2, &["Alice"], "SC-F02 N2"),
    ];

    ScenarioEvaluation {
        id: "SC-F02",
        category: ScenarioCategory::F,
        name: "Commits Without Checkpoint -> NotProvided",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_f03_unmapped_actor_with_opaque_author() -> ScenarioEvaluation {
    let doc_id = DocumentId::new();
    let local = actor(0x01);
    let unknown = actor(0x7E);

    let mut doc = WeftDocument::create_document(doc_id, local.clone(), "SC-F03 Unknown Actor")
        .expect("create");
    doc.upsert_actor("Reviewer", 100).expect("up");
    let n_ext = doc
        .add_node(None, "Original".into(), "body".into(), None)
        .expect("add");
    let h0 = doc.flush_commit().expect("h0");

    let mut raw = AutoCommit::load(&doc.save())
        .expect("load raw")
        .with_author(Some(Author::from(b"SyntheticAuthorHeader".to_vec())))
        .with_actor(unknown);
    let node_obj = lookup_raw_node_obj(&raw, n_ext);
    raw.put(&node_obj, "title", "External Update")
        .expect("put title");
    raw.commit_with(CommitOptions::default().with_time(1_765_000_050))
        .expect("commit");

    // Sync raw Automerge commit back into `doc`.
    let mut doc_state = SyncState::new();
    let mut raw_state = SyncState::new();
    for _ in 0..32 {
        let m_d = doc.generate_sync_message(&mut doc_state);
        let sent_d = m_d.is_some();
        if let Some(bytes) = m_d {
            let msg = automerge::sync::Message::decode(&bytes).expect("decode");
            raw.sync()
                .receive_sync_message(&mut raw_state, msg)
                .expect("raw recv");
        }
        let m_r = raw.sync().generate_sync_message(&mut raw_state);
        let sent_r = m_r.is_some();
        if let Some(msg) = m_r {
            doc.receive_sync_message(&mut doc_state, &msg.encode())
                .expect("doc recv");
        }
        if !sent_d && !sent_r {
            break;
        }
    }

    let target = doc.heads();
    let digest = doc.compute_digest(&h0, &target, &[local]).expect("digest");

    let ground_truth = BTreeSet::from([(n_ext, FacetLabel::Rename)]);
    let expected_conflicts = BTreeMap::from([(n_ext, false)]);
    let aux_checks = vec![
        check_rename_payload(&digest, n_ext, "Original", "External Update", "SC-F03"),
        check_contributor_labels(&digest, n_ext, &["Unknown actor (7e7e7e)"], "SC-F03"),
        bool_check(
            AuxOracleKind::ContributorLabels,
            "SC-F03 unknown actor flag set & opaque Author bytes never fabricated",
            entry_for(&digest, n_ext)
                .and_then(|e| e.contributors.first())
                .is_some_and(|c| {
                    c.is_unknown_actor
                        && c.short_id == "7e7e7e"
                        && !c.display_label.contains("SyntheticAuthorHeader")
                        && c.latest_timestamp_ms == Some(1_765_000_050_000)
                }),
            Some("unknown actor metadata check failed".into()),
        ),
        check_rationale_not_provided(&digest, n_ext, "SC-F03"),
    ];

    ScenarioEvaluation {
        id: "SC-F03",
        category: ScenarioCategory::F,
        name: "Unmapped ActorId + Opaque Change::author()",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

fn scenario_f04_duplicate_sam_disambiguation() -> ScenarioEvaluation {
    let doc_id = DocumentId::new();
    let local = actor(0x01);
    let sam_1 = actor(0x11);
    let sam_2 = actor(0x22);

    let mut doc =
        WeftDocument::create_document(doc_id, local.clone(), "SC-F04 Sam").expect("create");
    doc.upsert_actor("Reviewer", 100).expect("up rev");
    let n_sam = doc
        .add_node(None, "Shared Doc".into(), "init".into(), None)
        .expect("n_sam");
    let h0 = doc.flush_commit().expect("h0");

    let mut r1 = WeftDocument::open_document(doc_id, &doc.save(), sam_1).expect("open s1");
    r1.upsert_actor("Sam", 200).expect("up s1");
    r1.edit_node_body(n_sam, "edited by sam 1").expect("e1");
    r1.flush_commit().expect("f1");

    let mut r2 = WeftDocument::open_document(doc_id, &doc.save(), sam_2).expect("open s2");
    r2.upsert_actor("Sam", 300).expect("up s2");
    r2.rename_node(n_sam, "Shared by Sam 2".into()).expect("r2");
    r2.flush_commit().expect("f2");

    sync_pair_fresh(&mut doc, &mut r1).expect("sync 1");
    sync_pair_fresh(&mut doc, &mut r2).expect("sync 2");
    let target = doc.heads();
    let digest = doc.compute_digest(&h0, &target, &[local]).expect("digest");

    let ground_truth = BTreeSet::from([(n_sam, FacetLabel::Edit), (n_sam, FacetLabel::Rename)]);
    let expected_conflicts = BTreeMap::from([(n_sam, true)]);
    let aux_checks = vec![
        check_contributor_labels(&digest, n_sam, &["Sam (111111)", "Sam (222222)"], "SC-F04"),
        check_rename_payload(&digest, n_sam, "Shared Doc", "Shared by Sam 2", "SC-F04"),
        check_rationale_not_provided(&digest, n_sam, "SC-F04"),
    ];

    ScenarioEvaluation {
        id: "SC-F04",
        category: ScenarioCategory::F,
        name: "Duplicate \"Sam\" Short-ID Disambiguation",
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth,
        expected_conflicts,
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

// ============================================================================
// Category G: Document-Level Renames (SC-G01..SC-G04, Stage 6d, `FR-033`)
// ============================================================================

fn check_document_rename_payload(
    digest: &DiffDigest,
    expected_old: &str,
    expected_new: &str,
    label: &str,
) -> AuxOracleCheck {
    match &digest.document_rename {
        Some(rename) => bool_check(
            AuxOracleKind::RenameTitle,
            format!("{label} document rename old/new title"),
            rename.old_title == expected_old && rename.new_title == expected_new,
            Some(format!(
                "expected ({expected_old:?} -> {expected_new:?}), got ({:?} -> {:?})",
                rename.old_title, rename.new_title
            )),
        ),
        None => bool_check(
            AuxOracleKind::RenameTitle,
            format!("{label} document rename old/new title"),
            false,
            Some("missing document_rename".into()),
        ),
    }
}

fn check_document_contributors(
    digest: &DiffDigest,
    expected_labels: &[&str],
    label: &str,
) -> AuxOracleCheck {
    let expected: BTreeSet<String> = expected_labels.iter().map(|s| (*s).to_string()).collect();
    let actual: Option<BTreeSet<String>> = digest.document_rename.as_ref().map(|r| {
        r.contributors
            .iter()
            .map(|c| c.display_label.clone())
            .collect()
    });
    bool_check(
        AuxOracleKind::ContributorLabels,
        format!("{label} document rename contributor labels"),
        actual.as_ref() == Some(&expected),
        Some(format!("expected {expected:?}, got {actual:?}")),
    )
}

fn check_document_rationale_not_provided(digest: &DiffDigest, label: &str) -> AuxOracleCheck {
    let actual = digest
        .document_rename
        .as_ref()
        .map(|r| r.rationales.clone());
    bool_check(
        AuxOracleKind::RationaleStatus,
        format!("{label} document rename RationaleStatus::NotProvided"),
        actual.as_deref() == Some(&[RationaleStatus::NotProvided][..]),
        Some(format!("got {actual:?}")),
    )
}

fn scenario_g01_isolated_remote_document_rename() -> CorpusSpec {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers("SC-G01 Plan", "Reviewer", "Alice");
    let n1 = local_doc
        .add_node_with_jitter(None, "Scope".into(), "v1".into(), None, &mut jitter)
        .expect("n1");
    local_doc.flush_commit().expect("flush");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");

    // The reviewer's own rename is excluded from the reviewer's digest (`FR-025`).
    let h_own_start = local_doc.heads();
    local_doc
        .set_title("SC-G01 Plan (reviewer)")
        .expect("own rename");
    let h_own_end = local_doc.flush_commit().expect("flush own");
    let own_digest = local_doc
        .compute_digest(&h_own_start, &h_own_end, std::slice::from_ref(&local_actor))
        .expect("own digest");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync own rename");

    let h0 = local_doc.heads();
    remote_doc
        .set_title("SC-G01 Plan v2")
        .expect("remote rename");
    remote_doc.flush_commit().expect("flush remote");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync back");
    let target = local_doc.heads();
    let digest = local_doc
        .compute_digest(&h0, &target, &[local_actor])
        .expect("digest");

    let aux_checks = vec![
        check_document_rename_payload(
            &digest,
            "SC-G01 Plan (reviewer)",
            "SC-G01 Plan v2",
            "SC-G01",
        ),
        check_document_contributors(&digest, &["Alice"], "SC-G01"),
        check_document_rationale_not_provided(&digest, "SC-G01"),
        bool_check(
            AuxOracleKind::SoloLocalExclusion,
            "SC-G01 reviewer's own document rename is not reported",
            own_digest.document_rename.is_none() && own_digest.entries.is_empty(),
            Some(format!("own digest: {:?}", own_digest.document_rename)),
        ),
        bool_check(
            AuxOracleKind::DagBoundaryIsolation,
            "SC-G01 title change adds no section entry",
            digest.entries.is_empty() && entry_for(&digest, n1).is_none(),
            Some(format!("entries={}", digest.entries.len())),
        ),
    ];

    CorpusSpec {
        eval: ScenarioEvaluation {
            id: "SC-G01",
            category: ScenarioCategory::G,
            name: "Isolated Remote Document Rename",
            ambiguity_categories: Vec::new(),
            digest,
            ground_truth: BTreeSet::new(),
            expected_conflicts: BTreeMap::new(),
            expected_solo_excluded: 0,
            solo_node_ids: Vec::new(),
            aux_checks,
        },
        doc_ground_truth: BTreeSet::from([FacetLabel::Rename]),
        expected_doc_conflict: Some(false),
    }
}

fn scenario_g02_concurrent_lww_overridden_document_rename() -> CorpusSpec {
    let doc_id = DocumentId::new();
    let actor_a = actor(0xFF);
    let actor_b = actor(0x55);
    let actor_c = actor(0x10);

    let mut peer_a =
        WeftDocument::create_document(doc_id, actor_a.clone(), "SC-G02 Spec").expect("create");
    peer_a.upsert_actor("Peer A", 10).expect("up A");
    peer_a
        .add_node(None, "Init".into(), "body".into(), None)
        .expect("add");
    peer_a.flush_commit().expect("H0");

    let mut peer_c = WeftDocument::empty_for_sync(doc_id, actor_c.clone());
    sync_pair_fresh(&mut peer_a, &mut peer_c).expect("sync H0->C");
    peer_c.upsert_actor("Peer C", 20).expect("up C");
    peer_c.flush_commit().expect("flush C actor");
    sync_pair_fresh(&mut peer_a, &mut peer_c).expect("sync C actor->A");

    // Peer A bumps its op counter so its final "SC-G02 Spec" wins last-writer-wins.
    for temp in ["Temp 1", "Temp 2", "Temp 3"] {
        peer_a.set_title(temp).expect("temp rename");
    }
    peer_a.set_title("SC-G02 Spec").expect("back to Spec");
    let h_a = peer_a.flush_commit().expect("H_A");

    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor_b.clone());
    sync_pair_fresh(&mut peer_a, &mut peer_b).expect("sync H_A->B");

    peer_c.set_title("SC-G02 Alt").expect("C rename");
    peer_c.flush_commit().expect("H_C");
    sync_pair_fresh(&mut peer_b, &mut peer_c).expect("sync C->B");
    let h_ac = peer_b.heads();

    let title_after = peer_b.title().expect("title after");
    let digest = peer_b
        .compute_digest(&h_a, &h_ac, &[actor_b])
        .expect("digest");

    let aux_checks = vec![
        bool_check(
            AuxOracleKind::DagBoundaryIsolation,
            "SC-G02 LWW keeps the visible title and excludes pre-join renames",
            title_after == "SC-G02 Spec",
            Some(format!("title after = {title_after:?}")),
        ),
        check_document_rename_payload(&digest, "SC-G02 Spec", "SC-G02 Alt", "SC-G02"),
        check_document_contributors(&digest, &["Peer C"], "SC-G02"),
    ];

    CorpusSpec {
        eval: ScenarioEvaluation {
            id: "SC-G02",
            category: ScenarioCategory::G,
            name: "Concurrent LWW-Overridden Document Rename",
            ambiguity_categories: vec![AmbiguityCategory::LwwOverriddenConcurrentWrite],
            digest,
            ground_truth: BTreeSet::new(),
            expected_conflicts: BTreeMap::new(),
            expected_solo_excluded: 0,
            solo_node_ids: Vec::new(),
            aux_checks,
        },
        doc_ground_truth: BTreeSet::from([FacetLabel::Rename]),
        expected_doc_conflict: Some(true),
    }
}

fn scenario_g03_document_rename_and_revert() -> CorpusSpec {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, _jitter) =
        init_two_peers("SC-G03 Notes", "Reviewer", "Remote");
    let h0 = local_doc.heads();

    remote_doc.set_title("SC-G03 Draft").expect("rename");
    remote_doc.flush_commit().expect("c1");
    remote_doc.set_title("SC-G03 Notes").expect("revert");
    remote_doc.flush_commit().expect("c2");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync back");
    let target = local_doc.heads();
    let digest = local_doc
        .compute_digest(&h0, &target, &[local_actor])
        .expect("digest");

    let aux_checks = vec![
        check_document_rename_payload(&digest, "SC-G03 Notes", "SC-G03 Draft", "SC-G03"),
        check_document_contributors(&digest, &["Remote"], "SC-G03"),
    ];

    CorpusSpec {
        eval: ScenarioEvaluation {
            id: "SC-G03",
            category: ScenarioCategory::G,
            name: "Document Rename-and-Revert Churn",
            ambiguity_categories: vec![AmbiguityCategory::IntraWindowEditRevertCancellation],
            digest,
            ground_truth: BTreeSet::new(),
            expected_conflicts: BTreeMap::new(),
            expected_solo_excluded: 0,
            solo_node_ids: Vec::new(),
            aux_checks,
        },
        doc_ground_truth: BTreeSet::from([FacetLabel::Rename]),
        expected_doc_conflict: Some(true),
    }
}

fn scenario_g04_document_rename_with_rationale_and_section_edit() -> CorpusSpec {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers("SC-G04 Spec", "Reviewer", "Alice");
    let n1 = local_doc
        .add_node_with_jitter(None, "Scope".into(), "v1".into(), None, &mut jitter)
        .expect("n1");
    local_doc.flush_commit().expect("flush");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");
    let h0 = remote_doc.heads();

    remote_doc
        .set_title("SC-G04 Spec (approved)")
        .expect("rename");
    remote_doc.edit_node_body(n1, "v2").expect("edit");
    let h1 = remote_doc.flush_commit().expect("h1");
    let cp_ts = 1_765_000_009_000_i64;
    let cp_id = remote_doc
        .add_rationale_checkpoint(&h0, &h1, "Scope approved by the group".into(), cp_ts)
        .expect("checkpoint");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync back");
    let target = local_doc.heads();
    let digest = local_doc
        .compute_digest(&h0, &target, &[local_actor])
        .expect("digest");

    let doc_rationale_ok = digest.document_rename.as_ref().is_some_and(|r| {
        matches!(
            r.rationales.as_slice(),
            [RationaleStatus::Provided { checkpoint_id, note, author, created_at_ms }]
                if *checkpoint_id == cp_id
                    && note == "Scope approved by the group"
                    && author.display_label == "Alice"
                    && *created_at_ms == cp_ts
        )
    });
    let aux_checks = vec![
        check_document_rename_payload(&digest, "SC-G04 Spec", "SC-G04 Spec (approved)", "SC-G04"),
        bool_check(
            AuxOracleKind::RationaleStatus,
            "SC-G04 document rename RationaleStatus::Provided",
            doc_rationale_ok,
            Some(format!(
                "got {:?}",
                digest.document_rename.as_ref().map(|r| &r.rationales)
            )),
        ),
        check_rationale_provided(
            &digest,
            n1,
            cp_id,
            "Scope approved by the group",
            "Alice",
            cp_ts,
            "SC-G04 N1",
        ),
    ];

    CorpusSpec {
        eval: ScenarioEvaluation {
            id: "SC-G04",
            category: ScenarioCategory::G,
            name: "Document Rename With Rationale + Section Edit",
            ambiguity_categories: Vec::new(),
            digest,
            ground_truth: BTreeSet::from([(n1, FacetLabel::Edit)]),
            expected_conflicts: BTreeMap::from([(n1, false)]),
            expected_solo_excluded: 0,
            solo_node_ids: Vec::new(),
            aux_checks,
        },
        doc_ground_truth: BTreeSet::from([FacetLabel::Rename]),
        expected_doc_conflict: Some(false),
    }
}

// ---------------------------------------------------------------------------
// Category H: Formatting Changes (SC-H01..SC-H05, Stage 6e, `FR-036`)
// ---------------------------------------------------------------------------

fn h_run(text: &str, marks: InlineMarks) -> InlineSpan {
    InlineSpan {
        text: text.into(),
        marks,
    }
}

fn h_plain(text: &str) -> InlineSpan {
    h_run(text, InlineMarks::default())
}

fn h_bold(text: &str) -> InlineSpan {
    h_run(
        text,
        InlineMarks {
            bold: true,
            ..InlineMarks::default()
        },
    )
}

fn h_italic(text: &str) -> InlineSpan {
    h_run(
        text,
        InlineMarks {
            italic: true,
            ..InlineMarks::default()
        },
    )
}

fn h_block(block_type: BlockType, parents: Vec<ParentKind>, spans: Vec<InlineSpan>) -> BodyBlock {
    BodyBlock {
        level: (block_type == BlockType::Heading).then_some(1),
        block_type,
        parents,
        row_start: false,
        cell_start: false,
        spans,
    }
}

fn h_para(spans: Vec<InlineSpan>) -> BodyBlock {
    h_block(BlockType::Paragraph, Vec::new(), spans)
}

fn h_heading(text: &str) -> BodyBlock {
    h_block(BlockType::Heading, Vec::new(), vec![h_plain(text)])
}

fn check_formatting_changed(
    digest: &DiffDigest,
    node_id: NodeId,
    expected: bool,
    label: &str,
) -> AuxOracleCheck {
    let found = entry_for(digest, node_id).and_then(|e| {
        e.facets.iter().find_map(|f| match f {
            SemanticFacet::Edit {
                formatting_changed, ..
            } => Some(*formatting_changed),
            _ => None,
        })
    });
    bool_check(
        AuxOracleKind::FormattingChanged,
        format!("{label} formatting_changed = {expected}"),
        found == Some(expected),
        Some(format!("got {found:?}")),
    )
}

/// A rich section on both peers, `h0` at the shared state.
fn h_setup(
    title: &str,
    bodies: &[Vec<BodyBlock>],
) -> (
    ActorId,
    WeftDocument,
    WeftDocument,
    Vec<NodeId>,
    Vec<ChangeHash>,
) {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers(title, "Reviewer", "Alice");
    let mut after = None;
    let mut ids = Vec::new();
    for (i, blocks) in bodies.iter().enumerate() {
        let id = local_doc
            .add_node_with_jitter(
                None,
                format!("Section {}", i + 1),
                String::new(),
                after,
                &mut jitter,
            )
            .expect("add section");
        local_doc
            .edit_node_body_blocks(id, blocks)
            .expect("rich body");
        after = Some(id);
        ids.push(id);
    }
    local_doc.flush_commit().expect("flush");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");
    let h0 = local_doc.heads();
    (local_actor, local_doc, remote_doc, ids, h0)
}

fn h_digest(
    local_actor: ActorId,
    local_doc: &mut WeftDocument,
    remote_doc: &mut WeftDocument,
    h0: &[ChangeHash],
) -> DiffDigest {
    remote_doc.flush_commit().expect("flush remote");
    sync_pair_fresh(local_doc, remote_doc).expect("sync back");
    let target = local_doc.heads();
    local_doc
        .compute_digest(h0, &target, &[local_actor])
        .expect("digest")
}

fn h_eval(
    id: &'static str,
    name: &'static str,
    digest: DiffDigest,
    edited: &[(NodeId, bool)],
    aux_checks: Vec<AuxOracleCheck>,
) -> ScenarioEvaluation {
    ScenarioEvaluation {
        id,
        category: ScenarioCategory::H,
        name,
        ambiguity_categories: Vec::new(),
        digest,
        ground_truth: edited.iter().map(|&(n, _)| (n, FacetLabel::Edit)).collect(),
        expected_conflicts: edited.iter().copied().collect(),
        expected_solo_excluded: 0,
        solo_node_ids: Vec::new(),
        aux_checks,
    }
}

/// SC-H01: a remote peer bolds a word in one section and types a new bold sentence in another.
fn scenario_h01_bold_a_word() -> ScenarioEvaluation {
    let (local_actor, mut local_doc, mut remote_doc, ids, h0) = h_setup(
        "SC-H01 Bold",
        &[
            vec![
                h_heading("Goals"),
                h_para(vec![h_plain("ship the sync layer")]),
            ],
            vec![h_heading("Notes"), h_para(vec![h_plain("first.")])],
        ],
    );
    let (n_bold, n_typed) = (ids[0], ids[1]);
    remote_doc
        .edit_node_body_blocks(
            n_bold,
            &[
                h_heading("Goals"),
                h_para(vec![
                    h_plain("ship the "),
                    h_bold("sync"),
                    h_plain(" layer"),
                ]),
            ],
        )
        .expect("bold");
    remote_doc
        .edit_node_body_blocks(
            n_typed,
            &[
                h_heading("Notes"),
                h_para(vec![h_plain("first. "), h_bold("Second, bold.")]),
            ],
        )
        .expect("typed");
    let digest = h_digest(local_actor, &mut local_doc, &mut remote_doc, &h0);
    let aux_checks = vec![
        check_formatting_changed(&digest, n_bold, true, "SC-H01 bolded word"),
        check_edit_payload(&digest, n_bold, "SC-H01", |b, a| {
            if b == a && a == "Goals\nship the sync layer" {
                Ok(())
            } else {
                Err(format!("got before={b:?}, after={a:?}"))
            }
        }),
        check_formatting_changed(&digest, n_typed, false, "SC-H01 new bold text"),
        check_contributor_labels(&digest, n_bold, &["Alice"], "SC-H01"),
    ];
    h_eval(
        "SC-H01",
        "Bold a Word; Type New Bold Text",
        digest,
        &[(n_bold, false), (n_typed, false)],
        aux_checks,
    )
}

/// SC-H02: a paragraph becomes a heading in one section; a list item is indented in another.
fn scenario_h02_heading_and_list_indent() -> ScenarioEvaluation {
    let item = |text: &str, parents: Vec<ParentKind>| {
        h_block(BlockType::UnorderedListItem, parents, vec![h_plain(text)])
    };
    let (local_actor, mut local_doc, mut remote_doc, ids, h0) = h_setup(
        "SC-H02 Blocks",
        &[
            vec![
                h_heading("Plan"),
                h_para(vec![h_plain("Milestones")]),
                h_para(vec![h_plain("M1 in May")]),
            ],
            vec![item("design", vec![]), item("review", vec![])],
        ],
    );
    let (n_heading, n_list) = (ids[0], ids[1]);
    remote_doc
        .edit_node_body_blocks(
            n_heading,
            &[
                h_heading("Plan"),
                h_heading("Milestones"),
                h_para(vec![h_plain("M1 in May")]),
            ],
        )
        .expect("heading");
    remote_doc
        .edit_node_body_blocks(
            n_list,
            &[
                item("design", vec![]),
                item("review", vec![ParentKind::UnorderedListItem]),
            ],
        )
        .expect("indent");
    let digest = h_digest(local_actor, &mut local_doc, &mut remote_doc, &h0);
    let aux_checks = vec![
        check_formatting_changed(&digest, n_heading, true, "SC-H02 paragraph to heading"),
        check_formatting_changed(&digest, n_list, true, "SC-H02 list indent"),
        check_contributor_labels(&digest, n_list, &["Alice"], "SC-H02"),
    ];
    h_eval(
        "SC-H02",
        "Paragraph to Heading; List Item Indent",
        digest,
        &[(n_heading, false), (n_list, false)],
        aux_checks,
    )
}

/// SC-H03: one window holds a text edit and a formatting change in the same section.
fn scenario_h03_text_and_formatting_in_one_window() -> ScenarioEvaluation {
    let (local_actor, mut local_doc, mut remote_doc, ids, h0) = h_setup(
        "SC-H03 Mixed",
        &[vec![
            h_heading("Risks"),
            h_para(vec![h_plain("latency under load")]),
        ]],
    );
    let n = ids[0];
    remote_doc
        .edit_node_body_blocks(
            n,
            &[
                h_heading("Risks"),
                h_para(vec![h_italic("latency"), h_plain(" under heavy load")]),
            ],
        )
        .expect("edit and format");
    let digest = h_digest(local_actor, &mut local_doc, &mut remote_doc, &h0);
    let aux_checks = vec![
        check_formatting_changed(&digest, n, true, "SC-H03"),
        check_edit_payload(&digest, n, "SC-H03", |b, a| {
            if b.contains("under load") && a.contains("under heavy load") {
                Ok(())
            } else {
                Err(format!("got before={b:?}, after={a:?}"))
            }
        }),
    ];
    h_eval(
        "SC-H03",
        "Text Edit + Formatting in One Window",
        digest,
        &[(n, false)],
        aux_checks,
    )
}

/// SC-H04: two remote peers format different words of one section concurrently.
fn scenario_h04_concurrent_formatting_by_two_peers() -> ScenarioEvaluation {
    let doc_id = DocumentId::new();
    let mut jitter = SeededJitter::new(0x5EED_0008);
    let (actor_a, actor_b, viewer) = (actor(0x11), actor(0x22), actor(0x99));
    let mut peer_a =
        WeftDocument::create_document(doc_id, actor_a, "SC-H04 Concurrent").expect("create");
    peer_a.upsert_actor("Peer A", 100).expect("up A");
    let n = peer_a
        .add_node_with_jitter(None, "Target".into(), String::new(), None, &mut jitter)
        .expect("n");
    let base = vec![h_heading("Plan"), h_para(vec![h_plain("alpha beta gamma")])];
    peer_a.edit_node_body_blocks(n, &base).expect("rich");
    peer_a.flush_commit().expect("flush A");
    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor_b);
    sync_pair_fresh(&mut peer_a, &mut peer_b).expect("sync A->B");
    peer_b.upsert_actor("Peer B", 200).expect("up B");
    peer_b.flush_commit().expect("flush B");
    sync_pair_fresh(&mut peer_a, &mut peer_b).expect("sync B->A");
    let mut doc_v = WeftDocument::empty_for_sync(doc_id, viewer.clone());
    sync_pair_fresh(&mut peer_a, &mut doc_v).expect("sync V");
    let h0 = doc_v.heads();

    peer_a
        .edit_node_body_blocks(
            n,
            &[
                h_heading("Plan"),
                h_para(vec![h_bold("alpha"), h_plain(" beta gamma")]),
            ],
        )
        .expect("A bolds");
    peer_a.flush_commit().expect("flush A edit");
    peer_b
        .edit_node_body_blocks(
            n,
            &[
                h_heading("Plan"),
                h_para(vec![h_plain("alpha beta "), h_italic("gamma")]),
            ],
        )
        .expect("B italicizes");
    peer_b.flush_commit().expect("flush B edit");
    sync_pair_fresh(&mut peer_a, &mut doc_v).expect("sync A->V");
    sync_pair_fresh(&mut peer_b, &mut doc_v).expect("sync B->V");
    let target = doc_v.heads();
    let digest = doc_v
        .compute_digest(&h0, &target, &[viewer])
        .expect("digest");

    let merged_ok = doc_v
        .project_tree(None)
        .ok()
        .and_then(|t| t.nodes.get(&n).and_then(|node| node.body_blocks.clone()))
        == Some(vec![
            h_heading("Plan"),
            h_para(vec![h_bold("alpha"), h_plain(" beta "), h_italic("gamma")]),
        ]);
    let aux_checks = vec![
        check_formatting_changed(&digest, n, true, "SC-H04"),
        check_contributor_labels(&digest, n, &["Peer A", "Peer B"], "SC-H04"),
        bool_check(
            AuxOracleKind::FormattingChanged,
            "SC-H04 both formats survive the merge",
            merged_ok,
            None,
        ),
    ];
    h_eval(
        "SC-H04",
        "Concurrent Formatting by Two Peers",
        digest,
        &[(n, true)],
        aux_checks,
    )
}

/// SC-H05: a remote peer formats a plain section for the first time.
fn scenario_h05_first_formatting_of_a_plain_body() -> ScenarioEvaluation {
    let (_doc_id, local_actor, _remote_actor, mut local_doc, mut remote_doc, mut jitter) =
        init_two_peers("SC-H05 First Format", "Reviewer", "Alice");
    let n = local_doc
        .add_node_with_jitter(
            None,
            "Summary".into(),
            "Weft keeps sections apart.\nEach has its own history.".into(),
            None,
            &mut jitter,
        )
        .expect("n");
    local_doc.flush_commit().expect("flush");
    sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync");
    let h0 = local_doc.heads();

    remote_doc
        .edit_node_body_blocks(
            n,
            &[
                h_para(vec![
                    h_plain("Weft keeps sections "),
                    h_bold("apart"),
                    h_plain("."),
                ]),
                h_para(vec![h_plain("Each has its own history.")]),
            ],
        )
        .expect("first format");
    let digest = h_digest(local_actor, &mut local_doc, &mut remote_doc, &h0);
    let aux_checks = vec![
        check_formatting_changed(&digest, n, true, "SC-H05"),
        check_edit_payload(&digest, n, "SC-H05", |b, a| {
            if b == a && a == "Weft keeps sections apart.\nEach has its own history." {
                Ok(())
            } else {
                Err(format!("got before={b:?}, after={a:?}"))
            }
        }),
        check_contributor_labels(&digest, n, &["Alice"], "SC-H05"),
    ];
    h_eval(
        "SC-H05",
        "First Formatting of a Plain Section",
        digest,
        &[(n, false)],
        aux_checks,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn scoring_math_handles_imperfect_predictions_and_edge_cases() {
        assert_eq!(compute_prf(0, 0, 0), (1.0, 1.0, 1.0));
        assert_eq!(compute_prf(0, 2, 0), (0.0, 0.0, 0.0));
        assert_eq!(compute_prf(0, 0, 2), (0.0, 0.0, 0.0));
        let (p, r, f1) = compute_prf(3, 1, 2);
        assert!((p - 0.75).abs() < 1e-12);
        assert!((r - 0.60).abs() < 1e-12);
        assert!((f1 - (2.0 * 0.75 * 0.60 / 1.35)).abs() < 1e-12);

        let n1 = NodeId(Uuid::from_u128(1));
        let n2 = NodeId(Uuid::from_u128(2));
        let gt = BTreeSet::from([(n1, FacetLabel::Rescued), (n2, FacetLabel::Edit)]);
        let pred = BTreeSet::from([(n1, FacetLabel::Move), (n2, FacetLabel::Rename)]);
        let mut counts = BTreeMap::new();
        let move_conf = accumulate_node_confusions(&gt, &pred, &mut counts);
        assert_eq!(move_conf, 1);
        assert_eq!(
            counts.get(&(Some(FacetLabel::Rescued), Some(FacetLabel::Move))),
            Some(&1)
        );
        assert_eq!(
            counts.get(&(Some(FacetLabel::Edit), Some(FacetLabel::Rename))),
            Some(&1)
        );
    }
}
