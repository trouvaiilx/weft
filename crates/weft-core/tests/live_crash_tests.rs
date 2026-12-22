//! Crash safety of changes already sent to a collaborator (Stage 6f, `ADR-0011`).
//!
//! Automerge numbers each change per actor, and a computer's copy of a document keeps its actor
//! across restarts (`Identity-and-Attribution` §1). If the app died after sending change N but before writing
//! it, the next edit would be another change N, and the two copies could never sync again
//! (`duplicate seq N found for actor …`). These tests run on the real file store.

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use automerge::sync::State;
use uuid::Uuid;
use weft_core::{DocumentId, FsLocalStore, LocalStore, NodeId, SyncRoundHandler, WeftService};

mod common;
use common::{body_of, exchange, join, para, sync, title_of, Computer, Service};

/// Avery's document, live with Noor, both sides written to disk.
fn live_pair(
    avery_pc: &Computer,
    noor_pc: &Computer,
) -> (Service, State, Service, State, DocumentId, NodeId) {
    let mut avery = avery_pc.start();
    let doc_id = avery.create_document("Plan").expect("create");
    let node = avery
        .add_node(doc_id, None, "Catering".into(), "Pizza for 40".into(), None)
        .expect("node");
    avery.flush_document(doc_id).expect("flush");

    let mut noor = noor_pc.start();
    noor.prepare_live_doc(doc_id).expect("prepare");
    let (mut a, mut n) = (State::new(), State::new());
    exchange(doc_id, &mut avery, &mut a, &mut noor, &mut n).expect("join");
    assert!(noor.complete_live_join(doc_id).expect("join"));
    avery.persist_live(doc_id, &[]).expect("persist");
    (avery, a, noor, n, doc_id, node)
}

#[test]
fn an_edit_sent_just_before_a_crash_does_not_split_the_document() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (mut avery, mut a, mut noor, mut n, doc_id, node) = live_pair(&avery_pc, &noor_pc);

    // Avery types; Noor has it a moment later. The once-a-second write has not happened yet.
    avery
        .edit_node_body_blocks(doc_id, node, &[para("Pizza for 50")])
        .expect("edit");
    assert!(avery.commit_live(doc_id).expect("commit"));
    exchange(doc_id, &mut avery, &mut a, &mut noor, &mut n).expect("live edit");
    assert_eq!(body_of(&noor, doc_id, node), "Pizza for 50");

    // Avery's computer crashes. Back in Weft, Avery edits before reaching Noor again.
    drop(avery);
    let mut avery = avery_pc.start();
    avery
        .rename_node(doc_id, node, "Food".into())
        .expect("rename");
    avery.flush_document(doc_id).expect("flush");

    let (mut a, mut n) = (State::new(), State::new());
    exchange(doc_id, &mut avery, &mut a, &mut noor, &mut n)
        .expect("the two copies still sync after the crash");
    for svc in [&avery, &noor] {
        assert_eq!(body_of(svc, doc_id, node), "Pizza for 50");
        assert_eq!(title_of(svc, doc_id, node), "Food");
    }
}

/// The edit sent just before the crash was made on top of a collaborator's edit that had not
/// been written here either.
#[test]
fn an_edit_made_on_top_of_an_unsaved_collaborator_edit_survives_a_crash() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (mut avery, mut a, mut noor, mut n, doc_id, node) = live_pair(&avery_pc, &noor_pc);

    noor.rename_node(doc_id, node, "Food".into())
        .expect("rename");
    noor.commit_live(doc_id).expect("commit");
    exchange(doc_id, &mut avery, &mut a, &mut noor, &mut n).expect("Noor's edit");
    avery
        .edit_node_body_blocks(doc_id, node, &[para("Pizza for 50")])
        .expect("edit");
    avery.commit_live(doc_id).expect("commit");
    exchange(doc_id, &mut avery, &mut a, &mut noor, &mut n).expect("Avery's edit");

    drop(avery);
    let mut avery = avery_pc.start();
    avery
        .edit_node_body_blocks(doc_id, node, &[para("Pizza for 60")])
        .expect("edit");
    avery.flush_document(doc_id).expect("flush");
    let (mut a, mut n) = (State::new(), State::new());
    exchange(doc_id, &mut avery, &mut a, &mut noor, &mut n)
        .expect("the two copies still sync after the crash");
    for svc in [&avery, &noor] {
        assert_eq!(body_of(svc, doc_id, node), "Pizza for 60");
        assert_eq!(title_of(svc, doc_id, node), "Food");
    }
}

