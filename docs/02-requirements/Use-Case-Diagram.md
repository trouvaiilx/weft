---
title: Use-Case Diagram
status: Proposed
created: 2026-12-09
updated: 2026-12-23
tags:
  - weft
  - stage-2
  - use-cases
  - diagram
  - mermaid
related:
  - "[[00-Home]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[Documentation-Conventions]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Requirements-Overview]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Use-Case-Catalogue]]"
  - "[[Requirements-Traceability-Matrix]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[ADR-0012-Split-View-Panes]]"
---

# Use-Case Diagram

> **Status:** `Proposed` (Visualizes all 58 use cases `UC-001`..`UC-058` defined in [[Use-Case-Catalogue]] and all five canonical system actors `ACT-1`..`ACT-5` defined in [[Stakeholders-and-Actors]]; epistemic standing mirrors the underlying requirements in [[Requirements-Overview]].)

This note presents Weft's system-boundary use-case overview across seven functional domains, key cross-use-case `includes`/`extends` relationships, explanatory domain summaries, and the complete actor-participation matrix. Full 12-field behavioral flows reside in [[Use-Case-Catalogue]], and forward traceability resides in [[Requirements-Traceability-Matrix]].

---

## UML Notation Limitation Note

Mermaid does not support native UML Use Case diagram syntax—specifically, it provides no built-in stick-figure actor glyphs, no formal UML oval shape with detached external labels, and no native UML `«include»`/`«extend»` connector grammar. In compliance with [[Documentation-Conventions]] §5 for Obsidian-compatible Mermaid rendering:

- **Diagram type:** Uses `flowchart LR` rather than unsupported non-standard diagram types.
- **System boundary:** Uses `subgraph WEFT["Weft System Boundary"]` enclosing eight domain subgraphs (`1`..`8`; Domain 6 added in Stage 6d, Domain 7 in Stage 6e, Domain 8 in Stage 6f).
- **Actors:** Placed outside the `WEFT` boundary—primary/analytical actors (`ACT-1`, `ACT-5`) on the left, and collaborating peer, local persistence, and LAN transport actors (`ACT-2`, `ACT-3`, `ACT-4`) on the right.
- **Use cases:** Rendered as stadium/pill nodes `(["..."])` with double-quoted labels and zero HTML tags so Obsidian renders all parentheses, colons, and identifiers safely.
- **Relationships:** Figure 1 displays undirected actor associations (`---`) matching [[Use-Case-Catalogue]], while Figure 2 renders UML `«include»` and `«extend»` relationships (plus study-mode UI suppression) using dashed arrows (`-.->`) with plain quoted labels (`"includes"`, `"extends"`, `"toggles / suppresses"`).

---

## 1. System Boundary & Complete 51-Use-Case Overview

