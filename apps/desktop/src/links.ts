import { openUrl } from "@tauri-apps/plugin-opener";

/**
 * Links in section text (Stage 6e, ADR-0010 §6, `FR-035`).
 *
 * A link target must be a web (`http`, `https`) or email (`mailto`) address
 * of at most 2,048 characters with no spaces, the same rule `weft-core`
 * enforces (`rich_text::validate_link`). A link opens only on Ctrl+click
 * (Cmd+click on macOS) or from the link editor, in the system browser.
 */

export const MAX_LINK_CHARS = 2048;
const SCHEMES = ["https://", "http://", "mailto:"];

export function isAllowedLink(target: string): boolean {
  const lower = target.toLowerCase();
  const scheme = SCHEMES.find((prefix) => lower.startsWith(prefix));
  return (
    scheme !== undefined &&
    lower.length > scheme.length &&
    [...target].length <= MAX_LINK_CHARS &&
    !/[\s\u0000-\u001f\u007f-\u009f]/u.test(target)
  );
}

/** Why a typed target cannot be a link, or null when it can. */
export function linkProblem(target: string): string | null {
  const trimmed = target.trim();
  if (!trimmed) return "Enter a web or email address.";
  if ([...trimmed].length > MAX_LINK_CHARS) return "That address is too long (2,048 characters at most).";
  if (!isAllowedLink(trimmed)) {
    return "Only web (https://, http://) and email (mailto:) addresses can be links.";
  }
  return null;
}

/**
 * Opens a link target outside the app. In the desktop app the Opener plugin
 * hands it to the system browser (or mail app); the browser preview opens a
 * new tab with no access back to this page. Returns false for a target that
 * is not allowed, which is never opened.
 */
export async function openLink(target: string): Promise<boolean> {
  if (!isAllowedLink(target)) return false;
  // The same check as `weftClient.isTauriRuntime`, kept here so the preview mock can use this module.
  if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
    await openUrl(target);
  } else {
    window.open(target, "_blank", "noopener,noreferrer");
  }
  return true;
}
