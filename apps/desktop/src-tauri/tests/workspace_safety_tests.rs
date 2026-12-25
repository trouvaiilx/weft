//! What must hold for a person's work whatever goes wrong around it: a second Weft on the same
//! folder, a full disk, a damaged file, a refused command, closing right after typing.

use std::fs;
use std::path::{Path, PathBuf};

use uuid::Uuid;
use weft_core::{DocumentId, FsLocalStore, NodeId, PeerAddress, WeftService};
use weft_desktop::commands::{
    add_node_impl, create_document_impl, edit_node_body_impl, export_weft_archive_impl,
    get_document_view_impl, get_workspace_snapshot_impl, list_documents_impl,
    open_waiting_files_impl, rename_node_impl, set_local_profile_impl,
};
use weft_desktop::opened::WaitingFiles;
use weft_desktop::AppState;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("weft-safety-{}", Uuid::new_v4()));
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

async fn start(dir: &Path) -> AppState {
    let state = AppState::bootstrap(
        dir.to_path_buf(),
        PeerAddress {
            host: "127.0.0.1".into(),
            port: 0,
        },
    )
    .await
    .expect("bootstrap");
    set_local_profile_impl(&state, "Avery".into()).expect("profile");
    state
}

fn document_with_section(state: &AppState, title: &str) -> (DocumentId, NodeId) {
    let doc_id = create_document_impl(state, title.into()).expect("create");
    let node =
        add_node_impl(state, doc_id, None, "Venue".into(), "Hall A".into(), None).expect("section");
    (doc_id, node)
}

/// The section's text as a Weft started now would read it.
fn body_on_disk(dir: &Path, doc_id: DocumentId, node: NodeId) -> String {
    let service = WeftService::new(FsLocalStore::new(dir).expect("store")).expect("service");
    let tree = service.project_tree(doc_id, None).expect("tree");
    tree.nodes[&node].body.clone()
}

#[tokio::test]
async fn a_second_weft_cannot_open_the_same_workspace() {
    let dir = TempDir::new();
    let first = start(&dir.0).await;
    let second = AppState::bootstrap(
        dir.0.clone(),
        PeerAddress {
            host: "127.0.0.1".into(),
            port: 0,
        },
    )
    .await;
    assert!(second.is_err(), "both would write the same documents");
    drop(second);
    drop(first);
    start(&dir.0).await;
}

#[tokio::test]
async fn one_damaged_document_does_not_hide_the_others() {
    let dir = TempDir::new();
    let state = start(&dir.0).await;
    let (good, _) = document_with_section(&state, "Good");
    let (damaged, _) = document_with_section(&state, "Damaged");
    drop(state);
    let file = dir
        .0
        .join("docs")
        .join(damaged.to_string())
        .join("doc.automerge");
    fs::write(&file, b"not a document").expect("damage");

    let state = start(&dir.0).await;
    let listed = list_documents_impl(&state).expect("the list still loads");
    assert_eq!(listed.iter().map(|d| d.doc_id).collect::<Vec<_>>(), [good]);
}

#[tokio::test(flavor = "multi_thread")]
async fn typing_is_not_lost_when_the_next_command_is_refused() {
    let dir = TempDir::new();
    let state = start(&dir.0).await;
    let (left, node) = document_with_section(&state, "Left");
    // Split view: another document was opened last.
    document_with_section(&state, "Right");

    edit_node_body_impl(&state, left, node, "Hall B".into()).expect("type");
    rename_node_impl(&state, left, node, "  ".into()).expect_err("a blank title is refused");
    state.shutdown();
    drop(state);
    assert_eq!(body_on_disk(&dir.0, left, node), "Hall B");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_save_is_shown_and_tried_again() {
    let dir = TempDir::new();
    let state = start(&dir.0).await;
    let (doc_id, node) = document_with_section(&state, "Plan");

    // Nothing can be written over a folder, as nothing can be written to a full disk.
    let file = dir
        .0
        .join("docs")
        .join(doc_id.to_string())
        .join("doc.automerge");
    let kept = fs::read(&file).expect("read");
    fs::remove_file(&file).expect("remove");
    fs::create_dir_all(file.join("in-the-way")).expect("block");

    edit_node_body_impl(&state, doc_id, node, "Hall B".into()).expect("type");
    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
    let view = get_document_view_impl(&state, doc_id).expect("view");
    assert!(
        view.projected_tree.has_uncommitted_ops,
        "the text is only in memory, so it must not count as saved"
    );

    fs::remove_dir_all(&file).expect("unblock");
    fs::write(&file, kept).expect("restore");
    state.shutdown();
    drop(state);
    assert_eq!(body_on_disk(&dir.0, doc_id, node), "Hall B");
}

#[tokio::test]
async fn files_opened_with_weft_are_imported_once_and_never_merged() {
    let (theirs, mine, files) = (TempDir::new(), TempDir::new(), TempDir::new());
    let other = start(&theirs.0).await;
    let (doc_id, node) = document_with_section(&other, "Plan");
    let plan = files.0.join("plan.weft");
    export_weft_archive_impl(&other, doc_id, plan.display().to_string(), false).expect("export");
    edit_node_body_impl(&other, doc_id, node, "Hall B".into()).expect("edit");
    let newer = files.0.join("newer.weft");
    export_weft_archive_impl(&other, doc_id, newer.display().to_string(), false).expect("export");
    let notes = files.0.join("notes.txt");
    fs::write(&notes, "not a document").expect("write");

    // Nobody gave their name yet: the file keeps waiting.
    let state = AppState::bootstrap(
        mine.0.clone(),
        PeerAddress {
            host: "127.0.0.1".into(),
            port: 0,
        },
    )
    .await
    .expect("bootstrap");
    let waiting = WaitingFiles::default();
    waiting.add(vec![plan.clone()]);
    let none = open_waiting_files_impl(&state, &waiting).expect("open");
    assert!(none.opened.is_empty() && none.failed.is_empty());

    set_local_profile_impl(&state, "Blair".into()).expect("profile");
    let first = open_waiting_files_impl(&state, &waiting).expect("open");
    assert_eq!(first.opened.len(), 1);
    assert_eq!(first.opened[0].doc_id, doc_id);
    assert!(!first.opened[0].already_here);
    let again = open_waiting_files_impl(&state, &waiting).expect("open");
    assert!(again.opened.is_empty(), "each file is opened once");

    // The document in the second file is here already, with other text. The third is no document.
    let (second_id, _) = document_with_section(&state, "Mine");
    waiting.add(vec![newer.clone(), notes, files.0.join("gone.weft")]);
    let later = open_waiting_files_impl(&state, &waiting).expect("open");
    assert!(later.opened[0].already_here);
    let snapshot = get_workspace_snapshot_impl(&state).expect("snapshot");
    assert_eq!(snapshot.active_doc_id, Some(doc_id));
    assert_ne!(snapshot.active_doc_id, Some(second_id));
    let view = get_document_view_impl(&state, doc_id).expect("view");
    assert_eq!(view.projected_tree.nodes[&node].body, "Hall A");
    let failed: Vec<_> = later
        .failed
        .iter()
        .map(|file| (file.name.as_str(), file.message.as_str()))
        .collect();
    assert_eq!(
        failed,
        [
            (
                "notes.txt",
                "The file is not a Weft document, or it is damaged."
            ),
            ("gone.weft", "The file could not be read."),
        ]
    );
}
