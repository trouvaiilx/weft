---
title: Scope and Boundaries
status: Confirmed
created: 2026-12-09
updated: 2026-12-27
tags:
  - weft
  - stage-0
  - scope
  - boundaries
related:
  - "[[00-Home]]"
  - "[[Project-Charter]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[2026-12-09-weft-design]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[ADR-0013-Clashing-Edits]]"
  - "[[2026-12-21-stage-6f-live-collaboration]]"
---

# Scope and Boundaries

> **Status:** `Confirmed` for baseline scope and exclusions; approved design choices carry `Proposed` status until validated in Stages 1–6.

This note defines what Weft delivers, which user-approved design decisions shape the system boundary, and what is explicitly excluded.

---

## 1. Scope Matrix

| Category | Capability / Boundary | Epistemic Status | Source / Rationale |
|---|---|---|---|
| **Confirmed In-Scope** | Offline-first local creation, editing, and persistence of hierarchical documents in Rust on top of Automerge | `Confirmed` | [[Project-Outline-Reference]] (`OBJ-3`, `OBJ-4`) |
| **Confirmed In-Scope** | Five structural and content operations on tree nodes: `add`/`create`, `delete`, `rename`, `edit`, and `move` | `Confirmed` | [[Project-Outline-Reference]] (`OBJ-3`) |
| **Confirmed In-Scope** | Per-user tracking of `last-seen` checkpoint state, attributed change digests, and semantic tree diff | `Confirmed` | [[Project-Outline-Reference]] (`OBJ-4`) |
| **Confirmed In-Scope** | Layered architecture separating a UI-independent Rust core (`weft-core`) from a cross-platform Tauri desktop client | `Confirmed` | [[Project-Outline-Reference]] (`OBJ-2`) |
| **Confirmed In-Scope** | Formal requirements specification (30+ distinct actor-goal use cases) and full traceability | `Confirmed` | [[Project-Outline-Reference]] (`OBJ-2`) |
| **Confirmed In-Scope** | Correctness (`proptest` convergence), performance (`criterion` sync time/memory/storage), diff accuracy, and usability evaluations | `Confirmed` | [[Project-Outline-Reference]] (`OBJ-5`, `OBJ-6`) |
| **Approved User Decision** | **Post-merge catch-up review:** Incoming CRDT changes merge immediately upon sync; users review an attributed semantic diff from local `last_seen_heads` to a specific `target_heads` snapshot and explicitly invoke "Mark reviewed" | `Proposed` | Approved user decision in [[2026-12-09-weft-design]] §5.3 |
| **Approved User Decision** | **Titled text tree model:** Single-type nodes (`id`, `parent_id`, `order_key`, `title`, Automerge `Text` `body`, `deleted` tombstone) rather than folder/leaf splits or nested block-trees. *Amended `2026-12-21` (§3): the `body` may carry native Automerge marks and block markers; originally "Titled plain-text tree model … rather than folder/leaf splits or rich-text blocks".* | `Proposed` | Approved user decision in [[2026-12-09-weft-design]] §5.1, amended §5.1a |
| **Approved User Decision** | **Direct LAN P2P + optional mDNS:** WebSocket/TCP direct peer sync with always-available manual `IP:port` entry and optional mDNS local discovery | `Proposed` | Approved user decision in [[2026-12-09-weft-design]] §5.7 |
| **Approved User Decision** | **On-demand sync cadence:** Explicit user-triggered connect-and-sync sessions producing discrete catch-up digests (and cleanly isolating Review vs. Silent-Merge study modes). *Unchanged by the Stage 6f amendment (§3.2): it stays the default and the study condition; live documents are opt-in.* | `Proposed` | Approved user decision in [[2026-12-09-weft-design]] §5.7 |
| **Approved User Decision** | **Optional author rationale notes:** Continuous debounced auto-commit plus optional "Checkpoint / Add rationale note" action; review UI shows author notes when provided and states explicitly when absent | `Proposed` | Approved user decision in [[2026-12-09-weft-design]] §5.4 |
| **Approved User Decision** | **Rich section text (Stage 6e, `2026-12-21`):** Section bodies are edited in TipTap on ProseMirror and may be formatted (bold, italic, strikethrough, inline code, links to `http`/`https`/`mailto`; headings 1–3, nested bulleted and numbered lists, quotes; tables since `2026-12-27`, §3.4) with native Automerge marks and block markers; unformatted bodies stay plain; formatting changes are reviewed as part of `edit` | `Proposed` | User decision of `2026-12-21`; [[2026-12-09-weft-design]] §5.1a; [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] |
| **Approved User Decision** | **Opt-in live collaboration (Stage 6f, `2026-12-21`):** A user may put a document live; members connected through an invite code exchange changes as they are made over iroh QUIC on the LAN, a direct internet path or an encrypted relay, and see each other's carets (first names, fading when idle), people counts, outline presence, follow, connection details and activity notices; on-demand LAN sync is unchanged | `Proposed` | User decision of `2026-12-21`; [[2026-12-09-weft-design]] §5.7a; [[ADR-0011-Live-Collaboration-over-iroh]] |
| **Approved User Decision** | **Subtree delete + concurrent child rescue:** `delete` tombstones a node and hides its subtree while preserving metadata for review; concurrent child adds/moves under a tombstoned parent are rescued to the nearest surviving ancestor or root and surfaced as a conflict | `Proposed` | Approved user decision in [[2026-12-09-weft-design]] §5.6 |
| **Approved User Decision** | **Clashing edits (`2026-12-23`):** Words that several people changed without seeing each other's change are found after the merge by rules on words, numbers and marks, and shown in the review digest with every version; a person chooses which to keep, and nothing is repaired automatically | `Proposed` | User decision of `2026-12-23`; [[ADR-0013-Clashing-Edits]] |
| **Out of Scope / Non-Goal** | Cloud backends, Weft-operated sync servers, central servers, or paid SaaS infrastructure (iroh's public relays as an encrypted fallback for live documents allowed by the `2026-12-21` Stage 6f amendment, §3.2) | `Out of scope` | [[Project-Outline-Reference]]; [[2026-12-09-weft-design]] §2.2 |
| **Out of Scope / Non-Goal** | User accounts, authentication, passwords, role-based access control, or admin hierarchies (per-document invite codes for live documents are not accounts, §3.2) | `Out of scope` | [[2026-12-09-weft-design]] §2.2, §5.5 |
| **Out of Scope / Non-Goal** | Threaded comments, push notifications, and binary/media attachments (rich-text/WYSIWYG formatting removed from this row by the `2026-12-21` Stage 6e amendment, §3.1; real-time presence/cursors by the Stage 6f amendment, §3.2) | `Out of scope` | [[2026-12-09-weft-design]] §2.2 |
| **Out of Scope / Non-Goal** | Pre-merge gated review (blocking CRDT convergence behind per-operation accept/reject staging branches) | `Out of scope` | Approved user decision in [[2026-12-09-weft-design]] §2.2 |
| **Out of Scope / Non-Goal** | Automated selective per-change revert via compensating CRDT operations (deferred as future work due to structural dependency cascades; choosing among versions of the same words is allowed by the `2026-12-23` amendment, §3.3) | `Out of scope` | Approved user decision in [[2026-12-09-weft-design]] §2.2, §5.4 |
| **Out of Scope / Non-Goal** | Automated intention inference (guessing *why* an author edited without an explicit author rationale note) | `Out of scope` | [[2026-12-09-weft-design]] §2.2, §5.4 |

---

## 2. Anti-Goals (Project Failure Conditions)

The following outcomes violate [[Project-Charter]] and must be prevented throughout design and implementation (`Confirmed` / `Out of scope` per [[2026-12-09-weft-design]] §2.3):

1. **Silent merges without review:** Converging peer edits without presenting an attributed semantic change digest defeats the project aim.
2. **Reinventing a CRDT engine:** Implementing custom CRDT state merging instead of building on Automerge violates the architectural premise.
3. **Tauri leakage into domain logic:** Coupling `weft-core` to Tauri runtime state, IPC commands, or webview APIs breaks `OBJ-2`.
4. **Fabricated or overclaimed evidence:** Inventing citations, benchmark metrics, diff-accuracy scores, cryptographic authorship guarantees, or participant results invalidates academic integrity.
5. **Artificial use-case padding:** Splitting trivial UI interactions into duplicate entries to inflate the 30+ use-case count violates `OBJ-2` quality standards.

---

## 3. Amendments

### 3.1 Rich section text (`2026-12-21`, Stage 6e)

- **Decision:** The user decided on `2026-12-21` to replace the section body `<textarea>` with TipTap on ProseMirror and to add native Automerge rich text to section bodies ([[2026-12-21-stage-6e-prosemirror-editor]], [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]).
- **What changed:** "rich-text/WYSIWYG formatting" left the non-goals row of §1, and the "Titled plain-text tree model" decision now allows marks and block markers in the `body` `Text`. Everything else in that row (real-time presence/cursors, threaded comments, push notifications, binary/media attachments) stays out of scope.
- **What did not change:** the single-type titled node tree, the five operations and the five review categories, the LAN-only sync and the `.weft` format. Plain bodies stay plain until someone formats them.
- **Superseded wording** (kept for traceability): *"Real-time presence/cursors, threaded comments, push notifications, rich-text/WYSIWYG formatting, and binary/media attachments"* (Out of Scope) and *"Titled plain-text tree model: … rather than folder/leaf splits or rich-text blocks"* (Approved User Decision).

### 3.2 Live collaboration over LAN and internet (`2026-12-21`, Stage 6f)

- **Decision:** The user decided on `2026-12-21` to add real-time collaboration for 3–10+ people across networks, opt-in per document, over iroh peer-to-peer connections with an encrypted relay fallback, admitted by invite codes, with live carets, presence and notices ([[2026-12-21-stage-6f-live-collaboration]], [[ADR-0011-Live-Collaboration-over-iroh]]).
- **What changed:** "Real-time presence/cursors" left the non-goals row of §1. The cloud row now allows iroh's public relays as an encrypted fallback for live documents only, and the accounts row notes that invite codes are not accounts.
- **What did not change:** on-demand LAN sync and its cadence (the study condition), the five operations and five review categories, the `.weft` format, self-asserted names, and the exclusion of Weft-operated servers, accounts, threaded comments, push notifications and attachments.
- **Superseded wording** (kept for traceability): *"Real-time presence/cursors, threaded comments, push notifications, and binary/media attachments (rich-text/WYSIWYG formatting removed from this row by the `2026-12-21` amendment, §3)"*, *"Cloud backends, hosted sync relays, central servers, or paid SaaS infrastructure"* and *"User accounts, authentication, passwords, role-based access control, or admin hierarchies"* (Out of Scope).

### 3.3 Choosing between clashing versions (`2026-12-23`)

- **Decision:** The user decided on `2026-12-23` that Weft should not merge the same words blindly, and approved rules on words, numbers and marks with a person choosing, rather than language processing or AI ([[ADR-0013-Clashing-Edits]]).
- **What changed:** the review digest shows the versions of words that several people changed at once and lets the user keep one of them, or both. This comes close to the selective revert that §1 rules out, so that row now names the difference: a choice concerns only words that clash, and writes the chosen version as an ordinary edit by the person who chose.
- **What did not change:** incoming changes still merge at once, without a gate before the merge; nothing is repaired or decided automatically; no other change can be taken back from the digest; the five operations and five review categories, the `.weft` format and both sync protocols are as they were; and `Review` and `SilentMerge` still differ only in the digest.
- **Superseded wording** (kept for traceability): *"Automated selective per-change revert via compensating CRDT operations (deferred as future work due to structural dependency cascades)"* (Out of Scope).

### 3.4 Tables in section text (`2026-12-27`)

- **Decision:** A teammate added tables to the section text (`2026-12-26`), and the user asked on `2026-12-27` to have that work checked, corrected and improved for a release ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §8).
- **What changed:** the formats of §3.1 now include tables of header and data cells, at the top level of a section's text.
- **What did not change:** merged cells, column widths, formulas, images and attachments stay out; a change in a table is an ordinary `edit`; the node tree, the `.weft` format and the sync protocols are as they were.
