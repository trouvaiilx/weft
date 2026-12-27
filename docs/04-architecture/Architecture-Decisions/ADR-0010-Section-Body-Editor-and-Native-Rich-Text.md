---
title: "ADR-0010: Section Body Editor (TipTap on ProseMirror) and Native Automerge Rich Text"
status: Proposed
created: 2026-12-21
updated: 2026-12-27
tags:
  - weft
  - stage-6
  - stage-6e
  - architecture
  - adr
  - editor
  - rich-text
related:
  - "[[ADR-0001-Template]]"
  - "[[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]"
  - "[[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]"
  - "[[ADR-0008-LAN-Transport-and-Frontend-Stack]]"
  - "[[Functional-Requirements]]"
  - "[[Use-Case-Catalogue]]"
  - "[[Acceptance-Criteria]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Component-Design]]"
  - "[[Data-Model]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Synchronization-Design]]"
  - "[[Known-Limitations]]"
  - "[[Source-Register]]"
  - "[[2026-12-09-weft-design]]"
  - "[[2026-12-21-stage-6e-prosemirror-editor]]"
---

# ADR-0010: Section Body Editor (TipTap on ProseMirror) and Native Automerge Rich Text

## Status

`Proposed` — User decisions of `2026-12-21` for Stage 6e ([[2026-12-21-stage-6e-prosemirror-editor]]); realizes the amended `FR-006` and the new `FR-035` and `FR-036` ([[Functional-Requirements]]). Reverses the rich-text non-goal of the approved spec through a dated amendment ([[2026-12-09-weft-design]] §2.2, [[Scope-and-Boundaries]]).

---

## Context & Problem

Through Stage 6d a section body was a plain `<textarea>` bound to a plain Automerge `Text` (`body`, [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]). Three things followed from the textarea:

1. **Find highlights were a workaround.** Text inside a textarea cannot be marked up, so `FieldHighlights` painted a transparent copy of the text behind the field and kept its scroll in step.
2. **Remote edits replaced the whole value.** A synced change could only be shown by setting a new `value`, which loses the caret and the undo history if it lands while the user is in the field (the editor avoided this by ignoring remote changes while a local edit was pending).
3. **No formatting.** Rich text was a non-goal of the approved spec (§2.2), so headings, lists and emphasis had to be faked with characters.

The user decided on `2026-12-21` to move the body to TipTap (a ProseMirror toolkit) and then to add real formatting, stored natively in Automerge so it syncs, converges and is reviewed like any other edit. The questions were: which editor stack; where the CRDT lives; how formatting is stored; what happens to the existing plain bodies, the sample documents and the evaluation corpus; how find, excerpts and logs keep working on formatted text; how formatting appears in review; and how links can be opened safely from a desktop webview.

---

## Decision Drivers

- **Core/UI separation (`NFR-008`, `AC-040`):** `weft-core` owns the document and every rule about it; the frontend never holds an Automerge document or duplicates CRDT logic.
- **Convergence (`NFR-001`, `FR-021`):** concurrent text and formatting edits on any replica must converge to the same projected body.
- **Review fidelity (`FR-027`, `NFR-006`):** reviewers must learn that formatting changed without the diff taxonomy, the five-category corpus or the F1 scoring changing meaning.
- **No upgrade churn:** existing documents, the `samples/` file and the Stage 5 corpus must not change, and opening a document in the new build must write nothing.
- **Privacy (`NFR-010`):** body text and link targets never reach errors or logs.
- **Desktop safety:** a link in a body must never navigate the app's own webview or open a non-web scheme.
- **Reproducibility (`NFR-011`):** new dependencies are pinned in the lockfiles.

---

## Alternatives Considered

### Editor stack

- **Option E1: Keep the textarea.** No formatting, and the find and remote-edit workarounds stay. Rejected by the user.
- **Option E2: Raw ProseMirror.** Same engine, but schema wiring, input rules, keymaps, the React bridge and list commands would all be written by hand. Rejected in favour of E3.
- **Option E3: TipTap `3.35.3` on ProseMirror (Chosen).** TipTap wraps ProseMirror (`[SRC-30]`, `[SRC-29]`), ships the needed nodes and marks as MIT extensions, and exposes the underlying ProseMirror state, so decorations, minimal replace steps and position mapping stay available.

### Where the CRDT lives

