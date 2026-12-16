---
name: Weft Desktop
description: Graphite on paper, colour only as thread — the design system for an offline-first collaborative outline workspace
colors:
  chrome-graphite: "#f7f7f7"
  editor-paper: "#ffffff"
  surface-elevated: "#ffffff"
  surface-sunken: "#f3f3f3"
  surface-popover: "#ffffff"
  surface-hover: "rgba(0, 0, 0, 0.045)"
  surface-pressed: "rgba(0, 0, 0, 0.07)"
  surface-selected: "rgba(0, 0, 0, 0.065)"
  ink-primary: "#171717"
  ink-secondary: "#525252"
  ink-muted: "#6b6b6b"
  ink-faint: "#a3a3a3"
  hairline-subtle: "#e7e7e7"
  hairline-strong: "#d4d4d4"
  hairline-selected: "#a3a3a3"
  primary-ink-fill: "#171717"
  primary-ink-fill-hover: "#333333"
  primary-ink-text: "#ffffff"
  accent-teal: "#0f766e"
  accent-teal-hover: "#115e59"
  accent-teal-tint: "rgba(15, 118, 110, 0.1)"
  selection-teal: "rgba(15, 118, 110, 0.16)"
  window-close-red: "#c42b1c"
  danger-ink: "#b42318"
  danger-bg: "#fef3f2"
  danger-border: "#fecdca"
  danger-fill: "#d92d20"
  success-ink: "#15803d"
  success-bg: "#f0fdf4"
  success-dot: "#22a55b"
  warning-ink: "#a15c07"
  warning-bg: "#fffaeb"
  warning-border: "#fde3a7"
  facet-add: "#16a34a"
  facet-edit: "#2563eb"
  facet-rename: "#7c3aed"
  facet-move: "#d97706"
  facet-delete: "#dc2626"
  facet-rescued: "#0891b2"
  facet-cycle: "#db2777"
  facet-add-wash: "rgba(22, 163, 74, 0.07)"
  facet-delete-wash: "rgba(220, 38, 38, 0.06)"
  dark-chrome-graphite: "#141414"
  dark-editor: "#1a1a1a"
  dark-surface-elevated: "#202020"
  dark-surface-sunken: "#171717"
  dark-surface-popover: "#222222"
  dark-surface-hover: "rgba(255, 255, 255, 0.055)"
  dark-surface-selected: "rgba(255, 255, 255, 0.08)"
  dark-ink-primary: "#ededed"
  dark-ink-secondary: "#a3a3a3"
  dark-ink-muted: "#8c8c8c"
  dark-ink-faint: "#5c5c5c"
  dark-hairline-subtle: "#282828"
  dark-hairline-strong: "#363636"
  dark-primary-ink-fill: "#ededed"
  dark-primary-ink-text: "#141414"
  dark-accent-teal: "#2dd4bf"
  dark-danger-ink: "#f97066"
  dark-danger-fill: "#e5484d"
  dark-success-ink: "#4cc38a"
  dark-warning-ink: "#f5b44a"
  dark-facet-add: "#4cc38a"
  dark-facet-edit: "#60a5fa"
  dark-facet-rename: "#a78bfa"
  dark-facet-move: "#f5b44a"
  dark-facet-delete: "#f87171"
  dark-facet-rescued: "#22d3ee"
  dark-facet-cycle: "#f472b6"
typography:
  headline:
    fontFamily: "Segoe UI Variable Display, Segoe UI, system-ui, -apple-system, sans-serif"
    fontSize: "26px"
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: "-0.01em"
  title:
    fontFamily: "Segoe UI Variable Display, Segoe UI, system-ui, -apple-system, sans-serif"
    fontSize: "18px"
    fontWeight: 600
    lineHeight: 1.3
  section-heading:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, -apple-system, sans-serif"
    fontSize: "13px"
    fontWeight: 600
    lineHeight: 1.5
  body:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, -apple-system, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.5
  editor-body:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, -apple-system, sans-serif"
    fontSize: "15px"
    fontWeight: 400
    lineHeight: 1.7
  label:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, -apple-system, sans-serif"
    fontSize: "12px"
    fontWeight: 500
    lineHeight: 1.5
  mono:
    fontFamily: "Cascadia Mono, Cascadia Code, Consolas, SFMono-Regular, ui-monospace, monospace"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: 1.5
    fontFeature: "tabular-nums"
