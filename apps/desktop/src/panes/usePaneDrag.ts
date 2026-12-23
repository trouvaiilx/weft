import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
} from "react";
import { flushSync } from "react-dom";
import { dropSpotAt, type DropRegion, type DropSpot } from "./dropRegions";
import { layoutRects, type PaneId, type PaneLayout, type PaneRect } from "./layout";
import type { PaneTarget } from "./workspace";

/** What is being dragged: something to open, or a pane to move. */
export type DragSource =
  | { kind: "open"; target: PaneTarget; title: string }
  | { kind: "pane"; paneId: PaneId; title: string };

/** What dropping at a spot would do. */
export interface DropPlan {
  /** Where the pane would be, in fractions of the editor area. */
  rect: PaneRect;
  /** The same in words, beside the pointer. */
  label: string;
  commit: () => void;
}

interface PaneDragOptions {
  areaRef: RefObject<HTMLElement | null>;
  getLayout: () => PaneLayout;
  plan: (source: DragSource, paneId: PaneId, region: DropRegion) => DropPlan | null;
}

/** The elements a drag moves by hand (PaneDropLayer renders them). */
export interface DropLayerRefs {
  layer: RefObject<HTMLDivElement | null>;
  indicator: RefObject<HTMLDivElement | null>;
  ghost: RefObject<HTMLDivElement | null>;
  label: RefObject<HTMLSpanElement | null>;
}

interface Drag {
  source: DragSource;
  /** Holds the pointer, so nothing under it reacts. */
  element: HTMLElement;
  /** What shows that it is being moved: the row, or the whole pane. */
  marked: Element;
  pointerId: number;
  startX: number;
  startY: number;
  x: number;
  y: number;
  /** Set once the pointer has moved far enough to mean it. */
  geometry: Geometry | null;
  frame: number | null;
  spot: DropSpot | null;
  plan: DropPlan | null;
  /** Plans already worked out in this drag, by pane and region. */
  plans: Map<string, DropPlan | null>;
}

/** Measured once per drag (and on resize), so moving the pointer reads no layout. */
interface Geometry {
  area: DOMRect;
  /** Screen pixels per CSS pixel (the browser preview zooms the page with CSS). */
  scale: number;
  panes: Map<PaneId, PaneRect>;
}

/** Less movement than this is a click with an unsteady hand. */
const THRESHOLD = 5;
/** The drag chip's greatest width, and its distance from the pointer. */
const GHOST_ROOM = 300;

/**
 * Dragging documents, sections and panes onto the editor area.
 *
 * React renders twice per drag: when it starts and when it ends. In between,
 * pointer moves are gathered into one update per frame, which moves the drag
 * chip and, only when the region under the pointer changes, the indicator.
 * Pointer events rather than HTML drag and drop, whose drag image cannot be
 * styled and which the desktop webview intercepts for files.
 */
