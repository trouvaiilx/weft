---
title: Weft System Design Specification
status: approved
created: 2026-12-09
updated: 2026-12-27
tags:
  - fyp
  - weft
  - design
  - spec
---

# Weft System Design Specification

> **Legend for provenance labels used in this document:**
> - **Confirmed:** Explicitly stated in the approved [BIT304 Project Outline](file:///c:/Users/Yuuji/Downloads/E2400077_E2400067_E2400072_BIT304%20-%20Project%20Outline.md), [FYP Master Prompt](file:///c:/Users/Yuuji/Downloads/FYP_AI_Agent_Master_Prompt.md), or verified directly in the repository.
> - **[User decision]:** Explicitly chosen by the human partner during design brainstorming.
> - **[Agent call]:** Provisional architectural or process choice made by the agent and surfaced here for inspection.
> - **Left to builder:** Intentionally deferred to Stage 1–6 research, technical spikes, Architecture Decision Records (ADRs), or implementation planning.

---

## 1. Intent and the Why

### 1.1 Project Identity (`Confirmed`)
- **Project Title:** *Design and Evaluation of a Review-Oriented, Offline-First Synchronization Layer for Hierarchical Collaborative Documents Using Automerge in Rust*
- **Course / Context:** BIT304 Final Year Project I (3-student team: `E2400077`, `E2400067`, `E2400072`).
- **Working System / Repository Name:** **Weft** (`c:\Users\Yuuji\weft`).

### 1.2 Problem Statement (`Confirmed`)
Cloud-centred collaborative tools such as Notion rely on real-time server-hosted synchronization, creating two core problems:
1. **Lack of change awareness after absence:** Users returning to a shared document can see that it changed, yet cannot tell *what* changed, *who* changed it, or *why* without rereading the document from the beginning.
2. **Loss of data control and privacy:** Keeping the primary copy on a provider's servers limits user ownership and offline independence.

Local-first software and Conflict-free Replicated Data Types (CRDTs) such as Automerge solve offline editing and replica convergence. However, **convergence alone is not reviewability**: Automerge provides CRDT state merging and low-level change history, but does not provide a user-facing semantic review layer for structured, hierarchical documents.

### 1.3 Project Aim (`Confirmed`)
To design, implement, and evaluate an offline-first synchronization layer that gives users control and awareness over collaborative changes to hierarchical documents, by presenting synchronized changes as reviewable, attributed differences instead of silently merged updates.

### 1.4 Project Objectives (`Confirmed`)
1. **Literature & Systems Review:** Review existing literature and systems on CRDTs, local-first software, and change tracking in collaborative tools, and identify the gap this project addresses.
2. **Requirements & Layered Architecture:** Specify system requirements, including **at least 30 use cases** (targeting 35–40 per the Master Prompt), and design a layered architecture with a UI-independent Rust core and a Tauri desktop client.
3. **Hierarchical Data Model:** Design a data model for hierarchical documents on Automerge that supports structural operations (`create`/`add`, `edit`, `rename`, `delete`, and `move`).
4. **Synchronization & Review Layer:** Implement the synchronization and review layer, including per-user tracking of `last-seen` state, attributed change digests, and a semantic diff for tree-structured documents.
5. **Technical Evaluation:** Evaluate the system for **correctness** (replica convergence under random offline edits), **performance** (sync time, memory, and storage growth against document size and offline duration), and **diff accuracy**.
6. **Usability Evaluation:** Evaluate usability through a small user study (approx. 8–12 volunteers, subject to ethics approval) comparing how quickly and accurately users identify changes with the system against a conventional approach.
7. **Documentation & Synthesis:** Document findings, limitations, and design trade-offs.

---

## 2. Goals, Non-Goals, and Anti-Goals

### 2.1 Goals
- **Offline-first hierarchical authoring:** Users can create, open, navigate, and edit tree-structured documents locally with zero network dependency, supporting `add`, `delete`, `rename`, `edit`, and `move`. (`Confirmed`)
- **CRDT convergence via Automerge:** Independently edited replicas converge deterministically to identical canonical tree states after synchronization. (`Confirmed`)
- **Direct LAN peer-to-peer synchronization:** Peers exchange Automerge sync messages over a local network without a central cloud or paid infrastructure, with retry and recovery after interrupted syncs. (`Confirmed` / `[User decision]`)
- **Post-merge catch-up review experience:** Users inspect an attributed semantic diff of changes since their own local `last-seen` checkpoint (`what + who + optional author-supplied rationale note`) and explicitly advance `last-seen` when ready. (`[User decision]` / `[Agent call]`)
- **UI-independent Rust core:** All document rules, tree projection, sync protocol orchestration, semantic diffing, and review-state logic reside in pure Rust crates independent of Tauri UI APIs. (`Confirmed`)
- **Academic engineering & Obsidian vault:** Produce the Master Prompt's staged deliverables (Stages 0–7) in an Obsidian-compatible `docs/` directory with full objective-to-requirement-to-test traceability. (`Confirmed`)
- **Reproducible evaluation:** Automated `proptest` convergence/invariant suites, `criterion` benchmarks, ground-truth diff-accuracy scoring (precision/recall/F1), and an ethics-gated usability study. (`Confirmed`)

### 2.2 Non-Goals (Out of Scope)
- **Cloud backends or hosted relay servers:** No central server, paid cloud storage, or always-online relay dependency. (`Confirmed`)
  - *Amendment (`2026-12-21`, user decision, Stage 6f):* a document a user puts live may use iroh's public relays (operated by n0) as an encrypted fallback when no direct path exists; relays forward end-to-end encrypted traffic only, nothing is stored on a server, and Weft runs none; see §5.7a. The bullet above is unchanged for everything else.
- **Accounts, authentication, and access control:** No login system, passwords, roles, permissions, or admin hierarchy. (`Confirmed` / `[Agent call]`)
  - *Amendment (`2026-12-21`, user decision, Stage 6f):* a live document admits only holders of its invite code, whose random secret each connection must prove (§5.7a); this is access to one document, not an account, and there are still no logins, passwords, roles or admin hierarchy. The bullet originally read as above.
- **Full collaborative suite features:** No real-time presence/cursors, threaded comments, push notifications, or binary/media attachments. (`Confirmed`)
  - *Amendment (`2026-12-21`, user decision, Stage 6e):* rich-text/WYSIWYG formatting is no longer a non-goal; see §5.1a. The bullet originally read: "No real-time presence/cursors, threaded comments, push notifications, rich-text/WYSIWYG formatting, or binary/media attachments."
  - *Amendment (`2026-12-21`, user decision, Stage 6f):* real-time presence and cursors, and in-app activity notices for live documents, are no longer non-goals; see §5.7a. Threaded comments, push notifications (outside the app) and binary/media attachments remain out of scope.
- **Pre-merge gated review (PR-style branch blocking):** Incoming changes are not held in a pre-merge staging queue requiring per-op accept/reject before convergence. (`[User decision]`)
- **Automated selective per-change revert:** Reverting individual historical operations via compensating CRDT ops is excluded and documented as future work due to concurrent structural-op dependencies. (`[User decision]`)
  - *Amendment (`2026-12-23`, user decision):* keeping one of several versions of the same words, where people changed them at once, is allowed; see §5.4a.
- **Automated intention inference:** The system never claims to infer *why* an author made an edit unless the author explicitly supplied an optional rationale note. (`Confirmed` / `[User decision]`)

### 2.3 Anti-Goals (Failure Conditions)
- **Silent merges:** Converging peer edits without surfacing a clear, attributed review digest violates the project aim.
- **Reinventing a CRDT engine:** Reimplementing CRDT state merging from scratch instead of building on Automerge.
- **Tauri leakage into domain logic:** Coupling `weft-core` to Tauri runtime state, commands, or webview APIs.
- **Fabricated or overclaimed evidence:** Inventing citations, benchmark figures, diff-accuracy scores, participant feedback, cryptographic authorship guarantees, or inferred author intent.
- **Artificial use-case padding:** Padding the 30+ use-case catalogue with duplicate actions or trivial UI clicks rather than distinct actor goals.

---

## 3. Constraints & Verified Environment Baseline

### 3.1 Repository State (`Confirmed`, verified 2026-12-09)
- **Workspace root:** `c:\Users\Yuuji\weft`
- **Git state:** Branch `main` at initial commit `ba3479b` (`init repo with empty readme`); `README.md` is 0 bytes; no `.gitignore` exists yet.
- **Obsidian configuration:** `.obsidian/` is already initialized at the **repository root** (`app.json`, `appearance.json`, `core-plugins.json`, `workspace.json`), meaning Obsidian opens the repository root as the vault.
- **Source inputs currently outside repo (`Downloads`):**
  - `c:\Users\Yuuji\Downloads\E2400077_E2400067_E2400072_BIT304 - Project Outline.md`
  - `c:\Users\Yuuji\Downloads\FYP_AI_Agent_Master_Prompt.md`

### 3.2 Verified Toolchain & Target Platforms (`Confirmed`)
- **Host OS & tools verified on 2026-12-09:** Windows, `rustc 1.98.1 (48a229cea 2026-09-01)`, `cargo 1.98.1 (797e8a9bc 2026-08-05)`, Node.js `v24.21.0`, pnpm `12.11.2`.
- **Cross-platform targets (from outline):** Windows, macOS, and Linux (validated using a second device or virtual machines).

### 3.3 Process & Governance Constraints (`Confirmed`)
- **Requirements and architecture before implementation:** Stages 0–4 deliverables must be established before substantive product implementation in Stage 6.
- **API verification:** Verify exact Automerge, Tauri, and supporting Rust/JS dependency versions and APIs against official documentation before coding.
- **Git & software engineering discipline (`[User decision]`):** Treat all implementation as real software engineering work—maintain a proper `.gitignore` for build/editor artifacts and make clean, incremental Git commits for each completed task/milestone (do not push to remote unless explicitly requested).
- **UI/UX design & decision boundary (`[User decision]`):** Use the installed `impeccable` skill (`c:\Users\Yuuji\weft\.agent\skills\impeccable\SKILL.md`) during Stage 6 desktop UI/UX design. Ask the user for approval on user-facing UI/UX choices (e.g., custom title bar, visual layout choices); the agent makes purely technical implementation calls autonomously.
- **Human-subject ethics gate:** Do not recruit participants, collect personal data, or run the usability study until applicable university/supervisor ethics approvals and consent forms are satisfied.

---

## 4. Approaches Considered & Selected Approach

Three architectural approaches were evaluated during brainstorming:

### Approach 1: Flat Node-Map + Deterministic Tree Projection + Hybrid State/History Diff (`[User decision]` — Selected)
- **How it works:** Store every node inside a flat Automerge map (`nodes: Map<NodeId, NodeRecord>`) keyed by stable `NodeId` (UUID), with `parent_id`, fractional `order_key`, `title`, Automerge `Text` `body`, and `deleted` tombstone flag. Materialize the user-visible tree via a deterministic projection function that breaks concurrent cycles and resolves orphaned/deleted ancestors consistently across all replicas. Compute the semantic diff by comparing materialized trees at `last_seen_heads` vs. `target_heads` by `NodeId` to classify `add`, `delete`, `rename`, `edit`, and `move`, then walk Automerge's change graph (`get_changes`) for `ActorId`, timestamps, and optional change messages (`commit_with` notes) to attribute each change and flag multi-author or compound conflicts.
- **Trade-offs:** Requires upfront design of fractional ordering and cycle-breaking tree projection, *but* makes `move` a first-class operation (never misclassified as delete+add), preserves deleted node metadata via tombstones for meaningful review, delegates character-level `body` merging to native Automerge `Text`, and keeps evaluation cleanly headless.

### Approach 2: Nested Automerge Maps + Pure Patch-Stream Diff (Rejected)
- **How it works:** Mirror the tree directly as nested Automerge maps/lists (`root -> children -> node -> children`) and derive the semantic diff strictly from Automerge's low-level patch stream between `last_seen_heads` and `target_heads`.
- **Why rejected:** Automerge has no native cross-map `move` primitive. Moving a node between parents becomes copy + delete, breaking concurrent `move + edit` merging and forcing heuristic guessing to separate a true move from delete+add—directly undermining diff accuracy.

### Approach 3: Domain Operation-Log (Event-Sourced) Layer Inside Automerge (Rejected)
- **How it works:** Append domain-level events (`AddNode`, `MoveNode`, `RenameNode`, `EditNode`, `DeleteNode` with author/note) into an Automerge list/set and replay the log to compute both current document state and the review digest.
- **Why rejected:** Effectively reimplements CRDT conflict resolution and state folding on top of Automerge (contrary to Principle 3), loses native Automerge `Text` merging unless hybridized anyway, and degrades replay performance as history grows.

---

## 5. Product & Architectural Decisions

### 5.1 Document Model (`[User decision]`)
- **Single-type hierarchical node tree:** Each document is a single tree of titled plain-text nodes rather than folder/leaf splits or nested block-trees.
- **Node fields:**
  - `id: NodeId` (stable UUID assigned at creation).
  - `parent_id: Option<NodeId>` (`None` for top-level children of the virtual document root).
  - `order_key: String` (fractional indexing key defining sibling order).
  - `title: String` (node heading/name; target of `rename`).
  - `body: Automerge Text` (plain-text content; target of character-level `edit`). *Amended `2026-12-21`: may also hold native Automerge marks and block markers (§5.1a).*
  - `deleted: bool` (tombstone marker; target of `delete`).
- **Supported domain operations:** `add` (create under root or parent), `delete` (tombstone node), `rename` (update `title`), `edit` (update `body` text), and `move` (change `parent_id` and/or `order_key` for reparenting or sibling reordering).

### 5.1a Amendment: Rich Section Text (`[User decision]`, `2026-12-21`, Stage 6e)
- **Editor:** the section body is edited in TipTap on ProseMirror instead of a `<textarea>`; the title and rationale note fields are unchanged.
- **Formatting:** a `body` may carry inline marks (bold, italic, strikethrough, inline code, links to `http`/`https`/`mailto` opened in the system browser) and block markers (paragraph, headings 1–3, bulleted and numbered list items with nesting, quotes), stored natively in the node's existing Automerge `Text`. A body nobody has formatted stays plain.
- **Review:** a formatting change is part of `edit` ("Formatting changed"); the five operations and the five review categories are unchanged.
- **Unchanged:** the single-type node tree, the LAN-only sync protocol, the `.weft` archive format, and every other non-goal in §2.2.
- **Tables (`2026-12-27`):** a section may also hold tables of header and data cells, at the top level of its text. Merged cells, column widths and formulas stay out.
- **Records:** [[Scope-and-Boundaries]] §3, [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]], [[2026-12-21-stage-6e-prosemirror-editor]].

