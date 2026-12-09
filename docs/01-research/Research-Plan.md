---
title: Research Plan
status: Confirmed
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - stage-1
  - research-plan
  - methodology
related:
  - "[[00-Home]]"
  - "[[Project-Charter]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Documentation-Conventions]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Source-Register]]"
  - "[[Literature-Review]]"
  - "[[Related-Systems-Review]]"
---

# Research Plan

> **Status:** `Confirmed` (Stage 1 research protocol executed and verified on `2026-12-09` in support of `OBJ-1` in [[Project-Charter]])

This note defines the research questions, search strategy, source-credibility criteria, and epistemic rules governing Weft's Stage 1 literature and related-systems review.

---

## 1. Research Objectives & Question Mapping

Stage 1 directly satisfies **`OBJ-1`** (*review existing literature and systems on CRDTs, local-first software, and change tracking in collaborative tools, and identify the gap this project addresses*) and generates verified technical foundations for **`OBJ-2`** through **`OBJ-6`**.

| Research Question | Core Inquiry | Linked Objectives | Primary Output Sections |
|---|---|---|---|
| **RQ-1** | What architectural ideals, durability guarantees, and trust/byzantine trade-offs define local-first software compared with cloud-hosted collaboration? | `OBJ-1`, `OBJ-4`, `OBJ-7` | [[Literature-Review]] §1, [[Related-Systems-Review]] |
| **RQ-2** | How do state-based and operation-based CRDTs guarantee convergence under arbitrary offline schedules, and what interleaving or ordering issues affect JSON and sequence types? | `OBJ-1`, `OBJ-3`, `OBJ-5` | [[Literature-Review]] §2 |
| **RQ-3** | What exact document model, history DAG inspection, actor/author metadata, commit-message options, binary format, and sync protocol does the current `automerge` Rust crate (`v0.12.0`) expose—and where do those primitives stop short of user-facing review? | `OBJ-1`, `OBJ-2`, `OBJ-3`, `OBJ-4` | [[Literature-Review]] §3, [[Related-Systems-Review]] §4 |
| **RQ-4** | How do replicated tree models handle concurrent `move` operations, move cycles, subtree deletion, and sibling ordering (`order_key`), and why do nested CRDT maps fail for cross-parent moves? | `OBJ-1`, `OBJ-3`, `OBJ-5` | [[Literature-Review]] §4, [[Open-Questions-and-Assumptions]] (`OQ-01`, `OQ-04`) |
| **RQ-5** | How do hierarchical tree-differencing algorithms and CSCW workspace/asynchronous change-awareness frameworks inform semantic diffs, provenance attribution, and `last-seen` catch-up models? | `OBJ-1`, `OBJ-4`, `OBJ-6` | [[Literature-Review]] §5 |
| **RQ-6** | How do collaborative editors, version-control tools, and layered research prototypes balance real-time/offline authoring with reviewable diffs, and how does Tauri v2 support a UI-independent Rust core? | `OBJ-1`, `OBJ-2`, `OBJ-4` | [[Literature-Review]] §6, [[Related-Systems-Review]] |
| **RQ-7** | What property-based testing (`proptest`) and statistical benchmarking (`criterion`) methodologies rigorously validate CRDT convergence, tree invariants, and scale performance without arbitrary thresholds? | `OBJ-1`, `OBJ-5` | [[Literature-Review]] §7 |

---

## 2. Search Strategy & Verification Protocol

All bibliographic records, DOIs, URLs, crate versions, licenses, and API signatures were verified via live web searches conducted on **`2026-12-09`** rather than recalled from memory.

