import { useEffect, useLayoutEffect, useState, type RefObject } from "react";

/** Below this, an editor (400px) and a docked digest (280px) do not both fit. */
export const COMPACT_PANE_WIDTH = 680;

/**
 * Whether a pane is too narrow to dock its review digest, or `null` before it
 * has been measured.
 *
 * A change of layout (`share`, the pane's part of the editor area) is measured
 * before it is painted: a new narrow pane never shows a docked digest only to
 * take it away, and one that shrinks never squeezes its text for a frame. The
 * observer covers the rest: the window, the sidebar and a divider being dragged.
 * Only a different answer renders.
 */
export function useCompactPane(ref: RefObject<HTMLElement | null>, share: number): boolean | null {
  const [compact, setCompact] = useState<boolean | null>(null);
  useLayoutEffect(() => {
    const width = ref.current?.offsetWidth ?? 0;
    setCompact(width > 0 && width < COMPACT_PANE_WIDTH);
  }, [ref, share]);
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
