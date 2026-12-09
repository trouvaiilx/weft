---
title: Non-Functional Requirements
status: Proposed
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - stage-2
  - non-functional-requirements
  - quality-attributes
related:
  - "[[00-Home]]"
  - "[[Project-Charter]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[Documentation-Conventions]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Literature-Review]]"
  - "[[Related-Systems-Review]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Requirements-Overview]]"
  - "[[Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
---

# Non-Functional Requirements

> **Status:** `Proposed` (Separates `Approved` baseline project/architectural mandates—with zero `OQ-*` or `[Agent call]` dependencies—from `Proposed` requirements relying on `[Agent call]` mechanisms, `OQ-01`..`OQ-08`, or empirical baseline protocols awaiting Stage 3 ADRs and Stage 5–7 characterization. In strict compliance with [[Documentation-Conventions]] §5, [[Scope-and-Boundaries]] §2, and [[2026-12-09-weft-design]] §6, **zero arbitrary numeric pass/fail thresholds** are invented prior to baseline measurement.)

This specification defines 12 verifiable non-functional requirements (`NFR-001`..`NFR-012`). Observable verification criteria (`AC-033`..`AC-044`) reside in [[Acceptance-Criteria]].

---

### NFR-001: Deterministic CRDT Convergence Under Arbitrary Sync Order

- **Category:** Correctness & Convergence
- **Statement:** The system shall guarantee Strong Eventual Consistency (`[SRC-02]`) such that any set of replicas receiving the same set of offline edits and structural operations in arbitrary delivery order, including duplicate or out-of-order synchronization exchanges, converges to byte-identical Automerge heads (`current_heads`) and identical projected tree states.
- **Rationale / Source:** Core mathematical correctness property required by `OBJ-3`, `OBJ-5`, and [[Literature-Review]] §2 (`[SRC-02]`, `[SRC-14]`, `[SRC-20]`).
- **MoSCoW Priority:** `Must` — Fundamental correctness invariant of the CRDT layer (Release Tier: `MVP`).
- **Verification Method:** Automated randomized multi-replica property-based testing in `weft-eval` (`proptest`) generating concurrent offline `add`, `edit`, `rename`, `delete`, and `move` schedules under permuted sync topologies and asserting head/tree equality across all replicas.
- **Acceptance Criteria:** `AC-033`
- **Related Actors & Use Cases:** Actors: `ACT-2`, `ACT-5` | Related UCs: `UC-021`, `UC-022`, `UC-023`, `UC-036`
- **Status:** `Approved`

### NFR-002: Tree Structural Invariants

- **Category:** Data Integrity & Structural Correctness
- **Statement:** The system shall enforce tree structural invariants across every projected snapshot—requiring zero parent-pointer cycles, zero dangling `parent_id` references among live visible nodes, consistent descendant hiding beneath tombstoned ancestors (except explicitly rescued live children), and deterministic sibling ordering under `order_key` tie-breaking.
- **Rationale / Source:** Guarantees that concurrent structural mutations (`move`, `delete`, sibling insertion) never yield corrupt or disconnected trees (`OBJ-3`, `OBJ-5`, `[SRC-04]`, `OQ-01`, `OQ-04`).
- **MoSCoW Priority:** `Must` — Required so UI rendering and semantic tree diffing operate on mathematically valid trees (Release Tier: `MVP`).
- **Verification Method:** Automated `weft-eval` `proptest` invariant checks validating acyclicity, valid live-parent reachability to root, tombstone subtree rules, and canonical sibling ordering across every intermediate and converged snapshot.
- **Acceptance Criteria:** `AC-034`
- **Related Actors & Use Cases:** Actors: `ACT-1`, `ACT-5` | Related UCs: `UC-003`, `UC-008`, `UC-009`, `UC-022`, `UC-023`, `UC-036`
- **Status:** `Proposed`

### NFR-003: Offline Availability

