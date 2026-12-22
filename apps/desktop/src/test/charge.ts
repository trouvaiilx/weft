import { act, fireEvent } from "@testing-library/react";
import { vi } from "vitest";
import { CHARGE_MS } from "../components/ChargeButton";

/** Rests the pointer on a delete button until it is full, without the wait. */
export function chargeButton(button: HTMLElement) {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  fireEvent.pointerEnter(button);
  act(() => void vi.advanceTimersByTime(CHARGE_MS));
  vi.useRealTimers();
}

/** The whole gesture: rest on it, then press it. */
export function chargeAndPress(button: HTMLElement) {
  chargeButton(button);
  fireEvent.click(button);
}
