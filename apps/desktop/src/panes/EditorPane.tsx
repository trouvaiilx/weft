import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
  type UIEvent,
} from "react";
import type { MenuEntry } from "../components/ContextMenu";
import { NodeEditor, type NodeEditorProps } from "../components/NodeEditor";
import { announce } from "../components/LiveAnnouncer";
import { DRAWER_PANEL, PanelResizer } from "../components/PanelResizer";
import { Presence } from "../components/Presence";
import { ReviewDigestPanel, digestCount } from "../components/ReviewDigestPanel";
import type {
  ClashChoice,
  DiffDigest,
  DiffEntry,
  DocumentId,
  NodeId,
  TombstoneRecord,
} from "../types/ipc";
import type { PaneRect } from "./layout";
import { PaneHeader } from "./PaneHeader";
import { PaneIdProvider, paneDomId } from "./paneDom";
import { useCompactPane } from "./useCompactPane";

/** Shows or toggles one pane's digest from elsewhere: a shortcut, a notice. */
export interface DigestCommand {
  kind: "show" | "toggle";
  nonce: number;
}

export interface PaneDigestProps {
  digest: DiffDigest | null;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** The last command for this pane; it runs once, when its nonce is new. */
  command: DigestCommand | null;
  /** One width for every pane's digest, or `null` for the layout's default. */
  width: number | null;
  onWidthChange: (width: number | null) => void;
  onOpenSection: (nodeId: NodeId) => void;
  onInspectTombstone: (entry: DiffEntry, tombstone: TombstoneRecord | null) => void;
  onMarkReviewed: (docId: DocumentId, targetHeads: string[]) => Promise<void>;
  onSettleClash: (
    docId: DocumentId,
    nodeId: NodeId,
    clashId: string,
    choice: ClashChoice
  ) => Promise<void>;
  onRefresh: (docId: DocumentId) => Promise<void>;
}

/** A rectangle of the editor area as the pane's position. */
export function paneStyle(rect: PaneRect) {
  const percent = (value: number) => `${value * 100}%`;
  return {
    left: percent(rect.x),
    top: percent(rect.y),
    width: percent(rect.width),
    height: percent(rect.height),
  };
}

