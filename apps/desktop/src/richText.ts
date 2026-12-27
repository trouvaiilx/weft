import type { JSONContent } from "@tiptap/core";
import type { Mark as PMMark, Node as PMNode } from "@tiptap/pm/model";
import { storedCells } from "./tables";
import type { BlockType, BodyBlock, InlineMarks, InlineSpan, ParentKind } from "./types/ipc";

/**
 * Rich section bodies in the editor (Stage 6e, ADR-0010).
 *
 * `weft-core` stores a body as a list of blocks: each has its own type
 * (paragraph, heading, bulleted or numbered list item), the containers it
 * sits in (`parents`, outermost first: a table cell, list items and quotes)
 * and runs of text with marks. A table is its cells in reading order, the
 * first block of each saying what it `starts`. This module mirrors `weft_core::rich_text` exactly: the
 * same normalisation, the same plain projection (block texts joined with
 * "\n") and the same "plain content" rule, and maps blocks to and from the
 * ProseMirror document, where lists and quotes nest.
 */

export const BLOCK_PLACEHOLDER = "\uFFFC";
export const MAX_PARENTS = 6;

/** An empty cell for each place without one may not add up to more than this, or than there are cells. */
const MAX_FILLERS = 1000;

const MARK_ORDER = ["bold", "italic", "strike", "code"] as const;

/** Marks with every "off" value dropped, so equal formats compare equal. */
export function cleanMarks(marks: InlineMarks): InlineMarks {
  const clean: InlineMarks = {};
  for (const name of MARK_ORDER) {
    if (marks[name]) clean[name] = true;
  }
  if (marks.link) clean.link = marks.link;
  return clean;
}

export function sameMarks(a: InlineMarks, b: InlineMarks): boolean {
  const x = cleanMarks(a);
  const y = cleanMarks(b);
  return MARK_ORDER.every((name) => !!x[name] === !!y[name]) && (x.link ?? null) === (y.link ?? null);
}

function hasMarks(marks: InlineMarks): boolean {
  return Object.keys(cleanMarks(marks)).length > 0;
}

function pushSpan(spans: InlineSpan[], text: string, marks: InlineMarks): void {
  if (!text) return;
  const last = spans[spans.length - 1];
  if (last && sameMarks(last.marks, marks)) {
    last.text += text;
  } else {
    spans.push({ text, marks: cleanMarks(marks) });
  }
}

function emptyParagraph(): BodyBlock {
  return { type: "paragraph", parents: [], spans: [] };
}

/** The text of a block: its runs joined; hard breaks are "\n". */
export function blockText(block: BodyBlock): string {
  return block.spans.map((span) => span.text).join("");
}

/** The plain projection: block texts joined with "\n" (`ProjectedNode.body`). */
export function plainText(blocks: BodyBlock[]): string {
  return blocks.map(blockText).join("\n");
}

/** The blocks a plain body reads as: one paragraph per line. */
export function plainBlocks(text: string): BodyBlock[] {
  return text
    .replace(/\r\n?/g, "\n")
    .split("\n")
    .map((line) => ({
      type: "paragraph" as const,
      parents: [],
      spans: line ? [{ text: line, marks: {} }] : [],
    }));
}

/** A node's body as blocks: its rich blocks, or one paragraph per line of a plain body. */
export function bodyBlocksOf(node: { body: string; body_blocks?: BodyBlock[] | null }): BodyBlock[] {
  return node.body_blocks ?? plainBlocks(node.body);
}

/** The table cell a block is in, if it is in one: always its outermost container. */
function cellOf(block: BodyBlock | undefined): "table-cell" | "table-header" | null {
  const kind = block?.parents[0];
  return kind === "table-cell" || kind === "table-header" ? kind : null;
}

/**
 * Blocks in the form `weft-core` stores and reads them back: "\r\n" as "\n",
 * no placeholder characters, no empty runs, equal neighbouring runs merged,
 * a level only on headings, blocks that agree about the table they are in, and
 * at least one block. It does not validate: `weft-core` refuses invalid blocks,
 * and the editor cannot make them.
 */
