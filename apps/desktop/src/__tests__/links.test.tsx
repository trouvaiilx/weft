import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const openUrlMock = vi.fn<(url: string) => Promise<void>>();
vi.mock("@tauri-apps/plugin-opener", () => ({
  openUrl: (url: string) => openUrlMock(url),
}));

import { BodyEditor } from "../components/BodyEditor";
import { isAllowedLink, linkProblem, MAX_LINK_CHARS, openLink } from "../links";
import { plainOffsetToPos } from "../plainBody";
import { plainBlocks } from "../richText";
import { bodyEditorOf } from "../test/bodyEditor";
import type { BodyBlock } from "../types/ipc";

/** TEST-059: links in section text (Stage 6e, FR-035, UC-041, AC-050). */

const LINKED: BodyBlock[] = [
  {
    type: "paragraph",
    parents: [],
    spans: [
      { text: "see ", marks: {} },
      { text: "the docs", marks: { link: "https://example.org/docs" } },
    ],
  },
];

function renderLinks(value: BodyBlock[]) {
  const onChange = vi.fn<(blocks: BodyBlock[]) => void>();
  render(<BodyEditor value={value} onChange={onChange} placeholder="Write this section" find={null} />);
  const element = screen.getByRole("textbox", { name: "Node content" });
  const editor = bodyEditorOf(element);
  const last = () => onChange.mock.calls[onChange.mock.calls.length - 1]?.[0];
  const select = (start: number, end = start) =>
    act(() => {
      editor.commands.setTextSelection({
        from: plainOffsetToPos(editor.state.doc, start),
        to: plainOffsetToPos(editor.state.doc, end),
      });
      editor.view.focus();
    });
  return { element, editor, last, select };
}

let windowOpen: ReturnType<typeof vi.spyOn>;
beforeEach(() => {
  openUrlMock.mockReset().mockResolvedValue(undefined);
  windowOpen = vi.spyOn(window, "open").mockReturnValue(null);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
});

