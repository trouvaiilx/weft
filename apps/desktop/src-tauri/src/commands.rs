use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::State;
use weft_core::{
    BodyBlock, CheckpointId, ClashChoice, DiffDigest, DocumentId, DocumentSummary, FsLocalStore,
    LocalProfile, NodeId, PeerAddress, ProjectedTree, SharedDocSummary, SyncSessionOutcome,
    WeftError, WeftService,
};
use weft_sync::live::{ActivityKind, Invite, LiveStart, PeerPresence, PresenceUpdate, RoomStatus};
use weft_sync::{format_endpoint, DiscoveredPeer, MdnsDiscovery};

use crate::error::{listen_error, live_error, parse_heads_hex, IpcError};
use crate::opened::WaitingFiles;
use crate::state::{AppState, DocumentView, StudyMode, WorkspaceSnapshot};

/// Far beyond any real document (2,000 sections with 10,000 edits take under 2 MB), and small
/// enough to read into memory: whatever was picked by mistake must not use all of it.
const MAX_IMPORT_BYTES: u64 = 256 * 1024 * 1024;

static EXPORT_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A document as it is now. Reading it leaves typing that is not committed yet open (`FR-011`),
/// and an edit whose save failed counts as uncommitted.
fn current_tree(
    svc: &mut WeftService<FsLocalStore>,
    doc_id: DocumentId,
) -> Result<ProjectedTree, WeftError> {
    let mut tree = svc.project_tree(doc_id, None)?;
    tree.has_uncommitted_ops = svc.has_unsaved_edits(doc_id);
    Ok(tree)
}

/// A document's outline, unreviewed changes and checkpoint baseline, as one consistent read.
fn document_view(
    svc: &mut WeftService<FsLocalStore>,
    doc_id: DocumentId,
    review: bool,
) -> Result<DocumentView, IpcError> {
    let projected_tree = current_tree(svc, doc_id)?;
    let checkpoint_baseline_heads = svc.checkpoint_baseline_heads(doc_id);
    let review_digest = if review && !projected_tree.heads.is_empty() {
        let committed_heads = parse_heads_hex(&projected_tree.heads)?;
        Some(svc.compute_digest(doc_id, Some(&committed_heads))?)
    } else {
        None
    };
    Ok(DocumentView {
        projected_tree,
        review_digest,
        checkpoint_baseline_heads,
    })
}

/// Makes a change to a document and saves it, with any typing that was waiting to be saved. The
/// typing is saved even when the change is refused.
///
/// A failed save does not undo the change, so it is not an error here: `Saver` tells the user and
/// tries again.
fn change<T>(
    state: &AppState,
    doc_id: DocumentId,
    change: impl FnOnce(&mut WeftService<FsLocalStore>) -> Result<T, WeftError>,
) -> Result<T, IpcError> {
    let changed = change(&mut state.service());
    state.saver.save(doc_id);
    state.live.notify_change(doc_id);
    Ok(changed?)
}

/// Returns active `WorkspaceSnapshot` including `checkpoint_baseline_heads` and `study_mode`.
pub fn get_workspace_snapshot_impl(state: &AppState) -> Result<WorkspaceSnapshot, IpcError> {
    let active_doc_id = *state
        .active_doc_id
        .lock()
        .map_err(|_| IpcError::internal_lock("get_workspace_snapshot_active_doc"))?;
    let study_mode = *state
        .study_mode
        .lock()
        .map_err(|_| IpcError::internal_lock("get_workspace_snapshot_study_mode"))?;
    let mdns_enabled = state
        .mdns
        .lock()
        .map_err(|_| IpcError::internal_lock("get_workspace_snapshot_mdns"))?
        .is_enabled();

    let mut svc = state.service();
    let local_profile = svc.get_local_profile()?;

    let (projected_tree, review_digest, checkpoint_baseline_heads) = match active_doc_id {
        Some(doc_id) => {
            let review = study_mode == StudyMode::Review && local_profile.is_some();
            let view = document_view(&mut svc, doc_id, review)?;
            (
                Some(view.projected_tree),
                view.review_digest,
                view.checkpoint_baseline_heads,
            )
        }
        None => (None, None, None),
    };

    Ok(WorkspaceSnapshot {
        local_profile,
        active_doc_id,
        projected_tree,
        review_digest,
        checkpoint_baseline_heads,
        study_mode,
        local_listen_addr: state.listen_addr().as_ref().map(format_endpoint),
        mdns_enabled,
    })
}

/// Lists isolated workspace documents (`DocumentSummary`) with `ReviewState`.
pub fn list_documents_impl(state: &AppState) -> Result<Vec<DocumentSummary>, IpcError> {
    let mut svc = state.service();
    Ok(svc.list_documents()?)
}

