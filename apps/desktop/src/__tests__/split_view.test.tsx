import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "../App";
import { bodyEditorFor } from "../bodyEditorRegistry";
import { liveStore, setFollowing } from "../live/liveStore";
import { chargeAndPress } from "../test/charge";
import { createFromHome, openFromHome } from "../test/home";

/**
 * Split view through the whole app, over the browser preview's in-memory
 * workspace: "Architecture Specification" and "Usability Study Protocol".
 */

const SPEC = "Architecture Specification";
const STUDY = "Usability Study Protocol";

const panes = () => [...document.querySelectorAll<HTMLElement>(".pane")];
const paneNames = () => panes().map((pane) => pane.getAttribute("aria-label"));
const focusedPane = () => document.querySelector<HTMLElement>('.pane[data-focused="true"]')!;
const bodyOf = (pane: HTMLElement) => within(pane).getByLabelText("Node content");
const titleOf = (pane: HTMLElement) => within(pane).getByLabelText<HTMLInputElement>("Node title").value;
const outline = () => screen.getByRole("tree", { name: "Document outline" });
const announced = () => document.querySelector("[data-announcer]")?.textContent;
/** What is shown on screen when a command did nothing. */
const explained = () => document.querySelector(".shell-note")?.textContent ?? null;

function press(key: string, options: KeyboardEventInit = {}) {
  fireEvent.keyDown(window, { key, ctrlKey: true, ...options });
}
const splitRight = () => press("\\");
const splitDown = () => press("|", { shiftKey: true, code: "Backslash" });

async function openDocument(title: string) {
  const sidebar = screen.getByRole("complementary", { name: "Workspace" });
  fireEvent.click(await within(sidebar).findByRole("button", { name: new RegExp(`^${title}`) }));
  const shown = () => (panes().length > 1 ? focusedPane() : panes()[0]);
  await waitFor(() => expect(shown()).toHaveAttribute("aria-label", title));
}

async function start() {
  const view = render(<App />);
  await openFromHome(new RegExp(`^${SPEC}`));
  for (const item of within(outline()).getAllByRole("treeitem", { expanded: false })) {
    fireEvent.keyDown(item, { key: "ArrowRight" });
  }
  return view;
}

beforeEach(() => localStorage.clear());
afterEach(cleanup);

