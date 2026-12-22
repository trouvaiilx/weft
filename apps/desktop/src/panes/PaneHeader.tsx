import { useMemo, type ReactNode, type Ref } from "react";
import { ChevronRight, PanelRight } from "lucide-react";
import {
  ariaShortcut,
  formatShortcut,
  menuPositionFromEvent,
  useContextMenu,
  type MenuEntry,
} from "../components/ContextMenu";
import { DIGEST_SHORTCUT } from "../shortcuts";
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
  /** Right-click on the header's empty space: the window menu. */
  getHeaderMenu: () => MenuEntry[];
  /** Before the path: the grip, when panes can be rearranged. */
  leading?: ReactNode;
  /** After the controls: pane actions, when there is more than one pane. */
  trailing?: ReactNode;
}

/**
 * The bar above an editor: where you are, whether it is saved, who is here, and
 * the review digest's switch. It is also the window's drag handle, in place of
 * a title bar.
 */
export function PaneHeader({
  docId,
  docTitle,
  tree,
  selectedNodeId,
  onSelectNode,
  saveSlotRef,
  liveControl,
  digest,
  getHeaderMenu,
  leading,
  trailing,
}: PaneHeaderProps) {
  const domId = usePaneDomId();
  const { openMenu } = useContextMenu();
  const steps = useMemo(() => pathTo(tree, selectedNodeId), [tree, selectedNodeId]);

  return (
    <div
      className="pane-header"
      data-tauri-drag-region=""
      onContextMenu={(event) => {
        if (event.target instanceof Element && event.target.closest("button")) return;
        event.preventDefault();
        openMenu({
          label: "Window",
          items: getHeaderMenu(),
          ...menuPositionFromEvent(event, event.currentTarget),
        });
      }}
    >
      {leading}
      <nav className="pane-path" aria-label="Section path" data-tauri-drag-region="">
        <span
          className="pane-path-doc"
          data-truncate=""
          data-truncate-placement="bottom"
          data-tauri-drag-region=""
        >
          {docTitle ?? (docId ? "Untitled" : "No document open")}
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
                data-truncate=""
                data-truncate-placement="bottom"
                onClick={() => onSelectNode(step.id)}
              >
                {step.title}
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
        {trailing}
      </div>
    </div>
  );
}
