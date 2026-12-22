/**
 * How the editor area is divided: a binary split tree, as pure data.
 *
 * A leaf is a pane; a split places two subtrees side by side (`row`) or one
 * above the other (`column`). Everything the editor area shows is worked out
 * from this tree: panes themselves are rendered as flat siblings at the
 * rectangles `layoutRects` returns, so changing the tree never remounts an
 * editor (see PaneArea.tsx and ADR-0012).
 */

export type PaneId = string;
export type SplitId = string;
export type SplitDirection = "row" | "column";
/** Which side of a pane something lands on. */
export type PaneSide = "left" | "right" | "top" | "bottom";

export interface PaneLeaf {
  kind: "pane";
  id: PaneId;
}

export interface PaneSplit {
  kind: "split";
  id: SplitId;
  direction: SplitDirection;
  /**
   * The first subtree's share, or `null` for an even one: panes in the same row
   * or column then share it equally, however the tree is nested.
   */
  ratio: number | null;
  first: PaneLayout;
  second: PaneLayout;
}

export type PaneLayout = PaneLeaf | PaneSplit;

/** More than four editors on one screen leaves none of them usable. */
export const MAX_PANES = 4;
/** The smallest useful pane: the header's controls and a readable line of text. */
export const MIN_PANE_WIDTH = 280;
export const MIN_PANE_HEIGHT = 200;

/** In fractions of the editor area. */
export interface PaneRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface DividerRect {
  id: SplitId;
  direction: SplitDirection;
  /** The split's own area, which the divider crosses. */
  area: PaneRect;
  /** Where the divider sits in that area, along the split's direction. */
  share: number;
  /** The panes on either side, for assistive technology. */
  first: PaneId[];
  second: PaneId[];
}

export interface AreaSize {
  width: number;
  height: number;
}

const FULL: PaneRect = { x: 0, y: 0, width: 1, height: 1 };

export function leaf(id: PaneId): PaneLeaf {
  return { kind: "pane", id };
}

/** Pane ids in reading order: left to right, top to bottom within each split. */
export function paneIds(layout: PaneLayout): PaneId[] {
  return layout.kind === "pane"
    ? [layout.id]
    : [...paneIds(layout.first), ...paneIds(layout.second)];
}

/** How many equal parts a subtree asks for along a direction. */
function weight(layout: PaneLayout, direction: SplitDirection): number {
  return layout.kind === "split" && layout.direction === direction
    ? weight(layout.first, direction) + weight(layout.second, direction)
    : 1;
}

/** The first subtree's share of a split. */
export function splitShare(split: PaneSplit): number {
  if (split.ratio !== null) return split.ratio;
  const first = weight(split.first, split.direction);
  return first / (first + weight(split.second, split.direction));
}

function divide(area: PaneRect, direction: SplitDirection, share: number): [PaneRect, PaneRect] {
  if (direction === "row") {
    const width = area.width * share;
    return [
      { ...area, width },
      { ...area, x: area.x + width, width: area.width - width },
    ];
  }
  const height = area.height * share;
  return [
    { ...area, height },
    { ...area, y: area.y + height, height: area.height - height },
  ];
}

/** Every pane's rectangle and every divider, in fractions of the editor area. */
export function layoutRects(layout: PaneLayout): {
  panes: Map<PaneId, PaneRect>;
  dividers: DividerRect[];
} {
  const panes = new Map<PaneId, PaneRect>();
  const dividers: DividerRect[] = [];
  const place = (node: PaneLayout, area: PaneRect) => {
    if (node.kind === "pane") {
      panes.set(node.id, area);
      return;
    }
    const share = splitShare(node);
    const [first, second] = divide(area, node.direction, share);
    dividers.push({
      id: node.id,
      direction: node.direction,
      area,
      share,
      first: paneIds(node.first),
      second: paneIds(node.second),
    });
    place(node.first, first);
    place(node.second, second);
  };
  place(layout, FULL);
  return { panes, dividers };
}

/** Rebuilds the tree with `change` applied to one pane's leaf; `null` removes it. */
function replaceLeaf(
  layout: PaneLayout,
  id: PaneId,
  change: (leaf: PaneLeaf) => PaneLayout | null
): PaneLayout | null {
  if (layout.kind === "pane") return layout.id === id ? change(layout) : layout;
  const first = replaceLeaf(layout.first, id, change);
  const second = replaceLeaf(layout.second, id, change);
  if (first === layout.first && second === layout.second) return layout;
  if (!first) return second;
  if (!second) return first;
  return { ...layout, first, second };
}

/** Puts `added` beside a pane, on the given side. The two share the pane's space. */
export function insertBeside(
  layout: PaneLayout,
  target: PaneId,
  side: PaneSide,
  added: PaneId,
  splitId: SplitId
): PaneLayout {
  const before = side === "left" || side === "top";
  return (
    replaceLeaf(layout, target, (pane) => ({
      kind: "split",
      id: splitId,
      direction: side === "left" || side === "right" ? "row" : "column",
      ratio: null,
      first: before ? leaf(added) : pane,
      second: before ? pane : leaf(added),
    })) ?? layout
  );
}

