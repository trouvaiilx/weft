import { isMacPlatform } from "./components/ContextMenu";

/**
 * The workspace's keyboard shortcuts, for tooltips, Settings and the listener
 * in App. Written for `formatShortcut`: `mod` is Ctrl, or ⌘ on macOS.
 */
export const SIDEBAR_SHORTCUT = "mod+shift+l";
export const DIGEST_SHORTCUT = "mod+shift+d";
// Alt+arrows move by word on macOS, where Back and Forward are ⌘[ and ⌘].
export const BACK_SHORTCUT = isMacPlatform() ? "mod+[" : "alt+←";
export const FORWARD_SHORTCUT = isMacPlatform() ? "mod+]" : "alt+→";
