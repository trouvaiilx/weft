import { weftClient } from "../api/weftClient";
import type { DocumentId, NodeId, PresenceField, PresenceUpdate } from "../types/ipc";
import { liveStore } from "./liveStore";

/**
 * Sends where this user is to a live document's room (Stage 6f, `FR-040`).
 *
 * The editor reports every selection change; this keeps only the latest and
 * sends at most one update per `SEND_GAP_MS` (the engine throttles again), and
 * nothing at all when the open document is not live. Typing is reported for
 * `TYPING_MS` after the last keystroke.
 */

export const SEND_GAP_MS = 50;
export const TYPING_MS = 1_500;

let docId: DocumentId | null = null;
let current: PresenceUpdate = { node_id: null, field: null, anchor: null, head: null, typing: false };
let lastSent = "";
let lastSentAt = 0;
let sendTimer: ReturnType<typeof setTimeout> | null = null;
let typingTimer: ReturnType<typeof setTimeout> | null = null;

function isLive(): boolean {
  return docId !== null && liveStore.get().rooms[docId] !== undefined;
}

function flush(): void {
  sendTimer = null;
  if (!docId || !isLive()) return;
  const key = JSON.stringify(current);
  if (key === lastSent) return;
  lastSent = key;
  lastSentAt = Date.now();
  void weftClient.liveUpdatePresence(docId, current).catch(() => {});
}

function schedule(): void {
  if (sendTimer !== null) return;
  const wait = Math.max(0, SEND_GAP_MS - (Date.now() - lastSentAt));
  if (wait === 0) {
    flush();
  } else {
    sendTimer = setTimeout(flush, wait);
  }
}

export const localPresence = {
  /** The open document changed: start over with nothing selected. */
  setDocument(next: DocumentId | null): void {
    if (next === docId) return;
    docId = next;
    current = { node_id: null, field: null, anchor: null, head: null, typing: false };
    lastSent = "";
  },

  /** Whether this is the document whose room hears about this user. */
  isAt(document: DocumentId): boolean {
    return docId === document;
  },

  /** The selected section; clears any caret until an editor reports one. */
  selectSection(nodeId: NodeId | null): void {
    if (current.node_id === nodeId) return;
    current = { node_id: nodeId, field: null, anchor: null, head: null, typing: false };
    schedule();
  },

  /** A caret or selection in the selected section's title or body. */
  caret(nodeId: NodeId, field: PresenceField, anchor: number, head: number): void {
    current = { ...current, node_id: nodeId, field, anchor, head };
    schedule();
  },

  /** The open document went live: say where we are now, not at the next move. */
  resend(): void {
    lastSent = "";
    schedule();
  },

  /** Focus left the section's fields. */
  blur(nodeId: NodeId): void {
    if (current.node_id !== nodeId) return;
    current = { ...current, field: null, anchor: null, head: null, typing: false };
    schedule();
  },

  /** A keystroke: typing until `TYPING_MS` pass without another. */
  typed(): void {
    if (!current.typing) {
      current = { ...current, typing: true };
      schedule();
    }
    if (typingTimer !== null) clearTimeout(typingTimer);
    typingTimer = setTimeout(() => {
      typingTimer = null;
      current = { ...current, typing: false };
      schedule();
    }, TYPING_MS);
  },

  /** For tests. */
  snapshot(): PresenceUpdate {
    return current;
  },

  /** For tests. */
  reset(): void {
    docId = null;
    current = { node_id: null, field: null, anchor: null, head: null, typing: false };
    lastSent = "";
    lastSentAt = 0;
    if (sendTimer !== null) clearTimeout(sendTimer);
    if (typingTimer !== null) clearTimeout(typingTimer);
    sendTimer = null;
    typingTimer = null;
  },
};
