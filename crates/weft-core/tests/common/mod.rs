//! Helpers for tests that restart Weft on a real workspace folder and sync two of them.
//! Dropping a service and opening its folder again is a crash: a service writes nothing on drop.
#![allow(dead_code)] // Each test binary uses its own part of this.

use std::fs;
use std::path::PathBuf;

use automerge::sync::State;
use uuid::Uuid;
use weft_core::{
    BlockType, BodyBlock, DocumentId, FsLocalStore, InlineMarks, InlineSpan, NodeId, WeftError,
    WeftService,
};

pub type Service = WeftService<FsLocalStore>;

/// One computer's workspace folder.
pub struct Computer {
    dir: PathBuf,
}

impl Computer {
    pub fn new(who: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("weft-test-{who}-{}", Uuid::new_v4()));
        let computer = Self { dir };
        computer
            .start()
            .set_local_profile(who.to_string())
            .expect("profile");
        computer
    }

    /// Where a document's files are.
    pub fn doc_dir(&self, doc_id: DocumentId) -> PathBuf {
        self.dir.join("docs").join(doc_id.to_string())
    }

    /// Starts Weft here, reading only what is on disk.
    pub fn start(&self) -> Service {
        WeftService::new(FsLocalStore::new(&self.dir).expect("store")).expect("service")
    }
}

impl Drop for Computer {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

pub fn para(text: &str) -> BodyBlock {
    BodyBlock {
        block_type: BlockType::Paragraph,
        level: None,
        parents: Vec::new(),
        row_start: false,
        cell_start: false,
        spans: vec![InlineSpan {
            text: text.to_string(),
            marks: InlineMarks::default(),
        }],
    }
}

pub fn body_of(svc: &Service, doc_id: DocumentId, node: NodeId) -> String {
    svc.project_tree(doc_id, None).expect("tree").nodes[&node]
        .body
        .clone()
}

pub fn title_of(svc: &Service, doc_id: DocumentId, node: NodeId) -> String {
    svc.project_tree(doc_id, None).expect("tree").nodes[&node]
        .title
        .clone()
}

/// Runs the live sync steps between two services until neither has anything to send.
pub fn exchange(
    doc_id: DocumentId,
    a: &mut Service,
    a_state: &mut State,
    b: &mut Service,
    b_state: &mut State,
) -> Result<(), WeftError> {
    for _ in 0..32 {
        let mut quiet = true;
        if let Some(msg) = a.live_generate(doc_id, a_state)? {
            b.live_receive(doc_id, b_state, &msg)?;
            quiet = false;
        }
        if let Some(msg) = b.live_generate(doc_id, b_state)? {
            a.live_receive(doc_id, a_state, &msg)?;
            quiet = false;
        }
        if quiet {
            return Ok(());
        }
    }
    panic!("live exchange did not settle");
}

/// A new link between two services, run until both have everything.
pub fn sync(doc_id: DocumentId, a: &mut Service, b: &mut Service) -> Result<(), WeftError> {
    exchange(doc_id, a, &mut State::new(), b, &mut State::new())
}

/// `guest` joins `host`'s live document.
pub fn join(doc_id: DocumentId, host: &mut Service, guest: &mut Service) {
    guest.prepare_live_doc(doc_id).expect("prepare");
    sync(doc_id, host, guest).expect("first exchange");
    assert!(guest.complete_live_join(doc_id).expect("join"));
}