```mermaid
flowchart LR
  ACT1["ACT-1: Local Document User (Primary)"]
  ACT5["ACT-5: Test Harness and Evaluator (Automated)"]

  subgraph WEFT["Weft System Boundary"]
    subgraph D1["1. Hierarchical Document Work"]
      UC001(["UC-001: Create new local document"])
      UC002(["UC-002: Open existing local document"])
      UC003(["UC-003: View and navigate document tree"])
      UC004(["UC-004: Add node at root or parent"])
      UC005(["UC-005: Edit node body text"])
      UC006(["UC-006: Rename node title"])
      UC007(["UC-007: Delete node and subtree"])
      UC008(["UC-008: Move node to different parent"])
      UC009(["UC-009: Reorder node among siblings"])
    end

    subgraph D2["2. Offline and Local-First Resilience"]
      UC010(["UC-010: Author and restructure offline"])
      UC011(["UC-011: Reopen persisted state after restart"])
      UC012(["UC-012: Detect unreachable peer non-blocking"])
      UC013(["UC-013: Resume sync after connectivity returns"])
      UC014(["UC-014: Recover from interrupted sync transfer"])
      UC015(["UC-015: Handle storage failure without corruption"])
    end

    subgraph D3["3. Peer Sync and Structural Convergence"]
      UC016(["UC-016: Configure display name and identity"])
      UC017(["UC-017: Discover peers via optional mDNS"])
      UC018(["UC-018: Connect via manual IP and port"])
      UC019(["UC-019: Browse and pull shared peer doc"])
      UC020(["UC-020: Trigger on-demand sync session"])
      UC021(["UC-021: Converge concurrent text edits"])
      UC022(["UC-022: Resolve concurrent move cycles"])
      UC023(["UC-023: Rescue child under deleted parent"])
    end

    subgraph D4["4. Review, last-seen and Attribution"]
      UC024(["UC-024: Attach optional rationale note"])
      UC025(["UC-025: View unreviewed remote changes"])
      UC026(["UC-026: Inspect semantic diff details"])
      UC027(["UC-027: Inspect old and new move paths"])
      UC028(["UC-028: Inspect attribution and rationale"])
      UC029(["UC-029: Inspect compound conflict changes"])
      UC030(["UC-030: Navigate to node or tombstone"])
      UC031(["UC-031: Mark reviewed to advance last-seen"])
      UC032(["UC-032: Preserve mid-review arrivals unread"])
    end

    subgraph D5["5. Data Portability and Evaluation Support"]
      UC033(["UC-033: Export local doc to .weft backup"])
      UC034(["UC-034: Import doc from .weft backup"])
      UC035(["UC-035: Toggle Silent-Merge Study Mode"])
      UC036(["UC-036: Execute convergence and eval suites"])
    end

    subgraph D6["6. Document Lifecycle Maintenance"]
      UC037(["UC-037: Rename a document"])
      UC038(["UC-038: Review a peer's document rename"])
      UC039(["UC-039: Delete a document from this computer"])
    end

    subgraph D7["7. Rich Section Text"]
      UC040(["UC-040: Format text in a section body"])
      UC041(["UC-041: Add, edit, or open a link in a section body"])
      UC042(["UC-042: Review a peer's formatting change"])
    end
    subgraph D8["8. Live Collaboration"]
      UC043(["UC-043: Put a document live and invite collaborators"])
      UC044(["UC-044: Join a live document from an invite code"])
      UC045(["UC-045: Edit a live document together in real time"])
      UC046(["UC-046: See where collaborators are working"])
      UC047(["UC-047: Follow a collaborator"])
      UC048(["UC-048: See who is connected and how"])
      UC049(["UC-049: Follow activity and checkpoint notes as they happen"])
      UC050(["UC-050: Stop, re-invite, or resume a live document"])
      UC051(["UC-051: See a peer's on-demand sync without syncing back"])
    end
    subgraph D9["9. Workspace"]
      UC052(["UC-052: Work in several panes at once"])
      UC053(["UC-053: Start from the home page"])
      UC054(["UC-054: Work by keyboard and look a shortcut up"])
    end
    subgraph D10["10. Clashing Edits"]
      UC055(["UC-055: Choose between clashing versions"])
    end
    subgraph D11["11. Installing and Updating"]
      UC056(["UC-056: Install or remove Weft"])
      UC057(["UC-057: Open a .weft file from the file manager"])
      UC058(["UC-058: Install a newer version"])
    end
  end

  ACT2["ACT-2: Collaborating LAN Peer or Live Collaborator (External)"]
  ACT3["ACT-3: Local Persistence Subsystem (Internal)"]
  ACT4["ACT-4: LAN Sync and Live Transport (Infrastructure)"]

  ACT1 --- UC001
  ACT1 --- UC002
  ACT1 --- UC003
  ACT1 --- UC004
  ACT1 --- UC005
  ACT1 --- UC006
  ACT1 --- UC007
  ACT1 --- UC008
  ACT1 --- UC009
  ACT1 --- UC010
  ACT1 --- UC011
  ACT1 --- UC012
  ACT1 --- UC013
  ACT1 --- UC014
  ACT1 --- UC015
  ACT1 --- UC016
  ACT1 --- UC017
  ACT1 --- UC018
  ACT1 --- UC019
  ACT1 --- UC020
  ACT1 --- UC021
  ACT1 --- UC022
  ACT1 --- UC023
  ACT1 --- UC024
  ACT1 --- UC025
  ACT1 --- UC026
  ACT1 --- UC027
  ACT1 --- UC028
  ACT1 --- UC029
  ACT1 --- UC030
  ACT1 --- UC031
  ACT1 --- UC032
  ACT1 --- UC033
  ACT1 --- UC034
  ACT1 --- UC035
  ACT1 --- UC037
  ACT1 --- UC038
  ACT1 --- UC039
  ACT1 --- UC040
  ACT1 --- UC041
  ACT1 --- UC042
  ACT1 --- UC043
  ACT1 --- UC044
  ACT1 --- UC045
  ACT1 --- UC046
  ACT1 --- UC047
  ACT1 --- UC048
  ACT1 --- UC049
  ACT1 --- UC050
  ACT1 --- UC051
  ACT1 --- UC052
  ACT1 --- UC053
  ACT1 --- UC054
  ACT1 --- UC055
  ACT1 --- UC056
  ACT1 --- UC057
  ACT1 --- UC058

  ACT5 --- UC021
  ACT5 --- UC022
  ACT5 --- UC023
  ACT5 --- UC035
  ACT5 --- UC036

  UC013 --- ACT2
  UC014 --- ACT2
  UC017 --- ACT2
  UC018 --- ACT2
  UC019 --- ACT2
  UC020 --- ACT2
  UC021 --- ACT2
  UC022 --- ACT2
  UC023 --- ACT2
  UC028 --- ACT2
  UC029 --- ACT2
  UC032 --- ACT2
  UC038 --- ACT2
  UC042 --- ACT2
  UC044 --- ACT2
  UC045 --- ACT2
  UC046 --- ACT2
  UC047 --- ACT2
  UC048 --- ACT2
  UC049 --- ACT2
  UC051 --- ACT2
  UC055 --- ACT2

  UC001 --- ACT3
  UC002 --- ACT3
  UC010 --- ACT3
  UC011 --- ACT3
  UC013 --- ACT3
  UC014 --- ACT3
  UC015 --- ACT3
  UC016 --- ACT3
  UC019 --- ACT3
  UC020 --- ACT3
  UC024 --- ACT3
  UC025 --- ACT3
  UC031 --- ACT3
  UC032 --- ACT3
  UC033 --- ACT3
  UC034 --- ACT3
  UC037 --- ACT3
  UC038 --- ACT3
  UC039 --- ACT3
  UC040 --- ACT3
  UC041 --- ACT3
  UC042 --- ACT3
  UC043 --- ACT3
  UC044 --- ACT3
  UC045 --- ACT3
  UC049 --- ACT3
  UC050 --- ACT3
  UC052 --- ACT3
  UC053 --- ACT3
  UC056 --- ACT3
  UC057 --- ACT3
  UC058 --- ACT3

  UC012 --- ACT4
  UC013 --- ACT4
  UC014 --- ACT4
  UC017 --- ACT4
  UC018 --- ACT4
  UC019 --- ACT4
  UC020 --- ACT4
  UC032 --- ACT4
  UC039 --- ACT4
  UC043 --- ACT4
  UC044 --- ACT4
  UC045 --- ACT4
  UC048 --- ACT4
  UC050 --- ACT4
  UC051 --- ACT4
```

