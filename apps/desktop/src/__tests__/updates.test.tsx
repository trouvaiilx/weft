import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPreviewMock } from "../api/previewMock";
import { weftClient } from "../api/weftClient";
import { App } from "../App";
import * as links from "../links";
import type { UpdateProgress, UpdateWay } from "../types/ipc";
import { UPDATE_CHECK_STORAGE_KEY } from "../updates";

/** Finding and installing a newer Weft (`FR-057`). */

const DAY = 24 * 60 * 60 * 1000;

function withUpdates(way: UpdateWay, version: string | null) {
  vi.spyOn(weftClient, "getUpdateWay").mockResolvedValue(way);
  return vi.spyOn(weftClient, "checkForUpdate").mockResolvedValue(version ? { version } : null);
}
async function start() {
  render(<App />);
  await screen.findByRole("heading", { level: 1 });
  // The way is known one turn later, and the check starts then.
  await act(async () => {});
}
async function openAbout() {
  fireEvent.keyDown(window, { key: ",", ctrlKey: true });
  const settings = await screen.findByRole("dialog", { name: "Settings" });
  fireEvent.click(within(settings).getByRole("button", { name: "About" }));
  return within(settings);
}
const lastCheck = (ago: number, found = false) =>
  localStorage.setItem(UPDATE_CHECK_STORAGE_KEY, JSON.stringify({ at: Date.now() - ago, found }));

beforeEach(() => {
  localStorage.clear();
  resetPreviewMock();
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("Looking for updates", () => {
  it("asks once a day and shows what it found in the sidebar", async () => {
    const check = withUpdates("install", "9.1.0");
    await start();
    expect(await screen.findByRole("button", { name: "Update to 9.1.0" })).toBeInTheDocument();
    expect(check).toHaveBeenCalledTimes(1);
  });

  it("waits until a day has passed, unless there was an update", async () => {
    lastCheck(DAY / 2);
    const check = withUpdates("install", null);
    await start();
    expect(check).not.toHaveBeenCalled();
    cleanup();

    lastCheck(DAY / 2, true);
    await start();
    expect(check).toHaveBeenCalledTimes(1);
    cleanup();

    lastCheck(DAY + 1);
    await start();
    expect(check).toHaveBeenCalledTimes(2);
  });

  it("does not ask when that is switched off, or when Weft was not installed", async () => {
    localStorage.setItem("weft.displayPreferences", JSON.stringify({ dailyUpdateCheck: false }));
    const check = withUpdates("install", "9.1.0");
    await start();
    expect(check).not.toHaveBeenCalled();
    cleanup();

    localStorage.clear();
    withUpdates("none", "9.1.0");
    await start();
    const about = await openAbout();
    expect(check).not.toHaveBeenCalled();
    expect(about.queryByRole("button", { name: "Look for updates" })).toBeNull();
    expect(about.queryByRole("switch", { name: "Look for updates daily" })).toBeNull();
  });

  it("says nothing when the daily check fails, but answers one that was asked for", async () => {
    const check = withUpdates("install", null);
    check.mockRejectedValue({ code: "UpdateError", message: "No connection.", recoverable: true });
    await start();
    expect(screen.queryByText("No connection.")).toBeNull();

    const about = await openAbout();
    fireEvent.click(about.getByRole("button", { name: "Look for updates" }));
    expect(await about.findByText("No connection.")).toBeInTheDocument();
    check.mockResolvedValue(null);
    fireEvent.click(about.getByRole("button", { name: "Look for updates" }));
    expect(await about.findByText("This is the newest version.")).toBeInTheDocument();
    expect(about.queryByText("No connection.")).toBeNull();
  });
});

describe("Updating", () => {
  async function openUpdate() {
    await start();
    const button = await screen.findByRole("button", { name: "Update to 9.1.0" });
    button.focus();
    fireEvent.click(button);
    return within(await screen.findByRole("dialog", { name: /9\.1\.0/ }));
  }

  it("downloads only when told to, and can be cancelled on the way", async () => {
    withUpdates("install", "9.1.0");
    let report: (progress: UpdateProgress) => void = () => {};
    let finish: (installed: boolean) => void = () => {};
    vi.spyOn(weftClient, "onUpdateProgress").mockImplementation(async (callback) => {
      report = callback;
      return () => {};
    });
    const install = vi
      .spyOn(weftClient, "installUpdate")
      .mockImplementation(() => new Promise((done) => (finish = done)));
    const cancel = vi.spyOn(weftClient, "cancelUpdate").mockImplementation(async () => finish(false));

    const dialog = await openUpdate();
    expect(install).not.toHaveBeenCalled();
    fireEvent.click(dialog.getByRole("button", { name: "Update" }));
    expect(await dialog.findByText("Downloading…")).toBeInTheDocument();
    await waitFor(() => expect(install).toHaveBeenCalledTimes(1));
    act(() => report({ received: 25, total: 100 }));
    expect(dialog.getByRole("progressbar")).toHaveValue(0.25);

    fireEvent.click(dialog.getByRole("button", { name: "Cancel" }));
    expect(cancel).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(screen.getByRole("button", { name: "Update to 9.1.0" })).toHaveFocus();
  });

  it("cannot be left once the download is complete", async () => {
    withUpdates("install", "9.1.0");
    let report: (progress: UpdateProgress) => void = () => {};
    vi.spyOn(weftClient, "onUpdateProgress").mockImplementation(async (callback) => {
      report = callback;
      return () => {};
    });
    vi.spyOn(weftClient, "installUpdate").mockImplementation(() => new Promise(() => {}));
    const dialog = await openUpdate();
    fireEvent.click(dialog.getByRole("button", { name: "Update" }));
    await dialog.findByText("Downloading…");
    await act(async () => {});
    act(() => report({ received: 100, total: 100 }));
    expect(dialog.getByText("Installing…")).toBeInTheDocument();
    expect(dialog.getByRole("button", { name: "Cancel" })).toBeDisabled();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(dialog.getByText("Installing…")).toBeInTheDocument();
  });

  it("says why an update was not installed and offers to try again", async () => {
    withUpdates("install", "9.1.0");
    vi.spyOn(weftClient, "installUpdate").mockRejectedValue({
      code: "UpdateError",
      message: "The update is not one that Weft's authors signed, so it was not installed.",
      recoverable: true,
    });
    const dialog = await openUpdate();
    fireEvent.click(dialog.getByRole("button", { name: "Update" }));
    expect(await dialog.findByRole("alert")).toHaveTextContent(/not one that Weft's authors signed/);
    expect(dialog.getByRole("button", { name: "Try again" })).toBeEnabled();
  });

  it("leads to the download page where the system installs packages", async () => {
    withUpdates("download", "9.1.0");
    const open = vi.spyOn(links, "openLink").mockResolvedValue(true);
    const install = vi.spyOn(weftClient, "installUpdate");
    const dialog = await openUpdate();
    fireEvent.click(dialog.getByRole("button", { name: "Open the download page" }));
    expect(open).toHaveBeenCalledWith("https://github.com/trouvaiilx/weft/releases/tag/v9.1.0");
    expect(install).not.toHaveBeenCalled();
  });
});
