use std::collections::BTreeSet;

use automerge::ActorId;
use weft_core::rich_text::plain_blocks;
use weft_core::{
    BlockType, BodyBlock, ChangeKind, DocumentId, FormatChange, InlineMarks, InlineSpan, NodeId,
    ParentKind, RationaleStatus, SemanticFacet, WeftDocument,
};

fn actor(byte: u8) -> ActorId {
    ActorId::from([byte; 16])
}

fn sync_docs(a: &mut WeftDocument, b: &mut WeftDocument) {
    let mut a_state = automerge::sync::State::new();
    let mut b_state = automerge::sync::State::new();
    for _ in 0..128 {
        let msg_a = a.generate_sync_message(&mut a_state);
        let sent_a = msg_a.is_some();
        if let Some(bytes) = msg_a {
            b.receive_sync_message(&mut b_state, &bytes)
                .expect("b receive");
        }

        let msg_b = b.generate_sync_message(&mut b_state);
        let sent_b = msg_b.is_some();
        if let Some(bytes) = msg_b {
            a.receive_sync_message(&mut a_state, &bytes)
                .expect("a receive");
        }

        if !sent_a && !sent_b {
            return;
        }
    }
    panic!("sync_docs failed to converge within 128 rounds");
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum FacetTag {
    Add,
    Delete,
    Rename,
    Edit,
    Move,
    Rescued,
    CycleResolved,
}

fn tags(facets: &[SemanticFacet]) -> BTreeSet<FacetTag> {
    facets
        .iter()
        .map(|f| match f {
            SemanticFacet::Add => FacetTag::Add,
            SemanticFacet::Delete => FacetTag::Delete,
            SemanticFacet::Rename { .. } => FacetTag::Rename,
            SemanticFacet::Edit { .. } => FacetTag::Edit,
            SemanticFacet::Move { .. } => FacetTag::Move,
            SemanticFacet::Rescued { .. } => FacetTag::Rescued,
            SemanticFacet::CycleResolved { .. } => FacetTag::CycleResolved,
        })
        .collect()
}

#[test]
fn isolated_facets_and_solo_local_exclusion() {
    let doc_id = DocumentId::new();
    let local_1 = actor(0x01);
    let local_2 = actor(0x02);
    let remote = actor(0x11);

    let mut local_doc =
        WeftDocument::create_document(doc_id, local_1.clone(), "Isolated Ops").expect("create");
    local_doc.upsert_actor("Local User", 100).expect("upsert");

    let parent_a = local_doc
        .add_node(None, "Parent A".into(), String::new(), None)
        .expect("add Parent A");
    let parent_b = local_doc
        .add_node(None, "Parent B".into(), String::new(), Some(parent_a))
        .expect("add Parent B");
    let n_del_leaf = local_doc
        .add_node(Some(parent_a), "Leaf Del".into(), "gone".into(), None)
        .expect("add Leaf Del");
    let n_del_sub_p = local_doc
        .add_node(Some(parent_a), "Sub P".into(), "p".into(), Some(n_del_leaf))
        .expect("add Sub P");
    let n_del_sub_c = local_doc
        .add_node(Some(n_del_sub_p), "Sub C".into(), "c".into(), None)
        .expect("add Sub C");
    let n_rename = local_doc
        .add_node(
            Some(parent_a),
            "Old Name".into(),
            "keep".into(),
            Some(n_del_sub_p),
        )
        .expect("add Rename");
    let long_body = (1..=30)
        .map(|i| format!("Line {i:02}: stable contextual sentence number {i}."))
        .collect::<Vec<_>>()
        .join("\n");
    let n_edit = local_doc
        .add_node(
            Some(parent_a),
            "Edit Target".into(),
            long_body,
            Some(n_rename),
        )
        .expect("add Edit");
    let n_move = local_doc
        .add_node(Some(parent_a), "Movable".into(), "m".into(), Some(n_edit))
        .expect("add Move");
    let n_reorder_1 = local_doc
        .add_node(Some(parent_b), "Sib 1".into(), String::new(), None)
        .expect("add Sib 1");
    let n_reorder_2 = local_doc
        .add_node(
            Some(parent_b),
            "Sib 2".into(),
            String::new(),
            Some(n_reorder_1),
        )
        .expect("add Sib 2");
    let n_reorder_3 = local_doc
        .add_node(
            Some(parent_b),
            "Sib 3".into(),
            String::new(),
            Some(n_reorder_2),
        )
        .expect("add Sib 3");
    let n_solo_1 = local_doc
        .add_node(None, "Solo 1".into(), "s1".into(), Some(parent_b))
        .expect("add Solo 1");
    let n_solo_2 = local_doc
        .add_node(None, "Solo 2".into(), "s2".into(), Some(n_solo_1))
        .expect("add Solo 2");
    let h0 = local_doc.flush_commit().expect("flush h0");

    // Remote peer executes strictly one distinct operation per target node.
    let mut remote_doc = WeftDocument::empty_for_sync(doc_id, remote.clone());
    sync_docs(&mut local_doc, &mut remote_doc);
    remote_doc
        .upsert_actor("Remote Peer", 200)
        .expect("upsert remote");

    // 1. Add (with non-empty initial body — must NOT emit Edit!).
    let n_added = remote_doc
        .add_node(
            Some(parent_b),
            "Brand New".into(),
            "initial body\nline two".into(),
            None,
        )
        .expect("remote add");
    remote_doc.flush_commit().expect("flush add");

    // 2. Delete leaf + subtree cascade.
    remote_doc
        .delete_node_subtree(n_del_leaf)
        .expect("delete leaf");
    remote_doc
        .delete_node_subtree(n_del_sub_p)
        .expect("delete subtree");
    remote_doc.flush_commit().expect("flush delete");

    // 3. Rename.
    remote_doc
        .rename_node(n_rename, "New Name".into())
        .expect("rename");
    remote_doc.flush_commit().expect("flush rename");

    // 4. Multi-line body Edit in the middle of a 30-line document.
    let updated_long_body = (1..=30)
        .map(|i| {
            if i == 15 {
                "Line 15: REVISED middle paragraph content.".to_string()
            } else {
                format!("Line {i:02}: stable contextual sentence number {i}.")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    remote_doc
        .edit_node_body(n_edit, &updated_long_body)
        .expect("edit body");
    remote_doc.flush_commit().expect("flush edit");

    // 5. Cross-parent Move.
    remote_doc
        .move_node(n_move, Some(parent_b), None)
        .expect("move node");
    remote_doc.flush_commit().expect("flush move");

    // 6. Same-parent sibling Reorder (`Sib 3` between `Sib 1` and `Sib 2`).
    remote_doc
        .reorder_node(n_reorder_3, Some(n_reorder_1), Some(n_reorder_2))
        .expect("reorder node");
    remote_doc.flush_commit().expect("flush reorder");

    // Local edits on n_solo_1 (via local_1) and n_solo_2 (via rotated local_2).
    local_doc
        .edit_node_body(n_solo_1, "local solo edit")
        .expect("solo 1");
    local_doc.flush_commit().expect("flush solo 1");
    let mut local_rotated = WeftDocument::open_document(doc_id, &local_doc.save(), local_2.clone())
        .expect("open rotated");
    local_rotated
        .rename_node(n_solo_2, "Solo 2 Renamed".into())
        .expect("solo 2");
    local_rotated.flush_commit().expect("flush solo 2");

    sync_docs(&mut local_doc, &mut local_rotated);
    sync_docs(&mut local_doc, &mut remote_doc);

    let target_heads = local_doc.heads();
    let digest = local_doc
        .compute_digest(&h0, &target_heads, &[local_1, local_2])
        .expect("compute digest");

    assert_eq!(digest.solo_local_nodes_excluded, 2);
    assert!(digest
        .entries
        .iter()
        .all(|e| e.node_id != n_solo_1 && e.node_id != n_solo_2));
    // Untouched parents must NOT emit spurious entries just because children changed.
    assert!(digest
        .entries
        .iter()
        .all(|e| e.node_id != parent_a && e.node_id != parent_b));

    let by_id = |id: NodeId| {
        digest
            .entries
            .iter()
            .find(|e| e.node_id == id)
            .unwrap_or_else(|| panic!("missing DiffEntry for {id}"))
    };

    // Add check
    let e_add = by_id(n_added);
    assert_eq!(e_add.facets, vec![SemanticFacet::Add]);
    assert!(!e_add.is_compound_or_conflict);
    assert_eq!(e_add.current_path, vec!["Parent B"]);

    // Delete leaf & cascade children check
    let e_del_leaf = by_id(n_del_leaf);
    assert_eq!(e_del_leaf.facets, vec![SemanticFacet::Delete]);
    assert!(e_del_leaf.is_tombstoned);
    assert!(!e_del_leaf.is_compound_or_conflict);
    assert_eq!(e_del_leaf.current_path, vec!["Parent A"]);

    let e_del_sub_p = by_id(n_del_sub_p);
    assert_eq!(e_del_sub_p.facets, vec![SemanticFacet::Delete]);
    assert!(e_del_sub_p.is_tombstoned);
    assert!(!e_del_sub_p.is_compound_or_conflict);

    let e_del_sub_c = by_id(n_del_sub_c);
    assert_eq!(e_del_sub_c.facets, vec![SemanticFacet::Delete]);
    assert!(e_del_sub_c.is_tombstoned);
    assert!(!e_del_sub_c.is_compound_or_conflict);
    assert_eq!(e_del_sub_c.current_path, vec!["Parent A", "Sub P"]);

    // Rename check
    let e_ren = by_id(n_rename);
    assert_eq!(
        e_ren.facets,
        vec![SemanticFacet::Rename {
            old_title: "Old Name".into(),
            new_title: "New Name".into(),
        }]
    );
    assert!(!e_ren.is_compound_or_conflict);

    // Edit bounded multi-line excerpt check
    let e_edit = by_id(n_edit);
    assert!(!e_edit.is_compound_or_conflict);
    assert_eq!(e_edit.facets.len(), 1);
    match &e_edit.facets[0] {
        SemanticFacet::Edit {
            before_excerpt,
            after_excerpt,
            formatting_changed,
            after_cut,
            ..
        } => {
            assert!(
                !formatting_changed,
                "a plain text edit is not a formatting change"
            );
            assert!(before_excerpt.contains("Line 15: stable contextual"));
            assert!(after_excerpt.contains("REVISED middle paragraph"));
            assert!(
                after_excerpt.len() < updated_long_body.len(),
                "excerpt must be bounded around changed span"
            );
            assert!(after_cut.start && after_cut.end, "both ends leave text out");
            assert!(after_excerpt.starts_with("...") && after_excerpt.ends_with("..."));
        }
        other => panic!("expected Edit facet, got {other:?}"),
    }

    // Move check
    let e_mov = by_id(n_move);
    assert!(!e_mov.is_compound_or_conflict);
    assert_eq!(
        e_mov.facets,
        vec![SemanticFacet::Move {
            old_path: vec!["Parent A".into()],
            new_path: vec!["Parent B".into()],
            old_parent: Some(parent_a),
            new_parent: Some(parent_b),
        }]
    );

    // Reorder check (`Move` with same parent)
    let e_reord = by_id(n_reorder_3);
    assert!(!e_reord.is_compound_or_conflict);
    assert_eq!(
        e_reord.facets,
        vec![SemanticFacet::Move {
            old_path: vec!["Parent B".into()],
            new_path: vec!["Parent B".into()],
            old_parent: Some(parent_b),
            new_parent: Some(parent_b),
        }]
    );
}

#[test]
fn compound_multi_step_and_multi_author_lww_override_conflicts() {
    let doc_id = DocumentId::new();
    let actor_a = actor(0x11);
    let actor_b = actor(0x22);
    let actor_c = actor(0x33);

    // Common ancestor H0
    let mut peer_a =
        WeftDocument::create_document(doc_id, actor_a.clone(), "Compound & LWW").expect("create");
    peer_a.upsert_actor("Peer A", 100).expect("upsert A");
    let sec_a = peer_a
        .add_node(None, "Sec A".into(), String::new(), None)
        .expect("add Sec A");
    let sec_b = peer_a
        .add_node(None, "Sec B".into(), String::new(), Some(sec_a))
        .expect("add Sec B");
    let n_lww = peer_a
        .add_node(None, "Original".into(), "orig body".into(), Some(sec_b))
        .expect("add n_lww");
    let n_shared = peer_a
        .add_node(None, "Shared".into(), "v0".into(), Some(n_lww))
        .expect("add n_shared");
    let n_churn = peer_a
        .add_node(None, "Churn".into(), "steady".into(), Some(n_shared))
        .expect("add n_churn");
    let h0 = peer_a.flush_commit().expect("H0");

    // Peer C forks off H0 offline.
    let mut peer_c = WeftDocument::empty_for_sync(doc_id, actor_c.clone());
    sync_docs(&mut peer_a, &mut peer_c);
    peer_c.upsert_actor("Peer C", 150).expect("upsert C");

    // Peer A sets n_lww.title = "Spec v2" -> H_A (Peer B joins at H_A).
    peer_a
        .rename_node(n_lww, "Spec v2".into())
        .expect("A renames n_lww");
    let h_a = peer_a.flush_commit().expect("H_A");

    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor_b.clone());
    sync_docs(&mut peer_a, &mut peer_b);
    peer_b.upsert_actor("Peer B", 200).expect("upsert B");
    assert_eq!(peer_b.last_committed_heads(), h_a.as_slice());

    // Peer C offline:
    // 1. Concurrent LWW-overridden title write on n_lww ("Draft Alt"), where Peer A's actor/opid or
    //    Peer C's actor wins LWW. Even if Peer A wins LWW in T_after, Peer C's Rename MUST surface!
    // 2. Compound [Add, Rename] on n_add_rename.
    // 3. Compound [Add, Edit, Delete] on n_transient.
    // 4. Compound [Add, Edit, Move] on n_add_edit_move.
    // 5. Intra-window edit + revert on n_churn ("steady" -> "temp" -> "steady").
    // 6. Remote touch on n_shared (while Peer B also locally edits n_shared).
    peer_c
        .rename_node(n_lww, "Draft Alt".into())
        .expect("C concurrent rename");
    peer_c.flush_commit().expect("C1");

    let n_add_rename = peer_c
        .add_node(Some(sec_a), "Draft Title".into(), "body".into(), None)
        .expect("add_rename add");
    peer_c.flush_commit().expect("C2");
    peer_c
        .rename_node(n_add_rename, "Final Title".into())
        .expect("add_rename rename");
    peer_c.flush_commit().expect("C3");

    let n_transient = peer_c
        .add_node(Some(sec_a), "Transient".into(), "t0".into(), None)
        .expect("transient add");
    peer_c.flush_commit().expect("C4");
    peer_c
        .edit_node_body(n_transient, "t1")
        .expect("transient edit");
    peer_c.flush_commit().expect("C5");
    peer_c
        .delete_node_subtree(n_transient)
        .expect("transient delete");
    peer_c.flush_commit().expect("C6");

    let n_add_edit_move = peer_c
        .add_node(Some(sec_a), "Movable New".into(), "m0".into(), None)
        .expect("add_edit_move add");
    peer_c.flush_commit().expect("C7");
    peer_c
        .edit_node_body(n_add_edit_move, "m1")
        .expect("add_edit_move edit");
    peer_c.flush_commit().expect("C8");
    peer_c
        .move_node(n_add_edit_move, Some(sec_b), None)
        .expect("add_edit_move move");
    peer_c.flush_commit().expect("C9");

    // [Rename, Edit, Move] on existing `n_lww` sibling? Let's use `sec_b` or add another node in H0 —
    // wait: let's test [Rename, Edit, Move] directly on a pre-existing node `n_rem` below, or here on `n_lww`!
    peer_c
        .edit_node_body(n_lww, "concurrent body edit")
        .expect("C13");
    peer_c.flush_commit().expect("C14");
    peer_c.move_node(n_lww, Some(sec_a), None).expect("C15");
    peer_c.flush_commit().expect("C16");

    peer_c
        .edit_node_body(n_churn, "temporary change")
        .expect("churn edit");
    peer_c.flush_commit().expect("C10");
    peer_c
        .edit_node_body(n_churn, "steady")
        .expect("churn revert");
    peer_c.flush_commit().expect("C11");

    peer_c
        .edit_node_body(n_shared, "v_c")
        .expect("shared C edit");
    peer_c.flush_commit().expect("C12");

    // Local Peer B edits n_shared as well -> multi-author conflict!
    peer_b
        .rename_node(n_shared, "Shared by B".into())
        .expect("shared B rename");
    peer_b.flush_commit().expect("B1");

    // Peer B syncs with Peer C -> H_AC
    sync_docs(&mut peer_b, &mut peer_c);
    let h_target = peer_b.heads();

    // Ensure Peer A's "Spec v2" actually won LWW over Peer C's "Draft Alt" OR force-verify both cases:
    // Here Peer C's op counter is higher / actor 0x33 > 0x11, so let's ALSO explicitly construct a
    // guaranteed LWW-loss case where Peer A (with actor 0xFF > 0x33) wrote after higher op or higher actor!
    let digest = peer_b
        .compute_digest(&h_a, &h_target, std::slice::from_ref(&actor_b))
        .expect("compute digest");

    let by_id = |id: NodeId| {
        digest
            .entries
            .iter()
            .find(|e| e.node_id == id)
            .unwrap_or_else(|| panic!("missing DiffEntry for {id}"))
    };

    // [Add, Rename]
    let e_ar = by_id(n_add_rename);
    assert_eq!(
        tags(&e_ar.facets),
        BTreeSet::from([FacetTag::Add, FacetTag::Rename])
    );
    assert!(e_ar.is_compound_or_conflict);
    assert!(e_ar.facets.contains(&SemanticFacet::Rename {
        old_title: "Draft Title".into(),
        new_title: "Final Title".into(),
    }));

    // [Add, Edit, Delete]
    let e_aed = by_id(n_transient);
    assert_eq!(
        tags(&e_aed.facets),
        BTreeSet::from([FacetTag::Add, FacetTag::Edit, FacetTag::Delete])
    );
    assert!(e_aed.is_tombstoned);
    assert!(e_aed.is_compound_or_conflict);

    // [Add, Edit, Move]
    let e_aem = by_id(n_add_edit_move);
    assert_eq!(
        tags(&e_aem.facets),
        BTreeSet::from([FacetTag::Add, FacetTag::Edit, FacetTag::Move])
    );
    assert!(e_aem.is_compound_or_conflict);

    // Edit + revert churn
    let e_churn = by_id(n_churn);
    assert_eq!(tags(&e_churn.facets), BTreeSet::from([FacetTag::Edit]));
    assert!(e_churn.is_compound_or_conflict);

    // Multi-author conflict (local Peer B + remote Peer C)
    let e_shared = by_id(n_shared);
    assert_eq!(
        tags(&e_shared.facets),
        BTreeSet::from([FacetTag::Rename, FacetTag::Edit])
    );
    assert_eq!(e_shared.contributors.len(), 2);
    assert!(e_shared.is_compound_or_conflict);

    // [Rename, Edit, Move]
    let e_rem = by_id(n_lww);
    assert_eq!(
        tags(&e_rem.facets),
        BTreeSet::from([FacetTag::Rename, FacetTag::Edit, FacetTag::Move])
    );
    assert!(e_rem.is_compound_or_conflict);

    // Explicit guaranteed LWW-loss test (`T_before.title == T_after.title == "Spec v2"`):
    // Peer A accumulates higher Lamport op counter (via intermediate ops before renaming) AND holds
    // higher actor 0xFF > 0x10, so Automerge LWW deterministically keeps Peer A's "Spec v2"!
    let doc2_id = DocumentId::new();
    let actor_hi = actor(0xFF);
    let actor_lo = actor(0x10);
    let actor_viewer = actor(0x55);
    let mut pa =
        WeftDocument::create_document(doc2_id, actor_hi.clone(), "LWW Loss").expect("create lww");
    pa.upsert_actor("Peer A", 10).expect("upsert A");
    let n5 = pa
        .add_node(None, "Init".into(), "b".into(), None)
        .expect("add n5");
    pa.flush_commit().expect("H0");

    let mut pc = WeftDocument::empty_for_sync(doc2_id, actor_lo.clone());
    sync_docs(&mut pa, &mut pc);

    // Peer A bumps op counter higher than Peer C before writing "Spec v2".
    pa.rename_node(n5, "Temp A1".into()).expect("A temp1");
    pa.rename_node(n5, "Temp A2".into()).expect("A temp2");
    pa.rename_node(n5, "Spec v2".into()).expect("A rename");
    let ha_2 = pa.flush_commit().expect("H_A");

    let mut pb = WeftDocument::empty_for_sync(doc2_id, actor_viewer.clone());
    sync_docs(&mut pa, &mut pb);

    pc.rename_node(n5, "Draft Alt".into()).expect("C rename");
    pc.flush_commit().expect("H_C");

    sync_docs(&mut pb, &mut pc);
    let target_2 = pb.heads();

    // Confirm T_before.title == T_after.title == "Spec v2" (Peer A's LWW won!)
    assert_eq!(
        pb.project_tree(Some(&ha_2)).unwrap().nodes[&n5].title,
        "Spec v2"
    );
    assert_eq!(
        pb.project_tree(Some(&target_2)).unwrap().nodes[&n5].title,
        "Spec v2"
    );

    let dig_lww = pb
        .compute_digest(&ha_2, &target_2, &[actor_viewer])
        .expect("lww digest");
    let e_n5 = dig_lww
        .entries
        .iter()
        .find(|e| e.node_id == n5)
        .expect("LWW-overridden n5 must NOT be swallowed");
    assert_eq!(
        e_n5.facets,
        vec![SemanticFacet::Rename {
            old_title: "Spec v2".into(),
            new_title: "Draft Alt".into(),
        }]
    );
    assert!(e_n5.is_compound_or_conflict);
    assert_eq!(e_n5.contributors.len(), 1);
    assert_eq!(e_n5.contributors[0].actor_id_hex, actor_lo.to_hex_string());
    assert!(e_n5.contributors[0].is_unknown_actor);
    let _ = h0;
}

#[test]
fn three_node_cycle_contributor_walk_and_delete_vs_rescue_scenarios() {
    // 1. 3-node cycle (`X -> Y -> Z -> X`) across 3 peers captures ALL cycle actors on broken node.
    let doc_id = DocumentId::new();
    let a1 = actor(0x01);
    let a2 = actor(0x02);
    let a3 = actor(0x03);
    let viewer = actor(0x99);

    let mut r1 = WeftDocument::create_document(doc_id, a1.clone(), "Cycle 3").expect("create");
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
    let h_base = r1.flush_commit().expect("base");

    let mut r2 = WeftDocument::empty_for_sync(doc_id, a2.clone());
    let mut r3 = WeftDocument::empty_for_sync(doc_id, a3.clone());
    sync_docs(&mut r1, &mut r2);
    sync_docs(&mut r2, &mut r3);
    r2.upsert_actor("Peer 2", 20).expect("u2");
    r3.upsert_actor("Peer 3", 30).expect("u3");
    r2.flush_commit().expect("f2");
    r3.flush_commit().expect("f3");
    sync_docs(&mut r1, &mut r2);
    sync_docs(&mut r2, &mut r3);
    sync_docs(&mut r1, &mut r3);
    let h_pre_cycle = r1.heads();

    r1.move_node(nx, Some(ny), None).expect("X -> Y");
    r2.move_node(ny, Some(nz), None).expect("Y -> Z");
    r3.move_node(nz, Some(nx), None).expect("Z -> X");
    r1.flush_commit().expect("flush r1");
    r2.flush_commit().expect("flush r2");
    r3.flush_commit().expect("flush r3");

    sync_docs(&mut r1, &mut r2);
    sync_docs(&mut r2, &mut r3);
    sync_docs(&mut r1, &mut r3);

    let mut v_doc = WeftDocument::empty_for_sync(doc_id, viewer.clone());
    sync_docs(&mut r1, &mut v_doc);
    let h_cycle = v_doc.heads();

    let cycle_digest = v_doc
        .compute_digest(&h_pre_cycle, &h_cycle, &[viewer])
        .expect("cycle digest");

    // X had lowest actor 0x01, so X -> Y was broken to root (`CycleBroken`).
    let e_x = cycle_digest
        .entries
        .iter()
        .find(|e| e.node_id == nx)
        .expect("X entry");
    assert_eq!(
        tags(&e_x.facets),
        BTreeSet::from([FacetTag::Move, FacetTag::CycleResolved])
    );
    assert!(e_x.facets.contains(&SemanticFacet::CycleResolved {
        broken_parent_id: ny,
        reassigned_parent_id: None,
    }));
    assert!(e_x.is_compound_or_conflict);
    let x_actors: BTreeSet<String> = e_x
        .contributors
        .iter()
        .map(|c| c.actor_id_hex.clone())
        .collect();
    assert_eq!(
        x_actors,
        BTreeSet::from([a1.to_hex_string(), a2.to_hex_string(), a3.to_hex_string()]),
        "Cycle contributor walk must capture all 3 cycle actors on broken node"
    );

    let e_y = cycle_digest
        .entries
        .iter()
        .find(|e| e.node_id == ny)
        .expect("Y entry");
    assert_eq!(tags(&e_y.facets), BTreeSet::from([FacetTag::Move]));

    let e_z = cycle_digest
        .entries
        .iter()
        .find(|e| e.node_id == nz)
        .expect("Z entry");
    assert_eq!(tags(&e_z.facets), BTreeSet::from([FacetTag::Move]));

    // 2. Delete vs. Child Rescue: SC-E01 (C_new), SC-E02 (M), SC-E03 (pre-existing C_old moved out under Q).
    let d2_id = DocumentId::new();
    let pa_actor = actor(0x41);
    let pb_actor = actor(0x42);
    let v2_actor = actor(0x43);

    let mut pa = WeftDocument::create_document(d2_id, pa_actor.clone(), "Rescue").expect("create");
    pa.upsert_actor("Deleter A", 10).expect("up A");
    let gp = pa
        .add_node(None, "Grandparent".into(), String::new(), None)
        .expect("GP");
    let p = pa
        .add_node(Some(gp), "Parent P".into(), String::new(), None)
        .expect("P");
    let c_old_stay = pa
        .add_node(Some(p), "C_old Stay".into(), String::new(), None)
        .expect("C_old Stay");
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
    pa.flush_commit().expect("flush init");

    let mut pb = WeftDocument::empty_for_sync(d2_id, pb_actor.clone());
    sync_docs(&mut pa, &mut pb);
    pb.upsert_actor("Mover B", 20).expect("up B");
    pb.flush_commit().expect("flush B upsert");
    sync_docs(&mut pa, &mut pb);
    let h_before_e = pa.heads();

    // Peer A deletes P subtree (cascades to c_old_stay, g_old, c_old_moved).
    pa.delete_node_subtree(p).expect("delete P");
    pa.flush_commit().expect("flush delete P");

    // Peer B concurrently adds C_new under P (SC-E01), moves external M under P (SC-E02),
    // and moves pre-existing C_old Moved out under surviving Q (SC-E03).
    let c_new = pb
        .add_node(Some(p), "C_new".into(), "fresh".into(), None)
        .expect("add C_new");
    pb.move_node(ext_m, Some(p), Some(c_new))
        .expect("move M under P");
    pb.move_node(c_old_moved, Some(q), None)
        .expect("move C_old Moved under Q");
    pb.flush_commit().expect("flush B ops");

    sync_docs(&mut pa, &mut pb);
    let mut viewer2 = WeftDocument::empty_for_sync(d2_id, v2_actor.clone());
    sync_docs(&mut pa, &mut viewer2);
    let h_after_e = viewer2.heads();

    let rescue_digest = viewer2
        .compute_digest(&h_before_e, &h_after_e, &[v2_actor])
        .expect("rescue digest");

    let by_id2 = |id: NodeId| {
        rescue_digest
            .entries
            .iter()
            .find(|e| e.node_id == id)
            .unwrap_or_else(|| panic!("missing entry {id}"))
    };

    // SC-E01: C_new -> {Add, Rescued}, contributors include both Mover B and Deleter A.
    let e_cnew = by_id2(c_new);
    assert_eq!(
        tags(&e_cnew.facets),
        BTreeSet::from([FacetTag::Add, FacetTag::Rescued])
    );
    assert!(e_cnew.facets.contains(&SemanticFacet::Rescued {
        deleted_parent_id: p,
        rescued_parent_id: Some(gp),
    }));
    assert!(e_cnew.is_compound_or_conflict);
    let cnew_actors: BTreeSet<String> = e_cnew
        .contributors
        .iter()
        .map(|c| c.actor_id_hex.clone())
        .collect();
    assert_eq!(
        cnew_actors,
        BTreeSet::from([pa_actor.to_hex_string(), pb_actor.to_hex_string()])
    );

    // SC-E02: External M -> {Move, Rescued}.
    let e_m = by_id2(ext_m);
    assert_eq!(
        tags(&e_m.facets),
        BTreeSet::from([FacetTag::Move, FacetTag::Rescued])
    );
    assert!(e_m.is_compound_or_conflict);

    // SC-E03: Pre-existing C_old Moved -> {Delete, Move} with new_parent = Some(Q), new_path = ["Surviving Q"].
    let e_cold_moved = by_id2(c_old_moved);
    assert!(e_cold_moved.is_tombstoned);
    assert_eq!(
        tags(&e_cold_moved.facets),
        BTreeSet::from([FacetTag::Delete, FacetTag::Move])
    );
    assert!(e_cold_moved.is_compound_or_conflict);
    assert_eq!(e_cold_moved.current_path, vec!["Surviving Q"]);
    assert!(e_cold_moved.facets.contains(&SemanticFacet::Move {
        old_path: vec!["Grandparent".into(), "Parent P".into()],
        new_path: vec!["Surviving Q".into()],
        old_parent: Some(p),
        new_parent: Some(q),
    }));

    // Cascaded G_old -> [Delete], current_path walks upward through tombstones via last_parent_id.
    let e_gold = by_id2(g_old);
    assert!(e_gold.is_tombstoned);
    assert_eq!(tags(&e_gold.facets), BTreeSet::from([FacetTag::Delete]));
    assert_eq!(
        e_gold.current_path,
        vec!["Grandparent", "Parent P", "C_old Stay"]
    );

    // 3. Pre-window half-cycle (`X -> Y` set before `h_seen`) + remote `Y -> Z -> X` in `Δ`
    //    must surface `CycleResolved` WITHOUT fabricating a spurious `Move` on `X`,
    //    and local-add + remote-parent-delete rescue must NOT be dropped by solo-local exclusion.
    let d3_id = DocumentId::new();
    let local_act = actor(0xA1);
    let peer_b_act = actor(0xB2);
    let peer_c_act = actor(0xC3);

    let mut d3_local =
        WeftDocument::create_document(d3_id, local_act.clone(), "Half Cycle & Local Rescue")
            .expect("create d3");
    d3_local.upsert_actor("Local", 10).expect("up L");
    let hx = d3_local
        .add_node(None, "HX".into(), String::new(), None)
        .expect("HX");
    let hy = d3_local
        .add_node(None, "HY".into(), String::new(), Some(hx))
        .expect("HY");
    let hz = d3_local
        .add_node(None, "HZ".into(), String::new(), Some(hy))
        .expect("HZ");
    let hp = d3_local
        .add_node(None, "HP".into(), String::new(), Some(hz))
        .expect("HP");
    // Move HX -> HY BEFORE `h_seen_3` with low `move_seq` so later moves beat HX.
    d3_local.move_node(hx, Some(hy), None).expect("HX -> HY");
    let h_seen_3 = d3_local.flush_commit().expect("h_seen_3");

    let mut d3_b = WeftDocument::empty_for_sync(d3_id, peer_b_act.clone());
    let mut d3_c = WeftDocument::empty_for_sync(d3_id, peer_c_act.clone());
    sync_docs(&mut d3_local, &mut d3_b);
    sync_docs(&mut d3_b, &mut d3_c);
    d3_b.upsert_actor("Peer B", 20).expect("up B");
    d3_c.upsert_actor("Peer C", 30).expect("up C");

    d3_b.move_node(hy, Some(hz), None).expect("HY -> HZ");
    d3_c.move_node(hz, Some(hx), None).expect("HZ -> HX");
    d3_c.delete_node_subtree(hp).expect("delete HP");
    d3_b.flush_commit().expect("flush d3_b");
    d3_c.flush_commit().expect("flush d3_c");

    // Local peer concurrently adds child under HP (which Peer C deleted!).
    let local_rescued = d3_local
        .add_node(Some(hp), "Local Under Dead".into(), String::new(), None)
        .expect("local add under HP");
    d3_local.flush_commit().expect("flush local");

    sync_docs(&mut d3_local, &mut d3_b);
    sync_docs(&mut d3_local, &mut d3_c);
    let h_target_3 = d3_local.heads();

    // Snapshot locking (`FR-030`): commits after `h_target_3` must NOT leak into digest.
    let late_node = d3_b
        .add_node(None, "Post Target".into(), "late".into(), None)
        .expect("late node");
    d3_b.flush_commit().expect("flush late");
    sync_docs(&mut d3_local, &mut d3_b);

    let d3_digest = d3_local
        .compute_digest(&h_seen_3, &h_target_3, std::slice::from_ref(&local_act))
        .expect("d3 digest");

    assert!(
        d3_digest.entries.iter().all(|e| e.node_id != late_node),
        "post-target_heads commits must not leak into snapshot-locked digest"
    );

    let e_hx = d3_digest
        .entries
        .iter()
        .find(|e| e.node_id == hx)
        .expect("HX entry");
    assert_eq!(
        tags(&e_hx.facets),
        BTreeSet::from([FacetTag::CycleResolved]),
        "pre-window edge broken by peers must NOT emit spurious Move"
    );
    let hx_actors: BTreeSet<String> = e_hx
        .contributors
        .iter()
        .map(|c| c.actor_id_hex.clone())
        .collect();
    assert_eq!(
        hx_actors,
        BTreeSet::from([peer_b_act.to_hex_string(), peer_c_act.to_hex_string()])
    );

    let e_lresc = d3_digest
        .entries
        .iter()
        .find(|e| e.node_id == local_rescued)
        .expect("locally added node rescued from remote delete must NOT be excluded");
    assert_eq!(
        tags(&e_lresc.facets),
        BTreeSet::from([FacetTag::Add, FacetTag::Rescued])
    );
    let lresc_actors: BTreeSet<String> = e_lresc
        .contributors
        .iter()
        .map(|c| c.actor_id_hex.clone())
        .collect();
    assert_eq!(
        lresc_actors,
        BTreeSet::from([local_act.to_hex_string(), peer_c_act.to_hex_string()])
    );

    let _ = h_base;
}

#[test]
fn rationale_checkpoint_intersection_and_not_provided_fallback() {
    let doc_id = DocumentId::new();
    let author_a = actor(0x11);
    let author_b = actor(0x22);
    let viewer = actor(0x33);

    let mut pa =
        WeftDocument::create_document(doc_id, author_a.clone(), "Rationales").expect("create");
    pa.upsert_actor("Alice", 100).expect("up A");
    let n1 = pa
        .add_node(None, "Node 1".into(), "v1".into(), None)
        .expect("n1");
    let n2 = pa
        .add_node(None, "Node 2".into(), "v1".into(), Some(n1))
        .expect("n2");
    let n3 = pa
        .add_node(None, "Node 3".into(), "v1".into(), Some(n2))
        .expect("n3");
    let h0 = pa.flush_commit().expect("H0");

    // Alice edits N1 and N2 and attaches a rationale checkpoint over [H0..H1].
    pa.edit_node_body(n1, "v2").expect("edit n1");
    pa.rename_node(n2, "Node 2 Revised".into())
        .expect("rename n2");
    let h1 = pa.flush_commit().expect("H1");

    let cp_id = pa
        .add_rationale_checkpoint(
            &h0,
            &h1,
            "Refactored sections 1 & 2".into(),
            1_765_000_005_432,
        )
        .expect("add cp");

    // Alice later edits N3 outside the checkpointed span [H1..H2], and Peer B also edits N1 without a checkpoint.
    pa.edit_node_body(n3, "v2 without note").expect("edit n3");
    let h2 = pa.flush_commit().expect("H2");

    let mut pb = WeftDocument::empty_for_sync(doc_id, author_b.clone());
    sync_docs(&mut pa, &mut pb);
    pb.upsert_actor("Bob", 200).expect("up B");
    pb.edit_node_body(n1, "v3 by bob").expect("bob edit n1");
    pb.flush_commit().expect("flush B");

    let mut pv = WeftDocument::empty_for_sync(doc_id, viewer.clone());
    sync_docs(&mut pb, &mut pv);
    let h_target = pv.heads();

    // Digest over [H0..h_target]:
    // - N1 & N2 match `cp_id` (`Provided`)
    // - N3 has `[RationaleStatus::NotProvided]`
    let dig = pv
        .compute_digest(&h0, &h_target, std::slice::from_ref(&viewer))
        .expect("digest H0..target");
    assert_eq!(dig.entries.len(), 3);

    let e1 = dig.entries.iter().find(|e| e.node_id == n1).expect("n1");
    assert!(matches!(
        e1.rationales.as_slice(),
        [RationaleStatus::Provided {
            checkpoint_id,
            note,
            author,
            created_at_ms,
        }] if *checkpoint_id == cp_id
            && note == "Refactored sections 1 & 2"
            && author.display_label == "Alice"
            && *created_at_ms == 1_765_000_005_432
    ));

    let e2 = dig.entries.iter().find(|e| e.node_id == n2).expect("n2");
    assert!(matches!(
        e2.rationales.as_slice(),
        [RationaleStatus::Provided { checkpoint_id, .. }] if *checkpoint_id == cp_id
    ));

    let e3 = dig.entries.iter().find(|e| e.node_id == n3).expect("n3");
    assert_eq!(e3.rationales, vec![RationaleStatus::NotProvided]);

    // Digest over [H1..h_target]: (H0..H1] ∩ (H1..h_target] == ∅ -> cp_id must NOT attach to N1 or N3!
    let dig_later = pv
        .compute_digest(&h1, &h_target, &[viewer])
        .expect("digest H1..target");
    for entry in &dig_later.entries {
        assert_eq!(entry.rationales, vec![RationaleStatus::NotProvided]);
    }

    // Pure checkpoint-only commit does not produce spurious node entries.
    let h_before_cp_only = pv.heads();
    pv.add_rationale_checkpoint(&h1, &h2, "Late note".into(), 1_765_000_020_000)
        .expect("late cp");
    let h_after_cp_only = pv.heads();
    let dig_cp_only = pv
        .compute_digest(&h_before_cp_only, &h_after_cp_only, &[])
        .expect("cp-only digest");
    assert!(dig_cp_only.entries.is_empty());
    assert_eq!(dig_cp_only.solo_local_nodes_excluded, 0);
}

#[test]
fn changes_between_and_compute_digest_are_sync_order_invariant() {
    let doc_id = DocumentId::new();
    let actor_a = actor(0x11);
    let actor_b = actor(0x22);
    let actor_c = actor(0x33);

    let mut base =
        WeftDocument::create_document(doc_id, actor_a.clone(), "Order Invariance").expect("create");
    let n1 = base
        .add_node(None, "Init".into(), "base".into(), None)
        .expect("add n1");
    let h0 = base.flush_commit().expect("h0");

    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor_b.clone());
    let mut peer_c = WeftDocument::empty_for_sync(doc_id, actor_c.clone());
    sync_docs(&mut base, &mut peer_b);
    sync_docs(&mut base, &mut peer_c);

    // Three concurrent branches on n1:
    // - A sets "Alpha" then reverts to "Init" (high Lamport clock so after_title == before_title)
    // - B sets "Beta"
    // - C sets "Gamma"
    base.rename_node(n1, "Alpha".into()).expect("a1");
    base.flush_commit().expect("fa1");
    base.rename_node(n1, "Init".into()).expect("a2");
    base.flush_commit().expect("fa2");
    peer_b.rename_node(n1, "Beta".into()).expect("b1");
    peer_b.flush_commit().expect("fb1");
    peer_c.rename_node(n1, "Gamma".into()).expect("c1");
    peer_c.flush_commit().expect("fc1");

    // Observer 1 receives A -> B -> C; Observer 2 receives C -> B -> A.
    let mut obs_abc = WeftDocument::empty_for_sync(doc_id, actor(0xA1));
    sync_docs(&mut base, &mut obs_abc);
    sync_docs(&mut peer_b, &mut obs_abc);
    sync_docs(&mut peer_c, &mut obs_abc);

    let mut obs_cba = WeftDocument::empty_for_sync(doc_id, actor(0xA2));
    sync_docs(&mut peer_c, &mut obs_cba);
    sync_docs(&mut peer_b, &mut obs_cba);
    sync_docs(&mut base, &mut obs_cba);

    let h_abc = obs_abc.heads();
    let h_cba = obs_cba.heads();
    assert_eq!(h_abc, h_cba);

    let hashes_abc: Vec<_> = obs_abc
        .changes_between(&h0, &h_abc)
        .expect("changes abc")
        .into_iter()
        .map(|c| c.hash())
        .collect();
    let hashes_cba: Vec<_> = obs_cba
        .changes_between(&h0, &h_cba)
        .expect("changes cba")
        .into_iter()
        .map(|c| c.hash())
        .collect();
    assert_eq!(hashes_abc, hashes_cba);

    let dig_abc = obs_abc
        .compute_digest(&h0, &h_abc, &[])
        .expect("digest abc");
    let dig_cba = obs_cba
        .compute_digest(&h0, &h_cba, &[])
        .expect("digest cba");
    assert_eq!(dig_abc, dig_cba);
}

// ---------------------------------------------------------------------------
// Stage 6d: document-level rename entry (`FR-033`, `ADR-0009` §2, `TEST-051`)
// ---------------------------------------------------------------------------

/// Reviewer (`0x01`) creates "Plan" with one section; Alice (`0x22`) joins.
/// Returns `(reviewer, alice, section, base_heads)`.
fn reviewer_and_alice() -> (
    WeftDocument,
    WeftDocument,
    NodeId,
    Vec<automerge::ChangeHash>,
) {
    let doc_id = DocumentId::new();
    let mut reviewer = WeftDocument::create_document(doc_id, actor(0x01), "Plan").expect("create");
    reviewer
        .upsert_actor("Reviewer", 100)
        .expect("upsert reviewer");
    let section = reviewer
        .add_node(None, "Scope".into(), "v1".into(), None)
        .expect("add section");
    reviewer.flush_commit().expect("flush");

    let mut alice = WeftDocument::empty_for_sync(doc_id, actor(0x22));
    sync_docs(&mut reviewer, &mut alice);
    alice.upsert_actor("Alice", 200).expect("upsert alice");
    alice.flush_commit().expect("flush alice");
    sync_docs(&mut reviewer, &mut alice);
    let base = reviewer.heads();
    (reviewer, alice, section, base)
}

fn labels(contributors: &[weft_core::ContributorInfo]) -> BTreeSet<String> {
    contributors
        .iter()
        .map(|c| c.display_label.clone())
        .collect()
}

#[test]
fn remote_document_rename_is_one_attributed_review_item() {
    let (mut reviewer, mut alice, section, base) = reviewer_and_alice();

    assert!(alice.set_title("  Plan v2 ").expect("rename"));
    alice.flush_commit().expect("flush");
    sync_docs(&mut reviewer, &mut alice);
    let target = reviewer.heads();

    let digest = reviewer
        .compute_digest(&base, &target, &[actor(0x01)])
        .expect("digest");
    assert!(
        digest.entries.is_empty(),
        "a title change is not a section entry"
    );
    let rename = digest.document_rename.as_ref().expect("document rename");
    assert_eq!(rename.old_title, "Plan");
    assert_eq!(rename.new_title, "Plan v2");
    assert_eq!(
        labels(&rename.contributors),
        BTreeSet::from(["Alice".to_string()])
    );
    assert!(!rename.is_conflict);
    assert_eq!(rename.rationales, vec![RationaleStatus::NotProvided]);
    assert_eq!(digest.review_item_count(), 1);

    // A section edit in the same window is a separate item.
    alice.edit_node_body(section, "v2").expect("edit");
    alice.flush_commit().expect("flush");
    sync_docs(&mut reviewer, &mut alice);
    let target_2 = reviewer.heads();
    let digest_2 = reviewer
        .compute_digest(&base, &target_2, &[actor(0x01)])
        .expect("digest 2");
    assert_eq!(digest_2.entries.len(), 1);
    assert!(digest_2.document_rename.is_some());
    assert_eq!(digest_2.review_item_count(), 2);

    // Reviewing up to the target clears it: the next window is empty.
    let digest_3 = reviewer
        .compute_digest(&target_2, &target_2, &[actor(0x01)])
        .expect("digest 3");
    assert!(digest_3.is_empty());
}

#[test]
fn own_document_rename_and_unchanged_title_produce_no_entry() {
    let (mut reviewer, mut alice, _section, base) = reviewer_and_alice();

    // FR-025: the reviewer's own rename is excluded.
    reviewer.set_title("Reviewer's name").expect("rename");
    reviewer.flush_commit().expect("flush");
    let target = reviewer.heads();
    let own = reviewer
        .compute_digest(&base, &target, &[actor(0x01)])
        .expect("digest");
    assert_eq!(own.document_rename, None);
    assert!(own.is_empty());

    // Setting the current title writes nothing at all.
    let before = alice.heads();
    assert!(!alice.set_title("Plan").expect("same title"));
    alice.flush_commit().expect("flush");
    assert_eq!(alice.heads(), before);

    // Peer sees the reviewer's rename as remote.
    sync_docs(&mut reviewer, &mut alice);
    let alice_target = alice.heads();
    let peer_view = alice
        .compute_digest(&base, &alice_target, &[actor(0x22)])
        .expect("peer digest");
    let rename = peer_view.document_rename.expect("remote for alice");
    assert_eq!(rename.new_title, "Reviewer's name");
    assert_eq!(
        labels(&rename.contributors),
        BTreeSet::from(["Reviewer".to_string()])
    );
}

#[test]
fn concurrent_document_renames_are_one_conflicting_entry_with_both_authors() {
    let (mut reviewer, mut alice, _section, base) = reviewer_and_alice();

    reviewer.set_title("Alpha").expect("reviewer rename");
    reviewer.flush_commit().expect("flush");
    alice.set_title("Beta").expect("alice rename");
    alice.flush_commit().expect("flush");
    sync_docs(&mut reviewer, &mut alice);
    assert_eq!(reviewer.title().unwrap(), alice.title().unwrap());

    let target = reviewer.heads();
    let digest = reviewer
        .compute_digest(&base, &target, &[actor(0x01)])
        .expect("digest");
    let rename = digest.document_rename.expect("conflicting rename");
    assert_eq!(rename.old_title, "Plan");
    assert_eq!(rename.new_title, reviewer.title().unwrap());
    assert!(rename.is_conflict);
    assert_eq!(
        labels(&rename.contributors),
        BTreeSet::from(["Alice".to_string(), "Reviewer".to_string()])
    );
}

#[test]
fn rename_and_revert_inside_the_window_is_flagged_churn() {
    let (mut reviewer, mut alice, _section, base) = reviewer_and_alice();

    alice.set_title("Draft").expect("rename");
    alice.flush_commit().expect("flush");
    alice.set_title("Plan").expect("revert");
    alice.flush_commit().expect("flush");
    sync_docs(&mut reviewer, &mut alice);
    let target = reviewer.heads();

    let digest = reviewer
        .compute_digest(&base, &target, &[actor(0x01)])
        .expect("digest");
    let rename = digest.document_rename.expect("churn entry");
    assert_eq!(rename.old_title, "Plan");
    assert_eq!(rename.new_title, "Draft");
    assert!(rename.is_conflict);
    assert_eq!(reviewer.title().unwrap(), "Plan");
}

#[test]
fn rationale_attaches_to_a_document_rename_only_when_it_covers_the_title_write() {
    let (mut reviewer, mut alice, _section, base) = reviewer_and_alice();

    let h0 = alice.heads();
    alice.set_title("Plan (final)").expect("rename");
    let h1 = alice.flush_commit().expect("flush");
    let cp_ts = 1_765_000_000_777_i64;
    let cp = alice
        .add_rationale_checkpoint(&h0, &h1, "Final scope agreed".into(), cp_ts)
        .expect("checkpoint");
    sync_docs(&mut reviewer, &mut alice);
    let target = reviewer.heads();

    let digest = reviewer
        .compute_digest(&base, &target, &[actor(0x01)])
        .expect("digest");
    let rename = digest.document_rename.expect("rename");
    assert!(matches!(
        rename.rationales.as_slice(),
        [RationaleStatus::Provided { checkpoint_id, note, author, created_at_ms }]
            if *checkpoint_id == cp
                && note == "Final scope agreed"
                && author.display_label == "Alice"
                && *created_at_ms == cp_ts
    ));

    // A later checkpoint that covers only a section edit does not attach to the title.
    let (mut reviewer_2, mut alice_2, section_2, base_2) = reviewer_and_alice();
    alice_2.set_title("Renamed without a note").expect("rename");
    alice_2.flush_commit().expect("flush");
    let h2 = alice_2.heads();
    alice_2.edit_node_body(section_2, "v2").expect("edit");
    let h3 = alice_2.flush_commit().expect("flush");
    alice_2
        .add_rationale_checkpoint(&h2, &h3, "Edit note".into(), cp_ts)
        .expect("checkpoint");
    sync_docs(&mut reviewer_2, &mut alice_2);
    let target_2 = reviewer_2.heads();
    let digest_2 = reviewer_2
        .compute_digest(&base_2, &target_2, &[actor(0x01)])
        .expect("digest");
    assert_eq!(
        digest_2.document_rename.expect("rename").rationales,
        vec![RationaleStatus::NotProvided]
    );
    assert!(matches!(
        digest_2.entries[0].rationales.as_slice(),
        [RationaleStatus::Provided { .. }]
    ));
}

// --- Stage 6e: formatting in the review digest (`FR-036`, `AC-051`, `TEST-057`) ---

fn run(text: &str, bold: bool) -> InlineSpan {
    InlineSpan {
        text: text.into(),
        marks: InlineMarks {
            bold,
            ..InlineMarks::default()
        },
    }
}

fn rich_block(
    block_type: BlockType,
    level: Option<u8>,
    parents: Vec<ParentKind>,
    spans: Vec<InlineSpan>,
) -> BodyBlock {
    BodyBlock {
        block_type,
        level,
        parents,
        row_start: false,
        cell_start: false,
        spans,
    }
}

fn para(spans: Vec<InlineSpan>) -> BodyBlock {
    rich_block(BlockType::Paragraph, None, vec![], spans)
}

/// The `formatting_changed` flag of the node's `Edit` facet, or `None` without one.
fn formatting_flag(digest: &weft_core::DiffDigest, node: NodeId) -> Option<(bool, String, String)> {
    digest
        .entries
        .iter()
        .find(|e| e.node_id == node)?
        .facets
        .iter()
        .find_map(|f| match f {
            SemanticFacet::Edit {
                before_excerpt,
                after_excerpt,
                formatting_changed,
                ..
            } => Some((
                *formatting_changed,
                before_excerpt.clone(),
                after_excerpt.clone(),
            )),
            _ => None,
        })
}

#[test]
fn formatting_changes_are_edits_with_the_formatting_flag() {
    let doc_id = DocumentId::new();
    let mut a = WeftDocument::create_document(doc_id, actor(0x0A), "Formats").expect("create");
    a.upsert_actor("Peer A", 100).expect("upsert A");
    let heading = rich_block(
        BlockType::Heading,
        Some(1),
        vec![],
        vec![run("Notes", false)],
    );
    let n1 = a
        .add_node(None, "N1".into(), "make this word bold".into(), None)
        .expect("n1");
    let n2 = a
        .add_node(None, "N2".into(), "Title line\nbody text".into(), Some(n1))
        .expect("n2");
    let n3 = a
        .add_node(None, "N3".into(), String::new(), Some(n2))
        .expect("n3");
    let n4 = a
        .add_node(None, "N4".into(), String::new(), Some(n3))
        .expect("n4");
    let n5 = a
        .add_node(None, "N5".into(), "mine".into(), Some(n4))
        .expect("n5");
    let n6 = a
        .add_node(None, "N6".into(), String::new(), Some(n5))
        .expect("n6");
    a.flush_commit().expect("flush");
    // N3, N4 and N6 start rich, so their changes below are pure text or pure nesting.
    a.edit_node_body_blocks(n3, &[heading.clone(), para(vec![run("first.", false)])])
        .expect("n3 rich");
    a.edit_node_body_blocks(
        n4,
        &[
            heading.clone(),
            para(vec![
                run("keep ", false),
                run("drop", true),
                run(" end", false),
            ]),
        ],
    )
    .expect("n4 rich");
    a.edit_node_body_blocks(
        n6,
        &[
            rich_block(
                BlockType::UnorderedListItem,
                None,
                vec![],
                vec![run("one", false)],
            ),
            rich_block(
                BlockType::UnorderedListItem,
                None,
                vec![],
                vec![run("two", false)],
            ),
        ],
    )
    .expect("n6 rich");
    a.flush_commit().expect("flush rich");

    let mut b = WeftDocument::empty_for_sync(doc_id, actor(0x0B));
    sync_docs(&mut a, &mut b);
    b.upsert_actor("Peer B", 200).expect("upsert B");
    b.flush_commit().expect("flush B");
    sync_docs(&mut a, &mut b);
    let h0 = b.heads();

    // (a) bold a word in N1 (its first formatting).
    a.edit_node_body_blocks(
        n1,
        &[para(vec![run("make this word ", false), run("bold", true)])],
    )
    .expect("a");
    // (b) N2's first line becomes a heading and a word changes.
    a.edit_node_body_blocks(
        n2,
        &[
            rich_block(
                BlockType::Heading,
                Some(2),
                vec![],
                vec![run("Title line", false)],
            ),
            para(vec![run("body words", false)]),
        ],
    )
    .expect("b");
    // (c) a new bold sentence in N3.
    a.edit_node_body_blocks(
        n3,
        &[
            heading.clone(),
            para(vec![run("first. ", false), run("Second, bold.", true)]),
        ],
    )
    .expect("c");
    // (d) the bold word in N4 is deleted.
    a.edit_node_body_blocks(n4, &[heading.clone(), para(vec![run("keep  end", false)])])
        .expect("d");
    // An indent: N6's second item moves into the first.
    a.edit_node_body_blocks(
        n6,
        &[
            rich_block(
                BlockType::UnorderedListItem,
                None,
                vec![],
                vec![run("one", false)],
            ),
            rich_block(
                BlockType::UnorderedListItem,
                None,
                vec![ParentKind::UnorderedListItem],
                vec![run("two", false)],
            ),
        ],
    )
    .expect("indent");
    a.flush_commit().expect("flush A edits");
    // Peer B formats N5 themself.
    b.edit_node_body_blocks(n5, &[para(vec![run("mine", true)])])
        .expect("b formats n5");
    b.flush_commit().expect("flush B edit");
    sync_docs(&mut a, &mut b);

    let target = b.heads();
    let digest = b
        .compute_digest(&h0, &target, &[actor(0x0B)])
        .expect("digest");

    let (f1, before1, after1) = formatting_flag(&digest, n1).expect("N1 edit");
    assert!(f1, "bolding a word is a formatting change");
    assert_eq!(before1, after1, "formatting only: equal plain excerpts");
    assert_eq!(before1, "make this word bold");
    let (f2, before2, after2) = formatting_flag(&digest, n2).expect("N2 edit");
    assert!(f2, "a paragraph turned heading is a formatting change");
    assert_ne!(before2, after2, "N2 also has a text edit");
    assert_eq!(
        formatting_flag(&digest, n3).map(|f| f.0),
        Some(false),
        "new bold text is a text edit"
    );
    assert_eq!(
        formatting_flag(&digest, n4).map(|f| f.0),
        Some(false),
        "deleting bold text is a text edit"
    );
    assert_eq!(
        formatting_flag(&digest, n6).map(|f| f.0),
        Some(true),
        "indenting a list item is a formatting change"
    );
    assert!(
        digest.entries.iter().all(|e| e.node_id != n5),
        "own formatting is excluded"
    );
    for id in [n1, n2, n3, n4, n6] {
        let entry = digest
            .entries
            .iter()
            .find(|e| e.node_id == id)
            .expect("entry");
        assert_eq!(tags(&entry.facets), BTreeSet::from([FacetTag::Edit]));
        assert!(
            !entry.is_compound_or_conflict,
            "one remote author, one facet"
        );
        assert_eq!(entry.contributors.len(), 1);
        assert_eq!(entry.contributors[0].display_label, "Peer A");
    }
}

#[test]
fn formatting_then_unformatting_in_one_window_is_churn() {
    let doc_id = DocumentId::new();
    let mut a = WeftDocument::create_document(doc_id, actor(0x0A), "Churn").expect("create");
    let n = a
        .add_node(None, "N".into(), String::new(), None)
        .expect("n");
    a.edit_node_body_blocks(
        n,
        &[
            rich_block(BlockType::Heading, Some(1), vec![], vec![run("H", false)]),
            para(vec![run("word", false)]),
        ],
    )
    .expect("rich");
    a.flush_commit().expect("flush");
    let mut b = WeftDocument::empty_for_sync(doc_id, actor(0x0B));
    sync_docs(&mut a, &mut b);
    let h0 = b.heads();

    let heading = rich_block(BlockType::Heading, Some(1), vec![], vec![run("H", false)]);
    a.edit_node_body_blocks(n, &[heading.clone(), para(vec![run("word", true)])])
        .expect("bold");
    a.flush_commit().expect("flush bold");
    a.edit_node_body_blocks(n, &[heading, para(vec![run("word", false)])])
        .expect("unbold");
    a.flush_commit().expect("flush unbold");
    sync_docs(&mut a, &mut b);

    let target = b.heads();
    let digest = b
        .compute_digest(&h0, &target, &[actor(0x0B)])
        .expect("digest");
    let entry = digest
        .entries
        .iter()
        .find(|e| e.node_id == n)
        .expect("entry");
    assert_eq!(formatting_flag(&digest, n).map(|f| f.0), Some(false));
    assert!(
        entry.is_compound_or_conflict,
        "touched but unchanged is churn"
    );
}

#[test]
fn a_new_section_formatted_in_the_window_reports_formatting() {
    let doc_id = DocumentId::new();
    let mut a = WeftDocument::create_document(doc_id, actor(0x0A), "New").expect("create");
    a.flush_commit().expect("flush");
    let mut b = WeftDocument::empty_for_sync(doc_id, actor(0x0B));
    sync_docs(&mut a, &mut b);
    let h0 = b.heads();

    let n = a
        .add_node(None, "N".into(), "plain words".into(), None)
        .expect("n");
    a.flush_commit().expect("flush add");
    a.edit_node_body_blocks(n, &[para(vec![run("plain ", false), run("words", true)])])
        .expect("format");
    a.flush_commit().expect("flush format");
    sync_docs(&mut a, &mut b);

    let target = b.heads();
    let digest = b
        .compute_digest(&h0, &target, &[actor(0x0B)])
        .expect("digest");
    let entry = digest
        .entries
        .iter()
        .find(|e| e.node_id == n)
        .expect("entry");
    assert_eq!(
        tags(&entry.facets),
        BTreeSet::from([FacetTag::Add, FacetTag::Edit])
    );
    assert_eq!(formatting_flag(&digest, n).map(|f| f.0), Some(true));
}

#[test]
fn unformatted_block_writes_to_a_plain_section_are_plain_edits() {
    let doc_id = DocumentId::new();
    let mut a = WeftDocument::create_document(doc_id, actor(0x0A), "Plain").expect("create");
    let n = a
        .add_node(None, "N".into(), "one\ntwo".into(), None)
        .expect("n");
    a.flush_commit().expect("flush");
    let mut b = WeftDocument::empty_for_sync(doc_id, actor(0x0B));
    sync_docs(&mut a, &mut b);
    let h0 = b.heads();

    a.edit_node_body_blocks(n, &plain_blocks("one\ntwo, three"))
        .expect("plain write");
    a.flush_commit().expect("flush edit");
    sync_docs(&mut a, &mut b);

    let target = b.heads();
    let digest = b
        .compute_digest(&h0, &target, &[actor(0x0B)])
        .expect("digest");
    assert_eq!(
        formatting_flag(&digest, n),
        Some((false, "one\ntwo".into(), "one\ntwo, three".into()))
    );
}

/// The formatting changes of the node's `Edit` facet, and its changed text by kind, cut out
/// of the body as it is now.
fn edit_details(
    doc: &mut WeftDocument,
    digest: &weft_core::DiffDigest,
    node: NodeId,
) -> (Vec<FormatChange>, Vec<(ChangeKind, String)>) {
    let body: Vec<u16> = doc.project_tree(None).expect("tree").nodes[&node]
        .body
        .encode_utf16()
        .collect();
    digest
        .entries
        .iter()
        .find(|e| e.node_id == node)
        .expect("entry")
        .facets
        .iter()
        .find_map(|f| match f {
            SemanticFacet::Edit {
                format_changes,
                changed_ranges,
                body_length,
                ..
            } => {
                assert_eq!(*body_length as usize, body.len(), "the body they are for");
                let changed = changed_ranges.iter().map(|r| {
                    let text = &body[r.start as usize..r.end as usize];
                    (r.kind, String::from_utf16(text).expect("whole characters"))
                });
                Some((format_changes.clone(), changed.collect()))
            }
            _ => None,
        })
        .expect("edit facet")
}

/// Two peers with the same section, given as blocks; the reviewer's heads before any change.
fn shared_section(blocks: &[BodyBlock]) -> (WeftDocument, WeftDocument, NodeId) {
    let doc_id = DocumentId::new();
    let mut a = WeftDocument::create_document(doc_id, actor(0x0A), "Shared").expect("create");
    let n = a
        .add_node(None, "N".into(), String::new(), None)
        .expect("n");
    a.edit_node_body_blocks(n, blocks).expect("blocks");
    a.flush_commit().expect("flush");
    let mut b = WeftDocument::empty_for_sync(doc_id, actor(0x0B));
    sync_docs(&mut a, &mut b);
    (a, b, n)
}

fn review_after(
    a: &mut WeftDocument,
    b: &mut WeftDocument,
    n: NodeId,
    blocks: &[BodyBlock],
) -> weft_core::DiffDigest {
    let h0 = b.heads();
    a.edit_node_body_blocks(n, blocks).expect("edit");
    a.flush_commit().expect("flush edit");
    sync_docs(a, b);
    let target = b.heads();
    b.compute_digest(&h0, &target, &[actor(0x0B)])
        .expect("digest")
}

#[test]
fn a_digest_names_each_formatting_change() {
    let link = |text: &str, target: &str| InlineSpan {
        text: text.into(),
        marks: InlineMarks {
            link: Some(target.into()),
            ..InlineMarks::default()
        },
    };
    let item = |text: &str| {
        rich_block(
            BlockType::UnorderedListItem,
            None,
            vec![],
            vec![run(text, false)],
        )
    };
    let (mut a, mut b, n) = shared_section(&[
        para(vec![run("Overview", false)]),
        para(vec![run("Keep this ", false), run("loud", true)]),
        para(vec![link("the docs", "https://a.example")]),
        para(vec![run("first", false)]),
        para(vec![run("second", false)]),
    ]);
    let digest = review_after(
        &mut a,
        &mut b,
        n,
        &[
            rich_block(
                BlockType::Heading,
                Some(2),
                vec![],
                vec![run("Overview", false)],
            ),
            para(vec![
                run("Keep ", false),
                run("this", true),
                run(" loud", false),
            ]),
            para(vec![link("the docs", "https://b.example")]),
            item("first"),
            item("second"),
        ],
    );
    let (changes, ranges) = edit_details(&mut b, &digest, n);

    let summary: Vec<(&str, bool, bool)> = changes
        .iter()
        .map(|c| (c.text.as_str(), c.added.bold, c.removed.bold))
        .collect();
    assert_eq!(
        summary,
        [
            ("Overview", false, false),
            ("this", true, false),
            ("loud", false, true),
            ("the docs", false, false),
            ("first\nsecond", false, false),
        ],
        "one entry per change, blocks changed alike together"
    );
    let heading = changes[0].block.as_ref().expect("block change");
    assert_eq!(heading.from.block_type, BlockType::Paragraph);
    assert_eq!(
        (heading.to.block_type, heading.to.level),
        (BlockType::Heading, Some(2))
    );
    assert_eq!(
        changes[3].removed.link.as_deref(),
        Some("https://a.example")
    );
    assert_eq!(changes[3].added.link.as_deref(), Some("https://b.example"));
    assert_eq!(
        changes[4].block.as_ref().map(|b| b.to.block_type),
        Some(BlockType::UnorderedListItem)
    );
    assert!(
        ranges.iter().all(|(kind, _)| *kind == ChangeKind::Format),
        "nothing was typed or removed: {ranges:?}"
    );
}

#[test]
fn a_block_change_and_a_word_made_bold_in_it_are_two_changes() {
    let (mut a, mut b, n) = shared_section(&[para(vec![run("Keep the draft", false)])]);
    let digest = review_after(
        &mut a,
        &mut b,
        n,
        &[rich_block(
            BlockType::Heading,
            Some(1),
            vec![],
            vec![run("Keep ", false), run("the", true), run(" draft", false)],
        )],
    );
    let (changes, _) = edit_details(&mut b, &digest, n);
    let summary: Vec<(&str, bool, bool)> = changes
        .iter()
        .map(|c| (c.text.as_str(), c.block.is_some(), c.added.bold))
        .collect();
    assert_eq!(
        summary,
        [("Keep the draft", true, false), ("the", false, true)]
    );
}

#[test]
fn changed_ranges_point_at_new_removed_and_reformatted_text() {
    // An emoji is two UTF-16 units, so offsets after it show which unit is counted.
    let (mut a, mut b, n) = shared_section(&[
        para(vec![run("Hi \u{1f44b} there", false)]),
        para(vec![run("Peers sync over TCP every day", false)]),
        para(vec![run("Leave this alone", false)]),
    ]);
    let digest = review_after(
        &mut a,
        &mut b,
        n,
        &[
            para(vec![run("Hi \u{1f44b} ", false), run("there", true)]),
            para(vec![run("Peers sync over WebSocket every", false)]),
            para(vec![run("Leave this alone", false)]),
        ],
    );
    let (changes, ranges) = edit_details(&mut b, &digest, n);
    assert_eq!(
        ranges,
        [
            (ChangeKind::Format, "there".to_string()),
            (ChangeKind::Text, "WebSocket".to_string()),
            (ChangeKind::Removed, String::new()),
        ],
        "a replaced word is new text; one only taken away is a place"
    );
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].text, "there");
}

#[test]
fn a_plain_section_reports_where_it_changed_and_no_formatting() {
    let doc_id = DocumentId::new();
    let mut a = WeftDocument::create_document(doc_id, actor(0x0A), "Plain").expect("create");
    let n = a
        .add_node(None, "N".into(), "one\ntwo\nthree".into(), None)
        .expect("n");
    a.flush_commit().expect("flush");
    let mut b = WeftDocument::empty_for_sync(doc_id, actor(0x0B));
    sync_docs(&mut a, &mut b);
    let h0 = b.heads();
    a.edit_node_body(n, "one\ntwo and a half\nthree")
        .expect("edit");
    a.flush_commit().expect("flush edit");
    sync_docs(&mut a, &mut b);
    let target = b.heads();
    let digest = b
        .compute_digest(&h0, &target, &[actor(0x0B)])
        .expect("digest");
    let (changes, ranges) = edit_details(&mut b, &digest, n);
    assert!(changes.is_empty());
    assert_eq!(ranges, [(ChangeKind::Text, " and a half".to_string())]);
}