### 5.2 Document Container, Discovery & Multi-Document Workspace (`[Agent call]`)
- One Automerge document corresponds to one logical hierarchical document (`DocumentId`).
- The local workspace manages a directory of independent documents on disk; each document carries its own sync state, history, and review checkpoints, and peers synchronize selected documents by `DocumentId`.
- **Initial document discovery/sharing (`[Agent call]`):** Connected LAN peers exchange a lightweight catalog of documents explicitly marked as shared in that session (by `DocumentId` and title) so a collaborator can pull a new document for the first time without manually copying UUIDs; local `.weft` / Automerge file export and import is also supported as an offline fallback.

### 5.3 Post-Merge Catch-Up Review Model (`[User decision]` & `[Agent call]`)
- **Immediate CRDT convergence (`[User decision]`):** Incoming Automerge changes merge directly into the replica during sync so all connected peers converge without long-lived staging branches.
- **Local `last-seen` checkpoint (`[Agent call]`):** Each replica stores `last_seen_heads: Vec<ChangeHash>` per `(DocumentId, LocalUserId)` in **local persistence outside the shared CRDT document**, ensuring one user's review progress never mutates or leaks into another peer's CRDT state.
- **Self-authored vs. remote changes (`Confirmed`):** Per the Project Outline and Master Prompt, the review digest surfaces *what others changed* since the user's last review checkpoint. Purely self-authored local edits do not create an unreviewed catch-up backlog for the author (unless a node they edited is concurrently modified by a peer, in which case the multi-author conflict is surfaced).
- **Initial document join (`[Agent call]`):** When a peer receives/joins an existing document for the first time, `last_seen_heads` initializes to the fetched `current_heads` so pre-existing document content is not flooded as hundreds of "unreviewed adds," while full history remains inspectable on demand.
- **Distinct lifecycle states (`[Agent call]`):**
  - *Synced:* Automerge has incorporated remote changes up to `current_heads`.
  - *Unreviewed:* Remote-authored changes (or multi-author conflicts) exist between `last_seen_heads` and `current_heads`.
  - *Reviewed:* User explicitly invokes **"Mark reviewed"**, advancing `last_seen_heads` to the **specific `target_heads` snapshot** they just reviewed (not blindly to latest `current_heads`, so if newer peer changes arrive mid-review, those newer changes remain unreviewed in the next digest).

