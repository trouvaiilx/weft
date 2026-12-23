---
version: 1
slug: "apps-desktop-src-app-tsx"
primary_target: "apps/desktop/src/App.tsx"
related_targets: []
---

# Surface Brief: Weft Desktop (`apps/desktop`)

- **Scope:** `apps/desktop` — `Operate` mode cross-platform Tauri v2 (`2.13.0`) + React + TypeScript + Vite desktop application.
- **Visitor Mode:** `Operate` (direct authoring, on-demand LAN synchronization, and post-merge semantic catch-up review).
- **Locked Choices:**
  - 3-pane desktop workspace: left `WorkspaceSidebar` (workspace document switcher, hierarchical `DocumentTree`, LAN listen status), center `NodeEditor` (inline title + plain-text body editor, structural add/rename/move/reorder/delete controls, optional `"Checkpoint / Add rationale note"` action), and collapsible right `ReviewDigestPanel` drawer.
  - Custom integrated frameless title bar (`decorations: false`) with drag region, quick LAN Sync action, compact Settings popover trigger, and native-style minimize/maximize/close window controls.
  - Light-first default surface with explicit Dark Mode toggle (`[data-theme="dark"]`).
  - Settings popover containing Study Mode switch (`Review` vs. `SilentMerge`), Light/Dark theme toggle, local `display_name` identity editor, and local LAN listen address readout.
  - Comparable experimental treatment/baseline (`FR-031`, `NFR-012`): `SilentMerge` unmounts `ReviewDigestPanel` and hides `Unreviewed` badges and provenance markers while leaving the title bar, editor, tree, and LAN sync workflow identical.

## Direction contract

THESIS: An offline-first hierarchical collaborative workspace anchored by a continuous Weft Provenance Thread that connects outline tree entries to attributed, snapshot-locked semantic catch-up cards (`what + who + optional why`), refusing floating generic SaaS cards and washed-out gray developer-tool boilerplate.

OWN-WORLD: Architectural Slate-Teal & Weft Provenance Thread — crisp slate-stone Light-first authoring surfaces (`#F6F8F8` editor field, `#EDF2F2` sidebar/panel layers, `#142225` ink, `1px` architectural hairlines) with a balanced deep-slate Dark mode counterpart, committed slate-teal interactive accent (`#0F6B73` light / `#2BA8B3` dark), and a continuous vertical provenance thread tying outline markers to semantic facet badges (`Add`, `Delete`, `Rename`, `Edit`, `Move`, `Rescued`, `CycleResolved`) using workhorse system sans typography and tabular monospace reserved strictly for ChangeHash heads, `IP:port` endpoints, and structural paths.

STORY: A collaborator opens Weft locally, sets a self-asserted display name on first run, creates or switches documents, edits and restructures plain-text hierarchical nodes offline with immediate persistence, shares or pulls documents on demand over LAN (`IP:port`, optional mDNS, or `.weft` archive), and in `Review` mode scans remote changes with honest author labels, ancestor move trails, rationale notes, and tombstones before explicitly advancing `last_seen_heads` with snapshot-locked `"Mark reviewed"`.

FIRST VIEWPORT: Full-width `34px` integrated frameless title bar across the top (app mark, active document title, window drag region, primary LAN Sync trigger, Study Mode context indicator, Settings popover trigger, and minimize/maximize/close controls). Below it, a full-height 3-pane grid (`280px` left `WorkspaceSidebar` holding workspace documents, `.weft` export/import, hierarchical `DocumentTree` with provenance thread markers in `Review` mode, and LAN readiness footer; `1fr` center `NodeEditor` with breadcrumb/title, structural parent/order/delete bar, plain-text body textarea, and `"Checkpoint / Add rationale note"` control; `360px` collapsible right `ReviewDigestPanel` featuring facet filters, provenance-threaded `DiffEntry` cards, and primary `"Mark reviewed"` action—omitted cleanly in `SilentMerge` mode).

FORM: Candidate 3 (Architectural Slate-Teal & Weft Provenance Thread), position 3 on the grounded Operate list; seed:21027340773bf123

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

## Amendment, 2026-12-22: interface overhaul and split view

The direction contract above is the original brief and is kept as written. Where it differs from this section, this section and `DESIGN.md` hold.

- **Look:** "Graphite on paper, colour only as thread" replaced the slate-teal surfaces in Stage 6c; the overhaul added one type, spacing, control and layer scale (`tokens.css`).
- **Shell:** no title bar, app mark or status footer. The sidebar's top row and the pane headers form one `40px` line that drags the window. The sidebar collapses to a `48px` rail; the user's name and Settings sit at its foot. Settings is a centred dialog.
- **Workspace:** one to four panes (`src/panes`, `FR-047`), each with its own document, section, outline state, history, find bar and `ReviewDigestPanel`; one digest width for all. `SilentMerge` has the same panes without digests.
- **Section text** has basic formatting (Stage 6e), and documents can be live (Stage 6f).
