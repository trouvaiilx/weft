# Weft Stage 6e (Section Body Editor & Native Rich Text) Implementation Plan

> **For agentic workers:** Implement task by task on `stage-6e-prosemirror-editor`. Steps use checkbox (`- [ ]`) syntax for tracking. Every commit updates the docs its change affects, in that same commit.

**Goal:** Replace the section body `<textarea>` with a TipTap editor built on ProseMirror (Phase A), then let people format section bodies with native Automerge rich text: marks and block markers stored in the body's Automerge `Text`, synced, converged and reviewed like any other edit (Phase C).

**Architecture:** Phase A is frontend only: a `BodyEditor` component wraps TipTap with a plain schema (one paragraph per line) and keeps the existing `edit_node_body` IPC, per-node edit queue and auto-commit path. Phase C adds a rich body model to `weft-core` (`BodyBlock`, `InlineSpan`, `InlineMarks`; reads with `spans()` / `spans_at()`, writes with `update_text()` while a body is plain and `update_spans()` once it is formatted), a plain-text projection that keeps `ProjectedNode.body` meaningful for find, excerpts and evaluation, a `formatting_changed` flag on the `Edit` facet, one new IPC command (`edit_node_body_blocks`), and the rich TipTap schema, toolbar and link handling in the desktop app. `weft-sync`, the `/weft/v1` protocol and the `.weft` archive format do not change. Decisions are recorded in [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]].

**Tech Stack:** Stage 6d stack plus `@tiptap/core`, `@tiptap/react`, `@tiptap/pm`, `@tiptap/starter-kit` and `@tiptap/extensions` `3.35.3` (MIT, ProseMirror inside `@tiptap/pm`), `@tauri-apps/plugin-opener` `2.7.3` and `tauri-plugin-opener` `2.7.3` (MIT OR Apache-2.0). `Cargo.lock` and `apps/desktop/pnpm-lock.yaml` change only by these packages and their transitive dependencies (`NFR-011`). `automerge` stays `0.12.0`.

**Spec & Direction Authority:** user decisions of `2026-12-21` (recorded in [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] and as a dated amendment in [[2026-12-09-weft-design]] and [[Scope-and-Boundaries]]), [[Functional-Requirements]] (`FR-006` amended, `FR-035`, `FR-036`), [[Use-Case-Catalogue]] (`UC-005` amended, `UC-040`..`UC-042`), [[Acceptance-Criteria]] (`AC-006` amended, `AC-048`..`AC-051`), `DESIGN.md`, `.impeccable/design.json`.

---

## Decisions (user, `2026-12-21`)

1. **Stage 6e on its own branch** (`stage-6e-prosemirror-editor`, cut from `main` at `bf4cb04`), with this plan, ADR-0010, `WBS-5.7`, `M7a.2`, `RISK-14` and `TEST-054`..`TEST-059`. The frozen Stage 6 baseline is re-recorded when it lands.
2. **Two phases in one stage:** Phase A (TipTap over plain bodies) lands first as a working, tested checkpoint; Phase C (native rich text) follows.
3. **Only the section body** moves to TipTap. The section title stays a single-line input and the rationale note stays a textarea.
4. **Formats:** bold, italic, strikethrough, inline code and links (inline marks); paragraphs, headings 1–3, bulleted and numbered lists with nesting, and quotes (blocks). Links open in the system browser.
5. **Review:** a formatting change is part of `edit`. The digest keeps its five categories (`add`, `delete`, `rename`, `edit`, `move`); an `Edit` entry carries a "Formatting changed" facet when formatting of surviving text changed. Excerpts stay plain text.
6. **Scope change recorded as a dated amendment:** rich text reverses a non-goal of the approved spec (§2.2). The spec, [[Scope-and-Boundaries]], `ASM-03`, [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]] and `RISK-07` gain an amendment dated `2026-12-21`; the original wording stays visible, marked as superseded.
7. Commit per task, no `Co-Authored-By` trailer, nothing pushed or merged until the user says so. Stage 7 starts only after the user says the product is polished.

## Global Constraints

- `cargo tree -p weft-core --locked` stays free of `tauri`, `tokio`, `tungstenite`, `mdns-sd` (`NFR-008`). The rich body model lives in `weft-core`; the frontend never holds an Automerge document.
- Errors and logs never include titles, body text, link targets or rationale notes (`NFR-010`).
- Plain bodies stay byte-for-byte plain until someone formats them: no migration, no background rewrite, no edit appears in anyone's digest just because the app was upgraded.
- `ProjectedNode.body` stays a plain `String` for every node (find, excerpts, `weft-eval`, tombstones).
- [[Evaluation-Results]] stays `Pending Stage 7 Execution`; `spikes/` untouched.
- Downloads are limited to the npm and crates.io packages named in **Tech Stack**.

