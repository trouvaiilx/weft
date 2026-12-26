---
title: Architecture Overview
status: Proposed
created: 2026-12-09
updated: 2026-12-23
tags:
  - weft
  - stage-3
  - architecture
  - overview
related:
  - "[[00-Home]]"
  - "[[Project-Charter]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[Project-Glossary]]"
  - "[[Documentation-Conventions]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Literature-Review]]"
  - "[[Related-Systems-Review]]"
  - "[[Requirements-Overview]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[2026-12-09-weft-design]]"
  - "[[System-Context]]"
  - "[[Component-Design]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[ADR-0012-Split-View-Panes]]"
  - "[[ADR-0013-Clashing-Edits]]"
---

# Architecture Overview

> **Status:** `Proposed` (Establishes Stage 3 layered software architecture realizing `OBJ-2`–`OBJ-5`, [[Functional-Requirements]] `FR-001`..`FR-057`, and [[Non-Functional-Requirements]] `NFR-001`..`NFR-015`; specific internal algorithms and backends are finalized in Stage 3b ADRs `ADR-0002`–`ADR-0008` and Stage 3d subsystem specs, with `ADR-0009`–`ADR-0011` added in Stages 6d–6f.)

Weft implements a **review-oriented, offline-first synchronization layer** for hierarchical text documents (plain, or natively formatted with Automerge marks and block markers since Stage 6e) in Rust on top of `automerge 0.12.0` (`[SRC-17]`). Its central architectural constraint is keeping every document model, CRDT wrapper, deterministic tree projection, semantic diff engine, and personal `last_seen_heads` review tracker inside a pure, UI-independent Rust core (`weft-core`), while isolating LAN peer transport (`weft-sync`), automated evaluation (`weft-eval`), and the cross-platform Tauri desktop shell (`apps/desktop`) into outer adapter and presentation layers ([[2026-12-09-weft-design]] §5.8).

---

## 1. Architectural Goals & Core Principles

| Principle / Driver | Requirements & Sources | Architectural Realization | Status |
|---|---|---|---|
| **UI-Independent Core** | `OBJ-2`, `NFR-008`, `FR-032`, `AC-040` | All domain logic, CRDT manipulation, tree projection, semantic diffing, and review state reside in `crates/weft-core` with zero Tauri, webview, or frontend dependencies. `crates/weft-eval` consumes `weft-core` headlessly. | `Confirmed` mandate / `Proposed` realization |
| **Offline-First Autonomy** | `OBJ-3`, `NFR-003`, `FR-001`..`FR-014`, `[SRC-01]` | Document creation, editing, debounced auto-commit, local persistence, projection, semantic diff inspection over already-synced history, and `last_seen_heads` advancement execute with zero active network interfaces; unreachable LAN peers never block local work. | `Confirmed` mandate / `Proposed` realization |
| **Convergence + Reviewability Separation** | `OBJ-4`, `FR-019`, `FR-024`..`FR-030`, `[SRC-13]` | Shared collaborative state converges immediately in Automerge CRDTs (`current_heads`), whereas personal catch-up checkpoints (`last_seen_heads` per `(DocumentId, LocalUserId)`) are stored strictly outside the shared CRDT (`LocalStore`) so peer progress never leaks across replicas. | `Proposed` |
| **Dependency Inversion for Storage & LAN Transport** | `FR-012`, `FR-016`..`FR-020`, `NFR-004` | `weft-core` defines abstract `LocalStore` and `SyncTransport` traits; concrete atomic filesystem persistence and `weft-sync` WebSocket/mDNS adapters plug in from outer crates without polluting core logic. | `Proposed` |
| **Cross-Platform Portability** | `NFR-009`, `AC-041`, `ASM-05`, `[SRC-19]` | Pure Rust crates (`weft-core`, `weft-sync`, `weft-eval`) paired with Tauri v2 (`2.13.0`) and React/TypeScript/Vite target Windows, macOS, and Linux, using manual `IP:port` TCP/WebSocket connections as the reliable cross-OS baseline. | `Confirmed` mandate / `Proposed` stack |
| **Privacy-Safe Structured Logging & Local Storage** | `NFR-010`, `AC-042`, `[SRC-01]` | Zero cloud servers and zero outbound telemetry; the only connection Weft makes by itself is the daily look for a newer version, which can be turned off (`FR-057`); default diagnostic logs emit only identifiers (`DocumentId`, `NodeId`, short `ActorId`, `ChangeHash` prefixes), operation kinds, and counts—omitting plain-text node `title`, `body`, and rationale strings by default. | `Proposed` |
| **Controlled Study Mode Comparability** | `OBJ-6`, `FR-031`, `NFR-012`, `AC-044` | The desktop presentation layer toggles between `Review` mode and `SilentMerge` mode over the identical `WeftService` core, tree editor, and on-demand LAN sync workflow, eliminating UI confounding during ethics-approved evaluation (`OQ-05`). | `Proposed` |

