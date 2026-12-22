//! A document deleted here and then brought back (`ADR-0009` §5) must keep syncing with
//! everyone who has it, however old the copy that came back is.
//!
//! Automerge numbers each change per actor. A copy older than what this installation already
//! sent made its next edit reuse a number collaborators hold for another change, and the two
//! copies could never sync again (`duplicate seq N found for actor …`).

use std::fs;
use std::sync::{Arc, Mutex};

use weft_core::{DocumentId, NodeId, ReviewState, SyncRoundHandler, WeftService};

mod common;
use common::{body_of, join, para, sync, title_of, Computer, Service};

/// Avery's document with one section, which Noor has joined.
fn shared_with_noor(avery: &mut Service, noor: &mut Service) -> (DocumentId, NodeId) {
    let doc_id = avery.create_document("Plan").expect("create");
    let node = avery
        .add_node(doc_id, None, "Catering".into(), "Pizza for 40".into(), None)
        .expect("node");
    avery.flush_document(doc_id).expect("flush");
    join(doc_id, avery, noor);
    (doc_id, node)
}

fn write_body(svc: &mut Service, doc_id: DocumentId, node: NodeId, text: &str) {
    svc.edit_node_body_blocks(doc_id, node, &[para(text)])
        .expect("edit");
    svc.flush_document(doc_id).expect("flush");
}

fn rename(svc: &mut Service, doc_id: DocumentId, node: NodeId, title: &str) {
    svc.rename_node(doc_id, node, title.into()).expect("rename");
    svc.flush_document(doc_id).expect("flush");
}

/// Both hold the edit made before the document was deleted and the one made after it came back.
fn assert_both_edits(svcs: [&Service; 2], doc_id: DocumentId, node: NodeId) {
    for svc in svcs {
        assert_eq!(body_of(svc, doc_id, node), "Pizza for 50");
        assert_eq!(title_of(svc, doc_id, node), "Food");
    }
}

#[test]
fn a_document_imported_from_an_older_archive_still_syncs() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (mut avery, mut noor) = (avery_pc.start(), noor_pc.start());
    let (doc_id, node) = shared_with_noor(&mut avery, &mut noor);
    let backup = avery.export_weft(doc_id, true).expect("export");
    write_body(&mut avery, doc_id, node, "Pizza for 50");
    sync(doc_id, &mut avery, &mut noor).expect("Noor has it");

    avery.delete_document(doc_id).expect("delete");
    assert_eq!(avery.import_weft(&backup).expect("import"), doc_id);
    rename(&mut avery, doc_id, node, "Food");

    sync(doc_id, &mut avery, &mut noor).expect("the two copies still sync");
    assert_both_edits([&avery, &noor], doc_id, node);
}

#[test]
fn a_document_joined_again_from_someone_behind_still_syncs() {
    let (avery_pc, noor_pc, kai_pc) = (
        Computer::new("Avery"),
        Computer::new("Noor"),
        Computer::new("Kai"),
    );
    let (mut avery, mut noor, mut kai) = (avery_pc.start(), noor_pc.start(), kai_pc.start());
    let (doc_id, node) = shared_with_noor(&mut avery, &mut noor);
    join(doc_id, &mut avery, &mut kai);
    write_body(&mut avery, doc_id, node, "Pizza for 50");
    sync(doc_id, &mut avery, &mut noor).expect("Noor has it, Kai does not");

    avery.delete_document(doc_id).expect("delete");
    join(doc_id, &mut kai, &mut avery);
    assert_eq!(body_of(&avery, doc_id, node), "Pizza for 40");
    rename(&mut avery, doc_id, node, "Food");

    sync(doc_id, &mut avery, &mut noor).expect("the two copies still sync");
    assert_both_edits([&avery, &noor], doc_id, node);
}

/// The copy that comes back holds nothing of Avery's, so nothing in it shows that Avery had
/// ever edited the document.
#[test]
fn a_document_joined_again_from_someone_with_none_of_our_edits_still_syncs() {
    let (avery_pc, noor_pc, kai_pc) = (
        Computer::new("Avery"),
        Computer::new("Noor"),
        Computer::new("Kai"),
    );
    let (mut avery, mut noor, mut kai) = (avery_pc.start(), noor_pc.start(), kai_pc.start());
    let (doc_id, node) = shared_with_noor(&mut kai, &mut noor);
    join(doc_id, &mut kai, &mut avery);
    write_body(&mut avery, doc_id, node, "Pizza for 50");
    sync(doc_id, &mut avery, &mut noor).expect("Noor has it, Kai does not");

    avery.delete_document(doc_id).expect("delete");
    join(doc_id, &mut kai, &mut avery);
    rename(&mut avery, doc_id, node, "Food");

    sync(doc_id, &mut avery, &mut noor).expect("the two copies still sync");
    assert_both_edits([&avery, &noor], doc_id, node);
}

