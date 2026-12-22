import { useEffect, useState } from "react";
import { IDLE_AFTER_MS } from "./identity";

/**
 * The current time, refreshed only when one of `activeAtMs` crosses the idle
 * threshold: carets and avatars fade without a per-second re-render.
 */
export function useIdleNow(activeAtMs: readonly number[]): number {
  const [now, setNow] = useState(() => Date.now());
  const key = activeAtMs.join(",");

  useEffect(() => {
    const current = Date.now();
    setNow(current);
    const upcoming = activeAtMs
      .map((at) => at + IDLE_AFTER_MS)
      .filter((at) => at > current);
    if (upcoming.length === 0) return;
    const timer = window.setTimeout(
      () => setNow(Date.now()),
      Math.min(...upcoming) - current + 20
    );
    return () => window.clearTimeout(timer);
    // `key` stands for the list's contents.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);

  return now;
}
