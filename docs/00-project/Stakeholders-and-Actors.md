---
title: Stakeholders and Actors
status: Confirmed
created: 2026-12-09
updated: 2026-12-21
tags:
  - weft
  - stage-0
  - stakeholders
  - actors
related:
  - "[[00-Home]]"
  - "[[Project-Charter]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Project-Glossary]]"
  - "[[2026-12-09-weft-design]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
---

# Stakeholders and Actors

> **Status:** `Confirmed` for project stakeholders and core actor taxonomy; local identity framing (`ActorId` + `display_name`) is `Proposed` per [[2026-12-09-weft-design]] §5.5.

This note separates human/organizational **stakeholders** (who care about project outcomes) from **system actors** (`ACT-1`..`ACT-5`, who interact with Weft in use cases and architecture boundaries).

---

## 1. Project Stakeholders

| Stakeholder Group | Identity / Composition | Key Interests & Responsibilities | Status |
|---|---|---|---|
| **FYP Development Team** | BIT304 students `E2400077`, `E2400067`, `E2400072` | Designing, implementing, evaluating, and defending Weft across Stages 0–7 | `Confirmed` |
| **Academic Supervisor & Examiners** | University BIT304 supervisor and evaluation panel | Verifying rigorous literature grounding, layered architecture, empirical evaluation, honest limitations, and ethics compliance | `Confirmed` |
| **Usability Study Participants** | ~8–12 volunteer participants (subject to ethics approval) | Evaluating task speed and change-identification accuracy across Weft Review Mode vs. Silent-Merge Mode (`OBJ-6`) | `Confirmed` |

---

## 2. System Actors (`ACT-1`..`ACT-5`)

All Stage 2 use cases (`UC-*`) map to one or more of these five canonical system actors:

| Actor ID | Actor Name | Type | Role & Responsibilities in Weft | Status |
|---|---|---|---|---|
| **ACT-1** | **Local Document User** | Primary Human Actor | Authors hierarchical documents offline (`add`, `delete`, `rename`, `edit`, `move`), optionally attaches rationale notes to edit batches, triggers on-demand LAN sync, inspects the attributed review digest, navigates to affected nodes, marks snapshots reviewed, and switches study modes when evaluating. | `Confirmed` *(core actor `Confirmed`; specific review, sync, and study mechanisms `Proposed`)* |
| **ACT-2** | **Collaborating LAN Peer** | External Peer Actor | Remote Weft desktop instance operated by another collaborator on the local network; shares document catalogs, exchanges Automerge sync messages over LAN, and contributes remote-authored changes (`ActorId` + `display_name`). *Amended `2026-12-21` (Stage 6f): for a live document, a collaborator holding its invite code may also be on another network, connected over iroh ([[ADR-0011-Live-Collaboration-over-iroh]]).* | `Confirmed` *(core actor `Confirmed`; specific review, sync, and study mechanisms `Proposed`)* |
| **ACT-3** | **Local Persistence Subsystem** | Internal / Secondary System Actor | Durable local storage layer on the user's device responsible for saving and loading Automerge document bytes, peer sync states, local actor profile, and per-document `(DocumentId, LocalUserId)` `last_seen_heads` checkpoints without mutating shared CRDT state. | `Proposed` |
| **ACT-4** | **LAN Sync Transport** | External Infrastructure / Transport Actor | Local-network WebSocket/TCP listener/client and optional mDNS discovery service mediating peer connection establishment, catalog exchange, and resumable Automerge sync message delivery across peers. *Amended `2026-12-21` (Stage 6f): also the live iroh endpoint carrying continuous sync, presence and activity frames for live documents over the LAN, a direct internet path, or an encrypted relay; the name is kept for traceability.* | `Proposed` |
| **ACT-5** | **Test Harness / Evaluator** | Automated / Analytical Actor | Headless evaluation driver (`weft-eval`) and study protocol runner executing `proptest` randomized offline-edit convergence suites, `criterion` scale benchmarks, and ground-truth diff-accuracy scoring (`precision`/`recall`/`F1`) directly against `weft-core`. | `Confirmed` |

---

## 3. Why No Admin, Account, or Auth Actor Exists

Weft deliberately omits `Administrator`, `Account Manager`, and `Authentication Provider` actors (`Out of scope` per [[Scope-and-Boundaries]]):
- **Local-First Ownership:** Every peer owns its local device repository and collaborates symmetrically over a trusted local area network without a central authority or server-hosted tenant database.
- **Focused Research Scope:** Adding login flows, key distribution, or role-based permissions would obscure the core BIT304 research question—whether post-merge semantic change review improves awareness over silent CRDT convergence.

---

## 4. Local Identity & Attribution Framing (`Proposed`)

Without accounts or cryptographic PKI, attribution uses lightweight local metadata stored cleanly in the Automerge document:
- **Local Identity Pair:** Each installation configures a user-chosen `display_name` paired with a local Automerge `ActorId`.
- **In-Document Actor Directory:** An `actors` map (`ActorId -> ActorProfile`) stores `display_name` and first-seen/updated metadata so peers render human-readable contributor names in the review digest.
- **Honest Edge Cases & Trust Limits:**
  - Missing profile entries render as `Unknown actor (<short-id>)`.
  - Duplicate display names across peers are disambiguated using the short `ActorId` suffix.
  - Because names are self-asserted over unauthenticated LAN connections and timestamps are device-local, attribution provides collaborative visibility rather than cryptographic proof of identity (`Confirmed` limitation to document in Stage 7).
