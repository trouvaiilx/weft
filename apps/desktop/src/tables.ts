import { Node as TiptapNode, type Editor, type Extensions } from "@tiptap/core";
import { Table, TableCell, TableHeader, TableRow, createTable } from "@tiptap/extension-table";
import { Fragment, Slice, type Node as PMNode } from "@tiptap/pm/model";
import { Plugin, TextSelection } from "@tiptap/pm/state";
import { TableMap } from "@tiptap/pm/tables";

/**
 * Tables in the section body (`FR-035`, ADR-0010 §8).
 *
 * A table stands on its own between other blocks: never in a list, a quote or another table.
 * It has no merged cells, column widths or alignment, which `weft-core` does not store.
 *
 * Rows can come back with different numbers of cells after two people changed a table at the
 * same moment. The editor needs them even, so it shows the missing ones as `filler` cells.
 * They are not part of the body until someone types in them or after them.
 */

export function isCell(node: PMNode): boolean {
  return node.type.name === "tableCell" || node.type.name === "tableHeader";
}

/** How many of a row's cells are part of the body: all but the fillers at its end. */
export function storedCells(row: PMNode): number {
  let count = row.childCount;
  while (count > 1 && row.child(count - 1).attrs.filler) count -= 1;
  return count;
}

function isBlank(cell: PMNode): boolean {
  return cell.childCount === 1 && cell.child(0).type.name === "paragraph" && cell.child(0).content.size === 0;
}

function cellAttributes(inherited: Record<string, object> | undefined) {
  const off = (value: unknown) => ({ default: value, rendered: false, parseHTML: () => value });
  return {
    // Read from pasted tables, whose merged cells are then split (`splitMergedCells`).
    colspan: inherited?.colspan,
    rowspan: inherited?.rowspan,
    colwidth: off(null),
    filler: off(false),
  };
}

export function tableExtensions(): Extensions {
  return [
    TiptapNode.create({ name: "doc", topNode: true, content: "(block | table)+" }),
    Table.extend({
      group: "table",
      addKeyboardShortcuts() {
        const keys = this.parent?.() ?? {};
        const inList = (key: string, command: "sinkListItem" | "liftListItem") =>
          ((props) =>
            (this.editor.isActive("listItem") && this.editor.commands[command]("listItem")) ||
            keys[key](props)) as (typeof keys)[string];
        // Tab indents a list item, in a cell too; anywhere else in a table it goes to the next cell.
        return { ...keys, Tab: inList("Tab", "sinkListItem"), "Shift-Tab": inList("Shift-Tab", "liftListItem") };
      },
      addProseMirrorPlugins() {
        return [...(this.parent?.() ?? []), usedFillers(), splitMergedCells()];
      },
    }).configure({ resizable: false, cellMinWidth: 96 }),
    TableRow,
    TableCell.extend({
      addAttributes() {
        return cellAttributes(this.parent?.());
      },
    }),
    TableHeader.extend({
      addAttributes() {
        return cellAttributes(this.parent?.());
      },
    }),
  ];
}

/** A filler cell that was typed in, or has such a cell after it, is a cell like any other. */
function usedFillers(): Plugin {
  return new Plugin({
    appendTransaction(transactions, _before, state) {
      if (!transactions.some((tr) => tr.docChanged)) return null;
      const tr = state.tr;
      state.doc.forEach((table, tableAt) => {
        if (table.type.name !== "table") return;
        table.forEach((row, rowAt) => {
          let used = false;
          let at = tableAt + rowAt + 2 + row.content.size;
          for (let index = row.childCount - 1; index >= 0; index -= 1) {
            const cell = row.child(index);
            at -= cell.nodeSize;
            used ||= !cell.attrs.filler || !isBlank(cell);
            if (used && cell.attrs.filler) tr.setNodeAttribute(at, "filler", false);
          }
        });
      });
      return tr.docChanged ? tr : null;
    },
  });
}

/** Merged cells in a pasted table become one cell with the content and empty ones beside it. */
function splitMergedCells(): Plugin {
  const split = (table: PMNode): PMNode => {
    const { cell: plain, header } = { cell: table.type.schema.nodes.tableCell, header: table.type.schema.nodes.tableHeader };
    const map = TableMap.get(table);
    const rows: PMNode[] = [];
    for (let y = 0; y < map.height; y += 1) {
      const cells: PMNode[] = [];
      for (let x = 0; x < map.width; x += 1) {
        const index = y * map.width + x;
        const at = map.map[index];
        const cell = table.nodeAt(at);
        const isStart = map.map.indexOf(at) === index;
        const type = cell?.type === header ? header : plain;
        cells.push(isStart && cell ? type.create(null, cell.content) : type.createAndFill()!);
      }
      rows.push(table.child(0).type.create(null, cells));
    }
    return table.type.create(null, rows);
  };
  const isMerged = (table: PMNode) => {
    let merged = false;
    table.descendants((node) => {
      if (isCell(node)) merged ||= node.attrs.colspan > 1 || node.attrs.rowspan > 1;
      return !merged && !isCell(node);
    });
    return merged;
  };
  return new Plugin({
    props: {
      transformPasted(slice) {
        const nodes: PMNode[] = [];
        slice.content.forEach((node) => {
          nodes.push(node.type.name === "table" && isMerged(node) ? split(node) : node);
        });
        return new Slice(Fragment.from(nodes), slice.openStart, slice.openEnd);
      },
    },
  });
}

/**
 * Puts a new table after the block the caret is in, or in place of an empty paragraph, with the
 * caret in its first cell. A table at the end of the section gets a paragraph after it, so there
 * is somewhere to go on writing.
 */
export function insertTable(editor: Editor): void {
  const { state, schema } = editor;
  const { $to } = state.selection;
  const block = $to.depth > 0 ? $to.node(1) : null;
  if (block?.type.name === "table") return;
  const isEmpty = block?.type.name === "paragraph" && block.content.size === 0;
  const to = block ? $to.after(1) : $to.pos;
  const from = isEmpty ? $to.before(1) : to;
  const nodes = [createTable(schema, 3, 3, true)];
  if (to === state.doc.content.size) nodes.push(schema.nodes.paragraph.create());
  const tr = state.tr.replaceWith(from, to, nodes);
  tr.setSelection(TextSelection.near(tr.doc.resolve(from + 1))).scrollIntoView();
  editor.view.dispatch(tr);
}
