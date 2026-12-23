import type { PaneId, PaneRect, PaneSide } from "./layout";

/** Where in a pane something is dropped: on a side, which splits it, or in the middle. */
export type DropRegion = PaneSide | "center";

export interface DropSpot {
  paneId: PaneId;
  region: DropRegion;
}

/** The middle of a pane, this far from its centre each way, is the pane itself. */
const CENTER_REACH = 0.18;
/** How much closer another side must be to take over, so the diagonals do not flicker. */
const STICKINESS = 0.04;

/** The pane and region under a point, both in fractions of the editor area. */
export function dropSpotAt(
  panes: ReadonlyMap<PaneId, PaneRect>,
  x: number,
  y: number,
  previous: DropSpot | null
): DropSpot | null {
  if (x < 0 || y < 0 || x > 1 || y > 1) return null;
  for (const [paneId, rect] of panes) {
    const fx = (x - rect.x) / rect.width;
    const fy = (y - rect.y) / rect.height;
    if (fx < 0 || fy < 0 || fx > 1 || fy > 1) continue;
    const held = previous?.paneId === paneId ? previous.region : null;
    const reach = CENTER_REACH + (held === "center" ? STICKINESS : 0);
    if (Math.abs(fx - 0.5) < reach && Math.abs(fy - 0.5) < reach) return { paneId, region: "center" };
    const distance: Record<PaneSide, number> = { left: fx, right: 1 - fx, top: fy, bottom: 1 - fy };
    if (held && held !== "center") distance[held] -= STICKINESS;
    const region = (Object.keys(distance) as PaneSide[]).reduce((best, side) =>
      distance[side] < distance[best] ? side : best
    );
    return { paneId, region };
  }
  return null;
}
