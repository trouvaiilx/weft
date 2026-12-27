import type { ChainedCommands, Editor } from "@tiptap/core";
import {
  BetweenHorizontalEnd,
  BetweenHorizontalStart,
  BetweenVerticalEnd,
  BetweenVerticalStart,
  Trash2,
  type LucideIcon,
} from "lucide-react";
import type { MenuEntry } from "./ContextMenu";

/** Whether the first row of the table the caret is in holds header cells only. */
function hasHeaderRow(editor: Editor): boolean {
  const { $from } = editor.state.selection;
  for (let depth = $from.depth; depth > 0; depth -= 1) {
    const node = $from.node(depth);
    if (node.type.name !== "table") continue;
    let headers = true;
    node.child(0).forEach((cell) => {
      headers &&= cell.type.name === "tableHeader";
    });
    return headers;
  }
  return false;
}

/** What can be done to the table the caret is in, or to the rows and columns selected in it. */
export function buildTableMenu(editor: Editor): MenuEntry[] {
  type Command = (chain: ChainedCommands) => ChainedCommands;
  const item = (id: string, label: string, icon: LucideIcon | undefined, command: Command, danger?: boolean) => ({
    id,
    label,
    icon,
    danger,
    disabled: !editor.isEditable || !command(editor.can().chain()).run(),
    onSelect: () => {
      command(editor.chain().focus(undefined, { scrollIntoView: false })).run();
    },
  });
  return [
    item("row-above", "Insert row above", BetweenHorizontalEnd, (c) => c.addRowBefore()),
    item("row-below", "Insert row below", BetweenHorizontalStart, (c) => c.addRowAfter()),
    item("column-left", "Insert column left", BetweenVerticalEnd, (c) => c.addColumnBefore()),
    item("column-right", "Insert column right", BetweenVerticalStart, (c) => c.addColumnAfter()),
    { kind: "separator", id: "sep-header" },
    {
      ...item("header-row", "Header row", undefined, (c) => c.toggleHeaderRow()),
      checked: hasHeaderRow(editor),
    },
    { kind: "separator", id: "sep-delete" },
    item("delete-row", "Delete row", Trash2, (c) => c.deleteRow()),
    item("delete-column", "Delete column", Trash2, (c) => c.deleteColumn()),
    item("delete-table", "Delete table", Trash2, (c) => c.deleteTable(), true),
  ];
}