*Figure 1: Complete Weft use-case boundary grouping `ACT-1`..`ACT-5` outside the system boundary and all 58 actor-goal use cases (`UC-001`..`UC-058`) across eleven domains.*

---

## 2. Key Cross-Use-Case Structural Relationships (`includes` / `extends`)

While Figure 1 maps every actor association, Figure 2 clarifies how core workflows compose (`includes`) and handle optional or boundary branches (`extends`) across domains without duplicating goals:

```mermaid
flowchart LR
  subgraph S1["Offline Authoring and Resilience"]
    U10(["UC-010: Author offline"]) -.->|"includes"| U04(["UC-004..UC-009: Core mutations"])
    U15(["UC-015: Handle storage fault"]) -.->|"extends"| U10
    U11(["UC-011: Reopen after restart"]) -.->|"includes"| U02(["UC-002: Open local doc"])
    U24(["UC-024: Attach rationale note"]) -.->|"extends"| U10
  end

  subgraph S2["Peer Connection, Sync and Convergence"]
    U17(["UC-017: Optional mDNS discovery"]) -.->|"extends"| U18(["UC-018: Establish LAN session (Manual IP:port baseline)"])
    U12(["UC-012: Detect unreachable peer"]) -.->|"extends"| U18
    U20(["UC-020: Trigger on-demand sync"]) -.->|"includes"| U18
    U13(["UC-013: Resume sync"]) -.->|"includes"| U20
    U14(["UC-014: Recover interrupted sync"]) -.->|"extends"| U20
    U20 -.->|"includes"| U21(["UC-021: Converge text edits"])
    U22(["UC-022: Resolve move cycles"]) -.->|"extends"| U20
    U23(["UC-023: Rescue deleted-parent child"]) -.->|"extends"| U20
  end

  subgraph S3["Catch-Up Review and Study Modes"]
    U25(["UC-025: View unreviewed digest"]) -.->|"includes"| U26(["UC-026: Inspect semantic diff"])
    U25 -.->|"includes"| U28(["UC-028: Inspect attribution and note"])
    U27(["UC-027: Inspect move paths"]) -.->|"extends"| U26
    U29(["UC-029: Inspect compound conflicts"]) -.->|"extends"| U26
    U30(["UC-030: Navigate to node or tombstone"]) -.->|"extends"| U25
    U32(["UC-032: Preserve mid-review arrivals"]) -.->|"extends"| U31(["UC-031: Mark reviewed snapshot"])
    U35(["UC-035: Silent-Merge Study Mode"]) -.->|"toggles / suppresses"| U25
    U38(["UC-038: Review a peer's document rename"]) -.->|"extends"| U25
    U55(["UC-055: Choose between clashing versions"]) -.->|"extends"| U29
  end

  subgraph S4["Document Lifecycle Maintenance"]
    U39(["UC-039: Delete a document from this computer"]) -.->|"extends (Export first)"| U33(["UC-033: Export .weft backup"])
    U37(["UC-037: Rename a document"]) -.->|"synced to peers, reviewed in"| U38
  end

  subgraph S5["Rich Section Text"]
    U40(["UC-040: Format text in a section body"]) -.->|"extends"| U05(["UC-005: Edit node body text"])
    U41(["UC-041: Add, edit, or open a link"]) -.->|"extends"| U40
    U42(["UC-042: Review a peer's formatting change"]) -.->|"extends"| U25
  end
  subgraph S6["Live Collaboration"]
    U44(["UC-044: Join a live document"]) -.->|"includes"| U43(["UC-043: Put a document live and invite"])
    U45(["UC-045: Edit a live document together"]) -.->|"extends"| U05
    U49(["UC-049: Activity and checkpoint notes live"]) -.->|"extends"| U25
    U51(["UC-051: See a peer's on-demand sync"]) -.->|"extends"| U20
  end
  subgraph S7["Workspace"]
    U53(["UC-053: Start from the home page"]) -.->|"includes"| U01(["UC-001: Create a document"])
    U53 -.->|"includes"| U02
    U44 -.->|"extends"| U53
  end
```

