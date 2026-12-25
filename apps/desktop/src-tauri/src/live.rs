//! Live collaboration in the desktop shell (Stage 6f, `FR-037`..`FR-046`, `ADR-0011`).
//!
//! - [`EventBridge`] forwards engine events to the webview (`weft://live`), and tells it when a
//!   peer's on-demand LAN sync changed a document here (`weft://sync-applied`), which was the
//!   missing half of the LAN digest bug: the sharing side never refreshed after an inbound sync.
//! - [`LiveHub`] owns the iroh node, started only when a document is first put live or joined
//!   (nothing touches the network before that), its identity key, preferred port and saved
//!   rooms, all in `<workspace>/live/`, and the short commit cadence for live documents.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use serde::Serialize;
use tokio::runtime::Handle;
use weft_core::fs_store::atomic_write;
use weft_core::{DocumentId, FsLocalStore, WeftError, WeftService};
use weft_sync::live::{
    generate_secret_key, LiveConfig, LiveEvent, LiveEventSink, LiveNode, LiveRelay, RoomRecord,
};
use weft_sync::{SyncDiagnosticEvent, SyncDiagnosticSink};

use crate::saver::SAVE_STATE_EVENT;

/// Webview event carrying a [`LiveEvent`].
pub const LIVE_EVENT: &str = "weft://live";
/// Webview event sent after a peer's on-demand sync changed a document here.
pub const SYNC_APPLIED_EVENT: &str = "weft://sync-applied";
/// How often typing in a live document is committed and sent (throttle, not debounce).
pub const LIVE_COMMIT_MS: u64 = 100;

const LIVE_DIR: &str = "live";
const IDENTITY_FILE: &str = "identity.key";
const ROOMS_FILE: &str = "rooms.json";
const PORT_FILE: &str = "port";

/// Where events for the webview go (the Tauri app handle; a recorder in tests).
pub trait UiEmitter: Send + Sync {
    fn emit_json(&self, event: &str, payload: serde_json::Value);
}

/// Forwards engine and LAN-server events to the webview once one is attached.
#[derive(Default)]
pub struct EventBridge {
    target: RwLock<Option<Arc<dyn UiEmitter>>>,
}

impl EventBridge {
    /// Starts forwarding to `emitter`.
    pub fn attach(&self, emitter: Arc<dyn UiEmitter>) {
        if let Ok(mut target) = self.target.write() {
            *target = Some(emitter);
        }
    }

    /// Lists the documents whose latest edits are not on disk (see [`crate::saver`]).
    pub(crate) fn send_unsaved(&self, unsaved: &BTreeSet<DocumentId>) {
        self.send(SAVE_STATE_EVENT, &SaveState { unsaved });
    }

    fn send<T: Serialize>(&self, event: &str, payload: &T) {
        let target = self.target.read().ok().and_then(|t| t.clone());
        if let (Some(target), Ok(value)) = (target, serde_json::to_value(payload)) {
            target.emit_json(event, value);
        }
    }
}

impl LiveEventSink for EventBridge {
    fn emit(&self, event: LiveEvent) {
        self.send(LIVE_EVENT, &event);
    }
}

#[derive(Serialize)]
struct SaveState<'a> {
    unsaved: &'a BTreeSet<DocumentId>,
}

#[derive(Serialize)]
struct SyncApplied {
    doc_id: DocumentId,
}

impl SyncDiagnosticSink for EventBridge {
    fn emit(&self, event: SyncDiagnosticEvent) {
        if let SyncDiagnosticEvent::SyncSessionCompleted {
            doc_id,
            inbound: true,
            ..
        } = event
        {
            self.send(SYNC_APPLIED_EVENT, &SyncApplied { doc_id });
        }
    }
}

/// How the live node reaches peers.
#[derive(Debug, Clone, Copy)]
pub struct LiveOptions {
    pub relay: LiveRelay,
    /// Bind to loopback only (tests).
    pub loopback_only: bool,
}

