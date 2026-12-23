import { useRef, useSyncExternalStore } from "react";
import type {
  ActivityKind,
  DocumentId,
  LiveEvent,
  NodeId,
  PeerPresence,
  RoomStatus,
} from "../types/ipc";

/**
 * Live collaboration state (Stage 6f, `FR-037`..`FR-046`), outside React state.
 *
 * Presence can change ~25 times a second per person, so components read it
 * through `useLive(selector, isEqual)`: a component re-renders only when its
 * own slice changes (the outline only when someone moves to another section,
 * a section's carets only when a caret in that section moves).
 */

/** What a notice can say about this user rather than a collaborator. */
export type OwnActivity =
  /** Live again with the same code, theirs or `invitedBy`'s. */
  { kind: "resumed"; invitedBy: string | null };

/** A notice: someone joined, left, or saved a checkpoint; or what this user's own action did. */
export interface LiveNotice {
  id: number;
  docId: DocumentId;
  peerId: string;
  name: string;
  actorHex: string;
  activity: ActivityKind | OwnActivity;
  atMs: number;
}

export interface FollowTarget {
  docId: DocumentId;
  peerId: string;
  /** The pane that goes along, when the document is open in several; others stay put. */
  paneId?: string | null;
}

export interface LiveState {
  rooms: Record<DocumentId, RoomStatus>;
  presence: Record<DocumentId, PeerPresence[]>;
  notices: LiveNotice[];
  following: FollowTarget | null;
}

/** At most this many notices show at once; older ones make way. */
export const MAX_NOTICES = 4;

const EMPTY: LiveState = { rooms: {}, presence: {}, notices: [], following: null };

let state: LiveState = EMPTY;
let nextNoticeId = 1;
const listeners = new Set<() => void>();

export const liveStore = {
  get(): LiveState {
    return state;
  },
  set(update: (current: LiveState) => LiveState): void {
    const next = update(state);
    if (next === state) return;
    state = next;
    for (const listener of listeners) listener();
  },
  subscribe(listener: () => void): () => void {
    listeners.add(listener);
    return () => listeners.delete(listener);
  },
  /** Tests start from nothing. */
  reset(): void {
    state = EMPTY;
    nextNoticeId = 1;
    for (const listener of listeners) listener();
  },
};

/**
 * Reads a slice of the live state; the component re-renders only when
 * `isEqual` says the slice changed.
 */
export function useLive<T>(
  selector: (state: LiveState) => T,
  isEqual: (a: T, b: T) => boolean = Object.is
): T {
  const cache = useRef<{ state: LiveState; selector: typeof selector; value: T } | null>(null);
  const getSnapshot = (): T => {
    const current = liveStore.get();
    const cached = cache.current;
    if (cached && cached.state === current && cached.selector === selector) return cached.value;
    const value = selector(current);
    if (cached && isEqual(cached.value, value)) {
      cache.current = { state: current, selector, value: cached.value };
      return cached.value;
    }
    cache.current = { state: current, selector, value };
    return value;
  };
  return useSyncExternalStore(liveStore.subscribe, getSnapshot, getSnapshot);
}

/** Applies an engine event; returns nothing the caller must act on. */
export function applyLiveEvent(event: LiveEvent): void {
  switch (event.type) {
    case "status": {
      const { type: _type, ...room } = event;
      liveStore.set((s) => ({ ...s, rooms: { ...s.rooms, [room.doc_id]: room } }));
      return;
    }
    case "closed":
      liveStore.set((s) => {
        const rooms = { ...s.rooms };
        const presence = { ...s.presence };
        delete rooms[event.doc_id];
        delete presence[event.doc_id];
        const following = s.following?.docId === event.doc_id ? null : s.following;
        return { ...s, rooms, presence, following };
      });
      return;
    case "presence":
      setPresence(event.doc_id, event.peers);
      return;
    case "activity":
      pushNotice({
        docId: event.doc_id,
        peerId: event.peer_id,
        name: event.name,
        actorHex: event.actor_hex,
        activity: event.activity,
        atMs: event.at_ms,
      });
      return;
    default:
      return;
  }
}

export function setRooms(rooms: RoomStatus[]): void {
  liveStore.set((s) => ({
    ...s,
    rooms: Object.fromEntries(rooms.map((room) => [room.doc_id, room])),
  }));
}

