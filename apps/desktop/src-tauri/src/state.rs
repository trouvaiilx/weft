use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::runtime::Handle;
use weft_core::{
    DiffDigest, DocumentId, FsLocalStore, LocalProfile, PeerAddress, ProjectedTree, WeftError,
    WeftService, WorkspaceLock,
};
use weft_sync::{LanSyncClient, LanSyncServer, LanSyncServerHandle, MdnsDiscovery};

use crate::live::{EventBridge, LiveHub, LiveOptions};
use crate::saver::Saver;

const DEFAULT_CONNECT_TIMEOUT_MS: u64 = 3_000;
/// Longest closing Weft waits for goodbyes to live peers to leave.
const GOODBYE_TIMEOUT: Duration = Duration::from_millis(500);

/// Controlled usability-study mode toggle (`FR-031`, `NFR-012`, `AC-031`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StudyMode {
    /// Treatment condition: attributed semantic review digest panel enabled.
    Review,
    /// Conventional baseline: identical editor and on-demand LAN sync with review digest hidden.
    SilentMerge,
}

/// Complete workspace UI snapshot returned to React (`apps/desktop/src`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
    pub local_profile: Option<LocalProfile>,
    pub active_doc_id: Option<DocumentId>,
    pub projected_tree: Option<ProjectedTree>,
    pub review_digest: Option<DiffDigest>,
    /// Optional default `start_heads` frontier tracked per document (`WeftService::checkpoint_baselines`), hex-encoded.
    pub checkpoint_baseline_heads: Option<Vec<String>>,
    pub study_mode: StudyMode,
    /// Where peers reach LAN Sync here; `None` until something has been shared.
    pub local_listen_addr: Option<String>,
    pub mdns_enabled: bool,
}

/// One open document as an editor pane shows it. With split view several documents are on screen
/// at once, while [`WorkspaceSnapshot`] carries only the one opened last (`ADR-0012`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentView {
    pub projected_tree: ProjectedTree,
    /// `None` in `SilentMerge`, before a profile exists, and for a document with no history yet.
    pub review_digest: Option<DiffDigest>,
    pub checkpoint_baseline_heads: Option<Vec<String>>,
}

/// Shared Tauri application state holding core service, LAN transport, mDNS, and saver.
pub struct AppState {
    pub service: Arc<Mutex<WeftService<FsLocalStore>>>,
    pub sync_client: LanSyncClient,
    /// The LAN Sync listener (see [`Self::listen`]).
    listener: Mutex<Option<LanSyncServerHandle>>,
    bind_addr: PeerAddress,
    pub mdns: Mutex<MdnsDiscovery>,
    pub active_doc_id: Mutex<Option<DocumentId>>,
    pub study_mode: Mutex<StudyMode>,
    runtime: Handle,
    pub saver: Arc<Saver>,
    /// Events for the webview (`weft://live`, `weft://sync-applied`, `weft://save-state`).
    pub events: Arc<EventBridge>,
    /// Live collaboration (Stage 6f); the iroh node starts on first use.
    pub live: LiveHub,
    /// Let go only after `drop` has saved everything.
    _workspace_lock: WorkspaceLock,
}

impl AppState {
    /// Opens the workspace. Fails with [`WeftError::WorkspaceInUse`] while another Weft has it
    /// open. LAN Sync will listen on `bind_addr`, once [`Self::listen`] is called.
    pub async fn bootstrap(
        workspace_dir: PathBuf,
        bind_addr: PeerAddress,
    ) -> Result<Self, WeftError> {
        Self::bootstrap_with(workspace_dir, bind_addr, LiveOptions::default()).await
    }