describe("split view", () => {
  it("splits into panes that each have their own document, section and digest", async () => {
    await start();
    splitRight();
    expect(paneNames()).toEqual([SPEC, SPEC]);
    const [left, right] = panes();
    expect(right).toBe(focusedPane());

    // The outline acts on the focused pane only.
    fireEvent.click(within(outline()).getByRole("treeitem", { name: /^2\. Post-Merge/ }));
    expect(titleOf(right)).toMatch(/^2\. Post-Merge/);
    expect(titleOf(left)).toMatch(/^1\. Offline-First/);

    fireEvent.click(within(right).getByRole("button", { name: "Collapse review digest" }));
    await waitFor(() =>
      expect(within(right).queryByRole("complementary", { name: "Review digest" })).toBeNull()
    );
    expect(within(left).getByRole("complementary", { name: "Review digest" })).toBeInTheDocument();

    await openDocument(STUDY);
    expect(paneNames()).toEqual([SPEC, STUDY]);
    expect(titleOf(left)).toMatch(/^1\. Offline-First/);

    // Going back to the left pane brings its outline and place back.
    fireEvent.pointerDown(left);
    expect(focusedPane()).toBe(left);
    expect(within(outline()).getByRole("treeitem", { selected: true })).toHaveAccessibleName(
      /^1\. Offline-First/
    );
  });

  it("shows an edit in every pane on that document at once", async () => {
    await start();
    splitRight();
    const [left, right] = panes();
    const editor = bodyEditorFor(bodyOf(right))!;
    act(() => {
      editor.commands.setContent("<p>Typed on the right</p>", { emitUpdate: true });
    });
    await waitFor(() => expect(bodyOf(left)).toHaveTextContent("Typed on the right"));
    expect(bodyOf(right)).toHaveTextContent("Typed on the right");
  });

  it("never remounts an editor when panes open, move or close", async () => {
    await start();
    const text = bodyOf(panes()[0]);
    splitRight();
    splitDown();
    expect(panes()).toHaveLength(3);
    expect(bodyOf(panes()[0])).toBe(text);

    const first = panes()[0];
    fireEvent.click(within(first).getByRole("button", { name: "Pane options" }));
    fireEvent.click(await screen.findByRole("menuitem", { name: /^Move right/ }));
    await waitFor(() => expect(panes().indexOf(first)).toBe(1));
    expect(bodyOf(first)).toBe(text);
    expect(focusedPane()).toBe(first);
    expect(announced()).toBe("Panes swapped.");

    press("w", { shiftKey: true });
    await waitFor(() => expect(panes()).toHaveLength(2));
    expect(panes()).not.toContain(first);
  });

  it("stops at four panes and says why", async () => {
    await start();
    splitRight();
    splitDown();
    press("1");
    splitDown();
    expect(panes()).toHaveLength(4);
    expect(announced()).toMatch(/4 panes/);
    expect(explained()).toBeNull();
    splitRight();
    expect(panes()).toHaveLength(4);
    expect(announced()).toMatch(/Four panes are open/);
    expect(explained()).toMatch(/Four panes are open/);

    fireEvent.click(within(focusedPane()).getByRole("button", { name: "Pane options" }));
    const item = await screen.findByRole("menuitem", { name: /^Split right/ });
    expect(item).toHaveAttribute("aria-disabled", "true");
    expect(item).toHaveTextContent("Four panes is the most");
  });

  it("closes to a single pane and reopens the last one closed as it was", async () => {
    await start();
    splitRight();
    await openDocument(STUDY);
    fireEvent.click(within(focusedPane()).getByRole("button", { name: "Close pane" }));
    expect(paneNames()).toEqual([SPEC]);
    // One pane has nothing to close or to tell apart.
    expect(screen.queryByRole("button", { name: "Close pane" })).toBeNull();
    expect(focusedPane()).toBeNull();
    press("w", { shiftKey: true });
    expect(panes()).toHaveLength(1);

    press("t", { shiftKey: true });
    await waitFor(() => expect(paneNames()).toEqual([SPEC, STUDY]));
    expect(focusedPane()).toHaveAttribute("aria-label", STUDY);
  });

  it("does not reopen a pane where there is no room for it", async () => {
    await start();
    splitRight();
    press("w", { shiftKey: true });
    await waitFor(() => expect(panes()).toHaveLength(1));
    const area = document.querySelector<HTMLElement>(".pane-area")!;
    const size = (width: number) => {
      Object.defineProperty(area, "offsetWidth", { configurable: true, value: width });
      Object.defineProperty(area, "offsetHeight", { configurable: true, value: 600 });
    };
    size(500);
    press("t", { shiftKey: true });
    await waitFor(() => expect(explained()).toMatch(/no room/));
    expect(panes()).toHaveLength(1);

    size(900);
    press("t", { shiftKey: true });
    await waitFor(() => expect(panes()).toHaveLength(2));
    expect(announced()).toBe("Pane reopened.");
  });

  it("never docks the digest in a new pane too narrow for it", async () => {
    await start();
    const width = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(560);
    const docked: Node[] = [];
    const observer = new MutationObserver((records) => {
      for (const { addedNodes } of records) {
        for (const node of addedNodes) {
          if (node instanceof Element && node.querySelector(".review-drawer")) docked.push(node);
        }
      }
    });
    observer.observe(document.body, { childList: true, subtree: true });
    try {
      splitRight();
      expect(panes()).toHaveLength(2);
      await act(async () => {});
      expect(docked).toEqual([]);
      const digest = () => within(focusedPane()).queryByRole("complementary", { name: "Review digest" });
      expect(digest()).toBeNull();
      // The pane that made room for it lets go of its own.
      expect(document.querySelectorAll('[data-presence="open"] .review-drawer')).toHaveLength(0);

      // It is still there on request, over the editor.
      fireEvent.click(within(focusedPane()).getByRole("button", { name: "Expand review digest" }));
      expect(digest()).toBeInTheDocument();
    } finally {
      observer.disconnect();
      width.mockRestore();
    }
  });

  it("stops following someone in a pane that is closed with the others", async () => {
    await start();
    splitRight();
    const [left, right] = panes();
    act(() => setFollowing({ docId: "doc", peerId: "peer", paneId: right.dataset.paneId! }));
    fireEvent.click(within(left).getByRole("button", { name: "Pane options" }));
    fireEvent.click(await screen.findByRole("menuitem", { name: /^Close other panes/ }));
    await waitFor(() => expect(panes()).toHaveLength(1));
    expect(liveStore.get().following).toBeNull();
  });

  it("comes back with the same panes after a restart", async () => {
    const first = await start();
    splitDown();
    fireEvent.click(within(outline()).getByRole("treeitem", { name: /^2\. Post-Merge/ }));
    press("1");
    await openDocument(STUDY);
    first.unmount();

    // A launch starts at home, which offers the split back.
    render(<App />);
    const reopen = await screen.findByRole("button", { name: "Reopen last split view (2 panes)" });
    expect(paneNames()).toEqual(["Home"]);
    fireEvent.click(reopen);
    await waitFor(() => expect(paneNames()).toEqual([STUDY, SPEC]));
    expect(titleOf(panes()[1])).toMatch(/^2\. Post-Merge/);
    expect(focusedPane()).toBe(panes()[0]);
    expect(panes()[1].style.top).toBe("50%");
  });

  it("resizes panes from the keyboard, and every digest together", async () => {
    await start();
    splitRight();
    const divider = screen.getByRole("separator", { name: "Resize panes" });
    expect(divider).toHaveAttribute("aria-valuenow", "50");
    fireEvent.keyDown(divider, { key: "ArrowRight", shiftKey: true });
    expect(divider).toHaveAttribute("aria-valuenow", "58");
    expect(panes()[1].style.left).toBe("58%");
    fireEvent.keyDown(divider, { key: "Enter" });
    expect(divider).toHaveAttribute("aria-valuenow", "50");

    const digests = screen.getAllByRole("separator", { name: "Resize review digest" });
    expect(digests).toHaveLength(2);
    fireEvent.keyDown(digests[0], { key: "Home" });
    for (const digest of digests) expect(digest).toHaveAttribute("aria-valuenow", "280");
  });

  it("puts a divider back when a drag is cancelled", async () => {
    await start();
    splitRight();
    const area = screen.getByRole("main", { name: "Editor" });
    Object.defineProperty(area, "offsetWidth", { configurable: true, value: 1200 });
    area.getBoundingClientRect = () => new DOMRect(0, 0, 1200, 800);
    const divider = screen.getByRole("separator", { name: "Resize panes" });
    const frame = () => act(() => new Promise<void>((done) => requestAnimationFrame(() => done())));

    fireEvent.pointerDown(divider, { pointerId: 1, button: 0, clientX: 600 });
    fireEvent.pointerMove(divider, { pointerId: 1, clientX: 720 });
    await frame();
    expect(panes()[0].style.width).toBe("60%");
    fireEvent.keyDown(window, { key: "Escape" });
    expect(panes()[0].style.width).toBe("50%");

    fireEvent.pointerDown(divider, { pointerId: 1, button: 0, clientX: 600 });
    fireEvent.pointerMove(divider, { pointerId: 1, clientX: 5000 });
    await frame();
    fireEvent.pointerUp(divider, { pointerId: 1, clientX: 5000 });
    // As far as the other pane stays usable: 280 of 1200 pixels.
    expect(divider).toHaveAttribute("aria-valuenow", "77");
  });
});

