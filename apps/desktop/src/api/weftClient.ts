import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  BodyBlock,
  CheckpointId,
  ClashChoice,
  DiffDigest,
  DiscoveredPeer,
  DocumentId,
  DocumentSummary,
  DocumentView,
  InvitePreview,
  IpcError,
  LiveEvent,
  LiveOverview,
  LiveSession,
  LocalProfile,
  PeerPresence,
  PresenceUpdate,
  NodeId,
  OpenedDocument,
  OpenedFiles,
  PeerAddress,
  ProjectedTree,
  SharedDocSummary,
  StudyMode,
  UpdateProgress,
  UpdateWay,
  SyncSessionOutcome,
  WorkspaceSnapshot,
} from "../types/ipc";
import { previewMock } from "./previewMock";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function getErrorMessage(err: unknown, fallback: string): string {
  if (typeof err === "object" && err !== null && "message" in err) {
    const msg = String((err as { message: unknown }).message).trim();
    if (msg) return msg;
  }
  if (err instanceof Error && err.message.trim()) {
    return err.message.trim();
  }
  if (typeof err === "string" && err.trim()) {
    return err.trim();
  }
  return fallback;
}

export function normalizeIpcError(err: unknown): IpcError {
  if (typeof err === "object" && err !== null && "code" in err && "message" in err) {
    const candidate = err as Partial<IpcError>;
    return {
      code: String(candidate.code ?? "UnknownError"),
      message: String(candidate.message ?? "An unexpected workspace error occurred."),
      recoverable: Boolean(candidate.recoverable ?? true),
    };
  }
  if (err instanceof Error) {
    return {
      code: "IpcInvocationError",
      message: err.message || "An unexpected workspace error occurred.",
      recoverable: true,
    };
  }
  return {
    code: "IpcInvocationError",
    message: typeof err === "string" && err.trim() ? err : "An unexpected workspace error occurred.",
    recoverable: true,
  };
}

