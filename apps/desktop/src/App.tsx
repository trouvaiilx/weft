import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import { flushSync } from "react-dom";
import { AlertCircle, X } from "lucide-react";
import { isTauriRuntime, weftClient } from "./api/weftClient";
import { ContextMenuProvider, isMacPlatform } from "./components/ContextMenu";
import { DeleteDocumentDialog } from "./components/DeleteDocumentDialog";
import { FindBar, useDocumentFind } from "./components/FindBar";
import { FirstRunProfileModal } from "./components/FirstRunProfileModal";
import { LanSyncModal } from "./components/LanSyncModal";
import { Presence } from "./components/Presence";
import { SettingsDialog } from "./components/SettingsDialog";
import {
  DRAWER_PANEL,
  PanelResizer,
  SIDEBAR_PANEL,
  usePanelWidth,
  useSidebarCollapsed,
} from "./components/PanelResizer";
import { TombstoneModal } from "./components/TombstoneModal";
import { TruncationTooltip } from "./components/TruncationTooltip";
import { WindowControls, buildWindowMenu } from "./components/WindowControls";
import { WorkspaceSidebar } from "./components/WorkspaceSidebar";
import { CodeExpiredDialog, InviteDialog, JoinLiveDialog } from "./live/LiveDialogs";
import { LiveNotices, LiveTitleControl } from "./live/LiveUi";
import { peersOf, pushNotice, roomOf, setFollowing, useLive } from "./live/liveStore";
import { localPresence } from "./live/presence";
import { useLiveSync } from "./live/useLiveSync";
import { splitPinnedDocuments, usePinnedDocuments } from "./pinnedDocuments";
import { ZoomIndicator, usePageZoom } from "./components/ZoomIndicator";
import type { EditorCommandKind, SectionMenuActions } from "./components/sectionMenu";
import { ancestorsOf, collectBranchIds, collectSubtreeIds, reorderNeighbors } from "./outline";
import { EditorPane } from "./panes/EditorPane";
import { EMPTY_HISTORY, step, visit, type PaneHistory } from "./panes/history";
import { stepZoom, useDisplayPreferences } from "./preferences";
import { runDropletTransition, type DropletOrigin } from "./themeTransition";
import { projectWrite } from "./richText";
import type {
  BodyBlock,
  DiffEntry,
  DocumentId,
  DocumentSummary,
  IpcError,
  NodeId,
  SemanticFacet,
  StudyMode,
  TombstoneRecord,
  WorkspaceSnapshot,
} from "./types/ipc";
import {
  THEME_STORAGE_KEY,
  resolveTheme,
  resolveThemePreference,
  subscribeToSystemTheme,
  type ResolvedTheme,
  type ThemePreference,
} from "./theme";

const AUTO_COMMIT_RECONCILE_DELAY_MS = 700;

export interface EditorCommand {
  kind: EditorCommandKind;
  nodeId: NodeId;
  nonce: number;
}

interface PendingNodeEdit {
  latestSeq: number;
  /** The whole body as blocks (Stage 6e); a plain body is paragraphs with no formats. */
  latestBlocks: BodyBlock[];
  /**
   * What the next save is merged against (`FR-044`): the editor's starting body,
   * then each body sent, since weft-core holds that plus collaborators' changes.
   */
  base: BodyBlock[] | null;
  /** The editor's own base when last seen; a new one (a body applied from outside) restarts `base`. */
  editorBase: BodyBlock[] | null;
  inFlight: boolean;
  waiters: Array<{
    seq: number;
    resolve: () => void;
    reject: (err: unknown) => void;
  }>;
}

