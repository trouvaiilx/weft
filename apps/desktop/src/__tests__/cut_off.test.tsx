import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useRef, useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useCutOff } from "../components/useCutOff";
import { finishAnimations } from "../panes/PaneArea";

/** A field 100px wide whose text takes 10px a letter. */
function Field({ initial }: { initial: string }) {
  const ref = useRef<HTMLInputElement>(null);
  const [text, setText] = useState(initial);
  useCutOff(ref, text);
  return (
    <input
      aria-label="Title"
      ref={(el) => {
        ref.current = el;
        if (!el) return;
        Object.defineProperty(el, "clientWidth", { configurable: true, get: () => 100 });
        Object.defineProperty(el, "scrollWidth", {
          configurable: true,
          get: () => Math.max(100, el.value.length * 10),
        });
      }}
      value={text}
      onChange={(event) => setText(event.target.value)}
    />
  );
}

afterEach(cleanup);

describe("a title field that is too narrow", () => {
  it("is marked while its text is cut off, and shows the start again when left", () => {
    render(<Field initial="Short" />);
    const field = screen.getByLabelText<HTMLInputElement>("Title");
    expect(field).not.toHaveAttribute("data-cut");
    fireEvent.change(field, { target: { value: "A title that is too long" } });
    expect(field).toHaveAttribute("data-cut");

    field.scrollLeft = 80;
    fireEvent.blur(field);
    expect(field.scrollLeft).toBe(0);
    fireEvent.change(field, { target: { value: "Short" } });
    expect(field).not.toHaveAttribute("data-cut");
  });
});

describe("a pane that settles into its place", () => {
  it("ends movements at once but leaves the fade of cut-off text alone", () => {
    const timeline = {};
    vi.stubGlobal("document", Object.assign(Object.create(document), { timeline }));
    const animation = (on: object, endTime: number) => ({
      timeline: on,
      effect: { getComputedTiming: () => ({ endTime }) },
      finish: vi.fn(),
    });
    const slide = animation(timeline, 200);
    const spinner = animation(timeline, Infinity);
    const fade = animation({}, 100);
    finishAnimations({ getAnimations: () => [slide, spinner, fade] } as unknown as HTMLElement);
    vi.unstubAllGlobals();
    expect(slide.finish).toHaveBeenCalledOnce();
    expect(spinner.finish).not.toHaveBeenCalled();
    expect(fade.finish).not.toHaveBeenCalled();
  });
});