- **Option C1: Automerge in the webview (an `automerge-prosemirror`-style binding).** The editor would apply Automerge patches directly. This moves the document into the frontend, duplicates the Rust model and breaks `NFR-008`. Rejected.
- **Option C2: Rust owns the document; the editor exchanges whole block lists (Chosen).** The frontend sends the complete body as a list of blocks after each edit; `weft-core` writes it with Automerge's own diffing (`update_text` / `update_spans`), which produces character-level operations, so merges stay character-level exactly as with the textarea's whole-string `update_text`.

### How formatting is stored

- **Option S1: Markdown source in the plain `Text`.** No model change, but excerpts show markup, and a Markdown round trip that normalizes a body rewrites it, creating edits nobody made. Rejected.
- **Option S2: ProseMirror JSON in nested Automerge maps and lists.** Loses character-level merging of text. Rejected.
- **Option S3: Native Automerge rich text: marks plus block markers in the same `Text` (Chosen).** Automerge `0.12.0` provides `mark`, `split_block`, `spans`, `spans_at` and `update_spans` (`[SRC-31]`); inline formatting follows the Peritext model of mark expansion (`[SRC-32]`).

### How formatting appears in review

- **Option R1: A sixth `format` category.** Changes the taxonomy in [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], the corpus labels and F1. Rejected.
- **Option R2: Not shown.** Formatting changes would merge silently, against the review-oriented goal. Rejected.
- **Option R3: Part of `edit`, with a "Formatting changed" facet (Chosen).**

---

## Decision

### 1. Editor (Phase A, `FR-006`, `UC-005`)

- Only the section body uses TipTap. The section title stays an `<input>` and the rationale note a `<textarea>`.
- Packages: `@tiptap/core`, `@tiptap/react`, `@tiptap/pm`, `@tiptap/starter-kit`, `@tiptap/extensions`, all `3.35.3`; since `2026-12-26` also `@tiptap/extension-table` `3.35.3` (§8).
- Phase A uses a plain schema (`doc > paragraph+`, no marks): a body string splits on `\n` into paragraphs and joins back with `\n`, which is lossless for every string. The `edit_node_body` IPC, the per-node serialized edit queue and the `700` ms auto-commit reconciliation are unchanged.
- **Remote edits:** when the projected body changes and no local edit is pending, the editor computes the changed range with `Fragment.findDiffStart` / `findDiffEnd` and applies one replace step marked `addToHistory: false`. The caret maps through it and the user's undo history is kept.
- **Find:** matches are ProseMirror decorations over the same plain-text offsets `find.ts` computes; a plain offset maps to a document position by walking the text in projection order (§4).
- **Accessibility:** the editable element keeps `id="node-body-editor"` and gets `role="textbox"`, `aria-multiline="true"` and an accessible name. Tab moves focus except inside a list, where it indents (Shift+Tab outdents).

### 2. Storage (Phase C, `FR-035`)

The `body` field stays one `ObjType::Text` per node. A body is in one of two forms:

