import type { DocumentId, NodeId } from "../types/ipc";

/**
 * Where a pane has been, for Back and Forward (as in a browser). Each pane has
 * its own; a place is a section, or a document with nothing selected.
 */

export interface PaneLocation {
  docId: DocumentId;
  nodeId: NodeId | null;
}

export interface PaneHistory {
  entries: readonly PaneLocation[];
  index: number;
}

export const EMPTY_HISTORY: PaneHistory = { entries: [], index: -1 };

const LIMIT = 50;

function samePlace(a: PaneLocation | undefined, b: PaneLocation): boolean {
  return a?.docId === b.docId && a.nodeId === b.nodeId;
}

/** Records a visit. Being where the history already is (after Back) changes nothing. */
export function visit(history: PaneHistory, place: PaneLocation): PaneHistory {
  const current = history.entries[history.index];
  if (samePlace(current, place)) return history;
  // A document opens before its first section is chosen: one visit, not two.
  const settling = current?.docId === place.docId && current.nodeId === null;
  const kept = history.entries.slice(0, settling ? history.index : history.index + 1);
  const entries = [...kept, place].slice(-LIMIT);
  return { entries, index: entries.length - 1 };
}

/** Where the history already is, or the nearest place before it: Back, from the home page. */
export function resume(
  history: PaneHistory,
  exists: (place: PaneLocation) => boolean
): { history: PaneHistory; place: PaneLocation } | null {
  const place = history.entries[history.index];
  return place && exists(place) ? { history, place } : step(history, -1, exists);
}

/** The nearest place in a direction that still exists, and the history once there. */
export function step(
  history: PaneHistory,
  delta: 1 | -1,
  exists: (place: PaneLocation) => boolean
): { history: PaneHistory; place: PaneLocation } | null {
  const current = history.entries[history.index];
  for (let index = history.index + delta; index >= 0 && index < history.entries.length; index += delta) {
    const place = history.entries[index];
    if (exists(place) && (!current || !samePlace(current, place))) {
      return { history: { entries: history.entries, index }, place };
    }
  }
  return null;
}
