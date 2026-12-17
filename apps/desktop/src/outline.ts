import type { NodeId, ProjectedNode, ProjectedTree } from "./types/ipc";

/** Pure reads over the projected tree. Structure changes still go through weft-core. */

export function siblingsOf(tree: ProjectedTree, nodeId: NodeId): NodeId[] {
  const parentId = tree.nodes[nodeId]?.parent_id ?? null;
  if (parentId && tree.nodes[parentId]) {
    return tree.nodes[parentId].children;
  }
  return tree.roots;
}

export function collectSubtreeIds(tree: ProjectedTree, rootId: NodeId): Set<NodeId> {
  const result = new Set<NodeId>();
  const stack = [rootId];
  while (stack.length > 0) {
    const id = stack.pop();
    if (!id || result.has(id)) continue;
    result.add(id);
    const current: ProjectedNode | undefined = tree.nodes[id];
    if (current) {
      for (const childId of current.children) {
        stack.push(childId);
      }
    }
  }
  return result;
}

/** Ids of every node that has children, inside `rootId` (inclusive) or the whole tree. */
export function collectBranchIds(tree: ProjectedTree, rootId: NodeId | null): NodeId[] {
  const ids = rootId ? [...collectSubtreeIds(tree, rootId)] : Object.keys(tree.nodes);
  return ids.filter((id) => (tree.nodes[id]?.children.length ?? 0) > 0);
}

/** The node's ancestors, nearest first (stops at a cycle or a missing parent). */
export function ancestorsOf(tree: ProjectedTree, nodeId: NodeId): NodeId[] {
  const ancestors: NodeId[] = [];
  const seen = new Set<NodeId>([nodeId]);
  let cursor = tree.nodes[nodeId]?.parent_id ?? null;
  while (cursor && !seen.has(cursor) && tree.nodes[cursor]) {
    seen.add(cursor);
    ancestors.push(cursor);
    cursor = tree.nodes[cursor].parent_id;
  }
  return ancestors;
}

export interface ReorderNeighbors {
  prevSibling: NodeId | null;
  nextSibling: NodeId | null;
}

/**
 * Neighbours to hand `reorder_node` so the node lands one slot up or down,
 * or null when it is already at that edge.
 */
export function reorderNeighbors(
  tree: ProjectedTree,
  nodeId: NodeId,
  direction: "up" | "down"
): ReorderNeighbors | null {
  const siblings = siblingsOf(tree, nodeId);
  const index = siblings.indexOf(nodeId);
  if (direction === "up") {
    if (index <= 0) return null;
    return {
      prevSibling: index >= 2 ? siblings[index - 2] : null,
      nextSibling: siblings[index - 1],
    };
  }
  if (index < 0 || index >= siblings.length - 1) return null;
  return {
    prevSibling: siblings[index + 1],
    nextSibling: index + 2 < siblings.length ? siblings[index + 2] : null,
  };
}
