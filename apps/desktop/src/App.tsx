import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import { flushSync } from "react-dom";
import { AlertCircle, X } from "lucide-react";
import { isTauriRuntime, weftClient } from "./api/weftClient";
import {
  ContextMenuProvider,
  isMacPlatform,
  type MenuEntry,
} from "./components/ContextMenu";
import { DeleteDocumentDialog } from "./components/DeleteDocumentDialog";
import { FirstRunProfileModal } from "./components/FirstRunProfileModal";
import { LanSyncModal } from "./components/LanSyncModal";
import { Presence } from "./components/Presence";
import { SettingsDialog } from "./components/SettingsDialog";
import { announce, LiveAnnouncer } from "./components/LiveAnnouncer";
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
import { LiveNotices } from "./live/LiveUi";
import { followedIn, liveStore, pushNotice, roomOf, setFollowing, useLive } from "./live/liveStore";
import { localPresence } from "./live/presence";
import { useLiveSync } from "./live/useLiveSync";
import { splitPinnedDocuments, usePinnedDocuments } from "./pinnedDocuments";
import { ZoomIndicator, usePageZoom } from "./components/ZoomIndicator";
import type { EditorCommandKind } from "./components/sectionMenu";
import { collectBranchIds, collectSubtreeIds } from "./outline";
import type { DigestCommand } from "./panes/EditorPane";
import { PaneArea, areaSize } from "./panes/PaneArea";
import { WorkspacePane, sectionActionsFor, type PaneActions } from "./panes/WorkspacePane";
import { step, type PaneLocation } from "./panes/history";
import { PaneDropLayer } from "./panes/PaneDropLayer";
import type { DropRegion } from "./panes/dropRegions";
import {
  MAX_PANES,
  fits,
  layoutRects,
  neighbourOf,
  paneIds,
  type PaneId,
  type PaneSide,
} from "./panes/layout";
import { buildOpenInSplit, buildPaneMenu } from "./panes/paneMenu";
import { usePaneDrag, type DragSource, type DropPlan } from "./panes/usePaneDrag";
import {
  changeExpanded,
  closeOtherPanes,
  closePane,
  focusPane,
  focusedPane,
  initialWorkspace,
  keepDocuments,
  lastClosed,
  movePane,
  openDocuments,
  paneShowing,
  placeOf,
  readStoredPanes,
  reopenPane,
  resizeSplit,
  selectSection,
  setDigestOpen,
  setPlaceFromHistory,
  settleDocument,
  showDocument,
  splitPane,
  writeStoredPanes,
  type PaneTarget,
  type PaneWorkspace,
} from "./panes/workspace";
import { stepZoom, useDisplayPreferences } from "./preferences";
import {
  BACK_SHORTCUT,
  CLOSE_PANE_SHORTCUT,
  DIGEST_SHORTCUT,
  FORWARD_SHORTCUT,
  REOPEN_PANE_SHORTCUT,
  SIDEBAR_SHORTCUT,
  SPLIT_DOWN_SHORTCUT,
  SPLIT_RIGHT_SHORTCUT,
  matchesShortcut,
} from "./shortcuts";
import { runDropletTransition, type DropletOrigin } from "./themeTransition";
import { projectWrite } from "./richText";
import { useStableActions } from "./useStableActions";
import type {
  BodyBlock,
  DiffEntry,
  DocumentId,
  DocumentSummary,
  DocumentView,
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
  paneId: PaneId;
  kind: EditorCommandKind;
  nodeId: NodeId;
  nonce: number;
}

/** A change to the panes that waits for the document it needs. */
interface PaneChange {
  docId: DocumentId | null;
  /** `active` is the document the backend opened last. */
  apply: (panes: PaneWorkspace, active: DocumentId | null) => PaneWorkspace;
}

