use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tauri::State;
use weft_core::{
    BodyBlock, CheckpointId, DiffDigest, DocumentId, DocumentSummary, LocalProfile, NodeId,
    PeerAddress, ProjectedTree, SharedDocSummary, SyncSessionOutcome, WeftError, WeftService,
};
use weft_sync::{format_endpoint, DiscoveredPeer, MdnsDiscovery};

use crate::error::{parse_heads_hex, IpcError};
use crate::state::{AppState, StudyMode, WorkspaceSnapshot};

static EXPORT_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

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

    let mut svc = state
        .service
        .lock()
        .map_err(|_| IpcError::internal_lock("get_workspace_snapshot_service"))?;
    let local_profile = svc.get_local_profile()?;

    let (projected_tree, review_digest, checkpoint_baseline_heads) = match active_doc_id {
        Some(doc_id) => {
            // `project_tree(&self, ...)` reads live state without closing debounced transactions (`FR-011`).
            let tree = svc.project_tree(doc_id, None)?;
            let baseline = svc.checkpoint_baseline_heads(doc_id);
            let digest = if study_mode == StudyMode::Review
                && local_profile.is_some()
                && !tree.heads.is_empty()
            {
                let committed_heads = parse_heads_hex(&tree.heads)?;
                Some(svc.compute_digest(doc_id, Some(&committed_heads))?)
            } else {
                None
            };
            (Some(tree), digest, baseline)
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
        local_listen_addr: state.local_listen_addr.clone(),
        mdns_enabled,
    })
}

/// Lists isolated workspace documents (`DocumentSummary`) with `ReviewState`.
pub fn list_documents_impl(state: &AppState) -> Result<Vec<DocumentSummary>, IpcError> {
    let mut svc = state
        .service
        .lock()
        .map_err(|_| IpcError::internal_lock("list_documents"))?;
    Ok(svc.list_documents()?)
}

