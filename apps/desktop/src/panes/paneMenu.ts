import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  Columns2,
  History,
  Rows2,
  Square,
  SquareSplitHorizontal,
  X,
} from "lucide-react";
import type { MenuEntry } from "../components/ContextMenu";
import {
  CLOSE_PANE_SHORTCUT,
  REOPEN_PANE_SHORTCUT,
  SPLIT_DOWN_SHORTCUT,
  SPLIT_RIGHT_SHORTCUT,
} from "../shortcuts";
import { MAX_PANES, type PaneSide } from "./layout";

interface PaneMenuOptions {
  paneCount: number;
  canSplit: (side: PaneSide) => boolean;
  hasNeighbour: (side: PaneSide) => boolean;
  canReopen: boolean;
  onSplit: (side: PaneSide) => void;
  /** Trades places with the pane on that side. */
  onMove: (side: PaneSide) => void;
  onReopen: () => void;
  onClose: () => void;
  onCloseOthers: () => void;
}

const MOVES = [
  { side: "left", label: "Move left", icon: ArrowLeft },
  { side: "right", label: "Move right", icon: ArrowRight },
  { side: "top", label: "Move up", icon: ArrowUp },
  { side: "bottom", label: "Move down", icon: ArrowDown },
] as const;

/** Why a pane cannot be split, for a menu item that says so rather than vanish. */
export function splitRefusal(paneCount: number): string {
  return paneCount >= MAX_PANES ? "Four panes is the most" : "Not enough room";
}

/** "Open in Split View", for a document or a section in the sidebar. */
export function buildOpenInSplit(options: {
  /** Another pane shows it already, so that one is focused instead. */
  alreadyOpen: boolean;
  possible: boolean;
  paneCount: number;
  onSelect: () => void;
}): MenuEntry {
  const { alreadyOpen, possible, paneCount } = options;
  return {
    id: "open-split",
    label: "Open in Split View",
    icon: SquareSplitHorizontal,
    disabled: !alreadyOpen && !possible,
    description: alreadyOpen
      ? "Already open: goes to its pane"
      : possible
        ? undefined
        : splitRefusal(paneCount),
    onSelect: options.onSelect,
  };
}

/** Everything that can be done to a pane without a pointer. */
export function buildPaneMenu(options: PaneMenuOptions): MenuEntry[] {
  const { paneCount } = options;
  const split = (side: "right" | "bottom"): MenuEntry => {
    const possible = options.canSplit(side);
    return {
      id: `split-${side}`,
      label: side === "right" ? "Split right" : "Split down",
      icon: side === "right" ? Columns2 : Rows2,
      shortcut: side === "right" ? SPLIT_RIGHT_SHORTCUT : SPLIT_DOWN_SHORTCUT,
      disabled: !possible,
      description: possible ? undefined : splitRefusal(paneCount),
      onSelect: () => options.onSplit(side),
    };
  };
  const entries: MenuEntry[] = [split("right"), split("bottom")];
  if (options.canReopen) {
    entries.push({
      id: "reopen",
      label: "Reopen closed pane",
      icon: History,
      shortcut: REOPEN_PANE_SHORTCUT,
      onSelect: options.onReopen,
    });
  }
  if (paneCount < 2) return entries;
  entries.push(
    { kind: "separator", id: "sep-pane-move" },
    ...MOVES.filter(({ side }) => options.hasNeighbour(side)).map(
      ({ side, label, icon }): MenuEntry => ({
        id: `move-pane-${side}`,
        label,
        icon,
        onSelect: () => options.onMove(side),
      })
    ),
    { kind: "separator", id: "sep-pane-close" },
    {
      id: "close-pane",
      label: "Close pane",
      icon: X,
      shortcut: CLOSE_PANE_SHORTCUT,
      onSelect: options.onClose,
    },
    {
      id: "close-others",
      label: "Close other panes",
      icon: Square,
      onSelect: options.onCloseOthers,
    }
  );
  return entries;
}
