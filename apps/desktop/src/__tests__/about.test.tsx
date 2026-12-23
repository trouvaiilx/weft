import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import packageJson from "../../package.json";
import tauriConfig from "../../src-tauri/tauri.conf.json";
import { resetPreviewMock } from "../api/previewMock";
import { weftClient } from "../api/weftClient";
import { App } from "../App";

/** Settings → About: what Weft is, which version is running, and the licenses. */

async function openAbout() {
  render(<App />);
  await screen.findByRole("heading", { level: 1 });
  fireEvent.keyDown(window, { key: ",", ctrlKey: true });
  const dialog = await screen.findByRole("dialog", { name: "Settings" });
  fireEvent.click(within(dialog).getByRole("button", { name: "About" }));
  return dialog;
}
const row = (dialog: HTMLElement, id: string) =>
  dialog.querySelector<HTMLElement>(`[data-setting="${id}"]`);

beforeEach(() => {
  localStorage.clear();
  resetPreviewMock();
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("About", () => {
  it("says what Weft is and shows the running app's version", async () => {
    vi.spyOn(weftClient, "getAppVersion").mockResolvedValue("1.2.3");
    const dialog = await openAbout();
    expect(row(dialog, "about")).toHaveTextContent(/local-first/);
    expect(row(dialog, "about")).toHaveTextContent(/work offline/);
    expect(await within(dialog).findByText("1.2.3")).toBeInTheDocument();
    expect(row(dialog, "version")).toHaveTextContent("Desktop version1.2.3");

    fireEvent.change(within(dialog).getByRole("searchbox", { name: /search settings/i }), {
      target: { value: "version" },
    });
    expect(row(dialog, "version")).toHaveTextContent("1.2.3");
  });

  it("shows Weft's license, and the text of each font's", async () => {
    const dialog = await openAbout();
    expect(row(dialog, "license")).toHaveTextContent("PolyForm Noncommercial 1.0.0");
    expect(packageJson.license).toBe("PolyForm-Noncommercial-1.0.0");

    const fetchText = vi
      .spyOn(globalThis, "fetch")
      .mockResolvedValue(new Response("Copyright 2016 The Inter Project Authors"));
    const button = within(dialog).getByRole("button", { name: /open font license 1\.1 for inter$/i });
    expect(button).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(button);
    const text = await within(dialog).findByRole("region", { name: "License of Inter" });
    expect(text).toHaveTextContent("Copyright 2016 The Inter Project Authors");
    expect(fetchText).toHaveBeenCalledWith("/fonts/inter/OFL.txt");
    expect(button).toHaveAttribute("aria-expanded", "true");

    fireEvent.click(button);
    expect(within(dialog).queryByRole("region", { name: "License of Inter" })).toBeNull();
    fireEvent.click(button);
    expect(await within(dialog).findByRole("region", { name: "License of Inter" })).toBeVisible();
    expect(fetchText).toHaveBeenCalledTimes(1);
  });

  it("does not make up a version in a browser", async () => {
    const dialog = await openAbout();
    expect(await within(dialog).findByText("Browser preview")).toBeInTheDocument();
  });

  it("leaves the version to the workspace Cargo.toml", () => {
    expect(packageJson).not.toHaveProperty("version");
    expect(tauriConfig).not.toHaveProperty("version");
  });
});
