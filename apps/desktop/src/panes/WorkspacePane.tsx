import {
  memo,
  useEffect,
  useRef,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
} from "react";
import type { EditorCommand } from "../App";
import type { MenuEntry } from "../components/ContextMenu";
import { FindBar, useDocumentFind } from "../components/FindBar";
import { Presence } from "../components/Presence";
import { HomePage, type HomePageProps } from "../home/HomePage";
import { reorderNeighbors } from "../outline";
import type { EditorCommandKind, SectionMenuActions } from "../components/sectionMenu";
import { LiveTitleControl } from "../live/LiveUi";
import { followedIn, useLive } from "../live/liveStore";
import type {
  BodyBlock,
  ClashChoice,
  DiffEntry,
  DocumentId,
  DocumentView,
  NodeId,
  StudyMode,
  TombstoneRecord,
} from "../types/ipc";
import { EditorPane, type DigestCommand } from "./EditorPane";
import type { PaneId, PaneRect } from "./layout";
import { placeOf, type PaneState } from "./workspace";

/**
 * Everything a pane asks of the workspace. The object and its functions stay
 * the same for the app's lifetime, so a pane re-renders only when something it
 * shows changes: typing in one leaves panes on other documents alone.
 */
export interface PaneActions {
  focusPane: (paneId: PaneId) => void;
  closePane: (paneId: PaneId) => void;
  getPaneMenu: (paneId: PaneId) => MenuEntry[];
  /** A press on the pane's grip, which may become a drag. */
  dragPane: (paneId: PaneId, event: ReactPointerEvent<HTMLElement>) => void;
  getHeaderMenu: (paneId: PaneId) => MenuEntry[];
  setDigestOpen: (paneId: PaneId, open: boolean) => void;
  setDigestWidth: (width: number | null) => void;

  selectSection: (paneId: PaneId, nodeId: NodeId) => void;
  /** Selects a section and opens the outline down to it. */
  revealSection: (paneId: PaneId, nodeId: NodeId) => void;
  setBranchExpanded: (paneId: PaneId, rootId: NodeId | null, expanded: boolean) => void;
  runEditorCommand: (paneId: PaneId, kind: EditorCommandKind, nodeId: NodeId) => void;
  editorCommandHandled: (nonce: number) => void;

  addNode: (
    paneId: PaneId,
    docId: DocumentId,
    parentId: NodeId | null,
    title: string,
    afterSibling?: NodeId | null
  ) => Promise<void>;
  editBody: (
    paneId: PaneId,
    docId: DocumentId,
    nodeId: NodeId,
    blocks: BodyBlock[],
    base: BodyBlock[] | null
  ) => Promise<void>;
  renameNode: (docId: DocumentId, nodeId: NodeId, title: string) => Promise<void>;
  deleteSubtree: (docId: DocumentId, nodeId: NodeId) => Promise<void>;
  moveNode: (
    paneId: PaneId,
    docId: DocumentId,
    nodeId: NodeId,
    newParent: NodeId | null
  ) => Promise<void>;
  reorderNode: (
    docId: DocumentId,
    nodeId: NodeId,
    prevSibling: NodeId | null,
    nextSibling: NodeId | null
  ) => Promise<void>;
  addCheckpoint: (docId: DocumentId, note: string) => Promise<void>;

  inspectTombstone: (
    docId: DocumentId,
    entry: DiffEntry,
    tombstone: TombstoneRecord | null
  ) => void;
  markReviewed: (docId: DocumentId, targetHeads: string[]) => Promise<void>;
  settleClash: (
    docId: DocumentId,
    nodeId: NodeId,
    clashId: string,
    choice: ClashChoice
  ) => Promise<void>;
  refreshDigest: (docId: DocumentId) => Promise<void>;
  goLive: (docId: DocumentId) => void;
  showInvite: (docId: DocumentId) => void;
  stopLive: (docId: DocumentId) => void;
}

/** The section menu's actions for one pane's document: its editor's, and the outline's. */
export function sectionActionsFor(
  actions: PaneActions,
  paneId: PaneId,
  view: DocumentView | null,
  docId: DocumentId | null
): SectionMenuActions {
  return {
    openSection: (nodeId) => actions.revealSection(paneId, nodeId),
    runEditorCommand: (kind, nodeId) => actions.runEditorCommand(paneId, kind, nodeId),
    reorder: (nodeId, direction) => {
      const neighbours = view && reorderNeighbors(view.projected_tree, nodeId, direction);
      if (!docId || !neighbours) return;
      void actions.reorderNode(docId, nodeId, neighbours.prevSibling, neighbours.nextSibling);
    },
    moveToTopLevel: (nodeId) => {
      if (docId) void actions.moveNode(paneId, docId, nodeId, null);
    },
    setBranchExpanded: (rootId, expanded) => actions.setBranchExpanded(paneId, rootId, expanded),
  };
}