/// How many documents the last [`list_documents_impl`] left out because they cannot be read.
pub fn count_unreadable_documents_impl(state: &AppState) -> usize {
    state.service().unreadable_documents().len()
}

/// Creates a new hierarchical document, flushes any prior debounced doc, and sets `active_doc_id`.
pub fn create_document_impl(state: &AppState, title: String) -> Result<DocumentId, IpcError> {
    state.saver.save_all();
    let doc_id = {
        let mut svc = state.service();
        svc.create_document(&title)?
    };
    *state
        .active_doc_id
        .lock()
        .map_err(|_| IpcError::internal_lock("create_document_active_doc"))? = Some(doc_id);
    Ok(doc_id)
}

/// Renames a document with an attributed, synced `root.title` write (`FR-033`, `ADR-0009`).
/// Pending debounced edits are committed first; returns the stored (trimmed) title.
pub fn rename_document_impl(
    state: &AppState,
    doc_id: DocumentId,
    title: String,
) -> Result<String, IpcError> {
    change(state, doc_id, |svc| svc.rename_document(doc_id, &title))
}

/// Removes a document from this computer only (`FR-034`, `ADR-0009`): cancels its debounce
/// timer, unshares it, deletes every stored file, and clears `active_doc_id` if it was open.
/// Peers keep their copies.
pub fn delete_document_impl(state: &AppState, doc_id: DocumentId) -> Result<(), IpcError> {
    state.live.forget(doc_id);
    {
        let mut svc = state.service();
        svc.delete_document(doc_id)?;
    }
    state.saver.forget(doc_id);
    let mut active = state
        .active_doc_id
        .lock()
        .map_err(|_| IpcError::internal_lock("delete_document_active_doc"))?;
    if *active == Some(doc_id) {
        *active = None;
    }
    Ok(())
}

/// Loads persisted Automerge document, flushes any prior debounced doc, and sets `active_doc_id`.
pub fn open_document_impl(state: &AppState, doc_id: DocumentId) -> Result<ProjectedTree, IpcError> {
    state.saver.save_all();
    let tree = {
        let mut svc = state.service();
        svc.open_document(doc_id)?
    };
    *state
        .active_doc_id
        .lock()
        .map_err(|_| IpcError::internal_lock("open_document_active_doc"))? = Some(doc_id);
    Ok(tree)
}

/// Adds root or child node (`FR-005`) and commits cleanly.
pub fn add_node_impl(
    state: &AppState,
    doc_id: DocumentId,
    parent_id: Option<NodeId>,
    title: String,
    body: String,
    after_sibling: Option<NodeId>,
) -> Result<NodeId, IpcError> {
    change(state, doc_id, |svc| {
        svc.add_node(doc_id, parent_id, title, body, after_sibling)
    })
}

/// Updates Automerge `Text` `body` and schedules ~600ms debounced auto-commit (`FR-006`, `FR-011`).
pub fn edit_node_body_impl(
    state: &AppState,
    doc_id: DocumentId,
    node_id: NodeId,
    body: String,
) -> Result<(), IpcError> {
    {
        let mut svc = state.service();
        svc.edit_node_body(doc_id, node_id, &body)?;
    }
    state.typed(doc_id);
    Ok(())
}

/// Writes a node's body as blocks with formatting and schedules the same ~600ms debounced
/// auto-commit as `edit_node_body_impl` (Stage 6e, `FR-035`, `ADR-0010` §3). Invalid blocks
/// are refused by `weft-core` before anything is written.
///
/// With `base` (the body the editor last had from Weft), the write is merged with whatever
/// peers changed since, instead of overwriting it (Stage 6f, `FR-044`); the merged body is
/// returned when it differs from `blocks`, for the editor to show.
pub fn edit_node_body_blocks_impl(
    state: &AppState,
    doc_id: DocumentId,
    node_id: NodeId,
    blocks: Vec<BodyBlock>,
    base: Option<Vec<BodyBlock>>,
) -> Result<Option<Vec<BodyBlock>>, IpcError> {
    let merged = {
        let mut svc = state.service();
        match base {
            Some(base) => svc.edit_node_body_blocks_from(doc_id, node_id, &base, &blocks)?,
            None => {
                svc.edit_node_body_blocks(doc_id, node_id, &blocks)?;
                None
            }
        }
    };
    state.typed(doc_id);
    Ok(merged)
}

/// Updates node `title` (`FR-007`) and commits cleanly.
pub fn rename_node_impl(
    state: &AppState,
    doc_id: DocumentId,
    node_id: NodeId,
    title: String,
) -> Result<(), IpcError> {
    change(state, doc_id, |svc| svc.rename_node(doc_id, node_id, title))
}