describe("panes and the rest of the app", () => {
  it("goes back and forward within the focused pane only", async () => {
    await start();
    splitRight();
    const [left, right] = panes();
    fireEvent.click(within(outline()).getByRole("treeitem", { name: /^2\. Post-Merge/ }));
    fireEvent.click(within(outline()).getByRole("treeitem", { name: /^2\.1 Honest/ }));
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(titleOf(right)).toMatch(/^2\. Post-Merge/);
    expect(titleOf(left)).toMatch(/^1\. Offline-First/);

    fireEvent.pointerDown(left);
    fireEvent.pointerDown(right);
    fireEvent.click(screen.getByRole("button", { name: "Forward" }));
    expect(titleOf(right)).toMatch(/^2\.1 Honest/);
  });

  it("finds in the focused pane's document", async () => {
    await start();
    splitRight();
    await openDocument(STUDY);
    press("f");
    const field = await within(focusedPane()).findByRole("textbox", { name: /find/i });
    expect(within(panes()[0]).queryByRole("textbox", { name: /find/i })).toBeNull();
    // Only the other document says this.
    fireEvent.change(field, { target: { value: "CRDT durability" } });
    expect(titleOf(panes()[0])).toMatch(/^1\. Offline-First/);
    expect(focusedPane()).toHaveTextContent(/no results/i);
  });

  it("gives each pane the digest of its own document", async () => {
    await start();
    splitRight();
    await openDocument(STUDY);
    const [left, right] = panes();
    const digestIn = (pane: HTMLElement) =>
      within(pane).getByRole("complementary", { name: "Review digest" });
    expect(digestIn(left)).toHaveTextContent(/5 unreviewed changes/);
    expect(digestIn(right)).toHaveTextContent(/All changes reviewed/);

    // Opening a change shows its section in that pane.
    const change = within(digestIn(left)).getByRole("button", { name: /^2\.1 Honest/ });
    fireEvent.click(change);
    fireEvent.click(
      within(change.closest("li")!).getByRole("button", { name: "Go to section" })
    );
    expect(titleOf(left)).toMatch(/^2\.1 Honest/);
    expect(right).toHaveAttribute("aria-label", STUDY);
  });

  it("asks for the digest of the focused pane with its shortcut", async () => {
    await start();
    splitRight();
    const [left, right] = panes();
    press("d", { shiftKey: true });
    await waitFor(() =>
      expect(within(right).queryByRole("complementary", { name: "Review digest" })).toBeNull()
    );
    expect(within(left).getByRole("complementary", { name: "Review digest" })).toBeInTheDocument();
  });

  it("closes the panes of a deleted document and keeps the others", async () => {
    await start();
    const sidebar = screen.getByRole("complementary", { name: "Workspace" });
    await createFromHome("Scratch");
    await waitFor(() => expect(paneNames()).toEqual(["Scratch"]));

    splitRight();
    await openDocument(SPEC);
    expect(paneNames()).toEqual(["Scratch", SPEC]);
    const row = within(sidebar).getByRole("button", { name: /^Scratch/ });
    fireEvent.keyDown(row, { key: "Delete" });
    const dialog = await screen.findByRole("alertdialog");
    chargeAndPress(within(dialog).getByRole("button", { name: /^Delete/ }));
    await waitFor(() => expect(paneNames()).toEqual([SPEC]));
    // Nothing of it can be reopened.
    press("t", { shiftKey: true });
    expect(panes()).toHaveLength(1);
  });
});