### 5.4 Review Scope ("What + Who + Optional Why", No Revert) (`[User decision]`)
- **What changed:** Semantic diff digest classifying `add`, `delete`, `rename`, `edit`, and `move` per affected node, including old vs. new parent/path context for moves and text diff excerpts for edits.
- **Who changed it:** Author attribution extracted from Automerge change metadata mapped through the actor directory.
- **Continuous auto-commit & optional rationale ("why") (`[User decision]`):** Local edits auto-commit continuously (debounced) to Automerge for immediate offline durability. Authors may optionally invoke **"Checkpoint / Add rationale note"** to attach a short rationale note to their recent un-noted edit batch (exact Automerge commit-grouping/metadata mechanism finalized in Stage 3 ADR). The review UI displays the note when present and explicitly indicates when no rationale note was provided—never fabricating intent.
- **Navigation & inspection:** Clicking a change entry navigates to the affected node in the document tree (or displays preserved tombstoned metadata/context when the node was deleted).
- **No selective revert:** Per-change revert is out of scope (`[User decision]`).

### 5.4a Amendment: Clashing Edits (`[User decision]`, `2026-12-23`)
- **Decision:** Words that several people changed without seeing each other's change are found after the merge, by rules on words, numbers and marks, and shown in the review digest with every version. The user keeps one of them, or both. Nothing is merged, repaired or decided by itself, and no language model is involved.
- **Boundary:** a choice concerns only words that clash and is an ordinary edit by the person who chose. Per-change revert, a gate before the merge and guessing at intent stay out of scope.
- **Study:** clashes are part of the review digest, so `SilentMerge` does not show them; text, storage and sync are the same in both modes.
- **Records:** [[Scope-and-Boundaries]] §3.3, [[ADR-0013-Clashing-Edits]].

