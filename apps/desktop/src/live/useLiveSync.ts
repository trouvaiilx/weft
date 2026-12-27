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
 * Keeps the open documents current while they are live, or after a peer's LAN
 * sync (Stage 6f, `FR-039`, `FR-043`, `FR-045`). Split view can have several
 * open; each is kept current on its own, once however many panes show it.
 *
 * The engine reports a change at most every 33 ms. The outline is refreshed
 * with the cheap projection only, one request at a time per document (a change
 * during a request asks for one more, never a queue). The review digest is
 * recomputed once things settle (`DIGEST_SETTLE_MS`), and only in Review mode,
 * so a burst of typing costs one digest, not one per keystroke. The document
 * list (review badges) is refreshed even later, for documents not open as well.
 */

export const DIGEST_SETTLE_MS = 600;
export const DOCUMENTS_SETTLE_MS = 1_500;

export interface LiveSyncHandlers {
  /** A fresh outline for an open document. */
  applyTree: (docId: DocumentId, tree: ProjectedTree) => void;
  applyDigest: (docId: DocumentId, digest: DiffDigest) => void;
  refreshDocuments: () => void;
  /** Everything, after a peer's on-demand sync changed an open document. */
  refreshWorkspace: () => void;
  /** The code `name` gave for this document no longer works, so it is off live. */
  codeExpired: (docId: DocumentId, title: string, name: string) => void;
  /** Bumped by every full refresh: a tree fetched before one is stale. */
  refreshEpoch: () => number;
}

export interface LiveSyncControls {
  /** Fetches the open live documents' outlines again (single flight each). */
  refreshTrees: () => void;
}

interface DocumentSync {
  running: boolean;
  again: boolean;
  digestTimer: number | null;
  digestRunning: boolean;
}

interface LiveSyncOptions {
  /** Every document on screen. */
  openDocIds: readonly DocumentId[];
  /** The one the user is in: where their presence goes. */
  focusedDocId: DocumentId | null;
  studyMode: StudyMode | null;
  enabled: boolean;
}

export function useLiveSync(
  { openDocIds, focusedDocId, studyMode, enabled }: LiveSyncOptions,
  handlers: LiveSyncHandlers
): LiveSyncControls {
  const handlersRef = useRef(handlers);
  handlersRef.current = handlers;
  const openRef = useRef(openDocIds);
  openRef.current = openDocIds;
  const focusedRef = useRef(focusedDocId);
  focusedRef.current = focusedDocId;
  const modeRef = useRef(studyMode);
  modeRef.current = studyMode;

  const syncs = useRef(new Map<DocumentId, DocumentSync>());
  const documentsTimer = useRef<number | null>(null);

  const controls = useRef<
    LiveSyncControls & { refreshTree: (docId: DocumentId) => void; scheduleDocuments: () => void }
  >(null!);
  if (controls.current === null) {
    const isOpen = (docId: DocumentId) => openRef.current.includes(docId);

    const syncOf = (docId: DocumentId): DocumentSync => {
      let sync = syncs.current.get(docId);
      if (!sync) {
        sync = { running: false, again: false, digestTimer: null, digestRunning: false };
        syncs.current.set(docId, sync);
      }
      return sync;
    };

    const scheduleDigest = (docId: DocumentId, heads: string[]) => {
      if (modeRef.current !== "Review" || heads.length === 0) return;
      const sync = syncOf(docId);
      if (sync.digestTimer !== null) window.clearTimeout(sync.digestTimer);
      sync.digestTimer = window.setTimeout(() => {
        sync.digestTimer = null;
        if (sync.digestRunning) {
          scheduleDigest(docId, heads);
          return;
        }
        sync.digestRunning = true;
        void weftClient
          .computeDigest(docId, heads)
          .then((digest) => {
            if (isOpen(docId) && modeRef.current === "Review") {
              handlersRef.current.applyDigest(docId, digest);
            }
          })
          .catch(() => {})
          .finally(() => {
            sync.digestRunning = false;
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

    const refreshTree = (docId: DocumentId) => {
      // Only a live document changes under the app's feet.
      if (!isOpen(docId) || !liveStore.get().rooms[docId]) return;
      const sync = syncOf(docId);
      if (sync.running) {
        sync.again = true;
        return;
      }
      sync.running = true;
      void (async () => {
        try {
          let attempts = 0;
          do {
            sync.again = false;
            const epoch = handlersRef.current.refreshEpoch();
            const next = await weftClient.getProjectedTree(docId);
            if (!isOpen(docId) || !next) return;
            // A full refresh or a save landed meanwhile, so this is a step back: fetch again.
            // While someone types steadily that can go on, so after three it is shown all the
            // same, for what collaborators wrote. It is never the last one shown.
            const overtaken = epoch !== handlersRef.current.refreshEpoch();
            if (overtaken) sync.again = true;
            if (!overtaken || attempts >= 3) {
              handlersRef.current.applyTree(docId, next);
              scheduleDigest(docId, next.heads);
            }
            attempts += 1;
          } while (sync.again);
        } catch {
          // The next change or full refresh tries again.
        } finally {
          sync.running = false;
        }
      })();
    };

    controls.current = {
      refreshTree,
      refreshTrees: () => openRef.current.forEach(refreshTree),
      scheduleDocuments,
    };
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
        if (opened && event.doc_id === focusedRef.current) localPresence.resend();
        switch (event.type) {
          case "doc_changed":
            refreshTree(event.doc_id);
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
        if (openRef.current.includes(docId)) handlersRef.current.refreshWorkspace();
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
      for (const sync of syncs.current.values()) {
        if (sync.digestTimer !== null) window.clearTimeout(sync.digestTimer);
        sync.digestTimer = null;
      }
      if (documentsTimer.current !== null) window.clearTimeout(documentsTimer.current);
      documentsTimer.current = null;
    };
  }, [enabled]);

  // Where to send this user's presence.
  useEffect(() => {
    localPresence.setDocument(focusedDocId);
  }, [focusedDocId]);

  // Who is already in the documents on screen.
  const openKey = openDocIds.join(" ");
  useEffect(() => {
    if (!enabled) return;
    let active = true;
    for (const docId of openRef.current) {
      void weftClient
        .livePresence(docId)
        .then((peers) => {
          if (active && Array.isArray(peers) && peers.length > 0) setPresence(docId, peers);
        })
        .catch(() => {});
    }
    return () => {
      active = false;
    };
  }, [openKey, enabled]);

  return controls.current;
}