- **Category:** Availability & Local-First Autonomy
- **Statement:** The system shall support complete local document lifecycle operations, tree authoring (`add`, `edit`, `rename`, `delete`, `move`), local persistence, semantic diff inspection over already-synced history, and per-user last-seen review state advancement with zero network interfaces active and zero outbound network calls.
- **Rationale / Source:** Directly fulfills the local-first primary-copy requirement (`OBJ-3`, `OBJ-4`, `[SRC-01]`, [[Project-Charter]] §2, [[Scope-and-Boundaries]] §1).
- **MoSCoW Priority:** `Must` — Defining architectural requirement of Weft's offline-first design (Release Tier: `MVP`).
- **Verification Method:** Automated integration tests executing full local create/edit/restart/review workflows in an environment with network transport disabled or unreachable, verifying zero network dependencies and zero blocking errors.
- **Acceptance Criteria:** `AC-035`
- **Related Actors & Use Cases:** Actors: `ACT-1`, `ACT-3` | Related UCs: `UC-001`..`UC-012`, `UC-024`..`UC-032`
- **Status:** `Approved`

### NFR-004: Persistence Durability and Interrupted-Sync Recovery

- **Category:** Reliability & Fault Recovery
- **Statement:** The system shall maintain atomic persistence boundaries for Automerge document bytes, encoded per-peer `sync::State`, and external `last_seen_heads` checkpoints such that unexpected process termination or mid-transfer LAN disconnects never leave torn or unreadable local checkpoints and allow subsequent synchronization to converge cleanly upon restart.
- **Rationale / Source:** Ensures offline work and partial sync progress survive crashes and unstable links (`OBJ-3`, `OBJ-4`, `OQ-03`).
- **MoSCoW Priority:** `Should` — Critical operational reliability property finalized alongside the Stage 3 Persistence ADR (Release Tier: `Evaluation / Extended`).
- **Verification Method:** Fault-injection integration tests in `weft-core` / `weft-sync` simulating mid-sync connection drops and failed/aborted storage writes, verifying prior valid state recovery and post-reconnect convergence.
- **Acceptance Criteria:** `AC-036`
- **Related Actors & Use Cases:** Actors: `ACT-3`, `ACT-4` | Related UCs: `UC-011`, `UC-013`, `UC-014`, `UC-015`
- **Status:** `Proposed`

### NFR-005: Scalability and Graduated Performance Characterization

- **Category:** Performance & Resource Characterization
- **Statement:** The system shall support empirical characterization of synchronization latency, projection/diff computation time, peak resident memory (RSS), and on-disk storage growth across graduated workload profiles (`50`, `500`, and `2,000` nodes combined with `100`, `1,000`, and `10,000` accumulated Automerge changes), without imposing arbitrary unverified upfront latency cutoffs ([[Documentation-Conventions]] §5, [[2026-12-09-weft-design]] §6) and testing the working assumption of responsive in-memory rendering under 2,000 nodes (`ASM-01`).
- **Rationale / Source:** Directly implements `OBJ-5` performance evaluation while maintaining scientific honesty regarding unmeasured numeric targets (`[[Literature-Review]]` §7, `[SRC-18]`, `[SRC-21]`, `ASM-01`).
- **MoSCoW Priority:** `Must` — Mandatory empirical evaluation requirement for `OBJ-5` (Release Tier: `Evaluation / Extended`).
- **Verification Method:** Parameterized `criterion` benchmark suites in `weft-eval` recording median/p95 sync time, diff time, peak RSS memory, and serialized byte size across the 3x3 node-count vs. change-history matrix, documented in Stage 5/7 evaluation reports.
- **Acceptance Criteria:** `AC-037`
- **Related Actors & Use Cases:** Actors: `ACT-5` | Related UCs: `UC-036`
- **Status:** `Proposed`

### NFR-006: Semantic Diff Accuracy

- **Category:** Functional Accuracy & Explainability
- **Statement:** The system shall classify structural and content changes between `last_seen_heads` and `target_heads` with verifiable accuracy measured via precision, recall, and F1 score against scripted ground-truth operation histories (`add`, `delete`, `rename`, `edit`, `move`), while surfacing compound multi-operation or multi-author ambiguities explicitly rather than fabricating simplified labels.
- **Rationale / Source:** Operationalizes Weft's core premise that CRDT convergence alone is not reviewability ([[Project-Charter]] §2, [[Related-Systems-Review]] §4, [[2026-12-09-weft-design]] §1.2) and `OBJ-5` diff-accuracy evaluation ([[Literature-Review]] §5 & §7, `[SRC-10]`, `OQ-08`).
- **MoSCoW Priority:** `Must` — Mandatory quality attribute proving the semantic diff layer works beyond raw CRDT merging (Release Tier: `MVP`).
- **Verification Method:** Ground-truth semantic-diff scoring harness in `weft-eval` replaying labeled edit scenarios (isolated operations, moved+edited nodes, moved+renamed nodes, cyclic moves, delete-vs-child rescues) and computing per-class and aggregate precision, recall, F1, and conflict-flag detection rates.
- **Acceptance Criteria:** `AC-038`
- **Related Actors & Use Cases:** Actors: `ACT-1`, `ACT-5` | Related UCs: `UC-026`, `UC-027`, `UC-029`, `UC-036`
- **Status:** `Proposed`

