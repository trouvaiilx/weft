import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { DiffDigest, LiveEvent, ProjectedTree, RoomStatus } from "../types/ipc";

/** Live collaboration with several documents on screen (`FR-039`, `FR-047`). */

const { client, events } = vi.hoisted(() => ({
  events: { live: null as ((event: unknown) => void) | null, applied: null as ((id: string) => void) | null },
  client: {
    liveOverview: vi.fn(async () => null),
    livePresence: vi.fn(async () => []),
    livePublishPresence: vi.fn(async () => {}),
    getProjectedTree: vi.fn(),
    computeDigest: vi.fn(),
    onLiveEvent: vi.fn(async (handler: (event: unknown) => void) => {
      events.live = handler;
      return () => {};
    }),
    onSyncApplied: vi.fn(async (handler: (id: string) => void) => {
      events.applied = handler;
      return () => {};
    }),
  },
}));
vi.mock("../api/weftClient", () => ({ weftClient: client }));

import { liveStore, setRooms } from "../live/liveStore";
import { localPresence } from "../live/presence";
import { DIGEST_SETTLE_MS, useLiveSync, type LiveSyncHandlers } from "../live/useLiveSync";

const room = (docId: string) =>
  ({ doc_id: docId, title: docId, members: [], queued_changes: 0, joining: false, invited_by: null, away: 0 }) as RoomStatus;
const tree = (head: string) =>
  ({ heads: [head], roots: [], nodes: {}, tombstones: {}, anomalies: [], has_uncommitted_ops: false }) as unknown as ProjectedTree;

function handlers(): LiveSyncHandlers {
  return {
    applyTree: vi.fn(),
    applyDigest: vi.fn(),
    refreshDocuments: vi.fn(),
    refreshWorkspace: vi.fn(),
    codeExpired: vi.fn(),
    refreshEpoch: () => 0,
  };
}

const changed = (docId: string) =>
  act(async () => {
    events.live?.({ type: "doc_changed", doc_id: docId } as unknown as LiveEvent);
  });

beforeEach(() => {
  vi.useFakeTimers();
  vi.clearAllMocks();
  liveStore.reset();
  localPresence.reset();
  setRooms([room("a"), room("b"), room("c")]);
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("live documents in several panes", () => {
  it("keeps every document on screen current, each with its own digest", async () => {
    client.getProjectedTree.mockImplementation(async (docId: string) => tree(`h-${docId}`));
    client.computeDigest.mockImplementation(
      async (docId: string) => ({ doc_id: docId }) as unknown as DiffDigest
    );
    const seen = handlers();
    renderHook(() =>
      useLiveSync({ openDocIds: ["a", "b"], focusedDocId: "a", studyMode: "Review", enabled: true }, seen)
    );
    await act(async () => {});

    await changed("b");
    await changed("a");
    expect(seen.applyTree).toHaveBeenCalledWith("b", tree("h-b"));
    expect(seen.applyTree).toHaveBeenCalledWith("a", tree("h-a"));
    // One that is not on screen costs nothing but its badge.
    await changed("c");
    expect(client.getProjectedTree).toHaveBeenCalledTimes(2);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(DIGEST_SETTLE_MS + 10);
    });
    expect(client.computeDigest).toHaveBeenCalledTimes(2);
    expect(seen.applyDigest).toHaveBeenCalledWith("a", { doc_id: "a" });
    expect(seen.applyDigest).toHaveBeenCalledWith("b", { doc_id: "b" });
  });

  it("does not let one slow document hold up another, and asks only once more after a burst", async () => {
    let finishA: (tree: ProjectedTree) => void = () => {};
    client.getProjectedTree.mockImplementation((docId: string) =>
      docId === "a" ? new Promise((done) => (finishA = done)) : Promise.resolve(tree("h-b"))
    );
    const seen = handlers();
    renderHook(() =>
      useLiveSync({ openDocIds: ["a", "b"], focusedDocId: "a", studyMode: "SilentMerge", enabled: true }, seen)
    );
    await act(async () => {});
    await changed("a");
    await changed("a");
    await changed("a");
    await changed("b");
    expect(seen.applyTree).toHaveBeenCalledTimes(1);
    expect(seen.applyTree).toHaveBeenCalledWith("b", tree("h-b"));
    await act(async () => finishA(tree("h-1")));
    await act(async () => finishA(tree("h-2")));
    const forA = client.getProjectedTree.mock.calls.filter(([docId]) => docId === "a");
    expect(forA).toHaveLength(2);
    expect(seen.applyTree).toHaveBeenLastCalledWith("a", tree("h-2"));
    // SilentMerge never computes a digest.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(DIGEST_SETTLE_MS + 10);
    });
    expect(client.computeDigest).not.toHaveBeenCalled();
  });

  it("does not apply an answer for a document whose panes were closed meanwhile", async () => {
    let finish: (tree: ProjectedTree) => void = () => {};
    client.getProjectedTree.mockImplementation(() => new Promise((done) => (finish = done)));
    const seen = handlers();
    const { rerender } = renderHook(
      ({ open }: { open: string[] }) =>
        useLiveSync({ openDocIds: open, focusedDocId: "a", studyMode: "Review", enabled: true }, seen),
      { initialProps: { open: ["a", "b"] } }
    );
    await act(async () => {});
    await changed("b");
    rerender({ open: ["a"] });
    await act(async () => finish(tree("late")));
    expect(seen.applyTree).not.toHaveBeenCalled();
  });

  it("refreshes for a peer's sync of any document on screen", async () => {
    const seen = handlers();
    renderHook(() =>
      useLiveSync({ openDocIds: ["a", "b"], focusedDocId: "a", studyMode: "Review", enabled: true }, seen)
    );
    await act(async () => {});
    act(() => events.applied?.("b"));
    expect(seen.refreshWorkspace).toHaveBeenCalledTimes(1);
    act(() => events.applied?.("c"));
    expect(seen.refreshWorkspace).toHaveBeenCalledTimes(1);
    expect(seen.refreshDocuments).toHaveBeenCalledTimes(1);
  });
});
