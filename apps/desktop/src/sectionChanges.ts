import type {
  BlockFormat,
  ChangedRange,
  DiffEntry,
  FormatChange,
  InlineMarks,
  NodeId,
  ProjectedNode,
  ProjectedTree,
} from "./types/ipc";

/**
 * What a digest entry says about its section, for showing it in the section
 * itself (`FR-048`) and in words. The core works out what changed (`NFR-008`);
 * this only names it.
 */

/** One change to the section as a whole, in the facet's hue and in words. */
export interface SectionNote {
  key: "add" | "rename" | "move" | "rescued" | "cycle-resolved" | "edit";
  text: string;
}

export interface SectionChanges {
  notes: SectionNote[];
  /** Changed parts of the body, in offsets of its plain text. */
  ranges: ChangedRange[];
  /** The length of the body `ranges` are for. */
  bodyLength: number;
  /** The title is new. */
  title: boolean;
  /** The section's place in the outline is new. */
  place: boolean;
}

export function resolveNodeTitle(tree: ProjectedTree | null, nodeId: NodeId | null): string {
  if (!nodeId) return "Root";
  return tree?.nodes[nodeId]?.title ?? tree?.tombstones[nodeId]?.title ?? nodeId.slice(0, 8);
}

export function sectionChanges(
  entry: DiffEntry,
  node: ProjectedNode,
  tree: ProjectedTree | null
): SectionChanges {
  const changes: SectionChanges = {
    notes: [],
    ranges: [],
    bodyLength: node.body.length,
    title: false,
    place: false,
  };
  const added = entry.facets.includes("Add");
  if (added) {
    // All of it is new, whoever wrote which part.
    changes.notes.push({ key: "add", text: "New section" });
    changes.title = true;
    if (node.body) changes.ranges = [{ start: 0, end: node.body.length, kind: "text" }];
  }
  for (const facet of entry.facets) {
    if (typeof facet === "string") continue;
    if ("Rename" in facet) {
      changes.title = true;
      changes.notes.push({ key: "rename", text: `Renamed from “${facet.Rename.old_title}”` });
    } else if ("Move" in facet) {
      const from = facet.Move.old_path.join(" / ");
      const reordered = facet.Move.old_parent === facet.Move.new_parent;
      changes.place = true;
      changes.notes.push({
        key: "move",
        text: reordered ? "Reordered" : from ? `Moved from “${from}”` : "Moved from the top level",
      });
    } else if ("Rescued" in facet) {
      changes.place = true;
      changes.notes.push({
        key: "rescued",
        text: `Rescued from deleted “${resolveNodeTitle(tree, facet.Rescued.deleted_parent_id)}”`,
      });
    } else if ("CycleResolved" in facet) {
      changes.place = true;
      changes.notes.push({ key: "cycle-resolved", text: "Cycle resolved" });
    } else if (!added) {
      const { changed_ranges: ranges = [], body_length: length = node.body.length } = facet.Edit;
      changes.ranges = ranges;
      changes.bodyLength = length;
      // Edits that cancelled out leave nothing to point at.
      if (ranges.length === 0) changes.notes.push({ key: "edit", text: "Edited" });
    }
  }
  return changes;
}

/** The words for each kind of mark in the text. */
export const RANGE_WORDS: Record<ChangedRange["kind"], string> = {
  text: "New text",
  format: "Formatting",
  removed: "Text removed",
};

/** The kinds of mark in the text, always in the same order. */
export function rangeKinds(ranges: ChangedRange[]): ChangedRange["kind"][] {
  return (["text", "format", "removed"] as const).filter((kind) =>
    ranges.some((range) => range.kind === kind)
  );
}

const MARK_WORDS = [
  ["bold", "bold"],
  ["italic", "italic"],
  ["strike", "strikethrough"],
  ["code", "inline code"],
  ["link", "link"],
] as const;

function markWords(marks: InlineMarks): string {
  const words = MARK_WORDS.filter(([name]) => marks[name]).map(([, word]) => word);
  return words.length < 2 ? words.join("") : `${words.slice(0, -1).join(", ")} and ${words.at(-1)}`;
}

function blockWords(block: BlockFormat): string {
  const inHeader = block.parents.includes("table-header");
  const inCell = block.parents.includes("table-cell");
  const quoted = block.parents.includes("blockquote");
  const inList = block.parents.some(
    (parent) => parent === "unordered-list-item" || parent === "ordered-list-item"
  );
  if (block.type === "paragraph" && !inList && !quoted) {
    if (inHeader) return "Table header";
    if (inCell) return "Table cell";
    return "Paragraph";
  }
  if (block.type === "paragraph" && !inList) return quoted ? "Quote" : "Paragraph";
  const name =
    block.type === "heading"
      ? `Heading ${block.level ?? 1}`
      : block.type === "unordered-list-item"
        ? "Bulleted list"
        : block.type === "ordered-list-item"
          ? "Numbered list"
          : "Paragraph in a list";
  const withQuote = quoted ? `${name} in a quote` : name;
  return inHeader ? `${withQuote} in a table header` : inCell ? `${withQuote} in a table cell` : withQuote;
}

/** A formatting change in words: what happened, or what the block was and is now. */
export function describeFormatChange(change: FormatChange): string | { from: string; to: string } {
  if (change.block) {
    const from = blockWords(change.block.from);
    const to = blockWords(change.block.to);
    if (from !== to) return { from, to };
    const deeper = change.block.to.parents.length - change.block.from.parents.length;
    return deeper > 0 ? "Indented" : deeper < 0 ? "Outdented" : "List style changed";
  }
  const { added, removed } = change;
  const newTarget = Boolean(added.link && removed.link);
  const gained = markWords(newTarget ? { ...added, link: undefined } : added);
  const lost = markWords(newTarget ? { ...removed, link: undefined } : removed);
  const text = [gained && `${gained} added`, lost && `${lost} removed`, newTarget && "link changed"]
    .filter(Boolean)
    .join(", ");
  return text.charAt(0).toUpperCase() + text.slice(1);
}
