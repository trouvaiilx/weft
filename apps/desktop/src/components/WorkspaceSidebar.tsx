import {
  useEffect,
  useRef,
  useState,
  type ButtonHTMLAttributes,
  type FormEvent,
  type KeyboardEvent as ReactKeyboardEvent,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import {
  ArrowLeft,
  ArrowRight,
  ChevronsDownUp,
  ChevronsUpDown,
  FileInput,
  FileOutput,
  FilePlus2,
  FileText,
  Files,
  ListPlus,
  ListTree,
  MoreHorizontal,
  Network,
  PanelLeft,
  Pencil,
  Pin,
  PinOff,
  Plus,
  Radio,
  Settings,
  Square,
  SquarePen,
  Trash2,
  UserPlus,
  Users,
  type LucideIcon,
} from "lucide-react";
import { getErrorMessage } from "../api/weftClient";
import { splitPinnedDocuments } from "../pinnedDocuments";
import { BACK_SHORTCUT, FORWARD_SHORTCUT, SIDEBAR_SHORTCUT } from "../shortcuts";
import type {
  DocumentId,
  DocumentSummary,
  LocalProfile,
  NodeId,
  ProjectedTree,
  SemanticFacet,
  StudyMode,
} from "../types/ipc";
import {
  ariaShortcut,
  formatShortcut,
  isMacPlatform,
  menuPositionFromEvent,
  useContextMenu,
  type MenuEntry,
} from "./ContextMenu";
import { LiveDocMark } from "../live/LiveUi";
import { initials, peerStyle } from "../live/identity";
import { liveStore } from "../live/liveStore";
import { DocumentTree } from "./DocumentTree";
import type { PaneTarget } from "../panes/workspace";
import { buildSectionMenu, type SectionMenuActions } from "./sectionMenu";

interface WorkspaceSidebarProps {
  /** Down to a rail of icons. */
  collapsed: boolean;
  onToggleCollapsed: () => void;
  canGoBack: boolean;
  canGoForward: boolean;
  onGoBack: () => void;
  onGoForward: () => void;
  localProfile: LocalProfile | null;
  settingsOpen: boolean;
  onToggleSettings: () => void;
  /** Items for a right-click on the top row, which drags the window. */
  getWindowMenu: () => MenuEntry[];
  documents: DocumentSummary[];
  /** Documents pinned to the top of the list, on this device. */
  pinnedDocIds: readonly DocumentId[];
  onTogglePin: (docId: DocumentId) => void;
  activeDocId: DocumentId | null;
  projectedTree: ProjectedTree | null;
  selectedNodeId: NodeId | null;
  expandedNodeIds: ReadonlySet<NodeId>;
  onToggleExpandNode: (nodeId: NodeId) => void;
  onSetExpandNode: (nodeId: NodeId, expanded: boolean) => void;
  onSelectNode: (nodeId: NodeId) => void;
  onCreateDocument: (title: string) => Promise<void>;
  onOpenDocument: (docId: DocumentId) => Promise<void>;
  /** "Open in Split View" for a document, or a section of the open one. */
  getSplitEntry: (target: PaneTarget) => MenuEntry;
  /** A press on a row, which may become a drag into the editor area. */
  onDragRow: (event: ReactPointerEvent<HTMLElement>, target: PaneTarget, title: string) => void;
  /** Saves a new document title; rejects with an `IpcError` the inline form shows. */
  onRenameDocument: (docId: DocumentId, title: string) => Promise<void>;
  /** Opens the delete confirmation; focus returns to `returnFocus` if it is cancelled. */
  onRequestDeleteDocument: (doc: DocumentSummary, returnFocus: HTMLElement | null) => void;
  onAddRootNode: (title: string) => Promise<void>;
  onExportWeft: (docId: DocumentId, includeLastSeen: boolean) => Promise<void>;
  onImportWeft: () => Promise<void>;
  onOpenLanSync: () => void;
  /** Live collaboration (Stage 6f). */
  onJoinLive: () => void;
  onGoLive: (docId: DocumentId) => void;
  onShowInvite: (docId: DocumentId) => void;
  onStopLive: (docId: DocumentId) => void;
  /** False until a display name exists. */
  canGoLive: boolean;
  sectionMenuActions: SectionMenuActions;
  studyMode: StudyMode;
  facetsByNodeId: Map<NodeId, SemanticFacet[]>;
}

/** A row of the sidebar's action list; in the collapsed rail, its icon with a tooltip. */
function SidebarAction({
  icon: Icon,
  label,
  collapsed,
  primary = false,
  ...button
}: {
  icon: LucideIcon;
  label: string;
  collapsed: boolean;
  primary?: boolean;
} & ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button
      type="button"
      className={`sidebar-action${primary ? " sidebar-action--primary" : ""}`}
      aria-label={label}
      data-tooltip={collapsed ? label : undefined}
      data-tooltip-side="right"
      {...button}
    >
      <Icon size={16} aria-hidden="true" />
      <span className="cut-text sidebar-action-label">{label}</span>
    </button>
  );
}