/// On-demand LAN sync has the same gap for typing done while it runs: the open edit goes out
/// with the next message, before anything writes it.
#[test]
fn an_edit_typed_during_a_lan_sync_does_not_split_the_document_after_a_crash() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (avery, _, mut noor, _, doc_id, node) = live_pair(&avery_pc, &noor_pc);

    let avery = Arc::new(Mutex::new(avery));
    let mut n = State::new();
    let mut session =
        WeftService::open_outbound_sync_session(Arc::clone(&avery), "noor".into(), doc_id)
            .expect("session");
    let hello = session.generate_next_message().expect("generate");
    noor.live_receive(doc_id, &mut n, &hello.expect("first message"))
        .expect("receive");
    let reply = noor.live_generate(doc_id, &mut n).expect("reply");
    session
        .receive_message(&reply.expect("reply"))
        .expect("receive");

    avery
        .lock()
        .unwrap()
        .edit_node_body_blocks(doc_id, node, &[para("Pizza for 50")])
        .expect("edit");
    let edit = session.generate_next_message().expect("generate");
    noor.live_receive(doc_id, &mut n, &edit.expect("the edit goes out"))
        .expect("receive");
    assert_eq!(body_of(&noor, doc_id, node), "Pizza for 50");

    // The crash: neither the session nor the service gets to write anything more.
    std::mem::forget(session);
    let mut avery = avery_pc.start();
    avery
        .rename_node(doc_id, node, "Food".into())
        .expect("rename");
    avery.flush_document(doc_id).expect("flush");
    let (mut a, mut n) = (State::new(), State::new());
    exchange(doc_id, &mut avery, &mut a, &mut noor, &mut n)
        .expect("the two copies still sync after the crash");
    for svc in [&avery, &noor] {
        assert_eq!(body_of(svc, doc_id, node), "Pizza for 50");
        assert_eq!(title_of(svc, doc_id, node), "Food");
    }
}

/// Types `text` in a live document, as the desktop does ten times a second.
fn type_live(svc: &mut Service, doc_id: DocumentId, node: NodeId, text: &str) {
    svc.edit_node_body_blocks(doc_id, node, &[para(text)])
        .expect("edit");
    assert!(svc.commit_live(doc_id).expect("commit"));
}

/// Each crash comes before the document itself was written again, so everything typed since the
/// first one is only in the change log.
#[test]
fn edits_survive_one_crash_after_another() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (mut avery, _, mut noor, _, doc_id, node) = live_pair(&avery_pc, &noor_pc);
    for text in ["Pizza for 50", "Pizza for 60", "Pizza for 70"] {
        // Nobody is linked while this is typed, and it is kept all the same.
        type_live(&mut avery, doc_id, node, text);
        drop(avery);
        avery = avery_pc.start();
        assert_eq!(body_of(&avery, doc_id, node), text);
    }
    avery.prepare_live_doc(doc_id).expect("open");
    sync(doc_id, &mut avery, &mut noor).expect("sync");
    assert_eq!(body_of(&noor, doc_id, node), "Pizza for 70");
}

/// A crash after the document was written and before the log was emptied leaves the same edits
/// in both.
#[test]
fn a_log_left_behind_by_a_save_does_no_harm() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (mut avery, _, mut noor, _, doc_id, node) = live_pair(&avery_pc, &noor_pc);
    let log = avery_pc.doc_dir(doc_id).join("changes.log");
    type_live(&mut avery, doc_id, node, "Pizza for 50");
    let left = fs::read(&log).expect("log");
    assert!(!left.is_empty());
    assert!(avery.persist_live(doc_id, &[]).expect("persist"));
    assert!(fs::read(&log).expect("log").is_empty(), "a save empties it");
    drop(avery);
    fs::write(&log, &left).expect("put it back");

    let mut avery = avery_pc.start();
    type_live(&mut avery, doc_id, node, "Pizza for 60");
    drop(avery);
    let mut avery = avery_pc.start();
    assert_eq!(body_of(&avery, doc_id, node), "Pizza for 60");
    avery.prepare_live_doc(doc_id).expect("open");
    sync(doc_id, &mut avery, &mut noor).expect("sync");
    assert_eq!(body_of(&noor, doc_id, node), "Pizza for 60");
}

/// After a crash, an older build that knows nothing of the log opens the document and edits it.
/// Its version counts: the log must not keep the document from opening here again.
#[test]
fn a_log_for_an_older_version_of_the_document_is_ignored() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (mut avery, _, _, _, doc_id, node) = live_pair(&avery_pc, &noor_pc);
    let log = avery_pc.doc_dir(doc_id).join("changes.log");
    type_live(&mut avery, doc_id, node, "Pizza for 50");
    drop(avery);
    let left = fs::read(&log).expect("log");
    fs::remove_file(&log).expect("hide it");
    let mut older = avery_pc.start();
    older
        .edit_node_body_blocks(doc_id, node, &[para("Pizza for 60")])
        .expect("edit");
    older.flush_document(doc_id).expect("flush");
    drop(older);
    fs::write(&log, &left).expect("put it back");

    let mut avery = avery_pc.start();
    assert_eq!(body_of(&avery, doc_id, node), "Pizza for 60");
    type_live(&mut avery, doc_id, node, "Pizza for 70");
    drop(avery);
    assert_eq!(body_of(&avery_pc.start(), doc_id, node), "Pizza for 70");
}

