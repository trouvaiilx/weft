import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AlertCircle, PanelRightClose, PanelRightOpen, X } from "lucide-react";
import { weftClient } from "./api/weftClient";
import { FirstRunProfileModal } from "./components/FirstRunProfileModal";
import { NodeEditor } from "./components/NodeEditor";
import { SettingsPopover, type ThemeMode } from "./components/SettingsPopover";
import { TitleBar } from "./components/TitleBar";
import { WorkspaceSidebar } from "./components/WorkspaceSidebar";
import type {
  DocumentId,
  DocumentSummary,
  IpcError,
  NodeId,
  SemanticFacet,
  StudyMode,
  WorkspaceSnapshot,
} from "./types/ipc";

const AUTO_COMMIT_RECONCILE_DELAY_MS = 700;

interface PendingNodeEdit {
  latestSeq: number;
  latestBody: string;
  inFlight: boolean;
  waiters: Array<{
    seq: number;
    resolve: () => void;
    reject: (err: unknown) => void;
  }>;
}

function resolveInitialTheme(): ThemeMode {
  if (typeof window !== "undefined") {
    const queryTheme = new URLSearchParams(window.location.search).get("theme");
    if (queryTheme === "dark" || queryTheme === "light") {
      return queryTheme;
    }
    const stored = window.localStorage.getItem("weft.theme");
    if (stored === "dark" || stored === "light") {
      return stored;
    }
  }
  return "light";
}