/// Creates a new hierarchical document, flushes any prior debounced doc, and sets `active_doc_id`.
pub fn create_document_impl(state: &AppState, title: String) -> Result<DocumentId, IpcError> {
    state.flush_all_pending();
    let doc_id = {
        let mut svc = state
            .service
            .lock()
            .map_err(|_| IpcError::internal_lock("create_document_service"))?;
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
    state.flush_if_pending(doc_id)?;
    let mut svc = state
        .service
        .lock()
        .map_err(|_| IpcError::internal_lock("rename_document"))?;
    Ok(svc.rename_document(doc_id, &title)?)
}

/// Removes a document from this computer only (`FR-034`, `ADR-0009`): cancels its debounce
/// timer, unshares it, deletes every stored file, and clears `active_doc_id` if it was open.
/// Peers keep their copies.
pub fn delete_document_impl(state: &AppState, doc_id: DocumentId) -> Result<(), IpcError> {
    state.cancel_debounce(doc_id);
    {
        let mut svc = state
            .service
            .lock()
            .map_err(|_| IpcError::internal_lock("delete_document_service"))?;
        svc.delete_document(doc_id)?;
    }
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
    state.flush_all_pending();
    let tree = {
        let mut svc = state
            .service
            .lock()
            .map_err(|_| IpcError::internal_lock("open_document_service"))?;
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
    state.cancel_debounce(doc_id);
    let mut svc = state
        .service
        .lock()
        .map_err(|_| IpcError::internal_lock("add_node"))?;
    let node_id = svc.add_node(doc_id, parent_id, title, body, after_sibling)?;
    svc.flush_document(doc_id)?;
    Ok(node_id)
}

/// Updates Automerge `Text` `body` and schedules ~600ms debounced auto-commit (`FR-006`, `FR-011`).
pub fn edit_node_body_impl(
    state: &AppState,
    doc_id: DocumentId,
    node_id: NodeId,
    body: String,
) -> Result<(), IpcError> {
    {
        let mut svc = state
            .service
            .lock()
            .map_err(|_| IpcError::internal_lock("edit_node_body"))?;
        svc.edit_node_body(doc_id, node_id, &body)?;
    }
    state.schedule_debounced_flush(doc_id);
    Ok(())
}

/// Writes a node's body as blocks with formatting and schedules the same ~600ms debounced
/// auto-commit as `edit_node_body_impl` (Stage 6e, `FR-035`, `ADR-0010` §3). Invalid blocks
/// are refused by `weft-core` before anything is written.
pub fn edit_node_body_blocks_impl(
    state: &AppState,
    doc_id: DocumentId,
    node_id: NodeId,
    blocks: Vec<BodyBlock>,
) -> Result<(), IpcError> {
    {
        let mut svc = state
            .service
            .lock()
            .map_err(|_| IpcError::internal_lock("edit_node_body_blocks"))?;
        svc.edit_node_body_blocks(doc_id, node_id, &blocks)?;
    }
    state.schedule_debounced_flush(doc_id);
    Ok(())
}

/// Updates node `title` (`FR-007`) and commits cleanly.
pub fn rename_node_impl(
    state: &AppState,
    doc_id: DocumentId,
    node_id: NodeId,
    title: String,
) -> Result<(), IpcError> {
    state.cancel_debounce(doc_id);
    let mut svc = state
        .service
        .lock()
        .map_err(|_| IpcError::internal_lock("rename_node"))?;
    svc.rename_node(doc_id, node_id, title)?;
    svc.flush_document(doc_id)?;
    Ok(())
}

/// Sets `deleted = true` tombstone on a node and its subtree (`FR-008`) and commits cleanly.
pub fn delete_node_subtree_impl(
    state: &AppState,
    doc_id: DocumentId,
    node_id: NodeId,
) -> Result<(), IpcError> {
    state.cancel_debounce(doc_id);
    let mut svc = state
        .service
        .lock()
        .map_err(|_| IpcError::internal_lock("delete_node_subtree"))?;
    svc.delete_node_subtree(doc_id, node_id)?;
    svc.flush_document(doc_id)?;
    Ok(())
}

/// Reparents node under `new_parent` or root (`FR-009`) and commits cleanly.
pub fn move_node_impl(
    state: &AppState,
    doc_id: DocumentId,
    node_id: NodeId,
    new_parent: Option<NodeId>,
    after_sibling: Option<NodeId>,
) -> Result<(), IpcError> {
    state.cancel_debounce(doc_id);
    let mut svc = state
        .service
        .lock()
        .map_err(|_| IpcError::internal_lock("move_node"))?;
    svc.move_node(doc_id, node_id, new_parent, after_sibling)?;
    svc.flush_document(doc_id)?;
    Ok(())
}

/// Updates sibling fractional `order_key` (`FR-010`) and commits cleanly.
pub fn reorder_node_impl(
    state: &AppState,
    doc_id: DocumentId,
    node_id: NodeId,
    prev_sibling: Option<NodeId>,
    next_sibling: Option<NodeId>,
) -> Result<(), IpcError> {
    state.cancel_debounce(doc_id);
    let mut svc = state
        .service
        .lock()
        .map_err(|_| IpcError::internal_lock("reorder_node"))?;
    svc.reorder_node(doc_id, node_id, prev_sibling, next_sibling)?;
    svc.flush_document(doc_id)?;
    Ok(())
}

/// Configures local `display_name` + `ActorId` (`FR-015`).
pub fn set_local_profile_impl(
    state: &AppState,
    display_name: String,
) -> Result<LocalProfile, IpcError> {
    let mut svc = state
        .service
        .lock()
        .map_err(|_| IpcError::internal_lock("set_local_profile"))?;
    Ok(svc.set_local_profile(display_name)?)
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

    let cp_id = {
        let mut svc = state
            .service
            .lock()
            .map_err(|_| IpcError::internal_lock("add_rationale_checkpoint"))?;
        svc.add_rationale_checkpoint(doc_id, parsed_start.as_deref(), parsed_end.as_deref(), note)?
    };
    state.cancel_debounce(doc_id);
    Ok(cp_id)
}

/// Computes snapshot-locked `DiffDigest` relative to `last_seen_heads` (`FR-027`..`FR-029`).
pub fn compute_digest_impl(
    state: &AppState,
    doc_id: DocumentId,
    target_heads: Option<Vec<String>>,
) -> Result<DiffDigest, IpcError> {
    let parsed_target = target_heads.as_deref().map(parse_heads_hex).transpose()?;
    let digest = {
        let mut svc = state
            .service
            .lock()
            .map_err(|_| IpcError::internal_lock("compute_digest"))?;
        svc.compute_digest(doc_id, parsed_target.as_deref())?
    };
    if parsed_target.is_none() {
        state.cancel_debounce(doc_id);
    }
    Ok(digest)
}

/// Advances local `last_seen_heads` strictly to `target_heads` (`FR-030`).
pub fn mark_reviewed_impl(
    state: &AppState,
    doc_id: DocumentId,
    target_heads: Vec<String>,
) -> Result<(), IpcError> {
    let parsed_target = parse_heads_hex(&target_heads)?;
    let mut svc = state
        .service
        .lock()
        .map_err(|_| IpcError::internal_lock("mark_reviewed"))?;
    svc.mark_reviewed(doc_id, &parsed_target)?;
    Ok(())
}

/// Marks/unmarks document in LAN session catalog (`FR-018`).
pub fn set_doc_shared_impl(
    state: &AppState,
    doc_id: DocumentId,
    shared: bool,
) -> Result<(), IpcError> {
    {
        let mut svc = state
            .service
            .lock()
            .map_err(|_| IpcError::internal_lock("set_doc_shared"))?;
        svc.set_doc_shared(doc_id, shared)?;
    }
    if shared {
        state.flush_if_pending(doc_id)?;
    }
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
        let svc = state
            .service
            .lock()
            .map_err(|_| IpcError::internal_lock("toggle_mdns_profile"))?;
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

    let discovery = MdnsDiscovery::new_enabled(&instance_name, state.listen_port())?;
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
    state.cancel_debounce(doc_id);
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

    state.cancel_debounce(doc_id);
    let archive_bytes = {
        let mut svc = state
            .service
            .lock()
            .map_err(|_| IpcError::internal_lock("export_weft_archive"))?;
        svc.export_weft(doc_id, include_last_seen)?
    };

    atomic_write_export(Path::new(&path), &archive_bytes)
        .map_err(|_| IpcError::persistence("export_weft_archive"))
}

/// Imports `.weft` archive into isolated workspace entry and sets `active_doc_id` (`FR-031`).
pub fn import_weft_archive_impl(state: &AppState, path: String) -> Result<DocumentId, IpcError> {
    if path.trim().is_empty() {
        return Err(WeftError::InvalidOperation("import path cannot be blank".into()).into());
    }

    let archive_bytes =
        fs::read(&path).map_err(|_| IpcError::persistence("import_weft_archive"))?;

    state.flush_all_pending();
    let doc_id = {
        let mut svc = state
            .service
            .lock()
            .map_err(|_| IpcError::internal_lock("import_weft_archive_service"))?;
        svc.import_weft(&archive_bytes)?
    };
    *state
        .active_doc_id
        .lock()
        .map_err(|_| IpcError::internal_lock("import_weft_archive_active_doc"))? = Some(doc_id);
    Ok(doc_id)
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
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    edit_node_body_blocks_impl(&state, doc_id, node_id, blocks)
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
) -> Result<DocumentId, IpcError> {
    import_weft_archive_impl(&state, path)
}

#[tauri::command]
pub fn set_study_mode(mode: StudyMode, state: State<'_, AppState>) -> Result<StudyMode, IpcError> {
    set_study_mode_impl(&state, mode)
}