export function setPresence(docId: DocumentId, peers: PeerPresence[]): void {
  liveStore.set((s) => {
    const following =
      s.following?.docId === docId && !peers.some((p) => p.peer_id === s.following?.peerId)
        ? null
        : s.following;
    return { ...s, presence: { ...s.presence, [docId]: peers }, following };
  });
}

export function pushNotice(notice: Omit<LiveNotice, "id">): void {
  const id = nextNoticeId++;
  liveStore.set((s) => ({
    ...s,
    notices: [...s.notices, { ...notice, id }].slice(-MAX_NOTICES),
  }));
}

export function dismissNotice(id: number): void {
  liveStore.set((s) =>
    s.notices.some((n) => n.id === id)
      ? { ...s, notices: s.notices.filter((n) => n.id !== id) }
      : s
  );
}

export function setFollowing(target: FollowTarget | null): void {
  liveStore.set((s) =>
    s.following?.docId === target?.docId &&
    s.following?.peerId === target?.peerId &&
    (s.following?.paneId ?? null) === (target?.paneId ?? null)
      ? s
      : { ...s, following: target }
  );
}

// ---- Selectors -----------------------------------------------------------------------------

export function roomOf(s: LiveState, docId: DocumentId | null): RoomStatus | null {
  return docId ? (s.rooms[docId] ?? null) : null;
}

export function peersOf(s: LiveState, docId: DocumentId | null): PeerPresence[] {
  return docId ? (s.presence[docId] ?? NO_PEERS) : NO_PEERS;
}

const NO_PEERS: PeerPresence[] = [];

/** Whom a pane is following in its document, if anyone. */
export function followedIn(
  s: LiveState,
  docId: DocumentId | null,
  paneId: string | null
): PeerPresence | null {
  const { following } = s;
  if (!docId || following?.docId !== docId) return null;
  if (following.paneId && paneId && following.paneId !== paneId) return null;
  return peersOf(s, docId).find((p) => p.peer_id === following.peerId) ?? null;
}

/** The people in one section, in one field (`null` field: anywhere in the section). */
export function peersIn(
  s: LiveState,
  docId: DocumentId | null,
  nodeId: NodeId | null,
  field: PeerPresence["field"] | "any"
): PeerPresence[] {
  if (!nodeId) return NO_PEERS;
  const all = peersOf(s, docId).filter(
    (p) => p.node_id === nodeId && (field === "any" || p.field === field)
  );
  return all.length === 0 ? NO_PEERS : all;
}

/** Equal when the same people are in the same places, typing or not, equally recent. */
export function samePresence(a: PeerPresence[], b: PeerPresence[]): boolean {
  if (a === b) return true;
  if (a.length !== b.length) return false;
  return a.every((p, i) => {
    const q = b[i];
    return (
      p.peer_id === q.peer_id &&
      p.name === q.name &&
      p.node_id === q.node_id &&
      p.field === q.field &&
      p.anchor === q.anchor &&
      p.head === q.head &&
      p.typing === q.typing &&
      p.active_at_ms === q.active_at_ms
    );
  });
}

/** Who is in which section, for the outline: equal unless someone changed section or typing. */
export interface OutlinePresence {
  peerId: string;
  name: string;
  actorHex: string;
  typing: boolean;
}

export function outlinePresence(
  s: LiveState,
  docId: DocumentId | null
): Map<NodeId, OutlinePresence[]> {
  const map = new Map<NodeId, OutlinePresence[]>();
  for (const p of peersOf(s, docId)) {
    if (!p.node_id) continue;
    const list = map.get(p.node_id) ?? [];
    list.push({ peerId: p.peer_id, name: p.name, actorHex: p.actor_hex, typing: p.typing });
    map.set(p.node_id, list);
  }
  return map;
}

export function sameOutlinePresence(
  a: Map<NodeId, OutlinePresence[]>,
  b: Map<NodeId, OutlinePresence[]>
): boolean {
  if (a.size !== b.size) return false;
  for (const [nodeId, list] of a) {
    const other = b.get(nodeId);
    if (!other || other.length !== list.length) return false;
    for (let i = 0; i < list.length; i += 1) {
      const p = list[i];
      const q = other[i];
      if (p.peerId !== q.peerId || p.typing !== q.typing || p.name !== q.name) return false;
    }
  }
  return true;
}
