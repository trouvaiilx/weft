import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";

/**
 * Side panel width: a WAI-ARIA window splitter on the panel's inner edge.
 *
 * The left sidebar's handle sits on its right edge and the review drawer's on
 * its left edge. Drag it, or focus it and use ← → (Shift for bigger steps),
 * Home and End; double-click puts the layout's default back. Each width is kept
 * in localStorage. While dragging, the width is written straight to the grid's
 * CSS variable so only CSS relayouts; React gets the final width on release.
 * A narrow window can hold a panel below its stored width (app.css keeps the
 * editor at least 400px wide), so drags and steps start from what is on screen.
 */

export interface PanelConfig {
  /** Which side of the editor the panel sits on; its handle is on the other edge. */
  side: "left" | "right";
  min: number;
  max: number;
  /** The layout's default, used until the panel is measured. */
  defaultWidth: number;
  storageKey: string;
  /** The grid's CSS variable that carries the width. */
  cssVar: string;
  label: string;
}

export const SIDEBAR_PANEL: PanelConfig = {
  side: "left",
  min: 200,
  max: 480,
  defaultWidth: 264,
  storageKey: "weft.sidebarWidth",
  cssVar: "--sidebar-width",
  label: "Resize sidebar",
};

export const DRAWER_PANEL: PanelConfig = {
  side: "right",
  min: 280,
  max: 560,
  defaultWidth: 360,
  storageKey: "weft.drawerWidth",
  cssVar: "--drawer-width",
  label: "Resize review digest",
};

const STEP = 16;
const BIG_STEP = 64;

export function clampPanelWidth(config: PanelConfig, width: number): number {
  return Math.round(Math.min(config.max, Math.max(config.min, width)));
}

function readStoredWidth(config: PanelConfig): number | null {
  try {
    const raw = window.localStorage.getItem(config.storageKey);
    if (raw === null || raw.trim() === "") return null;
    const value = Number(raw);
    return Number.isFinite(value) ? clampPanelWidth(config, value) : null;
  } catch {
    return null;
  }
}

function writeStoredWidth(config: PanelConfig, width: number | null) {
  try {
    if (width === null) window.localStorage.removeItem(config.storageKey);
    else window.localStorage.setItem(config.storageKey, String(width));
  } catch {
    // Storage unavailable: the width still holds for this session.
  }
}

/** The stored width of a panel, or `null` for the layout's default. */
export function usePanelWidth(config: PanelConfig) {
  const [width, setWidthState] = useState<number | null>(() => readStoredWidth(config));
  const setWidth = useCallback(
    (next: number | null) => {
      const value = next === null ? null : clampPanelWidth(config, next);
      setWidthState(value);
      writeStoredWidth(config, value);
    },
    [config]
  );
  return [width, setWidth] as const;
}

const SIDEBAR_COLLAPSED_KEY = "weft.sidebarCollapsed";

/** Whether the sidebar is down to its icon rail, kept for the next launch. */
export function useSidebarCollapsed(): [boolean, () => void] {
  const [collapsed, setCollapsed] = useState(() => {
    try {
      return window.localStorage.getItem(SIDEBAR_COLLAPSED_KEY) === "true";
    } catch {
      return false;
    }
  });
  useEffect(() => {
    try {
      if (collapsed) window.localStorage.setItem(SIDEBAR_COLLAPSED_KEY, "true");
      else window.localStorage.removeItem(SIDEBAR_COLLAPSED_KEY);
    } catch {
      // Storage unavailable: the choice still holds for this session.
    }
  }, [collapsed]);
  const toggle = useCallback(() => setCollapsed((value) => !value), []);
  return [collapsed, toggle];
}

interface DragState {
  pointerId: number;
  startX: number;
  startWidth: number;
  /** Screen pixels per CSS pixel (the browser preview zooms `#root` with CSS). */
  scale: number;
  width: number;
}

interface PanelResizerProps {
  config: PanelConfig;
  /** The stored width, or `null` for the layout's default. */
  width: number | null;
  onChange: (width: number | null) => void;
  /** Id of the panel element this handle resizes. */
  controls: string;
}

