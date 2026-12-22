import { isMacPlatform } from "./components/ContextMenu";

/**
 * The workspace's keyboard shortcuts, for tooltips, Settings and the listener
 * in App. Written for `formatShortcut`: `mod` is Ctrl, or ⌘ on macOS.
 */
export const NEW_DOCUMENT_SHORTCUT = "mod+n";
// F11 shows the desktop on macOS, whose apps use ⌃⌘F.
export const FULL_SCREEN_SHORTCUT = isMacPlatform() ? "ctrl+mod+f" : "F11";
export const SIDEBAR_SHORTCUT = "mod+shift+l";
export const DIGEST_SHORTCUT = "mod+shift+d";
// Alt+arrows move by word on macOS, where Back and Forward are ⌘[ and ⌘].
export const BACK_SHORTCUT = isMacPlatform() ? "mod+[" : "alt+←";
export const FORWARD_SHORTCUT = isMacPlatform() ? "mod+]" : "alt+→";

export const FIND_SHORTCUT = "mod+f";
export const FIND_NEXT_SHORTCUTS = ["mod+g", "F3"];
export const FIND_PREVIOUS_SHORTCUTS = ["mod+shift+g", "shift+F3"];

export const SPLIT_RIGHT_SHORTCUT = "mod+\\";
export const SPLIT_DOWN_SHORTCUT = "mod+shift+\\";
export const CLOSE_PANE_SHORTCUT = "mod+shift+w";
export const REOPEN_PANE_SHORTCUT = "mod+shift+t";

const NAMED_KEYS: Record<string, string> = {
  "←": "arrowleft",
  "→": "arrowright",
  "↑": "arrowup",
  "↓": "arrowdown",
};

/** Whether a key press is this shortcut, with no other modifier held. */
export function matchesShortcut(event: KeyboardEvent, keys: string): boolean {
  const parts = keys.split("+");
  const key = parts.pop() ?? "";
  const mac = isMacPlatform();
  const mod = mac ? event.metaKey : event.ctrlKey;
  const otherMod = mac ? event.ctrlKey : event.metaKey;
  if (
    mod !== parts.includes("mod") ||
    otherMod !== parts.includes("ctrl") ||
    event.altKey !== parts.includes("alt") ||
    event.shiftKey !== parts.includes("shift")
  ) {
    return false;
  }
  // Shift changes what these keys type, and layouts differ in how.
  if (key === "\\") return event.key === "\\" || event.key === "|" || event.code === "Backslash";
  if (/^\d$/.test(key)) return event.key === key || event.code === `Digit${key}`;
  return event.key.toLowerCase() === (NAMED_KEYS[key] ?? key.toLowerCase());
}
