import { isTauriRuntime } from "./api/weftClient";
import { isMacPlatform } from "./components/ContextMenu";

/**
 * The webview is a browser, and its own shortcuts come with it: Ctrl+J opens
 * the downloads folder, Ctrl+P prints the window, F7 asks about caret browsing.
 * None of them belongs in Weft. `browserAcceleratorKeys: false` in the Tauri
 * config turns most off on Windows; this covers the rest, and macOS and Linux.
 *
 * Only the browser's own action is cancelled. The key still reaches Weft's
 * shortcuts, and typing, copying and undoing are never touched.
 */

/** With Ctrl (or ⌘), Shift or not: find, find next, downloads, print, save, source, open, bookmark. */
const LETTERS = new Set(["f", "g", "j", "p", "s", "u", "o", "d"]);
const KEYS = new Set(["F3", "F7"]);
/** Reloading and the developer tools are only kept from the app, not from the browser preview. */
const APP_LETTERS = new Set(["r"]);
const APP_SHIFT_LETTERS = new Set(["i", "j", "c"]);
const APP_KEYS = new Set(["F5", "F12"]);

/** The Latin letter of a key press, on any layout: Ctrl+J is the same key in Cyrillic. */
function letterOf(event: KeyboardEvent): string | null {
  if (/^[a-z]$/i.test(event.key)) return event.key.toLowerCase();
  // Only where the layout has no Latin letter there: Dvorak's C is where QWERTY has I.
  if (event.key.length === 1 && event.key > "\u007f" && event.code?.startsWith("Key")) {
    return event.code.slice(3).toLowerCase();
  }
  return null;
}

export function isBrowserShortcut(event: KeyboardEvent, inApp: boolean): boolean {
  // AltGr reads as Ctrl+Alt and types characters.
  if (event.altKey) return false;
  if (KEYS.has(event.key) || (inApp && APP_KEYS.has(event.key))) return true;
  const mac = isMacPlatform();
  if (!(mac ? event.metaKey : event.ctrlKey)) return false;
  const letter = letterOf(event);
  if (letter === null) return false;
  if (event.shiftKey && APP_SHIFT_LETTERS.has(letter)) return inApp;
  if (LETTERS.has(letter)) return true;
  // ⌘H hides the window on macOS; elsewhere Ctrl+H is the browsing history.
  if (letter === "h") return !mac;
  return inApp && APP_LETTERS.has(letter);
}

/** Keeps the browser's shortcuts out of the app; returns the way to stop. */
export function blockBrowserShortcuts(): () => void {
  const inApp = isTauriRuntime();
  const onKeyDown = (event: KeyboardEvent) => {
    if (isBrowserShortcut(event, inApp)) event.preventDefault();
  };
  window.addEventListener("keydown", onKeyDown);
  return () => window.removeEventListener("keydown", onKeyDown);
}