/// A full or failing disk pauses collaboration rather than risking a split, and it goes on by
/// itself once writing works again.
#[test]
fn nothing_is_sent_while_the_log_cannot_be_written() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (mut avery, mut a, mut noor, mut n, doc_id, node) = live_pair(&avery_pc, &noor_pc);
    let log = avery_pc.doc_dir(doc_id).join("changes.log");
    // A folder in its place: every write to the log fails.
    fs::create_dir(&log).expect("block the log");

    avery
        .edit_node_body_blocks(doc_id, node, &[para("Pizza for 50")])
        .expect("typing goes on");
    assert!(avery.commit_live(doc_id).is_err());
    assert!(avery.live_generate(doc_id, &mut a).is_err());
    assert_eq!(body_of(&avery, doc_id, node), "Pizza for 50");

    fs::remove_dir(&log).expect("unblock the log");
    exchange(doc_id, &mut avery, &mut a, &mut noor, &mut n).expect("goes on");
    assert_eq!(body_of(&noor, doc_id, node), "Pizza for 50");
}

/// Receiving costs no log writes: whoever sent a change can send it again.
#[test]
fn collaborators_edits_alone_are_not_logged() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (mut avery, mut a, mut noor, mut n, doc_id, node) = live_pair(&avery_pc, &noor_pc);
    type_live(&mut noor, doc_id, node, "Pizza for 50");
    exchange(doc_id, &mut avery, &mut a, &mut noor, &mut n).expect("exchange");
    assert_eq!(body_of(&avery, doc_id, node), "Pizza for 50");
    assert!(!avery_pc.doc_dir(doc_id).join("changes.log").exists());
}

/// The live links flush while typing, the once-a-second write and a delete go on.
#[test]
fn flushing_does_not_get_in_the_way_of_other_writes() {
    let dir = std::env::temp_dir().join(format!("weft-test-flush-{}", Uuid::new_v4()));
    let store = FsLocalStore::new(&dir).expect("store");
    let doc_id = DocumentId::new();
    store.save_doc_bytes(&doc_id, b"0").expect("first save");
    let done = AtomicBool::new(false);
    thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                while !done.load(Ordering::SeqCst) {
                    store.flush_doc_changes(&doc_id).expect("flush");
                }
            });
        }
        for save in 1..=60 {
            let mut expected = save.to_string().into_bytes();
            store.save_doc_bytes(&doc_id, &expected).expect("save");
            for change in [&b"-a"[..], b"-b", b"-c"] {
                store.append_doc_changes(&doc_id, change).expect("append");
                expected.extend_from_slice(change);
            }
            let stored = store.load_doc_bytes(&doc_id).expect("load");
            assert_eq!(stored, Some(expected));
        }
        store.delete_document(&doc_id).expect("delete");
        done.store(true, Ordering::SeqCst);
    });
    assert_eq!(store.load_doc_bytes(&doc_id).expect("load"), None);
    let _ = fs::remove_dir_all(&dir);
}

/// Deleting a document removes its log too, although it is open.
#[test]
fn deleting_a_document_removes_its_log() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (mut avery, _, _, _, doc_id, node) = live_pair(&avery_pc, &noor_pc);
    type_live(&mut avery, doc_id, node, "Pizza for 50");
    avery.delete_document(doc_id).expect("delete");
    assert!(!avery_pc.doc_dir(doc_id).exists());
}

/// Joining a document again brings this installation's own earlier edits back from a
/// collaborator. They are not new edits, and an unfinished join still writes nothing.
#[test]
fn an_unfinished_join_with_our_own_old_edits_writes_nothing() {
    let (avery_pc, noor_pc) = (Computer::new("Avery"), Computer::new("Noor"));
    let (mut avery, _, mut noor, _, doc_id, node) = live_pair(&avery_pc, &noor_pc);
    avery.delete_document(doc_id).expect("delete");

    avery.prepare_live_doc(doc_id).expect("prepare");
    sync(doc_id, &mut noor, &mut avery).expect("exchange");
    assert_eq!(body_of(&avery, doc_id, node), "Pizza for 40");
    assert!(!avery_pc.doc_dir(doc_id).exists());

    let mut avery = avery_pc.start();
    assert!(avery.list_documents().expect("list").is_empty());
    join(doc_id, &mut noor, &mut avery);
    assert!(avery_pc.doc_dir(doc_id).exists());
}
