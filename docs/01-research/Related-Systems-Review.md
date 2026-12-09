---
title: Related Systems Review
status: Confirmed
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - stage-1
  - related-systems
  - problem-gap
related:
  - "[[00-Home]]"
  - "[[Research-Plan]]"
  - "[[Source-Register]]"
  - "[[Literature-Review]]"
  - "[[Project-Charter]]"
  - "[[Scope-and-Boundaries]]"
  - "[[2026-12-09-weft-design]]"
---

# Related Systems Review

> **Status:** `Confirmed` for evaluated existing systems and observed raw-Automerge limitations (verified against primary documentation and research sources accessed on `2026-12-09` in [[Source-Register]]); `Proposed` for the `Weft (Target System)` baseline and gap-bridging architecture (`[[2026-12-09-weft-design]]`) pending Stage 3 ADRs and Stage 5–7 validation.

This review evaluates existing collaborative editors, local-first toolkits, and version-control workflows directly against Weft's problem space, concluding with an explicit **Problem-Gap Statement** tied to **`OBJ-1`**–**`OBJ-4`** (`[[Project-Charter]]`).

---

## 1. Evaluation Dimensions

Consistent with [[Project-Charter]] and the Stage 1 brief, each system is assessed across six dimensions directly required by Weft's problem statement:

1. **Offline-First Local Ownership:** Primary copy lives on the user's device without cloud-server authority (`[SRC-01]`).
2. **CRDT Convergence:** Concurrent offline edits across peers converge mathematically without manual merge-conflict markers (`[SRC-02]`).
3. **Hierarchical Move Support:** Reparenting or reordering nodes in a tree preserves node identity, concurrent edits, and move semantics without decomposing into `delete + add` (`[SRC-04]`).
4. **Attributed Catch-Up Digest:** Returning users receive a per-user `last-seen` summary of *what* changed structurally and *who* changed it since their last review (`[SRC-13]`).
5. **Optional Rationale ("Why"):** Authors can attach optional intent/rationale notes to changes without mandatory commit friction or fabricated intent inference.
6. **LAN P2P Without Cloud:** Direct local-network peer synchronization operates without hosted relays, cloud accounts, or paid infrastructure.

---

## 2. Related Systems Comparison Matrix

| System | Offline-First Local Ownership | CRDT Convergence | Hierarchical Move Support | Attributed Catch-Up Digest | Optional Rationale ("Why") | LAN P2P Without Cloud | Primary Sources |
|---|---|---|---|---|---|---|---|
| **Notion** | **No** — Cloud-hosted primary state; offline requires per-page manual or paid-plan caching | **No** — Proprietary server-synced state | **Server-mediated** — Cloud block/page tree; no client-verifiable P2P CRDT move | **Partial / Weak** — Per-page timeline snapshots & restore; no cross-tree `last-seen` semantic diff | **No** — Snapshots record author/time without structured edit rationale | **No** — Requires Notion cloud servers | `[SRC-26]` |
| **Google Docs** | **No** — Cloud-primary; offline edits live in ephemeral browser cache tied to one device/profile | **No** — Server-ordered OT/cloud synchronization | **Partial (linear/outline)** — Document-centric outline; no arbitrary node-tree move diff | **Partial / Weak** — Timeline Version History & Suggesting mode; silent post-offline merges without `last-seen` digest | **Partial** — Suggesting/comments exist during active review, not post-absence batch rationale | **No** — Requires Google servers | `[SRC-27]` |
| **Obsidian (+ Sync / Git)** | **Yes** — Local plain-text Markdown vault on disk | **No** — Last-write/timestamp or manual Git merge conflicts | **Partial / File-based** — Filesystem folder/file moves lack CRDT convergence | **Weak** — Local File Recovery (device-only) or paid Sync History; Git diff relies on heuristic `-M` | **Via Git only** — Manual Git commits capture messages, but conflict with effortless live authoring | **Partial (DIY)** — Obsidian Sync is cloud-hosted; Git usually relies on remote hosts | `[SRC-25]`, `[SRC-28]` |
| **Yjs** | **Yes** — Local `Y.Doc` library adaptable to local storage | **Yes** — YATA-based sequence/map/text CRDT convergence | **No native move** — Official docs state shared types cannot be moved once integrated (`Y.Map`/`Y.Array`) | **No** — Library only; exposes low-level `observeDeep`/update events, no `last-seen` review UI | **No** — Update metadata does not model user rationale notes | **Transport-agnostic** — Supports WebRTC/WebSocket providers, requires application layer | `[SRC-06]`, `[SRC-24]` |
| **Raw Automerge (`v0.12.0`)** | **Yes** — Local binary `Automerge` / `AutoCommit` storage | **Yes** — Deterministic causal DAG & `Text` CRDT convergence | **No native move** — Nested maps/lists treat cross-parent moves as delete + copy; flat maps need custom projection | **No** — Exposes `get_changes`, `get_at`, and raw `Vec<Patch>`, not semantic tree digests or `last-seen` checkpoints | **Primitive only** — `CommitOptions::with_message` attaches messages at commit time only; no batch checkpoint UI | **Protocol only** — `sync::State` generates/receives binary sync messages; no LAN transport or catalog | `[SRC-03]`, `[SRC-17]`, `[SRC-18]` |
| **Git** | **Yes** — Full local repository clone on disk | **No** — Snapshot DAG requires explicit manual 3-way merge conflict resolution | **Heuristic only** — `git diff -M` infers renames/moves by content similarity (default 50%) | **Developer-centric** — `git diff` / `git log` show line diffs between commits, not live collaborative tree catch-up | **Yes (mandatory/manual)** — Explicit commit messages record rationale, but impose high friction on casual editors | **Partial** — Supports direct SSH/daemon remotes, lacks automatic collaborative CRDT merge | `[SRC-25]` |
| **Weft (Target System) (Proposed)** | **Yes** — Local Automerge workspace on disk | **Yes** — Automerge `v0.12.0` convergence + deterministic tree projection | **Yes** — Flat `NodeId` map + cycle-free projection + child rescue | **Yes** — Local per-user `last_seen_heads`..`target_heads` attributed semantic diff (`add`/`delete`/`rename`/`edit`/`move`) | **Yes (optional)** — Debounced auto-commit + optional "Checkpoint / Add rationale note" | **Yes** — Direct LAN WebSocket/TCP (`IP:port` + optional mDNS) | `[[2026-12-09-weft-design]]` |