---

## 2. Layered System Architecture

Figure 1 illustrates Weft's four-tier layered structure and strict inward dependency flow. Outer crates depend inward on `weft-core`, never the reverse; concrete I/O (`LocalStore` filesystem adapter and `SyncTransport` LAN adapter) implements traits owned by `weft-core`.

```mermaid
flowchart TB
  subgraph L1["Presentation and Desktop Shell (apps/desktop)"]
    UI["React + TypeScript + Vite UI (Tree Editor, Review Digest, Study Mode Toggle)"]
    IPC["Tauri v2 Backend (src-tauri #[tauri::command] + State)"]
    UI -->|"Typed IPC invoke / state snapshots"| IPC
  end

  subgraph L2["Headless Verification and LAN Transport Adapters"]
    SYNC["crates/weft-sync (LanSyncServer, LanSyncClient, Optional MdnsDiscovery, LiveNode over iroh)"]
    EVAL["crates/weft-eval (proptest Convergence, criterion Sweeps, Diff F1 Oracle)"]
  end

  subgraph L3["UI-Independent Domain Core (crates/weft-core)"]
    SVC["WeftService and WeftDocument Lifecycle"]
    PROJ["Deterministic Tree Projection (Cycle-Breaking and Child Rescue)"]
    DIFF["Hybrid Semantic Diff, Actor Attribution, and Rationale Extractor"]
    TRAITS["Core Trait Ports (LocalStore, SyncTransport, SyncRoundHandler)"]
    SVC --> PROJ
    SVC --> DIFF
    SVC --> TRAITS
  end

  subgraph L4["CRDT Engine and Local Storage Infrastructure"]
    AM["automerge 0.12.0 (AutoCommit, Text, sync::State, get_at, get_changes)"]
    FS["Local Filesystem Store (Atomic Doc Bytes, sync_states, last_seen_heads, .weft)"]
  end

  IPC -->|"Delegates commands"| SVC
  IPC -->|"Coordinates LAN sessions and live rooms"| SYNC
  EVAL -->|"Drives directly (zero Tauri)"| SVC
  EVAL -.->|"Optional transport tests"| SYNC
  SYNC -->|"Implements SyncTransport"| TRAITS
  SVC -->|"Wraps CRDT state and DAG"| AM
  TRAITS -->|"Atomic persistence (ACT-3)"| FS
```

*Figure 1: Weft's four-layer architecture showing inward dependency boundaries, trait ports (`LocalStore`, `SyncTransport`), headless `weft-eval` access, and strict separation of `weft-core` from Tauri UI and network libraries.*

---

## 3. Layer Responsibilities & Boundary Rules