export function normalizeBlocks(blocks: BodyBlock[]): BodyBlock[] {
  const normalized: BodyBlock[] = [];
  for (const block of blocks) {
    const spans: InlineSpan[] = [];
    for (const span of block.spans) {
      const text = span.text.replace(/\r\n?/g, "\n").split(BLOCK_PLACEHOLDER).join("");
      pushSpan(spans, text, span.marks);
    }
    const out: BodyBlock = { type: block.type, parents: [...block.parents], spans };
    if (block.type === "heading") out.level = block.level ?? 1;
    if (cellOf(block)) {
      const previous = cellOf(normalized[normalized.length - 1]);
      if (!previous) out.starts = "table";
      else if (block.starts) out.starts = block.starts;
      else out.parents[0] = previous;
    }
    normalized.push(out);
  }
  return normalized.length > 0 ? normalized : [emptyParagraph()];
}

/** True when the blocks hold nothing a plain body cannot: top-level paragraphs, no formats, no line breaks. */
export function isPlainContent(blocks: BodyBlock[]): boolean {
  return blocks.every(
    (block) =>
      block.type === "paragraph" &&
      block.parents.length === 0 &&
      block.spans.every((span) => !hasMarks(span.marks) && !span.text.includes("\n"))
  );
}

/**
 * What a node holds after `blocks` are written to it, as `weft-core` decides:
 * a plain body given plain content stays plain (`body_blocks` null); anything
 * else is rich. Used to update the snapshot while the write is in flight.
 */
export function projectWrite(
  wasRich: boolean,
  blocks: BodyBlock[]
): { body: string; body_blocks: BodyBlock[] | null } {
  const normalized = normalizeBlocks(blocks);
  return {
    body: plainText(normalized),
    body_blocks: !wasRich && isPlainContent(normalized) ? null : normalized,
  };
}

export function blocksEqual(a: BodyBlock[], b: BodyBlock[]): boolean {
  if (a.length !== b.length) return false;
  return a.every((x, i) => {
    const y = b[i];
    return (
      x.type === y.type &&
      (x.type === "heading" ? (x.level ?? 1) : null) === (y.type === "heading" ? (y.level ?? 1) : null) &&
      x.parents.length === y.parents.length &&
      x.parents.every((p, j) => p === y.parents[j]) &&
      x.starts === y.starts &&
      x.spans.length === y.spans.length &&
      x.spans.every((s, j) => s.text === y.spans[j].text && sameMarks(s.marks, y.spans[j].marks))
    );
  });
}

// ---------------------------------------------------------------------------
// Blocks <-> ProseMirror
// ---------------------------------------------------------------------------

const LIST_NODE: Record<"unordered-list-item" | "ordered-list-item", string> = {
  "unordered-list-item": "bulletList",
  "ordered-list-item": "orderedList",
};

function isListKind(kind: ParentKind | BlockType): kind is "unordered-list-item" | "ordered-list-item" {
  return kind === "unordered-list-item" || kind === "ordered-list-item";
}

function inlineContent(spans: InlineSpan[]): JSONContent[] {
  const content: JSONContent[] = [];
  for (const span of spans) {
    const marks: JSONContent["marks"] = [];
    const clean = cleanMarks(span.marks);
    for (const name of MARK_ORDER) {
      if (clean[name]) marks.push({ type: name });
    }
    if (clean.link) marks.push({ type: "link", attrs: { href: clean.link } });
    span.text.split("\n").forEach((part, index) => {
      if (index > 0) content.push({ type: "hardBreak", ...(marks.length ? { marks } : {}) });
      if (part) content.push({ type: "text", text: part, ...(marks.length ? { marks } : {}) });
    });
  }
  return content;
}

function textblock(block: BodyBlock, asListItemText: boolean): JSONContent {
  const content = inlineContent(block.spans);
  const node: JSONContent =
    block.type === "heading" && !asListItemText
      ? { type: "heading", attrs: { level: block.level ?? 1 } }
      : { type: "paragraph" };
  if (content.length) node.content = content;
  return node;
}