rounded:
  xs: "4px"
  sm: "6px"
  md: "8px"
  menu: "10px"
  lg: "12px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "24px"
  2xl: "32px"
  3xl: "48px"
motion:
  easing: "cubic-bezier(0.22, 1, 0.36, 1)"
  feedback: "140ms"
  menu: "160ms"
  entrance: "280ms"
components:
  button-primary:
    backgroundColor: "{colors.primary-ink-fill}"
    textColor: "{colors.primary-ink-text}"
    rounded: "{rounded.sm}"
    padding: "0 12px"
    height: "32px"
  button-primary-hover:
    backgroundColor: "{colors.primary-ink-fill-hover}"
  button-secondary:
    backgroundColor: "{colors.surface-elevated}"
    textColor: "{colors.ink-primary}"
    rounded: "{rounded.sm}"
    padding: "0 12px"
    height: "32px"
  button-ghost:
    backgroundColor: "transparent"
    textColor: "{colors.ink-secondary}"
    rounded: "{rounded.sm}"
    padding: "0 10px"
    height: "28px"
  button-danger:
    backgroundColor: "{colors.danger-fill}"
    textColor: "{colors.primary-ink-text}"
    rounded: "{rounded.sm}"
    padding: "0 12px"
    height: "32px"
  input-field:
    backgroundColor: "{colors.surface-elevated}"
    textColor: "{colors.ink-primary}"
    rounded: "{rounded.sm}"
    padding: "0 12px"
    height: "32px"
  app-menu:
    backgroundColor: "{colors.surface-popover}"
    textColor: "{colors.ink-primary}"
    rounded: "{rounded.menu}"
    padding: "4px"
    width: "220px-320px"
  app-menu-item:
    backgroundColor: "transparent"
    textColor: "{colors.ink-primary}"
    rounded: "{rounded.sm}"
    padding: "0 8px"
    height: "30px"
  row-more-button:
    backgroundColor: "transparent"
    textColor: "{colors.ink-muted}"
    rounded: "{rounded.xs}"
    size: "24px"
  digest-card:
    backgroundColor: "{colors.surface-elevated}"
    textColor: "{colors.ink-primary}"
    rounded: "{rounded.lg}"
    padding: "12px"
  facet-chip:
    backgroundColor: "{colors.surface-sunken}"
    textColor: "{colors.ink-secondary}"
    rounded: "{rounded.xs}"
    padding: "0 6px"
    height: "20px"
  modal-panel:
    backgroundColor: "{colors.surface-popover}"
    textColor: "{colors.ink-primary}"
    rounded: "{rounded.lg}"
    padding: "24px"
    width: "440px"
  titlebar:
    backgroundColor: "{colors.chrome-graphite}"
    textColor: "{colors.ink-primary}"
    height: "40px"
    padding: "0 0 0 16px"
---

# Design System: Weft Desktop

## Overview

**Creative North Star: "Graphite on paper, colour only as thread."**

Weft Desktop is an offline-first outline editor where a small LAN group catches up on who changed what, and why. Its character is calm, exact and accountable. The interface recedes into one neutral graphite ramp, the way established desktop productivity apps do, so the only colour on screen is information: the Weft Provenance Thread that ties a changed outline row to its card in the Review Digest.

**Key characteristics**
- A three-pane workbench (`WorkspaceSidebar`, `NodeEditor`, collapsible `ReviewDigestPanel`) under a `40px` title bar that sits on the same chrome surface as the sidebar and drawer, not a coloured band.
- One neutral ramp in both themes: chrome a step off the page, the page white (light) or `#1a1a1a` (dark), floating layers lifted by shadow.
- Primary actions are **ink**: near-black in light, off-white in dark. Teal is the single accent and is spent only on focus, caret, text selection and checked controls.
- Seven facet hues follow the diff convention people already read (green added, blue edited, red deleted, then violet rename, amber move, cyan rescued, pink cycle-resolved). Each is always paired with a word.
- The theme follows the operating system by default (`System`, `Light`, `Dark` in Settings) and is resolved before first paint so a dark desktop never flashes white.
- Every surface the user can right-click answers with Weft's own menu; the browser's Back/Reload/Print menu never appears.
- `Review` and `SilentMerge` keep identical authoring and LAN-sync ergonomics; `SilentMerge` drops the drawer, counts and provenance pips.

