import type { DocumentId, NodeId, ProjectedTree } from "../types/ipc";
import { ancestorsOf } from "../outline";
import { EMPTY_HISTORY, visit, type PaneHistory } from "./history";
import {
  MAX_PANES,
  insertBeside,
  leaf,
  paneIds,
  removePane,
  setRatio,
  swapPanes,
  type PaneId,
  type PaneLayout,
  type PaneSide,
  type SplitId,
} from "./layout";

/**
 * What the editor area shows: the layout, and for each pane which document it
 * has open and where in it the user is. Everything here is a pure function from
 * one state to the next, so the app has one place to change panes from and the
 * rules can be tested without a screen.
 *
 * Nothing a pane remembers is shared: two panes on the same document have their
 * own selected section, expanded branches, history and digest. The document's
 * content is not here; panes on the same document read the same projection.
 */

/** Where a pane is in one document. */
export interface PanePlace {
  selected: NodeId | null;
  expanded: ReadonlySet<NodeId>;
}

export interface PaneState {
  id: PaneId;
  /** `null` is the home page. */
  docId: DocumentId | null;
  /** Kept per document, so coming back to one finds it as it was left. */
  places: Readonly<Record<DocumentId, PanePlace>>;
  history: PaneHistory;
  digestOpen: boolean;
}

interface ClosedPane {
  pane: PaneState;
  /** The pane that took over its room, and which side of it this one was on. */
  beside: PaneId;
  side: PaneSide;
}

export interface PaneWorkspace {
  layout: PaneLayout;
  panes: Readonly<Record<PaneId, PaneState>>;
  /** The pane the outline, find and the shortcuts act on. */
  focused: PaneId;
  /** Lately closed panes, the last one last. */
  closed: readonly ClosedPane[];
  nextId: number;
}

/** What to open: a document, at a section or where the pane left it. */
export interface PaneTarget {
  docId: DocumentId;
  nodeId: NodeId | null;
}

const NOWHERE: PanePlace = { selected: null, expanded: new Set() };
const REMEMBER_CLOSED = 5;

function newPane(id: PaneId): PaneState {
  return { id, docId: null, places: {}, history: EMPTY_HISTORY, digestOpen: true };
}

export function initialWorkspace(): PaneWorkspace {
  return { layout: leaf("1"), panes: { "1": newPane("1") }, focused: "1", closed: [], nextId: 2 };
}

/**
 * A launch starts at the home page: one pane, which still knows where each
 * document of the last session was left.
 */
export function launchWorkspace(last: PaneWorkspace | null): PaneWorkspace {
  const ws = initialWorkspace();
  if (!last) return ws;
  const front = focusedPane(last);
  const places = Object.assign({}, ...Object.values(last.panes).map((p) => p.places), front.places);
  return changePane(ws, ws.focused, (pane) => ({ ...pane, places, digestOpen: front.digestOpen }));
}

// ---- Reading -------------------------------------------------------------------------------

export function focusedPane(ws: PaneWorkspace): PaneState {
  return ws.panes[ws.focused];
}

export function placeOf(pane: PaneState): PanePlace {
  return (pane.docId && pane.places[pane.docId]) || NOWHERE;
}

/** Every document on screen, once each. */
export function openDocuments(ws: PaneWorkspace): DocumentId[] {
  const ids = paneIds(ws.layout).map((id) => ws.panes[id].docId);
  return [...new Set(ids.filter((id): id is DocumentId => id !== null))];
}

/** The pane showing a document: the focused one if it does, else the first. */
export function paneShowing(ws: PaneWorkspace, docId: DocumentId): PaneId | null {
  if (focusedPane(ws).docId === docId) return ws.focused;
  return paneIds(ws.layout).find((id) => ws.panes[id].docId === docId) ?? null;
}

// ---- One pane ------------------------------------------------------------------------------

function changePane(
  ws: PaneWorkspace,
  id: PaneId,
  change: (pane: PaneState) => PaneState
): PaneWorkspace {
  const pane = ws.panes[id];
  if (!pane) return ws;
  const next = change(pane);
  return next === pane ? ws : { ...ws, panes: { ...ws.panes, [id]: next } };
}

function changePlace(pane: PaneState, change: (place: PanePlace) => PanePlace): PaneState {
  if (!pane.docId) return pane;
  const place = placeOf(pane);
  const next = change(place);
  return next === place ? pane : { ...pane, places: { ...pane.places, [pane.docId]: next } };
}