/** An open list item or quote while building the document, and its content array. */
interface Open {
  kind: ParentKind;
  /** The list or quote node's content (list items for a list; blocks for a quote). */
  outer: JSONContent[];
  /** Where blocks go: the list item's content, or the quote's content. */
  inner: JSONContent[];
}

/**
 * The editor document for a list of blocks. A block's parents are the
 * containers it sits in: matching containers already open are continued,
 * others are opened. A list item block always starts a new list item, whose
 * first paragraph holds the block's text; neighbouring lists of the same
 * kind, and neighbouring quotes, therefore become one (ADR-0010 §2). Tables
 * do not: the first block of each says so.
 */
export function blocksToJSON(blocks: BodyBlock[]): JSONContent {
  const root: JSONContent[] = [];
  /** Where blocks outside any list or quote go: the section, or the open table cell. */
  let base = root;
  /** The open lists and quotes. */
  const stack: Open[] = [];

  const containerFor = (depth: number): JSONContent[] => (depth === 0 ? base : stack[depth - 1].inner);

  /** Makes `base` the place for this block, opening the table, row and cell it starts. */
  const place = (block: BodyBlock): void => {
    const kind = cellOf(block);
    const inTable = base !== root;
    if (!kind && !inTable) return;
    if (kind && inTable && !block.starts) return;
    stack.length = 0;
    base = root;
    if (!kind) return;
    if (!inTable || block.starts === "table") root.push({ type: "table", content: [] });
    const rows = root[root.length - 1].content!;
    if (rows.length === 0 || block.starts !== "cell") rows.push({ type: "tableRow", content: [] });
    base = [];
    rows[rows.length - 1].content!.push({
      type: kind === "table-header" ? "tableHeader" : "tableCell",
      content: base,
    });
  };

  /** Opens a container of `kind` at `depth`, joining the previous sibling list or quote when it matches. */
  const open = (depth: number, kind: ParentKind): Open => {
    const target = containerFor(depth);
    const last = target[target.length - 1];
    if (isListKind(kind)) {
      const listType = LIST_NODE[kind];
      let list = last && last.type === listType ? last : null;
      if (!list) {
        list = { type: listType, content: [] };
        target.push(list);
      }
      const item: JSONContent = { type: "listItem", content: [] };
      list.content!.push(item);
      return { kind, outer: list.content!, inner: item.content! };
    }
    let quote = last && last.type === "blockquote" ? last : null;
    if (!quote) {
      quote = { type: "blockquote", content: [] };
      target.push(quote);
    }
    return { kind, outer: quote.content!, inner: quote.content! };
  };

  for (const block of blocks) {
    place(block);
    const parents = block.parents.slice(cellOf(block) ? 1 : 0, MAX_PARENTS);
    // Keep the open containers that match this block's parents.
    let keep = 0;
    while (keep < stack.length && keep < parents.length && stack[keep].kind === parents[keep]) keep += 1;
    stack.length = keep;
    // Open the rest. A new list item must start with a paragraph, and only this block's own
    // text can be it: a missing list item parent with something deeper to follow is left out,
    // so the text (and the plain projection) is never changed, only the nesting.
    const missing = parents.slice(keep);
    missing.forEach((kind, i) => {
      const holdsOwnText = i === missing.length - 1 && !isListKind(block.type);
      if (isListKind(kind) && !holdsOwnText) return;
      stack.push(open(stack.length, kind));
    });
    if (isListKind(block.type)) {
      // Its own list item, one level in; the text is that item's first paragraph.
      const item = open(stack.length, block.type);
      item.inner.push(textblock(block, true));
      stack.push(item);
    } else {
      const top = stack[stack.length - 1];
      const firstInItem = !!top && isListKind(top.kind) && top.inner.length === 0;
      containerFor(stack.length).push(textblock(block, firstInItem));
    }
  }

  if (root.length === 0) root.push({ type: "paragraph" });
  // ProseMirror needs a paragraph first in every list item and content in every quote.
  const fix = (nodes: JSONContent[]) => {
    for (const node of nodes) {
      if (node.type === "listItem" && (!node.content?.length || node.content[0].type !== "paragraph")) {
        node.content = [{ type: "paragraph" }, ...(node.content ?? [])];
      }
      if (node.type === "blockquote" && !node.content?.length) node.content = [{ type: "paragraph" }];
      if (node.content) fix(node.content);
    }
  };
  fix(root);
  return { type: "doc", content: root.flatMap(evenRows) };
}