*Figure 2: Primary `includes` and `extends` dependencies connecting authoring, LAN synchronization, CRDT projection, catch-up review, and usability study modes.*

---

## 3. Domain Grouping & Architectural Boundary Commentary

1. **Hierarchical Document Work (`UC-001`..`UC-009`):** Covers document lifecycle (`UC-001`..`UC-003`) and the five domain operations mandated in [[Project-Charter]] (`add`, `edit`, `rename`, `delete`, `move`) plus sibling `order_key` reordering (`UC-004`..`UC-009`). Only `ACT-1` and internal local storage (`ACT-3`) participate; zero network transport (`ACT-4`) is involved.
2. **Offline & Local-First Resilience (`UC-010`..`UC-015`):** Enforces primary local ownership (`NFR-003`), debounced auto-commits, clean restart restoration of `last_seen_heads` outside shared CRDT state, non-blocking unreachable-peer handling, interrupted sync recovery, and atomic rollback on local storage faults.
3. **Peer Sync & Structural Convergence (`UC-016`..`UC-023`):** Separates local self-asserted identity (`UC-016`) and direct LAN pairing (`UC-017`..`UC-019`) from on-demand `sync::State` convergence (`UC-020`) and pure `weft-core` projection resolution (`UC-021`..`UC-023`). Note that `UC-021`..`UC-023` bridge human LAN sync (`ACT-1`, `ACT-2`) and headless property verification (`ACT-5`).
4. **Review, `last-seen` & Attribution (`UC-024`..`UC-032`):** Captures Weft's post-merge catch-up review layer (`OBJ-4`)—optional rationale checkpointing (`UC-024`), solo-edit-filtered semantic diff (`UC-025`..`UC-027`), honest attribution & compound conflict surfacing (`UC-028`..`UC-029`), node/tombstone navigation (`UC-030`), and snapshot-locked review acknowledgement (`UC-031`..`UC-032`).
5. **Data Portability & Evaluation Support (`UC-033`..`UC-036`):** Provides offline `.weft` archive export/import (`UC-033`..`UC-034`), the Silent-Merge Study Mode comparison baseline (`UC-035`, gated on ethics clearance `OQ-05` for participant trials), and headless `weft-eval` verification (`UC-036`) demonstrating UI-independent Rust core separation (`NFR-008`).
6. **Document Lifecycle Maintenance (`UC-037`..`UC-039`, Stage 6d):** Adds an attributed, synced document rename (`UC-037`) that peers review as a document-level digest entry (`UC-038`, extending `UC-025`), and a local-only delete (`UC-039`) that unshares the document from the LAN session (`ACT-4`) and removes its files atomically (`ACT-3`) while collaborators keep their copies ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]).
7. **Rich Section Text (`UC-040`..`UC-042`, Stage 6e):** Adds native Automerge formatting of section bodies (`UC-040`, extending `UC-005`), links that open only in the system browser (`UC-041`), and review of a peer's formatting change as part of an `edit` entry (`UC-042`, extending `UC-025`); storage stays in `weft-core` and persists through `ACT-3` ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]).
8. **Live Collaboration (`UC-043`..`UC-051`, Stage 6f):** Adds opt-in live documents over iroh on the LAN and internet: going live and inviting (`UC-043`), joining from an invite (`UC-044`, which includes `UC-043`), editing together in real time (`UC-045`, extending `UC-005`), carets and outline presence (`UC-046`), following (`UC-047`), connection details (`UC-048`), live activity and checkpoint notes in the digest (`UC-049`, extending `UC-025`), stop/re-invite/resume (`UC-050`), and the inbound on-demand sync refresh that fixes the reported digest bug (`UC-051`, extending `UC-020`). Networking stays in `weft-sync` behind `ACT-4`; no account or server actor is introduced (invite codes gate access) ([[ADR-0011-Live-Collaboration-over-iroh]]).
9. **Workspace (`UC-052`..`UC-054`, `2026-12-22`):** Adds up to four independent panes over the same documents (`UC-052`), kept between launches on this computer (`ACT-3`); no document changes because of the layout ([[ADR-0012-Split-View-Panes]]). The home page is where a session starts (`UC-053`, which includes `UC-001`), and shortcuts can be used and looked up (`UC-054`).
10. **Clashing Edits (`UC-055`, `2026-12-23`):** Extends `UC-029`: where several people changed the same words at once, `ACT-1` sees every version, `ACT-2`'s among them, and keeps one ([[ADR-0013-Clashing-Edits]]). It is a choice among versions of the same words after the merge, not a rollback of a change or a gate before it.

