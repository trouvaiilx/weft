import { getSchema } from "@tiptap/core";
import { describe, expect, it } from "vitest";
import fixtures from "../../../../crates/weft-core/tests/fixtures/rich_text_fixtures.json";
import { bodyExtensions } from "../bodySchema";
import { docToPlain, leafText, plainOffsetToPos } from "../plainBody";
import {
  blocksEqual,
  blocksToJSON,
  docToBlocks,
  isPlainContent,
  normalizeBlocks,
  plainBlocks,
  plainText,
  projectWrite,
} from "../richText";
import type { BodyBlock } from "../types/ipc";

// TEST-058: `richText.ts` mirrors `weft_core::rich_text` on the fixtures both test suites share.
const schema = getSchema(bodyExtensions());
const shared = fixtures as { name: string; plain: string; blocks: BodyBlock[] }[];

function toDoc(blocks: BodyBlock[]) {
  const doc = schema.nodeFromJSON(blocksToJSON(blocks));
  doc.check();
  return doc;
}

describe("richText", () => {
  it.each(shared.map((f) => [f.name, f] as const))("round-trips the shared fixture: %s", (_name, fixture) => {
    expect(plainText(fixture.blocks)).toBe(fixture.plain);
    expect(blocksEqual(normalizeBlocks(fixture.blocks), fixture.blocks)).toBe(true);
    const doc = toDoc(fixture.blocks);
    expect(docToBlocks(doc)).toEqual(normalizeBlocks(fixture.blocks));
    expect(docToPlain(doc)).toBe(fixture.plain);
  });

  it("maps every plain offset to the matching character in the editor", () => {
    for (const fixture of shared) {
      const doc = toDoc(fixture.blocks);
      for (let i = 0; i < fixture.plain.length; i += 1) {
        if (fixture.plain[i] === "\n") continue;
        const pos = plainOffsetToPos(doc, i);
        const text = doc.textBetween(pos, pos + 1, "\n", leafText);
        // A hard break is one position wide and reads as "\n"; text is one code unit wide.
        expect(text, `${fixture.name} @${i}`).toBe(fixture.plain[i]);
      }
    }
  });

  it("nests lists and quotes as ProseMirror expects", () => {
    const nested = shared.find((f) => f.name === "nested lists")!;
    const json = blocksToJSON(nested.blocks);
    expect(json.content?.map((n) => n.type)).toEqual(["bulletList", "paragraph"]);
    const items = json.content![0].content!;
    expect(items).toHaveLength(3);
    expect(items[1].content?.map((n) => n.type)).toEqual(["paragraph", "bulletList"]);
    const inner = items[1].content![1].content!;
    expect(inner[1].content?.map((n) => n.type)).toEqual(["paragraph", "orderedList"]);

    const quoted = shared.find((f) => f.name === "quotes with lists and headings")!;
    const quote = blocksToJSON(quoted.blocks).content![0];
    expect(quote.type).toBe("blockquote");
    expect(quote.content?.map((n) => n.type)).toEqual(["heading", "paragraph", "orderedList", "paragraph"]);
  });

  it("keeps the text of blocks whose containers cannot be rebuilt exactly", () => {
    // A paragraph whose list item parent is not open becomes that item's text; a list item
    // two levels deep with no items above it moves up. The plain projection never changes.
    const odd: BodyBlock[] = [
      { type: "paragraph", parents: ["unordered-list-item"], spans: [{ text: "orphan", marks: {} }] },
      {
        type: "ordered-list-item",
        parents: ["blockquote", "ordered-list-item"],
        spans: [{ text: "deep", marks: {} }],
      },
    ];
    const blocks = docToBlocks(toDoc(odd));
    expect(plainText(blocks)).toBe("orphan\ndeep");
    expect(blocks[0]).toEqual({ type: "unordered-list-item", parents: [], spans: [{ text: "orphan", marks: {} }] });
    expect(blocks[1].parents).toEqual(["blockquote"]);
  });

  it("normalizes like weft-core: line endings, placeholders, empty and equal runs", () => {
    const blocks: BodyBlock[] = [
      {
        type: "paragraph",
        parents: [],
        spans: [
          { text: "a\r\nb", marks: {} },
          { text: "", marks: { bold: true } },
          { text: "c\uFFFCd", marks: { italic: false } },
          { text: "x", marks: { bold: true } },
          { text: "y", marks: { bold: true, code: false } },
        ],
      },
    ];
    expect(normalizeBlocks(blocks)).toEqual([
      {
        type: "paragraph",
        parents: [],
        spans: [
          { text: "a\nbcd", marks: {} },
          { text: "xy", marks: { bold: true } },
        ],
      },
    ]);
    expect(normalizeBlocks([])).toEqual([{ type: "paragraph", parents: [], spans: [] }]);
  });

  it("decides plain or rich the way weft-core writes it", () => {
    expect(isPlainContent(plainBlocks("one\n\ntwo"))).toBe(true);
    expect(projectWrite(false, plainBlocks("one\ntwo"))).toEqual({ body: "one\ntwo", body_blocks: null });
    const bold: BodyBlock[] = [{ type: "paragraph", parents: [], spans: [{ text: "b", marks: { bold: true } }] }];
    expect(isPlainContent(bold)).toBe(false);
    expect(projectWrite(false, bold).body_blocks).toEqual(bold);
    // A rich body stays rich even when its formatting is all removed.
    expect(projectWrite(true, plainBlocks("b")).body_blocks).toEqual(plainBlocks("b"));
    // A hard line break needs a rich body.
    expect(
      isPlainContent([{ type: "paragraph", parents: [], spans: [{ text: "a\nb", marks: {} }] }])
    ).toBe(false);
  });

  it("reads a plain body as one paragraph per line", () => {
    const doc = toDoc(plainBlocks("first\n\nthird"));
    expect(doc.childCount).toBe(3);
    expect(docToPlain(doc)).toBe("first\n\nthird");
    expect(docToBlocks(doc)).toEqual(plainBlocks("first\n\nthird"));
  });
});