---

### Task 1: Plan, scope amendment, requirements, ADR-0010 and planning docs

**Files:** this plan, `docs/superpowers/specs/2026-12-09-weft-design.md`, `docs/00-project/{Scope-and-Boundaries,Open-Questions-and-Assumptions,Project-Glossary,Documentation-Conventions,Change-Log}.md`, `docs/01-research/{Source-Register,Literature-Review}.md`, `docs/02-requirements/*`, `docs/03-planning/*`, `docs/04-architecture/Architecture-Decisions/ADR-0010-Section-Body-Editor-and-Native-Rich-Text.md`, `docs/04-architecture/{Architecture-Overview,Architecture-Decisions/ADR-0002-Flat-Node-Map-and-Fractional-Indexing}.md`, `docs/05-quality-and-evaluation/Test-Strategy.md`, `docs/00-Home.md`, `docs/06-implementation/{Development-Log,Known-Limitations}.md`, `PRODUCT.md`.

- [x] Dated scope amendment in the spec, [[Scope-and-Boundaries]], `ASM-03`, [[Requirements-Overview]] exclusions, [[Definition-of-Done]], [[Milestones-and-Roadmap]] exclusions, `RISK-07`, [[Architecture-Overview]] and `PRODUCT.md` non-goals.
- [x] Amend `FR-006`, `UC-005`, `AC-006`; add `FR-035`, `FR-036`, `UC-040`..`UC-042`, `AC-048`..`AC-051`; update counts in [[Requirements-Overview]], [[Requirements-Traceability-Matrix]], [[Use-Case-Diagram]].
- [x] Author [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]; amendment note in ADR-0002.
- [x] Add `WBS-5.7`, `M7a.2`, `RISK-14`, planned `TEST-054`..`TEST-059`, `SRC-29`..`SRC-33`, glossary terms.
- [x] Open the Stage 6e section in [[Development-Log]]; add the planned limits to [[Known-Limitations]].

### Task 2: Phase A — TipTap body editor over plain text

**Files:** `apps/desktop/package.json`, `apps/desktop/pnpm-lock.yaml`, `apps/desktop/src/components/{BodyEditor.tsx,NodeEditor.tsx,FindBar.tsx,ContextMenu.tsx,textEditMenu.ts}`, `apps/desktop/src/{bodyEditorRegistry.ts,plainBody.ts}`, `apps/desktop/src/styles/app.css`, `apps/desktop/src/__tests__/*`, `apps/desktop/vitest.config.ts` (jsdom shims), [[Component-Design]] §5, `DESIGN.md`, `.impeccable/design.json`.

- [x] Add the TipTap packages at `3.35.3`; `pnpm install` updates the lockfile.
- [x] `BodyEditor`: TipTap with a plain schema (`doc > paragraph+`, no marks), undo/redo history, placeholder, `id="node-body-editor"`, `role="textbox"`, `aria-multiline`, `aria-label`. One paragraph per line: the body string splits on `\n` into paragraphs and joins back with `\n`, lossless for every string.
- [x] Remote body changes apply as one minimal ProseMirror replace step (`Fragment.findDiffStart` / `findDiffEnd`), not added to undo history, so the caret survives; local edits still flow through `onEditBody` and the per-node serialized queue.
- [x] Paste inserts plain text (one paragraph per line).
- [x] Find: highlights become ProseMirror decorations; a single-line editor selection seeds the query; closing find selects the match in the editor. `FindHighlights` mirror stays for the title input only.
- [x] Right-click menu: Undo, Redo, Cut, Copy, Paste and Select all work on the editor through its commands.
- [x] Styles: the editor keeps the body typography (reading font, size, relaxed spacing, grows with content, focus ring).
- [x] Vitest: jsdom shims for ProseMirror layout calls; body tests drive the editor; new tests for remote updates keeping the caret, find decorations and the context menu (`TEST-054`).

### Task 3: Phase C — rich body model in `weft-core`

**Files:** `crates/weft-core/src/{types,rich_text,document,service,projection,lib}.rs`, `crates/weft-core/tests/rich_text_tests.rs`, [[Data-Model]], [[Component-Design]] §2, [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]].

