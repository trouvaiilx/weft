import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { App } from "../App";
import { bodyEditorFor } from "../bodyEditorRegistry";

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
  await screen.findByRole("tree", { name: "Document outline" });
  await openDocument(SPEC);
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
    splitRight();
    expect(panes()).toHaveLength(4);
    expect(announced()).toMatch(/Four panes are open/);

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

  it("comes back with the same panes after a restart", async () => {
    const first = await start();
    splitDown();
    fireEvent.click(within(outline()).getByRole("treeitem", { name: /^2\. Post-Merge/ }));
    press("1");
    await openDocument(STUDY);
    first.unmount();

    render(<App />);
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