- **Plain body** (every body created before Stage 6e, and any body nobody has formatted): contains no block marker; `\n` separates paragraphs. Unchanged from ADR-0002.
- **Rich body:** every block starts with an Automerge block marker, a map embedded in the text holding `type`, `parents` and `attrs` (the convention Automerge's own block tests use, `[SRC-31]`):

| Key | Values |
|---|---|
| `type` | `paragraph`, `heading`, `unordered-list-item`, `ordered-list-item` |
| `parents` | list of `unordered-list-item`, `ordered-list-item`, `blockquote`, `table-cell`, `table-header`, outermost first; at most `6` entries |
| `attrs` | `{ "level": 1..3 }` for `heading`; `{ "starts": "table" \| "row" \| "cell" }` for the first block of a table cell (§8); empty otherwise |

  - A list item is a block of type `*-list-item`; its continuation paragraphs and nested items carry that type in `parents`. A quote is a `blockquote` entry in `parents`. Adjacent blocks with equal `parents` prefixes share one container, so two separate adjacent lists or quotes merge.
  - Inline marks: `bold`, `italic`, `strike`, `code` (value `true`) and `link` (value: the target URL). `bold`, `italic`, `strike` and `code` expand after (text typed at the end of the span takes the mark); `link` does not expand, following Peritext (`[SRC-32]`) and matching the editor's mark settings.
  - Inside a rich block, `\n` is a hard line break.
  - Text before the first block marker forms an implicit paragraph; a marker with an unknown `type` reads as a paragraph; unknown `parents` entries are dropped.

### 3. Writing: plain until formatted (`FR-035`, `AC-049`)

`WeftDocument::edit_node_body_blocks(node_id, blocks)` (and `WeftService::edit_node_body_blocks`, which uses the same debounce and commit path as `edit_node_body`):

1. **Validates:** allowed types and parents, heading level `1..=3`, at most `6` parents, link targets with scheme `http`, `https` or `mailto` and at most `2,048` characters; strips `U+FFFC` from text and normalizes `\r\n` to `\n`. A violation is `WeftError::InvalidOperation` and writes nothing.
2. **Plain body and plain content** (every block is a top-level `paragraph` without marks or line breaks): writes the `\n`-joined text with `update_text`. The body stays plain, so unformatted editing produces exactly the operations it did before Stage 6e.
3. **Otherwise:** writes the full block list with `update_spans`. The first such write converts a plain body: its `\n` characters become block markers, in one change attributed to the author who applied the formatting. A rich body never converts back.
4. Writing content equal to the current projection commits nothing.

`WeftDocument::edit_node_body(&str)` keeps its meaning for plain bodies and returns `InvalidOperation` on a rich body, so formatting is never dropped by a plain write.

### 4. Reading and the plain projection (`FR-035`, `FR-003`)

- `ProjectedNode.body: String` stays the plain text of every node: for a rich body, block texts joined by `\n` (hard breaks stay `\n`). Find, digest excerpts, `weft-eval` and tombstones use it, so their behaviour on plain bodies is unchanged.
- `ProjectedNode.body_blocks: Option<Vec<BodyBlock>>` is `None` for a plain body and holds the block list for a rich body. A body is read as rich only when its text contains `U+FFFC` and `spans()` reports a block marker, so a plain body containing a literal `U+FFFC` stays plain.
- The frontend's offset mapping (`richText.ts`) mirrors this projection exactly; shared fixtures test both sides.
- *As built (Task 5):* the shared fixtures are `crates/weft-core/tests/fixtures/rich_text_fixtures.json`, read by `rich_text_tests.rs` (through Automerge and back, after save and reload) and by `rich_text.test.ts` (through ProseMirror and back, with every plain offset mapped to its character). Blocks whose containers ProseMirror cannot rebuild exactly (a paragraph whose list item parent is not open, a list item two levels deep with none above it) keep their text and order and lose only that nesting, so the plain projection never changes.

### 5. Review (`FR-036`, `UC-042`, `AC-051`)

- `SemanticFacet::Edit` gains `formatting_changed: bool` (`#[serde(default)]`, so older digests deserialize). The five categories, the corpus labels and F1 are unchanged.
- **Definition:** `formatting_changed` is true when some character present both before and after has different marks or a different enclosing block (`type`, `level`, `parents`). *As built (Task 4):* "present both before and after" means the same Automerge text element at `last_seen_heads` (or the node's creation change) and `target_heads`, matched by element id rather than by a character diff of the plain projections, so moved or repeated text is never mistaken for the same character. A `\n` that separates paragraphs in a plain body differs from a `\n` line break inside a rich block. Typing new formatted text, or deleting formatted text, is a text edit only; bolding a word, turning a paragraph into a heading or indenting a list item is a formatting change. An empty block whose type changes carries no character and is not detected.
- **Tracing:** operations on block marker objects are attributed to the node that owns the body (actors, compound-conflict counting, `subsequent_body_touched`), like operations on the body itself.
- Excerpts stay plain text. The review card shows a "Formatting changed" label on such entries.
- **Amendment (`2026-12-22`):** at the user's request the label is followed by what changed. The comparison by element id that sets the flag also yields each formatting change (`format_changes`) and where the body changed (`changed_ranges`), computed in `weft-core` and only displayed by the app. The definition of the flag, the five categories, attribution and the corpus are unchanged ([[Review-and-Semantic-Diff-Design]] §2.5).

### 6. Links (`FR-035`, `UC-041`, `AC-050`)

- A plain click places the caret. Ctrl+click (Cmd+click on macOS), or the link popover's Open button, opens the target in the system browser through `tauri-plugin-opener` `2.7.3` (`openUrl`, `[SRC-33]`). The capability grants `opener:allow-open-url` scoped to `http://*`, `https://*` and `mailto:*` only. The browser preview uses `window.open(url, "_blank", "noopener,noreferrer")`.
- The link popover (`Mod+K`) accepts only `http`, `https` and `mailto`; `weft-core` validates the same rule (§3).
- *As built (Task 5):* the link editor is a non-modal dialog under the toolbar. With nothing selected it inserts the address as linked text. The editor's schema applies the same rule, so HTML pasted or inserted with any other link keeps the text without the link. Links render with `rel="noopener noreferrer nofollow"` and no `target`, and every click on one is kept from navigating the app window.

### 7. Compatibility

- Sync, the `/weft/v1` protocol and the `.weft` archive format are unchanged: rich bodies are ordinary Automerge operations.
- A build older than Stage 6e shows block markers as `U+FFFC` and, on its next edit of that body, would replace the text through `update_text` and remove the markers. Every collaborator on a document must run Stage 6e or later once anyone formats it ([[Known-Limitations]]).
- The same holds for tables and Weft `0.4.0` or older: it reads each cell as paragraphs, and an edit of that section there takes the table away for everyone (§8).

### 8. Tables (`2026-12-26`, reworked `2026-12-27`, `FR-035`, `UC-040`)

Tables were contributed by a teammate and reworked before the first release that has them.

- **Storage:** a block in a table has `table-cell` or `table-header` as its outermost parent, and nothing else says that it is in a table. The first block of each cell also says what starts there, in `attrs.starts`: a `table` (its first cell), a `row` (the first cell of a further row) or a `cell`. Further blocks of the same cell have no `starts`. A cell can hold everything a section can, except another table.
- **Why this form:** every cell is ordinary blocks in the one `Text`, so typing, formatting, attribution, review and merging work in a cell as they do elsewhere. Rows and cells carry no numbers, which two people adding rows at once would both use. The first design kept four nested parents (`table`, `table-row`, `table-cell` or `table-header`) and two flags; it used three of the six levels for each cell, joined two tables that stand next to each other, and could store tables that the editor cannot show.
- **Where a table can stand:** only at the top level of a section, never in a list, a quote or another table. `weft-core` refuses a cell inside another container (`InvalidOperation`) and writes nothing.
- **Settling:** after a merge a table may lack its first cell, or a cell its first block. `weft-core` reads such a body by one rule (`settle_cells`): a cell after other text starts a table, and a block that continues a cell takes that cell's kind. Every replica applies it to the same text, so all of them see the same table.
- **Uneven rows:** one person adding a row while another adds a column leaves a row with fewer cells. They are stored as they are; the editor shows the missing ones as empty cells and writes them only when someone types in them or after them.
- **Not stored:** merged cells, column widths and alignment. Pasted merged cells are split, so that every value stays under its own column.
- **Editor:** `tables.ts` puts tables on TipTap's table extension (`prosemirror-tables`). `Tab` and `Shift+Tab` go from cell to cell and indent in a list, and `Tab` in the last cell adds a row. A gap cursor makes the places before, after and between tables reachable by keyboard and mouse.
- **Plain projection and review** are unchanged: each block in a cell is a line. Making text a table cell, or a cell a header, is a formatting change (§5).

---

## Consequences

- **Positive:**
  - Formatting syncs, converges and is attributed through the same Automerge history as text; nothing new crosses the LAN protocol.
  - Old documents, the sample file and the Stage 5 corpus are untouched until someone formats a body.
  - Find, excerpts and the evaluation keep working on plain text; remote edits no longer disturb the caret.
- **Negative / Costs:**
  - The scope of the approved spec grows (dated amendment), and so do the frontend bundle and the dependency list.
  - Formatted bodies cannot be edited by pre-6e builds without losing formatting.
  - Adjacent separate lists or quotes merge, and concurrent block splits can leave an extra empty block; both converge identically on every replica.
  - `formatting_changed` misses type changes of empty blocks.
- **Risks & Mitigations:**
  - *Scope growth destabilizes the frozen baseline before Stage 7* (`RISK-14`): two phases with a tested checkpoint, plain-until-formatted writes, and the full gate set before the baseline is re-recorded.

---

## Verification Plan

- Phase A editor behaviour in Vitest: typing, paste, remote updates keeping the caret, find decorations, context menu (`TEST-054`).
- `crates/weft-core/tests/rich_text_tests.rs`, and `table_tests.rs` for §8: round trips, plain-until-formatted, validation, projection, refusal of plain writes on rich bodies, reload, convergence (`TEST-055`).
- Convergence proptest with formatting actions; invariants compare `body_blocks` (`TEST-056`).
- `semantic_diff_tests.rs` and corpus Category H (`TEST-057`).
- `richText.ts` round-trip tests, rich editor and toolbar Vitest, IPC smoke for `edit_node_body_blocks` (`TEST-058`).
- Link scheme validation in core and UI, opener call and capability scope (`TEST-059`).