/** Records where a pane is now, for its Back and Forward. */
function arrive(pane: PaneState): PaneState {
  if (!pane.docId) return pane;
  const history = visit(pane.history, { docId: pane.docId, nodeId: placeOf(pane).selected });
  return history === pane.history ? pane : { ...pane, history };
}

export function focusPane(ws: PaneWorkspace, id: PaneId): PaneWorkspace {
  return ws.focused === id || !ws.panes[id] ? ws : { ...ws, focused: id };
}

/** Opens a document in a pane, at `nodeId` or where this pane last was in it. */
export function showDocument(ws: PaneWorkspace, id: PaneId, target: PaneTarget): PaneWorkspace {
  return changePane(ws, id, (pane) => {
    const opened = pane.docId === target.docId ? pane : { ...pane, docId: target.docId };
    return arrive(
      target.nodeId === null
        ? opened
        : changePlace(opened, (place) =>
            place.selected === target.nodeId ? place : { ...place, selected: target.nodeId }
          )
    );
  });
}

/** Leaves a pane's document for the home page; Back returns to it. */
export function goHome(ws: PaneWorkspace, id: PaneId): PaneWorkspace {
  return changePane(ws, id, (pane) => (pane.docId === null ? pane : { ...pane, docId: null }));
}

/** Selects a section; with the outline given, opens the branches down to it. */
export function selectSection(
  ws: PaneWorkspace,
  id: PaneId,
  nodeId: NodeId,
  reveal: ProjectedTree | null = null
): PaneWorkspace {
  return changePane(ws, id, (pane) =>
    arrive(
      changePlace(pane, (place) => {
        const closed = reveal
          ? ancestorsOf(reveal, nodeId).filter((ancestor) => !place.expanded.has(ancestor))
          : [];
        if (place.selected === nodeId && closed.length === 0) return place;
        return {
          selected: nodeId,
          expanded: closed.length > 0 ? new Set([...place.expanded, ...closed]) : place.expanded,
        };
      })
    )
  );
}

export function changeExpanded(
  ws: PaneWorkspace,
  id: PaneId,
  change: (expanded: Set<NodeId>) => void
): PaneWorkspace {
  return changePane(ws, id, (pane) =>
    changePlace(pane, (place) => {
      const expanded = new Set(place.expanded);
      change(expanded);
      return { ...place, expanded };
    })
  );
}

export function setDigestOpen(ws: PaneWorkspace, id: PaneId, open: boolean): PaneWorkspace {
  return changePane(ws, id, (pane) =>
    pane.digestOpen === open ? pane : { ...pane, digestOpen: open }
  );
}

/** Moves a pane through its history; the caller has checked the place exists. */
export function setPlaceFromHistory(
  ws: PaneWorkspace,
  id: PaneId,
  history: PaneHistory,
  target: PaneTarget
): PaneWorkspace {
  return showDocument(
    changePane(ws, id, (pane) => ({ ...pane, history })),
    id,
    target
  );
}

/**
 * Puts panes right after a document changed: one whose section is gone (deleted
 * here or by someone else), or that never had one, shows the first section.
 */
export function settleDocument(
  ws: PaneWorkspace,
  docId: DocumentId,
  tree: ProjectedTree
): PaneWorkspace {
  let next = ws;
  for (const id of paneIds(ws.layout)) {
    next = changePane(next, id, (pane) => {
      if (pane.docId !== docId) return pane;
      const { selected } = placeOf(pane);
      if (selected && tree.nodes[selected]) return pane;
      const first = tree.roots[0] ?? null;
      return arrive(
        changePlace(pane, (place) => (place.selected === first ? place : { ...place, selected: first }))
      );
    });
  }
  return next;
}

// ---- The layout ----------------------------------------------------------------------------

/**
 * Opens a new pane beside another and focuses it. It starts from how `target`
 * shows the document, if it does, and is its own from then on.
 */
