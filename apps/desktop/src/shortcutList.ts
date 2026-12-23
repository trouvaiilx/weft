import { formatShortcut, isMacPlatform, shortcutKeys } from "./components/ContextMenu";
import {
  ADD_SECTION_SHORTCUT,
  BACK_SHORTCUT,
  CLOSE_PANE_SHORTCUT,
  DIGEST_SHORTCUT,
  FIND_NEXT_SHORTCUTS,
  FIND_PREVIOUS_SHORTCUTS,
  FIND_SHORTCUT,
  FORMAT_SHORTCUTS,
  FORWARD_SHORTCUT,
  FULL_SCREEN_SHORTCUT,
  IMPORT_SHORTCUT,
  NEW_DOCUMENT_SHORTCUT,
  NEXT_SECTION_SHORTCUT,
  PREVIOUS_SECTION_SHORTCUT,
  REOPEN_PANE_SHORTCUT,
  SETTINGS_SHORTCUT,
  SHORTCUTS_SHORTCUT,
  SIDEBAR_SHORTCUT,
  SPLIT_DOWN_SHORTCUT,
  SPLIT_RIGHT_SHORTCUT,
  matchesShortcut,
} from "./shortcuts";

/** Every keyboard shortcut in words, for Settings. The keys themselves are in `shortcuts.ts`. */

export interface ShortcutItem {
  id: string;
  label: string;
  /** The ways to press it, or the first and last of a range. */
  keys: readonly string[];
  /** What stands between them: "or" for alternatives, "to" for a range, nothing for a set. */
  join?: "or" | "to" | "";
  /** Keys that are not shown: those in the middle of a range. */
  alsoKeys?: readonly string[];
}

export interface ShortcutGroup {
  title: string;
  items: ShortcutItem[];
}

const mac = isMacPlatform();

export const SHORTCUT_GROUPS: ShortcutGroup[] = [
  {
    title: "General",
    items: [
      { id: "new-document", label: "New document", keys: [NEW_DOCUMENT_SHORTCUT] },
      { id: "import", label: "Import a .weft file", keys: [IMPORT_SHORTCUT] },
      { id: "settings", label: "Open settings", keys: [SETTINGS_SHORTCUT] },
      { id: "shortcuts", label: "Keyboard shortcuts", keys: [SHORTCUTS_SHORTCUT] },
      { id: "sidebar", label: "Collapse or expand the sidebar", keys: [SIDEBAR_SHORTCUT] },
      { id: "full-screen", label: "Full screen", keys: [FULL_SCREEN_SHORTCUT] },
      { id: "zoom-in", label: "Zoom in", keys: ["mod+="] },
      { id: "zoom-out", label: "Zoom out", keys: ["mod+-"] },
      { id: "zoom-reset", label: "Reset zoom", keys: ["mod+0"] },
      { id: "zoom-wheel", label: "Zoom with the mouse", keys: ["mod+Scroll"] },
      { id: "rename", label: "Rename the focused document", keys: ["F2"] },
      { id: "menu", label: "Open the menu for the focused item", keys: ["shift+F10"] },
      { id: "close", label: "Close a menu or dialog", keys: ["Esc"] },
    ],
  },
  {
    title: "Finding your way",
    items: [
      { id: "find", label: "Find in document", keys: [FIND_SHORTCUT] },
      { id: "find-next", label: "Next match", keys: FIND_NEXT_SHORTCUTS },
      { id: "find-previous", label: "Previous match", keys: FIND_PREVIOUS_SHORTCUTS },
      { id: "back", label: "Back", keys: [BACK_SHORTCUT] },
      { id: "forward", label: "Forward", keys: [FORWARD_SHORTCUT] },
      { id: "previous-section", label: "Previous section", keys: [PREVIOUS_SECTION_SHORTCUT] },
      { id: "next-section", label: "Next section", keys: [NEXT_SECTION_SHORTCUT] },
      { id: "outline", label: "Move through the outline", keys: ["↑", "↓", "←", "→"], join: "" },
    ],
  },
  {
    title: "Panes",
    items: [
      { id: "digest", label: "Show or hide the review digest", keys: [DIGEST_SHORTCUT] },
      { id: "split-right", label: "Split right", keys: [SPLIT_RIGHT_SHORTCUT] },
      { id: "split-down", label: "Split down", keys: [SPLIT_DOWN_SHORTCUT] },
      {
        id: "go-to-pane",
        label: "Go to a pane",
        keys: ["mod+1", "mod+4"],
        join: "to",
        alsoKeys: ["mod+2", "mod+3"],
      },
      { id: "close-pane", label: "Close pane", keys: [CLOSE_PANE_SHORTCUT] },
      { id: "reopen-pane", label: "Reopen the last closed pane", keys: [REOPEN_PANE_SHORTCUT] },
    ],
  },
  {
    title: "Writing",
    items: [
      { id: "add-section", label: "New section below", keys: [ADD_SECTION_SHORTCUT] },
      { id: "undo", label: "Undo", keys: ["mod+z"] },
      { id: "redo", label: "Redo", keys: mac ? ["mod+shift+z"] : ["mod+y", "mod+shift+z"] },
      { id: "bold", label: "Bold", keys: [FORMAT_SHORTCUTS.bold] },
      { id: "italic", label: "Italic", keys: [FORMAT_SHORTCUTS.italic] },
      { id: "strike", label: "Strikethrough", keys: [FORMAT_SHORTCUTS.strike] },
      { id: "code", label: "Code", keys: [FORMAT_SHORTCUTS.code] },
      { id: "link", label: "Link", keys: [FORMAT_SHORTCUTS.link] },
      { id: "paragraph", label: "Paragraph", keys: [FORMAT_SHORTCUTS.paragraph] },
      {
        id: "heading",
        label: "Heading 1 to 3",
        keys: [FORMAT_SHORTCUTS.h1, FORMAT_SHORTCUTS.h3],
        join: "to",
        alsoKeys: [FORMAT_SHORTCUTS.h2],
      },
      { id: "bulleted-list", label: "Bulleted list", keys: [FORMAT_SHORTCUTS.bulletList] },
      { id: "numbered-list", label: "Numbered list", keys: [FORMAT_SHORTCUTS.orderedList] },
      { id: "quote", label: "Quote", keys: [FORMAT_SHORTCUTS.blockquote] },
      { id: "indent", label: "Indent a list item", keys: [FORMAT_SHORTCUTS.indent] },
      { id: "outdent", label: "Outdent a list item", keys: [FORMAT_SHORTCUTS.outdent] },
    ],
  },
];