    /// As [`Self::bootstrap`], with explicit live-node options (tests turn relays off).
    pub async fn bootstrap_with(
        workspace_dir: PathBuf,
        bind_addr: PeerAddress,
        live_options: LiveOptions,
    ) -> Result<Self, WeftError> {
        // Before anything else: opening the store tidies up files the other Weft may be writing.
        let workspace_lock = WorkspaceLock::acquire(&workspace_dir)?;
        let store = FsLocalStore::new(workspace_dir.clone())?;
        let service = Arc::new(Mutex::new(WeftService::new(store)?));
        let events = Arc::new(EventBridge::default());
        let runtime = Handle::current();
        let live = LiveHub::new(
            &workspace_dir,
            live_options,
            Arc::clone(&service),
            Arc::clone(&events),
            runtime.clone(),
        );

        let saver = Saver::new(Arc::clone(&service), Arc::clone(&events), runtime.clone());

        Ok(Self {
            service,
            sync_client: LanSyncClient::new(DEFAULT_CONNECT_TIMEOUT_MS),
            listener: Mutex::new(None),
            bind_addr,
            mdns: Mutex::new(MdnsDiscovery::new_disabled()),
            active_doc_id: Mutex::new(None),
            study_mode: Mutex::new(StudyMode::Review),
            runtime,
            saver,
            events,
            live,
            _workspace_lock: workspace_lock,
        })
    }

    /// The workspace, locked. A panic while it was locked before does not fail this or anything
    /// after it: `WeftService::lock_shared` puts the open documents right first.
    pub fn service(&self) -> MutexGuard<'_, WeftService<FsLocalStore>> {
        WeftService::lock_shared(&self.service)
    }

    /// Opens the LAN Sync listener if it is not open yet, and returns its address.
    ///
    /// Called when a document is first shared or this computer first made discoverable. Before
    /// that Weft has nothing to offer the network, so it does not listen, and Windows does not
    /// ask about its firewall. It then stays open until Weft closes: others were given its port.
    pub fn listen(&self) -> Result<PeerAddress, WeftError> {
        let mut listener = lock(&self.listener);
        if let Some(open) = &*listener {
            return Ok(open.local_addr().clone());
        }
        let _in_runtime = self.runtime.enter();
        // The sink hears about finished inbound syncs, so that the webview refreshes (`FR-045`).
        let server = LanSyncServer::listen(self.bind_addr.clone(), Arc::clone(&self.service))?
            .with_diagnostic_sink(
                Arc::clone(&self.events) as Arc<dyn weft_sync::SyncDiagnosticSink>
            );
        let addr = server.local_addr().clone();
        *listener = Some(server.spawn());
        Ok(addr)
    }

    /// Where [`Self::listen`] listens, if it does.
    pub fn listen_addr(&self) -> Option<PeerAddress> {
        lock(&self.listener)
            .as_ref()
            .map(|open| open.local_addr().clone())
    }

    /// Typing in `doc_id`: saved once it pauses (`FR-011`). A live document is also committed and
    /// sent every `LIVE_COMMIT_MS` while typing (`FR-039`).
    pub fn typed(&self, doc_id: DocumentId) {
        self.live.schedule_commit(doc_id);
        self.saver.save_after_typing(doc_id);
    }

    /// As [`Self::shutdown`], but gives live peers time to receive the goodbye, so they see this
    /// user leave rather than reconnect. For the app closing; must not run on a runtime thread.
    pub fn close(&self) {
        self.saver.save_all();
        self.runtime.block_on(async {
            let _ = tokio::time::timeout(GOODBYE_TIMEOUT, self.live.close()).await;
        });
        self.shutdown();
    }

    /// Idempotently flushes pending edits, takes live documents off live (remembering them for
    /// next start), stops mDNS discovery, and stops the LAN sync listener.
    pub fn shutdown(&self) {
        self.saver.shutdown();
        self.live.shutdown();
        if let Ok(mut mdns) = self.mdns.lock() {
            mdns.shutdown();
        }
        if let Some(mut open) = lock(&self.listener).take() {
            open.shutdown();
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Drop for AppState {
    fn drop(&mut self) {
        self.shutdown();
    }
}
