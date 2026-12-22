import { useEffect, useRef } from "react";
import { weftClient } from "../api/weftClient";
import type {
  DiffDigest,
  DocumentId,
  ProjectedTree,
  StudyMode,
} from "../types/ipc";
import { applyLiveEvent, liveStore, setPresence, setRooms } from "./liveStore";
import { localPresence } from "./presence";

/**
 * Keeps the open document current while it is live, or after a peer's LAN sync
 * (Stage 6f, `FR-039`, `FR-043`, `FR-045`).
 *
 * The engine reports a change at most every 33 ms. The outline is refreshed
 * with the cheap projection only, one request at a time (a change during a
 * request asks for one more, never a queue). The review digest is recomputed
 * once things settle (`DIGEST_SETTLE_MS`), and only in Review mode, so a burst
 * of typing costs one digest, not one per keystroke. The document list (review
 * badges) is refreshed even later, for documents not open as well.
 */

export const DIGEST_SETTLE_MS = 600;
export const DOCUMENTS_SETTLE_MS = 1_500;

export interface LiveSyncHandlers {
  /** A fresh outline for the open document. */
  applyTree: (docId: DocumentId, tree: ProjectedTree) => void;
  applyDigest: (docId: DocumentId, digest: DiffDigest) => void;
  refreshDocuments: () => void;
  /** Everything, after a peer's on-demand sync changed the open document. */
  refreshWorkspace: () => void;
  /** The code `name` gave for this document no longer works, so it is off live. */
  codeExpired: (docId: DocumentId, title: string, name: string) => void;
  /** Bumped by every full refresh: a tree fetched before one is stale. */
  refreshEpoch: () => number;
}

export interface LiveSyncControls {
  /** Fetches the open document's outline again (single flight). */
  refreshTree: () => void;
}

export function useLiveSync(
  activeDocId: DocumentId | null,
  studyMode: StudyMode | null,
  enabled: boolean,
  handlers: LiveSyncHandlers
): LiveSyncControls {
  const handlersRef = useRef(handlers);
  handlersRef.current = handlers;
  const activeRef = useRef(activeDocId);
  activeRef.current = activeDocId;
  const modeRef = useRef(studyMode);
  modeRef.current = studyMode;

  const tree = useRef({ running: false, again: false });
  const digestTimer = useRef<number | null>(null);
  const digestRunning = useRef(false);
  const documentsTimer = useRef<number | null>(null);

  const controls = useRef<LiveSyncControls & { scheduleDigest: (docId: DocumentId, heads: string[]) => void; scheduleDocuments: () => void }>(null!);
  if (controls.current === null) {
    const scheduleDigest = (docId: DocumentId, heads: string[]) => {
      if (modeRef.current !== "Review" || heads.length === 0) return;
      if (digestTimer.current !== null) window.clearTimeout(digestTimer.current);
      digestTimer.current = window.setTimeout(() => {
        digestTimer.current = null;
        if (digestRunning.current) {
          scheduleDigest(docId, heads);
          return;
        }
        digestRunning.current = true;
        void weftClient
          .computeDigest(docId, heads)
          .then((digest) => {
            if (activeRef.current === docId && modeRef.current === "Review") {
              handlersRef.current.applyDigest(docId, digest);
            }
          })
          .catch(() => {})
          .finally(() => {
            digestRunning.current = false;
          });
      }, DIGEST_SETTLE_MS);
    };

    const scheduleDocuments = () => {
      if (documentsTimer.current !== null) return;
      documentsTimer.current = window.setTimeout(() => {
        documentsTimer.current = null;
        handlersRef.current.refreshDocuments();
      }, DOCUMENTS_SETTLE_MS);
    };

    const refreshTree = () => {
      const docId = activeRef.current;
      // Only a live document changes under the app's feet.
      if (!docId || !liveStore.get().rooms[docId]) return;
      const state = tree.current;
      if (state.running) {
        state.again = true;
        return;
      }
      state.running = true;
      void (async () => {
        try {
          let attempts = 0;
          do {
            state.again = false;
            const epoch = handlersRef.current.refreshEpoch();
            const next = await weftClient.getProjectedTree(docId);
            if (activeRef.current !== docId || !next) return;
            if (epoch !== handlersRef.current.refreshEpoch() && attempts < 3) {
              // A full refresh landed meanwhile; fetch again rather than step back.
              state.again = true;
            } else {
              handlersRef.current.applyTree(docId, next);
              scheduleDigest(docId, next.heads);
            }
            attempts += 1;
          } while (state.again);
        } catch {
          // The next change or full refresh tries again.
        } finally {
          state.running = false;
        }
      })();
    };

    controls.current = { refreshTree, scheduleDigest, scheduleDocuments };
  }

  // Engine and sync events.
  useEffect(() => {
    if (!enabled) return;
    let active = true;
    const unsubscribers: Array<() => void> = [];
    const { refreshTree, scheduleDocuments } = controls.current;

    void weftClient
      .liveOverview()
      .then((overview) => {
        if (active && overview) setRooms(overview.rooms ?? []);
      })
      .catch(() => {});

    void weftClient
      .onLiveEvent((event) => {
        const opened = event.type === "status" && !liveStore.get().rooms[event.doc_id];
        applyLiveEvent(event);
        if (opened && event.doc_id === activeRef.current) localPresence.resend();
        switch (event.type) {
          case "doc_changed":
            if (event.doc_id === activeRef.current) refreshTree();
            scheduleDocuments();
            break;
          case "joined":
          case "closed":
            handlersRef.current.refreshDocuments();
            break;
          case "code_expired":
            handlersRef.current.codeExpired(event.doc_id, event.title, event.name);
            break;
          default:
            break;
        }
      })
      .then((unlisten) => {
        if (active) unsubscribers.push(unlisten);
        else unlisten();
      })
      .catch(() => {});

    void weftClient
      .onSyncApplied((docId) => {
        if (docId === activeRef.current) handlersRef.current.refreshWorkspace();
        else handlersRef.current.refreshDocuments();
      })
      .then((unlisten) => {
        if (active) unsubscribers.push(unlisten);
        else unlisten();
      })
      .catch(() => {});

    return () => {
      active = false;
      for (const unlisten of unsubscribers) unlisten();
      if (digestTimer.current !== null) window.clearTimeout(digestTimer.current);
      if (documentsTimer.current !== null) window.clearTimeout(documentsTimer.current);
      digestTimer.current = null;
      documentsTimer.current = null;
    };
  }, [enabled]);

  // The open document: whose presence to show, where to send ours.
  useEffect(() => {
    localPresence.setDocument(activeDocId);
    if (!enabled || !activeDocId) return;
    let active = true;
    void weftClient
      .livePresence(activeDocId)
      .then((peers) => {
        if (active && Array.isArray(peers) && peers.length > 0) setPresence(activeDocId, peers);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [activeDocId, enabled]);

  return { refreshTree: controls.current.refreshTree };
}