### 5.5 Identity & Attribution (`[Agent call]`)
- Each local installation configures a user-chosen `display_name` paired with a local Automerge `ActorId`.
- An in-document `actors: Map<ActorId, ActorProfile>` directory records `display_name` and first-seen/updated metadata so peers see human-readable contributor names without accounts or a central server.
- **Honest edge cases:**
  - If an `ActorId` has no entry in `actors`, the UI displays `Unknown actor (<short-id>)`.
  - If multiple actors share a display name, the short `ActorId` suffix disambiguates them.
  - Self-asserted local names, unauthenticated LAN peers, and device-local timestamps are explicitly documented as trust limitations in the architecture and final report.
  - *Amendment (`2026-12-21`, Stage 6f):* for live documents, each installation also has an iroh endpoint key, used only to address and encrypt connections; attribution still comes from the Automerge `ActorId` and `display_name`. An invite proves a peer was given the code, not who they are.

### 5.6 Concurrent Structural Operations & Ambiguity Handling (`[User decision]` & `[Agent call]`)
- **Tombstone subtree deletion (`[User decision]`):** `delete` sets `deleted = true` on the target node rather than purging the map entry, tombstoning/hiding its entire subtree (matching nested-page deletion semantics) while retaining title/body/parent history so reviewers can inspect what was deleted.
- **Concurrent delete + child add/move rescue (`[User decision]`):** If Peer A deletes parent `P` while Peer B concurrently adds or moves a live child `C` under `P`, deterministic tree projection **rescues `C`** (re-parenting it to `P`'s nearest surviving ancestor or the document root) and surfaces the delete-vs-child conflict transparently in the review digest rather than silently hiding Peer B's concurrent work beneath tombstoned `P`.
- **Cycle-free deterministic tree projection (`[Agent call]`):** Concurrent `move` operations that could introduce a cycle (e.g., Peer A moves X under Y while Peer B moves Y under X) are resolved deterministically by a total-order rule during tree projection so every replica projects the identical valid tree. (Exact algorithm finalized in Stage 1 research + Stage 3 technical spike/ADR and verified via `proptest`.)
- **Transparent compound/conflict reporting (`[Agent call]`):** When multiple operations affect the same node between `last_seen_heads` and `target_heads` (e.g., concurrent `rename` + `move`, concurrent `edit` + `delete`, or multi-author edits to the same node), the digest reports all contributing semantic facets, all contributing authors, and a conflict/compound indicator rather than flattening them into a misleading single label.

### 5.7 LAN Peer-to-Peer Synchronization & Transport (`[User decision]` & `[Agent call]`)
- **Transport abstraction (`[Agent call]`):** `weft-core` defines a transport-agnostic `SyncTransport` boundary driving Automerge's native `sync::State` message exchange.
- **LAN implementation (`[User decision]` + `[Agent call]`):** `weft-sync` implements direct peer-to-peer sync over WebSocket/TCP with:
  - **Manual `IP:port` connection** always supported (ensuring reliable operation across VMs, macOS/Windows/Linux firewalls, and networks where multicast is blocked).
  - **Optional mDNS peer discovery** on the local subnet for convenience.
- **Sync cadence (`[User decision]`):** Synchronization defaults to **on-demand LAN sync sessions** (explicit user trigger / connect-and-sync), producing clean discrete catch-up digests, preventing mid-typing cursor disruption, and keeping Review Mode vs. Silent-Merge Mode cleanly comparable in the usability study (with an optional auto-sync toggle kept extensible).
- **Resilience (`[Agent call]`):** Interrupted transfers preserve partial Automerge sync progress safely on disk; reconnecting resumes convergence cleanly from updated heads.

### 5.7a Amendment: Opt-In Live Collaboration over LAN and Internet (`[User decision]`, `2026-12-21`, Stage 6f)
- **Cadence:** on-demand LAN sync (§5.7) is unchanged and stays the default. A user may put a document **live**; changes to a live document are sent to its other members as they are committed, which is the "optional auto-sync" §5.7 kept extensible, now per document and opt-in.
- **Transport:** `weft-sync` adds a live engine on iroh: QUIC connections addressed by public key, over the LAN, a hole-punched internet path, or an encrypted relay; a full mesh of links running Automerge's `sync::State` exchange continuously. `weft-core` stays free of networking.
- **Access:** an invite code carrying a random room secret, proven on every connection, on the LAN and the internet alike. Names stay self-asserted (§5.5).
- **Presence:** carets with first names that fade when idle, people counts and avatars, outline presence, follow, connection details, and activity notices. Presence is never stored in the document.
- **Study:** live works in `Review` and `SilentMerge` alike, and only `Review` shows the digest; study tasks run on on-demand sync with documents not live (§5.9).
- **Records:** [[Scope-and-Boundaries]] §3, [[ADR-0011-Live-Collaboration-over-iroh]], [[2026-12-21-stage-6f-live-collaboration]].

### 5.8 Workspace & Crate Architecture (`[Agent call]`)
A Cargo workspace + Tauri desktop app enforcing strict core/UI separation:

| Component | Path | Responsibility | Dependency Constraint |
|---|---|---|---|
| Core library | `crates/weft-core` | Document model, Automerge wrapper, deterministic tree projection, semantic diff & attribution engine, `last_seen` review state, persistence & transport traits | **Zero Tauri or UI dependencies** |
| LAN sync | `crates/weft-sync` | Direct WebSocket/TCP peer listener/client + optional mDNS discovery implementing `weft-core` sync traits | Depends on `weft-core` |
| Evaluation suite | `crates/weft-eval` | Headless `proptest` convergence/invariant tests, `criterion` benchmarks, ground-truth diff-accuracy precision/recall/F1 harness | Depends on `weft-core` (+ optional `weft-sync`) |
| Desktop client | `apps/desktop` | Tauri Rust boundary (`src-tauri`) + thin **React + TypeScript + Vite** frontend for tree editing, optional rationale checkpointing, LAN peer sync, review digest panel, and toggleable silent-merge study mode | Consumes `weft-core` & `weft-sync` |

### 5.9 Usability Study Baseline (`[Agent call]`)
- **Design:** Within-subjects counterbalanced evaluation with ~8–12 volunteers (pending university/supervisor ethics approval).
- **Condition A (Treatment):** **Weft Review Mode** — semantic review digest panel enabled, showing attributed `add`/`delete`/`rename`/`edit`/`move` changes and optional author notes since `last-seen`.
- **Condition B (Conventional Baseline):** **Weft Silent-Merge Mode** — the *same* Weft desktop UI, document tree, and on-demand LAN sync workflow, with the review digest panel hidden/disabled so remote edits merge silently after sync like a conventional collaborative tool without a catch-up review layer.
- **Rationale:** Comparing two modes of the same interface eliminates visual/editor confounding and isolates the causal effect of the review layer on change-identification speed and accuracy.

### 5.10 Obsidian Vault & Git Hygiene (`[Agent call]`)
- Follow the Master Prompt's `docs/` structure (`docs/00-Home.md`, `00-project/`, `01-research/`, `02-requirements/`, `03-planning/`, `04-architecture/`, `05-quality-and-evaluation/`, `06-implementation/`, `07-final-report/`) with YAML frontmatter, `[[Wikilinks]]`, Mermaid diagrams, and stable IDs (`FR-`, `NFR-`, `UC-`, `ADR-`, `RISK-`).
- Because `.obsidian/` is at the repository root, add a root `.gitignore` (at Stage 0) ignoring build outputs (`target/`, `node_modules/`, `dist/`) and ephemeral Obsidian workspace state (`.obsidian/workspace.json`) while keeping `docs/` cleanly navigable as an Obsidian vault.

---

## 6. Staged Delivery Alignment (Master Prompt Stages 0–7)

Execution after approval of this design document follows the Master Prompt's gated sequence (`Confirmed`):

1. **Stage 0 — Baseline:** `.gitignore`, `README.md`, `docs/00-Home.md`, `Repository-Baseline.md`, `Project-Charter.md`, `Scope-and-Boundaries.md`, `Stakeholders-and-Actors.md`, `Project-Glossary.md`, `Documentation-Conventions.md`, `Open-Questions-and-Assumptions.md`, `Change-Log.md`.
   - *Exit criteria:* Approved aim and all 7 objectives represented accurately; confirmed facts separated from proposals/unknowns; repo and Obsidian structure established.
2. **Stage 1 — Research & Gap Validation:** `Research-Plan.md`, verified `Literature-Review.md`, `Related-Systems-Review.md`, `Source-Register.md` (primary sources + current Automerge Rust API verification).
   - *Exit criteria:* Technical claims source-backed with verified bibliographic details; gap between raw Automerge convergence and semantic review made explicit.
3. **Stage 2 — Requirements Engineering:** `Requirements-Overview.md`, `Functional-Requirements.md` (`FR-*`), `Non-Functional-Requirements.md` (`NFR-*`), `Use-Case-Catalogue.md` (**≥30 distinct actor-goal use cases, targeting 35–40**), `Use-Case-Diagram.md`, `Acceptance-Criteria.md`, `Requirements-Traceability-Matrix.md`.
   - *Exit criteria:* Use-case count ≥30 without duplicates; all requirements atomic, testable, and traced (`Objective → Actor → UC → FR → AC → Test → Evaluation`); explicit scope boundaries.
4. **Stage 3 & 4 — Architecture & Planning:** Component/data/sync/diff/identity/persistence design docs, Mermaid diagrams, ADRs (including technical spike on tree move/cycle resolution), WBS, milestones, risk register, Definition of Ready/Done.
   - *Exit criteria:* Every major requirement mapped to a component; core/UI boundary verified; concurrent structural-op semantics specified; attribution and `last-seen` unambiguous; dependencies and evaluation tasks scheduled before Stage 6 coding begins.
5. **Stage 5 & 6 — Verification Plan & Incremental Vertical Slice:** Test/benchmark/diff-accuracy/usability protocols developed alongside vertical-slice implementation (`weft-core` model + persistence → `proptest` convergence → `weft-sync` LAN transport → `last_seen` & semantic diff → Tauri UI).
   - *Target evaluation scale (`[Agent call]`):* In keeping with the Master Prompt's rule against arbitrary upfront thresholds, `weft-eval` benchmarks will sweep graduated workload profiles (e.g., 50 / 500 / 2,000 nodes and 100 / 1,000 / 10,000 accumulated changes) to empirically characterize sync time, memory, and storage growth; standard in-memory tree projection and React rendering are assumed sufficient for typical documents (<2,000 nodes) unless benchmarks reveal a bottleneck.
6. **Stage 7 — Final Evaluation & Reporting:** Full test suite re-run, `criterion` benchmarks, diff-accuracy scoring, ethics-gated usability study, findings/limitations/trade-offs, and final report outline.

---

## 7. What's Left to the Builder (Deferred to Stages 1–6 / ADRs)

The following technical details are deliberately left open for research, technical spikes, and ADR documentation during planning and Stage 1–4 execution:
- **Exact pinned dependency versions:** Verify latest stable APIs and licenses for `automerge`, `tauri`, `tokio-tungstenite` (or alternative LAN transport crate), `mdns-sd`, `proptest`, `criterion`, and frontend packages before coding.
- **Fractional indexing & sibling tie-breaking:** Exact string/byte key generation and deterministic tie-breaking when two peers insert at the exact same sibling position concurrently.
- **Exact move-tree cycle-resolution algorithm:** Specific Kleppmann-style or deterministic total-order projection rule, validated via a Stage 3 spike and `proptest` before finalizing `weft-core`.
- **Local persistence format:** Exact storage backend for Automerge document bytes, sync state, and `last_seen_heads` (e.g., atomic files per document vs. embedded SQLite) and crash-safe write ordering.
- **UI layout & visual craft:** Exact desktop layout, tree visualization, diff card formatting, and silent-merge mode toggle placement.
- **University submission & ethics specifics:** Final report formatting template and institutional ethics approval workflow, to be incorporated when supplied by the team.