## Colors

### Neutral graphite ramp
- **Chrome** (`chrome-graphite` / `dark-chrome-graphite`): title bar, sidebar and review drawer. One surface, separated from the page by `1px` hairlines.
- **Paper** (`editor-paper` / `dark-editor`): the writing surface.
- **Surface steps** (`surface-elevated`, `surface-sunken`, `surface-popover`, and dark counterparts): cards and fields, quiet panels (rationale checkpoint, excerpts, chips), and menus/popovers/modals.
- **Interaction overlays** (`surface-hover`, `surface-pressed`, `surface-selected`): translucent ink (light) or white (dark) washes, so hover and selection read the same on every surface.
- **Ink** (`ink-primary`, `ink-secondary`, `ink-muted`, `ink-faint`): text hierarchy. `ink-muted` keeps at least 4.5:1 on chrome and paper; `ink-faint` is only for disabled items and decorative glyphs.
- **Hairlines** (`hairline-subtle`, `hairline-strong`, `hairline-selected`): structural dividers, control borders, and the outline that marks a row whose menu is open.

### Primary and accent
- **Ink primary** (`primary-ink-fill` / `dark-primary-ink-fill`): `Mark reviewed`, `Add section`, `Create document`, `Fetch catalog`, the title save once dirty, and `Save rationale checkpoint` once a note is typed.
- **Teal accent** (`accent-teal` / `dark-accent-teal`): focus rings, text-field focus halo (`accent-teal-tint`), caret, text selection (`selection-teal`), checkboxes, and the thread stroke in the Weft mark. Nothing else.

### Status
- **Danger** (`danger-*`): destructive confirmation, `Tombstoned` tags, `Delete…` menu items, error alerts.
- **Success** (`success-*`): `All changes reviewed`, LAN convergence, `Saved` state, and the live-endpoint dot.
- **Warning** (`warning-*`): `Compound / Conflict`, `Unknown actor`, interrupted transfers.

### Provenance facets
- `facet-add`, `facet-edit`, `facet-rename`, `facet-move`, `facet-delete`, `facet-rescued`, `facet-cycle` (dark: the `dark-facet-*` set). They colour three things only: outline pips, digest card rails, and the dot inside a facet chip. `Before`/`After` excerpts use `facet-delete-wash`/`facet-add-wash` without borders.

### Named rules
**The Thread-Only Colour Rule.** Hue appears where it carries provenance or status. Resting surfaces, primary buttons, chrome and chips stay neutral.
**The Non-Colour Pairing Rule.** Every facet hue and status colour is paired with a text label (`Edit`, `Tombstoned`, `Unknown actor`, `Unreviewed · 4`) so colour-blind users and tests never depend on hue.

## Typography

**UI font:** `Segoe UI Variable Text` (falls back to `Segoe UI`, `system-ui`, `-apple-system`).
**Display font:** `Segoe UI Variable Display` for the node title, modal titles and empty-state headings.
**Mono font:** `Cascadia Mono` with tabular figures.

### Hierarchy
- **Headline** (`600`, `26px`, `1.2`, `-0.01em`): the editable node title, borderless at rest.
- **Title** (`600`, `18px`): modal headers and empty-state headings.
- **Section heading** (`600`, `13px`): pane headers, LAN sections, the rationale checkpoint.
- **Editor body** (`400`, `15px`, `1.7`): plain-text section body; it grows with its text where `field-sizing: content` is supported.
- **Body** (`400`, `13px`): shell, rows, menus, descriptions.
- **Label** (`500`, `11px`–`12px`): sidebar headings, filter chips, facet chips, contributor chips. Sentence case, no tracking.
- **Mono** (`400`, `11px`–`12px`, tabular): change hashes, counts, `IP:port`, short IDs.