/** Takes a pane out; its neighbour in the split gets the space. `null` when it was the last. */
export function removePane(layout: PaneLayout, id: PaneId): PaneLayout | null {
  return replaceLeaf(layout, id, () => null);
}

/** Exchanges two panes' places. */
export function swapPanes(layout: PaneLayout, a: PaneId, b: PaneId): PaneLayout {
  if (layout.kind === "pane") {
    if (layout.id === a) return leaf(b);
    if (layout.id === b) return leaf(a);
    return layout;
  }
  const first = swapPanes(layout.first, a, b);
  const second = swapPanes(layout.second, a, b);
  return first === layout.first && second === layout.second ? layout : { ...layout, first, second };
}

export function setRatio(layout: PaneLayout, id: SplitId, ratio: number | null): PaneLayout {
  if (layout.kind === "pane") return layout;
  if (layout.id === id) return layout.ratio === ratio ? layout : { ...layout, ratio };
  const first = setRatio(layout.first, id, ratio);
  const second = setRatio(layout.second, id, ratio);
  return first === layout.first && second === layout.second ? layout : { ...layout, first, second };
}

function minimumSize(layout: PaneLayout): AreaSize {
  if (layout.kind === "pane") return { width: MIN_PANE_WIDTH, height: MIN_PANE_HEIGHT };
  const first = minimumSize(layout.first);
  const second = minimumSize(layout.second);
  return layout.direction === "row"
    ? { width: first.width + second.width, height: Math.max(first.height, second.height) }
    : { width: Math.max(first.width, second.width), height: first.height + second.height };
}

/**
 * Keeps a divider where both sides stay usable. In an area too small for that,
 * each side gets its part of the shortage.
 */
export function clampShare(
  layout: PaneLayout,
  id: SplitId,
  share: number,
  area: AreaSize
): number {
  const split = findSplit(layout, id);
  const divider = layoutRects(layout).dividers.find((d) => d.id === id);
  if (!split || !divider) return share;
  const along = split.direction === "row" ? "width" : "height";
  const room = area[along] * divider.area[along];
  const bounded = Math.min(0.95, Math.max(0.05, share));
  if (room <= 0) return bounded;
  const low = minimumSize(split.first)[along] / room;
  const high = 1 - minimumSize(split.second)[along] / room;
  if (low > high) return low / (low + 1 - high);
  return Math.min(high, Math.max(low, bounded));
}

function findSplit(layout: PaneLayout, id: SplitId): PaneSplit | null {
  if (layout.kind === "pane") return null;
  if (layout.id === id) return layout;
  return findSplit(layout.first, id) ?? findSplit(layout.second, id);
}

/**
 * Whether every pane a change resizes is still usable. Panes the change leaves
 * alone do not count: a small window may have squeezed them already.
 */
export function fits(before: PaneLayout, after: PaneLayout, area: AreaSize): boolean {
  if (area.width <= 0 || area.height <= 0) return true;
  const was = layoutRects(before).panes;
  /** What was at a new pane's place: it only shrank along the axis that was split. */
  const hostOf = (rect: PaneRect) =>
    [...was.values()].find((old) => {
      const x = rect.x + rect.width / 2 - old.x;
      const y = rect.y + rect.height / 2 - old.y;
      return x > 0 && y > 0 && x < old.width && y < old.height;
    });
  for (const [id, rect] of layoutRects(after).panes) {
    const old = was.get(id) ?? hostOf(rect);
    const shrinksX = !old || rect.width < old.width - 1e-6;
    const shrinksY = !old || rect.height < old.height - 1e-6;
    if (shrinksX && Math.round(rect.width * area.width) < MIN_PANE_WIDTH) return false;
    if (shrinksY && Math.round(rect.height * area.height) < MIN_PANE_HEIGHT) return false;
  }
  return true;
}

/** The pane next to this one in a direction: the one sharing the most of that edge. */
export function neighbourOf(layout: PaneLayout, id: PaneId, side: PaneSide): PaneId | null {
  const { panes } = layoutRects(layout);
  const from = panes.get(id);
  if (!from) return null;
  const near = (a: number, b: number) => Math.abs(a - b) < 1e-6;
  let best: { id: PaneId; overlap: number } | null = null;
  for (const [other, rect] of panes) {
    if (other === id) continue;
    const touches =
      side === "left"
        ? near(rect.x + rect.width, from.x)
        : side === "right"
          ? near(rect.x, from.x + from.width)
          : side === "top"
            ? near(rect.y + rect.height, from.y)
            : near(rect.y, from.y + from.height);
    if (!touches) continue;
    const overlap =
      side === "left" || side === "right"
        ? Math.min(rect.y + rect.height, from.y + from.height) - Math.max(rect.y, from.y)
        : Math.min(rect.x + rect.width, from.x + from.width) - Math.max(rect.x, from.x);
    if (overlap > 1e-6 && (!best || overlap > best.overlap + 1e-6)) best = { id: other, overlap };
  }
  return best?.id ?? null;
}
