import { useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { flushSync } from "react-dom";
import { isTauriRuntime, weftClient } from "../api/weftClient";
import { formatZoom } from "../preferences";

/** How long the indicator stays after the last zoom step. */
const HIDE_AFTER_MS = 1600;
/** Upper bound on waiting for the webview to report a zoom change. */
const SETTLE_FALLBACK_MS = 250;

/**
 * Applies the page zoom and returns the level that is actually on screen.
 *
 * In the desktop app, zoom is the webview's own (`Webview::setZoom`): it lands
 * a moment after React renders, and the webview reports it with a `resize`
 * (the layout viewport changes size). The level returned here only moves then,
 * so anything that counter-scales against zoom changes in the same frame as
 * the page. The browser preview zooms `#root` with CSS, which is synchronous.
 */
export function usePageZoom(level: number): number {
  const [applied, setApplied] = useState(1);

  useLayoutEffect(() => {
    if (!isTauriRuntime()) {
      void weftClient.setPageZoom(level);
      setApplied(level);
      return;
    }

    let settled = false;
    const settle = () => {
      if (settled) return;
      settled = true;
      flushSync(() => setApplied(level));
    };
    window.addEventListener("resize", settle);
    const fallback = window.setTimeout(settle, SETTLE_FALLBACK_MS);
    void weftClient.setPageZoom(level).catch(() => {});
    return () => {
      window.removeEventListener("resize", settle);
      window.clearTimeout(fallback);
    };
  }, [level]);

  return applied;
}

interface ZoomIndicatorProps {
  /** The zoom level the user asked for. */
  level: number;
  /** The zoom level on screen now (see `usePageZoom`). */
  appliedZoom: number;
  /** Increases on every zoom step; each step shows the indicator again. */
  nonce: number;
  onReset: () => void;
}

/**
 * The transient zoom pill under the title bar. It stays mounted and updates in
 * place, so a run of steps reads as one steady pill: it eases in on the first
 * step, the number changes without a re-pop, and it eases out once zooming
 * stops. Page zoom scales everything, this pill included, so it counter-scales
 * by the applied level and keeps one size at every zoom.
 */
export function ZoomIndicator({ level, appliedZoom, nonce, onReset }: ZoomIndicatorProps) {
  const [open, setOpen] = useState(false);
  const hideTimerRef = useRef<number | null>(null);
  const holdRef = useRef({ pointer: false, focus: false });

  const clearHideTimer = useCallback(() => {
    if (hideTimerRef.current !== null) {
      window.clearTimeout(hideTimerRef.current);
      hideTimerRef.current = null;
    }
  }, []);

  const scheduleHide = useCallback(() => {
    clearHideTimer();
    // Pointer or keyboard focus on the pill (to reach Reset) holds it open.
    if (holdRef.current.pointer || holdRef.current.focus) return;
    hideTimerRef.current = window.setTimeout(() => {
      hideTimerRef.current = null;
      setOpen(false);
    }, HIDE_AFTER_MS);
  }, [clearHideTimer]);

  useEffect(() => {
    if (nonce === 0) return;
    setOpen(true);
    scheduleHide();
  }, [nonce, scheduleHide]);

  useEffect(() => clearHideTimer, [clearHideTimer]);

  const layerStyle = { "--zoom-applied": appliedZoom } as CSSProperties;

  return (
    <div className="zoom-hud-layer" data-state={open ? "open" : "closed"} style={layerStyle}>
      <div
        className="zoom-hud"
        inert={!open}
        style={{ zoom: 1 / appliedZoom }}
        onPointerEnter={() => {
          holdRef.current.pointer = true;
          clearHideTimer();
        }}
        onPointerLeave={() => {
          holdRef.current.pointer = false;
          if (open) scheduleHide();
        }}
        onFocus={() => {
          holdRef.current.focus = true;
          clearHideTimer();
        }}
        onBlur={(event) => {
          if (event.currentTarget.contains(event.relatedTarget as Node | null)) return;
          holdRef.current.focus = false;
          if (open) scheduleHide();
        }}
      >
        <span className="zoom-hud-level mono-tabular" aria-hidden="true">
          {formatZoom(level)}
        </span>
        <button
          type="button"
          className="zoom-hud-reset"
          disabled={level === 1}
          aria-label="Reset zoom"
          onClick={onReset}
        >
          Reset
        </button>
      </div>
      <span className="sr-only" role="status">
        {nonce > 0 ? `Zoom ${formatZoom(level)}` : ""}
      </span>
    </div>
  );
}