describe("dragging into split view", () => {
  const frame = () => act(() => new Promise<void>((done) => requestAnimationFrame(() => done())));
  const layer = () => document.querySelector<HTMLElement>(".drop-layer");
  const indicator = () => document.querySelector<HTMLElement>(".drop-indicator");
  const chip = () => document.querySelector<HTMLElement>(".drag-ghost");
  const row = (name: string) =>
    [...document.querySelectorAll<HTMLElement>(".doc-tree-row, .doc-list-item")].find((el) =>
      el.textContent?.includes(name)
    )!;
  const at = (x: number, y: number) => ({
    pointerId: 1,
    pointerType: "mouse",
    button: 0,
    clientX: x,
    clientY: y,
  });

  /** The editor area is 1200 × 800, with the sidebar to its left (x below 0). */
  async function ready() {
    const view = await start();
    const area = screen.getByRole("main", { name: "Editor" });
    Object.defineProperty(area, "offsetWidth", { configurable: true, value: 1200 });
    Object.defineProperty(area, "offsetHeight", { configurable: true, value: 800 });
    area.getBoundingClientRect = () => new DOMRect(0, 0, 1200, 800);
    return view;
  }

  /** Picks something up in the sidebar and carries it to a point. */
  async function drag(source: HTMLElement, x: number, y: number) {
    fireEvent.pointerDown(source, at(-100, 300));
    fireEvent.pointerMove(window, at(-90, 300));
    fireEvent.pointerMove(window, at(x, y));
    await frame();
  }

  function expectNoTrace() {
    expect(layer()).toBeNull();
    expect(chip()).toBeNull();
    expect(document.querySelector("[data-drag-source]")).toBeNull();
    expect(document.documentElement).not.toHaveAttribute("data-pane-dragging");
  }

  it("shows a hint until the pointer reaches an editor, then the place it would open", async () => {
    await ready();
    const source = row("1.2 Direct LAN");
    await drag(source, -50, 300);
    expect(source).toHaveAttribute("data-drag-source");
    expect(chip()).toHaveTextContent("1.2 Direct LAN WebSocket Sync");
    expect(document.querySelectorAll(".drop-hint")).toHaveLength(1);
    expect(layer()).not.toHaveAttribute("data-target");

    fireEvent.pointerMove(window, at(1150, 400));
    await frame();
    expect(layer()).toHaveAttribute("data-target");
    const box = indicator()!;
    expect(box.style.left).toContain("50%");
    expect(chip()).toHaveTextContent(/Split$/);

    // The same element moves on to the next region.
    fireEvent.pointerMove(window, at(600, 780));
    await frame();
    expect(indicator()).toBe(box);
    expect(box.style.top).toContain("50%");
    expect(box.style.left).toContain("0%");

    fireEvent.pointerUp(window, at(600, 780));
    await waitFor(() => expect(panes()).toHaveLength(2));
    expectNoTrace();
    expect(titleOf(panes()[1])).toMatch(/^1\.2 Direct LAN/);
    expect(titleOf(panes()[0])).toMatch(/^1\. Offline-First/);
    expect(panes()[1].style.top).toBe("50%");
    expect(focusedPane()).toBe(panes()[1]);
  });

  it("puts the new pane on the side it was dropped, and opens documents too", async () => {
    await ready();
    await drag(row(STUDY), 20, 400);
    fireEvent.pointerUp(window, at(20, 400));
    await waitFor(() => expect(paneNames()).toEqual([STUDY, SPEC]));
  });

  it("opens in the pane itself when dropped in its middle, or when there is no room for more", async () => {
    await ready();
    await drag(row("2.1 Honest"), 600, 400);
    expect(chip()).toHaveTextContent(/Open here$/);
    fireEvent.pointerUp(window, at(600, 400));
    await waitFor(() => expect(titleOf(panes()[0])).toMatch(/^2\.1 Honest/));
    expect(panes()).toHaveLength(1);

    splitRight();
    splitDown();
    press("1");
    splitDown();
    expect(panes()).toHaveLength(4);
    await drag(row(STUDY), 1190, 700);
    expect(chip()).toHaveTextContent(/Open here$/);
    fireEvent.pointerUp(window, at(1190, 700));
    await waitFor(() => expect(paneNames()).toEqual([SPEC, SPEC, SPEC, STUDY]));
  });

  it("leaves everything as it was when cancelled or dropped outside", async () => {
    await ready();
    const source = row("1.2 Direct LAN");
    await drag(source, 1150, 400);
    fireEvent.keyDown(window, { key: "Escape" });
    expectNoTrace();
    fireEvent.pointerUp(window, at(1150, 400));
    fireEvent.click(source);
    expect(panes()).toHaveLength(1);
    // The click that ends the drag does not open the row either.
    expect(titleOf(panes()[0])).toMatch(/^1\. Offline-First/);
    await act(() => new Promise<void>((done) => setTimeout(done, 5)));

    await drag(source, 1150, 400);
    fireEvent.pointerMove(window, at(-60, 400));
    await frame();
    expect(layer()).not.toHaveAttribute("data-target");
    fireEvent.pointerUp(window, at(-60, 400));
    expectNoTrace();
    expect(panes()).toHaveLength(1);

    await drag(source, 1150, 400);
    fireEvent(window, new Event("blur"));
    expectNoTrace();
    expect(panes()).toHaveLength(1);
  });

  it("still treats a press without a drag as a click", async () => {
    await ready();
    const source = row("2.1 Honest");
    fireEvent.pointerDown(source, at(-100, 300));
    fireEvent.pointerMove(window, at(-98, 301));
    fireEvent.pointerUp(window, at(-98, 301));
    fireEvent.click(source);
    expect(layer()).toBeNull();
    expect(titleOf(panes()[0])).toMatch(/^2\.1 Honest/);
  });

  it("moves a pane by its grip, and swaps two", async () => {
    await ready();
    splitRight();
    await openDocument(STUDY);
    expect(paneNames()).toEqual([SPEC, STUDY]);
    const grip = (index: number) =>
      within(panes()[index]).getByRole("button", { name: "Pane options" });

    fireEvent.pointerDown(grip(1), at(610, 15));
    fireEvent.pointerMove(window, at(300, 400));
    await frame();
    expect(panes()[1]).toHaveAttribute("data-drag-source");
    expect(chip()).toHaveTextContent(/Swap$/);
    fireEvent.pointerUp(window, at(300, 400));
    expect(paneNames()).toEqual([STUDY, SPEC]);

    fireEvent.pointerDown(grip(0), at(10, 15));
    fireEvent.pointerMove(window, at(900, 780));
    await frame();
    fireEvent.pointerUp(window, at(900, 780));
    expect(paneNames()).toEqual([SPEC, STUDY]);
    expect(panes()[1].style.top).toBe("50%");
    expectNoTrace();
  });
});

