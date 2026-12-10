use std::process::Command;

use weft_core::{RationaleStatus, WeftDocument};
use weft_eval::{
    assert_replicas_converged, assert_valid_projected_tree, generate_workload,
    sync_pair_with_states, TailWindow, WorkloadSpec, DEFAULT_WORKLOAD_SEED,
};

#[test]
fn matrix_3x3_covers_all_nine_workload_cells_and_validates_dims() {
    let matrix = WorkloadSpec::matrix_3x3();
    let ids: Vec<&str> = matrix.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "W_50_100",
            "W_50_1000",
            "W_50_10000",
            "W_500_100",
            "W_500_1000",
            "W_500_10000",
            "W_2000_100",
            "W_2000_1000",
            "W_2000_10000",
        ]
    );

    assert!(WorkloadSpec::for_dims(0, 100, DEFAULT_WORKLOAD_SEED).is_err());
    assert!(WorkloadSpec::for_dims(50, 1, DEFAULT_WORKLOAD_SEED).is_err());
    let custom = WorkloadSpec::for_dims(25, 40, DEFAULT_WORKLOAD_SEED).expect("valid custom");
    assert_eq!(custom.live_nodes, 25);
    assert_eq!(custom.total_changes, 40);
}

#[test]
fn w_50_100_deterministic_generation_exact_metrics_and_windows() {
    let spec = WorkloadSpec::for_dims(50, 100, DEFAULT_WORKLOAD_SEED).expect("W_50_100 spec");
    assert_eq!(spec.id, "W_50_100");

    let mut first = generate_workload(&spec).expect("first W_50_100 generation");
    let second = generate_workload(&spec).expect("second W_50_100 generation");

    // Strict determinism across identical seed runs.
    assert_eq!(first.saved_doc_bytes, second.saved_doc_bytes);
    assert_eq!(first.target_heads, second.target_heads);
    assert_eq!(first.tail_10_heads, second.tail_10_heads);
    assert_eq!(first.tail_50_heads, second.tail_50_heads);
    assert_eq!(first.tail_100_heads, second.tail_100_heads);

    let tree_a = first.doc.project_tree(None).expect("project first");
    let tree_b = second.doc.project_tree(None).expect("project second");
    assert_eq!(tree_a, tree_b);
    assert_valid_projected_tree(&tree_a);

    // Exact node, tombstone, change, and checkpoint counts.
    assert_eq!(tree_a.nodes.len(), 50);
    assert_eq!(first.verified_live_nodes, 50);
    assert_eq!(tree_a.tombstones.len(), spec.tombstone_count);
    assert!((2..=6).contains(&tree_a.tombstones.len()));

    let all_changes = first
        .doc
        .changes_between(&[], &first.target_heads)
        .expect("all changes");
    assert_eq!(all_changes.len(), 100);
    assert_eq!(first.verified_total_changes, 100);

    let cps = first.doc.get_checkpoints(None).expect("checkpoints");
    assert_eq!(cps.len(), spec.checkpoint_count);
    assert!(cps.len() >= 3);

    // Exact tail window change counts (`10%`, `50%`, `100%`) and non-empty semantic digests.
    let mut saw_provided_rationale = false;
    for window in TailWindow::ALL {
        let start = first.window_start_heads(window).to_vec();
        let delta = first
            .doc
            .changes_between(&start, &first.target_heads)
            .expect("window changes");
        assert_eq!(
            delta.len(),
            window.expected_changes(spec.total_changes),
            "window {:?} mismatch",
            window
        );

        let digest = first
            .doc
            .compute_digest(&start, &first.target_heads, &[first.local_actor.clone()])
            .expect("compute_digest");
        assert!(!digest.entries.is_empty());
        if digest.entries.iter().any(|e| {
            e.rationales
                .iter()
                .any(|r| matches!(r, RationaleStatus::Provided { .. }))
        }) {
            saw_provided_rationale = true;
        }
    }
    assert!(
        saw_provided_rationale,
        "at least one tail window must surface Provided rationale metadata"
    );

    // Pre-synchronized PeerA + PeerB diverge cleanly and converge identically to `first.doc`.
    let mut pa = first.peer_a_base.clone();
    let mut pb = first.peer_b_diverged.clone();
    let mut sa = first.peer_a_sync_state.clone();
    let mut sb = first.peer_b_sync_state.clone();
    let frames = sync_pair_with_states(&mut pa, &mut pb, &mut sa, &mut sb).expect("sync pair");
    assert!(frames > 0);
    assert_replicas_converged(&mut [pa, pb, first.doc.clone()]);

    // Archive and save roundtrips succeed cleanly.
    let (imported, last_seen) =
        WeftDocument::import_weft(&first.weft_archive_bytes, first.local_actor.clone())
            .expect("import_weft");
    assert_eq!(
        imported.project_tree(None).expect("imported tree"),
        first.doc.project_tree(None).expect("doc tree")
    );
    assert_eq!(last_seen.as_deref(), Some(first.tail_50_heads.as_slice()));
}

#[test]
fn probe_binary_runs_in_isolated_subprocess_and_validates_args() {
    let exe = env!("CARGO_BIN_EXE_probe");

    let ok = Command::new(exe)
        .args(["--nodes", "50", "--changes", "100"])
        .output()
        .expect("run probe");
    assert!(
        ok.status.success(),
        "probe failed: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let stdout = String::from_utf8(ok.stdout).expect("utf8 stdout");
    let (json_block, summary_line) = stdout
        .split_once("\nSummary:")
        .expect("probe output must include JSON block followed by Summary line");
    assert!(!summary_line.trim().is_empty());

    let val: serde_json::Value =
        serde_json::from_str(json_block.trim()).expect("probe JSON must parse");
    assert_eq!(val["workload_id"], "W_50_100");
    assert_eq!(val["live_nodes"], 50);
    assert_eq!(val["total_changes"], 100);
    assert!(val["peak_rss_bytes"].as_u64().unwrap_or(0) > 0);
    assert!(val["doc_automerge_bytes"].as_u64().unwrap_or(0) > 0);
    assert!(
        val["weft_archive_bytes"].as_u64().unwrap_or(0)
            > val["doc_automerge_bytes"].as_u64().unwrap_or(0)
    );
    assert!(val["sync_state_bytes"].as_u64().unwrap_or(0) > 0);
    assert!(val["sync_payload_bytes"].as_u64().unwrap_or(0) > 0);
    assert!(val["order_key_median_bytes"].as_u64().unwrap_or(0) >= 1);
    assert!(
        val["order_key_max_bytes"].as_u64().unwrap_or(0)
            >= val["order_key_median_bytes"].as_u64().unwrap_or(0)
    );

    // Invalid flags / values return non-zero with clear error message.
    let bad = Command::new(exe)
        .args(["--nodes", "0", "--changes", "100"])
        .output()
        .expect("run bad probe");
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(
        stderr.contains("--nodes"),
        "expected helpful error message, got: {stderr}"
    );
}