impl Default for LiveOptions {
    fn default() -> Self {
        Self {
            relay: LiveRelay::Default,
            loopback_only: false,
        }
    }
}

type Node = LiveNode<FsLocalStore>;

/// The desktop's live node and what it keeps on disk.
pub struct LiveHub {
    dir: PathBuf,
    options: LiveOptions,
    service: Arc<Mutex<WeftService<FsLocalStore>>>,
    bridge: Arc<EventBridge>,
    node: Mutex<Option<Arc<Node>>>,
    starting: tokio::sync::Mutex<()>,
    commit_pending: Arc<Mutex<BTreeSet<DocumentId>>>,
    runtime: Handle,
}

impl LiveHub {
    pub fn new(
        workspace_dir: &Path,
        options: LiveOptions,
        service: Arc<Mutex<WeftService<FsLocalStore>>>,
        bridge: Arc<EventBridge>,
        runtime: Handle,
    ) -> Self {
        Self {
            dir: workspace_dir.join(LIVE_DIR),
            options,
            service,
            bridge,
            node: Mutex::new(None),
            starting: tokio::sync::Mutex::new(()),
            commit_pending: Arc::new(Mutex::new(BTreeSet::new())),
            runtime,
        }
    }

    /// The node, if it has been started.
    pub fn node(&self) -> Option<Arc<Node>> {
        self.node.lock().ok().and_then(|n| n.clone())
    }

    /// The node, starting it on first use.
    pub async fn ensure_node(&self) -> Result<Arc<Node>, WeftError> {
        if let Some(node) = self.node() {
            return Ok(node);
        }
        let _starting = self.starting.lock().await;
        if let Some(node) = self.node() {
            return Ok(node);
        }
        let secret_key = self.load_or_create_key()?;
        let records = self.load_records()?;
        let port_path = self.dir.join(PORT_FILE);
        let port = fs::read_to_string(&port_path)
            .ok()
            .and_then(|p| p.trim().parse().ok())
            .unwrap_or(0);
        let node = Arc::new(
            LiveNode::start(
                LiveConfig {
                    secret_key,
                    relay: self.options.relay,
                    loopback_only: self.options.loopback_only,
                    port,
                },
                Arc::clone(&self.service),
                Arc::clone(&self.bridge) as Arc<dyn LiveEventSink>,
            )
            .await?,
        );
        // Every saved session, live or stopped, so going live again finds its code and people.
        node.remember(records);
        if let Some(bound) = node.bound_port().filter(|p| *p != port) {
            let _ = atomic_write("live_port", &port_path, bound.to_string().as_bytes());
        }
        if let Ok(mut slot) = self.node.lock() {
            *slot = Some(Arc::clone(&node));
        }
        Ok(node)
    }

    /// Whether `doc_id` is live.
    pub fn is_live(&self, doc_id: DocumentId) -> bool {
        self.node().is_some_and(|n| n.is_live(doc_id))
    }

    /// Typing in a live document: commit and send it within [`LIVE_COMMIT_MS`], at most once
    /// per interval however fast the edits come.
    pub fn schedule_commit(&self, doc_id: DocumentId) {
        let Some(node) = self.node().filter(|n| n.is_live(doc_id)) else {
            return;
        };
        let first = self
            .commit_pending
            .lock()
            .is_ok_and(|mut pending| pending.insert(doc_id));
        if !first {
            return;
        }
        let pending = Arc::clone(&self.commit_pending);
        self.runtime.spawn(async move {
            tokio::time::sleep(Duration::from_millis(LIVE_COMMIT_MS)).await;
            if let Ok(mut pending) = pending.lock() {
                pending.remove(&doc_id);
            }
            node.local_change(doc_id);
        });
    }