### Named rules
**The Fixed Scale Rule.** Product type uses fixed pixel sizes; nothing scales fluidly.
**The Monospace Scope Rule.** Monospace is for machine identifiers and counts only, never prose.

## Layout

- **Review grid:** `264px` sidebar | editor `minmax(0, 1fr)` | `360px` drawer (`48px` strip when collapsed).
- **SilentMerge grid:** `264px` sidebar | editor; the drawer is unmounted.
- **Editor column:** `720px` centred, `24px 40px 48px` padding: breadcrumb and save state, title, one structure toolbar ending in `Delete` and a `⋯` section menu, the body, then the rationale checkpoint.
- **Rows:** documents `32px`, outline `28px`, menu items `30px`; all spacing on the `4px` grid.
- **Compact width (≤ `1120px`):** sidebar `240px`, drawer `304px`, editor padding `20px 24px 32px`.
- **Compact height (≤ `760px`):** tighter editor padding and a `32vh` body minimum so the checkpoint stays above the fold at `1024×700`.

## Elevation & Depth

Resting panes are flat and separated by hairlines. Cards carry a one-pixel hairline and, in light mode only, a barely-there `0 1px 2px` shadow; dark mode drops card and control shadows entirely. Floating layers (app menus, the settings popover, modals) carry a hairline ring plus a soft drop shadow so they read above any surface.

- **Popover / menu:** `0 0 0 1px rgba(0,0,0,.04), 0 8px 24px rgba(0,0,0,.10), 0 2px 6px rgba(0,0,0,.05)` light; `0 0 0 1px rgba(255,255,255,.06), 0 12px 32px rgba(0,0,0,.5)` dark.
- **Modal:** `0 0 0 1px rgba(0,0,0,.04), 0 24px 56px rgba(0,0,0,.16)` light; `0 0 0 1px rgba(255,255,255,.06), 0 24px 64px rgba(0,0,0,.6)` dark, over a dimmed backdrop.

## Shapes

- **XS `4px`:** facet chips, tags, tree carets, row `⋯` buttons, breadcrumb buttons.
- **SM `6px`:** buttons, inputs, selects, rows, menu items, excerpts.
- **MD `8px`:** inline panels, grouped LAN lists, segmented-control track.
- **Menu `10px`:** app menus.
- **LG `12px`:** digest cards, the rationale panel, popovers and modals.
- **Counts and contributor chips:** fully rounded ends.
- **Thread geometry:** `4px` bars with `2px` radius, stacked with `2px` gaps in outline pips and card rails.

## Motion

One curve, `cubic-bezier(0.22, 1, 0.36, 1)`. Feedback `140ms`; menus, popovers, inline panels and tree groups `160ms` (menus fade in from `0.97` scale at the pointer or anchor corner); entrances `280ms` fade-and-rise, digest cards staggered `40ms` for at most six. Presses scale to `0.98`. Only colour, opacity, transform and shadow animate. `prefers-reduced-motion: reduce` makes everything instant.

## Components

Every control has default, hover, pressed, disabled and keyboard-focus states. Buttons use the `2px` teal focus ring; text fields swap it for a teal border plus a `3px` tint halo.

### Buttons
- **Primary:** ink fill, inverse text, inset top highlight.
- **Secondary:** elevated surface, strong hairline; hover is a translucent overlay so it works on any base.
- **Ghost:** transparent until hovered; the structure toolbar, header actions and cancels.
- **Danger:** ghost red in the toolbar (`Delete`, named `Delete subtree` for assistive tech); solid red only inside the confirmation.