export function App() {
  const [theme, setTheme] = useState<ThemeMode>(resolveInitialTheme);
  const [snapshot, setSnapshot] = useState<WorkspaceSnapshot | null>(null);
  const [documents, setDocuments] = useState<DocumentSummary[]>([]);
  const [selectedNodeId, setSelectedNodeId] = useState<NodeId | null>(null);
  const [expandedByDoc, setExpandedByDoc] = useState<Record<DocumentId, Set<NodeId>>>(
    {}
  );
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [lanSyncOpen, setLanSyncOpen] = useState(false);
  const [drawerCollapsed, setDrawerCollapsed] = useState(false);
  const [isMaximized, setIsMaximized] = useState(false);
  const [errorBanner, setErrorBanner] = useState<IpcError | null>(null);

  const unmountedRef = useRef(false);
  const activeDocIdRef = useRef<DocumentId | null>(null);
  const refreshSeqRef = useRef(0);
  const pendingEditsRef = useRef<Map<string, PendingNodeEdit>>(new Map());
  const renameSeqRef = useRef<Map<string, number>>(new Map());
  const reconcileTimerRef = useRef<number | null>(null);
  const reconcileEpochRef = useRef(0);
  const lanSyncCloseBtnRef = useRef<HTMLButtonElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);

  const cancelReconcileTimer = useCallback(() => {
    reconcileEpochRef.current += 1;
    if (reconcileTimerRef.current !== null) {
      window.clearTimeout(reconcileTimerRef.current);
      reconcileTimerRef.current = null;
    }
  }, []);

  useEffect(() => {
    unmountedRef.current = false;
    return () => {
      unmountedRef.current = true;
      cancelReconcileTimer();
    };
  }, [cancelReconcileTimer]);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    try {
      window.localStorage.setItem("weft.theme", theme);
    } catch {
      // Ignore storage access failures in restricted environments.
    }
  }, [theme]);

  const refreshWorkspace = useCallback(async () => {
    cancelReconcileTimer();
    const seq = ++refreshSeqRef.current;
    const nextSnapshot = await weftClient.getWorkspaceSnapshot();
    const nextDocs = nextSnapshot.local_profile
      ? await weftClient.listDocuments()
      : [];

    if (unmountedRef.current || refreshSeqRef.current !== seq) {
      return;
    }

    activeDocIdRef.current = nextSnapshot.active_doc_id;
    setSnapshot(nextSnapshot);
    setDocuments(nextDocs);

    const tree = nextSnapshot.projected_tree;
    if (tree) {
      setSelectedNodeId((prev) =>
        prev && tree.nodes[prev] ? prev : (tree.roots[0] ?? null)
      );
    } else {
      setSelectedNodeId(null);
    }
  }, [cancelReconcileTimer]);

  useEffect(() => {
    void refreshWorkspace().catch((err) => {
      setErrorBanner(
        typeof err === "object" && err !== null && "message" in err
          ? (err as IpcError)
          : {
              code: "WorkspaceLoadError",
              message: "Failed to load workspace snapshot.",
              recoverable: true,
            }
      );
    });
  }, [refreshWorkspace]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    void weftClient
      .isWindowMaximized()
      .then((max) => {
        if (active) setIsMaximized(max);
      })
      .catch(() => {});

    void weftClient
      .onWindowResized(() => {
        void weftClient
          .isWindowMaximized()
          .then((max) => {
            if (active) setIsMaximized(max);
          })
          .catch(() => {});
      })
      .then((fn) => {
        if (active) {
          unlisten = fn;
        } else {
          fn();
        }
      })
      .catch(() => {});

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, []);

  const reportError = useCallback((err: unknown) => {
    if (typeof err === "object" && err !== null && "message" in err) {
      setErrorBanner(err as IpcError);
    } else {
      setErrorBanner({
        code: "WorkspaceError",
        message: "The requested operation could not be completed.",
        recoverable: true,
      });
    }
  }, []);

  const activeDocId = snapshot?.active_doc_id ?? null;

  useEffect(() => {
    activeDocIdRef.current = activeDocId;
    cancelReconcileTimer();
  }, [activeDocId, cancelReconcileTimer]);

  const scheduleAutoCommitReconcile = useCallback(
    (targetDocId: DocumentId) => {
      cancelReconcileTimer();
      const epoch = reconcileEpochRef.current;
      reconcileTimerRef.current = window.setTimeout(() => {
        reconcileTimerRef.current = null;
        void (async () => {
          try {
            const nextSnapshot = await weftClient.getWorkspaceSnapshot();
            if (
              unmountedRef.current ||
              reconcileEpochRef.current !== epoch ||
              nextSnapshot.active_doc_id !== targetDocId
            ) {
              return;
            }
            for (const [key, entry] of pendingEditsRef.current.entries()) {
              if (
                key.startsWith(`${targetDocId}:`) &&
                (entry.inFlight || entry.waiters.length > 0)
              ) {
                return;
              }
            }
            activeDocIdRef.current = nextSnapshot.active_doc_id;
            setSnapshot(nextSnapshot);
          } catch {
            // Background reconciliation errors do not clobber active editor state.
          }
        })();
      }, AUTO_COMMIT_RECONCILE_DELAY_MS);
    },
    [cancelReconcileTimer]
  );

  const firstRunModalOpen = Boolean(snapshot && snapshot.local_profile === null);
  const hasBlockingModal = firstRunModalOpen || lanSyncOpen;

  useEffect(() => {
    if (hasBlockingModal) {
      setSettingsOpen(false);
    }
  }, [hasBlockingModal]);

  useEffect(() => {
    if (!lanSyncOpen) return;

    previousFocusRef.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    lanSyncCloseBtnRef.current?.focus();

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.stopPropagation();
        setLanSyncOpen(false);
      }
    }

    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      previousFocusRef.current?.focus();
      previousFocusRef.current = null;
    };
  }, [lanSyncOpen]);

  const activeDocSummary = useMemo(
    () => documents.find((d) => d.doc_id === activeDocId) ?? null,
    [documents, activeDocId]
  );

  const studyMode: StudyMode = snapshot?.study_mode ?? "Review";

  const facetsByNodeId = useMemo(() => {
    const map = new Map<NodeId, SemanticFacet[]>();
    if (studyMode !== "Review" || !snapshot?.review_digest) {
      return map;
    }
    for (const entry of snapshot.review_digest.entries) {
      if (!entry.is_tombstoned && entry.facets.length > 0) {
        map.set(entry.node_id, entry.facets);
      }
    }
    return map;
  }, [studyMode, snapshot?.review_digest]);

  const activeExpandedSet = useMemo(() => {
    if (!activeDocId) return new Set<NodeId>();
    return expandedByDoc[activeDocId] ?? new Set<NodeId>();
  }, [activeDocId, expandedByDoc]);

  const handleToggleExpandNode = useCallback(
    (nodeId: NodeId) => {
      if (!activeDocId) return;
      setExpandedByDoc((prev) => {
        const current = new Set(prev[activeDocId] ?? []);
        if (current.has(nodeId)) {
          current.delete(nodeId);
        } else {
          current.add(nodeId);
        }
        return { ...prev, [activeDocId]: current };
      });
    },
    [activeDocId]
  );

  const handleSetExpandNode = useCallback(
    (nodeId: NodeId, expanded: boolean) => {
      if (!activeDocId) return;
      setExpandedByDoc((prev) => {
        const current = new Set(prev[activeDocId] ?? []);
        if (expanded) {
          current.add(nodeId);
        } else {
          current.delete(nodeId);
        }
        return { ...prev, [activeDocId]: current };
      });
    },
    [activeDocId]
  );

  async function handleSaveProfile(displayName: string) {
    await weftClient.setLocalProfile(displayName);
    await refreshWorkspace();
  }

  async function handleChangeStudyMode(mode: StudyMode) {
    try {
      await weftClient.setStudyMode(mode);
      await refreshWorkspace();
    } catch (err) {
      reportError(err);
    }
  }

  async function handleCreateDocument(title: string) {
    await weftClient.createDocument(title);
    await refreshWorkspace();
  }

  async function handleOpenDocument(docId: DocumentId) {
    try {
      await weftClient.openDocument(docId);
      await refreshWorkspace();
    } catch (err) {
      reportError(err);
    }
  }

  async function handleAddNode(parentId: NodeId | null, title: string) {
    if (!activeDocId) return;
    const newNodeId = await weftClient.addNode({
      docId: activeDocId,
      parentId,
      title,
      body: "",
      afterSibling: null,
    });
    if (parentId) {
      handleSetExpandNode(parentId, true);
    }
    await refreshWorkspace();
    setSelectedNodeId(newNodeId);
  }

  async function drainPendingBodyEdits(
    docId: DocumentId,
    nodeId: NodeId,
    key: string
  ): Promise<void> {
    const entry = pendingEditsRef.current.get(key);
    if (!entry || entry.inFlight) return;
    entry.inFlight = true;

    try {
      while (entry.waiters.length > 0 && !unmountedRef.current) {
        const seqToSend = entry.latestSeq;
        const bodyToSend = entry.latestBody;

        try {
          await weftClient.editNodeBody(docId, nodeId, bodyToSend);
        } catch (err) {
          if (entry.latestSeq > seqToSend && !unmountedRef.current) {
            const superseded = entry.waiters.filter((w) => w.seq <= seqToSend);
            entry.waiters = entry.waiters.filter((w) => w.seq > seqToSend);
            for (const w of superseded) {
              w.resolve();
            }
            continue;
          }

          if (!unmountedRef.current) {
            reportError(err);
          }
          const failed = entry.waiters.splice(0, entry.waiters.length);
          for (const w of failed) {
            w.reject(err);
          }
          break;
        }

        if (unmountedRef.current) {
          const remaining = entry.waiters.splice(0, entry.waiters.length);
          for (const w of remaining) {
            w.resolve();
          }
          break;
        }

        if (entry.latestSeq > seqToSend) {
          const superseded = entry.waiters.filter((w) => w.seq <= seqToSend);
          entry.waiters = entry.waiters.filter((w) => w.seq > seqToSend);
          for (const w of superseded) {
            w.resolve();
          }
          continue;
        }

        if (activeDocIdRef.current === docId) {
          setSnapshot((prev) => {
            if (
              !prev ||
              prev.active_doc_id !== docId ||
              !prev.projected_tree?.nodes[nodeId]
            ) {
              return prev;
            }
            return {
              ...prev,
              projected_tree: {
                ...prev.projected_tree,
                has_uncommitted_ops: true,
                nodes: {
                  ...prev.projected_tree.nodes,
                  [nodeId]: {
                    ...prev.projected_tree.nodes[nodeId],
                    body: bodyToSend,
                  },
                },
              },
            };
          });
          scheduleAutoCommitReconcile(docId);
        }

        const settled = entry.waiters.splice(0, entry.waiters.length);
        for (const w of settled) {
          w.resolve();
        }
      }
    } finally {
      entry.inFlight = false;
      if (entry.waiters.length === 0) {
        pendingEditsRef.current.delete(key);
      }
    }
  }

  function handleEditBody(nodeId: NodeId, body: string): Promise<void> {
    const targetDocId = activeDocId;
    if (!targetDocId) return Promise.resolve();

    cancelReconcileTimer();
    const key = `${targetDocId}:${nodeId}`;
    let entry = pendingEditsRef.current.get(key);
    if (!entry) {
      entry = {
        latestSeq: 0,
        latestBody: body,
        inFlight: false,
        waiters: [],
      };
      pendingEditsRef.current.set(key, entry);
    }

    const seq = ++entry.latestSeq;
    entry.latestBody = body;

    return new Promise<void>((resolve, reject) => {
      entry.waiters.push({ seq, resolve, reject });
      void drainPendingBodyEdits(targetDocId, nodeId, key);
    });
  }

  async function handleRenameNode(nodeId: NodeId, title: string) {
    const targetDocId = activeDocId;
    if (!targetDocId) return;
    const key = `${targetDocId}:${nodeId}`;
    const seq = (renameSeqRef.current.get(key) ?? 0) + 1;
    renameSeqRef.current.set(key, seq);
    try {
      await weftClient.renameNode(targetDocId, nodeId, title);
      if (
        unmountedRef.current ||
        renameSeqRef.current.get(key) !== seq ||
        activeDocIdRef.current !== targetDocId
      ) {
        return;
      }
      await refreshWorkspace();
    } catch (err) {
      reportError(err);
      throw err;
    }
  }

  async function handleDeleteSubtree(nodeId: NodeId) {
    if (!activeDocId) return;
    try {
      await weftClient.deleteNodeSubtree(activeDocId, nodeId);
      await refreshWorkspace();
    } catch (err) {
      reportError(err);
    }
  }

  async function handleMoveNode(nodeId: NodeId, newParent: NodeId | null) {
    if (!activeDocId) return;
    try {
      await weftClient.moveNode({
        docId: activeDocId,
        nodeId,
        newParent,
        afterSibling: null,
      });
      if (newParent) {
        handleSetExpandNode(newParent, true);
      }
      await refreshWorkspace();
    } catch (err) {
      reportError(err);
    }
  }

  async function handleReorderNode(
    nodeId: NodeId,
    prevSibling: NodeId | null,
    nextSibling: NodeId | null
  ) {
    if (!activeDocId) return;
    try {
      await weftClient.reorderNode({
        docId: activeDocId,
        nodeId,
        prevSibling,
        nextSibling,
      });
      await refreshWorkspace();
    } catch (err) {
      reportError(err);
    }
  }

  async function handleAddRationaleCheckpoint(note: string) {
    if (!activeDocId) return;
    await weftClient.addRationaleCheckpoint({
      docId: activeDocId,
      startHeads: snapshot?.checkpoint_baseline_heads ?? null,
      endHeads: null,
      note,
    });
    await refreshWorkspace();
  }

  async function handleExportWeft(includeLastSeen: boolean) {
    if (!activeDocId) return;
    try {
      const slug = (activeDocSummary?.title ?? "weft-document")
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, "-")
        .replace(/^-|-$/g, "");
      const path = await weftClient.pickExportPath(slug || "weft-document");
      if (!path) return;
      await weftClient.exportWeftArchive(activeDocId, path, includeLastSeen);
    } catch (err) {
      reportError(err);
    }
  }

  async function handleImportWeft() {
    try {
      const path = await weftClient.pickImportPath();
      if (!path) return;
      await weftClient.importWeftArchive(path);
      await refreshWorkspace();
    } catch (err) {
      reportError(err);
    }
  }

  async function handleMinimizeWindow() {
    try {
      await weftClient.minimizeWindow();
    } catch (err) {
      reportError(err);
    }
  }

  async function handleToggleMaximizeWindow() {
    try {
      const nextMaximized = await weftClient.toggleMaximizeWindow();
      if (!unmountedRef.current) {
        setIsMaximized(nextMaximized);
      }
    } catch (err) {
      reportError(err);
    }
  }

  async function handleCloseWindow() {
    try {
      await weftClient.closeWindow();
    } catch (err) {
      reportError(err);
    }
  }

  const showRightDrawer = studyMode === "Review";
  const gridClassName = showRightDrawer
    ? drawerCollapsed
      ? "workspace-grid workspace-grid--drawer-collapsed"
      : "workspace-grid workspace-grid--with-drawer"
    : "workspace-grid";

  const digestEntryCount = snapshot?.review_digest?.entries.length ?? 0;

  return (
    <div className="app-shell">
      <TitleBar
        activeDocTitle={activeDocSummary?.title ?? null}
        settingsOpen={settingsOpen}
        onToggleSettings={() => setSettingsOpen((prev) => !prev)}
        onOpenLanSync={() => setLanSyncOpen(true)}
        isMaximized={isMaximized}
        onMinimize={handleMinimizeWindow}
        onToggleMaximize={handleToggleMaximizeWindow}
        onClose={handleCloseWindow}
        inert={hasBlockingModal}
      />

      <SettingsPopover
        isOpen={settingsOpen && !hasBlockingModal}
        onClose={() => setSettingsOpen(false)}
        theme={theme}
        onChangeTheme={setTheme}
        studyMode={studyMode}
        onChangeStudyMode={handleChangeStudyMode}
        localProfile={snapshot?.local_profile ?? null}
        onUpdateDisplayName={handleSaveProfile}
        localListenAddr={snapshot?.local_listen_addr ?? "0.0.0.0:0"}
      />

      {errorBanner && (
        <div className="workspace-alert" role="alert" inert={hasBlockingModal}>
          <div className="workspace-alert-body">
            <AlertCircle size={15} aria-hidden="true" />
            <span>{errorBanner.message}</span>
          </div>
          <button
            type="button"
            className="icon-btn"
            aria-label="Dismiss alert"
            onClick={() => setErrorBanner(null)}
          >
            <X size={14} aria-hidden="true" />
          </button>
        </div>
      )}

      <div className={gridClassName} inert={hasBlockingModal}>
        <WorkspaceSidebar
          documents={documents}
          activeDocId={activeDocId}
          projectedTree={snapshot?.projected_tree ?? null}
          selectedNodeId={selectedNodeId}
          expandedNodeIds={activeExpandedSet}
          onToggleExpandNode={handleToggleExpandNode}
          onSetExpandNode={handleSetExpandNode}
          onSelectNode={setSelectedNodeId}
          onCreateDocument={handleCreateDocument}
          onOpenDocument={handleOpenDocument}
          onAddRootNode={(title) => handleAddNode(null, title)}
          onExportWeft={handleExportWeft}
          onImportWeft={handleImportWeft}
          studyMode={studyMode}
          facetsByNodeId={facetsByNodeId}
          localListenAddr={snapshot?.local_listen_addr ?? "0.0.0.0:0"}
          mdnsEnabled={snapshot?.mdns_enabled ?? false}
        />

        <NodeEditor
          key={activeDocId ?? "no-doc"}
          docId={activeDocId}
          docTitle={activeDocSummary?.title ?? null}
          tree={snapshot?.projected_tree ?? null}
          selectedNodeId={selectedNodeId}
          checkpointBaselineHeads={snapshot?.checkpoint_baseline_heads ?? null}
          onSelectNode={setSelectedNodeId}
          onAddNode={handleAddNode}
          onEditBody={handleEditBody}
          onRenameNode={handleRenameNode}
          onDeleteSubtree={handleDeleteSubtree}
          onMoveNode={handleMoveNode}
          onReorderNode={handleReorderNode}
          onAddRationaleCheckpoint={handleAddRationaleCheckpoint}
        />

        {showRightDrawer && (
          <aside
            className={`review-drawer${drawerCollapsed ? " review-drawer--collapsed" : ""}`}
            aria-label="Review digest"
          >
            {drawerCollapsed ? (
              <button
                type="button"
                className="icon-btn"
                aria-label="Expand review digest"
                onClick={() => setDrawerCollapsed(false)}
              >
                <PanelRightOpen size={15} aria-hidden="true" />
              </button>
            ) : (
              <>
                <div className="review-drawer-header">
                  <h2 className="review-drawer-title">Review Digest</h2>
                  <button
                    type="button"
                    className="icon-btn"
                    aria-label="Collapse review digest"
                    onClick={() => setDrawerCollapsed(true)}
                  >
                    <PanelRightClose size={15} aria-hidden="true" />
                  </button>
                </div>
                <div className="review-drawer-body">
                  {digestEntryCount > 0 ? (
                    <>
                      <span className="review-drawer-summary-pill">
                        {digestEntryCount} unreviewed{" "}
                        {digestEntryCount === 1 ? "node" : "nodes"}
                      </span>
                      <p style={{ margin: 0 }}>
                        Remote and multi-author changes awaiting catch-up review in this
                        document are highlighted along the outline provenance thread.
                      </p>
                    </>
                  ) : (
                    <p style={{ margin: 0 }}>
                      All changes in this document are reviewed up to the current snapshot.
                    </p>
                  )}
                </div>
              </>
            )}
          </aside>
        )}
      </div>

      {firstRunModalOpen && (
        <FirstRunProfileModal onSaveProfile={handleSaveProfile} />
      )}

      {lanSyncOpen && (
        <div
          className="modal-backdrop"
          onClick={(e) => {
            if (e.target === e.currentTarget) {
              setLanSyncOpen(false);
            }
          }}
        >
          <div
            className="modal-panel"
            role="dialog"
            aria-modal="true"
            aria-labelledby="lan-sync-placeholder-title"
          >
            <h2 id="lan-sync-placeholder-title" className="modal-title">
              LAN Sync
            </h2>
            <p className="modal-description">
              Local endpoint listening at{" "}
              <code className="mono-tabular">
                {snapshot?.local_listen_addr ?? "0.0.0.0:0"}
              </code>
              . Peer catalog discovery and on-demand sync controls will mount here.
            </p>
            <div className="modal-footer">
              <button
                ref={lanSyncCloseBtnRef}
                type="button"
                className="btn btn-primary"
                onClick={() => setLanSyncOpen(false)}
              >
                Close
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

export default App;