/// As above, brought back with the Sync button instead of an invite.
#[test]
fn a_document_fetched_again_over_lan_sync_from_someone_behind_still_syncs() {
    let (avery_pc, noor_pc, kai_pc) = (
        Computer::new("Avery"),
        Computer::new("Noor"),
        Computer::new("Kai"),
    );
    let (mut avery, mut noor, mut kai) = (avery_pc.start(), noor_pc.start(), kai_pc.start());
    let (doc_id, node) = shared_with_noor(&mut avery, &mut noor);
    join(doc_id, &mut avery, &mut kai);
    write_body(&mut avery, doc_id, node, "Pizza for 50");
    sync(doc_id, &mut avery, &mut noor).expect("Noor has it, Kai does not");

    avery.delete_document(doc_id).expect("delete");
    kai.set_doc_shared(doc_id, true).expect("share");
    let (avery, kai) = (Arc::new(Mutex::new(avery)), Arc::new(Mutex::new(kai)));
    {
        let mut pull =
            WeftService::open_outbound_sync_session(Arc::clone(&avery), "kai".into(), doc_id)
                .expect("outbound");
        let mut serve =
            WeftService::open_inbound_sync_session(Arc::clone(&kai), "avery".into(), doc_id)
                .expect("inbound");
        loop {
            let asked = pull.generate_next_message().expect("generate");
            if let Some(msg) = &asked {
                serve.receive_message(msg).expect("receive");
            }
            let answered = serve.generate_next_message().expect("generate");
            if let Some(msg) = &answered {
                pull.receive_message(msg).expect("receive");
            }
            if asked.is_none() && answered.is_none() {
                break;
            }
        }
        pull.finalize(true).expect("finalize");
        serve.finalize(true).expect("finalize");
    }
    let mut avery = avery.lock().unwrap();
    rename(&mut avery, doc_id, node, "Food");

    sync(doc_id, &mut avery, &mut noor).expect("the two copies still sync");
    assert_both_edits([&avery, &noor], doc_id, node);
}

/// The actor id of `pc`'s copy of a document.
fn copy_actor(pc: &Computer, doc_id: DocumentId) -> String {
    fs::read_to_string(pc.doc_dir(doc_id).join("actor")).expect("actor")
}

fn profile_actor(svc: &Service) -> String {
    let profile = svc.get_local_profile().expect("profile");
    profile.expect("profile").actor_id_hex
}

/// Everyone who changed something since `svc` last reviewed, as its digest names them.
fn contributors(svc: &mut Service, doc_id: DocumentId) -> Vec<String> {
    let digest = svc.compute_digest(doc_id, None).expect("digest");
    let mut labels: Vec<String> = digest
        .entries
        .iter()
        .flat_map(|e| e.contributors.iter().map(|c| c.display_label.clone()))
        .collect();
    labels.sort();
    labels.dedup();
    labels
}

fn review_state(svc: &mut Service) -> ReviewState {
    let mut documents = svc.list_documents().expect("list");
    assert_eq!(documents.len(), 1);
    documents.remove(0).review_state
}

/// One's own edits are never up for review, whether made before the document was deleted or
/// after it came back. Others see the same name on both, told apart by a short id.
#[test]
fn edits_from_before_and_after_a_return_are_both_ones_own() {
    let (avery_pc, noor_pc, kai_pc) = (
        Computer::new("Avery"),
        Computer::new("Noor"),
        Computer::new("Kai"),
    );
    let (mut avery, mut noor, mut kai) = (avery_pc.start(), noor_pc.start(), kai_pc.start());
    let (doc_id, node) = shared_with_noor(&mut avery, &mut noor);
    join(doc_id, &mut avery, &mut kai);
    write_body(&mut avery, doc_id, node, "Pizza for 50");
    sync(doc_id, &mut avery, &mut noor).expect("Noor has it, Kai does not");
    assert_eq!(contributors(&mut noor, doc_id), ["Avery"]);

    avery.delete_document(doc_id).expect("delete");
    join(doc_id, &mut kai, &mut avery);
    rename(&mut avery, doc_id, node, "Food");
    sync(doc_id, &mut avery, &mut noor).expect("sync");
    assert_both_edits([&avery, &noor], doc_id, node);

    assert_eq!(contributors(&mut avery, doc_id), [""; 0]);
    assert!(!matches!(
        review_state(&mut avery),
        ReviewState::Unreviewed { .. }
    ));
    let seen_by_noor = contributors(&mut noor, doc_id);
    assert_eq!(seen_by_noor.len(), 2, "{seen_by_noor:?}");
    assert!(seen_by_noor.iter().all(|l| l.starts_with("Avery (")));
}