export function usePaneDrag(options: PaneDragOptions) {
  const [source, setSource] = useState<DragSource | null>(null);
  const latest = useRef(options);
  latest.current = options;
  const dragRef = useRef<Drag | null>(null);
  const stopRef = useRef<(() => void) | null>(null);
  const layer = useRef<HTMLDivElement>(null);
  const indicator = useRef<HTMLDivElement>(null);
  const ghost = useRef<HTMLDivElement>(null);
  const label = useRef<HTMLSpanElement>(null);
  const [refs] = useState<DropLayerRefs>({ layer, indicator, ghost, label });

  useEffect(() => () => stopRef.current?.(), []);

  const begin = useCallback((event: ReactPointerEvent<HTMLElement>, dragged: DragSource) => {
    // A finger scrolls the sidebar; modified clicks mean something else.
    if (event.button !== 0 || event.pointerType === "touch") return;
    if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    stopRef.current?.();
    const drag: Drag = {
      source: dragged,
      element: event.currentTarget,
      marked:
        (dragged.kind === "pane" && event.currentTarget.closest("[data-pane-id]")) ||
        event.currentTarget,
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      x: event.clientX,
      y: event.clientY,
      geometry: null,
      frame: null,
      spot: null,
      plan: null,
      plans: new Map(),
    };
    dragRef.current = drag;

    function measure(): Geometry | null {
      const area = latest.current.areaRef.current;
      if (!area) return null;
      const rect = area.getBoundingClientRect();
      return {
        area: rect,
        scale: area.offsetWidth > 0 && rect.width > 0 ? rect.width / area.offsetWidth : 1,
        panes: layoutRects(latest.current.getLayout()).panes,
      };
    }

    function start() {
      drag.geometry = measure();
      if (!drag.geometry) return;
      drag.element.setPointerCapture?.(drag.pointerId);
      drag.marked.setAttribute("data-drag-source", "");
      document.documentElement.setAttribute("data-pane-dragging", "");
      flushSync(() => setSource(drag.source));
    }

    function planAt(spot: DropSpot): DropPlan | null {
      const key = `${spot.paneId}:${spot.region}`;
      let plan = drag.plans.get(key);
      if (plan === undefined) {
        plan = latest.current.plan(drag.source, spot.paneId, spot.region);
        drag.plans.set(key, plan);
      }
      return plan;
    }

    /** Shows where a drop would land; sliding there if something was shown already. */
    function show(plan: DropPlan | null) {
      const { layer: root, indicator: box, label: text } = refs;
      if (!root.current || !box.current) return;
      if (text.current) text.current.textContent = plan?.label ?? "";
      if (!plan) {
        root.current.removeAttribute("data-target");
        return;
      }
      const appears = !root.current.hasAttribute("data-target");
      if (appears) box.current.style.transition = "none";
      Object.assign(box.current.style, indicatorStyle(plan.rect));
      if (appears) {
        // Settle at the new place first, or it would slide in from the last one.
        void box.current.offsetWidth;
        box.current.style.transition = "";
      }
      root.current.setAttribute("data-target", "");
    }

    function update() {
      drag.frame = null;
      const { geometry } = drag;
      if (!geometry) return;
      if (refs.ghost.current) {
        const x = drag.x / geometry.scale;
        const y = drag.y / geometry.scale;
        // On the pointer's other side near the window's edge, where it would be cut off.
        const left =
          x + GHOST_ROOM > window.innerWidth / geometry.scale
            ? `calc(${x - 12}px - 100%)`
            : `${x + 12}px`;
        refs.ghost.current.style.transform = `translate3d(${left}, ${y + 10}px, 0)`;
      }
      const { area, panes } = geometry;
      const spot = dropSpotAt(
        panes,
        (drag.x - area.left) / area.width,
        (drag.y - area.top) / area.height,
        drag.spot
      );
      drag.spot = spot;
      // A side with no room for a pane leaves the pane itself.
      const plan =
        spot && (planAt(spot) ?? planAt({ paneId: spot.paneId, region: "center" }));
      if (plan === drag.plan) return;
      drag.plan = plan;
      show(plan);
    }

    function stop() {
      if (dragRef.current !== drag) return;
      dragRef.current = null;
      stopRef.current = null;
      if (drag.frame !== null) cancelAnimationFrame(drag.frame);
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", stop);
      window.removeEventListener("blur", stop);
      window.removeEventListener("resize", onResize);
      window.removeEventListener("keydown", onKeyDown, true);
      if (!drag.geometry) return;
      drag.marked.removeAttribute("data-drag-source");
      document.documentElement.removeAttribute("data-pane-dragging");
      if (drag.element.hasPointerCapture?.(drag.pointerId)) {
        drag.element.releasePointerCapture(drag.pointerId);
      }
      setSource(null);
    }

    function onMove(move: PointerEvent) {
      if (move.pointerId !== drag.pointerId) return;
      drag.x = move.clientX;
      drag.y = move.clientY;
      if (!drag.geometry) {
        if (Math.hypot(drag.x - drag.startX, drag.y - drag.startY) < THRESHOLD) return;
        start();
      }
      drag.frame ??= requestAnimationFrame(update);
    }

    function onUp(up: PointerEvent) {
      if (up.pointerId !== drag.pointerId) return;
      const dragging = drag.geometry !== null;
      if (dragging) {
        drag.x = up.clientX;
        drag.y = up.clientY;
        // Drop where the pointer is now, not where it was a frame ago.
        update();
        swallowClick(true);
      }
      const { plan } = drag;
      stop();
      if (dragging) plan?.commit();
    }

    function onKeyDown(key: KeyboardEvent) {
      if (!drag.geometry || key.key !== "Escape") return;
      key.preventDefault();
      key.stopPropagation();
      swallowClick(false);
      stop();
    }

    function onResize() {
      if (!drag.geometry) return;
      drag.geometry = measure();
      drag.plans.clear();
      drag.plan = null;
      drag.frame ??= requestAnimationFrame(update);
    }

    stopRef.current = stop;
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", stop);
    window.addEventListener("blur", stop);
    window.addEventListener("resize", onResize);
    window.addEventListener("keydown", onKeyDown, true);
  }, [refs]);

  return { source, begin, refs };
}

/** The click that ends a drag belongs to the drag, not to what is under it. */
function swallowClick(released: boolean) {
  const swallow = (event: MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
  };
  const forget = () => {
    window.removeEventListener("click", swallow, true);
    window.removeEventListener("pointerup", forgetSoon, true);
    window.removeEventListener("pointerdown", forget, true);
  };
  const forgetSoon = () => window.setTimeout(forget, 0);
  window.addEventListener("click", swallow, true);
  window.addEventListener("pointerdown", forget, true);
  // Released already: its click comes at once, or not at all. After Escape the
  // button is still down, and the click comes when it is let go.
  if (released) forgetSoon();
  else window.addEventListener("pointerup", forgetSoon, true);
}

const GAP = 8;

/** The indicator keeps a little clear of the pane's edges. */
function indicatorStyle(rect: PaneRect) {
  return {
    left: `calc(${rect.x * 100}% + ${GAP}px)`,
    top: `calc(${rect.y * 100}% + ${GAP}px)`,
    width: `calc(${rect.width * 100}% - ${GAP * 2}px)`,
    height: `calc(${rect.height * 100}% - ${GAP * 2}px)`,
  };
}