### NFR-007: Epistemic Honesty in Attribution and Rationale

- **Category:** Trust Transparency & Epistemic Integrity
- **Statement:** The system shall present only attribution metadata (`ActorId` / mapped `display_name`) and explicit author-supplied rationale notes actually recorded in Automerge history, displaying explicit fallback indicators (`Unknown actor (<short-id>)`, short `ActorId` disambiguation on name collisions, and `"No rationale note provided"`) whenever metadata is absent or ambiguous, and shall never fabricate authors or guess author intent.
- **Rationale / Source:** Enforces truthful attribution, missing-rationale honesty, and unauthenticated-LAN transparency grounded in `[SRC-05]` and `[SRC-11]` (`OBJ-4`, `OBJ-7`, [[Scope-and-Boundaries]] §1–§2, [[Stakeholders-and-Actors]] §4, [[2026-12-09-weft-design]] §5.4–§5.5, `ASM-02`, `OQ-07`).
- **MoSCoW Priority:** `Must` — Non-negotiable academic and architectural integrity property (Release Tier: `MVP`).
- **Verification Method:** Automated adversarial unit/integration tests in `weft-core` and UI inspection verifying fallback strings on missing `actors` profiles, duplicate `display_name` collisions, and changes committed without rationale notes, plus Stage 7 trust-boundary documentation review.
- **Acceptance Criteria:** `AC-039`
- **Related Actors & Use Cases:** Actors: `ACT-1`, `ACT-2` | Related UCs: `UC-016`, `UC-024`, `UC-028`, `UC-029`
- **Status:** `Proposed`

### NFR-008: Core/UI Architectural Separation

- **Category:** Maintainability & Layered Modularity
- **Statement:** The system shall encapsulate all document data models, Automerge wrapping, tree projection, semantic diffing, attribution extraction, last-seen review-state logic, and persistence/transport abstractions inside `weft-core` with zero compile-time or runtime dependencies on `tauri`, webview APIs, or frontend packages.
- **Rationale / Source:** Directly enforces `OBJ-2` layered architecture and enables headless evaluation in `weft-eval` (`[[2026-12-09-weft-design]]` §5.8, `[SRC-19]`).
- **MoSCoW Priority:** `Must` — Core architectural boundary checked throughout implementation (Release Tier: `MVP`).
- **Verification Method:** Automated `cargo tree -p weft-core` and manifest inspection verifying zero `tauri` or UI crate dependencies in `crates/weft-core/Cargo.toml` and successful headless compilation/execution of `weft-eval` without desktop targets.
- **Acceptance Criteria:** `AC-040`
- **Related Actors & Use Cases:** Actors: `ACT-5` | Related UCs: `UC-036`
- **Status:** `Approved`

### NFR-009: Cross-Platform Compatibility

- **Category:** Portability & Interoperability
- **Statement:** The system shall compile and execute both the Rust core/sync crates and the Tauri desktop client across Windows, macOS, and Linux targets, and shall synchronize Automerge documents bidirectionally over LAN between peers running on heterogeneous operating systems.
- **Rationale / Source:** Directly reflects target platforms specified in [[Project-Charter]] §5 and [[Project-Outline-Reference]] §5 (`OBJ-2`, `ASM-05`, `[SRC-19]`).
- **MoSCoW Priority:** `Should` — Multi-OS build and cross-platform LAN interop validated across host machine and VMs/second device (Release Tier: `Evaluation / Extended`).
- **Verification Method:** Platform build matrix verification and manual/automated cross-OS LAN sync checklist verifying document creation, structural edits, `IP:port` sync, and converged digest rendering across Windows, macOS, and Linux environments.
- **Acceptance Criteria:** `AC-041`
- **Related Actors & Use Cases:** Actors: `ACT-1`, `ACT-2`, `ACT-4` | Related UCs: `UC-018`, `UC-020`
- **Status:** `Approved`