/// A copy keeps its actor across restarts, and a document created here uses the profile's.
#[test]
fn a_copy_keeps_its_actor() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (mut avery, mut noor) = (avery_pc.start(), noor_pc.start());
    let (doc_id, node) = shared_with_noor(&mut avery, &mut noor);
    assert_eq!(copy_actor(&avery_pc, doc_id), profile_actor(&avery));
    let noors = copy_actor(&noor_pc, doc_id);
    assert_ne!(noors, profile_actor(&noor));

    write_body(&mut noor, doc_id, node, "Pizza for 50");
    drop(noor);
    let mut noor = noor_pc.start();
    rename(&mut noor, doc_id, node, "Food");
    noor.set_local_profile("Noor K".into()).expect("new name");
    assert_eq!(copy_actor(&noor_pc, doc_id), noors);

    sync(doc_id, &mut avery, &mut noor).expect("sync");
    assert_both_edits([&avery, &noor], doc_id, node);
    // Avery wrote the section. Noor is there once, under the new name.
    assert_eq!(contributors(&mut avery, doc_id), ["Avery", "Noor K"]);
}

#[test]
fn a_document_deleted_and_brought_back_twice_still_syncs() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (mut avery, mut noor) = (avery_pc.start(), noor_pc.start());
    let (doc_id, node) = shared_with_noor(&mut avery, &mut noor);
    let backup = avery.export_weft(doc_id, false).expect("export");
    let mut actors = vec![copy_actor(&avery_pc, doc_id)];
    for text in ["Pizza for 60", "Pizza for 50"] {
        avery.delete_document(doc_id).expect("delete");
        avery.import_weft(&backup).expect("import");
        actors.push(copy_actor(&avery_pc, doc_id));
        rename(&mut avery, doc_id, node, "Food");
        sync(doc_id, &mut avery, &mut noor).expect("sync");
        write_body(&mut avery, doc_id, node, text);
        sync(doc_id, &mut avery, &mut noor).expect("sync");
    }
    assert_both_edits([&avery, &noor], doc_id, node);
    actors.sort();
    actors.dedup();
    assert_eq!(actors.len(), 3);
}

/// Copies from before each had its own actor go on with the profile's, which signed their edits
/// so far.
#[test]
fn a_copy_from_an_older_build_goes_on_with_the_profiles_actor() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (mut avery, mut noor) = (avery_pc.start(), noor_pc.start());
    let (doc_id, node) = shared_with_noor(&mut avery, &mut noor);
    write_body(&mut avery, doc_id, node, "Pizza for 50");
    drop(avery);
    let file = avery_pc.doc_dir(doc_id).join("actor");
    fs::remove_file(&file).expect("as an older build left it");

    let mut avery = avery_pc.start();
    rename(&mut avery, doc_id, node, "Food");
    assert!(!file.exists());
    sync(doc_id, &mut avery, &mut noor).expect("sync");
    assert_both_edits([&avery, &noor], doc_id, node);
    assert_eq!(contributors(&mut noor, doc_id), ["Avery"]);
}

/// Falling back to the profile's actor could reuse a number, so a damaged id is replaced.
#[test]
fn a_damaged_actor_file_gets_a_new_actor() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (mut avery, mut noor) = (avery_pc.start(), noor_pc.start());
    let (doc_id, node) = shared_with_noor(&mut avery, &mut noor);
    for damaged in ["", "abcd", "not an id"] {
        drop(noor);
        fs::write(noor_pc.doc_dir(doc_id).join("actor"), damaged).expect("damage it");
        noor = noor_pc.start();
        write_body(&mut noor, doc_id, node, "Pizza for 50");
        rename(&mut noor, doc_id, node, "Food");
        let new = copy_actor(&noor_pc, doc_id);
        assert_eq!(new.len(), 32);
        assert_ne!(new, profile_actor(&noor));
        sync(doc_id, &mut avery, &mut noor).expect("sync");
        assert_both_edits([&avery, &noor], doc_id, node);
    }
}
