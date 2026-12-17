import "@testing-library/jest-dom/vitest";
import { act, cleanup, render, screen } from "@testing-library/react";
import { useEffect } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Presence, usePresence, whenExitAnimationsEnd } from "../components/Presence";

type AnimatedElement = Element & { getAnimations?: Element["getAnimations"] };

/**
 * jsdom runs no animations, so the exit path is driven by a stand-in: any
 * element inside a closing Presence reports one exit animation whose end the
 * test controls.
 */
function stubExitAnimation(name = "weft-modal-out") {
  let finish!: () => void;
  const finished = new Promise<void>((resolve) => {
    finish = resolve;
  });
  const animation = { animationName: name, finished } as unknown as Animation;
  (Element.prototype as AnimatedElement).getAnimations = function (this: Element) {
    return this.matches('[data-presence="closing"], [data-closing="true"]') ? [animation] : [];
  };
  return {
    async finish() {
      await act(async () => {
        finish();
        await new Promise((resolve) => setTimeout(resolve, 0));
      });
    },
  };
}

const mounts = vi.fn();

function Dialog({ title }: { title: string }) {
  const present = usePresence();
  useEffect(() => {
    mounts(title);
  }, [title]);
  return (
    <div role="dialog" aria-label={title} data-present={String(present)}>
      {title}
    </div>
  );
}

function Harness({ title }: { title: string | null }) {
  return <Presence value={title}>{(open) => <Dialog title={open} />}</Presence>;
}

describe("Presence", () => {
  afterEach(() => {
    cleanup();
    mounts.mockClear();
    Reflect.deleteProperty(Element.prototype, "getAnimations");
    vi.useRealTimers();
  });

  it("keeps a closing surface mounted, inert and showing its last content until its exit animation ends", async () => {
    const exit = stubExitAnimation();
    const { rerender, container } = render(<Harness title="Field Notes" />);
    const wrapper = container.querySelector(".presence");
    expect(wrapper).toHaveAttribute("data-presence", "open");
    expect(screen.getByRole("dialog")).toHaveAttribute("data-present", "true");

    rerender(<Harness title={null} />);
    const closing = screen.getByRole("dialog", { name: "Field Notes" });
    expect(closing).toHaveAttribute("data-present", "false");
    expect(container.querySelector(".presence")).toHaveAttribute("data-presence", "closing");
    expect(container.querySelector(".presence")).toHaveAttribute("inert");

    await exit.finish();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(container.querySelector(".presence")).toBeNull();
  });

  it("unmounts at once when nothing animates (reduced motion, or no animation support)", () => {
    const { rerender } = render(<Harness title="Field Notes" />);
    rerender(<Harness title={null} />);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("waits only for exit keyframes, not for spinners or entrances still running", () => {
    stubExitAnimation("weft-spin");
    const { rerender } = render(<Harness title="Field Notes" />);
    rerender(<Harness title={null} />);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("mounts a fresh surface when reopened during an exit", async () => {
    stubExitAnimation();
    const { rerender, container } = render(<Harness title="Field Notes" />);
    expect(mounts).toHaveBeenCalledTimes(1);
    rerender(<Harness title={null} />);
    expect(screen.getByRole("dialog", { name: "Field Notes" })).toBeInTheDocument();

    rerender(<Harness title="Lab Protocol" />);
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
    expect(screen.getByRole("dialog", { name: "Lab Protocol" })).toHaveAttribute(
      "data-present",
      "true"
    );
    expect(container.querySelector(".presence")).toHaveAttribute("data-presence", "open");
    expect(mounts).toHaveBeenLastCalledWith("Lab Protocol");
  });

  it("gives up waiting after 400ms if an exit animation never finishes", () => {
    vi.useFakeTimers();
    (Element.prototype as AnimatedElement).getAnimations = () =>
      [{ animationName: "weft-pop-out", finished: new Promise(() => {}) }] as unknown as Animation[];
    const done = vi.fn();
    whenExitAnimationsEnd(document.createElement("div"), done);
    vi.advanceTimersByTime(399);
    expect(done).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(done).toHaveBeenCalledTimes(1);
  });
});