- [x] Failing tests first: blocks round trip through `spans()`; plain stays plain for unformatted writes; first formatted write converts; validation (types, heading level, parents depth, link schemes, `U+FFFC` stripped, `\r\n`); plain projection; `edit_node_body` refuses a rich body; reload from bytes; concurrent formatting and text edits converge.
- [x] `BodyBlock`, `BlockType`, `ParentKind`, `InlineSpan`, `InlineMarks` in `types.rs`; `ProjectedNode.body_blocks: Option<Vec<BodyBlock>>`.
- [x] `rich_text.rs`: read (spans → blocks, implicit first paragraph, `\n` as hard break), plain projection, validation, write (`update_text` for plain-only content on a plain body, else `update_spans` with `bold`/`italic`/`strike`/`code` expanding after and `link` not expanding).
- [x] `WeftDocument::edit_node_body_blocks`, `WeftService::edit_node_body_blocks` (same debounce/commit path as `edit_node_body`).

### Task 4: Phase C — formatting in the review digest and evaluation

**Files:** `crates/weft-core/src/{types,diff}.rs`, `crates/weft-core/tests/semantic_diff_tests.rs`, `crates/weft-eval/src/{diff_accuracy,invariants,workload}.rs`, `crates/weft-eval/tests/{diff_accuracy_eval,convergence_proptest}.rs`, [[Review-and-Semantic-Diff-Design]], [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], [[Diff-Accuracy-Evaluation]], [[Correctness-Evaluation]].

- [x] `SemanticFacet::Edit` gains `formatting_changed: bool` (`#[serde(default)]`): true when some text present both before and after (character diff of the plain projections) has different marks or a different enclosing block.
- [x] Ops on block marker objects are traced to their node (actors, `subsequent_body_touched`).
- [x] Corpus Category H (`SC-H01`..`SC-H05`): bold a word; turn a paragraph into a heading and indent a list item; text edit plus formatting in one window; concurrent formatting by two peers; first formatting of a plain body. Scored on the unchanged five labels plus a `formatting_changed` auxiliary oracle.
- [x] Convergence proptest gains formatting actions; invariants compare `body_blocks` across replicas.

### Task 5: Phase C — IPC, rich editor, toolbar and links

**Files:** `apps/desktop/src-tauri/{Cargo.toml,capabilities/default.json,src/commands.rs,src/lib.rs,tests/ipc_smoke_tests.rs}`, `Cargo.lock`, `apps/desktop/package.json`, `apps/desktop/pnpm-lock.yaml`, `apps/desktop/src/{App.tsx,richText.ts,links.ts,api/weftClient.ts,api/previewMock.ts,types/ipc.ts}`, `apps/desktop/src/components/{BodyEditor.tsx,FormatToolbar.tsx,LinkEditor.tsx,NodeEditor.tsx,ReviewDigestPanel.tsx}`, `apps/desktop/src/styles/app.css`, `apps/desktop/src/__tests__/*`.

- [x] `edit_node_body_blocks` command (cancels the debounce timer like `edit_node_body`), `weftClient.editNodeBodyBlocks`, `previewMock` formatted sample sections, IPC types.
- [x] `richText.ts`: blocks ↔ ProseMirror JSON (lists and quotes nest by `parents`), plain projection and offset mapping identical to `weft-core`; round-trip tests.
- [x] Rich `BodyEditor` schema (StarterKit without code blocks, rules, underline; `Link` with `autolink: false`, `openOnClick: false`); edits sent as block lists through the per-node queue.
- [x] `FormatToolbar`: block style (Paragraph, Heading 1–3), bold, italic, strikethrough, code, link, bulleted list, numbered list, quote, indent, outdent; `aria-pressed`; keyboard shortcuts listed in tooltips.
- [x] `LinkEditor` popover (`Mod+K`): `http`, `https` and `mailto` only; Remove link. Ctrl/Cmd+click opens through `tauri-plugin-opener` (`opener:allow-open-url` scoped to `http://*`, `https://*`, `mailto:*`); the browser preview uses `window.open` with `noopener`.
- [x] Review card shows "Formatting changed" on `Edit` entries.

### Task 6: As-built docs, gates, browser verification and new baseline

- [ ] [[Component-Design]], [[Architecture-Overview]], [[System-Context]], `DESIGN.md`, `PRODUCT.md`, `.impeccable/*`, `README.md` describe the built editor.
- [ ] All Rust, frontend, boundary, bench smoke, Impeccable and 21st `check` gates; browser preview verification with screenshots.
- [ ] Record the final code commit as the new frozen Stage 6 code baseline in [[Development-Log]], [[00-Home]] and [[Change-Log]], replacing `7a6ef26`.