/// Makes the words of a clash in the review what the user chose (`FR-054`) and commits cleanly.
pub fn settle_clash_impl(
    state: &AppState,
    doc_id: DocumentId,
    node_id: NodeId,
    clash_id: String,
    choice: ClashChoice,
) -> Result<(), IpcError> {
    change(state, doc_id, |svc| {
        svc.settle_clash(doc_id, node_id, &clash_id, choice)
    })
}

/// Sets `deleted = true` tombstone on a node and its subtree (`FR-008`) and commits cleanly.
pub fn delete_node_subtree_impl(
    state: &AppState,
    doc_id: DocumentId,
    node_id: NodeId,
) -> Result<(), IpcError> {
    change(state, doc_id, |svc| {
        svc.delete_node_subtree(doc_id, node_id)
    })
}

/// Reparents node under `new_parent` or root (`FR-009`) and commits cleanly.
pub fn move_node_impl(
    state: &AppState,
    doc_id: DocumentId,
    node_id: NodeId,
    new_parent: Option<NodeId>,
    after_sibling: Option<NodeId>,
) -> Result<(), IpcError> {
    change(state, doc_id, |svc| {
        svc.move_node(doc_id, node_id, new_parent, after_sibling)
    })
}

/// Updates sibling fractional `order_key` (`FR-010`) and commits cleanly.
pub fn reorder_node_impl(
    state: &AppState,
    doc_id: DocumentId,
    node_id: NodeId,
    prev_sibling: Option<NodeId>,
    next_sibling: Option<NodeId>,
) -> Result<(), IpcError> {
    change(state, doc_id, |svc| {
        svc.reorder_node(doc_id, node_id, prev_sibling, next_sibling)
    })
}

/// Configures local `display_name` + `ActorId` (`FR-015`).
pub fn set_local_profile_impl(
    state: &AppState,
    display_name: String,
) -> Result<LocalProfile, IpcError> {
    let profile = {
        let mut svc = state.service();
        svc.set_local_profile(display_name)?
    };
    if let Some(node) = state.live.node() {
        node.set_identity(profile.display_name.clone(), profile.actor_id_hex.clone());
    }
    Ok(profile)
}

/// Parses optional hex head bounds and attaches a rationale checkpoint (`FR-026`).
pub fn add_rationale_checkpoint_impl(
    state: &AppState,
    doc_id: DocumentId,
    start_heads: Option<Vec<String>>,
    end_heads: Option<Vec<String>>,
    note: String,
) -> Result<CheckpointId, IpcError> {
    let parsed_start = start_heads.as_deref().map(parse_heads_hex).transpose()?;
    let parsed_end = end_heads.as_deref().map(parse_heads_hex).transpose()?;

    let added = state.service().add_rationale_checkpoint(
        doc_id,
        parsed_start.as_deref(),
        parsed_end.as_deref(),
        note.clone(),
    );
    if added.is_err() {
        // It may have failed after committing typing that is now to be saved without it.
        state.saver.save_after_typing(doc_id);
    }
    let cp_id = added?;
    // Live: the checkpoint reaches every collaborator's digest at once, with a notice
    // (`FR-043`).
    if let Some(node) = state.live.node().filter(|n| n.is_live(doc_id)) {
        node.local_change(doc_id);
        node.send_activity(
            doc_id,
            ActivityKind::Checkpoint {
                note: note.trim().to_string(),
            },
        );
    }
    Ok(cp_id)
}

/// Computes snapshot-locked `DiffDigest` relative to `last_seen_heads` (`FR-027`..`FR-029`).
pub fn compute_digest_impl(
    state: &AppState,
    doc_id: DocumentId,
    target_heads: Option<Vec<String>>,
) -> Result<DiffDigest, IpcError> {
    let parsed_target = target_heads.as_deref().map(parse_heads_hex).transpose()?;
    let mut svc = state.service();
    Ok(svc.compute_digest(doc_id, parsed_target.as_deref())?)
}

/// Advances local `last_seen_heads` strictly to `target_heads` (`FR-030`).
pub fn mark_reviewed_impl(
    state: &AppState,
    doc_id: DocumentId,
    target_heads: Vec<String>,
) -> Result<(), IpcError> {
    let parsed_target = parse_heads_hex(&target_heads)?;
    let mut svc = state.service();
    svc.mark_reviewed(doc_id, &parsed_target)?;
    Ok(())
}

/// Marks/unmarks document in LAN session catalog (`FR-018`).
pub fn set_doc_shared_impl(
    state: &AppState,
    doc_id: DocumentId,
    shared: bool,
) -> Result<(), IpcError> {
    if shared {
        state.listen().map_err(listen_error)?;
        state.saver.save(doc_id);
    }
    state.service().set_doc_shared(doc_id, shared)?;
    Ok(())
}