describe("link targets", () => {
  it("allows only web and email addresses of bounded length with no spaces", () => {
    for (const ok of ["https://example.org", "http://a.b/c?d=e#f", "mailto:team@example.org", "HTTPS://X.Y"]) {
      expect(isAllowedLink(ok), ok).toBe(true);
    }
    for (const bad of [
      "javascript:alert(1)",
      "file:///C:/Windows",
      "data:text/html,hi",
      "ftp://example.org",
      "example.org",
      "https://",
      "https://exa mple.org",
      "https://example.org/\u0000",
      "https://example.org/\n",
      `https://${"a".repeat(MAX_LINK_CHARS)}`,
    ]) {
      expect(isAllowedLink(bad), bad).toBe(false);
    }
    expect(linkProblem("")).toBe("Enter a web or email address.");
    expect(linkProblem("javascript:alert(1)")).toMatch(/https:\/\//);
    expect(linkProblem("  https://example.org  ")).toBeNull();
  });

  it("opens in the system browser in the app and in a detached tab in the preview, never a refused target", async () => {
    await expect(openLink("https://example.org")).resolves.toBe(true);
    expect(windowOpen).toHaveBeenCalledWith("https://example.org", "_blank", "noopener,noreferrer");
    expect(openUrlMock).not.toHaveBeenCalled();

    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    await expect(openLink("mailto:team@example.org")).resolves.toBe(true);
    expect(openUrlMock).toHaveBeenCalledWith("mailto:team@example.org");

    await expect(openLink("javascript:alert(1)")).resolves.toBe(false);
    expect(openUrlMock).toHaveBeenCalledTimes(1);
    expect(windowOpen).toHaveBeenCalledTimes(1);
  });
});

describe("links in the editor", () => {
  it("opens a link only on Ctrl+click; a plain click places the caret", () => {
    const { element } = renderLinks(LINKED);
    const anchor = element.querySelector("a")!;
    expect(anchor).toHaveAttribute("href", "https://example.org/docs");
    expect(anchor).not.toHaveAttribute("target");

    const plain = fireEvent.click(anchor);
    expect(plain).toBe(false); // default prevented: the app window never navigates
    expect(windowOpen).not.toHaveBeenCalled();

    fireEvent.click(anchor, { ctrlKey: true });
    expect(windowOpen).toHaveBeenCalledWith("https://example.org/docs", "_blank", "noopener,noreferrer");
  });

  it("adds a link to the selection with Ctrl+K, refusing addresses it cannot open", () => {
    const { element, last, select } = renderLinks(plainBlocks("read this"));
    select(5, 9);
    fireEvent.keyDown(element, { key: "k", ctrlKey: true });
    const dialog = screen.getByRole("dialog", { name: "Edit link" });
    const input = within(dialog).getByLabelText("Link address");
    expect(input).toHaveFocus();

    fireEvent.change(input, { target: { value: "javascript:alert(1)" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Apply" }));
    expect(within(dialog).getByRole("alert")).toHaveTextContent("https://");
    expect(input).toHaveAttribute("aria-invalid", "true");
    expect(last()).toBeUndefined();

    fireEvent.change(input, { target: { value: " https://example.org " } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Apply" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(last()?.[0].spans).toEqual([
      { text: "read ", marks: {} },
      { text: "this", marks: { link: "https://example.org" } },
    ]);
  });

  it("keeps the selection's other formats when it adds a link", () => {
    const italic: BodyBlock[] = [
      {
        type: "paragraph",
        parents: [],
        spans: [
          { text: "read ", marks: {} },
          { text: "this", marks: { italic: true, bold: true } },
        ],
      },
    ];
    const { element, last, select } = renderLinks(italic);
    select(5, 9);
    fireEvent.keyDown(element, { key: "k", ctrlKey: true });
    const dialog = screen.getByRole("dialog", { name: "Edit link" });
    fireEvent.change(within(dialog).getByLabelText("Link address"), {
      target: { value: "https://example.org" },
    });
    fireEvent.submit(dialog);
    expect(last()?.[0].spans[1]).toEqual({
      text: "this",
      marks: { bold: true, italic: true, link: "https://example.org" },
    });
  });

  it("inserts the address as linked text when nothing is selected", () => {
    const { last, select } = renderLinks(plainBlocks("go "));
    select(3);
    fireEvent.mouseDown(screen.getByRole("button", { name: "Link" }));
    const dialog = screen.getByRole("dialog", { name: "Edit link" });
    fireEvent.change(within(dialog).getByLabelText("Link address"), {
      target: { value: "mailto:team@example.org" },
    });
    fireEvent.submit(dialog);
    expect(last()?.[0].spans[1]).toEqual({
      text: "mailto:team@example.org",
      marks: { link: "mailto:team@example.org" },
    });
  });

  it("edits, opens and removes the link under the caret; Escape closes and returns to the text", () => {
    const { element, editor, last, select } = renderLinks(LINKED);
    select(6);
    fireEvent.mouseDown(screen.getByRole("button", { name: "Link" }));
    let dialog = screen.getByRole("dialog", { name: "Edit link" });
    expect(within(dialog).getByLabelText("Link address")).toHaveValue("https://example.org/docs");

    fireEvent.click(within(dialog).getByRole("button", { name: "Open" }));
    expect(windowOpen).toHaveBeenCalledWith("https://example.org/docs", "_blank", "noopener,noreferrer");

    fireEvent.keyDown(within(dialog).getByLabelText("Link address"), { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(last()).toBeUndefined();
    expect(editor.isFocused || document.activeElement === element).toBe(true);

    select(6);
    fireEvent.keyDown(element, { key: "k", ctrlKey: true });
    dialog = screen.getByRole("dialog", { name: "Edit link" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Remove link" }));
    expect(last()?.[0].spans).toEqual([{ text: "see the docs", marks: {} }]);
  });

  it("drops links it cannot open from pasted or inserted HTML", () => {
    const { editor, last } = renderLinks(plainBlocks(""));
    act(() => {
      editor.commands.insertContent(
        '<p><a href="javascript:alert(1)">bad</a> <a href="https://example.org">good</a></p>'
      );
    });
    expect(last()?.[0].spans).toEqual([
      { text: "bad ", marks: {} },
      { text: "good", marks: { link: "https://example.org" } },
    ]);
  });
});