function isMenuKey(event: ReactKeyboardEvent): boolean {
  return event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey);
}

function hasModifier(event: ReactKeyboardEvent): boolean {
  return event.altKey || event.ctrlKey || event.metaKey || event.shiftKey;
}

/** F2 renames the focused document, as in file managers. */
function isRenameKey(event: ReactKeyboardEvent): boolean {
  return event.key === "F2" && !hasModifier(event);
}

/** Delete (⌘⌫ on macOS, where the key labelled delete is Backspace) asks to delete it. */
function isDeleteKey(event: ReactKeyboardEvent): boolean {
  if (event.key === "Delete" && !hasModifier(event)) return true;
  return (
    isMacPlatform() &&
    event.key === "Backspace" &&
    event.metaKey &&
    !event.altKey &&
    !event.ctrlKey &&
    !event.shiftKey
  );
}

export function WorkspaceSidebar({
  collapsed,
  onToggleCollapsed,
  canGoBack,
  canGoForward,
  onGoBack,
  onGoForward,
  localProfile,
  settingsOpen,
  onToggleSettings,
  getWindowMenu,
  documents,
  pinnedDocIds,
  onTogglePin,
  activeDocId,
  projectedTree,
  selectedNodeId,
  expandedNodeIds,
  onToggleExpandNode,
  onSetExpandNode,
  onSelectNode,
  onCreateDocument,
  onOpenDocument,
  getSplitEntry,
  onDragRow,
  onRenameDocument,
  onRequestDeleteDocument,
  onAddRootNode,
  onExportWeft,
  onImportWeft,
  onOpenLanSync,
  onJoinLive,
  onGoLive,
  onShowInvite,
  onStopLive,
  canGoLive,
  sectionMenuActions,
  studyMode,
  facetsByNodeId,
}: WorkspaceSidebarProps) {
  const { openMenu, openOwner } = useContextMenu();
  const [creatingDoc, setCreatingDoc] = useState(false);
  const [newDocTitle, setNewDocTitle] = useState("");
  const [docFormError, setDocFormError] = useState<string | null>(null);
  const [submittingDoc, setSubmittingDoc] = useState(false);

  const [addingRoot, setAddingRoot] = useState(false);
  const [rootTitle, setRootTitle] = useState("");
  const [rootError, setRootError] = useState<string | null>(null);
  const [submittingRoot, setSubmittingRoot] = useState(false);
  const newDocInputRef = useRef<HTMLInputElement>(null);
  const rootInputRef = useRef<HTMLInputElement>(null);

  const [renamingDocId, setRenamingDocId] = useState<DocumentId | null>(null);
  const [renameDraft, setRenameDraft] = useState("");
  const [renameError, setRenameError] = useState<string | null>(null);
  const [submittingRename, setSubmittingRename] = useState(false);
  const renameInputRef = useRef<HTMLInputElement>(null);
  const docRowRefs = useRef<Map<DocumentId, HTMLButtonElement>>(new Map());

  // A document removed while its title is being edited (deleted, or gone after
  // a refresh) closes the field rather than renaming nothing.
  useEffect(() => {
    if (renamingDocId && !documents.some((d) => d.doc_id === renamingDocId)) {
      setRenamingDocId(null);
      setRenameError(null);
      setSubmittingRename(false);
    }
  }, [documents, renamingDocId]);

  useEffect(() => {
    setAddingRoot(false);
    setRootTitle("");
    setRootError(null);
    setSubmittingRoot(false);
  }, [activeDocId]);

  function startCreatingDoc() {
    setCreatingDoc(true);
    setDocFormError(null);
    // The form may already be open; move focus back to it either way.
    window.setTimeout(() => newDocInputRef.current?.focus(), 0);
  }

  function startRenamingDoc(doc: DocumentSummary) {
    setRenamingDocId(doc.doc_id);
    setRenameDraft(doc.title);
    setRenameError(null);
    window.setTimeout(() => {
      renameInputRef.current?.focus();
      renameInputRef.current?.select();
    }, 0);
  }

  function finishRenamingDoc(docId: DocumentId) {
    setRenamingDocId(null);
    setRenameDraft("");
    setRenameError(null);
    window.setTimeout(() => docRowRefs.current.get(docId)?.focus(), 0);
  }

  async function handleRenameDoc(event: FormEvent<HTMLFormElement>, doc: DocumentSummary) {
    event.preventDefault();
    if (submittingRename) return;
    const trimmed = renameDraft.trim();
    if (!trimmed) {
      setRenameError("Document title cannot be blank.");
      return;
    }
    if (trimmed === doc.title) {
      finishRenamingDoc(doc.doc_id);
      return;
    }
    setSubmittingRename(true);
    setRenameError(null);
    try {
      await onRenameDocument(doc.doc_id, trimmed);
      finishRenamingDoc(doc.doc_id);
    } catch (err) {
      setRenameError(getErrorMessage(err, "Could not rename the document."));
      window.setTimeout(() => renameInputRef.current?.focus(), 0);
    } finally {
      setSubmittingRename(false);
    }
  }

  function startAddingRoot() {
    if (!activeDocId) return;
    setAddingRoot(true);
    setRootError(null);
    window.setTimeout(() => rootInputRef.current?.focus(), 0);
  }

  async function handleCreateDoc(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmed = newDocTitle.trim();
    if (!trimmed) {
      setDocFormError("Document title cannot be blank.");
      return;
    }
    setSubmittingDoc(true);
    setDocFormError(null);
    try {
      await onCreateDocument(trimmed);
      setNewDocTitle("");
      setCreatingDoc(false);
    } catch (err) {
      setDocFormError(getErrorMessage(err, "Could not create document."));
    } finally {
      setSubmittingDoc(false);
    }
  }

  async function handleAddRoot(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmed = rootTitle.trim();
    if (!trimmed) {
      setRootError("Section title cannot be blank.");
      return;
    }
    setSubmittingRoot(true);
    setRootError(null);
    try {
      await onAddRootNode(trimmed);
      setRootTitle("");
      setAddingRoot(false);
    } catch (err) {
      setRootError(getErrorMessage(err, "Could not add root section."));
    } finally {
      setSubmittingRoot(false);
    }
  }

  function documentMenu(doc: DocumentSummary, trigger: HTMLElement): MenuEntry[] {
    const isActive = doc.doc_id === activeDocId;
    const isPinned = pinnedDocIds.includes(doc.doc_id);
    const entries: MenuEntry[] = [];
    if (!isActive) {
      entries.push({
        id: "open",
        label: "Open",
        icon: PanelLeft,
        onSelect: () => onOpenDocument(doc.doc_id),
      });
    }
    entries.push(
      getSplitEntry({ docId: doc.doc_id, nodeId: null }),
      { kind: "separator", id: "sep-open" },
      {
        id: "pin",
        label: isPinned ? "Unpin" : "Pin to top",
        icon: isPinned ? PinOff : Pin,
        onSelect: () => onTogglePin(doc.doc_id),
      },
      {
        id: "rename",
        label: "Rename…",
        icon: Pencil,
        shortcut: "F2",
        onSelect: () => startRenamingDoc(doc),
      },
      {
        id: "share",
        label: "Share over LAN…",
        icon: Network,
        onSelect: onOpenLanSync,
      },
      ...(liveStore.get().rooms[doc.doc_id]
        ? ([
            {
              id: "live-invite",
              label: "Live invite…",
              icon: UserPlus,
              onSelect: () => onShowInvite(doc.doc_id),
            },
            {
              id: "live-stop",
              label: "Stop live",
              icon: Square,
              onSelect: () => onStopLive(doc.doc_id),
            },
          ] satisfies MenuEntry[])
        : ([
            {
              id: "live-go",
              label: "Go live…",
              icon: Radio,
              disabled: !canGoLive,
              onSelect: () => onGoLive(doc.doc_id),
            },
          ] satisfies MenuEntry[])),
      { kind: "separator", id: "sep-export" },
      {
        id: "export",
        label: "Export .weft…",
        icon: FileOutput,
        onSelect: () => onExportWeft(doc.doc_id, false),
      },
      {
        id: "export-frontier",
        label: "Export with my review frontier…",
        icon: FileOutput,
        onSelect: () => onExportWeft(doc.doc_id, true),
      },
      { kind: "separator", id: "sep-delete" },
      {
        id: "delete",
        label: "Delete…",
        icon: Trash2,
        danger: true,
        shortcut: isMacPlatform() ? "mod+Backspace" : "Delete",
        onSelect: () =>
          onRequestDeleteDocument(doc, trigger.isConnected ? trigger : null),
      }
    );
    return entries;
  }

  const documentsMenu: MenuEntry[] = [
    { id: "new", label: "New document", icon: FilePlus2, onSelect: startCreatingDoc },
    { id: "import", label: "Import .weft…", icon: FileInput, onSelect: onImportWeft },
    { kind: "separator", id: "sep-live" },
    {
      id: "join-live",
      label: "Join a live document…",
      icon: Users,
      disabled: !canGoLive,
      onSelect: onJoinLive,
    },
  ];

  const outlineMenu: MenuEntry[] = [
    {
      id: "add-root",
      label: "Add top-level section",
      icon: ListPlus,
      disabled: !activeDocId,
      onSelect: startAddingRoot,
    },
    { kind: "separator", id: "sep-expand" },
    {
      id: "expand-all",
      label: "Expand all",
      icon: ChevronsUpDown,
      disabled: !projectedTree || projectedTree.roots.length === 0,
      onSelect: () => sectionMenuActions.setBranchExpanded(null, true),
    },
    {
      id: "collapse-all",
      label: "Collapse all",
      icon: ChevronsDownUp,
      disabled: !projectedTree || expandedNodeIds.size === 0,
      onSelect: () => sectionMenuActions.setBranchExpanded(null, false),
    },
  ];

  function openDocumentMenu(
    doc: DocumentSummary,
    trigger: HTMLElement,
    event?: ReactMouseEvent<HTMLElement>
  ) {
    const owner = `doc:${doc.doc_id}`;
    const position = event
      ? menuPositionFromEvent(event, trigger)
      : { anchor: trigger };
    openMenu({
      label: `${doc.title} options`,
      items: documentMenu(doc, trigger),
      owner,
      align: event ? "start" : "end",
      returnFocus: trigger,
      ...position,
    });
  }

  const { pinnedDocs, otherDocs } = splitPinnedDocuments(documents, pinnedDocIds);

  // The collapsed rail still switches documents, without opening the sidebar.
  const railDocumentsMenu: MenuEntry[] =
    documents.length === 0
      ? documentsMenu
      : [...pinnedDocs, ...otherDocs].map((doc) => ({
          id: `open-${doc.doc_id}`,
          label: doc.title,
          checked: doc.doc_id === activeDocId,
          radio: true,
          onSelect: () => onOpenDocument(doc.doc_id),
        }));

  function renderDocRow(doc: DocumentSummary) {
    const isActive = doc.doc_id === activeDocId;
    const owner = `doc:${doc.doc_id}`;
    const menuOpen = openOwner === owner;
    const unreviewedCount =
      typeof doc.review_state === "object" &&
      "Unreviewed" in doc.review_state
        ? doc.review_state.Unreviewed.unreviewed_change_count
        : null;

    if (renamingDocId === doc.doc_id) {
      const inputId = `rename-doc-${doc.doc_id}`;
      const errorId = `${inputId}-error`;
      return (
        <li
          key={doc.doc_id}
          className="doc-row doc-row--renaming"
          data-active={isActive ? "true" : undefined}
        >
          <form
            className="sidebar-inline-form doc-rename-form"
            onSubmit={(event) => void handleRenameDoc(event, doc)}
          >
            <label htmlFor={inputId} className="sr-only">
              Rename document
            </label>
            <input
              ref={renameInputRef}
              id={inputId}
              type="text"
              className="field-input field-input--compact"
              value={renameDraft}
              aria-invalid={renameError ? "true" : undefined}
              aria-describedby={renameError ? errorId : undefined}
              onChange={(e) => {
                setRenameDraft(e.target.value);
                if (renameError) setRenameError(null);
              }}
              onKeyDown={(e) => {
                if (e.key === "Escape") {
                  e.preventDefault();
                  e.stopPropagation();
                  if (!submittingRename) finishRenamingDoc(doc.doc_id);
                }
              }}
              disabled={submittingRename}
            />
            {renameError && (
              <span id={errorId} className="inline-feedback-err" role="alert">
                {renameError}
              </span>
            )}
            <div className="sidebar-inline-form-actions">
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                disabled={submittingRename}
                onClick={() => finishRenamingDoc(doc.doc_id)}
              >
                Cancel
              </button>
              <button
                type="submit"
                className="btn btn-primary btn-sm"
                disabled={submittingRename}
              >
                {submittingRename ? "Saving…" : "Rename"}
              </button>
            </div>
          </form>
        </li>
      );
    }

    return (
      <li
        key={doc.doc_id}
        className="doc-row"
        data-active={isActive ? "true" : undefined}
        data-menu-open={menuOpen ? "true" : undefined}
        data-truncate-anchor=""
      >
        <button
          ref={(el) => {
            if (el) docRowRefs.current.set(doc.doc_id, el);
            else docRowRefs.current.delete(doc.doc_id);
          }}
          type="button"
          className="doc-list-item"
          data-doc-id={doc.doc_id}
          data-truncate-host=""
          aria-current={isActive ? "true" : undefined}
          aria-keyshortcuts={isMacPlatform() ? "F2 Meta+Backspace" : "F2 Delete"}
          onClick={() => onOpenDocument(doc.doc_id)}
          onPointerDown={(event) =>
            onDragRow(event, { docId: doc.doc_id, nodeId: null }, doc.title)
          }
          onContextMenu={(event) => {
            event.preventDefault();
            openDocumentMenu(doc, event.currentTarget, event);
          }}
          onKeyDown={(event) => {
            if (isMenuKey(event)) {
              event.preventDefault();
              openDocumentMenu(doc, event.currentTarget);
            } else if (isRenameKey(event)) {
              event.preventDefault();
              startRenamingDoc(doc);
            } else if (isDeleteKey(event)) {
              event.preventDefault();
              onRequestDeleteDocument(doc, event.currentTarget);
            }
          }}
        >
          <FileText size={16} aria-hidden="true" className="doc-list-icon" />
          <span className="doc-list-title-text" data-truncate="">
            {doc.title}
          </span>

          <LiveDocMark docId={doc.doc_id} />

          {studyMode === "Review" && unreviewedCount !== null && (
            <span
              className="doc-badge doc-badge--unreviewed"
              data-review-badge="unreviewed"
              data-tooltip={`${unreviewedCount} unreviewed ${unreviewedCount === 1 ? "change" : "changes"}`}
            >
              <span className="sr-only">Unreviewed · </span>
              {unreviewedCount}
            </span>
          )}

          {studyMode === "Review" && doc.review_state === "Synced" && (
            <span className="doc-badge doc-badge--synced">Synced</span>
          )}
        </button>
        <button
          type="button"
          className="row-more"
          aria-label="Document options"
          data-tooltip="More"
          aria-haspopup="menu"
          aria-expanded={menuOpen}
          onClick={(event) => openDocumentMenu(doc, event.currentTarget)}
        >
          <MoreHorizontal size={16} aria-hidden="true" />
        </button>
      </li>
    );
  }

  return (
    <aside
      id="workspace-sidebar"
      className="workspace-sidebar"
      aria-label="Workspace"
      data-collapsed={collapsed ? "true" : undefined}
    >
      <div
        className="sidebar-top"
        data-tauri-drag-region=""
        onContextMenu={(event) => {
          if (event.target instanceof Element && event.target.closest("button")) return;
          event.preventDefault();
          openMenu({
            label: "Window",
            items: getWindowMenu(),
            ...menuPositionFromEvent(event, event.currentTarget),
          });
        }}
      >
        <button
          type="button"
          className="icon-btn icon-btn--square"
          aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          aria-keyshortcuts={ariaShortcut(SIDEBAR_SHORTCUT)}
          data-tooltip={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          data-tooltip-keys={formatShortcut(SIDEBAR_SHORTCUT)}
          data-tooltip-side={collapsed ? "right" : undefined}
          onClick={onToggleCollapsed}
        >
          <PanelLeft size={16} aria-hidden="true" />
        </button>
        {!collapsed && (
          <div className="sidebar-history" role="group" aria-label="History">
            <button
              type="button"
              className="icon-btn icon-btn--square"
              aria-label="Back"
              aria-keyshortcuts={ariaShortcut(BACK_SHORTCUT)}
              data-tooltip="Back"
              data-tooltip-keys={formatShortcut(BACK_SHORTCUT)}
              disabled={!canGoBack}
              onClick={onGoBack}
            >
              <ArrowLeft size={16} aria-hidden="true" />
            </button>
            <button
              type="button"
              className="icon-btn icon-btn--square"
              aria-label="Forward"
              aria-keyshortcuts={ariaShortcut(FORWARD_SHORTCUT)}
              data-tooltip="Forward"
              data-tooltip-keys={formatShortcut(FORWARD_SHORTCUT)}
              disabled={!canGoForward}
              onClick={onGoForward}
            >
              <ArrowRight size={16} aria-hidden="true" />
            </button>
          </div>
        )}
      </div>

      <div className="sidebar-actions" role="group" aria-label="Actions">
        <SidebarAction
          icon={SquarePen}
          label="New document"
          primary
          collapsed={collapsed}
          data-focus-anchor="new-document"
          aria-expanded={creatingDoc && !collapsed}
          onClick={() => {
            if (collapsed) {
              onToggleCollapsed();
              startCreatingDoc();
            } else if (creatingDoc) {
              setCreatingDoc(false);
            } else {
              startCreatingDoc();
            }
          }}
        />
        {creatingDoc && !collapsed && (
          <form className="sidebar-inline-form" onSubmit={handleCreateDoc}>
            <label htmlFor="new-doc-title-input" className="sr-only">
              New document title
            </label>
            <input
              ref={newDocInputRef}
              id="new-doc-title-input"
              type="text"
              className="field-input field-input--compact"
              placeholder="Document title"
              value={newDocTitle}
              onChange={(e) => {
                setNewDocTitle(e.target.value);
                if (docFormError) setDocFormError(null);
              }}
              onKeyDown={(e) => {
                if (e.key === "Escape") {
                  e.stopPropagation();
                  setCreatingDoc(false);
                  setNewDocTitle("");
                  setDocFormError(null);
                }
              }}
              autoFocus
              disabled={submittingDoc}
            />
            {docFormError && (
              <span className="inline-feedback-err" role="alert">
                {docFormError}
              </span>
            )}
            <div className="sidebar-inline-form-actions">
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={() => {
                  setCreatingDoc(false);
                  setNewDocTitle("");
                  setDocFormError(null);
                }}
              >
                Cancel
              </button>
              <button
                type="submit"
                className="btn btn-primary btn-sm"
                disabled={submittingDoc}
              >
                Create
              </button>
            </div>
          </form>
        )}
        <SidebarAction
          icon={Users}
          label="Join a live document"
          collapsed={collapsed}
          aria-haspopup="dialog"
          disabled={!canGoLive}
          onClick={onJoinLive}
        />
        <SidebarAction
          icon={Network}
          label="LAN Sync"
          collapsed={collapsed}
          aria-haspopup="dialog"
          onClick={onOpenLanSync}
        />
      </div>

      {collapsed ? (
        <div className="sidebar-actions sidebar-actions--rail" role="group" aria-label="Open">
          <SidebarAction
            icon={Files}
            label="Documents"
            collapsed
            aria-haspopup="menu"
            aria-expanded={openOwner === "rail-documents"}
            onClick={(event) =>
              openMenu({
                label: "Documents",
                items: railDocumentsMenu,
                anchor: event.currentTarget,
                owner: "rail-documents",
                returnFocus: event.currentTarget,
              })
            }
          />
          <SidebarAction
            icon={ListTree}
            label="Outline"
            collapsed
            disabled={!activeDocId}
            onClick={() => {
              onToggleCollapsed();
              window.setTimeout(
                () =>
                  document
                    .querySelector<HTMLElement>("#workspace-sidebar [role='treeitem'][tabindex='0']")
                    ?.focus(),
                0
              );
            }}
          />
        </div>
      ) : (
        <>
      <section className="sidebar-section" aria-label="Documents">
        <div className="sidebar-header">
          <h2 className="sidebar-heading cut-text">Documents</h2>
          <div className="sidebar-header-actions">
            <button
              type="button"
              className="icon-btn icon-btn--square"
              aria-label="Documents menu"
              data-tooltip="More"
              aria-haspopup="menu"
              aria-expanded={openOwner === "documents-menu"}
              onClick={(event) =>
                openMenu({
                  label: "Documents",
                  items: documentsMenu,
                  anchor: event.currentTarget,
                  align: "end",
                  owner: "documents-menu",
                  returnFocus: event.currentTarget,
                })
              }
            >
              <MoreHorizontal size={16} aria-hidden="true" />
            </button>
          </div>
        </div>

        {documents.length === 0 ? (
          <div className="sidebar-empty">
            <p>No documents yet</p>
            <button type="button" className="btn btn-ghost btn-sm" onClick={onImportWeft}>
              <FileInput size={14} aria-hidden="true" />
              <span>Import .weft</span>
            </button>
          </div>
        ) : (
          <>
            {pinnedDocs.length > 0 && (
              <div className="doc-group doc-group--pinned">
                <h3 className="doc-group-label" id="pinned-docs-label">
                  <Pin size={12} aria-hidden="true" />
                  <span>Pinned</span>
                </h3>
                <ul className="doc-list" aria-labelledby="pinned-docs-label">
                  {pinnedDocs.map(renderDocRow)}
                </ul>
              </div>
            )}
            {otherDocs.length > 0 && (
              <ul
                className="doc-list"
                aria-label={pinnedDocs.length > 0 ? "Other documents" : "Document list"}
              >
                {otherDocs.map(renderDocRow)}
              </ul>
            )}
          </>
        )}
      </section>

      <section className="sidebar-section sidebar-section--tree" aria-label="Outline">
        <div className="sidebar-header">
          <h2 className="sidebar-heading cut-text">Outline</h2>
          <div className="sidebar-header-actions">
            <button
              type="button"
              className="icon-btn icon-btn--square"
              aria-label="Add root"
              data-tooltip="Add top-level section"
              aria-expanded={addingRoot}
              disabled={!activeDocId}
              onClick={() => {
                if (addingRoot) {
                  setAddingRoot(false);
                } else {
                  startAddingRoot();
                }
              }}
            >
              <Plus size={16} aria-hidden="true" />
            </button>
            <button
              type="button"
              className="icon-btn icon-btn--square"
              aria-label="Outline menu"
              data-tooltip="More"
              aria-haspopup="menu"
              aria-expanded={openOwner === "outline-menu"}
              disabled={!activeDocId}
              onClick={(event) =>
                openMenu({
                  label: "Outline",
                  items: outlineMenu,
                  anchor: event.currentTarget,
                  align: "end",
                  owner: "outline-menu",
                  returnFocus: event.currentTarget,
                })
              }
            >
              <MoreHorizontal size={16} aria-hidden="true" />
            </button>
          </div>
        </div>

        {addingRoot && (
          <form className="sidebar-inline-form" onSubmit={handleAddRoot}>
            <label htmlFor="sidebar-new-root-title" className="sr-only">
              Root section title
            </label>
            <input
              ref={rootInputRef}
              id="sidebar-new-root-title"
              type="text"
              className="field-input field-input--compact"
              placeholder="Section title"
              value={rootTitle}
              onChange={(e) => {
                setRootTitle(e.target.value);
                if (rootError) setRootError(null);
              }}
              onKeyDown={(e) => {
                if (e.key === "Escape") {
                  e.stopPropagation();
                  setAddingRoot(false);
                  setRootTitle("");
                  setRootError(null);
                }
              }}
              autoFocus
              disabled={submittingRoot}
            />
            {rootError && (
              <span className="inline-feedback-err" role="alert">
                {rootError}
              </span>
            )}
            <div className="sidebar-inline-form-actions">
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                disabled={submittingRoot}
                onClick={() => {
                  setAddingRoot(false);
                  setRootTitle("");
                  setRootError(null);
                }}
              >
                Cancel
              </button>
              <button
                type="submit"
                className="btn btn-primary btn-sm"
                disabled={submittingRoot}
              >
                Add
              </button>
            </div>
          </form>
        )}

        <div className="tree-scroll-container">
          {!activeDocId || !projectedTree ? (
            <div className="sidebar-empty">
              <p>Open a document to see its outline</p>
            </div>
          ) : projectedTree.roots.length === 0 ? (
            <div className="sidebar-empty">
              <p>No sections yet</p>
              <button type="button" className="btn btn-ghost btn-sm" onClick={startAddingRoot}>
                <Plus size={14} aria-hidden="true" />
                <span>Add a section</span>
              </button>
            </div>
          ) : (
            <DocumentTree
              docId={activeDocId}
              tree={projectedTree}
              selectedNodeId={selectedNodeId}
              expandedIds={expandedNodeIds}
              onToggleExpand={onToggleExpandNode}
              onSetExpanded={onSetExpandNode}
              onSelectNode={onSelectNode}
              studyMode={studyMode}
              facetsByNodeId={facetsByNodeId}
              getNodeMenu={(nodeId) =>
                buildSectionMenu(projectedTree, nodeId, sectionMenuActions, {
                  includeOpen: nodeId !== selectedNodeId,
                })
              }
              onDragNode={(event, nodeId) => {
                if (!activeDocId) return;
                const title = projectedTree.nodes[nodeId]?.title ?? "Section";
                onDragRow(event, { docId: activeDocId, nodeId }, title);
              }}
            />
          )}
        </div>
      </section>

        </>
      )}

      <footer className="sidebar-footer">
        <button
          type="button"
          className="sidebar-profile"
          data-settings-trigger="true"
          aria-label={localProfile ? `${localProfile.display_name}, Settings` : "Settings"}
          aria-haspopup="dialog"
          aria-expanded={settingsOpen}
          aria-keyshortcuts={ariaShortcut("mod+,")}
          data-tooltip="Settings"
          data-tooltip-keys={formatShortcut("mod+,")}
          data-tooltip-side="right"
          onClick={onToggleSettings}
        >
          {/* The hue collaborators see for this person, so it means something here too. */}
          {localProfile && (
            <span
              className="live-avatar"
              style={peerStyle(localProfile.actor_id_hex)}
              aria-hidden="true"
            >
              {initials(localProfile.display_name)}
            </span>
          )}
          <span className="sidebar-profile-name cut-text">{localProfile?.display_name ?? "Settings"}</span>
          <Settings size={16} aria-hidden="true" className="sidebar-profile-gear" />
        </button>
      </footer>
    </aside>
  );
}
