import type { JSONContent } from "@tiptap/core";
import { Slice, type Node as PMNode, type Schema } from "@tiptap/pm/model";
import { TextSelection, type EditorState, type Transaction } from "@tiptap/pm/state";

/**
 * The section body as plain text and as a ProseMirror document.
 *
 * The body string is the source of truth (`ProjectedNode.body`). In the
 * editor every line is one paragraph: the string splits on `\n` into
 * paragraphs and the paragraphs join back with `\n`, so the round trip is
 * lossless for every string (empty lines are empty paragraphs). Hard breaks,
 * which only rich bodies have, read as `\n` too.
 */

/** Line endings as the body stores them. */
export function normalizeBody(text: string): string {
  return text.replace(/\r\n?/g, "\n");
}

/** Leaf nodes inside a text block that stand for text. */
export function leafText(node: PMNode): string {
  return node.type.name === "hardBreak" ? "\n" : "";
}

/** The editor document for a plain body: one paragraph per line. */
export function plainToJSON(text: string): JSONContent {
  return {
    type: "doc",
    content: normalizeBody(text)
      .split("\n")
      .map((line) =>
        line ? { type: "paragraph", content: [{ type: "text", text: line }] } : { type: "paragraph" }
      ),
  };
}

export function plainToDoc(schema: Schema, text: string): PMNode {
  return schema.nodeFromJSON(plainToJSON(text));
}

/** Plain text pasted or dropped into the body, open at both ends so it joins the line it lands in. */
export function plainSlice(schema: Schema, text: string): Slice {
  return new Slice(plainToDoc(schema, text).content, 1, 1);
}

function blockText(block: PMNode): string {
  let text = "";
  block.forEach((child) => {
    text += child.isText ? (child.text ?? "") : leafText(child);
  });
  return text;
}

/** The plain body of an editor document: its text blocks, in order, joined with `\n`. */
export function docToPlain(doc: PMNode): string {
  const blocks: string[] = [];
  doc.descendants((node) => {
    if (!node.isTextblock) return true;
    blocks.push(blockText(node));
    return false;
  });
  return blocks.join("\n");
}

interface Segment {
  /** Offset in the plain body where this run starts. */
  plain: number;
  /** Document position where this run starts. */
  pos: number;
  /** Characters in the run (a zero-length run marks the start of a block). */
  len: number;
}

function segmentsOf(doc: PMNode): Segment[] {
  const segments: Segment[] = [];
  let plain = 0;
  let first = true;
  doc.descendants((node, pos) => {
    if (!node.isTextblock) return true;
    if (!first) plain += 1; // the "\n" between blocks
    first = false;
    segments.push({ plain, pos: pos + 1, len: 0 });
    node.forEach((child, offset) => {
      const len = child.isText ? (child.text?.length ?? 0) : leafText(child).length;
      if (len > 0) segments.push({ plain, pos: pos + 1 + offset, len });
      plain += len;
    });
    return false;
  });
  return segments;
}

/** Turns offsets in the plain body into document positions, reading the document once. */
export function plainPositions(doc: PMNode): (offset: number) => number {
  const segments = segmentsOf(doc);
  return (offset) => {
    if (segments.length === 0) return 0;
    // The last segment that starts at or before the offset.
    let low = 0;
    let high = segments.length - 1;
    while (low < high) {
      const middle = Math.ceil((low + high) / 2);
      if (segments[middle].plain > offset) high = middle - 1;
      else low = middle;
    }
    const at = segments[low];
    return at.pos + Math.min(Math.max(offset - at.plain, 0), at.len);
  };
}

/** The document position of an offset in the plain body (find matches are plain offsets). */
export function plainOffsetToPos(doc: PMNode, offset: number): number {
  return plainPositions(doc)(offset);
}

/**
 * The plain-body offset of a document position: the inverse of
 * `plainOffsetToPos`, used to tell collaborators where the caret is (Stage 6f).
 */
export function posToPlainOffset(doc: PMNode, pos: number): number {
  let result = 0;
  for (const segment of segmentsOf(doc)) {
    if (segment.pos > pos) break;
    result = segment.plain + Math.min(pos - segment.pos, segment.len);
  }
  return result;
}

/**
 * A transaction that turns the editor's document into `next` with one
 * replace step over the part that differs, so the caret and the undo history
 * outside that part are kept; null when nothing differs.
 *
 * When the part that differs has the same size and text on both sides (only
 * formatting or a block's type changed, Stage 6e), every position still means
 * the same place, so the selection is kept exactly rather than mapped to the
 * end of the replaced part.
 */
export function minimalReplace(state: EditorState, next: PMNode): Transaction | null {
  const current = state.doc.content;
  const start = current.findDiffStart(next.content);
  if (start === null) return null;
  const end = current.findDiffEnd(next.content);
  if (!end) return null;
  let { a: endA, b: endB } = end;
  const overlap = start - Math.min(endA, endB);
  if (overlap > 0) {
    endA += overlap;
    endB += overlap;
  }
  const tr = state.tr.replace(start, endA, next.slice(start, endB));
  const sameShape =
    endA - start === endB - start &&
    state.doc.textBetween(start, endA, "\n", leafText) === next.textBetween(start, endB, "\n", leafText);
  const { anchor, head } = state.selection;
  if (sameShape && state.selection instanceof TextSelection) {
    tr.setSelection(TextSelection.between(tr.doc.resolve(anchor), tr.doc.resolve(head)));
  }
  return tr;
}