interface EditorPaneProps {
  paneId: string;
  /** Its part of the editor area, in fractions of it. */
  rect: PaneRect;
  /** One of several panes, so it shows which has the focus and can be closed. */
  split: boolean;
  focused: boolean;
  /** Something in the pane was pressed or focused. */
  onActivate: () => void;
  onClose: () => void;
  getPaneMenu: () => MenuEntry[];
  /** Shown in place of the editor with no document open. */
  home: ReactNode;
  editor: Omit<NodeEditorProps, "saveSlot" | "changes">;
  /** `null` in `SilentMerge`, which has no digest. */
  digest: PaneDigestProps | null;
  liveControl: ReactNode;
  getHeaderMenu: () => MenuEntry[];
  onDragPane: (event: ReactPointerEvent<HTMLElement>) => void;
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
  rect,
  split,
  focused,
  onActivate,
  onClose,
  getPaneMenu,
  onDragPane,
  home,
  editor,
  digest,
  liveControl,
  getHeaderMenu,
  children,
}: EditorPaneProps) {
  const [saveSlot, setSaveSlot] = useState<HTMLSpanElement | null>(null);
  const paneRef = useRef<HTMLElement>(null);
  const measured = useCompactPane(paneRef, rect.width);
  const compact = measured ?? false;
  const [peeking, setPeeking] = useState(false);
  const { docId, docTitle, tree, selectedNodeId } = editor;

  const digestShown =
    digest !== null && docId !== null && measured !== null && (compact ? peeking : digest.open);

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

  const command = digest?.command ?? null;
  const seenCommand = useRef(command?.nonce ?? null);
  useEffect(() => {
    if (!command || seenCommand.current === command.nonce) return;
    seenCommand.current = command.nonce;
    setDigestShownRef.current(command.kind === "show" || !digestShownRef.current);
  }, [command]);

  // Coming back to a section finds it scrolled as it was left, in this pane.
  const sectionKey = `${docId}:${selectedNodeId}`;
  const scrollByKey = useRef(new Map<string, number>());
  const sectionKeyRef = useRef(sectionKey);
  useLayoutEffect(() => {
    sectionKeyRef.current = sectionKey;
    const page = paneRef.current?.querySelector(".node-editor");
    const top = scrollByKey.current.get(sectionKey);
    if (page && top) page.scrollTop = top;
  }, [sectionKey]);
  function rememberScroll(event: UIEvent<HTMLElement>) {
    if (event.target instanceof HTMLElement && event.target.classList.contains("node-editor")) {
      scrollByKey.current.set(sectionKeyRef.current, event.target.scrollTop);
    }
  }

  // "Go to section" shows what changed there, until the section is left. The
  // entry is looked up each time: a newer digest brings newer changes with it,
  // and marking them reviewed takes them away.
  const [shownChange, setShownChange] = useState<{ section: string; nonce: number } | null>(null);
  const changesHere = shownChange?.section === sectionKey;
  useEffect(() => {
    if (!changesHere) setShownChange(null);
  }, [changesHere]);
  const changedEntry =
    changesHere && digest
      ? digest.digest?.entries.find((entry) => entry.node_id === selectedNodeId)
      : undefined;

  function goToSection(nodeId: NodeId) {
    digest?.onOpenSection(nodeId);
    setShownChange((previous) => ({
      section: `${docId}:${nodeId}`,
      nonce: (previous?.nonce ?? 0) + 1,
    }));
    announce(`${tree?.nodes[nodeId]?.title ?? "Section"} opened with its changes shown`);
    if (compact) closePeek();
  }

  function closePeek() {
    setPeeking(false);
    paneRef.current?.querySelector<HTMLElement>("[data-digest-toggle]")?.focus({ preventScroll: true });
  }

  const atTop = rect.y < 0.001;

  return (
    <PaneIdProvider value={paneId}>
      <section
        ref={paneRef}
        className="pane"
        data-pane-id={paneId}
        data-compact={compact ? "true" : undefined}
        data-split={split ? "true" : undefined}
        data-focused={split && focused ? "true" : undefined}
        data-edge-top={atTop ? "" : undefined}
        data-edge-right={rect.x + rect.width > 0.999 ? "" : undefined}
        data-edge-left={rect.x < 0.001 ? "" : undefined}
        style={paneStyle(rect)}
        tabIndex={-1}
        aria-label={docTitle ?? "Home"}
        onPointerDownCapture={focused ? undefined : onActivate}
        onFocusCapture={focused ? undefined : onActivate}
        onAnimationEnd={(event) => {
          if (event.animationName === "pane-flash") event.currentTarget.removeAttribute("data-flash");
        }}
      >
        <PaneHeader
          atHome={home !== null}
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
          dragsWindow={atTop}
          split={split}
          getPaneMenu={getPaneMenu}
          onDragPane={onDragPane}
          onClose={onClose}
        />
        <div className="pane-body">
          <div
            className="pane-editor"
            onScrollCapture={rememberScroll}
            onPointerDownCapture={compact && peeking ? () => setPeeking(false) : undefined}
          >
            {home ?? (
              <NodeEditor
                key={docId ?? "no-doc"}
                {...editor}
                saveSlot={saveSlot}
                changes={
                  changedEntry && shownChange
                    ? {
                        entry: changedEntry,
                        nonce: shownChange.nonce,
                        onHide: () => setShownChange(null),
                      }
                    : null
                }
              />
            )}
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
                    onGoToSection={goToSection}
                    onInspectTombstone={digest.onInspectTombstone}
                    onMarkReviewed={digest.onMarkReviewed}
                    onSettleClash={digest.onSettleClash}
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