### Search Domains & Query Groups
1. **Local-First & CRDT Foundations:** Queries targeting Kleppmann et al. (*Onward! '19*), Shapiro et al. (*SSS 2011*), Kleppmann & Beresford (*IEEE TPDS 2017*), Kleppmann & Howard (2020), Nicolaescu et al. (*GROUP '16*), Nédelec et al. (*DocEng '13*), and Weidner & Kleppmann (*arXiv / IEEE TPDS*).
2. **Automerge Rust Crate (`v0.12.0`) & Sync Protocol:** Domain-scoped searches on `crates.io`, `docs.rs/automerge/0.12.0`, and `automerge.org` verifying `AutoCommit`, `Automerge`, `ActorId`, `Author`, `CommitOptions::with_message` / `with_time`, `commit_with`, `get_changes`, `get_at`, `get_heads`, `fork_at`, `diff`, `sync::State`, and `SyncDoc`.
3. **Replicated Tree Moves & Sibling Ordering:** Queries targeting Kleppmann, Mulligan, Gomes, & Beresford (*IEEE TPDS 2021/2022*) and Wallace's multiplayer tree / P2P fractional indexing specifications.
4. **Tree Differencing, Awareness & Collaborative Review:** Queries targeting Chawathe et al. (*SIGMOD '96*), Falleri et al. (*ASE '14* GumTree), Dourish & Bellotti (*CSCW '92*), Gutwin & Greenberg (*CSCW 2002*), Tam & Greenberg (*IJHCS 2006*), and Ink & Switch's *Upwelling* (2023).
5. **Supporting Rust Ecosystem & Testing Crates:** Registry and documentation lookups on `crates.io` and `docs.rs` for `tauri` (`v2.13.0`), `proptest` (`v1.12.0`), `criterion` (`v0.8.2`), `tokio-tungstenite` (`v0.30.0`), `mdns-sd` (`v0.22.1`), `automerge_repo` (`v0.3.0`), `samod-core` (`v0.16.0`), plus Claessen & Hughes (*ICFP '00*).
6. **Related Systems Official Documentation:** Official product/reference documentation lookups for Yjs (`docs.yjs.dev`), Git (`git-scm.com/docs`), Notion (`notion.com/help`), Google Docs (`support.google.com/docs`), and Obsidian (`help.obsidian.md`).

---

## 3. Source Inclusion, Exclusion & Credibility Hierarchy

To preserve academic rigor (`[[Documentation-Conventions]]`), sources are ranked into three explicit credibility tiers in [[Source-Register]]:

| Tier | Source Type | Acceptance Rule |
|---|---|---|
| **Tier 1 (Primary Academic)** | Peer-reviewed journal/conference papers (ACM, IEEE, Springer, Elsevier) and formal technical reports/preprints | Preferred basis for all theoretical CRDT, tree-move, tree-diff, awareness, and testing claims. Exact authors, title, venue, year, pages (where available), and DOI/arXiv ID must be verified. |
| **Tier 2 (Primary Official Docs)** | Official crate registries (`crates.io`), generated API references (`docs.rs`), official project docs (`automerge.org`, `v2.tauri.app`, `docs.yjs.dev`, `git-scm.com`, product help centers) | Authoritative basis for API signatures, crate versions, licenses, and existing product capabilities as of access date `2026-12-09`. |
| **Tier 3 (Primary Lab / Engineering Notes)** | Reputable industrial research labs (Ink & Switch) and original algorithm authors (e.g., Figma multiplayer / fractional indexing) | Used only where peer-reviewed equivalents do not cover the practical engineering pattern, and explicitly labeled as engineering/lab evidence rather than peer-reviewed proof. |

**Exclusion Criteria:** Undated blog summaries, secondary tutorials lacking primary citations, unverified crate APIs remembered from older Automerge releases (e.g., pre-`0.12` assumptions), and proprietary internal claims without public documentation are excluded.

---

## 4. Epistemic Discipline: Evidence vs. Interpretation

Following [[Documentation-Conventions]] §4, every section of [[Literature-Review]] and [[Related-Systems-Review]] enforces a strict structural boundary:

1. **`Source Evidence` (`Confirmed`):** Summarizes only what a cited source (`[SRC-XX]`) empirically proves, specifies, or documents in its published text or API reference.
2. **`Implication for Weft` (`Proposed` / `Assumption` / `Open question`):** States the engineering conclusion, architectural constraint, or unresolved risk Weft derives from that evidence. Design implications remain `Proposed` or `Open question` until validated in Stage 2 requirements, Stage 3 Architecture Decision Records (ADRs), and Stage 5–7 verification runs.

---

## 5. Handoff to Downstream Stages

Stage 1 findings directly feed:
- **Stage 2 (`docs/02-requirements/`):** Verifiable functional and non-functional requirements covering offline-first operations, LAN P2P sync, tree-move/rescue semantics, `last_seen_heads` isolation, honest attribution, and graduated evaluation benchmarks.
- **Stage 3 (`docs/04-architecture/` & ADRs):** Concrete architectural resolutions for `OQ-01` (cycle-breaking tree projection), `OQ-02` (Automerge rationale-batch metadata beyond `CommitOptions::with_message`), `OQ-04` (fractional indexing & tie-breaking), `OQ-06` (pinned crate versions), and `OQ-07` (`ActorId` vs. `automerge` `0.12.0` `Author`).