interface PendingNodeEdit {
  docId: DocumentId;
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

/** The part of a snapshot that is about the document opened last. */
function viewOf(snapshot: WorkspaceSnapshot): DocumentView | null {
  return (
    snapshot.projected_tree && {
      projected_tree: snapshot.projected_tree,
      review_digest: snapshot.review_digest,
      checkpoint_baseline_heads: snapshot.checkpoint_baseline_heads,
    }
  );
}

const NO_FACETS: Map<NodeId, SemanticFacet[]> = new Map();

export function App() {
  const [themePreference, setThemePreference] =
    useState<ThemePreference>(resolveThemePreference);
  const [resolvedTheme, setResolvedTheme] = useState<ResolvedTheme>(() =>
    resolveTheme(resolveThemePreference())
  );
  const [snapshot, setSnapshot] = useState<WorkspaceSnapshot | null>(null);
  const [documents, setDocuments] = useState<DocumentSummary[]>([]);
  /**
   * The documents on screen, by id: each once, however many panes show it, so
   * panes on the same document can never disagree about what it says.
   */
  const [views, setViews] = useState<Readonly<Record<DocumentId, DocumentView>>>({});
  const viewsRef = useRef(views);
  const updateViews = useCallback(
    (change: (views: Readonly<Record<DocumentId, DocumentView>>) => typeof views) => {
      viewsRef.current = change(viewsRef.current);
      setViews(viewsRef.current);
    },
    []
  );
  const updateView = useCallback(
    (docId: DocumentId, change: (view: DocumentView) => DocumentView) =>
      updateViews((current) =>
        current[docId] ? { ...current, [docId]: change(current[docId]) } : current
      ),
    [updateViews]
  );
  /** Which panes there are, and where each one is (see panes/workspace.ts). */
  const [storedPanes] = useState(readStoredPanes);
  const [panes, setPanes] = useState<PaneWorkspace>(() => storedPanes ?? initialWorkspace());
  const panesRef = useRef(panes);
  const updatePanes = useCallback((change: (panes: PaneWorkspace) => PaneWorkspace) => {
    panesRef.current = change(panesRef.current);
    setPanes(panesRef.current);
  }, []);
  const paneAreaRef = useRef<HTMLElement>(null);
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
    docId: DocumentId;
    entry: DiffEntry | null;
    tombstone: TombstoneRecord | null;
  } | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<{
    doc: DocumentSummary;
    returnFocus: HTMLElement | null;
  } | null>(null);
  const [digestCommand, setDigestCommand] = useState<(DigestCommand & { paneId: PaneId }) | null>(
    null
  );
  const [sidebarCollapsed, toggleSidebar] = useSidebarCollapsed();
  const [sidebarWidth, setSidebarWidth] = usePanelWidth(SIDEBAR_PANEL);
  const [drawerWidth, setDrawerWidth] = usePanelWidth(DRAWER_PANEL);
  const { pinned: pinnedDocIds, togglePin, unpin } = usePinnedDocuments();
  const [isMaximized, setIsMaximized] = useState(false);
  const [errorBanner, setErrorBanner] = useState<IpcError | null>(null);
  const [editorCommand, setEditorCommand] = useState<EditorCommand | null>(null);
  const editorCommandSeqRef = useRef(0);

  const unmountedRef = useRef(false);
  const refreshSeqRef = useRef(0);
  const paneChangesRef = useRef<PaneChange[]>([]);
  const pendingEditsRef = useRef<Map<string, PendingNodeEdit>>(new Map());
  /** Bumped by full refreshes and saved bodies: an outline fetched across one is stale. */
  const treeEpochRef = useRef(0);
  const liveRefreshTreesRef = useRef<() => void>(() => {});
  const renameSeqRef = useRef<Map<string, number>>(new Map());
  /** Per document: the read that picks up its next auto-commit. */
  const reconcilesRef = useRef<Map<DocumentId, { timer: number }>>(new Map());
  const previewModalAppliedRef = useRef(false);
  const previewExpandedDocsRef = useRef<Set<DocumentId>>(new Set());
  const modalReturnFocusRef = useRef<HTMLElement | null>(null);
  /** Documents removed from this computer: late saves for them fail quietly. */
  const deletedDocIdsRef = useRef<Set<DocumentId>>(new Set());

  /** For one document, or all of them before a full refresh. */
  const cancelReconcile = useCallback((docId?: DocumentId) => {
    for (const [id, { timer }] of reconcilesRef.current) {
      if (docId !== undefined && id !== docId) continue;
      window.clearTimeout(timer);
      reconcilesRef.current.delete(id);
    }
  }, []);

  useEffect(() => {
    unmountedRef.current = false;
    return () => {
      unmountedRef.current = true;
      cancelReconcile();
    };
  }, [cancelReconcile]);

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

  /**
   * Reads everything on screen again. `change` is applied to the panes together
   * with what was read, so a pane never shows a document before its content is
   * here. It is kept if a newer refresh overtakes this one, which then applies it.
   */
  const refreshWorkspace = useCallback(
    async (change?: PaneChange) => {
      cancelReconcile();
      const seq = ++refreshSeqRef.current;
      treeEpochRef.current += 1;
      if (change) paneChangesRef.current.push(change);
      try {
        const nextSnapshot = await weftClient.getWorkspaceSnapshot();
        const active = nextSnapshot.active_doc_id;
        const wanted = new Set(openDocuments(panesRef.current));
        for (const { docId } of paneChangesRef.current) if (docId) wanted.add(docId);
        // The snapshot has the document opened last; the others are read beside it.
        if (active) wanted.delete(active);
        const [nextDocs, others] = await Promise.all([
          nextSnapshot.local_profile ? weftClient.listDocuments() : [],
          Promise.all(
            [...wanted].map(async (docId) => {
              // One that cannot be read now keeps what it shows; one that is gone
              // is not in the list either, and is dropped below.
              const view = await weftClient.getDocumentView(docId).catch(() => null);
              return [docId, view] as const;
            })
          ),
        ]);
        if (unmountedRef.current || refreshSeqRef.current !== seq) return;

        treeEpochRef.current += 1;
        const read: Record<DocumentId, DocumentView> = {};
        for (const [docId, view] of others) if (view) read[docId] = view;
        const activeView = viewOf(nextSnapshot);
        if (active && activeView) read[active] = activeView;

        const changes = paneChangesRef.current.splice(0);
        setSnapshot(nextSnapshot);
        setDocuments(nextDocs);
        updatePanes((current) => {
          const listed = new Set(nextDocs.map((d) => d.doc_id));
          const gone = (docId: DocumentId) => wanted.has(docId) && !listed.has(docId);
          let next = keepDocuments(current, (docId) => !gone(docId), active);
          for (const { apply } of changes) next = apply(next, active);
          // An empty workspace shows whatever is open.
          if (active && focusedPane(next).docId === null) {
            next = showDocument(next, next.focused, { docId: active, nodeId: null });
          }
          for (const [docId, view] of Object.entries(read)) {
            next = settleDocument(next, docId, view.projected_tree);
          }
          return next;
        });
        updateViews((current) => {
          const next: Record<DocumentId, DocumentView> = {};
          for (const docId of openDocuments(panesRef.current)) {
            const view = read[docId] ?? current[docId];
            if (view) next[docId] = view;
          }
          return next;
        });
        // A live change that landed while this was loading would be stepped over.
        liveRefreshTreesRef.current();
      } catch (err) {
        if (change) paneChangesRef.current = paneChangesRef.current.filter((c) => c !== change);
        throw err;
      }
    },
    [cancelReconcile, updatePanes, updateViews]
  );

