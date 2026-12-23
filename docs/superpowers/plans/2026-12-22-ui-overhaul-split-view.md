# Weft UI Overhaul & Split View Implementation Plan

> **For agentic workers:** Work phase by phase on `ui-overhaul-split-view`. Each phase is one verified commit that also updates the docs it affects.

**Goal:** Give Weft one coherent design system and a quieter shell, then let people read, edit and review up to four outlines side by side.

**Architecture:** The shell stays a strict presentation layer (`NFR-008`). One small IPC command, `get_document_view`, returns the outline, digest and checkpoint baseline of any document, so several can be shown at once without changing which one the backend calls active. In the frontend, a pure split-tree module owns layout, each pane owns its view state, and documents stay shared between panes.

**Baseline:** `main` at `60e5d90`; `114` Vitest tests and `tsc --noEmit` pass. The frozen Stage 6 code baseline (`55b2468`) stays as recorded until the user records a new one.

**Direction authority:** user brief of `2026-12-22` (UI overhaul and split view), `PRODUCT.md`, `DESIGN.md`.

---

## 1. What Weft is, and what that rules out

People open Weft to write in an outline, and to find out what changed while they were away. Everything else (sharing, sync, settings) supports those two. So the page and the digest carry the visual weight; chrome does not. The identity stays: graphite on paper, colour only as thread.

Two constraints shape every choice:

- **Study fairness** (`FR-031`, `NFR-012`): `Review` and `SilentMerge` keep identical editing, navigation and sync. Only the digest, unreviewed badges and provenance pips differ.
- **Existing behaviour is kept.** Where a control moves, its accessible name and shortcut stay.

## 2. Audit

| Area | Finding | Principle | Change |
|---|---|---|---|
| Top-left | Logo and app name hold the strongest position and do nothing | Hierarchy | Remove; sidebar toggle and Back / Forward go there |
| Title bar | A full row for a title the breadcrumb repeats, plus LAN Sync, Settings, Go live | Redundancy | Remove the row; each pane header carries its own title path and live state |
| Bottom-left | Listen address and "Manual LAN" are diagnostics, shown all the time | Signal vs noise | Moved to LAN Sync and Settings; the profile and Settings go there |
| Sidebar | Frequent actions are small icons in a section header; it cannot be collapsed | Fitts, discoverability | Labelled action rows; collapses to an icon rail with tooltips |
| Outline | Indents and leaf spacers cut titles off early | Readability | Tighter indent, same guides |
| Editor | Structure toolbar and formatting toolbar compete with the title and text | Focus | One quiet structure row; formatting stays with the text |
| Checkpoint | A heavy card, always open, under every section | Proportion | A single line that grows when used |
| Digest | The unreviewed count appears three times; a 48px empty rail when collapsed | Redundancy | One count; the toggle lives in the pane header |
| Type | Nine sizes, down to 9px | Legibility | Seven steps, nothing under 11px |
| Geometry | Radii of 5, 9, 10, 12, 13, 14 and 16px; one-off gaps | Consistency | Four radii plus full; one spacing scale |
| Contrast | `--ink-faint` (2.5:1) is used for some text | WCAG 1.4.3 | Faint ink is for marks only |
| Layers | Bare z-index numbers | Maintainability | Named layers |

## 3. Split view

### 3.1 Terms

A **document** is an outline; its rows are **sections**. A **pane** shows one document at one section. Both a document and a section can be opened in a new pane, so two panes may show the same document in different places.

### 3.2 Layout model

A binary split tree: a leaf is a pane, a branch has a direction, a ratio and two children. It covers one, two, three and four panes in every arrangement, including nested ones, with one resize rule. It lives in a pure module (`src/panes/layout.ts`) with no React in it.

Panes are rendered as **flat siblings positioned from the tree**, not as nested elements. Restructuring the tree therefore never remounts an editor: undo history, selection, scroll position and pending saves survive splitting, moving and closing.

### 3.3 State ownership

| State | Owner |
|---|---|
| Outline content, digest, checkpoint baseline | Document (shared by every pane that shows it) |
| Section, expansion, scroll, history, digest open, digest filter | Pane |
| Digest width, sidebar width | Workspace (one value for all panes) |
| Sidebar outline, find, presence, section shortcuts | Follow the focused pane |

The layout and each pane's document, section and expansion are kept in local storage, like panel widths and pins. Documents that no longer exist are dropped on load.

### 3.4 Resizing

Dividers and the digest handle write styles directly during a drag and commit to React once on release. All digests read one CSS variable set on their common ancestor, so they resize together without re-rendering. A pane too narrow for editor and digest side by side shows the digest as an overlay instead of squeezing the text.

### 3.5 Dragging

Pointer events, not HTML5 drag and drop, which cannot style its drag image reliably in WebView2 and WKWebView. Positions are written once per frame through refs; React renders only when a drag starts and ends. One indicator element moves between regions, so it slides. Escape, losing the pointer, or dropping outside restores everything.

### 3.6 Keyboard and menus

Everything dragging can do is also in menus and shortcuts: **Open in Split View** on documents and sections; split, move and close in each pane's menu. Layout changes are announced in a polite live region.

## 4. Phases

1. Baseline and plan (this note).
2. Design system: tokens, scales, layers, contrast; stylesheet moved onto them.
3. Shell and navigation: sidebar, rail, pane header, window controls, macOS insets.
4. Component refinement across the app.
5. Split view: IPC, layout module, panes, persistence, live sync for several documents.
6. Dragging, context menus and keyboard.
7. Tests, docs, final review.

## 5. Checks

Every phase: `pnpm --dir apps/desktop typecheck`, `test`, and a look at the running app in light and dark. Phase 5 adds `cargo fmt --check`, `clippy -D warnings` and `cargo test --locked`. The end adds `build`.
