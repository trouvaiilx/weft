import { useSyncExternalStore } from "react";

/**
 * Says what a change on screen did, for screen readers: panes opening, closing
 * and moving have no text of their own. One polite region for the whole app.
 */

let message = "";
const listeners = new Set<() => void>();

export function announce(text: string): void {
  // The same words twice in a row are still news: a trailing space tells them apart.
  message = text === message ? `${text}\u00a0` : text;
  for (const listener of listeners) listener();
}

export function LiveAnnouncer() {
  const text = useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => message
  );
  return (
    <div className="sr-only" aria-live="polite" data-announcer="">
      {text}
    </div>
  );
}