    /// A committed local change (a new section, a move, a checkpoint…): send it now.
    pub fn notify_change(&self, doc_id: DocumentId) {
        if let Some(node) = self.node().filter(|n| n.is_live(doc_id)) {
            node.local_change(doc_id);
        }
    }

    /// Takes a document off live, keeping its session to continue it later.
    pub fn stop(&self, doc_id: DocumentId) {
        if let Some(node) = self.node().filter(|n| n.is_live(doc_id)) {
            node.stop(doc_id);
            self.save_records();
        }
    }

    /// Drops a document's session, live or not (it is being deleted here).
    pub fn forget(&self, doc_id: DocumentId) {
        if let Some(node) = self.node() {
            node.forget(doc_id);
            self.save_records();
            return;
        }
        // Not started in this run: the saved sessions are all there is.
        let Ok(mut records) = self.load_records() else {
            return;
        };
        let before = records.len();
        records.retain(|r| r.doc_id != doc_id);
        if records.len() != before {
            self.write_records(&records);
        }
    }

    /// Resumes the documents that were live when Weft last closed.
    pub async fn resume_saved(&self) {
        let Ok(mut records) = self.load_records() else {
            return;
        };
        records.retain(|r| r.live);
        if records.is_empty() {
            return;
        }
        let Ok(node) = self.ensure_node().await else {
            return;
        };
        for record in records {
            let doc_id = record.doc_id;
            if let Err(WeftError::DocumentNotFound(_)) =
                node.go_live(doc_id, record.title, false).await
            {
                node.forget(doc_id);
            }
        }
        self.save_records();
    }

    /// Saves the sessions so they can be continued: secrets, member addresses, and who gave
    /// the code.
    pub fn save_records(&self) {
        if let Some(node) = self.node() {
            self.write_records(&node.records());
        }
    }

    fn write_records(&self, records: &[RoomRecord]) {
        if let Ok(json) = serde_json::to_vec_pretty(records) {
            let _ = atomic_write("live_rooms", &self.dir.join(ROOMS_FILE), &json);
        }
    }

    /// The saved sessions. A file that cannot be read now is an error, not an empty list: the
    /// next save would replace it, and with it the codes people were given. A damaged one is
    /// kept beside the new one.
    fn load_records(&self) -> Result<Vec<RoomRecord>, WeftError> {
        let path = self.dir.join(ROOMS_FILE);
        let Some(bytes) = read_if_present("live_rooms", &path)? else {
            return Ok(Vec::new());
        };
        Ok(serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            let _ = fs::rename(&path, path.with_extension("damaged.json"));
            Vec::new()
        }))
    }

    /// App exit: remember the rooms, then take them off live (pending edits are written).
    /// Idempotent: the node is taken out, so a second call does not save an empty list.
    pub fn shutdown(&self) {
        if let Some(node) = self.node() {
            self.save_records();
            node.stop_all();
        }
        if let Ok(mut slot) = self.node.lock() {
            slot.take();
        }
    }

    /// As [`Self::shutdown`], then closes the endpoint and waits for it, freeing its port.
    pub async fn close(&self) {
        let node = self.node();
        self.shutdown();
        if let Some(node) = node {
            node.shutdown().await;
        }
    }

    /// The installation's live identity: a key kept here so its endpoint id, and so the
    /// invites it made, survive restarts.
    fn load_or_create_key(&self) -> Result<[u8; 32], WeftError> {
        let path = self.dir.join(IDENTITY_FILE);
        if let Some(bytes) = read_if_present("live_identity", &path)? {
            if let Ok(key) = <[u8; 32]>::try_from(bytes.as_slice()) {
                return Ok(key);
            }
        }
        let key = generate_secret_key();
        atomic_write("live_identity", &path, &key)?;
        Ok(key)
    }
}

fn read_if_present(operation: &str, path: &Path) -> Result<Option<Vec<u8>>, WeftError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(WeftError::PersistenceError {
            operation: operation.into(),
            detail: err.kind().to_string(),
        }),
    }
}
