import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { TruncationTooltip, isTextTruncated } from "../components/TruncationTooltip";

const LONG_TITLE = "Frontend polish and UX improvements";

interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

function stubOverflow(el: HTMLElement, truncated: boolean) {
  Object.defineProperty(el, "clientWidth", { configurable: true, get: () => 160 });
  Object.defineProperty(el, "scrollWidth", {
    configurable: true,
    get: () => (truncated ? 260 : 160),
  });
}

function stubRect(el: HTMLElement, box: Box) {
  el.getBoundingClientRect = () =>
    ({
      ...box,
      x: box.left,
      y: box.top,
      right: box.left + box.width,
      bottom: box.top + box.height,
      toJSON: () => box,
    }) as DOMRect;
}

function Rows() {
  return (
    <ul>
      <li data-truncate-anchor="" data-testid="row-1">
        <button type="button" data-truncate-host="" data-testid="host-1">
          <span data-truncate="" data-testid="text-1">
            {LONG_TITLE}
          </span>
        </button>
        <button type="button" aria-label="More">
          ⋯
        </button>
      </li>
      <li data-truncate-anchor="" data-testid="row-2">
        <button type="button" data-truncate-host="" data-testid="host-2">
          <span data-truncate="" data-testid="text-2">
            Review digest and sync notes
          </span>
        </button>
      </li>
      <li>
        <span data-truncate="" data-truncate-placement="bottom" data-testid="inline">
          Architecture Spec / Transport Protocol
        </span>
      </li>
      <li data-testid="plain">Nothing to see</li>
    </ul>
  );
}

function setup() {
  const view = render(
    <>
      <Rows />
      <TruncationTooltip />
    </>
  );
  const tip = document.querySelector<HTMLElement>(".truncation-tooltip");
  if (!tip) throw new Error("tooltip missing");
  Object.defineProperty(tip, "offsetWidth", { configurable: true, get: () => 220 });
  Object.defineProperty(tip, "offsetHeight", { configurable: true, get: () => 28 });
  stubRect(view.getByTestId("row-1"), { left: 8, top: 100, width: 240, height: 32 });
  stubRect(view.getByTestId("row-2"), { left: 8, top: 132, width: 240, height: 32 });
  stubRect(view.getByTestId("inline"), { left: 300, top: 0, width: 200, height: 40 });
  for (const id of ["text-1", "text-2", "inline"]) stubOverflow(view.getByTestId(id), true);
  return { ...view, tip };
}

function advance(ms: number) {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

describe("TruncationTooltip", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    cleanup();
    vi.useRealTimers();
  });

  it("measures truncation from scrollWidth against clientWidth", () => {
    const el = document.createElement("span");
    stubOverflow(el, true);
    expect(isTextTruncated(el)).toBe(true);
    stubOverflow(el, false);
    expect(isTextTruncated(el)).toBe(false);
  });

  it("shows the full title beside a truncated row after a short delay, centred on it", () => {
    const { getByTestId, tip } = setup();
    expect(tip).toHaveAttribute("aria-hidden", "true");
    expect(tip).toHaveAttribute("data-state", "closed");

    fireEvent.pointerOver(getByTestId("text-1"));
    advance(399);
    expect(tip).toHaveAttribute("data-state", "closed");
    advance(1);
    expect(tip).toHaveAttribute("data-state", "open");
    expect(tip).toHaveTextContent(LONG_TITLE);
    expect(tip).toHaveAttribute("data-side", "right");
    // Right of the row with an 8px gap; vertically centred: 100 + 32/2 - 28/2.
    expect(tip.style.left).toBe("256px");
    expect(tip.style.top).toBe("102px");

    // Hovering the row's ⋯ button keeps the same row's pill.
    fireEvent.pointerOver(getByTestId("row-1").querySelector("[aria-label='More']")!);
    advance(200);
    expect(tip).toHaveAttribute("data-state", "open");

    // The pill itself can be hovered without closing it.
    fireEvent.pointerOver(getByTestId("plain"));
    fireEvent.pointerOver(tip);
    advance(200);
    expect(tip).toHaveAttribute("data-state", "open");

    // Leaving for something that is not a row closes it after a short grace.
    fireEvent.pointerOver(getByTestId("plain"));
    advance(80);
    expect(tip).toHaveAttribute("data-state", "closed");
  });

  it("stays hidden when the text fits", () => {
    const { getByTestId, tip } = setup();
    stubOverflow(getByTestId("text-1"), false);
    fireEvent.pointerOver(getByTestId("text-1"));
    advance(1000);
    expect(tip).toHaveAttribute("data-state", "closed");
  });

  it("moves straight to the next row once one is open", () => {
    const { getByTestId, tip } = setup();
    fireEvent.pointerOver(getByTestId("text-1"));
    advance(400);
    expect(tip).toHaveTextContent(LONG_TITLE);

    fireEvent.pointerOver(getByTestId("text-2"));
    expect(tip).toHaveAttribute("data-state", "open");
    expect(tip).toHaveTextContent("Review digest and sync notes");
    expect(tip.style.top).toBe("134px");
  });

  it("opens on keyboard focus and Escape dismisses it until focus moves on", () => {
    const { getByTestId, tip } = setup();
    act(() => getByTestId("host-1").focus());
    advance(400);
    expect(tip).toHaveAttribute("data-state", "open");
    expect(tip).toHaveTextContent(LONG_TITLE);

    fireEvent.keyDown(window, { key: "Escape" });
    expect(tip).toHaveAttribute("data-state", "closed");
    // Moving over the same row again does not bring it back.
    fireEvent.pointerOver(getByTestId("text-1"));
    advance(1000);
    expect(tip).toHaveAttribute("data-state", "closed");

    act(() => getByTestId("host-2").focus());
    advance(400);
    expect(tip).toHaveAttribute("data-state", "open");
    expect(tip).toHaveTextContent("Review digest and sync notes");
  });

  it("sits below inline text and flips left at the window's right edge", () => {
    const { getByTestId, tip } = setup();
    fireEvent.pointerOver(getByTestId("inline"));
    advance(400);
    expect(tip).toHaveAttribute("data-side", "bottom");
    expect(tip.style.left).toBe("300px");
    expect(tip.style.top).toBe("44px");

    fireEvent.pointerDown(window);
    expect(tip).toHaveAttribute("data-state", "closed");

    stubRect(getByTestId("row-1"), {
      left: window.innerWidth - 240,
      top: 100,
      width: 236,
      height: 32,
    });
    advance(1000);
    fireEvent.pointerOver(getByTestId("text-1"));
    advance(400);
    expect(tip).toHaveAttribute("data-side", "left");
    expect(tip.style.left).toBe(`${window.innerWidth - 240 - 8 - 220}px`);
  });
});
