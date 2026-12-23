import { useMemo, type PointerEvent as ReactPointerEvent, type ReactNode, type Ref } from "react";
import { ChevronRight, GripVertical, PanelRight, SquareSplitHorizontal, X } from "lucide-react";
import {
  ariaShortcut,
  formatShortcut,
  menuPositionFromEvent,
  useContextMenu,
  type MenuEntry,
} from "../components/ContextMenu";
import { CLOSE_PANE_SHORTCUT, DIGEST_SHORTCUT } from "../shortcuts";
import { useDragRegion } from "../useAppWindow";
import type { DocumentId, NodeId, ProjectedTree } from "../types/ipc";
import { usePaneDomId } from "./paneDom";

function pathTo(tree: ProjectedTree | null, nodeId: NodeId | null): Array<{ id: NodeId; title: string }> {
  const steps: Array<{ id: NodeId; title: string }> = [];
  const visited = new Set<NodeId>();
  let cursor = nodeId;
  while (tree && cursor && !visited.has(cursor)) {
    visited.add(cursor);
    const node: ProjectedTree["nodes"][string] | undefined = tree.nodes[cursor];
    if (!node) break;
    steps.unshift({ id: node.id, title: node.title });
    cursor = node.parent_id;
  }
  return steps;
}

interface PaneHeaderProps {
  /** The pane shows the home page. */
  atHome: boolean;
  docId: DocumentId | null;
  docTitle: string | null;
  tree: ProjectedTree | null;
  selectedNodeId: NodeId | null;
  onSelectNode: (nodeId: NodeId) => void;
  /** The editor shows its save state here (a portal). */
  saveSlotRef: Ref<HTMLSpanElement>;
  liveControl: ReactNode;
  /** Absent in `SilentMerge`, which has no digest. */
  digest: { open: boolean; count: number; onToggle: () => void } | null;
  /** Right-click on the header's empty space. */
  getHeaderMenu: () => MenuEntry[];
  /** The header lies along the window's top edge, so dragging it moves the window. */
  dragsWindow: boolean;
  /** One of several panes: it can be closed. */
  split: boolean;
  /** Splitting, moving and closing. */
  getPaneMenu: () => MenuEntry[];
  /** A press on the grip, which may become a drag. */
  onDragPane: (event: ReactPointerEvent<HTMLElement>) => void;
  onClose: () => void;
}

/**
 * The bar above an editor: where you are, whether it is saved, who is here, and
 * the review digest's switch. It is also the window's drag handle, in place of
 * a title bar.
 */
export function PaneHeader({
  atHome,
  docId,
  docTitle,
  tree,
  selectedNodeId,
  onSelectNode,
  saveSlotRef,
  liveControl,
  digest,
  getHeaderMenu,
  dragsWindow,
  split,
  getPaneMenu,
  onDragPane,
  onClose,
}: PaneHeaderProps) {
  const domId = usePaneDomId();
  const { openMenu, openOwner } = useContextMenu();
  const dragRegion = useDragRegion(dragsWindow);
  const menuOwner = domId("pane-menu");
  const steps = useMemo(() => pathTo(tree, selectedNodeId), [tree, selectedNodeId]);

  /** Alone it splits; among others it is also the grip that moves the pane. */
  const paneMenuButton = (docId || split) && (
    <button
      type="button"
      className={split ? "header-btn pane-menu-btn pane-grip" : "header-btn pane-menu-btn"}
      aria-label={split ? "Pane options" : "Split view"}
      aria-haspopup="menu"
      aria-expanded={openOwner === menuOwner}
      data-tooltip={split ? "Drag to move, click for options" : "Split view"}
      onPointerDown={split ? onDragPane : undefined}
      onClick={(event) =>
        openMenu({
          label: "Pane options",
          items: getPaneMenu(),
          anchor: event.currentTarget,
          align: split ? "start" : "end",
          owner: menuOwner,
          returnFocus: event.currentTarget,
        })
      }
    >
      {split ? (
        <GripVertical size={16} aria-hidden="true" />
      ) : (
        <SquareSplitHorizontal size={16} aria-hidden="true" />
      )}
    </button>
  );

  return (
    <div
      className="pane-header"
      data-tauri-drag-region={dragRegion}
      onContextMenu={(event) => {
        if (event.target instanceof Element && event.target.closest("button")) return;
        event.preventDefault();
        openMenu({
          label: "Pane options",
          items: getHeaderMenu(),
          ...menuPositionFromEvent(event, event.currentTarget),
        });
      }}
    >
      {split && paneMenuButton}
      <nav className="pane-path" aria-label="Section path" data-tauri-drag-region={dragRegion}>
        <span
          className="pane-path-doc"
          data-truncate=""
          data-truncate-placement="bottom"
          data-tauri-drag-region={dragRegion}
        >
          {docTitle ?? (atHome ? "Home" : docId ? "Untitled" : "")}
        </span>
        {steps.length > 2 && (
          <span className="pane-path-more" aria-hidden="true">
            <ChevronRight size={14} />…
          </span>
        )}
        {steps.map((step, index) => {
          const isCurrent = index === steps.length - 1;
          return (
            <span
              key={step.id}
              className="pane-path-step"
              data-current={isCurrent ? "true" : undefined}
            >
              <ChevronRight size={14} aria-hidden="true" />
              <button
                type="button"
                className="pane-path-btn"
                aria-current={isCurrent ? "page" : undefined}
                data-truncate-host=""
                onClick={() => onSelectNode(step.id)}
              >
                <span data-truncate="" data-truncate-placement="bottom">
                  {step.title}
                </span>
              </button>
            </span>
          );
        })}
      </nav>

      <div className="pane-header-actions">
        <span ref={saveSlotRef} className="pane-save-slot" />
        {liveControl}
        {digest && (
          <button
            type="button"
            className="header-btn"
            aria-label={digest.open ? "Collapse review digest" : "Expand review digest"}
            aria-expanded={digest.open}
            aria-controls={digest.open ? domId("review-drawer") : undefined}
            aria-keyshortcuts={ariaShortcut(DIGEST_SHORTCUT)}
            data-tooltip={
              digest.count > 0
                ? `Review digest: ${digest.count} unreviewed`
                : "Review digest: all reviewed"
            }
            data-tooltip-keys={formatShortcut(DIGEST_SHORTCUT)}
            data-digest-toggle=""
            onClick={digest.onToggle}
          >
            <PanelRight size={16} aria-hidden="true" />
            {digest.count > 0 && (
              <span className="count-badge" aria-hidden="true">
                {digest.count}
              </span>
            )}
          </button>
        )}
        {!split && paneMenuButton}
        {split && (
          <button
            type="button"
            className="header-btn"
            aria-label="Close pane"
            aria-keyshortcuts={ariaShortcut(CLOSE_PANE_SHORTCUT)}
            data-tooltip="Close pane"
            data-tooltip-keys={formatShortcut(CLOSE_PANE_SHORTCUT)}
            onClick={onClose}
          >
            <X size={16} aria-hidden="true" />
          </button>
        )}
      </div>
    </div>
  );
}