/// Enables or disables optional mDNS peer discovery (`FR-017`).
pub fn toggle_mdns_impl(state: &AppState, enabled: bool) -> Result<bool, IpcError> {
    if !enabled {
        let mut mdns = state
            .mdns
            .lock()
            .map_err(|_| IpcError::internal_lock("toggle_mdns_off"))?;
        mdns.shutdown();
        *mdns = MdnsDiscovery::new_disabled();
        return Ok(false);
    }

    let instance_name = {
        let svc = state.service();
        svc.get_local_profile()?
            .map(|p| p.display_name)
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| "weft-peer".to_string())
    };

    let already_enabled = state
        .mdns
        .lock()
        .map_err(|_| IpcError::internal_lock("toggle_mdns_check"))?
        .is_enabled();
    if already_enabled {
        return Ok(true);
    }

    let port = state.listen().map_err(listen_error)?.port;
    let discovery = MdnsDiscovery::new_enabled(&instance_name, port)?;
    let is_active = discovery.is_enabled();
    let mut mdns = state
        .mdns
        .lock()
        .map_err(|_| IpcError::internal_lock("toggle_mdns_on"))?;
    *mdns = discovery;
    Ok(is_active)
}

/// Lists mDNS-discovered `DiscoveredPeer` candidates (`FR-017`).
pub fn list_discovered_peers_impl(state: &AppState) -> Result<Vec<DiscoveredPeer>, IpcError> {
    let mdns = state
        .mdns
        .lock()
        .map_err(|_| IpcError::internal_lock("list_discovered_peers"))?;
    Ok(mdns.snapshot_peers())
}

/// Queries remote peer's shared document catalog without holding `service` lock (`FR-018`).
pub async fn fetch_peer_catalog_impl(
    state: &AppState,
    peer: PeerAddress,
) -> Result<Vec<SharedDocSummary>, IpcError> {
    use weft_core::SyncTransport as _;
    let catalog = state.sync_client.list_shared_docs(&peer).await?;
    Ok(catalog)
}

/// Runs lock-free-over-I/O on-demand `sync::State` session (`FR-013`, `FR-016`, `FR-019`, `FR-020`).
pub async fn sync_with_peer_impl(
    state: &AppState,
    peer: PeerAddress,
    doc_id: DocumentId,
) -> Result<SyncSessionOutcome, IpcError> {
    let peer_key = format_endpoint(&peer);
    let outcome = WeftService::sync_with_peer(
        &Arc::clone(&state.service),
        &state.sync_client,
        &peer,
        &peer_key,
        doc_id,
    )
    .await?;
    Ok(outcome)
}

/// Writes `.weft` archive atomically to user-selected path (`FR-031`).
pub fn export_weft_archive_impl(
    state: &AppState,
    doc_id: DocumentId,
    path: String,
    include_last_seen: bool,
) -> Result<(), IpcError> {
    if path.trim().is_empty() {
        return Err(WeftError::InvalidOperation("export path cannot be blank".into()).into());
    }

    let archive_bytes = {
        let mut svc = state.service();
        svc.export_weft(doc_id, include_last_seen)?
    };
    state.saver.save(doc_id);

    atomic_write_export(Path::new(&path), &archive_bytes)
        .map_err(|_| IpcError::persistence("export_weft_archive"))
}

/// Imports `.weft` archive into isolated workspace entry and sets `active_doc_id` (`FR-031`).
pub fn import_weft_archive_impl(state: &AppState, path: String) -> Result<DocumentId, IpcError> {
    if path.trim().is_empty() {
        return Err(WeftError::InvalidOperation("import path cannot be blank".into()).into());
    }
    let archive_bytes = read_archive(Path::new(&path))?;
    Ok(import_archive(state, &archive_bytes)?)
}

fn read_archive(path: &Path) -> Result<Vec<u8>, IpcError> {
    let failed = |_| IpcError {
        message: "The file could not be read.".into(),
        ..IpcError::persistence("import_weft_archive")
    };
    if fs::metadata(path).map_err(failed)?.len() > MAX_IMPORT_BYTES {
        return Err(WeftError::ArchiveDecodeError("too large".into()).into());
    }
    fs::read(path).map_err(failed)
}

fn import_archive(state: &AppState, archive_bytes: &[u8]) -> Result<DocumentId, WeftError> {
    state.saver.save_all();
    let doc_id = state.service().import_weft(archive_bytes)?;
    *state
        .active_doc_id
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(doc_id);
    Ok(doc_id)
}

