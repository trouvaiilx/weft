---
title: Project Charter
status: Confirmed
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - stage-0
  - charter
  - objectives
related:
  - "[[00-Home]]"
  - "[[Project-Outline-Reference]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[2026-12-09-weft-design]]"
---

# Project Charter

> **Status:** `Confirmed` (Derived directly from [[Project-Outline-Reference]] and [[2026-12-09-weft-design]])

---

## 1. Project Identity

| Attribute | Value | Status |
|---|---|---|
| **Formal Title** | Design and Evaluation of a Review-Oriented, Offline-First Synchronization Layer for Hierarchical Collaborative Documents Using Automerge in Rust | `Confirmed` |
| **Working System / Repository Name** | **Weft** (`c:\Users\Yuuji\weft`) | `Confirmed` |
| **Course / Context** | Final Year Project I — BIT304 | `Confirmed` |
| **Team Members** | `E2400077`, `E2400067`, `E2400072` | `Confirmed` |

---

## 2. Problem Analysis & Rationale

### Problem Statement (`Confirmed`)
Cloud-centred collaborative tools such as Notion rely on real-time, server-hosted synchronization. While effective when all collaborators remain online, this architecture introduces two weaknesses:
1. **Lack of change awareness after absence:** Users returning after a period away can see that a document changed, yet cannot tell *what* changed, *who* changed it, or *why* without rereading the document from the beginning.
2. **Loss of data control and privacy:** Storing the primary document copy on a provider's servers limits user ownership, privacy, and offline autonomy.

### Technology Gap (`Confirmed`)
Local-first software keeps the primary copy of data on the user's device and treats the network as optional. Conflict-free Replicated Data Types (CRDTs) such as Automerge guarantee that offline-edited replicas converge when synchronized. However, **convergence alone does not provide change awareness**: Automerge supplies CRDT state merging and low-level history, but lacks a user-facing semantic review layer for structured hierarchical documents.

### Proposed Solution (`Confirmed`)
Weft builds a review-oriented synchronization layer in Rust on top of the Automerge CRDT engine. It surfaces what peers changed since a user's last synchronization checkpoint—in the style of a version-control diff—for documents organized as a tree of nodes (`add`, `delete`, `rename`, `edit`, and `move`), delivered via a cross-platform Tauri desktop application and evaluated for correctness, performance, and usability.

---

## 3. Project Aim (`Confirmed`)

> To design, implement, and evaluate an offline-first synchronization layer that gives users control and awareness over collaborative changes to hierarchical documents, by presenting synchronized changes as reviewable, attributed differences instead of silently merged updates.

---

## 4. Project Objectives (`Confirmed`)

All downstream requirements, architectural components, test suites, and evaluation protocols trace back to these seven approved objectives (aligned verbatim with [[Project-Outline-Reference]]):

| ID | Objective Statement (Verbatim-Aligned) | Primary Stage Coverage | Status |
|---|---|---|---|
| **OBJ-1** | To review existing literature and systems on CRDTs, local-first software, and change tracking in collaborative tools, and to identify the gap this project addresses. | Stage 1 | `Confirmed` |
| **OBJ-2** | To specify the system requirements, including at least 30 use cases, and to design a layered architecture with a UI-independent Rust core and a Tauri desktop client. | Stage 2, Stage 3 | `Confirmed` |
| **OBJ-3** | To design a data model for hierarchical documents on Automerge that supports structural operations (create, edit, rename, delete, and move). | Stage 3, Stage 6 | `Confirmed` |
| **OBJ-4** | To implement the synchronization and review layer, including per-user tracking of last-seen state, attributed change digests, and a semantic diff for tree-structured documents. | Stage 6 | `Confirmed` |
| **OBJ-5** | To evaluate the system for correctness (replica convergence under random offline edits), performance (sync time, memory, and storage growth against document size and offline duration), and diff accuracy. | Stage 5, Stage 7 | `Confirmed` |
| **OBJ-6** | To evaluate usability through a small user study comparing how quickly and accurately users identify changes with the system against a conventional approach. | Stage 5, Stage 7 | `Confirmed` |
| **OBJ-7** | To document the findings, limitations, and design trade-offs of the approach. | Stage 7 | `Confirmed` |

---

## 5. Facilities, Constraints & Governance (`Confirmed`)

- **Hardware:** Development laptop plus a second device or virtual machines to simulate multiple peers across Windows, macOS, and Linux.
- **Software:** Rust toolchain, Tauri, Node.js with `pnpm`, the Automerge Rust library, Git/GitHub, VS Code, Rust testing/benchmarking tools (`proptest`, `criterion`), and UML/diagramming tools. No paid cloud services are required because peers synchronize over a local network.
- **Usability Study & Ethics:** Approximately 8–12 volunteer participants, subject to institutional/supervisor ethics approval and informed consent before recruitment or data collection (`OQ-05` in [[Open-Questions-and-Assumptions]]).
- **Staged Delivery Governance:** Stages 0–4 (baseline, literature review, requirements, architecture, planning) precede substantive product implementation in Stage 6.