/**
 * A table with every row as long as its longest, by filler cells (`tables.ts`). One whose rows
 * differ so much that this would make it many times larger, which no one's edits do, is shown
 * as the text in it.
 */
function evenRows(node: JSONContent): JSONContent[] {
  if (node.type !== "table") return [node];
  const rows = node.content!.map((row) => row.content!);
  const width = rows.reduce((longest, row) => Math.max(longest, row.length), 0);
  const cells = rows.reduce((sum, row) => sum + row.length, 0);
  if (width * rows.length - cells > Math.max(cells, MAX_FILLERS)) {
    return rows.flat().flatMap((cell) => cell.content!);
  }
  for (const row of rows) {
    const type = row[row.length - 1].type;
    while (row.length < width) row.push({ type, attrs: { filler: true }, content: [{ type: "paragraph" }] });
  }
  return [node];
}

function marksOf(marks: readonly PMMark[]): InlineMarks {
  const out: InlineMarks = {};
  for (const mark of marks) {
    const name = mark.type.name;
    if (name === "bold" || name === "italic" || name === "strike" || name === "code") {
      out[name] = true;
    } else if (name === "link" && typeof mark.attrs.href === "string" && mark.attrs.href) {
      out.link = mark.attrs.href;
    }
  }
  return out;
}

function spansOf(textblockNode: PMNode): InlineSpan[] {
  const spans: InlineSpan[] = [];
  textblockNode.forEach((child) => {
    if (child.isText) {
      pushSpan(spans, child.text ?? "", marksOf(child.marks));
    } else if (child.type.name === "hardBreak") {
      pushSpan(spans, "\n", marksOf(child.marks));
    }
  });
  return spans;
}

/** The blocks of an editor document: one per text block, in order. */
export function docToBlocks(doc: PMNode): BodyBlock[] {
  const blocks: BodyBlock[] = [];
  const walk = (node: PMNode, parents: ParentKind[], listKind: ParentKind | null) => {
    node.forEach((child, _offset, index) => {
      const name = child.type.name;
      if (child.isTextblock) {
        const firstInItem = listKind !== null && node.type.name === "listItem" && index === 0;
        if (firstInItem) {
          blocks.push({ type: listKind as BlockType, parents: parents.slice(0, -1), spans: spansOf(child) });
        } else if (name === "heading") {
          const level = Math.min(Math.max(Number(child.attrs.level) || 1, 1), 3);
          blocks.push({ type: "heading", level, parents: [...parents], spans: spansOf(child) });
        } else {
          blocks.push({ type: "paragraph", parents: [...parents], spans: spansOf(child) });
        }
      } else if (name === "bulletList" || name === "orderedList") {
        const kind: ParentKind = name === "bulletList" ? "unordered-list-item" : "ordered-list-item";
        child.forEach((item) => walk(item, [...parents, kind], kind));
      } else if (name === "blockquote") {
        walk(child, [...parents, "blockquote"], null);
      } else if (name === "table") {
        child.forEach((row, _at, y) => {
          for (let x = 0; x < storedCells(row); x += 1) {
            const cell = row.child(x);
            const first = blocks.length;
            walk(cell, [cell.type.name === "tableHeader" ? "table-header" : "table-cell"], null);
            blocks[first].starts = x > 0 ? "cell" : y > 0 ? "row" : "table";
          }
        });
      } else if (name === "listItem") {
        walk(child, parents, listKind);
      }
    });
  };
  walk(doc, [], null);
  return normalizeBlocks(blocks.map((b) => ({ ...b, parents: b.parents.slice(0, MAX_PARENTS) })));
}