export function App() {
  const [themePreference, setThemePreference] =
    useState<ThemePreference>(resolveThemePreference);
  const [resolvedTheme, setResolvedTheme] = useState<ResolvedTheme>(() =>
    resolveTheme(resolveThemePreference())
  );
  const [snapshot, setSnapshot] = useState<WorkspaceSnapshot | null>(null);
  const [documents, setDocuments] = useState<DocumentSummary[]>([]);
  const [selectedNodeId, setSelectedNodeId] = useState<NodeId | null>(null);
  const [expandedByDoc, setExpandedByDoc] = useState<Record<DocumentId, Set<NodeId>>>(
    {}
  );
  const [settingsOpen, setSettingsOpen] = useState(false);
  const { preferences, updatePreferences, resolved: resolvedPreferences } =
    useDisplayPreferences();
  const [zoomHudNonce, setZoomHudNonce] = useState(0);
  const appliedZoom = usePageZoom(preferences.zoom);
  const zoomRef = useRef(preferences.zoom);
  zoomRef.current = preferences.zoom;
  const settingsReturnFocusRef = useRef<HTMLElement | null>(null);
  const settingsOpenRef = useRef(settingsOpen);
  settingsOpenRef.current = settingsOpen;

  // Opening Settings makes the workspace inert, which blurs the trigger before
  // the dialog mounts, so the place to return focus is captured here.
  const toggleSettings = useCallback(() => {
    if (!settingsOpenRef.current) {
      const active = document.activeElement;
      settingsReturnFocusRef.current =
        active instanceof HTMLElement && active !== document.body
          ? active
          : document.querySelector<HTMLElement>("[data-settings-trigger='true']");
    }
    setSettingsOpen((open) => !open);
  }, []);
  const [lanSyncOpen, setLanSyncOpen] = useState(false);
  /** The invite being shown for a live document (Stage 6f). */
  const [invite, setInvite] = useState<{ docId: DocumentId; code: string } | null>(null);
  const [joinOpen, setJoinOpen] = useState(false);
  /** A live document whose code its giver has replaced. */
  const [expiredCode, setExpiredCode] = useState<{
    docId: DocumentId;
    title: string;
    name: string;
  } | null>(null);
  const [tombstoneInspect, setTombstoneInspect] = useState<{
    entry: DiffEntry | null;
    tombstone: TombstoneRecord | null;
  } | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<{
    doc: DocumentSummary;
    returnFocus: HTMLElement | null;
  } | null>(null);
  const [digestOpen, setDigestOpen] = useState(true);
  const [digestShowNonce, setDigestShowNonce] = useState(0);
  const [digestToggleNonce, setDigestToggleNonce] = useState(0);
  const [history, setHistory] = useState<PaneHistory>(EMPTY_HISTORY);
  const [sidebarCollapsed, toggleSidebar] = useSidebarCollapsed();
  const [sidebarWidth, setSidebarWidth] = usePanelWidth(SIDEBAR_PANEL);
  const [drawerWidth, setDrawerWidth] = usePanelWidth(DRAWER_PANEL);
  const { pinned: pinnedDocIds, togglePin, unpin } = usePinnedDocuments();
  const [isMaximized, setIsMaximized] = useState(false);
  const [errorBanner, setErrorBanner] = useState<IpcError | null>(null);
  const [editorCommand, setEditorCommand] = useState<EditorCommand | null>(null);
  const editorCommandSeqRef = useRef(0);

  const unmountedRef = useRef(false);
  const activeDocIdRef = useRef<DocumentId | null>(null);
  const refreshSeqRef = useRef(0);
  const pendingEditsRef = useRef<Map<string, PendingNodeEdit>>(new Map());
  /** Bumped by full refreshes and saved bodies: an outline fetched across one is stale. */
  const treeEpochRef = useRef(0);
  const liveRefreshTreeRef = useRef<() => void>(() => {});
  const renameSeqRef = useRef<Map<string, number>>(new Map());
  const reconcileTimerRef = useRef<number | null>(null);
  const reconcileEpochRef = useRef(0);
  const previewModalAppliedRef = useRef(false);
  const previewExpandedDocsRef = useRef<Set<DocumentId>>(new Set());
  const modalReturnFocusRef = useRef<HTMLElement | null>(null);
  /** Documents removed from this computer: late saves for them fail quietly. */
  const deletedDocIdsRef = useRef<Set<DocumentId>>(new Set());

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
    setResolvedTheme(resolveTheme(themePreference));
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, themePreference);
    } catch {
      // Ignore storage access failures in restricted environments.
    }
    if (themePreference !== "system") return;
    return subscribeToSystemTheme(() => setResolvedTheme(resolveTheme("system")));
  }, [themePreference]);

  useEffect(() => {
    document.documentElement.dataset.theme = resolvedTheme;
  }, [resolvedTheme]);

  const handleChangeTheme = useCallback(
    (preference: ThemePreference, origin: DropletOrigin | null) => {
      const next = resolveTheme(preference);
      const apply = () => {
        document.documentElement.dataset.theme = next;
        flushSync(() => {
          setThemePreference(preference);
          setResolvedTheme(next);
        });
      };
      if (next === document.documentElement.dataset.theme) {
        setThemePreference(preference);
        return;
      }
      runDropletTransition(origin, apply, {
        reducedMotion: resolvedPreferences.motionReduced,
      });
    },
    [resolvedPreferences.motionReduced]
  );

  // Page zoom is native (Tauri webview zoom), so layout and pointer
  // coordinates scale together; usePageZoom applies it and reports when it lands.
  const changeZoom = useCallback(
    (level: number) => {
      updatePreferences({ zoom: level });
      setZoomHudNonce((n) => n + 1);
    },
    [updatePreferences]
  );

  // Ctrl/⌘ + = / - / 0 and Ctrl + scroll (also what touchpad pinch sends).
  useEffect(() => {
    let wheelDelta = 0;
    let wheelResetTimer: number | null = null;

    function handleKeyDown(event: KeyboardEvent) {
      if (!(event.ctrlKey || event.metaKey) || event.altKey) return;
      if (event.key === "," && !event.shiftKey) {
        event.preventDefault();
        toggleSettings();
        return;
      }
      if (event.key === "=" || event.key === "+" || event.code === "NumpadAdd") {
        event.preventDefault();
        changeZoom(stepZoom(zoomRef.current, 1));
      } else if (event.key === "-" || event.key === "_" || event.code === "NumpadSubtract") {
        event.preventDefault();
        changeZoom(stepZoom(zoomRef.current, -1));
      } else if (event.key === "0" || event.code === "Numpad0") {
        event.preventDefault();
        changeZoom(1);
      }
    }

    function handleWheel(event: WheelEvent) {
      if (!event.ctrlKey) return;
      event.preventDefault();
      const pixels = event.deltaMode === 1 ? event.deltaY * 16 : event.deltaY;
      wheelDelta += pixels;
      if (wheelResetTimer !== null) window.clearTimeout(wheelResetTimer);
      wheelResetTimer = window.setTimeout(() => {
        wheelDelta = 0;
      }, 240);
      // One mouse-wheel notch is ~100px; touchpads send many small deltas.
      if (Math.abs(wheelDelta) >= 60) {
        changeZoom(stepZoom(zoomRef.current, wheelDelta < 0 ? 1 : -1));
        wheelDelta = 0;
      }
    }

    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("wheel", handleWheel, { passive: false });
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("wheel", handleWheel);
      if (wheelResetTimer !== null) window.clearTimeout(wheelResetTimer);
    };
  }, [changeZoom, toggleSettings]);

  /** `select` is the section to land on, if the document still has it. */
  const refreshWorkspace = useCallback(async (select: NodeId | null = null) => {
    cancelReconcileTimer();
    const seq = ++refreshSeqRef.current;
    treeEpochRef.current += 1;
    const nextSnapshot = await weftClient.getWorkspaceSnapshot();
    const nextDocs = nextSnapshot.local_profile
      ? await weftClient.listDocuments()
      : [];

    if (unmountedRef.current || refreshSeqRef.current !== seq) {
      return;
    }

    activeDocIdRef.current = nextSnapshot.active_doc_id;
    treeEpochRef.current += 1;
    setSnapshot(nextSnapshot);
    setDocuments(nextDocs);
    // A live change that landed while this was loading would be stepped over.
    liveRefreshTreeRef.current();

    const tree = nextSnapshot.projected_tree;
    if (tree) {
      setSelectedNodeId((prev) => {
        const wanted = select ?? prev;
        return wanted && tree.nodes[wanted] ? wanted : (tree.roots[0] ?? null);
      });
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
            treeEpochRef.current += 1;
            setSnapshot(nextSnapshot);
            liveRefreshTreeRef.current();
          } catch {
            // Background reconciliation errors do not clobber active editor state.
          }
        })();
      }, AUTO_COMMIT_RECONCILE_DELAY_MS);
    },
    [cancelReconcileTimer]
  );

  const firstRunModalOpen = Boolean(snapshot && snapshot.local_profile === null);
  const otherModalOpen =
    firstRunModalOpen ||
    lanSyncOpen ||
    tombstoneInspect !== null ||
    deleteTarget !== null ||
    invite !== null ||
    joinOpen;
  const hasBlockingModal = otherModalOpen || expiredCode !== null;
  const settingsDialogOpen = settingsOpen && !hasBlockingModal;
  const workspaceInert = hasBlockingModal || settingsDialogOpen;

  useEffect(() => {
    if (hasBlockingModal) {
      setSettingsOpen(false);
    }
  }, [hasBlockingModal]);

  useEffect(() => {
    if (snapshot?.study_mode !== "Review" && tombstoneInspect !== null) {
      setTombstoneInspect(null);
    }
  }, [snapshot?.study_mode, tombstoneInspect]);

  useEffect(() => {
    if (
      isTauriRuntime() ||
      previewModalAppliedRef.current ||
      !snapshot?.local_profile ||
      typeof window === "undefined"
    ) {
      return;
    }
    const modalParam = new URLSearchParams(window.location.search).get("modal");
    if (!modalParam) return;
    previewModalAppliedRef.current = true;

    if (modalParam === "sync") {
      setLanSyncOpen(true);
    } else if (modalParam === "tombstone") {
      const tombEntry =
        snapshot.review_digest?.entries.find((e) => e.is_tombstoned) ?? null;
      const tombMap = snapshot.projected_tree?.tombstones ?? {};
      const tombRecord = tombEntry
        ? (tombMap[tombEntry.node_id] ?? null)
        : (Object.values(tombMap)[0] ?? null);
      if (tombEntry || tombRecord) {
        setTombstoneInspect({ entry: tombEntry, tombstone: tombRecord });
      }
    }
  }, [snapshot]);

  useEffect(() => {
    if (
      isTauriRuntime() ||
      typeof window === "undefined" ||
      !snapshot?.active_doc_id ||
      !snapshot?.projected_tree
    ) {
      return;
    }
    const expandParam = new URLSearchParams(window.location.search).get("expand");
    if (expandParam !== "all") return;
    const docId = snapshot.active_doc_id;
    if (previewExpandedDocsRef.current.has(docId)) return;
    previewExpandedDocsRef.current.add(docId);

    const expandableIds = Object.values(snapshot.projected_tree.nodes)
      .filter((n) => n.children.length > 0)
      .map((n) => n.id);
    if (expandableIds.length > 0) {
      setExpandedByDoc((prev) => ({
        ...prev,
        [docId]: new Set(expandableIds),
      }));
    }
  }, [snapshot]);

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

  async function handleOpenDocument(docId: DocumentId, select: NodeId | null = null) {
    try {
      await weftClient.openDocument(docId);
      await refreshWorkspace(select);
    } catch (err) {
      reportError(err);
    }
  }

  /** Renames a document; the pane header, sidebar and LAN list follow from the refresh. */
  async function handleRenameDocument(docId: DocumentId, title: string) {
    await weftClient.renameDocument(docId, title);
    await refreshWorkspace();
  }

  function handleRequestDeleteDocument(doc: DocumentSummary, returnFocus: HTMLElement | null) {
    setDeleteTarget({ doc, returnFocus });
  }

  function focusDocumentRowSoon(docId: DocumentId | null) {
    window.setTimeout(() => {
      const row = docId
        ? document.querySelector<HTMLElement>(`.doc-list-item[data-doc-id="${docId}"]`)
        : null;
      const target =
        row ?? document.querySelector<HTMLElement>('[data-focus-anchor="new-document"]');
      target?.focus({ preventScroll: true });
    }, 0);
  }

  /**
   * Removes a document from this computer only (`FR-034`). Deleting the open
   * document lands on the next one below, else the one above, else the empty
   * state; focus moves to that row (or to New document when none is left).
   */
  async function handleDeleteDocument(docId: DocumentId) {
    // The neighbour is the row below in the sidebar as shown: pinned first.
    const { pinnedDocs, otherDocs } = splitPinnedDocuments(documents, pinnedDocIds);
    const shown = [...pinnedDocs, ...otherDocs];
    const index = shown.findIndex((d) => d.doc_id === docId);
    const neighbor = index === -1 ? null : (shown[index + 1] ?? shown[index - 1] ?? null);
    const wasActive = activeDocIdRef.current === docId;

    deletedDocIdsRef.current.add(docId);
    try {
      await weftClient.deleteDocument(docId);
    } catch (err) {
      deletedDocIdsRef.current.delete(docId);
      throw err;
    }
    unpin(docId);

    for (const key of pendingEditsRef.current.keys()) {
      if (key.startsWith(`${docId}:`) && !pendingEditsRef.current.get(key)?.inFlight) {
        pendingEditsRef.current.delete(key);
      }
    }
    setExpandedByDoc((prev) => {
      if (!(docId in prev)) return prev;
      const next = { ...prev };
      delete next[docId];
      return next;
    });
    setDeleteTarget(null);

    try {
      if (wasActive && neighbor) {
        await weftClient.openDocument(neighbor.doc_id);
      }
      await refreshWorkspace();
    } catch (err) {
      reportError(err);
    }
    focusDocumentRowSoon(neighbor?.doc_id ?? null);
  }

  async function handleAddNode(
    parentId: NodeId | null,
    title: string,
    afterSibling: NodeId | null = null
  ) {
    if (!activeDocId) return;
    const newNodeId = await weftClient.addNode({
      docId: activeDocId,
      parentId,
      title,
      body: "",
      afterSibling,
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
        const blocksToSend = entry.latestBlocks;

        let merged: BodyBlock[] | null;
        try {
          merged = await weftClient.editNodeBodyBlocks(docId, nodeId, blocksToSend, entry.base);
          // weft-core now holds what was sent plus what collaborators changed.
          entry.base = blocksToSend;
          treeEpochRef.current += 1;
        } catch (err) {
          if (entry.latestSeq > seqToSend && !unmountedRef.current) {
            const superseded = entry.waiters.filter((w) => w.seq <= seqToSend);
            entry.waiters = entry.waiters.filter((w) => w.seq > seqToSend);
            for (const w of superseded) {
              w.resolve();
            }
            continue;
          }

          if (!unmountedRef.current && !deletedDocIdsRef.current.has(docId)) {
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
                    // What weft-core now holds: plain stays plain until formatted;
                    // with collaborators' concurrent changes merged in (`FR-044`).
                    ...projectWrite(
                      !!prev.projected_tree.nodes[nodeId].body_blocks,
                      merged ?? blocksToSend
                    ),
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

  function handleEditBody(
    nodeId: NodeId,
    blocks: BodyBlock[],
    base: BodyBlock[] | null = null
  ): Promise<void> {
    const targetDocId = activeDocId;
    if (!targetDocId) return Promise.resolve();

    cancelReconcileTimer();
    const key = `${targetDocId}:${nodeId}`;
    let entry = pendingEditsRef.current.get(key);
    if (!entry) {
      entry = {
        latestSeq: 0,
        latestBlocks: blocks,
        base,
        editorBase: base,
        inFlight: false,
        waiters: [],
      };
      pendingEditsRef.current.set(key, entry);
    } else if (base !== entry.editorBase) {
      entry.base = base;
      entry.editorBase = base;
    }

    const seq = ++entry.latestSeq;
    entry.latestBlocks = blocks;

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
      if (!deletedDocIdsRef.current.has(targetDocId)) {
        reportError(err);
      }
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

  const handleRevealNode = useCallback(
    (nodeId: NodeId) => {
      setSelectedNodeId(nodeId);
      const docId = activeDocIdRef.current;
      const tree = snapshot?.projected_tree;
      if (!docId || !tree) return;

      const ancestors = ancestorsOf(tree, nodeId);
      if (ancestors.length > 0) {
        setExpandedByDoc((prev) => {
          const next = new Set(prev[docId] ?? []);
          for (const id of ancestors) {
            next.add(id);
          }
          return { ...prev, [docId]: next };
        });
      }
    },
    [snapshot?.projected_tree]
  );

  // ---- Live collaboration (Stage 6f) ----

  const liveSync = useLiveSync(activeDocId, snapshot?.study_mode ?? null, Boolean(snapshot?.local_profile), {
    applyTree: (docId, tree) => {
      setSnapshot((prev) =>
        prev && prev.active_doc_id === docId ? { ...prev, projected_tree: tree } : prev
      );
      setSelectedNodeId((prev) => (prev && tree.nodes[prev] ? prev : (tree.roots[0] ?? null)));
    },
    applyDigest: (docId, digest) => {
      setSnapshot((prev) =>
        prev && prev.active_doc_id === docId && prev.study_mode === "Review"
          ? { ...prev, review_digest: digest }
          : prev
      );
    },
    refreshDocuments: () => {
      void weftClient
        .listDocuments()
        .then((docs) => {
          if (!unmountedRef.current) setDocuments(docs);
        })
        .catch(() => {});
    },
    refreshWorkspace: () => {
      void refreshWorkspace().catch(() => {});
    },
    codeExpired: (docId, title, name) => {
      setInvite((current) => (current?.docId === docId ? null : current));
      // Someone already entering a code needs no telling.
      if (joinOpen) return;
      if (!workspaceInert) rememberReturnFocus();
      setExpiredCode({ docId, title, name });
    },
    refreshEpoch: () => treeEpochRef.current,
  });
  liveRefreshTreeRef.current = liveSync.refreshTree;

  // Where this user is, for the room.
  useEffect(() => {
    localPresence.selectSection(selectedNodeId);
  }, [selectedNodeId]);

  // Following someone: go where they go (`FR-041`).
  const followedNodeId = useLive(
    useCallback(
      (s) => {
        if (!activeDocId || s.following?.docId !== activeDocId) return null;
        const peer = peersOf(s, activeDocId).find((p) => p.peer_id === s.following?.peerId);
        return peer?.node_id ?? null;
      },
      [activeDocId]
    )
  );
  useEffect(() => {
    if (followedNodeId && snapshot?.projected_tree?.nodes[followedNodeId]) {
      handleRevealNode(followedNodeId);
    }
    // Only when they move, not on every outline refresh.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [followedNodeId]);

  /** Choosing a section yourself stops following. */
  const handleSelectNode = useCallback(
    (nodeId: NodeId) => {
      if (nodeId !== followedNodeId) setFollowing(null);
      setSelectedNodeId(nodeId);
    },
    [followedNodeId]
  );

  // Back and Forward: every section this pane shows, in order. Recorded before
  // paint, so the buttons never show a step behind.
  useLayoutEffect(() => {
    if (activeDocId) {
      setHistory((current) => visit(current, { docId: activeDocId, nodeId: selectedNodeId }));
    }
  }, [activeDocId, selectedNodeId]);

  const placeExists = (place: { docId: DocumentId; nodeId: NodeId | null }) =>
    documents.some((d) => d.doc_id === place.docId) &&
    (place.docId !== activeDocId ||
      place.nodeId === null ||
      Boolean(snapshot?.projected_tree?.nodes[place.nodeId]));
  const backStep = step(history, -1, placeExists);
  const forwardStep = step(history, 1, placeExists);

  function travel(target: ReturnType<typeof step>) {
    if (!target) return;
    setFollowing(null);
    setHistory(target.history);
    if (target.place.docId !== activeDocId) {
      void handleOpenDocument(target.place.docId, target.place.nodeId);
    } else if (target.place.nodeId) {
      handleRevealNode(target.place.nodeId);
    }
  }

  // Shell shortcuts. Read through a ref, so the listener is added once.
  const shellKeysRef = useRef<(event: KeyboardEvent) => void>(() => {});
  shellKeysRef.current = (event) => {
    if (workspaceInert) return;
    const mod = isMacPlatform() ? event.metaKey : event.ctrlKey;
    const key = event.key.toLowerCase();
    if (mod && event.shiftKey && !event.altKey && key === "l") {
      event.preventDefault();
      toggleSidebar();
    } else if (mod && event.shiftKey && !event.altKey && key === "d") {
      event.preventDefault();
      setDigestToggleNonce((n) => n + 1);
    } else if (
      isMacPlatform()
        ? event.metaKey && !event.shiftKey && !event.altKey && (key === "[" || key === "]")
        : event.altKey && !mod && !event.shiftKey && (key === "arrowleft" || key === "arrowright")
    ) {
      event.preventDefault();
      travel(key === "arrowleft" || key === "[" ? backStep : forwardStep);
    }
  };
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => shellKeysRef.current(event);
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  /** Whose session the invite being shown belongs to, if not ours. */
  const invitedBy = useLive((s) => roomOf(s, invite?.docId ?? null)?.invited_by ?? null);

  /** What opened a dialog, read before the workspace goes inert and blurs it. */
  function rememberReturnFocus() {
    const active = document.activeElement;
    modalReturnFocusRef.current =
      active instanceof HTMLElement && active !== document.body ? active : null;
  }

  function handleOpenJoin() {
    rememberReturnFocus();
    setJoinOpen(true);
  }

  /**
   * Goes live. The invite is shown only when there is someone to send it to
   * still: continuing a session reconnects its people by itself, and in someone
   * else's session the code is theirs.
   */
  async function handleGoLive(docId: DocumentId, fresh = false) {
    if (!fresh) rememberReturnFocus();
    try {
      const session = await weftClient.liveGo(docId, fresh);
      if (session.start === "expired") {
        setExpiredCode({
          docId,
          title: documents.find((d) => d.doc_id === docId)?.title ?? "this document",
          name: session.invited_by ?? "",
        });
      } else if (session.start === "new" || (session.start === "resumed" && session.people === 0)) {
        if (session.invite) setInvite({ docId, code: session.invite });
      } else {
        pushNotice({
          docId,
          peerId: "",
          name: "",
          actorHex: snapshot?.local_profile?.actor_id_hex ?? "",
          activity: { kind: "resumed", invitedBy: session.invited_by },
          atMs: Date.now(),
        });
      }
    } catch (err) {
      reportError(err);
    }
  }

  async function handleShowInvite(docId: DocumentId) {
    rememberReturnFocus();
    try {
      const code = await weftClient.liveInvite(docId);
      if (code) setInvite({ docId, code });
    } catch (err) {
      reportError(err);
    }
  }

  async function handleStopLive(docId: DocumentId) {
    setInvite((current) => (current?.docId === docId ? null : current));
    try {
      await weftClient.liveStop(docId);
    } catch (err) {
      reportError(err);
    }
  }

  async function handleJoined() {
    setJoinOpen(false);
    await refreshWorkspace().catch(reportError);
  }

  // Ctrl/⌘+F: find in the open document, in place of the webview's own find bar.
  const documentFind = useDocumentFind({
    docId: activeDocId,
    tree: snapshot?.projected_tree ?? null,
    selectedNodeId,
    paneId: "1",
    enabled: !workspaceInert && activeDocId !== null,
    onReveal: handleRevealNode,
  });

  const handleInspectTombstone = useCallback(
    (entry: DiffEntry, tombstone: TombstoneRecord | null) => {
      modalReturnFocusRef.current =
        document.activeElement instanceof HTMLElement
          ? document.activeElement
          : null;
      setTombstoneInspect({ entry, tombstone });
    },
    []
  );

  const handleOpenLanSync = useCallback(() => {
    modalReturnFocusRef.current =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    setLanSyncOpen(true);
  }, []);

  const handleOpenLanSyncFromSettings = useCallback(() => {
    // Settings unmounts on the way; hand focus back to its trigger afterwards.
    modalReturnFocusRef.current = document.querySelector<HTMLElement>(
      "[data-settings-trigger='true']"
    );
    setSettingsOpen(false);
    setLanSyncOpen(true);
  }, []);

  const handleSetBranchExpanded = useCallback(
    (rootId: NodeId | null, expanded: boolean) => {
      const docId = activeDocIdRef.current;
      const tree = snapshot?.projected_tree;
      if (!docId || !tree) return;
      const branchIds = collectBranchIds(tree, rootId);
      setExpandedByDoc((prev) => {
        const next = new Set(prev[docId] ?? []);
        if (expanded) {
          for (const id of branchIds) next.add(id);
        } else if (rootId) {
          for (const id of collectSubtreeIds(tree, rootId)) next.delete(id);
        } else {
          next.clear();
        }
        return { ...prev, [docId]: next };
      });
    },
    [snapshot?.projected_tree]
  );

  const runEditorCommand = useCallback(
    (kind: EditorCommandKind, nodeId: NodeId) => {
      setSelectedNodeId(nodeId);
      editorCommandSeqRef.current += 1;
      setEditorCommand({ kind, nodeId, nonce: editorCommandSeqRef.current });
    },
    []
  );

  const handleEditorCommandHandled = useCallback((nonce: number) => {
    setEditorCommand((current) => (current?.nonce === nonce ? null : current));
  }, []);

  const sectionMenuActions: SectionMenuActions = {
    openSection: (nodeId) => handleRevealNode(nodeId),
    runEditorCommand,
    reorder: (nodeId, direction) => {
      const tree = snapshot?.projected_tree;
      if (!tree) return;
      const neighbors = reorderNeighbors(tree, nodeId, direction);
      if (!neighbors) return;
      void handleReorderNode(nodeId, neighbors.prevSibling, neighbors.nextSibling);
    },
    moveToTopLevel: (nodeId) => void handleMoveNode(nodeId, null),
    setBranchExpanded: handleSetBranchExpanded,
  };

  async function handleMarkReviewed(docId: DocumentId, targetHeads: string[]) {
    await weftClient.markReviewed(docId, targetHeads);
    await refreshWorkspace();
  }

  async function handleRefreshDigest(docId: DocumentId) {
    await weftClient.computeDigest(docId, null);
    await refreshWorkspace();
  }

  /** Asks where to save and writes the archive; `false` when the picker is dismissed. */
  async function exportDocument(docId: DocumentId, includeLastSeen: boolean): Promise<boolean> {
    const summary = documents.find((d) => d.doc_id === docId) ?? null;
    const slug = (summary?.title ?? "weft-document")
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "");
    const path = await weftClient.pickExportPath(slug || "weft-document");
    if (!path) return false;
    await weftClient.exportWeftArchive(docId, path, includeLastSeen);
    return true;
  }

  async function handleExportWeft(docId: DocumentId, includeLastSeen: boolean) {
    try {
      await exportDocument(docId, includeLastSeen);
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

  const windowActions = {
    isMaximized,
    onMinimize: handleMinimizeWindow,
    onToggleMaximize: handleToggleMaximizeWindow,
    onClose: handleCloseWindow,
  };
  const getWindowMenu = () => buildWindowMenu(windowActions);

  return (
    <ContextMenuProvider>
    <div className="app-shell" data-platform={isMacPlatform() ? "macos" : undefined}>
      <WindowControls {...windowActions} inert={workspaceInert} />

      <Presence value={settingsDialogOpen}>
        {() => (
          <SettingsDialog
            onClose={() => setSettingsOpen(false)}
            returnFocusTo={settingsReturnFocusRef.current}
            themePreference={themePreference}
            resolvedTheme={resolvedTheme}
            onChangeTheme={handleChangeTheme}
            preferences={preferences}
            resolvedPreferences={resolvedPreferences}
            onChangePreferences={updatePreferences}
            studyMode={studyMode}
            onChangeStudyMode={handleChangeStudyMode}
            localProfile={snapshot?.local_profile ?? null}
            onUpdateDisplayName={handleSaveProfile}
            localListenAddr={snapshot?.local_listen_addr ?? "0.0.0.0:0"}
            onOpenLanSync={handleOpenLanSyncFromSettings}
          />
        )}
      </Presence>

      <ZoomIndicator
        level={preferences.zoom}
        appliedZoom={appliedZoom}
        nonce={zoomHudNonce}
        onReset={() => changeZoom(1)}
      />

      <TruncationTooltip />

      <div
        className="workspace-grid"
        data-sidebar={sidebarCollapsed ? "collapsed" : undefined}
        inert={workspaceInert}
        style={
          {
            ...(sidebarWidth === null ? {} : { "--sidebar-width": `${sidebarWidth}px` }),
            ...(drawerWidth === null ? {} : { "--drawer-width": `${drawerWidth}px` }),
          } as CSSProperties
        }
      >
        <WorkspaceSidebar
          collapsed={sidebarCollapsed}
          onToggleCollapsed={toggleSidebar}
          canGoBack={backStep !== null}
          canGoForward={forwardStep !== null}
          onGoBack={() => travel(backStep)}
          onGoForward={() => travel(forwardStep)}
          localProfile={snapshot?.local_profile ?? null}
          settingsOpen={settingsOpen}
          onToggleSettings={toggleSettings}
          getWindowMenu={getWindowMenu}
          documents={documents}
          pinnedDocIds={pinnedDocIds}
          onTogglePin={togglePin}
          activeDocId={activeDocId}
          projectedTree={snapshot?.projected_tree ?? null}
          selectedNodeId={selectedNodeId}
          expandedNodeIds={activeExpandedSet}
          onToggleExpandNode={handleToggleExpandNode}
          onSetExpandNode={handleSetExpandNode}
          onSelectNode={handleSelectNode}
          onCreateDocument={handleCreateDocument}
          onOpenDocument={handleOpenDocument}
          onRenameDocument={handleRenameDocument}
          onRequestDeleteDocument={handleRequestDeleteDocument}
          onAddRootNode={(title) => handleAddNode(null, title)}
          onExportWeft={handleExportWeft}
          onImportWeft={handleImportWeft}
          onOpenLanSync={handleOpenLanSync}
          onJoinLive={handleOpenJoin}
          onGoLive={(docId) => void handleGoLive(docId)}
          onShowInvite={(docId) => void handleShowInvite(docId)}
          onStopLive={(docId) => void handleStopLive(docId)}
          canGoLive={Boolean(snapshot?.local_profile)}
          sectionMenuActions={sectionMenuActions}
          studyMode={studyMode}
          facetsByNodeId={facetsByNodeId}
        />

        {!sidebarCollapsed && (
          <PanelResizer
            config={SIDEBAR_PANEL}
            width={sidebarWidth}
            onChange={setSidebarWidth}
            controls="workspace-sidebar"
          />
        )}

        <main className="pane-area" aria-label="Editor">
          <EditorPane
            paneId="1"
            edges={{ top: true, right: true, left: true }}
            getHeaderMenu={getWindowMenu}
            liveControl={
              <LiveTitleControl
                docId={activeDocId}
                canGoLive={Boolean(snapshot?.local_profile && activeDocId)}
                onGoLive={(docId) => void handleGoLive(docId)}
                onShowInvite={(docId) => void handleShowInvite(docId)}
                onStopLive={(docId) => void handleStopLive(docId)}
              />
            }
            editor={{
              docId: activeDocId,
              docTitle: activeDocSummary?.title ?? null,
              tree: snapshot?.projected_tree ?? null,
              selectedNodeId,
              checkpointBaselineHeads: snapshot?.checkpoint_baseline_heads ?? null,
              onSelectNode: handleSelectNode,
              onAddNode: handleAddNode,
              onEditBody: handleEditBody,
              onRenameNode: handleRenameNode,
              onDeleteSubtree: handleDeleteSubtree,
              onMoveNode: handleMoveNode,
              onReorderNode: handleReorderNode,
              onAddRationaleCheckpoint: handleAddRationaleCheckpoint,
              editorCommand,
              onEditorCommandHandled: handleEditorCommandHandled,
              sectionMenuActions,
              onCreateDocument: handleCreateDocument,
              onImportWeft: handleImportWeft,
              hasDocuments: documents.length > 0,
              find: documentFind.highlight,
            }}
            digest={
              studyMode === "Review"
                ? {
                    digest: snapshot?.review_digest ?? null,
                    open: digestOpen,
                    onOpenChange: setDigestOpen,
                    showNonce: digestShowNonce,
                    toggleNonce: digestToggleNonce,
                    width: drawerWidth,
                    onWidthChange: setDrawerWidth,
                    onOpenSection: handleRevealNode,
                    onInspectTombstone: handleInspectTombstone,
                    onMarkReviewed: handleMarkReviewed,
                    onRefresh: handleRefreshDigest,
                  }
                : null
            }
          >
            <Presence value={documentFind.open}>
              {() => <FindBar {...documentFind.barProps} />}
            </Presence>
          </EditorPane>
        </main>

        {errorBanner && (
          <div className="workspace-alert" role="alert">
            <div className="workspace-alert-body">
              <AlertCircle size={16} aria-hidden="true" />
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
      </div>

      <Presence value={firstRunModalOpen}>
        {() => <FirstRunProfileModal onSaveProfile={handleSaveProfile} />}
      </Presence>

      <Presence value={lanSyncOpen}>
        {() => (
          <LanSyncModal
            onClose={() => setLanSyncOpen(false)}
            documents={documents}
            localListenAddr={snapshot?.local_listen_addr ?? "0.0.0.0:0"}
            mdnsEnabled={snapshot?.mdns_enabled ?? false}
            onWorkspaceChanged={refreshWorkspace}
            onOpenDocument={handleOpenDocument}
            returnFocusTo={modalReturnFocusRef.current}
          />
        )}
      </Presence>

      <Presence value={deleteTarget}>
        {(target) => (
          <DeleteDocumentDialog
            document={target.doc}
            returnFocusTo={target.returnFocus}
            onCancel={() => setDeleteTarget(null)}
            onExport={() => exportDocument(target.doc.doc_id, false)}
            onConfirm={() => handleDeleteDocument(target.doc.doc_id)}
          />
        )}
      </Presence>

      <Presence value={invite}>
        {(shown) => (
          <InviteDialog
            docId={shown.docId}
            docTitle={documents.find((d) => d.doc_id === shown.docId)?.title ?? "this document"}
            code={shown.code}
            invitedBy={invitedBy}
            onCodeChange={(code) => setInvite({ docId: shown.docId, code })}
            onStopLive={() => void handleStopLive(shown.docId)}
            onClose={() => setInvite(null)}
            returnFocusTo={modalReturnFocusRef.current}
          />
        )}
      </Presence>

      <Presence value={joinOpen}>
        {() => (
          <JoinLiveDialog
            onClose={() => setJoinOpen(false)}
            onJoined={() => void handleJoined()}
            returnFocusTo={modalReturnFocusRef.current}
          />
        )}
      </Presence>

      {/* It can arrive at any time: a dialog already open is finished first. */}
      <Presence value={otherModalOpen ? null : expiredCode}>
        {(expired) => (
          <CodeExpiredDialog
            docTitle={expired.title}
            inviterName={expired.name}
            onEnterCode={() => {
              setExpiredCode(null);
              setJoinOpen(true);
            }}
            onStartOwn={() => {
              setExpiredCode(null);
              void handleGoLive(expired.docId, true);
            }}
            onClose={() => setExpiredCode(null)}
            returnFocusTo={modalReturnFocusRef.current}
          />
        )}
      </Presence>

      <LiveNotices
        activeDocId={activeDocId}
        titleOf={(docId) => documents.find((d) => d.doc_id === docId)?.title ?? null}
        onOpenDigest={studyMode === "Review" ? () => setDigestShowNonce((n) => n + 1) : undefined}
      />

      <Presence value={tombstoneInspect}>
        {(inspect) => (
          <TombstoneModal
            entry={inspect.entry}
            tombstone={inspect.tombstone}
            tree={snapshot?.projected_tree ?? null}
            onClose={() => setTombstoneInspect(null)}
            returnFocusTo={modalReturnFocusRef.current}
          />
        )}
      </Presence>
    </div>
    </ContextMenuProvider>
  );
}

export default App;
