//! What must hold for a person's work whatever goes wrong around it: a second Weft on the same
//! folder, a full disk, a damaged file, a refused command, closing right after typing.

use std::fs;
use std::path::{Path, PathBuf};

use uuid::Uuid;
use weft_core::{DocumentId, FsLocalStore, NodeId, PeerAddress, WeftService};
use weft_desktop::commands::{
    add_node_impl, create_document_impl, edit_node_body_impl, get_document_view_impl,
    list_documents_impl, rename_node_impl, set_local_profile_impl,
};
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