async function callCommand<T>(
  command: string,
  args: Record<string, unknown> | undefined,
  fallback: () => Promise<T>
): Promise<T> {
  if (!isTauriRuntime()) {
    return fallback();
  }
  try {
    return await invoke<T>(command, args);
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

export const weftClient = {
  getWorkspaceSnapshot(): Promise<WorkspaceSnapshot> {
    return callCommand("get_workspace_snapshot", undefined, () =>
      previewMock.getWorkspaceSnapshot()
    );
  },

  listDocuments(): Promise<DocumentSummary[]> {
    return callCommand("list_documents", undefined, () =>
      previewMock.listDocuments()
    );
  },

  createDocument(title: string): Promise<DocumentId> {
    return callCommand("create_document", { title }, () =>
      previewMock.createDocument(title)
    );
  },

  /** Renames a document; resolves with the stored (trimmed) title (`FR-033`). */
  renameDocument(docId: DocumentId, title: string): Promise<string> {
    return callCommand("rename_document", { docId, title }, () =>
      previewMock.renameDocument(docId, title)
    );
  },

  /** Removes a document from this computer only; peers keep their copies (`FR-034`). */
  deleteDocument(docId: DocumentId): Promise<void> {
    return callCommand("delete_document", { docId }, () =>
      previewMock.deleteDocument(docId)
    );
  },

  openDocument(docId: DocumentId): Promise<ProjectedTree> {
    return callCommand("open_document", { docId }, () =>
      previewMock.openDocument(docId)
    );
  },

  addNode(params: {
    docId: DocumentId;
    parentId: NodeId | null;
    title: string;
    body: string;
    afterSibling: NodeId | null;
  }): Promise<NodeId> {
    return callCommand(
      "add_node",
      {
        docId: params.docId,
        parentId: params.parentId,
        title: params.title,
        body: params.body,
        afterSibling: params.afterSibling,
      },
      () => previewMock.addNode(params)
    );
  },

  editNodeBody(docId: DocumentId, nodeId: NodeId, body: string): Promise<void> {
    return callCommand("edit_node_body", { docId, nodeId, body }, () =>
      previewMock.editNodeBody(docId, nodeId, body)
    );
  },

  /**
   * Writes a section body as blocks (Stage 6e, `FR-035`); plain stays plain until formatted.
   * `base` is the body the editor's content came from: what collaborators changed since is
   * merged in rather than overwritten (Stage 6f, `FR-044`), and the merged body comes back
   * when it differs from `blocks`.
   */
  editNodeBodyBlocks(
    docId: DocumentId,
    nodeId: NodeId,
    blocks: BodyBlock[],
    base: BodyBlock[] | null = null
  ): Promise<BodyBlock[] | null> {
    return callCommand<BodyBlock[] | null>(
      "edit_node_body_blocks",
      { docId, nodeId, blocks, base },
      () => previewMock.editNodeBodyBlocks(docId, nodeId, blocks, base)
    ).then((merged) => merged ?? null);
  },

  /** The open document's outline without a review digest: the cheap refresh after live edits. */
  getProjectedTree(docId: DocumentId): Promise<ProjectedTree> {
    return callCommand("get_projected_tree", { docId }, () => previewMock.getProjectedTree(docId));
  },

  /** What a pane shows of a document, whichever document was opened last (split view). */
  getDocumentView(docId: DocumentId): Promise<DocumentView> {
    return callCommand("get_document_view", { docId }, () => previewMock.getDocumentView(docId));
  },

  renameNode(docId: DocumentId, nodeId: NodeId, title: string): Promise<void> {
    return callCommand("rename_node", { docId, nodeId, title }, () =>
      previewMock.renameNode(docId, nodeId, title)
    );
  },

  settleClash(
    docId: DocumentId,
    nodeId: NodeId,
    clashId: string,
    choice: ClashChoice
  ): Promise<void> {
    return callCommand("settle_clash", { docId, nodeId, clashId, choice }, () =>
      previewMock.settleClash(docId, nodeId, clashId, choice)
    );
  },

  deleteNodeSubtree(docId: DocumentId, nodeId: NodeId): Promise<void> {
    return callCommand("delete_node_subtree", { docId, nodeId }, () =>
      previewMock.deleteNodeSubtree(docId, nodeId)
    );
  },

  moveNode(params: {
    docId: DocumentId;
    nodeId: NodeId;
    newParent: NodeId | null;
    afterSibling: NodeId | null;
  }): Promise<void> {
    return callCommand(
      "move_node",
      {
        docId: params.docId,
        nodeId: params.nodeId,
        newParent: params.newParent,
        afterSibling: params.afterSibling,
      },
      () => previewMock.moveNode(params)
    );
  },

  reorderNode(params: {
    docId: DocumentId;
    nodeId: NodeId;
    prevSibling: NodeId | null;
    nextSibling: NodeId | null;
  }): Promise<void> {
    return callCommand(
      "reorder_node",
      {
        docId: params.docId,
        nodeId: params.nodeId,
        prevSibling: params.prevSibling,
        nextSibling: params.nextSibling,
      },
      () => previewMock.reorderNode(params)
    );
  },

  setLocalProfile(displayName: string): Promise<LocalProfile> {
    return callCommand("set_local_profile", { displayName }, () =>
      previewMock.setLocalProfile(displayName)
    );
  },

  addRationaleCheckpoint(params: {
    docId: DocumentId;
    startHeads: string[] | null;
    endHeads: string[] | null;
    note: string;
  }): Promise<CheckpointId> {
    return callCommand(
      "add_rationale_checkpoint",
      {
        docId: params.docId,
        startHeads: params.startHeads,
        endHeads: params.endHeads,
        note: params.note,
      },
      () => previewMock.addRationaleCheckpoint(params)
    );
  },

  computeDigest(docId: DocumentId, targetHeads: string[] | null): Promise<DiffDigest> {
    return callCommand("compute_digest", { docId, targetHeads }, () =>
      previewMock.computeDigest(docId)
    );
  },

  markReviewed(docId: DocumentId, targetHeads: string[]): Promise<void> {
    return callCommand("mark_reviewed", { docId, targetHeads }, () =>
      previewMock.markReviewed(docId, targetHeads)
    );
  },

  setDocShared(docId: DocumentId, shared: boolean): Promise<void> {
    return callCommand("set_doc_shared", { docId, shared }, () =>
      previewMock.setDocShared(docId, shared)
    );
  },

  toggleMdns(enabled: boolean): Promise<boolean> {
    return callCommand("toggle_mdns", { enabled }, () =>
      previewMock.toggleMdns(enabled)
    );
  },

  listDiscoveredPeers(): Promise<DiscoveredPeer[]> {
    return callCommand("list_discovered_peers", undefined, () =>
      previewMock.listDiscoveredPeers()
    );
  },

  fetchPeerCatalog(peer: PeerAddress): Promise<SharedDocSummary[]> {
    return callCommand("fetch_peer_catalog", { peer }, () =>
      previewMock.fetchPeerCatalog(peer)
    );
  },

  syncWithPeer(peer: PeerAddress, docId: DocumentId): Promise<SyncSessionOutcome> {
    return callCommand("sync_with_peer", { peer, docId }, () =>
      previewMock.syncWithPeer(peer, docId)
    );
  },

  exportWeftArchive(
    docId: DocumentId,
    path: string,
    includeLastSeen: boolean
  ): Promise<void> {
    return callCommand(
      "export_weft_archive",
      { docId, path, includeLastSeen },
      () => previewMock.exportWeftArchive()
    );
  },

  importWeftArchive(path: string): Promise<OpenedDocument> {
    return callCommand("import_weft_archive", { path }, () =>
      previewMock.importWeftArchive()
    );
  },

  /** Opens the files that were opened with Weft from a file manager, each once. */
  openWaitingFiles(): Promise<OpenedFiles> {
    return callCommand("open_waiting_files", undefined, async () => ({ opened: [], failed: [] }));
  },

  setStudyMode(mode: StudyMode): Promise<StudyMode> {
    return callCommand("set_study_mode", { mode }, () =>
      previewMock.setStudyMode(mode)
    );
  },

  // ---- Live collaboration (Stage 6f) ----

  /**
   * Puts a document live (`FR-037`). One that was live before continues that
   * session, with the same code and people; `fresh` starts a new one instead.
   */
  liveGo(docId: DocumentId, fresh = false): Promise<LiveSession> {
    return callCommand("live_go", { docId, fresh }, () => previewMock.liveGo(docId, fresh));
  },

  /** Joins a live document from an invite and opens it (`FR-038`). */
  liveJoin(code: string): Promise<DocumentId> {
    return callCommand("live_join", { code }, () => previewMock.liveJoin(code));
  },

  /** Takes a document off live; it stays here and can still be synced on demand. */
  liveStop(docId: DocumentId): Promise<void> {
    return callCommand("live_stop", { docId }, () => previewMock.liveStop(docId));
  },

  liveInvite(docId: DocumentId): Promise<string | null> {
    return callCommand("live_invite", { docId }, () => previewMock.liveInvite(docId));
  },

  /** A new invite; earlier codes stop working and collaborators are disconnected. */
  liveResetInvite(docId: DocumentId): Promise<string> {
    return callCommand("live_reset_invite", { docId }, () => previewMock.liveResetInvite(docId));
  },

  /** Reads an invite without connecting to anyone. */
  previewInvite(code: string): Promise<InvitePreview> {
    return callCommand("preview_invite", { code }, () => previewMock.previewInvite(code));
  },

  liveOverview(): Promise<LiveOverview> {
    return callCommand("live_overview", undefined, () => previewMock.liveOverview());
  },

  livePresence(docId: DocumentId): Promise<PeerPresence[]> {
    return callCommand("live_presence", { docId }, () => previewMock.livePresence(docId));
  },

  liveUpdatePresence(docId: DocumentId, update: PresenceUpdate): Promise<void> {
    return callCommand("live_update_presence", { docId, update }, () =>
      previewMock.liveUpdatePresence(docId, update)
    );
  },

  /** Live engine events (`weft://live`). Resolves with an unsubscribe function. */
  async onLiveEvent(callback: (event: LiveEvent) => void): Promise<() => void> {
    if (!isTauriRuntime()) return previewMock.onLiveEvent(callback);
    return listen<LiveEvent>("weft://live", (event) => callback(event.payload));
  },

  /** A peer's on-demand LAN sync changed a document here (`weft://sync-applied`). */
  async onSyncApplied(callback: (docId: DocumentId) => void): Promise<() => void> {
    if (!isTauriRuntime()) return () => {};
    return listen<{ doc_id: DocumentId }>("weft://sync-applied", (event) =>
      callback(event.payload.doc_id)
    );
  },

  /**
   * The documents whose latest edits could not be saved, after every failed try, and an empty
   * list once all are saved (`weft://save-state`).
   */
  async onSaveState(callback: (unsaved: DocumentId[]) => void): Promise<() => void> {
    if (!isTauriRuntime()) return () => {};
    return listen<{ unsaved: DocumentId[] }>("weft://save-state", (event) =>
      callback(event.payload.unsaved)
    );
  },

  /** Someone opened a file with Weft (`weft://files-waiting`); see `openWaitingFiles`. */
  async onFilesWaiting(callback: () => void): Promise<() => void> {
    if (!isTauriRuntime()) return () => {};
    return listen("weft://files-waiting", () => callback());
  },

  /** How many documents `listDocuments` left out because they cannot be read. */
  countUnreadableDocuments(): Promise<number> {
    return callCommand("count_unreadable_documents", undefined, async () => 0);
  },

  /** The running app's version, from the workspace `Cargo.toml`; null in a browser. */
  async getAppVersion(): Promise<string | null> {
    return isTauriRuntime() ? getVersion() : null;
  },

  getUpdateWay(): Promise<UpdateWay> {
    return callCommand<UpdateWay>("update_way", undefined, async () => "none");
  },

  /** Asks GitHub for a newer version (`FR-057`); null when this is the newest. */
  checkForUpdate(): Promise<{ version: string } | null> {
    return callCommand("check_for_update", undefined, async () => null);
  },

  /** Downloads and installs the update that was found; false when that was cancelled. */
  installUpdate(): Promise<boolean> {
    return callCommand("install_update", undefined, async () => false);
  },

  cancelUpdate(): Promise<void> {
    return callCommand("cancel_update", undefined, async () => {});
  },

  async onUpdateProgress(callback: (progress: UpdateProgress) => void): Promise<() => void> {
    if (!isTauriRuntime()) return () => {};
    return listen<UpdateProgress>("weft://update-progress", (event) => callback(event.payload));
  },

  async pickExportPath(defaultFilename: string): Promise<string | null> {
    if (!isTauriRuntime()) {
      return `${defaultFilename}.weft`;
    }
    const selected = await save({
      title: "Export .weft Archive",
      defaultPath: `${defaultFilename}.weft`,
      filters: [{ name: "Weft Archive", extensions: ["weft"] }],
    });
    return selected ?? null;
  },

  async pickImportPath(): Promise<string | null> {
    if (!isTauriRuntime()) {
      return "preview-import.weft";
    }
    const selected = await open({
      title: "Import .weft Archive",
      multiple: false,
      directory: false,
      filters: [{ name: "Weft Archive", extensions: ["weft"] }],
    });
    return typeof selected === "string" ? selected : null;
  },

  async minimizeWindow(): Promise<void> {
    if (!isTauriRuntime()) return;
    await getCurrentWindow().minimize();
  },

  async toggleMaximizeWindow(): Promise<boolean> {
    if (!isTauriRuntime()) return false;
    const win = getCurrentWindow();
    await win.toggleMaximize();
    return win.isMaximized();
  },

  async isWindowMaximized(): Promise<boolean> {
    if (!isTauriRuntime()) return false;
    return getCurrentWindow().isMaximized();
  },

  async isWindowFullScreen(): Promise<boolean> {
    if (!isTauriRuntime()) return document.fullscreenElement != null;
    return getCurrentWindow().isFullscreen();
  },

  /** Fills the screen, or stops filling it; resolves to which it did. */
  async toggleFullScreen(): Promise<boolean> {
    if (!isTauriRuntime()) {
      if (document.fullscreenElement) {
        await document.exitFullscreen();
        return false;
      }
      await document.documentElement.requestFullscreen();
      return true;
    }
    const win = getCurrentWindow();
    const next = !(await win.isFullscreen());
    await win.setFullscreen(next);
    return next;
  },

  async closeWindow(): Promise<void> {
    if (!isTauriRuntime()) return;
    await getCurrentWindow().close();
  },

  /**
   * Native page zoom, so layout, media queries and pointer coordinates all
   * scale together. The browser preview has no webview handle and falls back
   * to CSS zoom on the app root.
   */
  async setPageZoom(scaleFactor: number): Promise<void> {
    if (!isTauriRuntime()) {
      const root = document.getElementById("root");
      if (root) root.style.zoom = scaleFactor === 1 ? "" : String(scaleFactor);
      return;
    }
    await getCurrentWebview().setZoom(scaleFactor);
  },

  async onWindowResized(callback: () => void): Promise<() => void> {
    if (!isTauriRuntime()) {
      document.addEventListener("fullscreenchange", callback);
      return () => document.removeEventListener("fullscreenchange", callback);
    }
    return getCurrentWindow().onResized(() => {
      callback();
    });
  },
};
