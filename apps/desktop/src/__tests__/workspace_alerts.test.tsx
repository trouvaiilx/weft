import "@testing-library/jest-dom/vitest";
import { act, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { DocumentSummary } from "../types/ipc";

const { client, events } = vi.hoisted(() => {
  const events = { save: (_docIds: string[]) => {} };
  return {
    events,
    client: {
      onSaveState: vi.fn(async (handler: (docIds: string[]) => void) => {
        events.save = handler;
        return () => {};
      }),
      countUnreadableDocuments: vi.fn(async () => 0),
    },
  };
});
vi.mock("../api/weftClient", () => ({ weftClient: client }));

import {
  WorkspaceAlerts,
  useUnreadableCount,
  useUnsavedDocuments,
} from "../components/WorkspaceAlerts";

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
    />
  );
}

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
