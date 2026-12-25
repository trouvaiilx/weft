import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { weftClient } from "../api/weftClient";
import { CrashScreen } from "../components/CrashScreen";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

it("shows what is inside while nothing is wrong", () => {
  render(<CrashScreen>Plan</CrashScreen>);
  expect(screen.getByText("Plan")).toBeInTheDocument();
});

it("leaves a window that can be read, reloaded and closed when drawing fails", () => {
  vi.spyOn(console, "error").mockImplementation(() => {});
  const close = vi.spyOn(weftClient, "closeWindow").mockResolvedValue();
  function Broken(): never {
    throw new Error("no such section");
  }
  render(
    <CrashScreen>
      <Broken />
    </CrashScreen>
  );

  expect(screen.getByRole("alert")).toHaveTextContent("Your documents are still on this computer.");
  expect(screen.getByRole("alert")).toHaveTextContent("no such section");
  expect(screen.getByRole("button", { name: "Reload" })).toHaveFocus();
  fireEvent.click(screen.getByRole("button", { name: "Close window" }));
  expect(close).toHaveBeenCalled();
});