describe("Open in Split View", () => {
  async function chooseFor(name: RegExp) {
    const item = within(outline()).getByRole("treeitem", { name });
    fireEvent.contextMenu(item.querySelector(".doc-tree-row")!);
    return screen.findByRole("menuitem", { name: /^Open in Split View/ });
  }

  it("opens a section or a document beside the focused pane", async () => {
    await start();
    fireEvent.click(await chooseFor(/^2\.1 Honest/));
    await waitFor(() => expect(panes()).toHaveLength(2));
    expect(titleOf(focusedPane())).toMatch(/^2\.1 Honest/);
    expect(announced()).toMatch(/2 panes/);

    fireEvent.contextMenu(
      document.querySelectorAll(".doc-list-item")[paneNames().includes(STUDY) ? 0 : 1]
    );
    fireEvent.click(await screen.findByRole("menuitem", { name: /^Open in Split View/ }));
    await waitFor(() => expect(paneNames()).toEqual([SPEC, SPEC, STUDY]));
  });

  it("goes to the pane that shows it already instead of opening it twice", async () => {
    await start();
    fireEvent.click(await chooseFor(/^2\.1 Honest/));
    await waitFor(() => expect(panes()).toHaveLength(2));
    press("1");
    expect(focusedPane()).toBe(panes()[0]);
    const item = await chooseFor(/^2\.1 Honest/);
    expect(item).toHaveTextContent("Already open");
    fireEvent.click(item);
    await waitFor(() => expect(focusedPane()).toBe(panes()[1]));
    expect(panes()).toHaveLength(2);
    expect(panes()[1]).toHaveAttribute("data-flash");
    expect(announced()).toMatch(/Already open/);
  });

  it("says why when four panes are open", async () => {
    await start();
    splitRight();
    splitDown();
    splitDown();
    expect(panes()).toHaveLength(4);
    const item = await chooseFor(/^2\.2 Snapshot/);
    expect(item).toHaveAttribute("aria-disabled", "true");
    expect(item).toHaveTextContent("Four panes is the most");
    fireEvent.click(item);
    expect(panes()).toHaveLength(4);
  });
});
