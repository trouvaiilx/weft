import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import { flushSync } from "react-dom";
import { isTauriRuntime, weftClient } from "./api/weftClient";
import { blockBrowserShortcuts } from "./browserKeys";
import { ContextMenuProvider, isMacPlatform } from "./components/ContextMenu";
import { DeleteDocumentDialog } from "./components/DeleteDocumentDialog";
import { FirstRunProfileModal } from "./components/FirstRunProfileModal";
import { LanSyncModal } from "./components/LanSyncModal";
import { Presence } from "./components/Presence";
import {
  SettingsDialog,
  type SettingsPage,
  type SettingsSectionId,
} from "./components/SettingsDialog";
import { LiveAnnouncer, announce, explain } from "./components/LiveAnnouncer";
import {
  DRAWER_PANEL,
  PanelResizer,
  SIDEBAR_PANEL,
  usePanelWidth,
  useSidebarCollapsed,
} from "./components/PanelResizer";
import {
  WorkspaceAlerts,
  useUnreadableCount,
  useUnsavedDocuments,
} from "./components/WorkspaceAlerts";
import { useWaitingFiles } from "./openedFiles";
import { useUpdates } from "./updates";
import { TombstoneModal } from "./components/TombstoneModal";
import { UpdateDialog } from "./components/UpdateDialog";
import { TruncationTooltip } from "./components/TruncationTooltip";
import { WindowControls, buildWindowMenu } from "./components/WindowControls";
import { WorkspaceSidebar } from "./components/WorkspaceSidebar";
import { CodeExpiredDialog, InviteDialog, JoinLiveDialog } from "./live/LiveDialogs";
import { LiveNotices } from "./live/LiveUi";
import { followedIn, liveStore, pushNotice, roomOf, setFollowing, useLive } from "./live/liveStore";
import { localPresence } from "./live/presence";
import { useLiveSync } from "./live/useLiveSync";
import { useRecentDocuments } from "./home/recentDocuments";
import { splitPinnedDocuments, usePinnedDocuments } from "./pinnedDocuments";
import { ZoomIndicator, usePageZoom } from "./components/ZoomIndicator";
import type { EditorCommandKind } from "./components/sectionMenu";
import { outlineOrder } from "./find";
import { collectBranchIds, collectSubtreeIds } from "./outline";
import type { DigestCommand } from "./panes/EditorPane";
import { PaneArea } from "./panes/PaneArea";
import { WorkspacePane, sectionActionsFor, type PaneActions } from "./panes/WorkspacePane";
import { resume, step, type PaneLocation } from "./panes/history";
import { PaneDropLayer } from "./panes/PaneDropLayer";
import { paneIds, type PaneId } from "./panes/layout";
import { usePaneCommands } from "./panes/usePaneCommands";
import {
  changeExpanded,
  focusPane,
  focusedPane,
  goHome,
  keepDocuments,
  launchWorkspace,
  openDocuments,
  paneShowing,
  placeOf,
  readStoredPanes,
  resizeSplit,
  selectSection,
  setDigestOpen,
  setPlaceFromHistory,
  settleDocument,
  showDocument,
  writeStoredPanes,
  type PaneWorkspace,
} from "./panes/workspace";
import { stepZoom, useDisplayPreferences } from "./preferences";
import {
  ADD_SECTION_SHORTCUT,
  BACK_SHORTCUT,
  CLOSE_PANE_SHORTCUT,
  DIGEST_SHORTCUT,
  FORWARD_SHORTCUT,
  FULL_SCREEN_SHORTCUT,
  IMPORT_SHORTCUT,
  NEW_DOCUMENT_SHORTCUT,
  NEXT_SECTION_SHORTCUT,
  PREVIOUS_SECTION_SHORTCUT,
  REOPEN_PANE_SHORTCUT,
  SETTINGS_SHORTCUT,
  SHORTCUTS_SHORTCUT,
  SIDEBAR_SHORTCUT,
  SPLIT_DOWN_SHORTCUT,
  SPLIT_RIGHT_SHORTCUT,
  matchesShortcut,
} from "./shortcuts";
import { runDropletTransition, type DropletOrigin } from "./themeTransition";
import { projectWrite } from "./richText";
import { WindowDragProvider, useAppWindow } from "./useAppWindow";
import { useStableActions } from "./useStableActions";
import type {
  BodyBlock,
  ClashChoice,
  DiffEntry,
  DocumentId,
  DocumentSummary,
  DocumentView,
  IpcError,
  NodeId,
  OpenedFiles,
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

/** A change to the panes that waits for the documents it needs. */
interface PaneChange {
  docIds: readonly DocumentId[];
  /** `active` is the document the backend opened last. */
  apply: (panes: PaneWorkspace, active: DocumentId | null) => PaneWorkspace;
}

/**
 * What one pane's editor has saved of a section, and what it still has to save. It stays when
 * everything is saved: the editor starts over from the saved body only when it is redrawn, and
 * a key pressed before that must be merged against what was saved last, or the words saved just
 * now would go in a second time.
 */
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
  /** The panes of the last session, until they are brought back. */
  const [lastSession, setLastSession] = useState(readStoredPanes);
  /** Which panes there are, and where each one is (see panes/workspace.ts). */
  const [panes, setPanes] = useState<PaneWorkspace>(() => launchWorkspace(lastSession));
  const panesRef = useRef(panes);
  const updatePanes = useCallback((change: (panes: PaneWorkspace) => PaneWorkspace) => {
    panesRef.current = change(panesRef.current);
    setPanes(panesRef.current);
  }, []);
  const paneAreaRef = useRef<HTMLElement>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsPage, setSettingsPage] = useState<SettingsPage>({ section: "profile" });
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
  const openSettings = useCallback((section: SettingsSectionId) => {
    if (!settingsOpenRef.current) {
      const active = document.activeElement;
      settingsReturnFocusRef.current =
        active instanceof HTMLElement && active !== document.body
          ? active
          : document.querySelector<HTMLElement>("[data-settings-trigger='true']");
    }
    setSettingsPage({ section });
    setSettingsOpen(true);
  }, []);
  const toggleSettings = useCallback(() => {
    if (settingsOpenRef.current) setSettingsOpen(false);
    else openSettings("profile");
  }, [openSettings]);
  const [lanSyncOpen, setLanSyncOpen] = useState(false);
  /** The invite being shown for a live document (Stage 6f). */
  const [invite, setInvite] = useState<{ docId: DocumentId; code: string } | null>(null);
  const [joinOpen, setJoinOpen] = useState(false);
  const updates = useUpdates(preferences.dailyUpdateCheck);
  const [updateOpen, setUpdateOpen] = useState(false);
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
  const [errorBanner, setErrorBanner] = useState<IpcError | null>(null);
  const [openedFiles, setOpenedFiles] = useState<OpenedFiles | null>(null);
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
  /** What was last searched for, in any pane, for "find next". */
  const lastSearchRef = useRef("");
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
  }, [changeZoom]);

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
        for (const { docIds } of paneChangesRef.current) for (const id of docIds) wanted.add(id);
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
          // Without a profile there is no list to be missing from.
          const gone = (docId: DocumentId) =>
            nextSnapshot.local_profile !== null && wanted.has(docId) && !listed.has(docId);
          let next = keepDocuments(current, (docId) => !gone(docId), active);
          for (const { apply } of changes) next = apply(next, active);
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
        docIds: [],
        apply: (ws, active) =>
          active ? showDocument(ws, ws.focused, { docId: active, nodeId: null }) : ws,
      }),
    [refreshWorkspace]
  );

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

  // Kept for the next launch. With nothing but the home page open there is
  // nothing to keep, and what was open before that still stands.
  useEffect(() => {
    if (openDocuments(panes).length > 0) writeStoredPanes(panes);
  }, [panes]);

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

  const windowActions = useAppWindow(reportError);
  const getWindowMenu = () => buildWindowMenu(windowActions);

  const focused = focusedPane(panes);
  const focusedView = focused.docId ? (views[focused.docId] ?? null) : null;
  const activeDocId = focusedView ? focused.docId : null;
  const focusedPlace = placeOf(focused);
  const openDocIds = useMemo(() => openDocuments(panes), [panes]);
  const { visits, forget: forgetVisits } = useRecentDocuments(activeDocId);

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

  const unsavedDocIds = useUnsavedDocuments(() => {
    for (const docId of openDocuments(panesRef.current)) scheduleAutoCommitReconcile(docId);
  });
  const unreadableCount = useUnreadableCount(Boolean(snapshot?.local_profile));

  useWaitingFiles(Boolean(snapshot?.local_profile), showOpenedFiles, reportError);

  const firstRunModalOpen = Boolean(snapshot && snapshot.local_profile === null);
  const otherModalOpen =
    firstRunModalOpen ||
    lanSyncOpen ||
    tombstoneInspect !== null ||
    deleteTarget !== null ||
    invite !== null ||
    joinOpen ||
    updateOpen;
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

  /** Creates a document with these top-level sections and opens it, ready to write in. */
  async function handleCreateDocument(title: string, sections: readonly string[] = []) {
    const docId = await weftClient.createDocument(title);
    try {
      let afterSibling: NodeId | null = null;
      for (const section of sections) {
        afterSibling = await weftClient.addNode({
          docId,
          parentId: null,
          title: section,
          body: "",
          afterSibling,
        });
      }
    } catch (err) {
      // The document is there, with the sections made so far.
      reportError(err);
    }
    await refreshAndShowActive();
    paneCommands.goToPane(panesRef.current.focused);
  }

  /** A title being edited is saved when its field is left, which removing it skips. */
  function leaveTitleField() {
    const active = document.activeElement;
    if (active instanceof HTMLElement && active.closest(".pane")) active.blur();
  }

  /**
   * New document: the focused pane goes to the home page, with its title field
   * ready. Back returns to what the pane showed.
   */
  function handleNewDocument() {
    leaveTitleField();
    setFollowing(null);
    updatePanes((ws) => goHome(ws, ws.focused));
    const paneId = panesRef.current.focused;
    window.setTimeout(() => {
      document
        .querySelector<HTMLElement>(`[data-pane-id="${paneId}"] [data-home-title]`)
        ?.focus({ preventScroll: true });
    }, 0);
  }

  /** The last session's split, while it can still be brought back whole or in part. */
  const splitToReopen = useMemo(() => {
    if (!lastSession || paneIds(panes.layout).length > 1) return null;
    const kept = keepDocuments(lastSession, (id) => documents.some((d) => d.doc_id === id));
    return paneIds(kept.layout).length > 1 ? kept : null;
  }, [lastSession, panes.layout, documents]);

  async function handleReopenLastSession() {
    if (!splitToReopen) return;
    const front = focusedPane(splitToReopen).docId;
    const docIds = openDocuments(splitToReopen);
    try {
      // The focused one last: that is the one the backend treats as open.
      for (const docId of docIds.filter((id) => id !== front)) await weftClient.openDocument(docId);
      if (front) await weftClient.openDocument(front);
      await refreshWorkspace({ docIds, apply: () => splitToReopen });
      setLastSession(null);
      paneCommands.goToPane(panesRef.current.focused);
    } catch (err) {
      reportError(err);
    }
  }

  /** Opens a document, then changes the panes once its content is here; `false` if it failed. */
  async function openThen(docId: DocumentId, apply: PaneChange["apply"]): Promise<boolean> {
    try {
      await weftClient.openDocument(docId);
      await refreshWorkspace({ docIds: [docId], apply });
      return true;
    } catch (err) {
      reportError(err);
      return false;
    }
  }

  async function handleOpenDocument(docId: DocumentId) {
    const paneId = panesRef.current.focused;
    return openThen(docId, (ws) => showDocument(ws, paneId, { docId, nodeId: null }));
  }

  /** From the home page the keyboard goes with it: the row it was on is gone. */
  async function handleOpenFromHome(docId: DocumentId) {
    if (await handleOpenDocument(docId)) paneCommands.goToPane(panesRef.current.focused);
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
   * below, else the one above, else the home page. Focus moves to that row (or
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
    forgetVisits(docId);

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
        docIds: instead ? [instead] : [],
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
      docIds: [],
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
      if (deletedDocIdsRef.current.has(docId)) pendingEditsRef.current.delete(key);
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
      // A pane has one editor, so what it had open before is done with once it is saved.
      for (const [other, { inFlight }] of pendingEditsRef.current) {
        if (other.startsWith(`${paneId}:`) && !inFlight) pendingEditsRef.current.delete(other);
      }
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
    }
  );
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
  // The home page is no place of its own: Back from it returns to where the pane was.
  const atHome = focused.docId === null;
  const backStep = atHome
    ? resume(focused.history, placeExists)
    : step(focused.history, -1, placeExists);
  const forwardStep = atHome ? null : step(focused.history, 1, placeExists);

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

  /** The section before or after the open one, in the order the outline has them. */
  function goToNeighbour(delta: 1 | -1) {
    const tree = focusedView?.projected_tree;
    const order = tree ? outlineOrder(tree) : [];
    if (!tree || order.length === 0) return;
    const at = focusedPlace.selected ? order.indexOf(focusedPlace.selected) : -1;
    const next = at === -1 ? (delta === 1 ? 0 : order.length - 1) : at + delta;
    if (next < 0 || next >= order.length) {
      explain(delta === 1 ? "This is the last section." : "This is the first section.");
      return;
    }
    // Someone writing goes on writing: the same field has the focus in the next section.
    const fieldId = document.activeElement?.closest("[data-section-field]")?.id;
    setFollowing(null);
    flushSync(() => handleRevealSection(panes.focused, order[next]));
    if (fieldId) document.getElementById(fieldId)?.focus({ preventScroll: true });
    announce(tree.nodes[order[next]].title);
  }

  function handleAddBelow() {
    if (focusedPlace.selected) runEditorCommand(panes.focused, "addSibling", focusedPlace.selected);
    else explain("Open a section first, then add one below it.");
  }

  // ---- Panes ----

  const paneCommands = usePaneCommands({
    panes,
    panesRef,
    updatePanes,
    areaRef: paneAreaRef,
    getView: (docId) => viewsRef.current[docId],
    openThen,
  });
  const paneDrag = paneCommands.drag;

  function commandDigest(paneId: PaneId, kind: DigestCommand["kind"]) {
    setDigestCommand((last) => ({ paneId, kind, nonce: (last?.nonce ?? 0) + 1 }));
  }

  // Shell shortcuts. Read through a ref, so the listener is added once.
  const shellKeysRef = useRef<(event: KeyboardEvent) => void>(() => {});
  shellKeysRef.current = (event) => {
    // The window's own, so it works over dialogs too. Held down, it counts once.
    if (matchesShortcut(event, FULL_SCREEN_SHORTCUT)) {
      event.preventDefault();
      if (!event.repeat) void windowActions.onToggleFullScreen();
      return;
    }
    if (hasBlockingModal) return;
    const order = paneIds(panes.layout);
    const settingsShortcuts: Array<[string, () => void]> = [
      [SETTINGS_SHORTCUT, toggleSettings],
      [SHORTCUTS_SHORTCUT, () => openSettings("shortcuts")],
    ];
    const workspaceShortcuts: Array<[string, () => void]> = [
      [NEW_DOCUMENT_SHORTCUT, handleNewDocument],
      [IMPORT_SHORTCUT, () => void handleImportWeft()],
      [SIDEBAR_SHORTCUT, toggleSidebar],
      [DIGEST_SHORTCUT, () => commandDigest(panes.focused, "toggle")],
      [BACK_SHORTCUT, () => travel(backStep)],
      [FORWARD_SHORTCUT, () => travel(forwardStep)],
      // Alt+↓ opens a list that has the focus.
      ...(event.defaultPrevented
        ? []
        : ([
            [PREVIOUS_SECTION_SHORTCUT, () => goToNeighbour(-1)],
            [NEXT_SECTION_SHORTCUT, () => goToNeighbour(1)],
          ] as Array<[string, () => void]>)),
      [ADD_SECTION_SHORTCUT, handleAddBelow],
      [SPLIT_RIGHT_SHORTCUT, () => paneCommands.split(panes.focused, "right")],
      [SPLIT_DOWN_SHORTCUT, () => paneCommands.split(panes.focused, "bottom")],
      [CLOSE_PANE_SHORTCUT, () => paneCommands.close(panes.focused)],
      [REOPEN_PANE_SHORTCUT, () => void paneCommands.reopen()],
      ...(order.length > 1
        ? order.map((id, index): [string, () => void] => [
            `mod+${index + 1}`,
            () => paneCommands.goToPane(id),
          ])
        : []),
    ];
    const shortcuts = settingsDialogOpen
      ? settingsShortcuts
      : [...settingsShortcuts, ...workspaceShortcuts];
    const match = shortcuts.find(([keys]) => matchesShortcut(event, keys));
    if (!match) return;
    event.preventDefault();
    match[1]();
  };
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => shellKeysRef.current(event);
    window.addEventListener("keydown", onKeyDown);
    const unblock = blockBrowserShortcuts();
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      unblock();
    };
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

  /** Settings unmounts on the way to another dialog; focus goes back to its trigger afterwards. */
  const leaveSettings = useCallback(() => {
    modalReturnFocusRef.current = document.querySelector<HTMLElement>(
      "[data-settings-trigger='true']"
    );
    setSettingsOpen(false);
  }, []);

  const handleOpenLanSyncFromSettings = useCallback(() => {
    leaveSettings();
    setLanSyncOpen(true);
  }, [leaveSettings]);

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

  async function handleSettleClash(
    docId: DocumentId,
    nodeId: NodeId,
    clashId: string,
    choice: ClashChoice
  ) {
    try {
      await weftClient.settleClash(docId, nodeId, clashId, choice);
    } finally {
      // Also after a refusal: it means the words changed, and the digest is out of date.
      await refreshWorkspace();
    }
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
      const document = await weftClient.importWeftArchive(path);
      await showOpenedFiles({ opened: [document], failed: [] });
    } catch (err) {
      reportError(err);
    }
  }

  /** Shows the last document that was opened from a file, and says what is not as expected. */
  async function showOpenedFiles(files: OpenedFiles) {
    setOpenedFiles(files);
    if (files.opened.length === 0) return;
    leaveTitleField();
    setSettingsOpen(false);
    try {
      await refreshAndShowActive();
    } catch (err) {
      reportError(err);
    }
  }

  const paneActions: PaneActions = useStableActions({
    focusPane: (paneId) => updatePanes((ws) => focusPane(ws, paneId)),
    closePane: paneCommands.close,
    getPaneMenu: paneCommands.menu,
    dragPane: (paneId, event) => {
      const { docId } = panesRef.current.panes[paneId];
      const title = documents.find((d) => d.doc_id === docId)?.title ?? "Home";
      paneDrag.begin(event, { kind: "pane", paneId, title });
    },
    // A header along the window's top edge stands in for its title bar.
    getHeaderMenu: (paneId) => {
      const { docId } = panesRef.current.panes[paneId];
      return docId || paneIds(panesRef.current.layout).length > 1
        ? [...paneCommands.menu(paneId), { kind: "separator", id: "sep-window" }, ...getWindowMenu()]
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
    inspectTombstone: handleInspectTombstone,
    markReviewed: handleMarkReviewed,
    settleClash: handleSettleClash,
    refreshDigest: handleRefreshDigest,
    goLive: (docId) => void handleGoLive(docId),
    showInvite: (docId) => void handleShowInvite(docId),
    stopLive: (docId) => void handleStopLive(docId),
  });

  const paneCount = paneIds(panes.layout).length;

  return (
    <ContextMenuProvider>
    <WindowDragProvider value={!windowActions.isFullScreen}>
    <div
      className="app-shell"
      data-platform={isMacPlatform() ? "macos" : undefined}
      data-full-screen={windowActions.isFullScreen ? "" : undefined}
    >
      <WindowControls {...windowActions} inert={workspaceInert} />

      <Presence value={settingsDialogOpen}>
        {() => (
          <SettingsDialog
            page={settingsPage}
            onClose={() => setSettingsOpen(false)}
            returnFocusTo={settingsReturnFocusRef.current}
            themePreference={themePreference}
            onChangeTheme={handleChangeTheme}
            preferences={preferences}
            onChangePreferences={updatePreferences}
            studyMode={studyMode}
            onChangeStudyMode={handleChangeStudyMode}
            localProfile={snapshot?.local_profile ?? null}
            onUpdateDisplayName={handleSaveProfile}
            localListenAddr={snapshot?.local_listen_addr ?? null}
            onOpenLanSync={handleOpenLanSyncFromSettings}
            updates={updates}
            onUpdate={() => {
              leaveSettings();
              setUpdateOpen(true);
            }}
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
          updateVersion={updates.version}
          onUpdate={() => {
            rememberReturnFocus();
            setUpdateOpen(true);
          }}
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
          atHome={snapshot !== null && atHome}
          onNewDocument={handleNewDocument}
          onOpenDocument={(docId) => void handleOpenDocument(docId)}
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
          getSplitEntry={paneCommands.openInSplitEntry}
          onDragRow={(event, target, title) =>
            paneDrag.begin(event, { kind: "open", target, title })
          }
          sectionMenuActions={{
            ...sectionActionsFor(paneActions, focused.id, focusedView, activeDocId),
            openInSplit: (nodeId) =>
              paneCommands.openInSplitEntry({ docId: activeDocId ?? "", nodeId }),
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
                home={
                  snapshot !== null && pane.docId === null
                    ? {
                        displayName: snapshot.local_profile?.display_name ?? null,
                        documents,
                        visits,
                        studyMode,
                        lastSessionPanes: splitToReopen && paneIds(splitToReopen.layout).length,
                        onReopenLastSession: handleReopenLastSession,
                        onCreateDocument: handleCreateDocument,
                        onOpenDocument: handleOpenFromHome,
                        onImportWeft: handleImportWeft,
                        onJoinLive: handleOpenJoin,
                      }
                    : null
                }
                digestWidth={drawerWidth}
                digestCommand={digestCommand?.paneId === id ? digestCommand : null}
                editorCommand={editorCommand?.paneId === id ? editorCommand : null}
                lastSearch={lastSearchRef}
                actions={paneActions}
              />
            );
          }}
        >
          {paneDrag.source && (
            <PaneDropLayer source={paneDrag.source} layout={panes.layout} refs={paneDrag.refs} />
          )}
        </PaneArea>

        <WorkspaceAlerts
          error={errorBanner}
          onDismissError={() => setErrorBanner(null)}
          unsaved={unsavedDocIds}
          documents={documents}
          unreadableCount={unreadableCount}
          openedFiles={openedFiles}
          onDismissOpenedFiles={() => setOpenedFiles(null)}
        />
      </div>

      <Presence value={firstRunModalOpen}>
        {() => <FirstRunProfileModal onSaveProfile={handleSaveProfile} />}
      </Presence>

      <Presence value={lanSyncOpen}>
        {() => (
          <LanSyncModal
            onClose={() => setLanSyncOpen(false)}
            documents={documents}
            localListenAddr={snapshot?.local_listen_addr ?? null}
            mdnsEnabled={snapshot?.mdns_enabled ?? false}
            onWorkspaceChanged={() => refreshWorkspace()}
            onOpenDocument={async (docId) => {
              await handleOpenDocument(docId);
            }}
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

      <Presence value={updateOpen ? updates.version : null}>
        {(version) => (
          <UpdateDialog
            version={version}
            updates={updates}
            onClose={() => setUpdateOpen(false)}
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
    </WindowDragProvider>
    </ContextMenuProvider>
  );
}

export default App;
