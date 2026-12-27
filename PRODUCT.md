# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Tauri v2 (`2.13.0`) + React + TypeScript + Vite (managed via `pnpm`), wrapping `weft-core` and `weft-sync` Rust crates behind typed `#[tauri::command]` IPC.

## Users

Collaborators and academic evaluators working offline on structured hierarchical documents (technical outlines, project specifications, research notes) across workstations or laptops on a local area network, as well as BIT304 usability study participants comparing Weft's `Review` and `SilentMerge` modes.

## Product Purpose

A local-first desktop workspace for hierarchical documents written together, powered by Automerge CRDTs. Documents live on the user's own computer and work offline; sharing is opt-in per document, by LAN Sync on a local network or by live editing over a local network or the internet. It features a post-merge attributed semantic catch-up review layer (`what + who + optional author-supplied rationale note`) that explicitly advances a private local `last_seen` frontier.

## Positioning

CRDT convergence alone is not reviewability: Automerge merges concurrent edits immediately offline without pre-merge PR gates, whereas Weft surfaces a deterministic, tree-level attributed semantic diff (`Add`, `Delete`, `Rename`, `Edit`, `Move`, `Rescued`, `CycleResolved`) scoped strictly to remote or multi-author changes since the user's private `last_seen_heads` checkpoint. Where several people changed the same words at once, it shows each person's version and lets the user keep one, instead of leaving a mixture nobody wrote.

## Operating Context

- Direct desktop authoring (`Operate` mode) across Windows, macOS, and Linux.
- Home page (`FR-052`): where the app starts and where New document leads, in the pane in use. A greeting by the clock, a name for a new document with an optional set of sections, Import .weft, Join a live document, the last split view, and recent documents.
- Workspace layout: a collapsible left `WorkspaceSidebar` (New document, Join a live document and LAN Sync; documents switcher; hierarchical outline tree; the user's name and Settings at its foot) and one to four editor panes (split view, `FR-047`), each with its own header (path, save state, live control, digest switch), `NodeEditor` (inline node title + section text with basic formatting since Stage 6e, and optional `"Checkpoint / Add rationale note"` action), and collapsible `ReviewDigestPanel` for its own document (hidden completely when `study_mode === "SilentMerge"`), whose **Go to section** marks the changes in the text.
- Frameless window (`decorations: false`; native traffic lights over the content on macOS) without a title bar: the sidebar's top row and the pane header drag it, with native-style minimize/maximize/close controls at the top right. `F11` fills the screen; the webview's own shortcuts and developer tools are off. Settings is a centred dialog (local `display_name` identity first, then theme, fonts, accessibility, Study Mode `Review` vs. `SilentMerge`, local network, and a searchable page of keyboard shortcuts).
- Split view: panes are created by dragging a document, section or pane, from **Open in Split View**, or by shortcut; they can be resized, moved, closed and reopened, and the home page offers them again at the next start. Each keeps its own document, section, outline state, history and digest; all digests share one width.
- Opt-in live collaboration per document (Stage 6f): a `Go live` control in the pane header with collaborators' avatars, a people count and a panel (connection path, latency, typing or idle, Follow, edits waiting to send, Invite, Stop live); collaborators' carets with first names in the title and section text that fade when idle; presence dots in the outline; activity notices for joins, leaves and checkpoints; invite and join dialogs.
- On-demand LAN sync modal supporting manual `IP:port` entry, optional `_weft._tcp.local.` mDNS peer discovery, session-shared catalog browsing (`SharedDocSummary`), non-blocking unreachable/interrupted peer recovery banners, and portable `.weft` archive export/import.

## Capabilities and Constraints

- Strict core/UI separation (`NFR-008`): TypeScript/React owns strictly presentation and ephemeral UI state (active selection, tree expand/collapse, pane layout, modals, theme); zero CRDT bytes, tree projection, fractional `order_key` generation, or semantic diffing run in JS.
- Confirmed non-goals: zero cloud backends or hosted relays, zero user accounts/auth/passwords/roles, zero real-time cursors/comments/notifications/binary attachments, zero pre-merge blocking queues, zero selective per-change revert, and zero automated author-intent inference.
- Amended non-goal (user decision `2026-12-21`, Stage 6e): section text may carry basic formatting (bold, italic, strikethrough, inline code, links, headings 1–3, nested lists, quotes and, since `2026-12-27`, tables), stored as Automerge marks and blocks and reviewed as part of an edit. Titles and rationale notes stay plain. The original list read "zero real-time cursors/comments/notifications/rich-text/binary attachments".
- Amended non-goals (user decisions `2026-12-21`, Stage 6f): live documents may use iroh's public relays as an encrypted fallback (Weft runs no server), are joined with per-document invite codes (not accounts), and show real-time carets, presence and in-app activity notices. Live is opt-in; on-demand LAN sync is unchanged and remains the study condition. Threaded comments, push notifications and attachments stay out of scope.
- Amended non-goal (user decision `2026-12-23`): the user may keep one of several versions of words that people changed at once. Only a person's choice changes the text; per-change revert, automatic repair and intent inference stay out of scope.
- Honest attribution and trust rules: missing actor profiles display `Unknown actor (<short-id>)`; duplicate `display_name` entries disambiguate with `(<short-id>)`; missing rationale notes explicitly state `"No rationale note provided"`; unauthenticated LAN peers trust self-asserted local names (`ASM-02`).
- Redacted diagnostics (`NFR-010`, and no invite codes or room secrets, `NFR-013`) and identical tree editor, LAN sync and live collaboration across `Review` and `SilentMerge` modes (`FR-031`, `NFR-012`); only `Review` shows the digest.

## Evidence on Hand

- Implemented and verified Rust crates on `main`: `crates/weft-core` (`37` tests), `crates/weft-eval` (`15` tests), and `crates/weft-sync` (`30` tests).
- Stage 7 empirical benchmarks (`criterion` / `probe` / multi-host LAN) and ethics-gated human usability trials (`OQ-05`) have NOT been executed yet and must never be fabricated in UI copy or demo metrics.

## Product Principles

1. **Offline-first immediacy:** Local document creation, structural tree edits, and review snapshot locking stay fast and non-blocking even when LAN peers are slow, offline, or unreachable.
2. **Honest provenance over guesswork:** Every semantic change, multi-author conflict, rescued child, or broken cycle is shown transparently alongside real author labels and optional rationale notes—never invented intent.
3. **Calm scanability in dense trees:** Structural changes, ancestor path transitions, and body excerpts scan cleanly at a glance inside standard product ergonomics without visual clutter.
4. **Experimental fairness:** `Review` and `SilentMerge` share the exact same editor, panes, chrome, and on-demand sync workflow so only the semantic review digest panel varies. Study documents are never put live.
6. **Presence without obstruction:** Collaborators are visible where they work (carets, outline dots, avatars), but their markers fade when idle, never enter the document or undo history, and cost nothing for documents that are not live.
5. **Thin presentation shell:** All persistence, CRDT durability, and wire synchronization truth remain authoritative in `crates/weft-core` and `crates/weft-sync`.

## Accessibility & Inclusion

- Keyboard navigable hierarchical tree, toolbar controls, modals, and review digest cards with clear focus indicators.
- Explicit ARIA roles (`tree`, `treeitem`, `dialog`, `region`, `alert`) and non-color indicators (badges, icons, text labels) paired with semantic status colors for diff facets, tombstones, and conflicts.
