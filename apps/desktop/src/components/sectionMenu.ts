import {
  ArrowDown,
  ArrowUp,
  ArrowUpToLine,
  ChevronsDownUp,
  ChevronsUpDown,
  CornerDownRight,
  ListPlus,
  PanelLeft,
  Pencil,
  Trash2,
} from "lucide-react";
import { collectBranchIds, reorderNeighbors } from "../outline";
import { ADD_SECTION_SHORTCUT } from "../shortcuts";
import type { NodeId, ProjectedTree } from "../types/ipc";
import type { MenuEntry } from "./ContextMenu";

export type EditorCommandKind = "rename" | "addChild" | "addSibling" | "delete";

export interface SectionMenuActions {
  openSection: (nodeId: NodeId) => void;
  runEditorCommand: (kind: EditorCommandKind, nodeId: NodeId) => void;
  reorder: (nodeId: NodeId, direction: "up" | "down") => void;
  moveToTopLevel: (nodeId: NodeId) => void;
  setBranchExpanded: (rootId: NodeId | null, expanded: boolean) => void;
  /** "Open in Split View", in the outline's menus. */
  openInSplit?: (nodeId: NodeId) => MenuEntry;
}

/**
 * One section menu for every place a section can be right-clicked: outline
 * rows, their ⋯ button, and the editor surface. Every action maps to an
 * existing IPC command or to the editor's own inline forms.
 */
export function buildSectionMenu(
  tree: ProjectedTree,
  nodeId: NodeId,
  actions: SectionMenuActions,
  options: { includeOpen: boolean }
): MenuEntry[] {
  const node = tree.nodes[nodeId];
  if (!node) return [];
  const canMoveUp = reorderNeighbors(tree, nodeId, "up") !== null;
  const canMoveDown = reorderNeighbors(tree, nodeId, "down") !== null;
  const hasBranches = collectBranchIds(tree, nodeId).length > 0;

  const entries: MenuEntry[] = [];
  if (options.includeOpen) {
    entries.push({
      id: "open",
      label: "Open",
      icon: PanelLeft,
      onSelect: () => actions.openSection(nodeId),
    });
  }
  if (actions.openInSplit) entries.push(actions.openInSplit(nodeId));
  if (entries.length > 0) entries.push({ kind: "separator", id: "sep-open" });
  entries.push(
    {
      id: "rename",
      label: "Rename",
      icon: Pencil,
      onSelect: () => actions.runEditorCommand("rename", nodeId),
    },
    { kind: "separator", id: "sep-add" },
    {
      id: "add-child",
      label: "Add section inside",
      icon: CornerDownRight,
      onSelect: () => actions.runEditorCommand("addChild", nodeId),
    },
    {
      id: "add-sibling",
      label: "Add section below",
      icon: ListPlus,
      // The shortcut is about the open section, which only the editor's own menu always is.
      shortcut: options.includeOpen ? undefined : ADD_SECTION_SHORTCUT,
      onSelect: () => actions.runEditorCommand("addSibling", nodeId),
    },
    { kind: "separator", id: "sep-move" },
    {
      id: "move-up",
      label: "Move up",
      icon: ArrowUp,
      disabled: !canMoveUp,
      onSelect: () => actions.reorder(nodeId, "up"),
    },
    {
      id: "move-down",
      label: "Move down",
      icon: ArrowDown,
      disabled: !canMoveDown,
      onSelect: () => actions.reorder(nodeId, "down"),
    },
    {
      id: "move-top",
      label: "Move to top level",
      icon: ArrowUpToLine,
      disabled: node.parent_id === null,
      onSelect: () => actions.moveToTopLevel(nodeId),
    }
  );
  if (hasBranches) {
    entries.push(
      { kind: "separator", id: "sep-expand" },
      {
        id: "expand-all",
        label: "Expand all inside",
        icon: ChevronsUpDown,
        onSelect: () => actions.setBranchExpanded(nodeId, true),
      },
      {
        id: "collapse-all",
        label: "Collapse all inside",
        icon: ChevronsDownUp,
        onSelect: () => actions.setBranchExpanded(nodeId, false),
      }
    );
  }
  entries.push(
    { kind: "separator", id: "sep-delete" },
    {
      id: "delete",
      label: "Delete…",
      icon: Trash2,
      danger: true,
      onSelect: () => actions.runEditorCommand("delete", nodeId),
    }
  );
  return entries;
}