  /** Shows the document the backend has just opened (a new, imported or joined one). */
  const refreshAndShowActive = useCallback(
    () =>
      refreshWorkspace({
        docId: null,
        apply: (ws, active) =>
          active ? showDocument(ws, ws.focused, { docId: active, nodeId: null }) : ws,
      }),
    [refreshWorkspace]
  );

  useEffect(() => {
    void (async () => {
      // The panes of the last session: their documents are opened again first,
      // the focused one last, so checkpoints start from this session.
      if (storedPanes) {
        const focused = focusedPane(storedPanes).docId;
        const ids = openDocuments(storedPanes).filter((docId) => docId !== focused);
        for (const docId of focused ? [...ids, focused] : ids) {
          // One that was deleted is dropped by the refresh.
          await weftClient.openDocument(docId).catch(() => {});
        }
      }
      await refreshWorkspace();
    })().catch((err) => {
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
  }, [refreshWorkspace, storedPanes]);

  // Kept for the next launch, once there is something to keep.
  const loaded = snapshot !== null;
  useEffect(() => {
    if (loaded) writeStoredPanes(panes);
  }, [loaded, panes]);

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

  const focused = focusedPane(panes);
  const focusedView = focused.docId ? (views[focused.docId] ?? null) : null;
  const activeDocId = focusedView ? focused.docId : null;
  const focusedPlace = placeOf(focused);
  const openDocIds = useMemo(() => openDocuments(panes), [panes]);

  const scheduleAutoCommitReconcile = useCallback(
    (docId: DocumentId) => {
      cancelReconcile(docId);
      const reconcile = {
        timer: window.setTimeout(() => {
          void (async () => {
            try {
              const view = await weftClient.getDocumentView(docId);
              if (
                unmountedRef.current ||
                !view ||
                reconcilesRef.current.get(docId) !== reconcile
              ) {
                return;
              }
              for (const entry of pendingEditsRef.current.values()) {
                if (entry.docId === docId && (entry.inFlight || entry.waiters.length > 0)) return;
              }
              treeEpochRef.current += 1;
              updateView(docId, () => view);
              liveRefreshTreesRef.current();
            } catch {
              // Background reconciliation errors do not clobber active editor state.
            }
          })();
        }, AUTO_COMMIT_RECONCILE_DELAY_MS),
      };
      reconcilesRef.current.set(docId, reconcile);
    },
    [cancelReconcile, updateView]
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
      const docId = snapshot.active_doc_id;
      const tombMap = snapshot.projected_tree?.tombstones ?? {};
      const tombRecord = tombEntry
        ? (tombMap[tombEntry.node_id] ?? null)
        : (Object.values(tombMap)[0] ?? null);
      if (docId && (tombEntry || tombRecord)) {
        setTombstoneInspect({ docId, entry: tombEntry, tombstone: tombRecord });
      }
    }
  }, [snapshot]);

  useEffect(() => {
    if (isTauriRuntime() || typeof window === "undefined" || !focused.docId || !focusedView) return;
    const expandParam = new URLSearchParams(window.location.search).get("expand");
    if (expandParam !== "all") return;
    if (previewExpandedDocsRef.current.has(focused.docId)) return;
    previewExpandedDocsRef.current.add(focused.docId);
    updatePanes((ws) =>
      changeExpanded(ws, focused.id, (expanded) => {
        for (const id of collectBranchIds(focusedView.projected_tree, null)) expanded.add(id);
      })
    );
  }, [focused.docId, focused.id, focusedView, updatePanes]);

  const studyMode: StudyMode = snapshot?.study_mode ?? "Review";

