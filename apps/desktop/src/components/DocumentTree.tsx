import {
  useCallback,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { ChevronRight, MoreHorizontal } from "lucide-react";
import { OutlinePeers } from "../live/LiveUi";
import {
  outlinePresence,
  sameOutlinePresence,
  useLive,
  type OutlinePresence,
} from "../live/liveStore";
import type { DocumentId, NodeId, ProjectedTree, SemanticFacet, StudyMode } from "../types/ipc";
import { menuPositionFromEvent, useContextMenu, type MenuEntry } from "./ContextMenu";

interface DocumentTreeProps {
  /** The document, for who is in which section when it is live (Stage 6f). */
  docId?: DocumentId | null;
  tree: ProjectedTree;
  selectedNodeId: NodeId | null;
  expandedIds: ReadonlySet<NodeId>;
  onToggleExpand: (nodeId: NodeId) => void;
  onSetExpanded: (nodeId: NodeId, expanded: boolean) => void;
  onSelectNode: (nodeId: NodeId) => void;
  studyMode: StudyMode;
  facetsByNodeId: Map<NodeId, SemanticFacet[]>;
  /** Items for the row's right-click and ⋯ menu. */
  getNodeMenu?: (nodeId: NodeId) => MenuEntry[];
  /** A press on a row, which may become a drag into the editor area. */
  onDragNode?: (event: ReactPointerEvent<HTMLElement>, nodeId: NodeId) => void;
}

export interface FacetSegmentMeta {
  key: string;
  label: string;
}

export function getFacetMeta(facet: SemanticFacet): FacetSegmentMeta {
  if (facet === "Add") return { key: "add", label: "Add" };
  if (facet === "Delete") return { key: "delete", label: "Delete" };
  if ("Rename" in facet) return { key: "rename", label: "Rename" };
  if ("Edit" in facet) return { key: "edit", label: "Edit" };
  if ("Move" in facet) return { key: "move", label: "Move" };
  if ("Rescued" in facet) return { key: "rescued", label: "Rescued" };
  return { key: "cycle-resolved", label: "CycleResolved" };
}

export function uniqueFacetSegments(facets: SemanticFacet[]): FacetSegmentMeta[] {
  const seen = new Set<string>();
  const out: FacetSegmentMeta[] = [];
  for (const facet of facets) {
    const meta = getFacetMeta(facet);
    if (!seen.has(meta.key)) {
      seen.add(meta.key);
      out.push(meta);
    }
  }
  return out;
}

function collectDescendantFacets(
  tree: ProjectedTree,
  rootId: NodeId,
  facetsByNodeId: Map<NodeId, SemanticFacet[]>
): SemanticFacet[] {
  const out: SemanticFacet[] = [];
  const rootNode = tree.nodes[rootId];
  if (!rootNode) return out;
  const visited = new Set<NodeId>([rootId]);
  const stack: NodeId[] = [];
  for (let i = rootNode.children.length - 1; i >= 0; i -= 1) {
    stack.push(rootNode.children[i]);
  }
  while (stack.length > 0) {
    const id = stack.pop();
    if (!id || visited.has(id)) continue;
    visited.add(id);
    const childFacets = facetsByNodeId.get(id);
    if (childFacets && childFacets.length > 0) {
      out.push(...childFacets);
    }
    const childNode = tree.nodes[id];
    if (childNode) {
      for (let i = childNode.children.length - 1; i >= 0; i -= 1) {
        stack.push(childNode.children[i]);
      }
    }
  }
  return out;
}

export function DocumentTree({
  docId = null,
  tree,
  selectedNodeId,
  expandedIds,
  onToggleExpand,
  onSetExpanded,
  onSelectNode,
  studyMode,
  facetsByNodeId,
  getNodeMenu,
  onDragNode,
}: DocumentTreeProps) {
  const itemRefs = useRef<Map<NodeId, HTMLLIElement>>(new Map());
  const [focusedNodeId, setFocusedNodeId] = useState<NodeId | null>(null);

  // Who is where (Stage 6f, `FR-041`): re-renders only when someone changes
  // section or starts or stops typing, not when a caret moves. Someone inside
  // a collapsed branch shows on the closest row that is visible.
  const presence = useLive(
    useCallback((s) => outlinePresence(s, docId), [docId]),
    sameOutlinePresence
  );
  const presenceByNode = useMemo(() => {
    if (presence.size === 0) return presence;
    const shown = new Map<NodeId, OutlinePresence[]>();
    for (const [nodeId, peers] of presence) {
      const chain: NodeId[] = [];
      const seen = new Set<NodeId>();
      let cursor: NodeId | null = nodeId;
      while (cursor && tree.nodes[cursor] && !seen.has(cursor)) {
        seen.add(cursor);
        chain.unshift(cursor);
        cursor = tree.nodes[cursor].parent_id;
      }
      if (chain.length === 0) continue;
      let visible = chain[0];
      for (let i = 0; i < chain.length - 1 && expandedIds.has(chain[i]); i += 1) {
        visible = chain[i + 1];
      }
      shown.set(visible, [...(shown.get(visible) ?? []), ...peers]);
    }
    return shown;
  }, [presence, tree, expandedIds]);
  const { openMenu, openOwner } = useContextMenu();

  function openNodeMenu(
    nodeId: NodeId,
    trigger: HTMLElement,
    event?: ReactMouseEvent<HTMLElement>
  ) {
    if (!getNodeMenu) return;
    const items = getNodeMenu(nodeId);
    if (items.length === 0) return;
    const row = itemRefs.current.get(nodeId)?.querySelector<HTMLElement>(".doc-tree-row");
    const anchor = row ?? trigger;
    openMenu({
      label: `${tree.nodes[nodeId]?.title ?? "Section"} options`,
      items,
      owner: `node:${nodeId}`,
      align: event ? "start" : "end",
      returnFocus: itemRefs.current.get(nodeId) ?? trigger,
      ...(event ? menuPositionFromEvent(event, anchor) : { anchor }),
    });
  }

  const visibleNodeIds = useMemo(() => {
    const list: NodeId[] = [];
    const visit = (ids: NodeId[]) => {
      for (const id of ids) {
        const node = tree.nodes[id];
        if (!node) continue;
        list.push(id);
        if (node.children.length > 0 && expandedIds.has(id)) {
          visit(node.children);
        }
      }
    };
    visit(tree.roots);
    return list;
  }, [tree, expandedIds]);

  const activeTabNodeId = useMemo(() => {
    if (focusedNodeId && visibleNodeIds.includes(focusedNodeId)) {
      return focusedNodeId;
    }
    if (selectedNodeId && visibleNodeIds.includes(selectedNodeId)) {
      return selectedNodeId;
    }
    return visibleNodeIds[0] ?? null;
  }, [focusedNodeId, selectedNodeId, visibleNodeIds]);

  function focusItem(nodeId: NodeId) {
    setFocusedNodeId(nodeId);
    const el = itemRefs.current.get(nodeId);
    if (el) {
      el.focus();
    }
  }

  function handleKeyDown(event: KeyboardEvent<HTMLLIElement>, nodeId: NodeId) {
    const node = tree.nodes[nodeId];
    // Alt with an arrow goes back, forward or to the next section, from here too.
    if (!node || event.altKey) return;

    const currentIdx = visibleNodeIds.indexOf(nodeId);

    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
      event.preventDefault();
      event.stopPropagation();
      setFocusedNodeId(nodeId);
      openNodeMenu(nodeId, event.currentTarget);
      return;
    }

    switch (event.key) {
      case "ArrowDown": {
        event.preventDefault();
        event.stopPropagation();
        if (currentIdx >= 0 && currentIdx + 1 < visibleNodeIds.length) {
          focusItem(visibleNodeIds[currentIdx + 1]);
        }
        break;
      }
      case "ArrowUp": {
        event.preventDefault();
        event.stopPropagation();
        if (currentIdx > 0) {
          focusItem(visibleNodeIds[currentIdx - 1]);
        }
        break;
      }
      case "ArrowRight": {
        event.preventDefault();
        event.stopPropagation();
        if (node.children.length > 0) {
          if (!expandedIds.has(nodeId)) {
            onSetExpanded(nodeId, true);
          } else {
            focusItem(node.children[0]);
          }
        }
        break;
      }
      case "ArrowLeft": {
        event.preventDefault();
        event.stopPropagation();
        if (node.children.length > 0 && expandedIds.has(nodeId)) {
          onSetExpanded(nodeId, false);
        } else if (node.parent_id && tree.nodes[node.parent_id]) {
          focusItem(node.parent_id);
        }
        break;
      }
      case "Enter":
      case " ": {
        event.preventDefault();
        event.stopPropagation();
        setFocusedNodeId(nodeId);
        onSelectNode(nodeId);
        break;
      }
      case "Home": {
        event.preventDefault();
        event.stopPropagation();
        if (visibleNodeIds.length > 0) {
          focusItem(visibleNodeIds[0]);
        }
        break;
      }
      case "End": {
        event.preventDefault();
        event.stopPropagation();
        if (visibleNodeIds.length > 0) {
          focusItem(visibleNodeIds[visibleNodeIds.length - 1]);
        }
        break;
      }
      default: {
        // Typeahead: a printable character jumps to the next visible section whose
        // title starts with it, matching native tree controls.
        if (
          event.key.length === 1 &&
          event.key.trim() !== "" &&
          !event.metaKey &&
          !event.ctrlKey &&
          !event.altKey
        ) {
          const letter = event.key.toLocaleLowerCase();
          for (let step = 1; step <= visibleNodeIds.length; step += 1) {
            const candidateId =
              visibleNodeIds[(currentIdx + step) % visibleNodeIds.length];
            const candidate = tree.nodes[candidateId];
            if (candidate?.title.trim().toLocaleLowerCase().startsWith(letter)) {
              event.preventDefault();
              event.stopPropagation();
              focusItem(candidateId);
              break;
            }
          }
        }
        break;
      }
    }
  }

  function renderBranch(nodeIds: NodeId[], depth: number) {
    return nodeIds.map((nodeId) => {
      const node = tree.nodes[nodeId];
      if (!node) return null;
      const hasChildren = node.children.length > 0;
      const isExpanded = expandedIds.has(nodeId);
      const isSelected = selectedNodeId === nodeId;
      const isTabbable = activeTabNodeId === nodeId;
      const directFacets =
        studyMode === "Review" ? (facetsByNodeId.get(nodeId) ?? []) : [];
      const rolledUpFacets =
        studyMode === "Review" && hasChildren && !isExpanded
          ? collectDescendantFacets(tree, nodeId, facetsByNodeId)
          : [];
      const facets =
        directFacets.length > 0 || rolledUpFacets.length > 0
          ? [...directFacets, ...rolledUpFacets]
          : [];
      const segments = uniqueFacetSegments(facets);
      const isDescendantRollup =
        directFacets.length === 0 && rolledUpFacets.length > 0;

      return (
        <li
          key={nodeId}
          ref={(el) => {
            if (el) {
              itemRefs.current.set(nodeId, el);
            } else {
              itemRefs.current.delete(nodeId);
            }
          }}
          role="treeitem"
          aria-label={node.title}
          aria-level={depth + 1}
          aria-expanded={hasChildren ? isExpanded : undefined}
          aria-selected={isSelected}
          tabIndex={isTabbable ? 0 : -1}
          className="doc-tree-item"
          data-truncate-host=""
          data-menu-open={openOwner === `node:${nodeId}` ? "true" : undefined}
          onKeyDown={(e) => handleKeyDown(e, nodeId)}
          onFocus={(e) => {
            if (e.target === e.currentTarget) setFocusedNodeId(nodeId);
          }}
          onClick={(e) => {
            e.stopPropagation();
            setFocusedNodeId(nodeId);
            onSelectNode(nodeId);
          }}
        >
          <div
            className="doc-tree-row"
            data-truncate-anchor=""
            onPointerDown={(e) => {
              if (e.target instanceof Element && e.target.closest("button")) return;
              onDragNode?.(e, nodeId);
            }}
            onContextMenu={(e) => {
              if (!getNodeMenu) return;
              e.preventDefault();
              e.stopPropagation();
              setFocusedNodeId(nodeId);
              openNodeMenu(nodeId, e.currentTarget, e);
            }}
          >
            <span className="provenance-thread-slot">
              {studyMode === "Review" && segments.length > 0 && (
                <span
                  className="provenance-thread-pip"
                  data-node-provenance={nodeId}
                  data-provenance-rollup={isDescendantRollup ? "true" : undefined}
                  aria-label={
                    isDescendantRollup
                      ? `Contains changes: ${segments.map((s) => s.label).join(", ")}`
                      : `Changed: ${segments.map((s) => s.label).join(", ")}`
                  }
                  data-tooltip={
                    isDescendantRollup
                      ? `Contains unreviewed child changes: ${segments.map((s) => s.label).join(", ")}`
                      : segments.map((s) => s.label).join(", ")
                  }
                >
                  {segments.map((seg) => (
                    <span
                      key={seg.key}
                      className={`provenance-seg provenance-seg--${seg.key}`}
                    />
                  ))}
                </span>
              )}
            </span>

            {hasChildren ? (
              <button
                type="button"
                className="tree-toggle-btn"
                tabIndex={-1}
                aria-label={
                  isExpanded
                    ? `Collapse ${node.title}`
                    : `Expand ${node.title}`
                }
                onClick={(e) => {
                  e.stopPropagation();
                  onToggleExpand(nodeId);
                }}
              >
                <ChevronRight
                  size={14}
                  aria-hidden="true"
                  className="tree-toggle-icon"
                  data-expanded={isExpanded ? "true" : undefined}
                />
              </button>
            ) : (
              <span className="tree-leaf-spacer" aria-hidden="true" />
            )}

            <span className="tree-node-title" data-truncate="">
              {node.title}
            </span>

            {presenceByNode.get(nodeId) && <OutlinePeers peers={presenceByNode.get(nodeId)!} />}

            {getNodeMenu && (
              <button
                type="button"
                className="row-more tree-row-more"
                tabIndex={-1}
                aria-label="Section options"
                data-tooltip="More"
                aria-haspopup="menu"
                aria-expanded={openOwner === `node:${nodeId}`}
                onClick={(e) => {
                  e.stopPropagation();
                  setFocusedNodeId(nodeId);
                  openNodeMenu(nodeId, e.currentTarget);
                }}
              >
                <MoreHorizontal size={16} aria-hidden="true" />
              </button>
            )}
          </div>

          {hasChildren && isExpanded && (
            <ul role="group" className="doc-tree-group">
              {renderBranch(node.children, depth + 1)}
            </ul>
          )}
        </li>
      );
    });
  }

  return (
    <ul role="tree" aria-label="Document outline" className="doc-tree">
      {renderBranch(tree.roots, 0)}
    </ul>
  );
}
