---
title: Functional Requirements
status: Proposed
created: 2026-12-09
updated: 2026-12-23
tags:
  - weft
  - stage-2
  - functional-requirements
  - requirements
related:
  - "[[00-Home]]"
  - "[[Project-Charter]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[Project-Glossary]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Literature-Review]]"
  - "[[Related-Systems-Review]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Requirements-Overview]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Use-Case-Catalogue]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[ADR-0012-Split-View-Panes]]"
  - "[[ADR-0013-Clashing-Edits]]"
---

# Functional Requirements

> **Status:** `Proposed` (Contains `Approved` requirements directly mandated by [[Project-Charter]] / [[Project-Outline-Reference]] and `[User decision]` rules in [[2026-12-09-weft-design]]—with zero `OQ-*`, `[Agent call]`, or `Proposed` dependencies—alongside `Proposed` requirements whose mechanisms or dependencies rely on `[Agent call]` choices, Stage 3 ADRs `OQ-01`..`OQ-08`, or `Proposed` upstream requirements.)

This specification defines 57 atomic, testable functional requirements (`FR-001`..`FR-057`) organized across thirteen cohesive groups. Detailed actor-goal flows (`UC-001`..`UC-058`) reside in [[Use-Case-Catalogue]], and observable verification steps (`AC-001`..`AC-032`, `AC-045`..`AC-061`, `AC-065`..`AC-075`) reside in [[Acceptance-Criteria]]. Group 8 (`FR-033`, `FR-034`) was added in Stage 6d (`2026-12-17`) by user decision ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]); Group 9 (`FR-035`, `FR-036`) and the `FR-006` amendment were added in Stage 6e (`2026-12-21`) by user decision ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]); Group 10 (`FR-037`..`FR-046`) was added in Stage 6f (`2026-12-21`) by user decision ([[ADR-0011-Live-Collaboration-over-iroh]]); Group 11 (`FR-047`..`FR-052`) was added with the interface overhaul (`2026-12-22`) at the user's request ([[ADR-0012-Split-View-Panes]]); `FR-048`..`FR-052` and the amendments of `FR-029`, `FR-034`, `FR-036` and `FR-047` followed from the user's review of it the same day ([[Development-Log]] §8.12); Group 12 (`FR-053`, `FR-054`) was added on `2026-12-23` by user decision ([[ADR-0013-Clashing-Edits]]); Group 13 (`FR-055`..`FR-057`) was added on `2026-12-25` by user decision ([[Packaging]], [[Releasing]]). Explicit scope exclusions are documented in [[Requirements-Overview]] and [[Scope-and-Boundaries]].

---

## Group 1: Workspace & Hierarchical Document Lifecycle (`FR-001`..`FR-004`)

### FR-001: Create Local Hierarchical Document