export function PanelResizer({ config, width, onChange, controls }: PanelResizerProps) {
  const handleRef = useRef<HTMLDivElement>(null);
  const dragRef = useRef<DragState | null>(null);
  const [dragging, setDragging] = useState(false);
  const [measured, setMeasured] = useState<number | null>(null);
  // Dragging towards the editor narrows the panel: the right panel grows leftwards.
  const direction = config.side === "left" ? 1 : -1;

  // Track the width on screen, which the default and narrow windows decide:
  // at once after each change (so aria-valuenow is never a step behind), and
  // whenever the window resizes it.
  useLayoutEffect(() => {
    const panel = document.getElementById(controls);
    if (panel && panel.offsetWidth > 0) setMeasured(panel.offsetWidth);
  }, [controls, width]);

  useEffect(() => {
    const panel = document.getElementById(controls);
    if (!panel || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => {
      if (panel.offsetWidth > 0) setMeasured(panel.offsetWidth);
    });
    observer.observe(panel);
    return () => observer.disconnect();
  }, [controls]);

  useEffect(() => {
    if (!dragging) return;
    const root = document.documentElement;
    root.setAttribute("data-panel-resizing", "");
    return () => root.removeAttribute("data-panel-resizing");
  }, [dragging]);

  const valueNow = measured ?? width ?? config.defaultWidth;

  const onScreen = (): { width: number; scale: number } => {
    const panel = document.getElementById(controls);
    if (panel && panel.offsetWidth > 0) {
      const scale = panel.getBoundingClientRect().width / panel.offsetWidth;
      return { width: panel.offsetWidth, scale: scale > 0 ? scale : 1 };
    }
    return { width: width ?? config.defaultWidth, scale: 1 };
  };

  // The width belongs to the workspace, so every pane's digest follows one drag.
  const grid = () => handleRef.current?.closest<HTMLElement>(".workspace-grid") ?? null;

  function handlePointerDown(event: ReactPointerEvent<HTMLDivElement>) {
    if (event.button !== 0) return;
    event.preventDefault();
    const { width: startWidth, scale } = onScreen();
    dragRef.current = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startWidth,
      scale,
      width: startWidth,
    };
    event.currentTarget.setPointerCapture?.(event.pointerId);
    setDragging(true);
  }

  function handlePointerMove(event: ReactPointerEvent<HTMLDivElement>) {
    const drag = dragRef.current;
    if (!drag || event.pointerId !== drag.pointerId) return;
    const delta = ((event.clientX - drag.startX) / drag.scale) * direction;
    const next = clampPanelWidth(config, drag.startWidth + delta);
    if (next === drag.width) return;
    drag.width = next;
    grid()?.style.setProperty(config.cssVar, `${next}px`);
  }

  function endDrag(event: ReactPointerEvent<HTMLDivElement>) {
    const drag = dragRef.current;
    if (!drag || event.pointerId !== drag.pointerId) return;
    dragRef.current = null;
    setDragging(false);
    if (event.currentTarget.hasPointerCapture?.(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
    if (drag.width !== drag.startWidth) {
      onChange(drag.width);
      return;
    }
    // No change: put back what React owns, so the default keeps following the layout.
    const style = grid()?.style;
    if (!style) return;
    if (width === null) style.removeProperty(config.cssVar);
    else style.setProperty(config.cssVar, `${width}px`);
  }

  function handleKeyDown(event: ReactKeyboardEvent<HTMLDivElement>) {
    const current = onScreen().width;
    const step = event.shiftKey ? BIG_STEP : STEP;
    let next: number;
    switch (event.key) {
      case "ArrowLeft":
        next = current - step * direction;
        break;
      case "ArrowRight":
        next = current + step * direction;
        break;
      case "Home":
        next = config.min;
        break;
      case "End":
        next = config.max;
        break;
      default:
        return;
    }
    event.preventDefault();
    onChange(clampPanelWidth(config, next));
  }

  return (
    <div
      ref={handleRef}
      className={`panel-resizer panel-resizer--${config.side}`}
      role="separator"
      aria-orientation="vertical"
      aria-label={config.label}
      aria-controls={controls}
      aria-valuemin={config.min}
      aria-valuemax={config.max}
      aria-valuenow={valueNow}
      aria-valuetext={`${valueNow} pixels`}
      tabIndex={0}
      data-dragging={dragging ? "true" : undefined}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={endDrag}
      onPointerCancel={endDrag}
      onKeyDown={handleKeyDown}
      onDoubleClick={() => onChange(null)}
    />
  );
}
