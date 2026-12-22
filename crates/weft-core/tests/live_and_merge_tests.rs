//! Stage 6f: base-aware body writes (`FR-044`) and the live-sync service steps (`ADR-0011`).

use automerge::sync::State;
use weft_core::{
    BlockType, BodyBlock, DocumentId, InMemoryStore, InlineMarks, InlineSpan, NodeId, WeftService,
};

fn para(text: &str) -> BodyBlock {
    BodyBlock {
        block_type: BlockType::Paragraph,
        level: None,
        parents: Vec::new(),
        spans: if text.is_empty() {
            Vec::new()
        } else {
            vec![InlineSpan {
                text: text.to_string(),
                marks: InlineMarks::default(),
            }]
        },
    }
}

fn service(name: &str) -> WeftService<InMemoryStore> {
    let mut svc = WeftService::new(InMemoryStore::new()).expect("service");
    svc.set_local_profile(name.to_string()).expect("profile");
    svc
}

/// Runs the live sync steps between two services until neither has anything to send.
fn exchange(
    a: &mut WeftService<InMemoryStore>,
    a_state: &mut State,
    b: &mut WeftService<InMemoryStore>,
    b_state: &mut State,
    doc_id: DocumentId,
) {
    for _ in 0..32 {
        let mut quiet = true;
        if let Some(msg) = a.live_generate(doc_id, a_state).expect("a generate") {
            b.live_receive(doc_id, b_state, &msg).expect("b receive");
            quiet = false;
        }
        if let Some(msg) = b.live_generate(doc_id, b_state).expect("b generate") {
            a.live_receive(doc_id, a_state, &msg).expect("a receive");
            quiet = false;
        }
        if quiet {
            return;
        }
    }
    panic!("live exchange did not settle");
}

fn body_of(svc: &WeftService<InMemoryStore>, doc_id: DocumentId, node: NodeId) -> String {
    svc.project_tree(doc_id, None).expect("tree").nodes[&node]
        .body
        .clone()
}

fn joined_pair() -> (
    WeftService<InMemoryStore>,
    WeftService<InMemoryStore>,
    DocumentId,
    NodeId,
    State,
    State,
) {
    let mut avery = service("Avery");
    let doc_id = avery.create_document("Plan").expect("create");
    let node = avery
        .add_node(doc_id, None, "Catering".into(), "Pizza for 40".into(), None)
        .expect("node");
    avery.flush_document(doc_id).expect("flush");

    let mut noor = service("Noor");
    assert!(
        noor.prepare_live_doc(doc_id).expect("prepare"),
        "first join"
    );
    assert!(!avery.prepare_live_doc(doc_id).expect("prepare host"));
    let mut a_state = State::new();
    let mut n_state = State::new();
    exchange(&mut avery, &mut a_state, &mut noor, &mut n_state, doc_id);
    assert!(noor.complete_live_join(doc_id).expect("join"));
    assert!(!noor.complete_live_join(doc_id).expect("join twice"));
    (avery, noor, doc_id, node, a_state, n_state)
}

#[test]
fn a_join_receives_the_document_and_starts_with_nothing_to_review() {
    let (_avery, mut noor, doc_id, node, _, _) = joined_pair();
    assert_eq!(body_of(&noor, doc_id, node), "Pizza for 40");
    let digest = noor.compute_digest(doc_id, None).expect("digest");
    assert!(digest.is_empty(), "a fresh join has nothing to review");
    assert_eq!(noor.list_documents().expect("list").len(), 1);
}

/// The Stage 6f regression: a stale editor used to undo a peer's merged edit.
#[test]
fn a_stale_editor_write_keeps_the_peers_concurrent_edit() {
    let (mut avery, mut noor, doc_id, node, mut a_state, mut n_state) = joined_pair();

    // Noor's editor last read "Pizza for 40". Meanwhile Avery's edit arrives.
    avery
        .edit_node_body_blocks(doc_id, node, &[para("Vegan pizza for 40")])
        .expect("avery edit");
    exchange(&mut avery, &mut a_state, &mut noor, &mut n_state, doc_id);
    assert_eq!(body_of(&noor, doc_id, node), "Vegan pizza for 40");

    // Noor types " guests" from the old body. Without a base this write erased "Vegan ".
    let merged = noor
        .edit_node_body_blocks_from(
            doc_id,
            node,
            &[para("Pizza for 40")],
            &[para("Pizza for 40 guests")],
        )
        .expect("noor edit")
        .expect("the editor must be told the merged body");
    assert_eq!(merged, vec![para("Vegan pizza for 40 guests")]);
    assert_eq!(body_of(&noor, doc_id, node), "Vegan pizza for 40 guests");

    exchange(&mut avery, &mut a_state, &mut noor, &mut n_state, doc_id);
    assert_eq!(body_of(&avery, doc_id, node), "Vegan pizza for 40 guests");
}

#[test]
fn an_up_to_date_editor_write_returns_nothing_to_apply() {
    let (_avery, mut noor, doc_id, node, _, _) = joined_pair();
    let merged = noor
        .edit_node_body_blocks_from(
            doc_id,
            node,
            &[para("Pizza for 40")],
            &[para("Pizza for 45")],
        )
        .expect("edit");
    assert_eq!(merged, None);
    assert_eq!(body_of(&noor, doc_id, node), "Pizza for 45");
}

#[test]
fn live_changes_stay_in_memory_until_persisted() {
    let (mut avery, mut noor, doc_id, node, mut a_state, mut n_state) = joined_pair();
    avery
        .edit_node_body_blocks(doc_id, node, &[para("Tacos")])
        .expect("edit");
    exchange(&mut avery, &mut a_state, &mut noor, &mut n_state, doc_id);
    let receipt_heads = noor.live_heads(doc_id).expect("heads");
    assert!(!receipt_heads.is_empty());
    assert!(noor
        .persist_live(doc_id, &[("live:avery".into(), n_state.encode())])
        .expect("persist"));
    assert!(!noor
        .persist_live(doc_id, &[])
        .expect("nothing left to write"));
}

#[test]
fn body_cursors_follow_concurrent_inserts() {
    let (mut avery, mut noor, doc_id, node, mut a_state, mut n_state) = joined_pair();
    // Noor's caret sits before "40" (offset 10 in "Pizza for 40").
    let cursor = noor.body_cursor(doc_id, node, 10).expect("cursor");
    avery
        .edit_node_body_blocks(doc_id, node, &[para("Hot pizza for 40")])
        .expect("edit");
    exchange(&mut avery, &mut a_state, &mut noor, &mut n_state, doc_id);
    // Avery resolves Noor's cursor after the four inserted characters.
    assert_eq!(avery.resolve_body_cursor(doc_id, node, &cursor), Some(14));
    assert_eq!(noor.resolve_body_cursor(doc_id, node, &cursor), Some(14));
    // The end of the body stays at the end.
    let end = noor.body_cursor(doc_id, node, 999).expect("end cursor");
    assert_eq!(noor.resolve_body_cursor(doc_id, node, &end), Some(16));
}

#[test]
fn an_abandoned_join_leaves_nothing_behind() {
    let mut noor = service("Noor");
    let doc_id = DocumentId::new();
    assert!(noor.prepare_live_doc(doc_id).expect("prepare"));
    noor.abandon_live_doc(doc_id);
    assert!(noor.list_documents().expect("list").is_empty());
    assert!(!noor
        .complete_live_join(doc_id)
        .expect("nothing to complete"));
}