| Layer / Crate | Workspace Path | Owns | Forbidden Dependencies / Responsibilities |
|---|---|---|---|
| **Core Library** | `crates/weft-core` | Flat `nodes` schema mapping over `automerge 0.12.0`, `WeftDocument` mutations (`add`, `edit`, `rename`, `delete`, `move`, `reorder`), debounced commit flush, deterministic cycle-free & child-rescue tree projection, hybrid semantic diff & attribution digest, `last_seen_heads` & `target_heads` snapshot state machine, `.weft` archive serialization, `WeftError`, `LocalStore` and `SyncTransport` traits | **Zero** Tauri (`tauri`, `wry`, `tao`), webview, frontend JS, WebSocket (`tokio-tungstenite`), or mDNS (`mdns-sd`) dependencies |
| **LAN Sync Adapter** | `crates/weft-sync` | TCP/WebSocket server listener and client connector implementing `SyncTransport`, session-shared catalog filtering (`FR-018`), framed Automerge `sync::State` exchange rounds (`FR-019`), interrupted-transfer error surfacing (`FR-020`), and optional `mdns-sd` subnet advertisement/discovery (`FR-017`) | **Zero** UI state, tree projection logic, or semantic diffing; relies on `weft-core` for sync message generation/application |
| **Evaluation Harness** | `crates/weft-eval` | Randomized multi-replica `proptest` convergence & structural invariant suites (`NFR-001`, `NFR-002`), graduated `criterion` scale sweeps (`50 / 500 / 2,000` nodes × `100 / 1,000 / 10,000` changes per `NFR-005`), and ground-truth precision/recall/F1 diff-accuracy oracle (`NFR-006`) | **Zero** Tauri or desktop runtime dependencies (`NFR-008`, `AC-040`) |
| **Desktop Backend** | `apps/desktop/src-tauri` | Process initialization, `FsLocalStore` instantiation, `WeftService` lifecycle management, `LanSyncServer` / `LanSyncClient` lifecycle, debounced auto-commit timer orchestration, `#[tauri::command]` IPC handlers, capability permissions, and `StudyMode` state forwarding | **Zero** direct Automerge map manipulation, custom diff computation, or duplicate tree-projection algorithms |
| **Desktop Frontend** | `apps/desktop/src` | React + TypeScript + Vite views for workspace document switching, hierarchical tree rendering, plain-text node editing, optional rationale note checkpoint modal, LAN sync panel, attributed review digest panel, and `Review` / `SilentMerge` study toggle (`FR-031`) | **Zero** CRDT state, local storage file handling, or semantic classification logic; strictly renders snapshots received from Tauri IPC |

---

## 4. Cross-Cutting Architectural Concerns

### 4.1 Error Handling & Failure Isolation

Errors cross layer boundaries as a typed `WeftError` enum defined in `crates/weft-core` ([[Component-Design]] §2.4):

- **Domain validation errors** (`InvalidMoveCycle`, `NodeNotFound`, `NodeTombstoned`, `EmptyRationaleNote`) reject invalid operations deterministically *before* mutating Automerge state (`FR-009`, `AC-009`).
- **Persistence faults** (`PersistenceError`) abort writes before replacing prior committed files on disk, preserving the previous valid Automerge snapshot, peer `sync::State`, and `last_seen_heads` (`FR-014`, `NFR-004`).
- **LAN transport failures** (`PeerUnreachable`, `TransportInterrupted`, `ProtocolError`) return structured diagnostics to the desktop shell without freezing the UI or aborting local authoring (`FR-013`, `FR-020`), retaining any partial Automerge changes and encoded `sync::State` saved up to the point of disconnect.
- **Tauri IPC translation:** `apps/desktop/src-tauri` serializes `WeftError` into a stable, user-displayable IPC error envelope (`code`, `message`, `recoverable`) while emitting redacted diagnostics to logs.

### 4.2 Privacy-Safe Structured Logging (`NFR-010`)

To protect user-authored content on local workstations and during Stage 6–7 diagnostics (`AC-042`):

