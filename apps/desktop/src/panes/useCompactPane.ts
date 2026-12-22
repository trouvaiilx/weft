import { useEffect, useState, type RefObject } from "react";

/** Below this, an editor (400px) and a docked digest (280px) do not both fit. */
export const COMPACT_PANE_WIDTH = 680;

/**
 * Whether a pane is too narrow to dock its review digest. Resizing re-renders
 * only when the answer changes, not on every pixel.
 */
export function useCompactPane(ref: RefObject<HTMLElement | null>): boolean {
  const [compact, setCompact] = useState(false);
  useEffect(() => {
    const element = ref.current;
    if (!element || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => {
      if (element.offsetWidth > 0) setCompact(element.offsetWidth < COMPACT_PANE_WIDTH);
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [ref]);
  return compact;
}