/// A document that was opened from a `.weft` file.
#[derive(Debug, Serialize)]
pub struct OpenedDocument {
    pub doc_id: DocumentId,
    /// It was here before. This is that copy, and nothing in the file went into it.
    pub already_here: bool,
}

/// What became of the files someone opened with Weft.
#[derive(Debug, Default, Serialize)]
pub struct OpenedFiles {
    pub opened: Vec<OpenedDocument>,
    pub failed: Vec<UnopenedFile>,
}

#[derive(Debug, Serialize)]
pub struct UnopenedFile {
    pub name: String,
    pub message: String,
}

/// Imports a `.weft` file, or opens the copy that is here already (`FR-031`).
pub fn open_weft_file_impl(state: &AppState, path: &Path) -> Result<OpenedDocument, IpcError> {
    match import_archive(state, &read_archive(path)?) {
        Ok(doc_id) => Ok(OpenedDocument {
            doc_id,
            already_here: false,
        }),
        Err(WeftError::DocumentAlreadyExists(doc_id)) => {
            open_document_impl(state, doc_id)?;
            Ok(OpenedDocument {
                doc_id,
                already_here: true,
            })
        }
        Err(err) => Err(err.into()),
    }
}

/// Opens the files that are waiting (see [`crate::opened`]). Without a profile nothing can be
/// imported, so until someone gave their name the files keep waiting.
pub fn open_waiting_files_impl(
    state: &AppState,
    waiting: &WaitingFiles,
) -> Result<OpenedFiles, IpcError> {
    let mut files = OpenedFiles::default();
    if state.service().get_local_profile()?.is_none() {
        return Ok(files);
    }
    for path in waiting.take() {
        let name = path.file_name().unwrap_or(path.as_os_str());
        let name = name.to_string_lossy().into_owned();
        match open_weft_file_impl(state, &path) {
            Ok(document) => files.opened.push(document),
            Err(err) => files.failed.push(UnopenedFile {
                name,
                message: err.message,
            }),
        }
    }
    Ok(files)
}

/// Toggles `Review` vs. `SilentMerge` study mode (`FR-031`, `NFR-012`).
pub fn set_study_mode_impl(state: &AppState, mode: StudyMode) -> Result<StudyMode, IpcError> {
    let mut guard = state
        .study_mode
        .lock()
        .map_err(|_| IpcError::internal_lock("set_study_mode"))?;
    *guard = mode;
    Ok(mode)
}

/// The projected tree of a document without a review digest: the cheap refresh after live
/// changes, while the digest is refreshed separately and less often (`NFR-015`).
pub fn get_projected_tree_impl(
    state: &AppState,
    doc_id: DocumentId,
) -> Result<ProjectedTree, IpcError> {
    Ok(current_tree(&mut state.service(), doc_id)?)
}

/// What an editor pane shows of a document, whichever document was opened last (`FR-047`). Reading
/// it opens nothing and commits nothing.
pub fn get_document_view_impl(
    state: &AppState,
    doc_id: DocumentId,
) -> Result<DocumentView, IpcError> {
    let study_mode = *state
        .study_mode
        .lock()
        .map_err(|_| IpcError::internal_lock("get_document_view_study_mode"))?;
    let mut svc = state.service();
    let review = study_mode == StudyMode::Review && svc.get_local_profile()?.is_some();
    document_view(&mut svc, doc_id, review)
}

/// How a document went live, and its invite code.
#[derive(Debug, Clone, Serialize)]
pub struct LiveSession {
    pub doc_id: DocumentId,
    /// `None` when `start` is `expired`: nothing went live.
    pub invite: Option<String>,
    pub start: LiveStart,
    /// Who gave this installation the code, if it was given one.
    pub invited_by: Option<String>,
    /// People met in this session before, who are being reconnected.
    pub people: usize,
}

/// Everything live, for the title bar and sidebar.
#[derive(Debug, Clone, Serialize)]
pub struct LiveOverview {
    /// This installation's live id; `None` until something has been put live or joined.
    pub endpoint_id: Option<String>,
    pub rooms: Vec<RoomStatus>,
}

/// What an invite code says, shown before joining.
#[derive(Debug, Clone, Serialize)]
pub struct InvitePreview {
    pub doc_id: DocumentId,
    pub title: String,
    pub inviter_name: String,
    /// The document is already stored here (joining continues it).
    pub already_here: bool,
}