- **Allowed in default structured logs:** Operation names, `DocumentId`, `NodeId`, short `ActorId` prefixes, `ChangeHash` prefixes, node/change counts, round counts, byte lengths, timing durations, and `WeftError` variant codes.
- **Prohibited in default structured logs:** Node `title` strings, plain-text `body` contents, text diff excerpts, rationale `note` strings, invite codes and room secrets (Stage 6f, `NFR-013`), and user-chosen `display_name` values unless explicitly rendered to the user UI or intentionally inspected inside isolated test cases.
- **No silent telemetry:** Zero background crash-reporting endpoints, external analytics, or unrequested outbound connections exist anywhere in `weft-core`, `weft-sync`, or `apps/desktop`. The one exception is the daily look for a newer version on GitHub (`FR-057`), which **Settings → About** turns off; it sends nothing about the user or their documents, and GitHub sees the IP address, as with any page there. The live endpoint (Stage 6f) is created only when the user puts a document live or joins one; it then contacts collaborators and, when no direct path exists, iroh's relays ([[ADR-0011-Live-Collaboration-over-iroh]]).

### 4.3 Cross-Platform Build & Runtime Considerations (`NFR-009`)

Targeting Windows, macOS, and Linux ([[Project-Charter]] §5, `ASM-05`) imposes three explicit engineering rules across layers:

1. **Path & filesystem semantics:** Local storage paths resolve via platform-standard user data directories (configured in the outer shell / `LocalStore` root) with explicit UTF-8 path handling and crash-safe write-temp-sync-rename semantics designed to handle Windows file-locking constraints cleanly (`ADR-0005`).
2. **Canonical line endings:** Plain-text node `body` diffs and Automerge `Text` edits normalize line endings consistently (`\n`) inside `weft-core` so cross-OS edits between Windows and macOS/Linux do not generate spurious whitespace diffs.
3. **Firewall-resilient LAN sync:** Direct manual `IP:port` TCP/WebSocket connections (`FR-016`) are mandatory on all three OSes; `mdns-sd` discovery (`FR-017`) is strictly optional and degrades silently if blocked by OS firewalls or VM NAT/bridged networks (`ASM-05`).

### 4.4 Explicit Scope Exclusions Reinforced by the Architecture

Consistent with [[Scope-and-Boundaries]] and [[Requirements-Overview]] §5, the architecture omits by design:
- Central server, Weft-operated relay, or cloud persistence adapters (`Out of scope`). *Amended `2026-12-21` (Stage 6f): live documents may fall back to iroh's public relays, which forward end-to-end encrypted QUIC traffic and store nothing; originally "Central server, relay, or cloud persistence adapters".*
- Authentication, account, session-token, or RBAC middleware (`Out of scope`). Per-document invite secrets for live documents (Stage 6f) are a capability check, not an account system.
- Pre-merge staging queues or compensating per-op revert engines (`Out of scope`).
- Binary blob stores (`Out of scope`). *Amended `2026-12-21` (Stage 6f): real-time presence and caret broadcasting is in scope for live documents and never stored in the document; originally "Real-time cursor broadcasting or binary blob stores".*
- A separate rich-text AST store (`Out of scope`): since the `2026-12-21` amendment, formatting lives as native marks and block markers inside each node's Automerge `Text` ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]). This line originally read "Real-time cursor broadcasting, rich-text ASTs, or binary blob stores".
- Inference or synthesis of unrecorded author rationale (`Out of scope`).

---

## 5. Architecture Decision & Subsystem Map

Stage 3 resolves open architectural questions (`OQ-01`..`OQ-04`, `OQ-06`..`OQ-08` in [[Open-Questions-and-Assumptions]]) through dedicated Stage 3b ADRs and Stage 3d detailed specifications:

| Open Question / Concern | Target ADR (Stage 3b) | Target Detailed Spec (Stage 3d) | Primary Components Affected |
|---|---|---|---|
| `OQ-04`: Flat node map & jittered fractional `order_key` | [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]] | [[Data-Model]] | `weft-core` (`WeftDocument`) |
| `OQ-01`: Move-tree cycle resolution & delete-vs-child rescue | [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]] *(validated by Stage 3c spike)* | [[Data-Model]] | `weft-core` (`project_tree`) |
| `OQ-02`: Rationale batch metadata schema vs. auto-commit | [[ADR-0004-Rationale-Batch-Metadata-Schema]] *(validated by Stage 3c spike)* | [[Data-Model]], [[Review-and-Semantic-Diff-Design]] | `weft-core` (`add_rationale_checkpoint`, `compute_digest`) |
| `OQ-03`: Atomic local persistence, flush order & `.weft` schema | [[ADR-0005-Local-Persistence-and-Crash-Recovery]] | [[Persistence-and-Transport]] | `weft-core` (`LocalStore`), `apps/desktop` |
| `OQ-07`: `LocalUserId`, `ActorId`, `actors` directory & `Author` | [[ADR-0006-Identity-Attribution-and-Automerge-Author]] | [[Identity-and-Attribution]] | `weft-core` (`LocalProfile`, attribution extractor) |
| `OQ-08`: Hybrid semantic diff classification & multi-label F1 scoring | [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]] | [[Review-and-Semantic-Diff-Design]] | `weft-core` (`compute_digest`), `weft-eval` |
| `OQ-06`: LAN transport framing (`tokio-tungstenite`, `mdns-sd`) & Tauri/React stack | [[ADR-0008-LAN-Transport-and-Frontend-Stack]] | [[Synchronization-Design]], [[Persistence-and-Transport]] | `weft-sync`, `apps/desktop` |
| Stage 6d: document rename attribution, local-only delete & re-sync behaviour (`FR-033`, `FR-034`) | [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] | [[Data-Model]], [[Persistence-and-Transport]], [[Review-and-Semantic-Diff-Design]] | `weft-core` (`rename_document`, `delete_document`, `LocalStore`), `apps/desktop` |
| Stage 6e: section body editor (TipTap on ProseMirror) and native rich text (`FR-006` amended, `FR-035`, `FR-036`) | [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] | [[Data-Model]], [[Component-Design]], [[Review-and-Semantic-Diff-Design]] | `weft-core` (`rich_text`, `edit_node_body_blocks`, `compute_digest`), `apps/desktop` (`edit_node_body_blocks` IPC, `BodyEditor`, `FormatToolbar`, `LinkEditor`, `richText.ts`, `links.ts`, Tauri Opener plugin) |
| Stage 6f: opt-in live collaboration over LAN and internet, invites, presence, base-aware body writes, inbound-sync refresh (`FR-037`..`FR-046`, `NFR-013`..`NFR-015`) | [[ADR-0011-Live-Collaboration-over-iroh]] | [[Synchronization-Design]] §6, [[Persistence-and-Transport]] §7, [[Component-Design]], [[Identity-and-Attribution]] §7 | `weft-sync` (`live`), `weft-core` (live steps, `merge_body_blocks`), `apps/desktop` (`LiveHub`, `EventBridge`, live UI) |
| Split view: up to four independent panes, read-only document views, per-document live refresh (`FR-047`) | [[ADR-0012-Split-View-Panes]] | [[Component-Design]] | `apps/desktop` (`src/panes`, `get_document_view` IPC) |
| Home page, changes marked in the section, full screen, shortcuts (`FR-048`..`FR-052`) | [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §5, [[ADR-0012-Split-View-Panes]] §7 | [[Component-Design]], [[Review-and-Semantic-Diff-Design]] | `weft-core` (`rich_text`, `diff`); `apps/desktop` (`src/home`, `sectionChanges.ts`, `useAppWindow.ts`, `shortcutList.ts`) |
| Clashing edits: words several people changed at once, and choosing between their versions (`FR-053`, `FR-054`) | [[ADR-0013-Clashing-Edits]] | [[Review-and-Semantic-Diff-Design]] §2.7, [[Data-Model]] | `weft-core` (`clash`, `words`, `body_merge`); `apps/desktop` (`DigestClashes.tsx`, `settle_clash` IPC) |