const ALL_ITEMS = SHORTCUT_GROUPS.flatMap((group) => group.items);

/** The few worth learning first. */
export const RECOMMENDED_SHORTCUTS: ShortcutItem[] = [
  "new-document",
  "find",
  "digest",
  "next-section",
  "split-right",
  "full-screen",
].map((id) => ALL_ITEMS.find((item) => item.id === id)!);

/** The groups with only the shortcuts that `keep` keeps; empty ones are left out. */
function filterGroups(keep: (item: ShortcutItem, group: ShortcutGroup) => boolean): ShortcutGroup[] {
  return SHORTCUT_GROUPS.map((group) => ({
    ...group,
    items: group.items.filter((item) => keep(item, group)),
  })).filter((group) => group.items.length > 0);
}

/** Shortcuts found by what they do or by the names of their keys ("ctrl g", "f11"). */
export function searchShortcuts(query: string): ShortcutGroup[] {
  const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (terms.length === 0) return SHORTCUT_GROUPS;
  return filterGroups((item, group) => {
    const words = `${item.label} ${group.title} keyboard shortcuts`.toLowerCase();
    const caps = item.keys.flatMap(shortcutKeys).map((key) => key.toLowerCase());
    const combos = item.keys.map((keys) => formatShortcut(keys).toLowerCase());
    return terms.every((term) => {
      // A key is named in full: "f1" is not F11.
      if (caps.includes(term) || combos.includes(term)) return true;
      // The g of "ctrl g" is a key, not any word with a g in it.
      return (term.length > 1 || terms.length === 1) && words.includes(term);
    });
  });
}

/** The shortcuts a key press would run. */
export function shortcutsFor(event: KeyboardEvent): ShortcutGroup[] {
  const pressed = (keys: string) =>
    matchesShortcut(event, keys === "Esc" ? "Escape" : keys);
  return filterGroups((item) => item.keys.some(pressed) || (item.alsoKeys ?? []).some(pressed));
}

/** What was pressed, written like any other shortcut; `null` while only modifiers are down. */
export function describePress(event: KeyboardEvent): string | null {
  if (["Control", "Shift", "Alt", "Meta", "AltGraph", "Dead", "Process"].includes(event.key)) {
    return null;
  }
  const arrows: Record<string, string> = {
    ArrowUp: "↑",
    ArrowDown: "↓",
    ArrowLeft: "←",
    ArrowRight: "→",
    Escape: "Esc",
    " ": "Space",
    // It would read as the separator.
    "+": "=",
  };
  // Shift+8 types "*" or "(": the digit is what the list calls it.
  const digit = event.shiftKey ? /^Digit(\d)$/.exec(event.code ?? "")?.[1] : undefined;
  const parts = [
    event.ctrlKey && (mac ? "ctrl" : "mod"),
    event.altKey && "alt",
    event.shiftKey && "shift",
    event.metaKey && mac && "mod",
    digit ?? arrows[event.key] ?? event.key,
  ];
  return parts.filter(Boolean).join("+");
}