export function splitPane(
  ws: PaneWorkspace,
  target: PaneId,
  side: PaneSide,
  open: PaneTarget
): PaneWorkspace {
  const source = ws.panes[target];
  if (!source || paneIds(ws.layout).length >= MAX_PANES) return ws;
  const id = String(ws.nextId);
  const place = source.places[open.docId];
  const pane: PaneState = {
    ...newPane(id),
    docId: open.docId,
    places: place ? { [open.docId]: place } : {},
    digestOpen: source.digestOpen,
  };
  return showDocument(
    {
      ...ws,
      layout: insertBeside(ws.layout, target, side, id, `s${ws.nextId}`),
      panes: { ...ws.panes, [id]: pane },
      focused: id,
      nextId: ws.nextId + 1,
    },
    id,
    open
  );
}

/** Where a pane sits against the one that would take over its room. */
function heirOf(layout: PaneLayout, id: PaneId): { heir: PaneId; side: PaneSide } | null {
  if (layout.kind === "pane") return null;
  const row = layout.direction === "row";
  if (layout.first.kind === "pane" && layout.first.id === id) {
    return { heir: paneIds(layout.second)[0], side: row ? "left" : "top" };
  }
  if (layout.second.kind === "pane" && layout.second.id === id) {
    const before = paneIds(layout.first);
    return { heir: before[before.length - 1], side: row ? "right" : "bottom" };
  }
  return heirOf(layout.first, id) ?? heirOf(layout.second, id);
}

/** Closes a pane; its neighbour gets the room, and the focus if it had it. */
export function closePane(ws: PaneWorkspace, id: PaneId, remember = true): PaneWorkspace {
  const heir = heirOf(ws.layout, id);
  const layout = removePane(ws.layout, id);
  if (!heir || !layout) return ws;
  const { [id]: pane, ...panes } = ws.panes;
  return {
    ...ws,
    layout,
    panes,
    focused: ws.focused === id ? heir.heir : ws.focused,
    closed:
      remember && pane.docId
        ? [...ws.closed, { pane, beside: heir.heir, side: heir.side }].slice(-REMEMBER_CLOSED)
        : ws.closed,
  };
}

/** Back to a single pane. */
export function closeOtherPanes(ws: PaneWorkspace, keep: PaneId): PaneWorkspace {
  return paneIds(ws.layout)
    .filter((id) => id !== keep)
    .reduce((next, id) => closePane(next, id), focusPane(ws, keep));
}

/** What reopening would bring back, if there is anything and room for it. */
export function lastClosed(ws: PaneWorkspace): PaneTarget | null {
  const last = ws.closed[ws.closed.length - 1];
  if (!last?.pane.docId || paneIds(ws.layout).length >= MAX_PANES) return null;
  return { docId: last.pane.docId, nodeId: placeOf(last.pane).selected };
}

/** Brings the last closed pane back, as it was and where it was. */
export function reopenPane(ws: PaneWorkspace): PaneWorkspace {
  const last = ws.closed[ws.closed.length - 1];
  if (!last || lastClosed(ws) === null) return ws;
  const beside = ws.panes[last.beside] ? last.beside : ws.focused;
  return {
    ...ws,
    layout: insertBeside(ws.layout, beside, last.side, last.pane.id, `s${ws.nextId}`),
    panes: { ...ws.panes, [last.pane.id]: last.pane },
    focused: last.pane.id,
    closed: ws.closed.slice(0, -1),
    nextId: ws.nextId + 1,
  };
}

/** Moves a pane to a side of another one, or swaps the two for `center`. */
export function movePane(
  ws: PaneWorkspace,
  id: PaneId,
  target: PaneId,
  region: PaneSide | "center"
): PaneWorkspace {
  if (id === target || !ws.panes[id] || !ws.panes[target]) return ws;
  if (region === "center") return { ...ws, layout: swapPanes(ws.layout, id, target), focused: id };
  const without = removePane(ws.layout, id);
  if (!without) return ws;
  return {
    ...ws,
    layout: insertBeside(without, target, region, id, `s${ws.nextId}`),
    focused: id,
    nextId: ws.nextId + 1,
  };
}

export function resizeSplit(ws: PaneWorkspace, id: SplitId, ratio: number | null): PaneWorkspace {
  const layout = setRatio(ws.layout, id, ratio);
  return layout === ws.layout ? ws : { ...ws, layout };
}

/**
 * Drops documents that no longer exist here. Panes showing one close; when none
 * would be left, the last one shows `instead` (or nothing).
 */
