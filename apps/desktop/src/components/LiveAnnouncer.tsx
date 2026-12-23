import { useEffect, useState, useSyncExternalStore } from "react";
import { Presence } from "./Presence";

/**
 * Says what a change on screen did, for screen readers: panes opening, closing
 * and moving have no text of their own. One polite region for the whole app.
 *
 * A command that did nothing would look broken without a word, so its reason
 * (`explain`) is also shown for a moment.
 */

interface Message {
  text: string;
  /** On screen as well, not only read out. */
  shown: boolean;
}

let message: Message = { text: "", shown: false };
const listeners = new Set<() => void>();

/** Long enough to read a short sentence twice. */
const SHOWN_FOR_MS = 3200;

function say(text: string, shown: boolean): void {
  // The same words twice in a row are still news: a trailing space tells them apart.
  message = { text: text === message.text ? `${text}\u00a0` : text, shown };
  for (const listener of listeners) listener();
}

/** Reads out what just happened on screen. */
export function announce(text: string): void {
  say(text, false);
}

/** Reads out and shows why a command did nothing. */
export function explain(text: string): void {
  say(text, true);
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function LiveAnnouncer() {
  const latest = useSyncExternalStore(subscribe, () => message);
  const [expired, setExpired] = useState<Message | null>(null);
  useEffect(() => {
    if (!latest.shown) return;
    const timer = window.setTimeout(() => setExpired(latest), SHOWN_FOR_MS);
    return () => window.clearTimeout(timer);
  }, [latest]);

  return (
    <>
      <div className="sr-only" aria-live="polite" data-announcer="">
        {latest.text}
      </div>
      <Presence value={latest.shown && latest !== expired ? latest.text : null}>
        {(text) => (
          <div className="shell-note" aria-hidden="true">
            {text}
          </div>
        )}
      </Presence>
    </>
  );
}