/// Puts a document live (`FR-037`, `FR-038`). One that was live before continues that session,
/// with the same code and people; `fresh` starts a new one instead.
pub async fn live_go_impl(
    state: &AppState,
    doc_id: DocumentId,
    fresh: bool,
) -> Result<LiveSession, IpcError> {
    state.saver.save(doc_id);
    let title = {
        let svc = state.service();
        if svc.get_local_profile()?.is_none() {
            return Err(WeftError::MissingLocalProfile.into());
        }
        svc.document_title(doc_id)?
    };
    let node = state.live.ensure_node().await.map_err(live_error)?;
    let live = node
        .go_live(doc_id, title, fresh)
        .await
        .map_err(live_error)?;
    state.live.save_records();
    Ok(LiveSession {
        doc_id,
        invite: live.invite,
        start: live.start,
        invited_by: live.invited_by,
        people: live.people,
    })
}

/// Joins a live document from an invite code and opens it (`FR-038`).
pub async fn live_join_impl(state: &AppState, code: String) -> Result<DocumentId, IpcError> {
    state.saver.save_all();
    {
        let svc = state.service();
        if svc.get_local_profile()?.is_none() {
            return Err(WeftError::MissingLocalProfile.into());
        }
    }
    let node = state.live.ensure_node().await.map_err(live_error)?;
    let doc_id = node.join(&code).await.map_err(live_error)?;
    state.live.save_records();
    *state
        .active_doc_id
        .lock()
        .map_err(|_| IpcError::internal_lock("live_join_active_doc"))? = Some(doc_id);
    Ok(doc_id)
}

/// Takes a document off live; it stays here, can still be synced on demand, and continues the
/// same session when it goes live again.
pub fn live_stop_impl(state: &AppState, doc_id: DocumentId) -> Result<(), IpcError> {
    state.saver.save(doc_id);
    state.live.stop(doc_id);
    Ok(())
}

/// The invite code of a live document.
pub fn live_invite_impl(state: &AppState, doc_id: DocumentId) -> Result<Option<String>, IpcError> {
    Ok(state.live.node().and_then(|n| n.invite(doc_id)))
}

/// Replaces a live document's invite: earlier codes stop working and current collaborators
/// are disconnected until they get the new one (`FR-038`).
pub fn live_reset_invite_impl(state: &AppState, doc_id: DocumentId) -> Result<String, IpcError> {
    let invite = state
        .live
        .node()
        .and_then(|n| n.reset_invite(doc_id))
        .ok_or(WeftError::InvalidOperation("document is not live".into()))?;
    state.live.save_records();
    Ok(invite)
}

/// Reads an invite code without connecting to anyone.
pub fn preview_invite_impl(state: &AppState, code: String) -> Result<InvitePreview, IpcError> {
    let invite = Invite::decode(&code).map_err(live_error)?;
    let already_here = {
        let mut svc = state.service();
        svc.list_documents()?
            .iter()
            .any(|d| d.doc_id == invite.doc_id)
    };
    Ok(InvitePreview {
        doc_id: invite.doc_id,
        title: invite.title,
        inviter_name: invite.inviter_name,
        already_here,
    })
}

/// Live state of every live document.
pub fn live_overview_impl(state: &AppState) -> LiveOverview {
    match state.live.node() {
        Some(node) => LiveOverview {
            endpoint_id: Some(node.endpoint_id()),
            rooms: node.statuses(),
        },
        None => LiveOverview {
            endpoint_id: None,
            rooms: Vec::new(),
        },
    }
}

/// Collaborators' carets and selections in a live document (`FR-040`).
pub fn live_presence_impl(state: &AppState, doc_id: DocumentId) -> Vec<PeerPresence> {
    state
        .live
        .node()
        .map(|n| n.presence(doc_id))
        .unwrap_or_default()
}

/// Shares where this user is in a live document (`FR-040`); a no-op otherwise.
pub fn live_update_presence_impl(state: &AppState, doc_id: DocumentId, update: PresenceUpdate) {
    if let Some(node) = state.live.node() {
        node.update_presence(doc_id, update);
    }
}

