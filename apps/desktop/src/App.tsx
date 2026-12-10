import { useCallback, useEffect, useMemo, useState } from "react";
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

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    try {
      window.localStorage.setItem("weft.theme", theme);
    } catch {
      // Ignore storage access failures in restricted environments.
    }
  }, [theme]);

  const refreshWorkspace = useCallback(async () => {
    const nextSnapshot = await weftClient.getWorkspaceSnapshot();
    const nextDocs = nextSnapshot.local_profile
      ? await weftClient.listDocuments()
      : [];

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
  }, []);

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

  async function handleEditBody(nodeId: NodeId, body: string) {
    if (!activeDocId) return;
    try {
      await weftClient.editNodeBody(activeDocId, nodeId, body);
      setSnapshot((prev) => {
        if (!prev?.projected_tree?.nodes[nodeId]) return prev;
        return {
          ...prev,
          projected_tree: {
            ...prev.projected_tree,
            has_uncommitted_ops: true,
            nodes: {
              ...prev.projected_tree.nodes,
              [nodeId]: {
                ...prev.projected_tree.nodes[nodeId],
                body,
              },
            },
          },
        };
      });
    } catch (err) {
      reportError(err);
      throw err;
    }
  }

  async function handleRenameNode(nodeId: NodeId, title: string) {
    if (!activeDocId) return;
    try {
      await weftClient.renameNode(activeDocId, nodeId, title);
      await refreshWorkspace();
    } catch (err) {
      reportError(err);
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
        onMinimize={() => void weftClient.minimizeWindow()}
        onToggleMaximize={() =>
          void weftClient.toggleMaximizeWindow().then(setIsMaximized)
        }
        onClose={() => void weftClient.closeWindow()}
      />

      <SettingsPopover
        isOpen={settingsOpen}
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
        <div className="workspace-alert" role="alert">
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

      <div className={gridClassName}>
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

      {snapshot && snapshot.local_profile === null && (
        <FirstRunProfileModal onSaveProfile={handleSaveProfile} />
      )}

      {lanSyncOpen && (
        <div className="modal-backdrop">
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
