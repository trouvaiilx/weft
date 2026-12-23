---
title: "ADR-0012: Split View Panes in the Desktop Shell"
status: Proposed
created: 2026-12-22
updated: 2026-12-22
tags:
  - weft
  - stage-6
  - architecture
  - adr
  - frontend
  - split-view
related:
  - "[[ADR-0001-Template]]"
  - "[[ADR-0008-LAN-Transport-and-Frontend-Stack]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[Functional-Requirements]]"
  - "[[Component-Design]]"
  - "[[2026-12-22-ui-overhaul-split-view]]"
---

# ADR-0012: Split View Panes in the Desktop Shell

## Status

`Proposed` — part of the interface overhaul of `2026-12-22` ([[2026-12-22-ui-overhaul-split-view]]); realizes `FR-047` ([[Functional-Requirements]]).

---

## Context & Problem

The shell showed one document at a time. The backend's single `active_doc_id` decided what was on screen, and one React component held one selection, one expansion set, one history and one review digest. Comparing two sections, or reading one document while writing in another, meant switching back and forth.

Split view needs up to four views on screen, each with its own place and its own digest, without:

1. moving any CRDT, ordering or diff logic into JavaScript (`NFR-008`);
2. making `Review` and `SilentMerge` differ in anything but the digest and its marks (`FR-031`, `NFR-012`);
3. losing the caret, undo history or scroll position of an editor because another pane was opened, moved or closed;
4. committing or changing anything merely because a document is on screen.

---

## Decision

1. **The layout is a binary split tree, held as plain data** (`panes/layout.ts`). A node is a pane, or a row or column of two nodes with an optional ratio. No ratio means an even share, counted along runs of the same direction, so three panes in a row get a third each however the tree is nested. All operations (insert beside, remove, swap, resize, fit, neighbour) are pure functions with unit tests.
2. **Panes are rendered as flat siblings, positioned from the computed rectangles** (`panes/PaneArea.tsx`), not as nested flex containers. Rearranging the tree then changes only `left`, `top`, `width` and `height`: React never unmounts an editor, so ProseMirror keeps its caret, history and scroll.
3. **View state is per pane; document state is shared.** `panes/workspace.ts` holds, for each pane, its document, its place in every document it has shown (section and expansion), its history and whether its digest is open. Projected trees, digests and baselines are held once per document, so two panes on one document cannot disagree.
4. **One read-only command, `get_document_view`,** returns the tree, digest and baseline of any document without opening it or committing pending edits. The snapshot command uses the same function for the active document. `active_doc_id` now means "opened last"; it is what a fresh start shows, not what is on screen. *(Amended `2026-12-22`: a fresh start shows the home page, `FR-052`.)*
5. **Live sync follows every document on screen.** `useLiveSync` refreshes each document on its own, one request at a time per document; presence reports the focused pane only.
6. **The digest width stays one value for the workspace,** written as a CSS variable on the common ancestor, so all digests resize together without rendering.
7. **Persistence is per installation** (`localStorage`, `weft.panes`), like panel widths and pins. Stored data is validated on load and dropped if it cannot be trusted. *Amended `2026-12-22`, at the user's request:* Weft starts on the home page, which offers the stored panes when there are several; they are kept until a document is opened, and only then replaced by what is on screen.
8. **Every way in runs the same command** (`panes/usePaneCommands.ts`). Menus, shortcuts and drops share one set of limits, focus rules and announcements, so none of them can do what another refuses. A refusal is shown on screen as well as read out.

---

## Alternatives considered

- **Nested flex containers.** Simpler styles, but moving a pane changes its React parent, which remounts the editor and loses caret, undo and scroll. Rejected on requirement 3.
- **A layout library** (for example a docking or resizable-panels package). None was needed for four panes and two directions, and each brings its own remounting, styling and drag behaviour. Rejected; the layout module is small and tested.
- **One window per document.** Tauri supports it, but review digests, live sessions and save state would need coordinating between webviews. Out of proportion to the need.
- **Storing the layout in the backend.** It is a preference of this screen, like panel widths, and never shared with peers. `localStorage` already holds those.

---

## Consequences

- A pane costs one editor instance and one digest. Four is a fixed limit (`MAX_PANES`), which keeps memory and refresh work bounded and every pane usable at the minimum window size.
- Typing re-renders only the panes on that document; the others are memoized on stable actions.
- An edit pending in one pane is flushed under its own pane and document, so closing or switching a pane does not lose it.
- Both study conditions get the same panes; `SilentMerge` panes simply have no digest or switch.