export function keepDocuments(
  ws: PaneWorkspace,
  exists: (docId: DocumentId) => boolean,
  instead: DocumentId | null = null
): PaneWorkspace {
  let next = ws;
  const gone = paneIds(ws.layout).filter((id) => {
    const { docId } = ws.panes[id];
    return docId !== null && !exists(docId);
  });
  for (const id of gone) {
    next =
      paneIds(next.layout).length > 1
        ? closePane(next, id, false)
        : changePane(next, id, (pane) => arrive({ ...pane, docId: instead }));
  }
  const closed = next.closed.filter(({ pane }) => pane.docId !== null && exists(pane.docId));
  return closed.length === next.closed.length ? next : { ...next, closed };
}

// ---- Between launches ----------------------------------------------------------------------

const STORAGE_KEY = "weft.panes";

interface StoredPane {
  id: PaneId;
  docId: DocumentId | null;
  selected: NodeId | null;
  expanded: NodeId[];
  digestOpen: boolean;
}

/** The layout and what each pane shows; not history or closed panes. */
export function serializePanes(ws: PaneWorkspace): string {
  const panes: StoredPane[] = paneIds(ws.layout).map((id) => {
    const pane = ws.panes[id];
    const place = placeOf(pane);
    return {
      id,
      docId: pane.docId,
      selected: place.selected,
      expanded: [...place.expanded],
      digestOpen: pane.digestOpen,
    };
  });
  return JSON.stringify({ version: 1, layout: ws.layout, panes, focused: ws.focused });
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Checks a stored layout and gives its splits fresh ids. */
function parseLayout(value: unknown, seen: Set<PaneId>, splitId: () => SplitId): PaneLayout | null {
  if (!isRecord(value)) return null;
  if (value.kind === "pane") {
    if (typeof value.id !== "string" || !/^\d{1,9}$/.test(value.id) || seen.has(value.id)) return null;
    seen.add(value.id);
    return seen.size > MAX_PANES ? null : leaf(value.id);
  }
  if (value.kind !== "split" || (value.direction !== "row" && value.direction !== "column")) return null;
  const first = parseLayout(value.first, seen, splitId);
  const second = first && parseLayout(value.second, seen, splitId);
  if (!first || !second) return null;
  const ratio =
    typeof value.ratio === "number" && value.ratio > 0.02 && value.ratio < 0.98 ? value.ratio : null;
  return { kind: "split", id: splitId(), direction: value.direction, ratio, first, second };
}

/** Reads what `serializePanes` wrote; `null` for anything else. */
export function parsePanes(raw: string | null): PaneWorkspace | null {
  if (!raw) return null;
  try {
    const value: unknown = JSON.parse(raw);
    if (!isRecord(value) || value.version !== 1 || !Array.isArray(value.panes)) return null;
    const seen = new Set<PaneId>();
    let splits = 0;
    const layout = parseLayout(value.layout, seen, () => `s${--splits}`);
    if (!layout) return null;
    const panes: Record<PaneId, PaneState> = {};
    for (const id of seen) panes[id] = newPane(id);
    for (const stored of value.panes as unknown[]) {
      if (!isRecord(stored) || typeof stored.id !== "string" || !seen.has(stored.id)) continue;
      if (typeof stored.docId !== "string") continue;
      const place: PanePlace = {
        selected: typeof stored.selected === "string" ? stored.selected : null,
        expanded: new Set(
          Array.isArray(stored.expanded)
            ? stored.expanded.filter((id): id is string => typeof id === "string")
            : []
        ),
      };
      panes[stored.id] = arrive({
        ...panes[stored.id],
        docId: stored.docId,
        places: { [stored.docId]: place },
        digestOpen: stored.digestOpen !== false,
      });
    }
    const focused =
      typeof value.focused === "string" && seen.has(value.focused)
        ? value.focused
        : paneIds(layout)[0];
    // A pane at the home page is not kept.
    let ws: PaneWorkspace = {
      layout,
      panes,
      focused,
      closed: [],
      nextId: Math.max(...[...seen].map(Number)) + 1,
    };
    for (const id of seen) {
      if (ws.panes[id].docId === null) ws = closePane(ws, id, false);
    }
    return ws;
  } catch {
    return null;
  }
}

export function readStoredPanes(): PaneWorkspace | null {
  try {
    return parsePanes(window.localStorage.getItem(STORAGE_KEY));
  } catch {
    return null;
  }
}

export function writeStoredPanes(ws: PaneWorkspace): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, serializePanes(ws));
  } catch {
    // Storage unavailable: the layout still holds for this session.
  }
}