---

## 3. Focused System Analysis

### 3.1 Cloud-Centred Collaborative Suites: Notion & Google Docs
Notion (`[SRC-26]`) and Google Docs (`[SRC-27]`) exemplify the synchronous, cloud-first model critiqued in [[Project-Charter]]. Both rely on provider servers as the source of truth. Notion restricts offline work to pages manually flagged or automatically cached on paid tiers (`[SRC-26]`), while Google Docs caches offline edits inside a specific browser profile that fails to enter Version History if cleared or superseded prior to reconnection (`[SRC-27]`). Most critically for `OBJ-1` and `OBJ-4`, neither provides a returning user with a unified, tree-wide semantic catch-up digest anchored to a personal `last-seen` checkpoint; returning collaborators see updated pages or dense timestamped snapshots without an explicit structural summary of `move`, `rename`, `add`, `delete`, and `edit` deltas (`[SRC-26]`, `[SRC-27]`).

### 3.2 Local-First File Editors: Obsidian (+ Sync / Git)
Obsidian (`[SRC-28]`) satisfies local file ownership by storing plain Markdown files on disk (`[SRC-28]`). However, its built-in **File Recovery** plugin saves strictly device-local snapshots (never synced across peers), while **Obsidian Sync** stores version history on paid cloud servers (`[SRC-28]`). Pairing Obsidian with community Git plugins (`[SRC-25]`, `[SRC-28]`) introduces manual 3-way line-merge conflicts whenever two peers edit concurrently offline, and delegates move detection to Git's similarity heuristic (`git diff -M`) rather than stable node identities.

### 3.3 Developer Version Control: Git
Git (`[SRC-25]`) offers the strongest model for explicit rationale ("why" via commit messages) and diff review (`git diff`, `git log`). Yet Git fails two requirements of collaborative document editing: (1) concurrent offline edits to overlapping sections force manual conflict markers rather than automatic CRDT convergence (`[SRC-01]`), and (2) Git tracks file paths without persistent object UUIDs, forcing heuristic rename/move inference (`-M[n]`) that breaks down when a moved section is substantially rewritten (`[SRC-10]`, `[SRC-25]`).

### 3.4 CRDT Engines: Yjs and Raw Automerge (`automerge v0.12.0`)
Yjs (`[SRC-06]`, `[SRC-24]`) and Automerge (`[SRC-03]`, `[SRC-17]`) solve local ownership and mathematical convergence. Yet neither provides an out-of-the-box reviewable hierarchical document system:
- **Yjs (`[SRC-24]`):** Explicitly forbids moving an already-integrated shared type across containers, forcing copy/delete workarounds unless developers build an identifier-indirected model, and does not provide Automerge-style immutable history DAG `get_at` inspection (`[SRC-24]`).
- **Raw Automerge (`[SRC-17]`):** Excels at immutable DAG history (`ChangeHash`, `get_heads`, `get_at`, `get_changes`), `Text` CRDTs, and binary `sync::State` exchange (`[SRC-17]`, `[SRC-18]`), making it the strongest CRDT foundation in Rust. **However, raw Automerge alone leaves five critical gaps** documented below.

