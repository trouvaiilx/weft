import type { NodeId, ProjectedTree } from "./types/ipc";

/** Find in the open document: plain, case-insensitive text search over sections. */

export type FindField = "title" | "body";

export interface FindMatch {
  nodeId: NodeId;
  field: FindField;
  start: number;
  end: number;
  /** Which occurrence this is within its field (0-based). */
  occurrence: number;
}

/** The match the find bar is on, as the editor needs it to highlight. */
export interface FindHighlight {
  query: string;
  current: { nodeId: NodeId; field: FindField; occurrence: number } | null;
}

function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/** Every occurrence of `query` in `text`, ignoring case, as `[start, end)` offsets. */
export function findOccurrences(text: string, query: string): Array<[number, number]> {
  if (!query) return [];
  const pattern = new RegExp(escapeRegExp(query), "giu");
  const ranges: Array<[number, number]> = [];
  for (const match of text.matchAll(pattern)) {
    const start = match.index ?? 0;
    ranges.push([start, start + match[0].length]);
  }
  return ranges;
}

/** Sections in the order the outline shows them: depth-first from the roots. */
export function outlineOrder(tree: ProjectedTree): NodeId[] {
  const order: NodeId[] = [];
  const seen = new Set<NodeId>();
  const visit = (id: NodeId) => {
    const node = tree.nodes[id];
    if (!node || seen.has(id)) return;
    seen.add(id);
    order.push(id);
    node.children.forEach(visit);
  };
  tree.roots.forEach(visit);
  return order;
}

/** All matches in outline order; within a section, its title before its text. */
export function searchOutline(tree: ProjectedTree, query: string): FindMatch[] {
  const matches: FindMatch[] = [];
  if (!query) return matches;
  for (const nodeId of outlineOrder(tree)) {
    const node = tree.nodes[nodeId];
    for (const field of ["title", "body"] as const) {
      findOccurrences(node[field], query).forEach(([start, end], occurrence) => {
        matches.push({ nodeId, field, start, end, occurrence });
      });
    }
  }
  return matches;
}

/**
 * Where a new search starts: the first match in or after `fromNodeId` in
 * outline order, wrapping round to the first match; -1 when there are none.
 */
export function firstMatchFrom(
  matches: FindMatch[],
  tree: ProjectedTree,
  fromNodeId: NodeId | null
): number {
  if (matches.length === 0) return -1;
  if (!fromNodeId) return 0;
  const rank = new Map(outlineOrder(tree).map((id, index) => [id, index]));
  const from = rank.get(fromNodeId);
  if (from === undefined) return 0;
  const index = matches.findIndex((match) => (rank.get(match.nodeId) ?? -1) >= from);
  return index === -1 ? 0 : index;
}