### NFR-010: Local-First Privacy and Safe Diagnostics

- **Category:** Privacy & Diagnostic Hygiene
- **Statement:** The system shall store all workspace documents, histories, and review checkpoints strictly on user-controlled local storage without outbound cloud connections or background external telemetry, and shall omit plain-text node `body` and `title` content from default diagnostic log output.
- **Rationale / Source:** Protects local-first user privacy (`OBJ-1`, `OBJ-4`, `[SRC-01]`) while still allowing safe troubleshooting during Stage 6–7 evaluation.
- **MoSCoW Priority:** `Should` — Strengthens local-first privacy posture beyond eliminating cloud storage (Release Tier: `Evaluation / Extended`).
- **Verification Method:** Static inspection of outbound network endpoints (confirming only LAN transport listeners/targets configured by the user) plus automated logging assertions verifying default log traces emit IDs/hashes/counts without leaking node text payloads.
- **Acceptance Criteria:** `AC-042`
- **Related Actors & Use Cases:** Actors: `ACT-1`, `ACT-3`, `ACT-4` | Related UCs: `UC-012`, `UC-015`, `UC-020`
- **Status:** `Proposed`

### NFR-011: Evaluation Reproducibility

- **Category:** Testability & Scientific Reproducibility
- **Statement:** The system shall ensure reproducible automated evaluation by pinning Rust (`Cargo.lock`) and frontend (`pnpm-lock.yaml`) dependencies, supporting deterministic fixed RNG seeds for `proptest` scenario replay (`weft-eval`), and recording full benchmark environment parameters (OS, CPU, Rust/Automerge versions, workload counts) alongside every evaluation run.
- **Rationale / Source:** Enforces reproducible academic evaluation rigor and zero fabricated evidence (`OBJ-5`, `OBJ-7`, [[Scope-and-Boundaries]] §2, [[Documentation-Conventions]] §5, [[2026-12-09-weft-design]] §2.1, `[SRC-20]`, `[SRC-21]`, `OQ-06`).
- **MoSCoW Priority:** `Must` — Essential for credible, repeatable verification in Stage 7 (Release Tier: `MVP`).
- **Verification Method:** Running `weft-eval` twice with identical seed and lockfile configurations and verifying identical counterexample reproduction and structured metadata output (versions, OS, parameters).
- **Acceptance Criteria:** `AC-043`
- **Related Actors & Use Cases:** Actors: `ACT-5` | Related UCs: `UC-036`
- **Status:** `Proposed`

### NFR-012: Comparative Usability and Learnability

- **Category:** Usability & Empirical Study Support
- **Statement:** The system shall support a controlled within-subjects evaluation (`~8–12` volunteer participants, strictly gated on university/supervisor ethics approval and informed consent per `OQ-05`) comparing participant task completion time and change-identification accuracy between Weft Review Mode and Weft Silent-Merge Mode across counterbalanced collaborative editing tasks, without pre-assuming unmeasured outcome magnitudes.
- **Rationale / Source:** Directly implements `OBJ-6` usability evaluation while isolating the causal effect of the review layer (`[[2026-12-09-weft-design]]` §5.9, `[SRC-13]`, `ASM-04`, `OQ-05`).
- **MoSCoW Priority:** `Must` — Mandatory deliverable under `OBJ-6` (Release Tier: `Evaluation / Extended`; human-subject execution gated on `OQ-05`).
- **Verification Method:** Ethics-approved usability study protocol capturing per-task elapsed time, structured accuracy scores (identifying `what`, `where`, `who`, and `why` when supplied), mode order counterbalancing, and paired statistical/descriptive comparison documented in Stage 5/7.
- **Acceptance Criteria:** `AC-044`
- **Related Actors & Use Cases:** Actors: `ACT-1`, `ACT-5` | Related UCs: `UC-025`, `UC-026`, `UC-028`, `UC-035`
- **Status:** `Proposed`