*(Note: Research prototype **Upwelling** `[SRC-15]` confirms that Automerge can power attributed collaborative review for prose, but adopts pre-merge branching draft layers for linear documents rather than post-merge catch-up tree digests over LAN.)*

---

## 4. Problem-Gap Statement (`OBJ-1`–`OBJ-4`)

Synthesizing [[Literature-Review]] and the comparison matrix above defines the exact engineering and research gap addressed by Weft:

```mermaid
flowchart LR
  AM["Raw Automerge v0.12.0 (Confirmed: Convergence, History DAG, sync::State)"] -->|"Gap 1 (OBJ-3): No native tree move"| TM["Proposed: Flat NodeId Map + Deterministic Cycle-Free Projection"]
  AM -->|"Gap 2 (OBJ-4): No per-user review pointer"| LS["Proposed: External Local last_seen_heads & Snapshot-Locked target_heads"]
  AM -->|"Gap 3 (OBJ-4): Low-level Patch stream only"| SD["Proposed: Hybrid Semantic Diff (add / delete / rename / edit / move + Conflicts)"]
  AM -->|"Gap 4 (OBJ-4): Commit-time message only"| RA["Proposed: Attributed Digest + Optional Batch Rationale (No Intent Guessing)"]
  AM -->|"Gap 5 (OBJ-2): No LAN transport or catalog"| SY["Proposed: weft-sync (TCP/WebSocket + Optional mDNS) + Tauri UI Separation"]
```

*Figure 1: Five structural, semantic, and workflow gaps (`Confirmed` raw Automerge `v0.12.0` limitations) bridged by Weft's `Proposed` target mechanisms (`OBJ-1`–`OBJ-4`).*

Specifically, **Automerge alone is insufficient** (`Confirmed` limitation) to deliver reviewable, offline-first hierarchical collaboration for five concrete reasons, each paired with Weft's `Proposed` target bridge mechanism:

1. **No Native Hierarchical `move` Primitive (`OBJ-3`):** Automerge's nested `Map`/`List` CRDTs cannot move a subtree across parents without decomposing into delete + re-insert (`[SRC-03]`, `[SRC-17]`), destroying node identity and breaking concurrent `move + edit` merging (`[SRC-04]`, `[SRC-10]`). *Proposed bridge:* Weft's flat `NodeId` map, fractional `order_key` (`OQ-04`), deterministic cycle-breaking projection (`OQ-01`), and subtree tombstone + concurrent child rescue ([[2026-12-09-weft-design]] §5.6).
2. **Convergence Without Asynchronous Review State (`OBJ-1`, `OBJ-4`):** Automerge merges remote changes directly into `current_heads`, leaving returning users unable to see what changed while they were away (`[SRC-13]`). *Proposed bridge:* per-user `last_seen_heads` pointer stored safely *outside* the shared CRDT state ([[2026-12-09-weft-design]] §5.3) paired with `target_heads` snapshot locking so mid-review sync arrivals never hide unreviewed edits.
3. **Low-Level Patches Instead of Domain-Semantic Diffs (`OBJ-4`):** Automerge's `diff()` emits low-level key/index `Patch` records (`[SRC-17]`) reflecting flat-map storage mutations (`parent_id` or `order_key` writes) rather than user-meaningful domain operations. *Proposed bridge:* hybrid semantic diff classifying `add`, `delete`, `rename`, `edit`, and `move` (with old-to-new tree paths) plus multi-author compound conflict flags (`OQ-08`).
4. **Raw `ActorId` / `Author` & Immutable Commit Messages vs. Human Attribution & Rationale (`OBJ-4`):** Automerge `Change`s record low-level `ActorId` / optional `Author` bytes (`[SRC-17]`) without human-readable `display_name` mapping, disambiguation, or unknown-actor fallbacks, and `CommitOptions::with_message` binds only at commit time (`[SRC-17]`). *Proposed bridge:* local `display_name` directory mapping (`OQ-07`) with explicit missing/collision fallbacks plus optional post-hoc batch rationale checkpointing (`OQ-02`).
5. **No Peer Discovery, Session Catalog, or Core/UI Architecture (`OBJ-2`, `OBJ-4`):** Automerge's `sync::State` is purely an in-memory/serializable state machine (`[SRC-17]`). *Proposed bridge:* `weft-sync` LAN collaboration (`tokio-tungstenite` `[SRC-22]`, optional `mdns-sd` `[SRC-23]`, resumable `sync::State` persistence `OQ-03`) strictly separated from the Tauri v2 desktop client (`[SRC-19]`).

Addressing these five gaps constitutes Weft's `Proposed` core contribution in Stages 2–7 (`OBJ-2`–`OBJ-7`).