  const focusedDigest = focusedView?.review_digest ?? null;
  const facetsByNodeId = useMemo(() => {
    if (studyMode !== "Review" || !focusedDigest) return NO_FACETS;
    const map = new Map<NodeId, SemanticFacet[]>();
    for (const entry of focusedDigest.entries) {
      if (!entry.is_tombstoned && entry.facets.length > 0) {
        map.set(entry.node_id, entry.facets);
      }
    }
    return map;
  }, [studyMode, focusedDigest]);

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
    await refreshAndShowActive();
  }

  /** Opens a document, then changes the panes once its content is here. */
  async function openThen(docId: DocumentId, apply: PaneChange["apply"]) {
    try {
      await weftClient.openDocument(docId);
      await refreshWorkspace({ docId, apply });
    } catch (err) {
      reportError(err);
    }
  }

  function handleOpenDocument(
    docId: DocumentId,
    paneId: PaneId = panesRef.current.focused
  ): Promise<void> {
    return openThen(docId, (ws) => showDocument(ws, paneId, { docId, nodeId: null }));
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
   * Removes a document from this computer only (`FR-034`). Panes showing it
   * close; when that would leave none, the last one lands on the next document
   * below, else the one above, else the empty state. Focus moves to that row (or
   * to New document when none is left).
   */
  async function handleDeleteDocument(docId: DocumentId) {
    // The neighbour is the row below in the sidebar as shown: pinned first.
    const { pinnedDocs, otherDocs } = splitPinnedDocuments(documents, pinnedDocIds);
    const shown = [...pinnedDocs, ...otherDocs];
    const index = shown.findIndex((d) => d.doc_id === docId);
    const neighbor = index === -1 ? null : (shown[index + 1] ?? shown[index - 1] ?? null);

    deletedDocIdsRef.current.add(docId);
    try {
      await weftClient.deleteDocument(docId);
    } catch (err) {
      deletedDocIdsRef.current.delete(docId);
      throw err;
    }
    unpin(docId);

    for (const [key, entry] of pendingEditsRef.current) {
      if (entry.docId === docId && !entry.inFlight) pendingEditsRef.current.delete(key);
    }
    setDeleteTarget(null);

    try {
      // Panes on other documents stay; the last one moves on to the neighbour.
      const open = openDocuments(panesRef.current);
      const wasOnlyOne = open.length === 1 && open[0] === docId;
      const instead = wasOnlyOne ? (neighbor?.doc_id ?? null) : null;
      if (instead) await weftClient.openDocument(instead);
      await refreshWorkspace({
        docId: instead,
        apply: (ws) => keepDocuments(ws, (id) => id !== docId, instead),
      });
    } catch (err) {
      reportError(err);
    }
    focusDocumentRowSoon(neighbor?.doc_id ?? null);
  }

  async function handleAddNode(
    paneId: PaneId,
    docId: DocumentId,
    parentId: NodeId | null,
    title: string,
    afterSibling: NodeId | null = null
  ) {
    const newNodeId = await weftClient.addNode({ docId, parentId, title, body: "", afterSibling });
    await refreshWorkspace({
      docId: null,
      apply: (ws) => {
        if (ws.panes[paneId]?.docId !== docId) return ws;
        const selected = selectSection(ws, paneId, newNodeId);
        return parentId
          ? changeExpanded(selected, paneId, (expanded) => expanded.add(parentId))
          : selected;
      },
    });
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

        if (viewsRef.current[docId]?.projected_tree.nodes[nodeId]) {
          updateView(docId, (view) => {
            const node = view.projected_tree.nodes[nodeId];
            return {
              ...view,
              projected_tree: {
                ...view.projected_tree,
                has_uncommitted_ops: true,
                nodes: {
                  ...view.projected_tree.nodes,
                  // What weft-core now holds: plain stays plain until formatted; with
                  // collaborators' concurrent changes merged in (`FR-044`).
                  [nodeId]: {
                    ...node,
                    ...projectWrite(!!node.body_blocks, merged ?? blocksToSend),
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

  /**
   * Saves are queued per pane as well as per section: two panes can hold the
   * same section open, and each save is merged against what its own editor
   * started from.
   */
  function handleEditBody(
    paneId: PaneId,
    docId: DocumentId,
    nodeId: NodeId,
    blocks: BodyBlock[],
    base: BodyBlock[] | null = null
  ): Promise<void> {
    cancelReconcile(docId);
    const key = `${paneId}:${docId}:${nodeId}`;
    let entry = pendingEditsRef.current.get(key);
    if (!entry) {
      entry = {
        docId,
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
      void drainPendingBodyEdits(docId, nodeId, key);
    });
  }

  async function handleRenameNode(docId: DocumentId, nodeId: NodeId, title: string) {
    const key = `${docId}:${nodeId}`;
    const seq = (renameSeqRef.current.get(key) ?? 0) + 1;
    renameSeqRef.current.set(key, seq);
    try {
      await weftClient.renameNode(docId, nodeId, title);
      if (
        unmountedRef.current ||
        renameSeqRef.current.get(key) !== seq ||
        !openDocuments(panesRef.current).includes(docId)
      ) {
        return;
      }
      await refreshWorkspace();
    } catch (err) {
      if (!deletedDocIdsRef.current.has(docId)) {
        reportError(err);
      }
      throw err;
    }
  }

  async function handleDeleteSubtree(docId: DocumentId, nodeId: NodeId) {
    try {
      await weftClient.deleteNodeSubtree(docId, nodeId);
      await refreshWorkspace();
    } catch (err) {
      reportError(err);
    }
  }

  async function handleMoveNode(
    paneId: PaneId,
    docId: DocumentId,
    nodeId: NodeId,
    newParent: NodeId | null
  ) {
    try {
      await weftClient.moveNode({ docId, nodeId, newParent, afterSibling: null });
      if (newParent && panesRef.current.panes[paneId]?.docId === docId) {
        updatePanes((ws) => changeExpanded(ws, paneId, (expanded) => expanded.add(newParent)));
      }
      await refreshWorkspace();
    } catch (err) {
      reportError(err);
    }
  }

  async function handleReorderNode(
    docId: DocumentId,
    nodeId: NodeId,
    prevSibling: NodeId | null,
    nextSibling: NodeId | null
  ) {
    try {
      await weftClient.reorderNode({ docId, nodeId, prevSibling, nextSibling });
      await refreshWorkspace();
    } catch (err) {
      reportError(err);
    }
  }

  async function handleAddRationaleCheckpoint(docId: DocumentId, note: string) {
    await weftClient.addRationaleCheckpoint({
      docId,
      startHeads: viewsRef.current[docId]?.checkpoint_baseline_heads ?? null,
      endHeads: null,
      note,
    });
    await refreshWorkspace();
  }

  /** Selects a section and opens the outline down to it. */
  function handleRevealSection(paneId: PaneId, nodeId: NodeId) {
    updatePanes((ws) => {
      const docId = ws.panes[paneId]?.docId;
      const tree = docId ? viewsRef.current[docId]?.projected_tree : undefined;
      return selectSection(ws, paneId, nodeId, tree ?? null);
    });
  }

  // ---- Live collaboration (Stage 6f) ----

  const liveSync = useLiveSync(
    {
      openDocIds,
      focusedDocId: activeDocId,
      studyMode: snapshot?.study_mode ?? null,
      enabled: Boolean(snapshot?.local_profile),
    },
    {
    applyTree: (docId, tree) => {
      updateView(docId, (view) => ({ ...view, projected_tree: tree }));
      updatePanes((ws) => settleDocument(ws, docId, tree));
    },
    applyDigest: (docId, digest) => {
      updateView(docId, (view) => ({ ...view, review_digest: digest }));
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
  liveRefreshTreesRef.current = liveSync.refreshTrees;

  // Where this user is, for the room.
  useEffect(() => {
    localPresence.selectSection(focusedPlace.selected);
  }, [activeDocId, focusedPlace.selected]);

  /** Choosing a section yourself stops following. */
  function handleSelectSection(paneId: PaneId, nodeId: NodeId) {
    const docId = panesRef.current.panes[paneId]?.docId ?? null;
    const followed = followedIn(liveStore.get(), docId, paneId);
    if (followed && followed.node_id !== nodeId) setFollowing(null);
    updatePanes((ws) => selectSection(ws, paneId, nodeId));
  }

  /** Back and Forward in the focused pane, over places that still exist. */
  const placeExists = (place: PaneLocation) => {
    const tree = views[place.docId]?.projected_tree;
    return (
      documents.some((d) => d.doc_id === place.docId) &&
      (!tree || place.nodeId === null || Boolean(tree.nodes[place.nodeId]))
    );
  };
  const backStep = step(focused.history, -1, placeExists);
  const forwardStep = step(focused.history, 1, placeExists);

  function travel(target: ReturnType<typeof step>) {
    if (!target) return;
    const { history, place } = target;
    const paneId = focused.id;
    setFollowing(null);
    if (place.docId !== focused.docId) {
      void openThen(place.docId, (ws) => setPlaceFromHistory(ws, paneId, history, place));
      return;
    }
    updatePanes((ws) => setPlaceFromHistory(ws, paneId, history, place));
    if (place.nodeId) handleRevealSection(paneId, place.nodeId);
  }

  // ---- Panes ----

  /** A pane beside `target` on that side, if it is usable there; `null` if not. */
  function trySplit(ws: PaneWorkspace, target: PaneId, side: PaneSide, open: PaneTarget) {
    const next = splitPane(ws, target, side, open);
    return next !== ws && fits(ws.layout, next.layout, areaSize(paneAreaRef.current)) ? next : null;
  }

  const canSplit = (target: PaneId, side: PaneSide) =>
    trySplit(panesRef.current, target, side, { docId: "", nodeId: null }) !== null;

  /** Moves the keyboard into a pane: its text, or the pane itself. */
  function moveFocusTo(paneId: PaneId) {
    window.setTimeout(() => {
      const pane = paneAreaRef.current?.querySelector<HTMLElement>(`[data-pane-id="${paneId}"]`);
      const text = pane?.querySelector<HTMLElement>('[contenteditable="true"]');
      (text ?? pane)?.focus({ preventScroll: true });
    }, 0);
  }

  /** Whether the keyboard is in the editor area, so it should follow a pane. */
  const focusIsInPanes = () => Boolean(paneAreaRef.current?.contains(document.activeElement));

  /** A second view of what a pane shows, beside it. */
  function handleSplitPane(paneId: PaneId, side: PaneSide) {
    const pane = panesRef.current.panes[paneId];
    if (!pane?.docId) return;
    const next = trySplit(panesRef.current, paneId, side, {
      docId: pane.docId,
      nodeId: placeOf(pane).selected,
    });
    if (!next) {
      announce(
        paneIds(panesRef.current.layout).length >= MAX_PANES
          ? "Four panes are open. Close one to split again."
          : "There is no room for another pane."
      );
      return;
    }
    const follow = focusIsInPanes();
    updatePanes(() => next);
    if (follow) moveFocusTo(next.focused);
    announce(`Split. ${paneIds(next.layout).length} panes.`);
  }

  function handleClosePane(paneId: PaneId) {
    const ws = panesRef.current;
    if (paneIds(ws.layout).length < 2) return;
    // A title being edited is saved when its field is left, which removing it skips.
    const active = document.activeElement;
    const inside =
      active instanceof HTMLElement && active.closest("[data-pane-id]")?.getAttribute("data-pane-id") === paneId;
    if (inside) active.blur();
    if (liveStore.get().following?.paneId === paneId) setFollowing(null);
    updatePanes((current) => closePane(current, paneId));
    if (inside) moveFocusTo(panesRef.current.focused);
    const left = paneIds(panesRef.current.layout).length;
    announce(`Pane closed. ${left} ${left === 1 ? "pane" : "panes"} left.`);
  }

  function handleCloseOtherPanes(paneId: PaneId) {
    if (document.activeElement instanceof HTMLElement && focusIsInPanes()) {
      document.activeElement.blur();
      moveFocusTo(paneId);
    }
    updatePanes((ws) => closeOtherPanes(ws, paneId));
    announce("Other panes closed.");
  }

  function handleReopenPane() {
    const target = lastClosed(panesRef.current);
    if (!target) return;
    const follow = focusIsInPanes();
    void openThen(target.docId, reopenPane).then(() => {
      if (follow) moveFocusTo(panesRef.current.focused);
      announce("Pane reopened.");
    });
  }

  /**
   * Changes the panes to show a document or section: at once when the document
   * is on screen already, else when its content is here.
   */
  async function openInPanes(target: PaneTarget, apply: (ws: PaneWorkspace) => PaneWorkspace) {
    const view = viewsRef.current[target.docId];
    if (!view) return openThen(target.docId, apply);
    updatePanes((ws) => settleDocument(apply(ws), target.docId, view.projected_tree));
  }

  /** Another pane that shows this already: for a section, with it selected. */
  function paneAlreadyOn({ docId, nodeId }: PaneTarget): PaneId | null {
    const ws = panesRef.current;
    const isOn = (id: PaneId) =>
      ws.panes[id].docId === docId && (nodeId === null || placeOf(ws.panes[id]).selected === nodeId);
    return paneIds(ws.layout).find((id) => id !== ws.focused && isOn(id)) ?? null;
  }

  /** The focused pane split along its longer side, else the other way. */
  function splitBesideFocused(ws: PaneWorkspace, target: PaneTarget): PaneWorkspace | null {
    const area = areaSize(paneAreaRef.current);
    const rect = layoutRects(ws.layout).panes.get(ws.focused);
    const tall = rect !== undefined && rect.height * area.height > rect.width * area.width;
    const [first, second]: PaneSide[] = tall ? ["bottom", "right"] : ["right", "bottom"];
    return trySplit(ws, ws.focused, first, target) ?? trySplit(ws, ws.focused, second, target);
  }

  function splitEntry(target: PaneTarget): MenuEntry {
    return buildOpenInSplit({
      alreadyOpen: paneAlreadyOn(target) !== null,
      possible: splitBesideFocused(panesRef.current, target) !== null,
      paneCount: paneIds(panesRef.current.layout).length,
      // The keyboard stays on the row, to open more from there.
      onSelect: () => {
        const shown = paneAlreadyOn(target);
        if (shown) {
          updatePanes((ws) => focusPane(ws, shown));
          paneAreaRef.current
            ?.querySelector(`[data-pane-id="${shown}"]`)
            ?.setAttribute("data-flash", "");
          announce("Already open. Its pane is now the active one.");
          return;
        }
        void openInPanes(target, (ws) => splitBesideFocused(ws, target) ?? ws).then(() =>
          announce(`Opened in split view. ${paneIds(panesRef.current.layout).length} panes.`)
        );
      },
    });
  }

  /** What dropping something on a pane, or on one side of it, does. */
  function planDrop(source: DragSource, paneId: PaneId, region: DropRegion): DropPlan | null {
    const ws = panesRef.current;
    const here = layoutRects(ws.layout).panes.get(paneId);
    if (!here) return null;

    if (source.kind === "pane") {
      const moved = source.paneId;
      if (moved === paneId) return null;
      const next = movePane(ws, moved, paneId, region);
      if (!fits(ws.layout, next.layout, areaSize(paneAreaRef.current))) return null;
      return {
        rect: layoutRects(next.layout).panes.get(moved) ?? here,
        label: region === "center" ? "Swap" : "Move here",
        commit: () => {
          updatePanes((current) => movePane(current, moved, paneId, region));
          moveFocusTo(moved);
          announce(region === "center" ? "Panes swapped." : "Pane moved.");
        },
      };
    }

    const { target } = source;
    const open = (apply: (ws: PaneWorkspace) => PaneWorkspace, done: () => string) => () => {
      void openInPanes(target, apply).then(() => {
        moveFocusTo(panesRef.current.focused);
        announce(done());
      });
    };
    if (region === "center") {
      return {
        rect: here,
        label: "Open here",
        commit: open(
          (current) => focusPane(showDocument(current, paneId, target), paneId),
          () => `Opened ${source.title}.`
        ),
      };
    }
    const next = trySplit(ws, paneId, region, target);
    if (!next) return null;
    return {
      rect: layoutRects(next.layout).panes.get(next.focused) ?? here,
      label: "Split",
      commit: open(
        (current) => trySplit(current, paneId, region, target) ?? current,
        () => `Opened ${source.title} in split view. ${paneIds(panesRef.current.layout).length} panes.`
      ),
    };
  }

  const paneDrag = usePaneDrag({
    areaRef: paneAreaRef,
    getLayout: () => panesRef.current.layout,
    plan: planDrop,
  });

  function paneMenu(paneId: PaneId): MenuEntry[] {
    const { layout } = panesRef.current;
    return buildPaneMenu({
      paneCount: paneIds(layout).length,
      canSplit: (side) => canSplit(paneId, side),
      hasNeighbour: (side) => neighbourOf(layout, paneId, side) !== null,
      canReopen: lastClosed(panesRef.current) !== null,
      onSplit: (side) => handleSplitPane(paneId, side),
      onMove: (side) => {
        const neighbour = neighbourOf(panesRef.current.layout, paneId, side);
        if (neighbour) updatePanes((ws) => movePane(ws, paneId, neighbour, "center"));
      },
      onReopen: handleReopenPane,
      onClose: () => handleClosePane(paneId),
      onCloseOthers: () => handleCloseOtherPanes(paneId),
    });
  }

  function commandDigest(paneId: PaneId, kind: DigestCommand["kind"]) {
    setDigestCommand((last) => ({ paneId, kind, nonce: (last?.nonce ?? 0) + 1 }));
  }

  // Shell shortcuts. Read through a ref, so the listener is added once.
  const shellKeysRef = useRef<(event: KeyboardEvent) => void>(() => {});
  shellKeysRef.current = (event) => {
    if (workspaceInert) return;
    const order = paneIds(panes.layout);
    const shortcuts: Array<[string, () => void]> = [
      [SIDEBAR_SHORTCUT, toggleSidebar],
      [DIGEST_SHORTCUT, () => commandDigest(panes.focused, "toggle")],
      [BACK_SHORTCUT, () => travel(backStep)],
      [FORWARD_SHORTCUT, () => travel(forwardStep)],
      [SPLIT_RIGHT_SHORTCUT, () => handleSplitPane(panes.focused, "right")],
      [SPLIT_DOWN_SHORTCUT, () => handleSplitPane(panes.focused, "bottom")],
      [CLOSE_PANE_SHORTCUT, () => handleClosePane(panes.focused)],
      [REOPEN_PANE_SHORTCUT, handleReopenPane],
      ...(order.length > 1
        ? order.map((id, index): [string, () => void] => [
            `mod+${index + 1}`,
            () => {
              updatePanes((ws) => focusPane(ws, id));
              moveFocusTo(id);
            },
          ])
        : []),
    ];
    const match = shortcuts.find(([keys]) => matchesShortcut(event, keys));
    if (!match) return;
    event.preventDefault();
    match[1]();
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
    await refreshAndShowActive().catch(reportError);
  }

  const handleInspectTombstone = useCallback(
    (docId: DocumentId, entry: DiffEntry, tombstone: TombstoneRecord | null) => {
      modalReturnFocusRef.current =
        document.activeElement instanceof HTMLElement
          ? document.activeElement
          : null;
      setTombstoneInspect({ docId, entry, tombstone });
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

  function handleSetBranchExpanded(paneId: PaneId, rootId: NodeId | null, expanded: boolean) {
    updatePanes((ws) => {
      const docId = ws.panes[paneId]?.docId;
      const tree = docId ? viewsRef.current[docId]?.projected_tree : undefined;
      if (!tree) return ws;
      return changeExpanded(ws, paneId, (open) => {
        if (expanded) {
          for (const id of collectBranchIds(tree, rootId)) open.add(id);
        } else if (rootId) {
          for (const id of collectSubtreeIds(tree, rootId)) open.delete(id);
        } else {
          open.clear();
        }
      });
    });
  }

  function runEditorCommand(paneId: PaneId, kind: EditorCommandKind, nodeId: NodeId) {
    updatePanes((ws) => selectSection(ws, paneId, nodeId));
    editorCommandSeqRef.current += 1;
    setEditorCommand({ paneId, kind, nodeId, nonce: editorCommandSeqRef.current });
  }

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
      await refreshAndShowActive();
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

  const paneActions: PaneActions = useStableActions({
    focusPane: (paneId) => updatePanes((ws) => focusPane(ws, paneId)),
    closePane: handleClosePane,
    getPaneMenu: paneMenu,
    dragPane: (paneId, event) => {
      const { docId } = panesRef.current.panes[paneId];
      const title = documents.find((d) => d.doc_id === docId)?.title ?? "Empty pane";
      paneDrag.begin(event, { kind: "pane", paneId, title });
    },
    // A header along the window's top edge stands in for its title bar.
    getHeaderMenu: (paneId) => {
      const { docId } = panesRef.current.panes[paneId];
      return docId
        ? [...paneMenu(paneId), { kind: "separator", id: "sep-window" }, ...getWindowMenu()]
        : getWindowMenu();
    },
    setDigestOpen: (paneId, open) => updatePanes((ws) => setDigestOpen(ws, paneId, open)),
    setDigestWidth: setDrawerWidth,
    selectSection: handleSelectSection,
    revealSection: handleRevealSection,
    setBranchExpanded: handleSetBranchExpanded,
    runEditorCommand,
    editorCommandHandled: (nonce) =>
      setEditorCommand((current) => (current?.nonce === nonce ? null : current)),
    addNode: handleAddNode,
    editBody: handleEditBody,
    renameNode: handleRenameNode,
    deleteSubtree: handleDeleteSubtree,
    moveNode: handleMoveNode,
    reorderNode: handleReorderNode,
    addCheckpoint: handleAddRationaleCheckpoint,
    createDocument: handleCreateDocument,
    importArchive: handleImportWeft,
    inspectTombstone: handleInspectTombstone,
    markReviewed: handleMarkReviewed,
    refreshDigest: handleRefreshDigest,
    goLive: (docId) => void handleGoLive(docId),
    showInvite: (docId) => void handleShowInvite(docId),
    stopLive: (docId) => void handleStopLive(docId),
  });

  const paneCount = paneIds(panes.layout).length;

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
      <LiveAnnouncer />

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
          projectedTree={focusedView?.projected_tree ?? null}
          selectedNodeId={focusedPlace.selected}
          expandedNodeIds={focusedPlace.expanded}
          onToggleExpandNode={(nodeId) =>
            updatePanes((ws) =>
              changeExpanded(ws, focused.id, (expanded) => {
                if (!expanded.delete(nodeId)) expanded.add(nodeId);
              })
            )
          }
          onSetExpandNode={(nodeId, open) =>
            updatePanes((ws) =>
              changeExpanded(ws, focused.id, (expanded) => {
                if (open) expanded.add(nodeId);
                else expanded.delete(nodeId);
              })
            )
          }
          onSelectNode={(nodeId) => handleSelectSection(focused.id, nodeId)}
          onCreateDocument={handleCreateDocument}
          onOpenDocument={(docId) => handleOpenDocument(docId)}
          onRenameDocument={handleRenameDocument}
          onRequestDeleteDocument={handleRequestDeleteDocument}
          onAddRootNode={async (title) => {
            if (activeDocId) await handleAddNode(focused.id, activeDocId, null, title);
          }}
          onExportWeft={handleExportWeft}
          onImportWeft={handleImportWeft}
          onOpenLanSync={handleOpenLanSync}
          onJoinLive={handleOpenJoin}
          onGoLive={(docId) => void handleGoLive(docId)}
          onShowInvite={(docId) => void handleShowInvite(docId)}
          onStopLive={(docId) => void handleStopLive(docId)}
          canGoLive={Boolean(snapshot?.local_profile)}
          getSplitEntry={splitEntry}
          onDragRow={(event, target, title) =>
            paneDrag.begin(event, { kind: "open", target, title })
          }
          sectionMenuActions={{
            ...sectionActionsFor(paneActions, focused.id, focusedView, activeDocId),
            openInSplit: (nodeId) => splitEntry({ docId: activeDocId ?? "", nodeId }),
          }}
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

        <PaneArea
          areaRef={paneAreaRef}
          layout={panes.layout}
          onResize={(splitId, ratio) => updatePanes((ws) => resizeSplit(ws, splitId, ratio))}
          renderPane={(id, rect) => {
            const pane = panes.panes[id];
            return (
              <WorkspacePane
                key={id}
                pane={pane}
                view={pane.docId ? (views[pane.docId] ?? null) : null}
                docTitle={documents.find((d) => d.doc_id === pane.docId)?.title ?? null}
                rect={rect}
                split={paneCount > 1}
                focused={id === panes.focused}
                inert={workspaceInert}
                studyMode={studyMode}
                loading={snapshot === null || (pane.docId !== null && !views[pane.docId])}
                hasProfile={Boolean(snapshot?.local_profile)}
                hasDocuments={documents.length > 0}
                digestWidth={drawerWidth}
                digestCommand={digestCommand?.paneId === id ? digestCommand : null}
                editorCommand={editorCommand?.paneId === id ? editorCommand : null}
                actions={paneActions}
              />
            );
          }}
        >
          {paneDrag.source && (
            <PaneDropLayer source={paneDrag.source} layout={panes.layout} refs={paneDrag.refs} />
          )}
        </PaneArea>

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
            onWorkspaceChanged={() => refreshWorkspace()}
            onOpenDocument={(docId) => handleOpenDocument(docId)}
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
        openDocIds={openDocIds}
        titleOf={(docId) => documents.find((d) => d.doc_id === docId)?.title ?? null}
        onOpenDigest={
          studyMode === "Review"
            ? (docId) => {
                const paneId = paneShowing(panesRef.current, docId);
                if (!paneId) return;
                updatePanes((ws) => focusPane(ws, paneId));
                commandDigest(paneId, "show");
              }
            : undefined
        }
      />

      <Presence value={tombstoneInspect}>
        {(inspect) => (
          <TombstoneModal
            entry={inspect.entry}
            tombstone={inspect.tombstone}
            tree={views[inspect.docId]?.projected_tree ?? null}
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
