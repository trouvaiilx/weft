import { useEffect, useRef, useState, type ReactNode } from "react";
import type { MenuEntry } from "../components/ContextMenu";
import { NodeEditor, type NodeEditorProps } from "../components/NodeEditor";
import { DRAWER_PANEL, PanelResizer } from "../components/PanelResizer";
import { Presence } from "../components/Presence";
import { ReviewDigestPanel, digestCount } from "../components/ReviewDigestPanel";
import type { DiffDigest, DiffEntry, DocumentId, NodeId, TombstoneRecord } from "../types/ipc";
import { PaneHeader } from "./PaneHeader";
import { PaneIdProvider, paneDomId } from "./paneDom";
import { useCompactPane } from "./useCompactPane";

export interface PaneDigestProps {
  digest: DiffDigest | null;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Bumped to show the digest from elsewhere (a shortcut, a notice). */
  showNonce: number;
  /** Bumped to show or hide it from the keyboard. */
  toggleNonce: number;
  /** One width for every pane's digest, or `null` for the layout's default. */
  width: number | null;
  onWidthChange: (width: number | null) => void;
  onOpenSection: (nodeId: NodeId) => void;
  onInspectTombstone: (entry: DiffEntry, tombstone: TombstoneRecord | null) => void;
  onMarkReviewed: (docId: DocumentId, targetHeads: string[]) => Promise<void>;
  onRefresh: (docId: DocumentId) => Promise<void>;
}

/** Which edges of the workspace a pane touches: the top row carries window controls. */
export interface PaneEdges {
  top: boolean;
  right: boolean;
  left: boolean;
}

interface EditorPaneProps {
  paneId: string;
  edges: PaneEdges;
  editor: Omit<NodeEditorProps, "saveSlot">;
  /** `null` in `SilentMerge`, which has no digest. */
  digest: PaneDigestProps | null;
  liveControl: ReactNode;
  getHeaderMenu: () => MenuEntry[];
  /** The find bar, when this is the pane it searches. */
  children?: ReactNode;
}

/**
 * One editor with its own header and review digest: a document's whole view.
 *
 * The digest docks beside the editor where both fit. In a narrower pane it is
 * laid over the editor on request and gets out of the way again (Escape, a
 * press in the editor, or opening a section), so it never squeezes the text;
 * the docked choice is kept for when there is room.
 */
export function EditorPane({
  paneId,
  edges,
  editor,
  digest,
  liveControl,
  getHeaderMenu,
  children,
}: EditorPaneProps) {
  const [saveSlot, setSaveSlot] = useState<HTMLSpanElement | null>(null);
  const paneRef = useRef<HTMLElement>(null);
  const compact = useCompactPane(paneRef);
  const [peeking, setPeeking] = useState(false);
  const { docId, docTitle, tree, selectedNodeId } = editor;

  const digestShown = digest !== null && docId !== null && (compact ? peeking : digest.open);

  function setDigestShown(shown: boolean) {
    if (compact) setPeeking(shown);
    else digest?.onOpenChange(shown);
  }
  const setDigestShownRef = useRef(setDigestShown);
  setDigestShownRef.current = setDigestShown;
  const digestShownRef = useRef(digestShown);
  digestShownRef.current = digestShown;

  useEffect(() => {
    if (!compact) setPeeking(false);
  }, [compact]);

  const showNonce = digest?.showNonce ?? 0;
  const toggleNonce = digest?.toggleNonce ?? 0;
  const seenNonces = useRef({ show: showNonce, toggle: toggleNonce });
  useEffect(() => {
    const seen = seenNonces.current;
    if (seen.show !== showNonce) setDigestShownRef.current(true);
    if (seen.toggle !== toggleNonce) setDigestShownRef.current(!digestShownRef.current);
    seenNonces.current = { show: showNonce, toggle: toggleNonce };
  }, [showNonce, toggleNonce]);

  function closePeek() {
    setPeeking(false);
    paneRef.current?.querySelector<HTMLElement>("[data-digest-toggle]")?.focus({ preventScroll: true });
  }

  return (
    <PaneIdProvider value={paneId}>
      <section
        ref={paneRef}
        className="pane"
        data-pane-id={paneId}
        data-compact={compact ? "true" : undefined}
        data-edge-top={edges.top ? "" : undefined}
        data-edge-right={edges.right ? "" : undefined}
        data-edge-left={edges.left ? "" : undefined}
        aria-label={docTitle ?? "Empty pane"}
      >
        <PaneHeader
          docId={docId}
          docTitle={docTitle}
          tree={tree}
          selectedNodeId={selectedNodeId}
          onSelectNode={editor.onSelectNode}
          saveSlotRef={setSaveSlot}
          liveControl={liveControl}
          digest={
            digest && docId
              ? {
                  open: digestShown,
                  count: digestCount(digest.digest),
                  onToggle: () => setDigestShown(!digestShown),
                }
              : null
          }
          getHeaderMenu={getHeaderMenu}
        />
        <div className="pane-body">
          <div
            className="pane-editor"
            onPointerDownCapture={compact && peeking ? () => setPeeking(false) : undefined}
          >
            <NodeEditor key={docId ?? "no-doc"} {...editor} saveSlot={saveSlot} />
            {children}
          </div>
          <Presence value={digestShown}>
            {() =>
              digest && (
                <>
                  <ReviewDigestPanel
                    docId={docId}
                    digest={digest.digest}
                    tree={tree}
                    overlay={compact}
                    onClose={closePeek}
                    onSelectNode={(nodeId) => {
                      digest.onOpenSection(nodeId);
                      if (compact) setPeeking(false);
                    }}
                    onInspectTombstone={digest.onInspectTombstone}
                    onMarkReviewed={digest.onMarkReviewed}
                    onRefreshDigest={digest.onRefresh}
                  />
                  <PanelResizer
                    config={DRAWER_PANEL}
                    width={digest.width}
                    onChange={digest.onWidthChange}
                    controls={paneDomId("review-drawer", paneId)}
                  />
                </>
              )
            }
          </Presence>
        </div>
      </section>
    </PaneIdProvider>
  );
}