fn atomic_write_export(final_path: &Path, payload: &[u8]) -> io::Result<()> {
    let parent = final_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing parent directory"))?;
    fs::create_dir_all(parent)?;

    let file_name = final_path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid filename"))?;
    let pid = std::process::id();

    let mut create_attempts = 0u32;
    let (mut tmp_file, tmp_path) = loop {
        let counter = EXPORT_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!("{file_name}.tmp.{pid}.{counter}"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => break (file, candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && create_attempts < 16 => {
                create_attempts += 1;
            }
            Err(e) => return Err(e),
        }
    };

    if let Err(e) = tmp_file
        .write_all(payload)
        .and_then(|()| tmp_file.sync_all())
    {
        drop(tmp_file);
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }

    drop(tmp_file);

    let backoffs_ms = [5u64, 10, 15, 20, 20];
    let mut attempt = 0usize;
    loop {
        match fs::rename(&tmp_path, final_path) {
            Ok(()) => break,
            Err(e)
                if cfg!(windows)
                    && e.kind() == io::ErrorKind::PermissionDenied
                    && attempt < backoffs_ms.len() =>
            {
                std::thread::sleep(Duration::from_millis(backoffs_ms[attempt]));
                attempt += 1;
            }
            Err(e) => {
                let _ = fs::remove_file(&tmp_path);
                return Err(e);
            }
        }
    }

    #[cfg(unix)]
    {
        let dir = fs::File::open(parent)?;
        dir.sync_all()?;
    }

    Ok(())
}

#[tauri::command]
pub fn get_workspace_snapshot(state: State<'_, AppState>) -> Result<WorkspaceSnapshot, IpcError> {
    get_workspace_snapshot_impl(&state)
}

#[tauri::command]
pub fn list_documents(state: State<'_, AppState>) -> Result<Vec<DocumentSummary>, IpcError> {
    list_documents_impl(&state)
}

#[tauri::command]
pub fn count_unreadable_documents(state: State<'_, AppState>) -> usize {
    count_unreadable_documents_impl(&state)
}

#[tauri::command]
pub fn create_document(title: String, state: State<'_, AppState>) -> Result<DocumentId, IpcError> {
    create_document_impl(&state, title)
}

#[tauri::command]
pub fn rename_document(
    doc_id: DocumentId,
    title: String,
    state: State<'_, AppState>,
) -> Result<String, IpcError> {
    rename_document_impl(&state, doc_id, title)
}

#[tauri::command]
pub fn delete_document(doc_id: DocumentId, state: State<'_, AppState>) -> Result<(), IpcError> {
    delete_document_impl(&state, doc_id)
}

#[tauri::command]
pub fn open_document(
    doc_id: DocumentId,
    state: State<'_, AppState>,
) -> Result<ProjectedTree, IpcError> {
    open_document_impl(&state, doc_id)
}

#[tauri::command]
pub fn add_node(
    doc_id: DocumentId,
    parent_id: Option<NodeId>,
    title: String,
    body: String,
    after_sibling: Option<NodeId>,
    state: State<'_, AppState>,
) -> Result<NodeId, IpcError> {
    add_node_impl(&state, doc_id, parent_id, title, body, after_sibling)
}

#[tauri::command]
pub fn edit_node_body(
    doc_id: DocumentId,
    node_id: NodeId,
    body: String,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    edit_node_body_impl(&state, doc_id, node_id, body)
}

#[tauri::command]
pub fn edit_node_body_blocks(
    doc_id: DocumentId,
    node_id: NodeId,
    blocks: Vec<BodyBlock>,
    base: Option<Vec<BodyBlock>>,
    state: State<'_, AppState>,
) -> Result<Option<Vec<BodyBlock>>, IpcError> {
    edit_node_body_blocks_impl(&state, doc_id, node_id, blocks, base)
}

#[tauri::command]
pub fn rename_node(
    doc_id: DocumentId,
    node_id: NodeId,
    title: String,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    rename_node_impl(&state, doc_id, node_id, title)
}

#[tauri::command]
pub fn settle_clash(
    doc_id: DocumentId,
    node_id: NodeId,
    clash_id: String,
    choice: ClashChoice,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    settle_clash_impl(&state, doc_id, node_id, clash_id, choice)
}

#[tauri::command]
pub fn delete_node_subtree(
    doc_id: DocumentId,
    node_id: NodeId,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    delete_node_subtree_impl(&state, doc_id, node_id)
}

#[tauri::command]
pub fn move_node(
    doc_id: DocumentId,
    node_id: NodeId,
    new_parent: Option<NodeId>,
    after_sibling: Option<NodeId>,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    move_node_impl(&state, doc_id, node_id, new_parent, after_sibling)
}

#[tauri::command]
pub fn reorder_node(
    doc_id: DocumentId,
    node_id: NodeId,
    prev_sibling: Option<NodeId>,
    next_sibling: Option<NodeId>,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    reorder_node_impl(&state, doc_id, node_id, prev_sibling, next_sibling)
}

#[tauri::command]
pub fn set_local_profile(
    display_name: String,
    state: State<'_, AppState>,
) -> Result<LocalProfile, IpcError> {
    set_local_profile_impl(&state, display_name)
}

#[tauri::command]
pub fn add_rationale_checkpoint(
    doc_id: DocumentId,
    start_heads: Option<Vec<String>>,
    end_heads: Option<Vec<String>>,
    note: String,
    state: State<'_, AppState>,
) -> Result<CheckpointId, IpcError> {
    add_rationale_checkpoint_impl(&state, doc_id, start_heads, end_heads, note)
}

#[tauri::command]
pub fn compute_digest(
    doc_id: DocumentId,
    target_heads: Option<Vec<String>>,
    state: State<'_, AppState>,
) -> Result<DiffDigest, IpcError> {
    compute_digest_impl(&state, doc_id, target_heads)
}

#[tauri::command]
pub fn mark_reviewed(
    doc_id: DocumentId,
    target_heads: Vec<String>,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    mark_reviewed_impl(&state, doc_id, target_heads)
}

#[tauri::command]
pub fn set_doc_shared(
    doc_id: DocumentId,
    shared: bool,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    set_doc_shared_impl(&state, doc_id, shared)
}

#[tauri::command]
pub fn toggle_mdns(enabled: bool, state: State<'_, AppState>) -> Result<bool, IpcError> {
    toggle_mdns_impl(&state, enabled)
}

#[tauri::command]
pub fn list_discovered_peers(state: State<'_, AppState>) -> Result<Vec<DiscoveredPeer>, IpcError> {
    list_discovered_peers_impl(&state)
}

#[tauri::command]
pub async fn fetch_peer_catalog(
    peer: PeerAddress,
    state: State<'_, AppState>,
) -> Result<Vec<SharedDocSummary>, IpcError> {
    fetch_peer_catalog_impl(&state, peer).await
}

#[tauri::command]
pub async fn sync_with_peer(
    peer: PeerAddress,
    doc_id: DocumentId,
    state: State<'_, AppState>,
) -> Result<SyncSessionOutcome, IpcError> {
    sync_with_peer_impl(&state, peer, doc_id).await
}

#[tauri::command]
pub fn export_weft_archive(
    doc_id: DocumentId,
    path: String,
    include_last_seen: bool,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    export_weft_archive_impl(&state, doc_id, path, include_last_seen)
}

#[tauri::command]
pub fn import_weft_archive(
    path: String,
    state: State<'_, AppState>,
) -> Result<OpenedDocument, IpcError> {
    open_weft_file_impl(&state, Path::new(&path))
}

#[tauri::command]
pub fn open_waiting_files(
    state: State<'_, AppState>,
    waiting: State<'_, WaitingFiles>,
) -> Result<OpenedFiles, IpcError> {
    open_waiting_files_impl(&state, &waiting)
}

#[tauri::command]
pub fn set_study_mode(mode: StudyMode, state: State<'_, AppState>) -> Result<StudyMode, IpcError> {
    set_study_mode_impl(&state, mode)
}

#[tauri::command]
pub fn get_projected_tree(
    doc_id: DocumentId,
    state: State<'_, AppState>,
) -> Result<ProjectedTree, IpcError> {
    get_projected_tree_impl(&state, doc_id)
}

#[tauri::command]
pub fn get_document_view(
    doc_id: DocumentId,
    state: State<'_, AppState>,
) -> Result<DocumentView, IpcError> {
    get_document_view_impl(&state, doc_id)
}

#[tauri::command]
pub async fn live_go(
    doc_id: DocumentId,
    fresh: bool,
    state: State<'_, AppState>,
) -> Result<LiveSession, IpcError> {
    live_go_impl(&state, doc_id, fresh).await
}

#[tauri::command]
pub async fn live_join(code: String, state: State<'_, AppState>) -> Result<DocumentId, IpcError> {
    live_join_impl(&state, code).await
}

#[tauri::command]
pub fn live_stop(doc_id: DocumentId, state: State<'_, AppState>) -> Result<(), IpcError> {
    live_stop_impl(&state, doc_id)
}

#[tauri::command]
pub fn live_invite(
    doc_id: DocumentId,
    state: State<'_, AppState>,
) -> Result<Option<String>, IpcError> {
    live_invite_impl(&state, doc_id)
}

#[tauri::command]
pub fn live_reset_invite(
    doc_id: DocumentId,
    state: State<'_, AppState>,
) -> Result<String, IpcError> {
    live_reset_invite_impl(&state, doc_id)
}

#[tauri::command]
pub fn preview_invite(code: String, state: State<'_, AppState>) -> Result<InvitePreview, IpcError> {
    preview_invite_impl(&state, code)
}

#[tauri::command]
pub fn live_overview(state: State<'_, AppState>) -> LiveOverview {
    live_overview_impl(&state)
}

#[tauri::command]
pub fn live_presence(doc_id: DocumentId, state: State<'_, AppState>) -> Vec<PeerPresence> {
    live_presence_impl(&state, doc_id)
}

#[tauri::command]
pub fn live_update_presence(
    doc_id: DocumentId,
    update: PresenceUpdate,
    state: State<'_, AppState>,
) {
    live_update_presence_impl(&state, doc_id, update);
}