- **Statement:** The system shall allow the local user (`ACT-1`) to create a new local hierarchical document initialized with a unique document identifier, an Automerge document container, and a virtual root namespace.
- **Rationale / Source:** Establishes the local-first Automerge document root required for offline authoring (`OBJ-3`, [[2026-12-09-weft-design]] §5.1).
- **MoSCoW Priority:** `Must` — Foundational prerequisite for all authoring and review tasks (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-001`
- **Dependencies & Related Use Cases:** Dependencies: None | Related UCs: `UC-001`
- **Status:** `Approved`

### FR-002: Open Existing Local Document

- **Statement:** The system shall allow the local user (`ACT-1`) to select and open an existing persisted document from the local workspace, loading its Automerge history, materialized node tree, and local `last_seen_heads` state.
- **Rationale / Source:** Required to resume offline work and inspect catch-up status across sessions (`OBJ-3`, `OBJ-4`, [[2026-12-09-weft-design]] §5.2–§5.3, `OQ-03`).
- **MoSCoW Priority:** `Must` — Core workspace retrieval path (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-002`
- **Dependencies & Related Use Cases:** Dependencies: `FR-001`, `FR-012` | Related UCs: `UC-002`, `UC-011`
- **Status:** `Proposed`

### FR-003: View and Navigate Hierarchical Document Tree

- **Statement:** The system shall render the live (non-tombstoned) hierarchical node tree in sibling order and allow the local user (`ACT-1`) to expand, collapse, and select nodes to inspect their `title`, plain-text `body`, and parent path.
- **Rationale / Source:** Provides direct inspection of the single-type hierarchical document model (`OBJ-3`, [[2026-12-09-weft-design]] §5.1, `ASM-03`).
- **MoSCoW Priority:** `Must` — Required to read and edit hierarchical documents (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-003`
- **Dependencies & Related Use Cases:** Dependencies: `FR-001` | Related UCs: `UC-003`
- **Status:** `Approved`

### FR-004: Multi-Document Workspace Isolation by `DocumentId`

- **Statement:** The system shall isolate each document inside the local workspace by its unique `DocumentId` so that edits, Automerge histories, peer sync states, and `last_seen_heads` checkpoints of one document never leak into or overwrite another document.
- **Rationale / Source:** Enables managing multiple independent documents in one workspace directory without cross-document interference (`OBJ-2`, [[2026-12-09-weft-design]] §5.2).
- **MoSCoW Priority:** `Should` — Supports practical multi-document collaboration after single-document MVP validation (Release Tier: `Evaluation / Extended`).
- **Acceptance Criteria:** `AC-004`
- **Dependencies & Related Use Cases:** Dependencies: `FR-001`, `FR-002` | Related UCs: `UC-001`, `UC-002`, `UC-019`
- **Status:** `Proposed`

---

## Group 2: Node & Tree Mutations (`FR-005`..`FR-010`)

### FR-005: Add Node at Root or Beneath Parent

- **Statement:** The system shall allow the local user (`ACT-1`) to create a new node at the document root (`parent_id = None`) or beneath an existing live parent node, initializing a unique UUID `NodeId`, a `title`, an Automerge `Text` `body`, `deleted = false`, and an initial sibling position.
- **Rationale / Source:** Implements the `add`/`create` structural operation on flat-map tree nodes (`OBJ-3`, [[2026-12-09-weft-design]] §5.1, `[SRC-16]`).
- **MoSCoW Priority:** `Must` — One of the five core operations in [[Project-Charter]] (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-005`
- **Dependencies & Related Use Cases:** Dependencies: `FR-001`, `FR-003` | Related UCs: `UC-004`
- **Status:** `Approved`

### FR-006: Edit Node Body Text via Automerge `Text`

- **Statement:** The system shall allow the local user (`ACT-1`) to insert, replace, and delete text characters within a live node's `body` backed by an Automerge `Text` CRDT object (`edit` operation), through the section body editor.
- **Amendment (`2026-12-21`, Stage 6e, [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]):** The body editor is TipTap on ProseMirror instead of a `<textarea>`. Original statement, superseded: *"…insert, replace, and delete plain-text characters within a live node's `body`…"*. Text editing semantics are unchanged; formatting is the separate `FR-035`.
- **Rationale / Source:** Implements character-level collaborative text editing without interleaving regressions (`OBJ-3`, [[Literature-Review]] §2–§3, `[SRC-08]`, `[SRC-17]`).
- **MoSCoW Priority:** `Must` — One of the five core operations in [[Project-Charter]] (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-006`
- **Dependencies & Related Use Cases:** Dependencies: `FR-005` | Related UCs: `UC-005`
- **Status:** `Approved`

### FR-007: Rename Node Title

- **Statement:** The system shall allow the local user (`ACT-1`) to update a live node's `title` string while preserving its immutable `NodeId`, `body` content, `parent_id`, and child subtree (`rename` operation).
- **Rationale / Source:** Implements explicit title updates distinct from content edits and structural moves (`OBJ-3`, [[2026-12-09-weft-design]] §5.1).
- **MoSCoW Priority:** `Must` — One of the five core operations in [[Project-Charter]] (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-007`
- **Dependencies & Related Use Cases:** Dependencies: `FR-005` | Related UCs: `UC-006`
- **Status:** `Approved`

### FR-008: Delete Node and Subtree via Tombstone

- **Statement:** The system shall mark a selected node's `deleted` attribute as `true` when deleted by the local user (`ACT-1`), removing the node and its descendant subtree from the live tree projection while retaining its `NodeId`, `title`, `body`, and prior ancestry metadata in Automerge state for review inspection and concurrent conflict resolution (`delete` operation).
- **Rationale / Source:** Preserves nested-page deletion semantics and reviewable deletion metadata without destroying concurrent peer context (`OBJ-3`, `OBJ-4`, [[2026-12-09-weft-design]] §5.6).
- **MoSCoW Priority:** `Must` — One of the five core operations in [[Project-Charter]] (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-008`
- **Dependencies & Related Use Cases:** Dependencies: `FR-005` | Related UCs: `UC-007`
- **Status:** `Approved`

### FR-009: Move Node to Different Parent

- **Statement:** The system shall allow the local user (`ACT-1`) to reparent a live node by updating its `parent_id` (and target sibling position) to another live node or the document root while preserving its `NodeId`, `title`, `body`, and attached descendants (`move` operation), and shall reject local move requests that place a node beneath itself or any of its own live descendants.
- **Rationale / Source:** Delivers identity-preserving hierarchical reparenting rather than delete-plus-recreate (`OBJ-3`, [[Related-Systems-Review]] §4, `[SRC-04]`, `[SRC-10]`).
- **MoSCoW Priority:** `Must` — One of the five core operations in [[Project-Charter]] (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-009`
- **Dependencies & Related Use Cases:** Dependencies: `FR-005` | Related UCs: `UC-008`
- **Status:** `Approved`

### FR-010: Reorder Sibling Nodes via Fractional `order_key`

- **Statement:** The system shall allow the local user (`ACT-1`) to reorder a live node among its siblings sharing the same parent by updating that node's fractional `order_key` (with a deterministic tie-breaker when identical bounds occur concurrently), without rewriting sibling node records.
- **Rationale / Source:** Enables ordered tree presentation and concurrent sibling insertion without full-list renumbering (`OBJ-3`, [[Literature-Review]] §2, `[SRC-07]`, `[SRC-16]`, `OQ-04`).
- **MoSCoW Priority:** `Should` — Extends structural `move` semantics to intra-level sibling order while Stage 3 ADR resolves `OQ-04` (Release Tier: `Evaluation / Extended`).
- **Acceptance Criteria:** `AC-010`
- **Dependencies & Related Use Cases:** Dependencies: `FR-005`, `FR-009` | Related UCs: `UC-009`
- **Status:** `Proposed`

---

## Group 3: Offline-First Durability & Crash Recovery (`FR-011`..`FR-014`)

### FR-011: Continuous Debounced Auto-Commit

- **Statement:** The system shall commit local node mutations (`add`, `edit`, `rename`, `delete`, `move`) to the local Automerge document automatically on a debounced commit cadence so that edits persist without manual commit or save actions.
- **Rationale / Source:** Eliminates author commit burden during continuous editing (`OBJ-3`, [[Literature-Review]] §5, `[SRC-11]`, [[2026-12-09-weft-design]] §5.4, `OQ-02`).
- **MoSCoW Priority:** `Must` — Essential for local-first editing ergonomics and crash safety (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-011`
- **Dependencies & Related Use Cases:** Dependencies: `FR-005`..`FR-009` | Related UCs: `UC-010`, `UC-024`
- **Status:** `Proposed`

### FR-012: Local Persistence Outside Network Dependency

- **Statement:** The system shall persist Automerge document binary state, encoded per-peer `sync::State`, local actor profile metadata, and per-`(DocumentId, LocalUserId)` `last_seen_heads` in local storage (`ACT-3`) without initiating network calls, keeping `last_seen_heads` strictly outside the shared Automerge CRDT state.
- **Rationale / Source:** Guarantees primary local ownership and prevents one collaborator's review progress from leaking into another peer's CRDT state (`OBJ-3`, `OBJ-4`, [[2026-12-09-weft-design]] §5.3, `[SRC-01]`, `OQ-03`).
- **MoSCoW Priority:** `Must` — Core architectural rule separating shared CRDT history from private review state (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-012`
- **Dependencies & Related Use Cases:** Dependencies: `FR-001` | Related UCs: `UC-010`, `UC-011`
- **Status:** `Proposed`

### FR-013: Non-Blocking Offline Peer Detection

- **Statement:** The system shall detect unreachable LAN peers or unavailable local-network interfaces during peer discovery or sync initiation and present a clear connection status message without blocking, freezing, or discarding local document authoring or review workflows.
- **Rationale / Source:** Enforces offline-first independence so network failures never interrupt local work (`OBJ-3`, `[SRC-01]`).
- **MoSCoW Priority:** `Must` — Required by offline-first reliability principles (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-013`
- **Dependencies & Related Use Cases:** Dependencies: `FR-001` | Related UCs: `UC-012`, `UC-013`
- **Status:** `Approved`

### FR-014: Safe Restart Reload and Storage-Error Recovery

- **Statement:** The system shall restore persisted Automerge documents, `sync::State`, and `last_seen_heads` intact across application restarts, and when a local read or write fails (such as permission errors, exhausted storage, or corrupted payloads), shall abort the failing write atomically, leave prior valid persisted state intact, and report an explicit recovery diagnostic.
- **Rationale / Source:** Protects local-first data durability against unexpected crashes or host filesystem faults (`OBJ-3`, `OBJ-4`, `OQ-03`).
- **MoSCoW Priority:** `Must` — Prevents silent data loss or torn checkpoints during offline work (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-014`
- **Dependencies & Related Use Cases:** Dependencies: `FR-012` | Related UCs: `UC-011`, `UC-015`
- **Status:** `Proposed`

---

## Group 4: Direct LAN P2P Sync & Convergence (`FR-015`..`FR-020`)

### FR-015: Local `display_name` and `ActorId` Identity Configuration

- **Statement:** The system shall allow the local user (`ACT-1`) to configure a local `display_name` associated with their installation's Automerge `ActorId` (documents that arrive by import, join or sync each get an `ActorId` of their own; amended `2026-12-22`) and record that profile in an in-document `actors` directory upon authoring or joining without requiring registration or centralized identity infrastructure.
- **Rationale / Source:** Supplies human-readable collaborator names within local-first unauthenticated LAN scope (`OBJ-4`, [[Stakeholders-and-Actors]] §4, `OQ-07`).
- **MoSCoW Priority:** `Must` — Required for attributed digests (`OBJ-4`) (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-015`
- **Dependencies & Related Use Cases:** Dependencies: `FR-001`, `FR-012` | Related UCs: `UC-016`, `UC-028`
- **Status:** `Proposed`

### FR-016: Direct LAN Peer Connection via Manual `IP:port`

- **Statement:** The system shall bind a local LAN transport listener (`ACT-4`), expose the active local listening address and port, and allow the local user (`ACT-1`) to initiate a direct peer-to-peer connection to a collaborating LAN peer (`ACT-2`) by entering a target `IP:port` address.
- **Rationale / Source:** Ensures reliable LAN peer pairing across Windows, macOS, Linux, VMs, and networks where multicast traffic is blocked (`OBJ-4`, [[2026-12-09-weft-design]] §5.7, `ASM-05`).
- **MoSCoW Priority:** `Must` — Mandatory baseline transport path for LAN P2P synchronization (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-016`
- **Dependencies & Related Use Cases:** Dependencies: `FR-013` | Related UCs: `UC-018`
- **Status:** `Approved`

### FR-017: Optional mDNS LAN Peer Discovery

- **Statement:** The system shall allow the local user (`ACT-1`) to enable optional mDNS service advertisement and discovery (`ACT-4`) on the local subnet to list nearby active Weft peers alongside manual `IP:port` entry, keeping that list current while the LAN Sync window is open (a peer that turns discovery off disappears and one that returns appears, with nothing to press; amended `2026-12-22`), while operating normally if mDNS is disabled or blocked.
- **Rationale / Source:** Improves local subnet peer selection convenience without compromising reliability in multicast-restricted environments (`OBJ-4`, [[2026-12-09-weft-design]] §5.7, `[SRC-23]`).
- **MoSCoW Priority:** `Could` — Convenience enhancement backed by mandatory `FR-016` manual connection (Release Tier: `Evaluation / Extended`).
- **Acceptance Criteria:** `AC-017`
- **Dependencies & Related Use Cases:** Dependencies: `FR-016` | Related UCs: `UC-017`
- **Status:** `Proposed`

### FR-018: Session-Shared Document Catalog Exchange and Initial Pull

- **Statement:** The system shall allow connected peers (`ACT-1`, `ACT-2`) to mark selected workspace documents as shared for the current LAN session, exchange a lightweight catalog listing shared `DocumentId` values and document titles, and pull a remote document for first-time collaboration without manual UUID transcription.
- **Rationale / Source:** Solves initial multi-peer document onboarding over direct LAN sessions without central servers (`OBJ-4`, [[2026-12-09-weft-design]] §5.2).
- **MoSCoW Priority:** `Should` — Simplifies multi-peer onboarding alongside `.weft` import fallback (Release Tier: `Evaluation / Extended`).
- **Acceptance Criteria:** `AC-018`
- **Dependencies & Related Use Cases:** Dependencies: `FR-004`, `FR-016` | Related UCs: `UC-019`
- **Status:** `Proposed`

### FR-019: On-Demand Automerge `sync::State` Exchange and Convergence

- **Statement:** The system shall execute an on-demand bidirectional synchronization session (`ACT-4`) for a selected document upon explicit user trigger (`ACT-1`), exchanging Automerge `sync::State` messages (`SyncDoc::generate_sync_message` / `receive_sync_message`) with a connected peer (`ACT-2`) until both replicas hold identical `current_heads`, merging incoming remote changes immediately into the local Automerge replica.
- **Rationale / Source:** Implements discrete catch-up synchronization sessions that avoid mid-typing disruption and preserve study-mode comparability (`OBJ-4`, [[2026-12-09-weft-design]] §5.3 & §5.7, [[Literature-Review]] §3, `[SRC-15]`, `[SRC-17]`).
- **MoSCoW Priority:** `Must` — Core synchronization mechanism required by `OBJ-4` (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-019`
- **Dependencies & Related Use Cases:** Dependencies: `FR-012`, `FR-016` | Related UCs: `UC-013`, `UC-020`
- **Status:** `Proposed`

### FR-020: Interrupted Sync Transfer Persistence and Incremental Resume

- **Statement:** The system shall persist partially synchronized Automerge document changes and updated per-peer `sync::State` payloads (`encode`/`decode`) when a LAN sync session drops mid-transfer, and resume incremental convergence from the updated heads upon reconnection without duplicating or losing changes.
- **Rationale / Source:** Ensures resilience against flaky wireless links or closed peer windows during multi-change sync (`OBJ-4`, [[2026-12-09-weft-design]] §5.7, `[SRC-17]`, `OQ-03`).
- **MoSCoW Priority:** `Should` — Critical reliability property for real-world offline-first synchronization (Release Tier: `Evaluation / Extended`).
- **Acceptance Criteria:** `AC-020`
- **Dependencies & Related Use Cases:** Dependencies: `FR-012`, `FR-014`, `FR-019` | Related UCs: `UC-013`, `UC-014`
- **Status:** `Proposed`

---

## Group 5: Concurrent Structural-Op Projection (`FR-021`..`FR-023`)

### FR-021: Deterministic `Text` and Title Convergence

- **Statement:** The system shall converge concurrent offline `edit` operations on a node's Automerge `Text` `body` and concurrent `rename` updates on its `title` to identical canonical values across all replicas once synchronized, independent of message arrival order.
- **Rationale / Source:** Delivers Automerge Strong Eventual Consistency for node content and scalar attributes (`OBJ-3`, `OBJ-5`, `[SRC-02]`, `[SRC-08]`, `[SRC-17]`; triggered over LAN via `FR-019` or headless merge via `FR-032`).
- **MoSCoW Priority:** `Must` — Core correctness invariant verified by `weft-eval` (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-021`
- **Dependencies & Related Use Cases:** Dependencies: `FR-006`, `FR-007` | Related UCs: `UC-021`
- **Status:** `Approved`

### FR-022: Deterministic Move-Cycle Resolution During Projection

- **Statement:** The system shall apply a deterministic total-order cycle-breaking projection rule whenever concurrent `move` operations introduce parent-pointer cycles in the merged Automerge `nodes` map, producing an identical cycle-free tree across all converged replicas and flagging affected moves for review visibility.
- **Rationale / Source:** Prevents disconnected cycles under concurrent `move` operations without reimplementing a custom CRDT inside Automerge (`OBJ-3`, `OBJ-5`, [[Literature-Review]] §4, `[SRC-04]`, `OQ-01`).
- **MoSCoW Priority:** `Must` — Essential structural safety guarantee for concurrent `move` operations (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-022`
- **Dependencies & Related Use Cases:** Dependencies: `FR-009`, `FR-019` | Related UCs: `UC-022`
- **Status:** `Proposed`

### FR-023: Concurrent Delete and Child Rescue with Conflict Flagging

- **Statement:** The system shall rescue any live (non-tombstoned) child node whose `parent_id` points to a concurrently tombstoned (`deleted = true`) parent by projecting that child deterministically under the nearest surviving non-deleted ancestor (or document root `None`), and shall emit an explicit delete-vs-child conflict marker in the semantic review digest.
- **Rationale / Source:** Prevents silent hiding of a collaborator's concurrent work beneath a deleted ancestor while preserving subtree deletion semantics (`OBJ-3`, `OBJ-4`, [[2026-12-09-weft-design]] §5.6, `OQ-01`).
- **MoSCoW Priority:** `Must` — Explicit `[User decision]` protecting concurrent collaborative edits against silent loss (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-023`
- **Dependencies & Related Use Cases:** Dependencies: `FR-008`, `FR-009`, `FR-019` | Related UCs: `UC-023`, `UC-029`
- **Status:** `Proposed`

---

## Group 6: Review Layer, `last_seen` & Semantic Diff (`FR-024`..`FR-030`)

### FR-024: Local External `last_seen_heads` Tracking and First-Join Initialization

- **Statement:** The system shall track a snapshot-pinned `last_seen_heads: Vec<ChangeHash>` pointer per `(DocumentId, LocalUserId)` in external local storage (`ACT-3`)—never advancing automatically on edits or sync, and updating only upon explicit review acknowledgement (`FR-030`)—while initializing `last_seen_heads` to the fetched `current_heads` upon initial receipt or join of an existing document and keeping prior full document history inspectable on demand.
- **Rationale / Source:** Anchors asynchronous catch-up review to each user's personal review frontier without flooding initial collaborators with historical `add` entries (`OBJ-4`, [[2026-12-09-weft-design]] §5.3, `[SRC-13]`).
- **MoSCoW Priority:** `Must` — Central requirement of Weft's per-user catch-up state machine (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-024`
- **Dependencies & Related Use Cases:** Dependencies: `FR-012`, `FR-019` | Related UCs: `UC-019`, `UC-025`, `UC-031`
- **Status:** `Proposed`

### FR-025: Exclusion of Solo Self-Authored Edits from Catch-Up Backlog

- **Statement:** The system shall exclude purely self-authored local commits from generating an unreviewed remote catch-up backlog for their own author (`ACT-1`), while retaining any node where local edits and remote peer edits intersect concurrently as a multi-author review entry.
- **Rationale / Source:** Aligns digest relevance with [[Project-Charter]]'s requirement to review *what peers changed* since last review while never hiding concurrent collisions (`OBJ-4`, [[2026-12-09-weft-design]] §5.3, `OQ-07`).
- **MoSCoW Priority:** `Must` — Prevents review fatigue from self-generated local commits (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-025`
- **Dependencies & Related Use Cases:** Dependencies: `FR-015`, `FR-024` | Related UCs: `UC-025`, `UC-029`
- **Status:** `Proposed`

### FR-026: Optional Rationale Note Checkpointing for Local Edit Batches

- **Statement:** The system shall provide an optional "Checkpoint / Add rationale note" action allowing the local user (`ACT-1`) to attach a short explicit rationale string to a recent batch of local edits for peer inspection, without requiring rationale input to continue editing or syncing.
- **Rationale / Source:** Supports low-burden optional "why" communication grounded in workspace awareness research without author friction (`OBJ-4`, [[Literature-Review]] §5, `[SRC-11]`, `[SRC-17]`, `OQ-02`).
- **MoSCoW Priority:** `Should` — Strengthens optional rationale transparency while Stage 3 ADR finalizes `OQ-02` batch-metadata storage (Release Tier: `Evaluation / Extended`).
- **Acceptance Criteria:** `AC-026`
- **Dependencies & Related Use Cases:** Dependencies: `FR-011`, `FR-015` | Related UCs: `UC-024`, `UC-028`
- **Status:** `Proposed`

### FR-027: Hybrid Semantic Diff Classification and Move-Path Context

- **Statement:** The system shall compute a semantic diff comparing the materialized trees at `last_seen_heads` and `target_heads` aligned by stable `NodeId`, classifying node deltas into `add`, `delete`, `rename`, `edit`, and `move` categories, and providing both prior and new parent paths for `move` entries plus plain-text diff excerpts for `edit` entries.
- **Rationale / Source:** Bridges raw Automerge `Patch` streams to user-comprehensible tree semantics (`OBJ-4`, [[Related-Systems-Review]] §4, `[SRC-09]`, `[SRC-10]`, `[SRC-13]`, `OQ-08`).
- **MoSCoW Priority:** `Must` — Core technical contribution of Weft's review layer (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-027`
- **Dependencies & Related Use Cases:** Dependencies: `FR-022`, `FR-023`, `FR-024` | Related UCs: `UC-025`, `UC-026`, `UC-027`
- **Status:** `Proposed`

### FR-028: Honest Actor Attribution, Missing-Note Indicators, and Compound Conflict Flagging

- **Statement:** The system shall generate an attributed change digest from Automerge change history (`get_changes`) that displays each contributor's `display_name` (disambiguated by short `ActorId` suffix when names collide, or `Unknown actor (<short-id>)` when unmapped), shows explicit author rationale notes when recorded or `"No rationale note provided"` when absent, and flags nodes impacted by multiple operations or multiple authors with all contributing facets and authors rather than flattening them.
- **Rationale / Source:** Prevents fabricated intent, unmapped identity guesswork, and misleading single-label summaries on concurrent compound edits (`OBJ-4`, `OBJ-7`, [[Stakeholders-and-Actors]] §4, `[SRC-05]`, `OQ-07`, `OQ-08`; optionally incorporates rationale metadata produced via `FR-026` when present, falling back to `"No rationale note provided"` when absent).
- **MoSCoW Priority:** `Must` — Enforces truthful attribution and multi-author visibility (`OBJ-4`, [[Scope-and-Boundaries]], [[Stakeholders-and-Actors]] §4, [[2026-12-09-weft-design]] §5.4–§5.5) (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-028`
- **Dependencies & Related Use Cases:** Dependencies: `FR-015`, `FR-027` | Related UCs: `UC-028`, `UC-029`
- **Status:** `Proposed`

### FR-029: Digest-to-Node Navigation and Tombstoned Context Inspection

- **Statement:** The system shall allow the local user (`ACT-1`) to select any change entry in the review digest to focus and reveal the affected node in the current document tree, or—when the target node is tombstoned (`deleted = true`)—open an inspection view showing preserved pre-deletion `title`, `body`, prior parent path, and deletion metadata. Opening an entry to read its details shall not move the editor; an action of its own, **Go to section**, does (amended `2026-12-22`; the marks it leaves are `FR-048`).
- **Rationale / Source:** Connects review awareness directly to document context including deleted subtrees (`OBJ-4`, [[2026-12-09-weft-design]] §5.4 & §5.6, `[SRC-13]`).
- **MoSCoW Priority:** `Must` — Essential usability link between change digest and document tree (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-029`
- **Dependencies & Related Use Cases:** Dependencies: `FR-003`, `FR-008`, `FR-027` | Related UCs: `UC-030`
- **Status:** `Proposed`

### FR-030: Snapshot-Locked "Mark Reviewed" Action

- **Statement:** The system shall lock the opened review digest to a specific `target_heads` snapshot and, upon explicit invocation of "Mark reviewed" by the local user (`ACT-1`), advance local `last_seen_heads` solely to `target_heads` so that any newer remote changes synchronized during review remain marked as unreviewed in the subsequent digest.
- **Rationale / Source:** Prevents mid-review sync arrivals from silently slipping past the reviewer's attention (`OBJ-4`, [[2026-12-09-weft-design]] §5.3).
- **MoSCoW Priority:** `Must` — Guarantees distinct `Synced`, `Unreviewed`, and `Reviewed` lifecycle states (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-030`
- **Dependencies & Related Use Cases:** Dependencies: `FR-024`, `FR-027`, `FR-028` | Related UCs: `UC-031`, `UC-032`
- **Status:** `Proposed`

---

## Group 7: Evaluation & Portability Support (`FR-031`..`FR-032`)

### FR-031: Portable `.weft` Backup Export/Import and Silent-Merge Study Mode Toggle

- **Statement:** The system shall allow the local user (`ACT-1`) to export a workspace document (including its Automerge state and metadata) to a portable local `.weft` archive, restore or import a `.weft` archive into the local workspace, and toggle Silent-Merge Study Mode in the desktop UI so that the review digest panel is hidden while using the identical tree editor and on-demand LAN synchronization workflow.
- **Rationale / Source:** Supports user-controlled offline data portability (`[SRC-01]`) and controlled within-subjects comparison against a conventional silent-merge baseline without UI confounding (`OBJ-6`, [[2026-12-09-weft-design]] §5.2 & §5.9).
- **MoSCoW Priority:** `Should` — Essential for controlled `OBJ-6` usability trials and offline document portability (Release Tier: `Evaluation / Extended`).
- **Acceptance Criteria:** `AC-031`
- **Dependencies & Related Use Cases:** Dependencies: `FR-001`, `FR-002`, `FR-027` | Related UCs: `UC-033`, `UC-034`, `UC-035`
- **Status:** `Proposed`

### FR-032: Headless Evaluation and Scenario Runner API in `weft-core` / `weft-eval`

- **Statement:** The system shall expose headless programmatic interfaces in `weft-core` and `weft-eval` allowing an automated test harness (`ACT-5`) to script multi-replica offline edits, drive deterministic synchronization schedules, assert converged tree invariants, measure `criterion` workload metrics, and score semantic diff precision, recall, and F1 against ground-truth edit scripts without instantiating Tauri UI components.
- **Rationale / Source:** Enables reproducible automated evaluation of correctness, scalability, and diff accuracy independent of desktop UI (`OBJ-2`, `OBJ-5`, [[Literature-Review]] §7, `[SRC-20]`, `[SRC-21]`).
- **MoSCoW Priority:** `Must` — Mandatory foundation for Stage 5–7 automated verification (`OBJ-5`) (Release Tier: `Evaluation / Extended`).
- **Acceptance Criteria:** `AC-032`
- **Dependencies & Related Use Cases:** Dependencies: `FR-021`..`FR-023`, `FR-027` | Related UCs: `UC-036`
- **Status:** `Proposed`

---

## Group 8: Document Lifecycle Maintenance (`FR-033`..`FR-034`, Stage 6d)

### FR-033: Rename a Document as an Attributed, Synced Title Edit

- **Statement:** The system shall allow the local user (`ACT-1`) to rename an existing local document by writing a trimmed, non-blank title to the shared document title (`root.title`) as an attributed local Automerge change persisted atomically, so that the new title synchronizes to peers, concurrent renames converge deterministically by last-writer-wins, and peers reviewing in `Review` mode see the rename as a document-level digest entry attributed to its author, omitted for their own renames and cleared by "Mark reviewed".
- **Rationale / Source:** User decision of `2026-12-17` ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]): one shared document name across replicas, reviewable like a section rename (`OBJ-3`, `OBJ-4`).
- **MoSCoW Priority:** `Should` — Expected desktop affordance completing the document lifecycle; not part of the Stage 7 evaluation surface (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-045`, `AC-046`
- **Dependencies & Related Use Cases:** Dependencies: `FR-001`, `FR-011`, `FR-015`, `FR-021`, `FR-025`, `FR-027`, `FR-028`, `FR-030` | Related UCs: `UC-037`, `UC-038`
- **Status:** `Proposed`

### FR-034: Delete a Document from This Computer Only

- **Statement:** The system shall allow the local user (`ACT-1`), after an explicit confirmation naming the document, to delete a document from the local workspace only: the system first stops sharing it in the current LAN session and resolves any pending auto-commit, then removes its Automerge bytes, private `last_seen_heads` and every per-peer `sync_state` so that an interruption at any point leaves the document either fully present or fully absent; peers keep their copies, no sync message is sent, and a later explicit sync from a peer that still shares the document re-downloads it as a fresh join. However old the copy is that comes back, by sync, live join or import, the document keeps syncing with everyone after it is edited here (amended `2026-12-22`). The button that confirms this delete, and the one that confirms deleting a section (`FR-008`), shall act only after the pointer has rested on it, or keyboard focus has stayed on it, for one second, shall show that time passing, shall start over when left, and shall never delete without a press (amended `2026-12-22`).
- **Rationale / Source:** User decision of `2026-12-17` ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]): local-first ownership of one's own workspace without affecting collaborators (`OBJ-3`, `OBJ-4`, [[ADR-0005-Local-Persistence-and-Crash-Recovery]]).
- **MoSCoW Priority:** `Should` — Expected desktop affordance completing the document lifecycle; not part of the Stage 7 evaluation surface (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-047`
- **Dependencies & Related Use Cases:** Dependencies: `FR-004`, `FR-012`, `FR-014`, `FR-018`, `FR-019`, `FR-024`, `FR-031` | Related UCs: `UC-039`
- **Status:** `Proposed`

---

## Group 9: Rich Section Text (`FR-035`..`FR-036`, Stage 6e)

### FR-035: Format a Section Body with Native Automerge Rich Text

- **Statement:** The system shall allow the local user (`ACT-1`) to format a live node's `body` with inline marks (bold, italic, strikethrough, inline code, and links whose targets use `http`, `https`, or `mailto`) and block types/containers (paragraph, headings 1–3, bulleted and numbered list items with nesting, quotes, and tables with header/data rows and cells), stored as native Automerge marks and block markers inside the node's existing `Text` `body`, so that formatting persists, synchronizes, and converges like text edits; a body nobody has formatted shall keep its plain representation, and opening or editing it without formatting shall write no formatting operations; links shall open in the system browser only on an explicit user action.
- **Rationale / Source:** User decision of `2026-12-21` reversing the rich-text non-goal by dated amendment ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]], [[Scope-and-Boundaries]]); native CRDT formatting keeps convergence and attribution in `weft-core` (`OBJ-3`, `[SRC-31]`, `[SRC-32]`). **Newly added (`2026-12-26`):** Table containers (`table`, `table-row`, `table-cell`, `table-header`) and row/cell boundary flags (`row_start`, `cell_start`) added to section bodies.
- **MoSCoW Priority:** `Should` — User-requested authoring capability before Stage 7; not part of the Stage 7 evaluation surface (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-048`, `AC-049`, `AC-050`
- **Dependencies & Related Use Cases:** Dependencies: `FR-006`, `FR-011`, `FR-012`, `FR-019`, `FR-021` | Related UCs: `UC-040`, `UC-041`
- **Status:** `Proposed`

### FR-036: Report Formatting Changes in the Review Digest as Part of `edit`

- **Statement:** The system shall report a change to a node body's formatting in the catch-up review digest as part of that node's `edit` entry, flagged "Formatting changed" whenever text present both at `last_seen_heads` and at `target_heads` has different marks or a different enclosing block, attributed and filtered with the same rules as text edits (`FR-025`, `FR-028`), with plain-text excerpts and the five semantic categories unchanged. The entry shall also list each formatting change: the text it applies to, the inline formats that text gained or lost, and the kind of block it was and is (amended `2026-12-22`).
- **Rationale / Source:** User decision of `2026-12-21` ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §5): reviewers learn of formatting changes without a sixth category, keeping the diff taxonomy and corpus scoring of [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]] intact (`OBJ-4`).
- **MoSCoW Priority:** `Should` — Completes the review of `FR-035` changes (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-051`
- **Dependencies & Related Use Cases:** Dependencies: `FR-025`, `FR-027`, `FR-028`, `FR-030`, `FR-035` | Related UCs: `UC-042`
- **Status:** `Proposed`

---

## Group 10: Live Collaboration (`FR-037`..`FR-046`, Stage 6f)

### FR-037: Put a Document Live for Real-Time Collaboration over the LAN and the Internet

- **Statement:** The system shall allow the local user (`ACT-1`), once a display name is set, to put a local document live so that each committed local change is sent at once to every connected collaborator (`ACT-2`) in that document's room over end-to-end encrypted QUIC connections that use the local network, a direct internet path, or an encrypted relay when no direct path exists, and each collaborator's change is merged locally on arrival; the system shall open no network connection for live collaboration before the user puts a document live or joins one, shall keep every live document a complete local Automerge document that stays editable without any connection, and shall send changes made while disconnected when a connection returns; on-demand LAN sync (`FR-016`..`FR-020`) shall be unchanged.
- **Rationale / Source:** User decision of `2026-12-21` ([[ADR-0011-Live-Collaboration-over-iroh]] §1, §3; [[2026-12-09-weft-design]] §5.7a): real-time work for 3–10+ people across networks while keeping local ownership (`OBJ-3`, `NFR-003`).
- **MoSCoW Priority:** `Should` — User-requested collaboration capability before Stage 7; opt-in, so the Stage 7 study can run without it (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-052`
- **Dependencies & Related Use Cases:** Dependencies: `FR-011`, `FR-012`, `FR-015`, `FR-019`, `FR-021` | Related UCs: `UC-043`, `UC-044`, `UC-045`
- **Status:** `Proposed`

### FR-038: Invite-Code Access to a Live Document

- **Statement:** The system shall admit a peer to a live document only through an invite code that carries the document id, the document title, the inviter's display name, the inviter's network address and a random 256-bit room secret; before any document data is exchanged, both ends of every connection shall prove possession of the secret with a keyed hash bound to that connection's TLS session, and a peer that fails shall be refused with nothing of the document left on the joiner's computer; reading an invite shall contact no one; the user shall be able to replace the invite, after which earlier codes are refused and existing connections are closed; a user whose code was replaced shall be told that it no longer works and who to ask for the new one, whether they are live at the time, go live again later, or join with the old code, and shall be told apart from that when the document is simply not live at the moment (amended `2026-12-22`); joining shall copy the whole document to the joiner's computer, and an invite made on the same computer shall be refused.
- **Rationale / Source:** User decision of `2026-12-21` ("invite code for all", [[ADR-0011-Live-Collaboration-over-iroh]] §2): access control without accounts or passwords ([[2026-12-09-weft-design]] §2.2 amendment, `ASM-02`).
- **MoSCoW Priority:** `Should` — Required for `FR-037` to be usable beyond a trusted LAN (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-053`
- **Dependencies & Related Use Cases:** Dependencies: `FR-004`, `FR-015`, `FR-037` | Related UCs: `UC-043`, `UC-044`, `UC-050`
- **Status:** `Proposed`

### FR-039: Automatic Catch-Up of the Open Live Document

- **Statement:** The system shall keep every member of a live room connected to every other member, recover changes a member missed through any other member by periodically comparing document heads, and, when a collaborator's change arrives in the open document, update its outline without a manual catalog fetch or sync, recompute its review digest in `Review` mode once incoming changes have paused, and update the document list's review badges; a body or title the user is editing shall not be replaced while the user's own save is in flight.
- **Rationale / Source:** The user's report that simultaneous changes only reached each other's digest after a manual fetch and sync ([[ADR-0011-Live-Collaboration-over-iroh]] Context, §3, §6); performance priority (`NFR-015`).
- **MoSCoW Priority:** `Should` — Makes `FR-037` visible in the review layer (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-054`
- **Dependencies & Related Use Cases:** Dependencies: `FR-003`, `FR-024`, `FR-027`, `FR-037` | Related UCs: `UC-045`, `UC-049`
- **Status:** `Proposed`

### FR-040: Live Carets and Selections with First Names that Fade When Idle

- **Statement:** The system shall show, in a live document, each collaborator's caret and selection in the section title or body they are in, labelled with the first word of their display name in a colour derived from their Automerge actor, kept on the same characters when text is inserted or deleted before them, never stored in the document or the undo history, and shown semi-transparent from 4 seconds after that collaborator's last caret movement or keystroke until they act again; it shall send the local user's own position at most once per 50 ms and only when it changed, together with whether they are typing.
- **Rationale / Source:** User request for live cursors with first-name identifiers that fade so they do not obstruct others ([[ADR-0011-Live-Collaboration-over-iroh]] §5).
- **MoSCoW Priority:** `Should` — Part of the base live scope chosen by the user (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-055`
- **Dependencies & Related Use Cases:** Dependencies: `FR-006`, `FR-007`, `FR-015`, `FR-037` | Related UCs: `UC-046`
- **Status:** `Proposed`

### FR-041: Presence in the Outline and Following a Collaborator

- **Statement:** The system shall mark, in the outline of a live document, each section a collaborator is in with that collaborator's colour (on the nearest visible ancestor when the section is inside a collapsed branch) and indicate while they are typing; it shall let the user follow a collaborator, keeping the editor on the collaborator's section and their caret in view as they move, until the user selects a section themself, types, or the collaborator leaves.
- **Rationale / Source:** User selection of "Presence in the outline" and "Follow a collaborator" ([[ADR-0011-Live-Collaboration-over-iroh]] §5).
- **MoSCoW Priority:** `Could` — Convenience on top of `FR-040`; editing and review work without it (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-056`
- **Dependencies & Related Use Cases:** Dependencies: `FR-003`, `FR-040` | Related UCs: `UC-046`, `UC-047`
- **Status:** `Proposed`

### FR-042: Connected Collaborators and Connection Details

- **Statement:** The system shall show, for the open live document, how many people are connected (including the local user) with an avatar per collaborator, and on request each collaborator's connection path (local network, direct, relay, or reconnecting, the last only for someone whose connection broke without them leaving, and for a limited time; someone who stopped live or closed Weft shall not be shown, amended `2026-12-22`), round-trip time, and whether they are typing or idle, together with the number of the local user's changes not yet confirmed by any collaborator; the document list shall mark live documents with their number of connected collaborators.
- **Rationale / Source:** User request for connected-user counts and presence indicators, and selection of "Connection details" ([[ADR-0011-Live-Collaboration-over-iroh]] §5).
- **MoSCoW Priority:** `Should` — Part of the base live scope (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-057`
- **Dependencies & Related Use Cases:** Dependencies: `FR-037` | Related UCs: `UC-048`
- **Status:** `Proposed`

### FR-043: Live Activity Notices and Checkpoint Notes in Collaborators' Digests

- **Statement:** The system shall notify the users of a live document when a collaborator joins, leaves, loses connection, changes the invite code, or saves a rationale checkpoint (with its note), without blocking editing; a checkpoint and its note saved by any member shall reach every other member as a document change and appear in their review digest in `Review` mode without a manual catalog fetch or sync.
- **Rationale / Source:** User request that checkpoint and rationale notes appear or update in all collaborators' digests automatically, and selection of "Activity notices" ([[ADR-0011-Live-Collaboration-over-iroh]] §5, §6).
- **MoSCoW Priority:** `Should` — Completes `FR-026` for live documents (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-058`
- **Dependencies & Related Use Cases:** Dependencies: `FR-026`, `FR-028`, `FR-037`, `FR-039` | Related UCs: `UC-049`
- **Status:** `Proposed`

### FR-044: Base-Aware Section Body Writes

- **Statement:** The system shall save a section body together with the body the editor's content was derived from, merge the user's change and any change that reached the document since that base (from any collaborator, live or by on-demand sync) so that neither is lost, keep a word or number that both replaced as two whole words rather than a mixture of their letters (added `2026-12-23`), return the merged body when it differs from the one sent, and show it in the editor once the user's own save has settled.
- **Rationale / Source:** Root cause 3 of the reported bug: a stale editor overwrote a merged change ([[ADR-0011-Live-Collaboration-over-iroh]] Context, §4).
- **MoSCoW Priority:** `Must` — Prevents silent loss of a collaborator's text (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-059`
- **Dependencies & Related Use Cases:** Dependencies: `FR-006`, `FR-021`, `FR-035` | Related UCs: `UC-045`
- **Status:** `Proposed`

### FR-045: Refresh the Receiving Peer After an Inbound On-Demand Sync

- **Statement:** The system shall, when a peer's on-demand LAN sync session initiated by that peer changes a local document, update the receiving user's outline, review digest and document list for that document without requiring the receiving user to fetch the peer's catalog or sync.
- **Rationale / Source:** Root cause 2 of the reported bug: the responding peer's window was never told of merged changes ([[ADR-0011-Live-Collaboration-over-iroh]] Context, §6).
- **MoSCoW Priority:** `Must` — Fixes a reported defect of `FR-019` (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-060`
- **Dependencies & Related Use Cases:** Dependencies: `FR-019`, `FR-024`, `FR-027` | Related UCs: `UC-051`
- **Status:** `Proposed`

### FR-046: Stop Live, Persist and Resume Live Documents

- **Statement:** The system shall let the user stop a document being live, after which its connections close, this user leaves every other member's list at once while the others stay live with each other, and the document stays local and can still be synced on demand; going live again shall continue the same session with the same invite code (the inviter's code, when the user had joined with one) and reconnect to the people met in it without anyone entering a code, unless that code has been replaced (`FR-038`) (amended `2026-12-22`); it shall store this installation's live identity key, last used port and, for each live or stopped session, its room secret, who gave the code and members' last addresses only under the local workspace, never in logs or error messages, resume every document that was live when Weft closed at the next start with the same identity and address, and stop a document being live and drop its session before deleting it.
- **Rationale / Source:** User decision of `2026-12-21` ([[ADR-0011-Live-Collaboration-over-iroh]] §1) and the user's test report of `2026-12-22` (§7 there): stopping concerns only the person who stops, and going live again must not need a new code; local-first durability (`FR-012`, `FR-034`).
- **MoSCoW Priority:** `Should` — Lifecycle of `FR-037` (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-061`
- **Dependencies & Related Use Cases:** Dependencies: `FR-012`, `FR-034`, `FR-037`, `FR-038` | Related UCs: `UC-050`
- **Status:** `Proposed`

---

## Group 11: Workspace (`FR-047`..`FR-052`)

### FR-047: Split View with up to Four Independent Panes

- **Statement:** The system shall let the user show one to four editor panes at once, side by side, stacked or nested, created by dragging a document, section or pane onto a side of a pane, by **Open in Split View** in a document's or section's menu, or by keyboard; each pane shall keep its own document, section, outline expansion, scroll position and history and, in `Review`, its own digest of the document it shows, while one digest width applies to every pane; an edit in one pane shall appear in every other pane on that document; panes shall be resizable, movable and closable by pointer and by keyboard without discarding unsaved text or remounting other editors; the system shall refuse a split beyond four panes or below a pane's minimum size and say why; it shall keep the panes for the next start, where the home page offers to reopen several of them (`FR-052`; amended `2026-12-22`, originally *"restore the panes at the next start"*); and it shall never commit or change a document merely because it is on screen. Panes shall be the same in `Review` and `SilentMerge` except for the digest (`FR-031`).
- **Rationale / Source:** Interface overhaul requested by the user on `2026-12-22` ([[2026-12-22-ui-overhaul-split-view]], [[ADR-0012-Split-View-Panes]]): comparing sections, or reading one document while writing another, meant switching back and forth.
- **MoSCoW Priority:** `Should` — A single pane covers the core slice (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-065`
- **Dependencies & Related Use Cases:** Dependencies: `FR-003`, `FR-004`, `FR-025`, `FR-031`, `FR-039` | Related UCs: `UC-052`
- **Status:** `Proposed`

### FR-048: Changes Marked in the Section

- **Statement:** The system shall, when the user goes to a section from its digest entry in `Review`, mark in the section what changed since `last_seen_heads`: new text, text formatted differently, places where text was removed, a new title and a new parent, each kind told apart by more than colour and named in a key; the marks shall never become part of the document or its undo history, shall not be drawn over a body other than the one they were computed for, and shall go away when the user hides them, writes in the section, leaves it or marks the changes reviewed.
- **Rationale / Source:** User request of `2026-12-22`: **Go to section** opened the section without showing what in it had changed. Where the text changed is computed in `weft-core` by character identity (`NFR-008`, [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §5).
- **MoSCoW Priority:** `Should` — Completes `FR-029`; the digest entry alone already states the change (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-066`
- **Dependencies & Related Use Cases:** Dependencies: `FR-027`, `FR-029`, `FR-030`, `FR-036` | Related UCs: `UC-030`, `UC-042`
- **Status:** `Proposed`

### FR-049: Full Screen and Finding Again

- **Statement:** The system shall let the user fill the screen with the window and leave it again with one shortcut (`F11`; `⌃⌘F` on macOS) or from the window's menu, hiding the minimize, maximize and close buttons meanwhile and saying how to leave; and shall go to the next or previous match of the last search (`Ctrl+G`, `Ctrl+Shift+G`; `F3`, `Shift+F3`) whether or not the find bar is open, in whichever pane is in use.
- **Rationale / Source:** User request of `2026-12-22`.
- **MoSCoW Priority:** `Could` — Convenience; the window can be maximized and the find bar has its own buttons (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-067`
- **Dependencies & Related Use Cases:** Dependencies: `FR-003`, `FR-047` | Related UCs: `UC-054`
- **Status:** `Proposed`

### FR-050: No Browser Shortcuts in the App Window

- **Statement:** The system shall not let the webview's own shortcuts act in the app window: its downloads page, its find, printing, saving the page, viewing the source, reloading, and opening the developer tools; shortcuts for writing, copying, pasting, undoing and zooming, and Weft's own, shall keep working.
- **Rationale / Source:** User request of `2026-12-22`: `Ctrl+J`, `Ctrl+G` and `Ctrl+Shift+I` opened parts of the browser inside the app; a reload also discards what the window holds.
- **MoSCoW Priority:** `Should` — Prevents leaving the app's interface by a slip of the hand (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-068`
- **Dependencies & Related Use Cases:** Dependencies: `FR-049` | Related UCs: `UC-054`
- **Status:** `Proposed`

### FR-051: Keyboard Shortcuts That Can Be Looked Up

- **Statement:** The system shall list every keyboard shortcut on one page of Settings, opened by a shortcut of its own (`Ctrl+/`), searchable by what a shortcut does, by the names of its keys and by pressing them, without running a shortcut that is being looked up; and shall offer shortcuts for a new document (`Ctrl+N`), importing a `.weft` file (`Ctrl+O`), the previous and next section (`Alt+↑`, `Alt+↓`) and a new section below the open one (`Ctrl+Shift+Enter`).
- **Rationale / Source:** User request of `2026-12-22`.
- **MoSCoW Priority:** `Could` — Everything a shortcut does is also in a menu or a button (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-069`
- **Dependencies & Related Use Cases:** Dependencies: `FR-001`, `FR-003`, `FR-005`, `FR-031` | Related UCs: `UC-054`
- **Status:** `Proposed`

### FR-052: Home Page

- **Statement:** The system shall open on a home page, and show it in the pane in use when the user chooses New document, that greets the user by the time of day on this computer and their name; creates a document from a name, optionally with a set of empty sections; imports a `.weft` file; joins a live document; reopens the panes of the last session when there were several; and lists the documents opened last on this computer. It shall create nothing until a name is given, shall keep only document ids and times for that list, and shall be the same in `Review` and `SilentMerge` except for the unreviewed count (`FR-031`, `NFR-012`).
- **Rationale / Source:** User request of `2026-12-22`: New document opened a small form in the sidebar while the pane still showed the document before, and the app started without a place to begin from.
- **MoSCoW Priority:** `Should` — The way into every document, though the sidebar alone also leads to them (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-070`
- **Dependencies & Related Use Cases:** Dependencies: `FR-001`, `FR-002`, `FR-005`, `FR-031`, `FR-038`, `FR-047` | Related UCs: `UC-001`, `UC-002`, `UC-053`
- **Status:** `Proposed`

---

## Group 12: Clashing Edits (`FR-053`, `FR-054`)

### FR-053: Words That Several People Changed at Once

- **Statement:** The system shall, in `Review`, find the words of a section's text that two or more people changed since `last_seen_heads` without having seen each other's change, and show them in the section's digest entry with what they were, what the merge made of them, and every version with who wrote it. It shall tell apart different numbers, different words, different punctuation, the same change made twice, words one person removed and another changed, and a "not" that came or went in a sentence someone else also changed; shall say nothing of changes that fit together; shall find the same clashes on every copy of the same document; and shall not repeat one that was there at the last review or that someone has settled.
- **Rationale / Source:** User decision of `2026-12-23` ([[ADR-0013-Clashing-Edits]]): Automerge keeps every character everyone typed, so `10` changed to `15` and to `20` merges to `25`, a number nobody wrote (`OBJ-4`, [[Scope-and-Boundaries]] §2).
- **MoSCoW Priority:** `Should` — The digest already flags sections that several people changed (`FR-028`); this names the words (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-071`
- **Dependencies & Related Use Cases:** Dependencies: `FR-021`, `FR-024`, `FR-027`, `FR-028`, `FR-031` | Related UCs: `UC-055`, `UC-029`
- **Status:** `Proposed`

### FR-054: Choosing Between Clashing Versions

- **Statement:** The system shall let the user keep one version of a clash with one action, or both where they can stand side by side, writing the choice as an ordinary, attributed edit that syncs like any other and ends the clash for everyone; shall leave all other text as it is; shall change nothing, and say so, when the words were changed after the digest was opened; and shall never settle a clash without a person choosing.
- **Rationale / Source:** User decision of `2026-12-23` ([[ADR-0013-Clashing-Edits]] §5, [[Scope-and-Boundaries]] §3.3). Computers that repaired a clash by themselves would write the same words twice.
- **MoSCoW Priority:** `Should` — The words can also be corrected in the editor (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-072`
- **Dependencies & Related Use Cases:** Dependencies: `FR-006`, `FR-011`, `FR-053` | Related UCs: `UC-055`
- **Status:** `Proposed`

---

## Group 13: Installing and Updating (`FR-055`..`FR-057`)

### FR-055: Installing and Removing Weft

- **Statement:** The system shall be available as packages that install it on Windows, macOS and Linux, on every processor that Tauri can build it for ([[Packaging]] §1); shall on Windows install for the person who runs the installer, without an administrator, with an entry in the Start menu; shall install over an older version without touching documents, and close a running Weft only after it has saved; and shall leave the documents in place when it is removed, unless the user ticks that they should go and confirms it.
- **Rationale / Source:** User decisions of `2026-12-25` (every processor of each system, unsigned, for the current user only). Until then Weft ran only from its source code.
- **MoSCoW Priority:** `Should` — The app also runs from source (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-073`
- **Dependencies & Related Use Cases:** Dependencies: `FR-011`, `NFR-004`, `NFR-009` | Related UCs: `UC-056`
- **Status:** `Proposed`

### FR-056: Opening `.weft` Files from the File Manager

- **Statement:** The system shall open a `.weft` file that the user opens with Weft from outside it, whether Weft is running or not: it shall import the document and show it, or, when the document is on this computer already, show the copy that is here, say so, and add nothing from the file. The packages shall give `.weft` files a name and an icon and offer Weft for them, and shall never take them from another program that opens them.
- **Rationale / Source:** User decision of `2026-12-25`. A backup that merged into the document it was made from would bring back deleted text.
- **MoSCoW Priority:** `Should` — **Import .weft** does the same from inside the app (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-074`
- **Dependencies & Related Use Cases:** Dependencies: `FR-031`, `FR-055` | Related UCs: `UC-057`, `UC-034`
- **Status:** `Proposed`

### FR-057: Finding and Installing a Newer Version

- **Statement:** The system shall ask Weft's release page on GitHub at most once a day whether there is a newer version, unless the user turned that off, and whenever the user asks; shall send nothing about the user or their documents; shall download and install nothing until the user agrees; shall install only a file whose signature, made with Weft's own key, fits both the file and its version; shall save every document first and start again as the new version; and shall keep the installed Weft as it is when any step before the installation fails. Where a package manager owns Weft, it shall lead to the download page instead.
- **Rationale / Source:** User decision of `2026-12-25` (a daily look that can be turned off, stable versions only, and always a question first).
- **MoSCoW Priority:** `Should` — A new version can also be installed by hand (Release Tier: `MVP`).
- **Acceptance Criteria:** `AC-075`
- **Dependencies & Related Use Cases:** Dependencies: `FR-011`, `FR-055`, `NFR-010` | Related UCs: `UC-058`
- **Status:** `Proposed`