interface WorkspacePaneProps {
  pane: PaneState;
  /** The pane's document, or `null` at the home page and while it is read. */
  view: DocumentView | null;
  docTitle: string | null;
  /** The document, or the whole workspace, is still being read. */
  loading: boolean;
  rect: PaneRect;
  /** Several panes are open, so this one can be focused, moved and closed. */
  split: boolean;
  focused: boolean;
  /** A dialog covers the workspace. */
  inert: boolean;
  studyMode: StudyMode;
  hasProfile: boolean;
  /** What the home page offers, when the pane is there. */
  home: Omit<HomePageProps, "focused"> | null;
  digestWidth: number | null;
  digestCommand: DigestCommand | null;
  editorCommand: EditorCommand | null;
  /** What was last searched for, in any pane. */
  lastSearch: RefObject<string>;
  actions: PaneActions;
}

/** One pane of the workspace, wired to its own document and its own place in it. */
export const WorkspacePane = memo(function WorkspacePane({
  pane,
  view,
  docTitle,
  loading,
  rect,
  split,
  focused,
  inert,
  studyMode,
  hasProfile,
  home,
  digestWidth,
  digestCommand,
  editorCommand,
  lastSearch,
  actions,
}: WorkspacePaneProps) {
  const paneId = pane.id;
  const docId = view ? pane.docId : null;
  const tree = view?.projected_tree ?? null;
  const selectedNodeId = placeOf(pane).selected;
  const reveal = (nodeId: NodeId) => actions.revealSection(paneId, nodeId);

  // Ctrl/⌘+F: find in this pane's document, in place of the webview's own find bar.
  const find = useDocumentFind({
    docId,
    tree,
    selectedNodeId,
    paneId,
    enabled: focused && !inert && docId !== null,
    lastSearch,
    onReveal: reveal,
  });

  // Following someone: go where they go (`FR-041`), only when they move and not
  // on every outline refresh.
  const followedNodeId = useLive((s) => followedIn(s, docId, paneId)?.node_id ?? null);
  const latest = useRef({ tree, reveal });
  latest.current = { tree, reveal };
  useEffect(() => {
    if (followedNodeId && latest.current.tree?.nodes[followedNodeId]) {
      latest.current.reveal(followedNodeId);
    }
  }, [followedNodeId]);

  /** Runs an edit on the pane's document; with none open there is nothing to edit. */
  const onDocument = (run: (doc: DocumentId) => Promise<void>) =>
    docId ? run(docId) : Promise.resolve();

  return (
    <EditorPane
      paneId={paneId}
      rect={rect}
      split={split}
      focused={focused}
      onActivate={() => actions.focusPane(paneId)}
      onClose={() => actions.closePane(paneId)}
      getPaneMenu={() => actions.getPaneMenu(paneId)}
      onDragPane={(event) => actions.dragPane(paneId, event)}
      getHeaderMenu={() => actions.getHeaderMenu(paneId)}
      liveControl={
        <LiveTitleControl
          docId={docId}
          canGoLive={hasProfile && docId !== null}
          onGoLive={actions.goLive}
          onShowInvite={actions.showInvite}
          onStopLive={actions.stopLive}
        />
      }
      home={home && <HomePage {...home} focused={focused} />}
      editor={{
        docId,
        docTitle,
        loading,
        tree,
        selectedNodeId,
        checkpointBaselineHeads: view?.checkpoint_baseline_heads ?? null,
        onSelectNode: (nodeId) => actions.selectSection(paneId, nodeId),
        onAddNode: (parentId, title, afterSibling) =>
          onDocument((doc) => actions.addNode(paneId, doc, parentId, title, afterSibling)),
        onEditBody: (nodeId, blocks, base) =>
          onDocument((doc) => actions.editBody(paneId, doc, nodeId, blocks, base)),
        onRenameNode: (nodeId, title) =>
          onDocument((doc) => actions.renameNode(doc, nodeId, title)),
        onDeleteSubtree: (nodeId) => onDocument((doc) => actions.deleteSubtree(doc, nodeId)),
        onMoveNode: (nodeId, newParent) =>
          onDocument((doc) => actions.moveNode(paneId, doc, nodeId, newParent)),
        onReorderNode: (nodeId, prevSibling, nextSibling) =>
          onDocument((doc) => actions.reorderNode(doc, nodeId, prevSibling, nextSibling)),
        onAddRationaleCheckpoint: (note) => onDocument((doc) => actions.addCheckpoint(doc, note)),
        editorCommand,
        onEditorCommandHandled: actions.editorCommandHandled,
        sectionMenuActions: sectionActionsFor(actions, paneId, view, docId),
        find: find.highlight,
      }}
      digest={
        studyMode === "Review"
          ? {
              digest: view?.review_digest ?? null,
              open: pane.digestOpen,
              onOpenChange: (open) => actions.setDigestOpen(paneId, open),
              command: digestCommand,
              width: digestWidth,
              onWidthChange: actions.setDigestWidth,
              onOpenSection: reveal,
              onInspectTombstone: (entry, tombstone) => {
                if (docId) actions.inspectTombstone(docId, entry, tombstone);
              },
              onMarkReviewed: actions.markReviewed,
              onSettleClash: actions.settleClash,
              onRefresh: actions.refreshDigest,
            }
          : null
      }
    >
      <Presence value={find.open}>{() => <FindBar {...find.barProps} />}</Presence>
    </EditorPane>
  );
});
