import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { CHARGE_MS, ChargeButton } from "../components/ChargeButton";
import { LiveAnnouncer } from "../components/LiveAnnouncer";

const onPress = vi.fn();
const button = () => screen.getByRole("button", { name: "Delete" });
const wait = (ms: number) => act(() => void vi.advanceTimersByTime(ms));

function show(disabled = false) {
  return (
    <>
      <ChargeButton readyText="You can delete it now." disabled={disabled} onPress={onPress}>
        Delete
      </ChargeButton>
      <p>Elsewhere</p>
      <LiveAnnouncer />
    </>
  );
}

beforeEach(() => {
  vi.useFakeTimers();
  onPress.mockClear();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("a button that deletes", () => {
  it("fills while the pointer rests on it and only then takes a press", () => {
    render(show());
    expect(button()).toHaveAccessibleDescription("Stay on this button for a second to unlock it.");
    fireEvent.pointerEnter(button());
    expect(button()).toHaveAttribute("data-charge", "charging");
    wait(CHARGE_MS - 1);
    fireEvent.click(button());
    expect(onPress).not.toHaveBeenCalled();
    expect(button()).toHaveAttribute("aria-disabled", "true");

    wait(1);
    expect(button()).toHaveAttribute("aria-disabled", "false");
    expect(screen.getByText("You can delete it now.")).toBeInTheDocument();
    // Being full deletes nothing by itself.
    wait(CHARGE_MS * 5);
    expect(onPress).not.toHaveBeenCalled();
    fireEvent.click(button());
    expect(onPress).toHaveBeenCalledOnce();
  });

  it("empties when the pointer leaves, full or not, and starts over", () => {
    render(show());
    fireEvent.pointerEnter(button());
    wait(CHARGE_MS - 100);
    fireEvent.pointerLeave(button());
    expect(button()).toHaveAttribute("data-charge", "idle");
    fireEvent.pointerEnter(button());
    wait(200);
    expect(button()).toHaveAttribute("data-charge", "charging");
    wait(CHARGE_MS);
    expect(button()).toHaveAttribute("data-charge", "ready");
    fireEvent.pointerLeave(button());
    fireEvent.click(button());
    expect(onPress).not.toHaveBeenCalled();
  });

  it("fills with the keyboard focus on it, and ignores a key that was held down", () => {
    render(show());
    act(() => button().focus());
    expect(button()).toHaveAttribute("data-charge", "charging");
    wait(CHARGE_MS);
    expect(button()).toHaveAttribute("data-charge", "ready");
    expect(fireEvent.keyDown(button(), { key: "Enter", repeat: true })).toBe(false);
    expect(fireEvent.keyDown(button(), { key: "Enter" })).toBe(true);
    act(() => button().blur());
    expect(button()).toHaveAttribute("data-charge", "idle");
  });

  it("fills after a tap, stays so when the finger lifts, and empties with a tap elsewhere", () => {
    render(show());
    fireEvent.pointerEnter(button(), { pointerType: "touch" });
    fireEvent.pointerLeave(button(), { pointerType: "touch" });
    wait(CHARGE_MS);
    expect(button()).toHaveAttribute("data-charge", "ready");
    fireEvent.pointerDown(screen.getByText("Elsewhere"));
    expect(button()).toHaveAttribute("data-charge", "idle");
  });

  it("is empty again after a press that failed", () => {
    const { rerender } = render(show());
    fireEvent.pointerEnter(button());
    wait(CHARGE_MS);
    rerender(show(true));
    rerender(show());
    expect(button()).toHaveAttribute("data-charge", "idle");
    wait(CHARGE_MS);
    fireEvent.click(button());
    expect(onPress).not.toHaveBeenCalled();
    fireEvent.pointerMove(button());
    expect(button()).toHaveAttribute("data-charge", "charging");
  });
});