Consistent with [[Scope-and-Boundaries]], no `Administrator`, `Account Manager`, or `Authentication Provider` actors appear anywhere inside or outside the boundary because centralized sync servers, login credentials, per-change rollback, staging branches, and unrecorded-intent guessing remain explicitly excluded.

---

## 4. Actor-to-Use-Case Participation Matrix

| Actor ID | Actor Name | Type & Status | Participating Use Cases (`UC-001`..`UC-058`) | Count |
|---|---|---|---|---|
| **ACT-1** | **Local Document User** | Primary Human (`Confirmed`) | `UC-001`..`UC-035`, `UC-037`..`UC-058` (Primary actor for all interactive authoring, offline recovery, LAN pairing, catch-up review, backup, study-mode, document lifecycle, rich-text, live collaboration, workspace, clashing-edit, and installing and updating tasks) | 57 |
| **ACT-2** | **Collaborating LAN Peer** | External Peer (`Confirmed`) | `UC-013`, `UC-014`, `UC-017`, `UC-018`, `UC-019`, `UC-020`, `UC-021`, `UC-022`, `UC-023`, `UC-028`, `UC-029`, `UC-032`, `UC-038`, `UC-042`, `UC-044`..`UC-049`, `UC-051`, `UC-055` | 22 |
| **ACT-3** | **Local Persistence Subsystem** | Internal / Secondary (`Proposed`) | `UC-001`, `UC-002`, `UC-010`, `UC-011`, `UC-013`, `UC-014`, `UC-015`, `UC-016`, `UC-019`, `UC-020`, `UC-024`, `UC-025`, `UC-031`, `UC-032`, `UC-033`, `UC-034`, `UC-037`, `UC-038`, `UC-039`, `UC-040`, `UC-041`, `UC-042`, `UC-043`, `UC-044`, `UC-045`, `UC-049`, `UC-050`, `UC-052`, `UC-053`, `UC-056`, `UC-057`, `UC-058` | 32 |
| **ACT-4** | **LAN Sync Transport** (also the live transport since Stage 6f) | Infrastructure (`Proposed`) | `UC-012`, `UC-013`, `UC-014`, `UC-017`, `UC-018`, `UC-019`, `UC-020`, `UC-032`, `UC-039`, `UC-043`, `UC-044`, `UC-045`, `UC-048`, `UC-050`, `UC-051` | 15 |
| **ACT-5** | **Test Harness / Evaluator** | Automated (`Confirmed`) | `UC-021`, `UC-022`, `UC-023`, `UC-035`, `UC-036` (Primary for `UC-036` headless evaluation; verifies `UC-021`..`UC-023` invariants and supports `UC-035` protocol) | 5 |
