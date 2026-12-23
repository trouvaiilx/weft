import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPreviewMock } from "../api/previewMock";
import { weftClient } from "../api/weftClient";
import { App } from "../App";
import { ReviewDigestPanel } from "../components/ReviewDigestPanel";
import { openFromHome } from "../test/home";
import type { ContributorInfo, DiffDigest, TextClash } from "../types/ipc";

/** Words several people changed at once, and choosing which to keep (FR-053, FR-054). */

const person = (name: string): ContributorInfo => ({
  actor_id_hex: `${name}-actor`,
  short_id: name.slice(0, 6),
  display_label: name,
  is_unknown_actor: false,
  latest_timestamp_ms: null,
});

const own = (text: string) => ({ text, contributors: [person("Avery")], is_own: true });
const noor = (text: string) => ({ text, contributors: [person("Noor")], is_own: false });

const NUMBER: TextClash = {
  id: "number",
  kind: "number",
  before: "10",
  now: "25",
  versions: [own("15"), noor("20")],
};

function digestWith(clashes: TextClash[]): DiffDigest {
  return {
    doc_id: "doc",
    from_heads: ["h0"],
    target_heads: ["h1"],
    solo_local_nodes_excluded: 0,
    entries: [
      {
        node_id: "n1",
        display_title: "Budget",
        is_tombstoned: false,
        current_path: ["Budget"],
        facets: [{ Edit: { before_excerpt: "Order 10.", after_excerpt: "Order 25." } }],
        contributors: [person("Avery"), person("Noor")],
        is_compound_or_conflict: true,
        rationales: ["NotProvided"],
        clashes,
      },
    ],
  };
}

function panel(clashes: TextClash[], onSettleClash = vi.fn(async () => {})) {
  const view = (next: TextClash[]) => (
    <ReviewDigestPanel
      docId="doc"
      digest={digestWith(next)}
      tree={null}
      onGoToSection={() => {}}
      onInspectTombstone={() => {}}
      onMarkReviewed={async () => {}}
      onSettleClash={onSettleClash}
    />
  );
  const { rerender } = render(view(clashes));
  fireEvent.click(head());
  return { onSettleClash, show: (next: TextClash[]) => rerender(view(next)) };
}

const head = () => screen.getByRole("button", { name: /^Budget/ });
const options = () =>
  within(screen.getByRole("list", { name: "Versions to choose from" }))
    .getAllByRole("listitem")
    .map((item) => item.textContent);

afterEach(cleanup);

describe("a clash in the review digest", () => {
  it("shows every version with who wrote it, and settles the one that is kept", async () => {
    const { onSettleClash, show } = panel([NUMBER]);
    expect(head()).toHaveTextContent("Needs a choice");
    expect(screen.getByText("Different numbers")).toBeInTheDocument();
    expect(options()).toEqual(["15YouKeep", "20NoorKeep"]);

    fireEvent.click(screen.getByRole("button", { name: "Keep: 20" }));
    expect(onSettleClash).toHaveBeenCalledWith("doc", "n1", "number", { Version: 1 });
    // One choice at a time.
    expect(screen.getByRole("button", { name: "Keep: 15" })).toBeDisabled();
    show([]);
    await waitFor(() => expect(head()).toHaveFocus());
    expect(screen.queryByText("Different numbers")).not.toBeInTheDocument();
    expect(head()).toHaveTextContent("Conflict");
  });

  it.each<[string, Partial<TextClash>, string[]]>([
    [
      "two words that can both stay",
      { kind: "wording", versions: [own("Monday"), noor("Tuesday")], both: "Monday Tuesday" },
      ["MondayYouKeep", "TuesdayNoorKeep", "Monday TuesdayBothKeep both"],
    ],
    [
      "words one person removed",
      { kind: "removed", versions: [noor(""), own("after 6pm")] },
      ["Removed by NoorRemove", "after 6pmYouKeep"],
    ],
    [
      "one change made twice",
      {
        kind: "same",
        versions: [
          { text: "receive ", contributors: [person("Avery"), person("Noor")], is_own: true },
        ],
      },
      ["receiveAvery and NoorKeep one"],
    ],
    [
      "a sentence that may say something else now",
      { kind: "meaning", versions: [own("Not paid."), noor("Paid twice.")], both: "Not paid twice." },
      ["Not paid twice.As it is nowKeep", "Not paid.YouKeep", "Paid twice.NoorKeep"],
    ],
  ])("offers what fits %s", (_, clash, expected) => {
    const { onSettleClash } = panel([{ ...NUMBER, ...clash } as TextClash]);
    expect(options()).toEqual(expected);
    if (clash.both) {
      fireEvent.click(screen.getByRole("button", { name: new RegExp(`: ${clash.both}$`) }));
      expect(onSettleClash).toHaveBeenCalledWith("doc", "n1", "number", "Both");
    }
  });

  it("says why a version could not be kept, and lets the user choose again", async () => {
    panel(
      [NUMBER],
      vi.fn(async () => {
        throw {
          code: "InvalidOperation",
          message: "These words have changed since the review opened.",
          recoverable: true,
        };
      })
    );
    fireEvent.click(screen.getByRole("button", { name: "Keep: 15" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("These words have changed");
    expect(screen.getByRole("button", { name: "Keep: 15" })).toBeEnabled();
  });

  it("leaves a digest without clashes as it was", () => {
    panel([]);
    expect(head()).toHaveTextContent("Conflict");
    expect(screen.queryByRole("list", { name: "Words to choose" })).not.toBeInTheDocument();
  });
});

describe("choosing in the app", () => {
  beforeEach(async () => {
    localStorage.clear();
    resetPreviewMock();
    render(<App />);
    await openFromHome(/^Architecture Specification/);
  });

  it("changes the text in the open editor and ends the question", async () => {
    const settle = vi.spyOn(weftClient, "settleClash");
    const digest = screen.getByRole("complementary", { name: /review digest/i });
    const row = within(digest).getByRole("button", { name: /^1\.2 Direct/ });
    fireEvent.click(row);
    fireEvent.click(within(digest).getAllByRole("button", { name: "Go to section" })[0]);
    const text = () => document.querySelector(".editor-body-prose")?.textContent;
    await waitFor(() => expect(text()).toContain("after 645 seconds"));

    fireEvent.click(within(digest).getByRole("button", { name: "Keep: 60" }));
    await waitFor(() => expect(text()).toContain("after 60 seconds"));
    expect(settle).toHaveBeenCalledOnce();
    expect(within(digest).queryByText("Different numbers")).not.toBeInTheDocument();
    expect(row).toHaveTextContent("Conflict");
  });
});
