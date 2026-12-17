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
 * Left sidebar width: a WAI-ARIA window splitter on the sidebar's right edge.
 *
 * Drag it, or focus it and use ← → (Shift for bigger steps), Home and End;
 * double-click puts the layout's default back. The width is kept in
 * localStorage. While dragging, the width is written straight to the grid's
 * `--sidebar-width` so only CSS relayouts; React gets the final width on release.
 * A narrow window can hold the sidebar below the stored width (app.css keeps the
 * editor at least 400px wide), so drags and steps start from what is on screen.
 */

export const SIDEBAR_MIN_WIDTH = 200;
export const SIDEBAR_MAX_WIDTH = 480;
/** The layout's default (`--sidebar-width`), used until the sidebar is measured. */
export const SIDEBAR_DEFAULT_WIDTH = 264;
export const SIDEBAR_WIDTH_STORAGE_KEY = "weft.sidebarWidth";
const STEP = 16;
const BIG_STEP = 64;

export function clampSidebarWidth(width: number): number {
  return Math.round(Math.min(SIDEBAR_MAX_WIDTH, Math.max(SIDEBAR_MIN_WIDTH, width)));
}

function readStoredWidth(): number | null {
  try {
    const raw = window.localStorage.getItem(SIDEBAR_WIDTH_STORAGE_KEY);
    if (raw === null || raw.trim() === "") return null;
    const value = Number(raw);
    return Number.isFinite(value) ? clampSidebarWidth(value) : null;
  } catch {
    return null;
  }
}

function writeStoredWidth(width: number | null) {
  try {
    if (width === null) window.localStorage.removeItem(SIDEBAR_WIDTH_STORAGE_KEY);
    else window.localStorage.setItem(SIDEBAR_WIDTH_STORAGE_KEY, String(width));
  } catch {
    // Storage unavailable: the width still holds for this session.
  }
}

/** The stored sidebar width, or `null` for the layout's default. */
export function useSidebarWidth() {
  const [width, setWidthState] = useState<number | null>(readStoredWidth);
  const setWidth = useCallback((next: number | null) => {
    const value = next === null ? null : clampSidebarWidth(next);
    setWidthState(value);
    writeStoredWidth(value);
  }, []);
  return [width, setWidth] as const;
}

interface DragState {
  pointerId: number;
  startX: number;
  startWidth: number;
  /** Screen pixels per CSS pixel (the browser preview zooms `#root` with CSS). */
  scale: number;
  width: number;
}

interface SidebarResizerProps {
  /** The stored width, or `null` for the layout's default. */
  width: number | null;
  onChange: (width: number | null) => void;
  /** Id of the sidebar element this handle resizes. */
  controls: string;
}

export function SidebarResizer({ width, onChange, controls }: SidebarResizerProps) {
  const handleRef = useRef<HTMLDivElement>(null);
  const dragRef = useRef<DragState | null>(null);
  const [dragging, setDragging] = useState(false);
  const [measured, setMeasured] = useState<number | null>(null);

  // Track the width on screen, which the default and narrow windows decide:
  // at once after each change (so aria-valuenow is never a step behind), and
  // whenever the window resizes it.
  useLayoutEffect(() => {
    const sidebar = document.getElementById(controls);
    if (sidebar && sidebar.offsetWidth > 0) setMeasured(sidebar.offsetWidth);
  }, [controls, width]);

  useEffect(() => {
    const sidebar = document.getElementById(controls);
    if (!sidebar || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => {
      if (sidebar.offsetWidth > 0) setMeasured(sidebar.offsetWidth);
    });
    observer.observe(sidebar);
    return () => observer.disconnect();
  }, [controls]);

  useEffect(() => {
    if (!dragging) return;
    const root = document.documentElement;
    root.setAttribute("data-sidebar-resizing", "");
    return () => root.removeAttribute("data-sidebar-resizing");
  }, [dragging]);

  const valueNow = measured ?? width ?? SIDEBAR_DEFAULT_WIDTH;

  const onScreen = (): { width: number; scale: number } => {
    const sidebar = document.getElementById(controls);
    if (sidebar && sidebar.offsetWidth > 0) {
      const scale = sidebar.getBoundingClientRect().width / sidebar.offsetWidth;
      return { width: sidebar.offsetWidth, scale: scale > 0 ? scale : 1 };
    }
    return { width: width ?? SIDEBAR_DEFAULT_WIDTH, scale: 1 };
  };

  const grid = () => handleRef.current?.parentElement ?? null;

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
    const next = clampSidebarWidth(drag.startWidth + (event.clientX - drag.startX) / drag.scale);
    if (next === drag.width) return;
    drag.width = next;
    grid()?.style.setProperty("--sidebar-width", `${next}px`);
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
    if (width === null) style.removeProperty("--sidebar-width");
    else style.setProperty("--sidebar-width", `${width}px`);
  }

  function handleKeyDown(event: ReactKeyboardEvent<HTMLDivElement>) {
    const current = onScreen().width;
    let next: number;
    switch (event.key) {
      case "ArrowLeft":
        next = current - (event.shiftKey ? BIG_STEP : STEP);
        break;
      case "ArrowRight":
        next = current + (event.shiftKey ? BIG_STEP : STEP);
        break;
      case "Home":
        next = SIDEBAR_MIN_WIDTH;
        break;
      case "End":
        next = SIDEBAR_MAX_WIDTH;
        break;
      default:
        return;
    }
    event.preventDefault();
    onChange(clampSidebarWidth(next));
  }

  return (
    <div
      ref={handleRef}
      className="sidebar-resizer"
      role="separator"
      aria-orientation="vertical"
      aria-label="Resize sidebar"
      aria-controls={controls}
      aria-valuemin={SIDEBAR_MIN_WIDTH}
      aria-valuemax={SIDEBAR_MAX_WIDTH}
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