### App menus (right-click and `⋯`)
- One menu surface for every context: `30px` items with a `16px` icon column, label, and a right-aligned shortcut (`Ctrl+Shift+Z` on Windows/Linux, glyphs on macOS, exposed as `aria-keyshortcuts`). Separators group related actions; the destructive action is last and red. Disabled items stay visible and dimmed so the menu's shape never shifts.
- `role="menu"` with `menuitem` / `menuitemcheckbox`; focus moves to the first enabled item; `↑ ↓ Home End`, first-letter typeahead, `Enter`/`Space` to run, `Esc` or `Tab` to close with focus returned to the trigger. Menus open at the pointer for right-clicks and under the row for `⋯`, `Shift+F10` and the Menu key, flipping and clamping to stay `8px` inside the window.
- **Where the user right-clicks decides the menu:**
  - Document row → Open, Share over LAN…, Export .weft…, Export with my review frontier….
  - Outline row, or empty editor canvas → Open, Rename, Add section inside / below, Move up / down / to top level, Expand or Collapse all inside, Delete….
  - Review card → Go to section (or Inspect deleted section), Copy section path, Show only this card's change types, Show all changes.
  - Title bar → Minimize, Maximize/Restore, Close.
  - Text field → Undo, Redo, Cut, Copy, Paste, Select all, routed through the field's own editing commands so undo keeps working.
  - Selected text → Copy. Anywhere else → nothing (the browser menu is suppressed; in `tauri dev`, `Shift`+right-click still reaches the inspector).
- **Row `⋯` buttons:** `24px`, hidden until the row is hovered, focused or its menu is open; the row keeps a hairline outline while its menu is open. Section headers carry `+` and `⋯` (Documents: New document, Import .weft…; Outline: Add top-level section, Expand all, Collapse all).

### Chips
- **Facet chips:** neutral sunken surface with a hairline ring, a `6px` dot in the facet hue, and the facet word.
- **Digest filters:** ghost `26px` chips with a muted mono count; the active filter lifts onto the elevated surface with a hairline.
- **Contributor chips:** rounded, with a `16px` initial avatar; unknown actors in warning amber with a help glyph.

### Cards and panels
- **Digest cards:** `12px` radius, `12px` padding, hairline that strengthens on hover; the provenance rail runs down the left edge. Renames and moves read old (struck, muted) → new.
- **Inline panels:** sunken surface, `8px` radius; Escape closes add-section forms. The add form names its target (`New section inside “…”`, `New section below “…”`, `New top-level section`).
- **LAN modal:** one scroll area divided by hairlines; share, peer and catalog rows in single bordered lists.

### Navigation
- **Title bar (`40px`):** Weft mark (ink warp, teal weft), active document title in the drag region, ghost `LAN Sync` and `Settings`, `46px` Windows-style window controls with the red close hover.
- **Sidebar:** sentence-case headings with `+`/`⋯`; documents show a file glyph and a mono unreviewed count; the outline has hairline indent guides, a rotating caret, surface-step selection, full arrow-key navigation and typeahead. Empty states offer the next action inline. The footer shows the live listen endpoint with a green dot (the signature detail) and the discovery mode.
- **Settings:** `System / Light / Dark` segmented control with a hint naming the theme the system currently resolves to.

### Weft Provenance Thread
Changed outline rows carry `4px` stacked facet pips in an `8px` slot; the matching digest card carries the same hues as a `4px` rail down its left edge. Compound or multi-author changes stack one bar per facet and add a `Compound / Conflict` chip. In `Review`, a collapsed parent rolls up its descendants' facets at half opacity; `SilentMerge` hides every pip.

## Do's and Don'ts

### Do
- **Do** keep resting surfaces neutral and let colour come only from the thread and status.
- **Do** give every right-clickable or `⋯` target the same menu, reachable by mouse, `Shift+F10` and the Menu key.
- **Do** keep inputs and standard buttons at `32px` side by side, and truncate labels on the inner text span.
- **Do** omit the drawer, counts and pips entirely in `SilentMerge` while keeping editing and LAN sync identical.
- **Do** keep text and badges at ≥ 4.5:1 in both themes and pair every hue with a word.

### Don't
- **Don't** tint chrome or surfaces with the accent, or fill primary buttons with colour.
- **Don't** let the browser's own context menu appear in the app.
- **Don't** add eyebrow labels, gradient text, decorative side stripes on cards, or monospace prose.
- **Don't** show `Open document` after LAN sync unless `syncOutcome.new_heads.length > 0`, and never show `last_parent_id` alone in `TombstoneModal` when `entry.current_path` gives the full trail.
- **Don't** perform CRDT operations, tree projection, ordering or diff computation in TypeScript; that truth lives in `weft-core` and `weft-sync`.
