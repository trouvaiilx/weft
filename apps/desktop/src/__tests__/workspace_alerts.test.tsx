import "@testing-library/jest-dom/vitest";
import { act, cleanup, render, renderHook, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { DocumentSummary, OpenedFiles } from "../types/ipc";

const { client, events } = vi.hoisted(() => {
  const events = { save: (_docIds: string[]) => {}, files: () => {} };
  return {
    events,
    client: {
      onSaveState: vi.fn(async (handler: (docIds: string[]) => void) => {
        events.save = handler;
        return () => {};
      }),
      countUnreadableDocuments: vi.fn(async () => 0),
      onFilesWaiting: vi.fn(async (handler: () => void) => {
        events.files = handler;
        return () => {};
      }),
      openWaitingFiles: vi.fn(async (): Promise<OpenedFiles> => ({ opened: [], failed: [] })),
    },
  };
});
vi.mock("../api/weftClient", () => ({ weftClient: client }));

import {
  WorkspaceAlerts,
  useUnreadableCount,
  useUnsavedDocuments,
} from "../components/WorkspaceAlerts";
import { useWaitingFiles } from "../openedFiles";

const documents = [
  { doc_id: "a", title: "Plan" },
  { doc_id: "b", title: "Budget" },
] as DocumentSummary[];

function Workspace({ onSaved = () => {} }: { onSaved?: () => void }) {
  return (
    <WorkspaceAlerts
      error={null}
      onDismissError={() => {}}
      unsaved={useUnsavedDocuments(onSaved)}
      documents={documents}
      unreadableCount={useUnreadableCount(true)}
      openedFiles={null}
      onDismissOpenedFiles={() => {}}
    />
  );
}

function Opened({ files, onDismiss = () => {} }: { files: OpenedFiles; onDismiss?: () => void }) {
  return (
    <WorkspaceAlerts
      error={null}
      onDismissError={() => {}}
      unsaved={[]}
      documents={documents}
      unreadableCount={0}
      openedFiles={files}
      onDismissOpenedFiles={onDismiss}
    />
  );
}

afterEach(cleanup);

describe("files opened with Weft", () => {
  beforeEach(() => vi.clearAllMocks());

  it("opens those from before the window was ready, then later ones", async () => {
    const lot = (id: string): OpenedFiles => ({
      opened: [{ doc_id: id, already_here: false }],
      failed: [],
    });
    client.openWaitingFiles.mockResolvedValueOnce(lot("a"));
    const onOpened = vi.fn();
    const { rerender } = renderHook(
      ({ ready }) => useWaitingFiles(ready, onOpened, () => {}),
      { initialProps: { ready: false } }
    );
    await act(async () => {});
    expect(client.openWaitingFiles).not.toHaveBeenCalled();

    rerender({ ready: true });
    await act(async () => {});
    expect(onOpened).toHaveBeenLastCalledWith(lot("a"));

    client.openWaitingFiles.mockResolvedValueOnce(lot("b"));
    await act(async () => events.files());
    expect(onOpened).toHaveBeenLastCalledWith(lot("b"));

    await act(async () => events.files());
    expect(onOpened).toHaveBeenCalledTimes(2);
  });

  it("says nothing about a document that is new here", () => {
    render(<Opened files={{ opened: [{ doc_id: "a", already_here: false }], failed: [] }} />);
    expect(screen.queryByRole("status")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("says that the copy here is open, and nothing went into it", () => {
    const onDismiss = vi.fn();
    render(
      <Opened
        files={{ opened: [{ doc_id: "a", already_here: true }], failed: [] }}
        onDismiss={onDismiss}
      />
    );
    expect(screen.getByRole("status")).toHaveTextContent(
      "\u201cPlan\u201d was already in Weft, so your copy is open. Nothing from the file was added to it."
    );
    screen.getByRole("button", { name: "Dismiss" }).click();
    expect(onDismiss).toHaveBeenCalledOnce();
  });

  it("names a file that could not be opened, and why", () => {
    const failed = [{ name: "a.weft", message: "The file could not be read." }];
    const { rerender } = render(<Opened files={{ opened: [], failed }} />);
    expect(screen.getByRole("alert")).toHaveTextContent(
      "\u201ca.weft\u201d was not opened. The file could not be read."
    );
    rerender(<Opened files={{ opened: [], failed: [...failed, { name: "b", message: "" }] }} />);
    expect(screen.getByRole("alert")).toHaveTextContent("2 files were not opened: a.weft, b.");
  });
});

describe("workspace alerts", () => {
  beforeEach(() => vi.clearAllMocks());

  it("says which document is not saved for as long as that is so", async () => {
    const onSaved = vi.fn();
    render(<Workspace onSaved={onSaved} />);
    await act(async () => {});
    expect(screen.queryByRole("alert")).toBeNull();

    act(() => events.save(["a"]));
    expect(screen.getByRole("alert")).toHaveTextContent("\u201cPlan\u201d are not saved");
    expect(screen.queryByRole("button")).toBeNull();
    act(() => events.save(["a", "b"]));
    expect(screen.getByRole("alert")).toHaveTextContent("2 documents are not saved");
    expect(onSaved).not.toHaveBeenCalled();

    act(() => events.save([]));
    expect(screen.queryByRole("alert")).toBeNull();
    expect(onSaved).toHaveBeenCalledOnce();
  });

  it("mentions documents that cannot be read until it is dismissed", async () => {
    client.countUnreadableDocuments.mockResolvedValue(1);
    render(<Workspace />);
    expect(await screen.findByRole("alert")).toHaveTextContent("1 document can\u2019t be read");
    act(() => screen.getByRole("button", { name: "Dismiss alert" }).click());
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
