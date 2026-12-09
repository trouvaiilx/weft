---
title: Project Glossary
status: Confirmed
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - stage-0
  - glossary
  - terminology
related:
  - "[[00-Home]]"
  - "[[Documentation-Conventions]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[2026-12-09-weft-design]]"
---

# Project Glossary

> **Status:** `Confirmed` for baseline domain concepts; Weft-specific design terms marked `Proposed` reflect [[2026-12-09-weft-design]].

Canonical definitions for technical, CRDT, and review-layer terms used across the Weft vault.

---

| Term | Status | Definition |
|---|---|---|
| **CRDT (Conflict-free Replicated Data Type)** | `Confirmed` | A replicated data structure whose concurrent updates across disconnected replicas are mathematically guaranteed to converge to an identical state upon synchronization without central coordination. |
| **Automerge** | `Confirmed` | An open-source JSON-like CRDT library (with a Rust implementation) providing automatic state merging, collaborative `Text`, actor-tagged change history, and binary sync protocols. |
| **`ActorId`** | `Confirmed` | Automerge's unique identifier assigned to a replica/editing session that tags every change authored by that instance; paired in Weft with a local `display_name` via an in-document `actors` directory. |
| **`ChangeHash` / Heads** | `Confirmed` | A cryptographic-style content hash identifying a specific Automerge change; a set of frontier `ChangeHash` values ("heads") uniquely identifies an immutable snapshot of document history. |
| **`last_seen_heads`** | `Proposed` | The local per-`(DocumentId, LocalUserId)` snapshot (`Vec<ChangeHash>`) persisted outside the shared CRDT document representing the most recent document state the local user explicitly marked as reviewed. |
| **`target_heads`** | `Proposed` | The exact Automerge heads snapshot currently loaded into a user's open review digest; invoking "Mark reviewed" advances `last_seen_heads` to `target_heads` rather than blindly skipping ahead to newly arrived remote changes. |
| **Tombstone** | `Proposed` | A retained deletion marker (`deleted: bool`) on a node in the flat Automerge map that hides the node and its subtree from the live tree while preserving its title, body, and ancestry for review and deterministic conflict resolution. |
| **Fractional Indexing** | `Proposed` | An order-encoding technique using lexicographically sortable `order_key` strings so siblings can be inserted or reordered between existing nodes without renumbering every sibling in the list. |
| **Tree Projection** | `Proposed` | The deterministic pure function in `weft-core` that transforms the flat Automerge `nodes` map at a given heads snapshot into a valid, cycle-free hierarchical tree, applying tombstone subtree hiding, cyclic-move tie-breaking, and orphaned-child rescue. |
| **Semantic Diff** | `Proposed` | A structural and content comparison between the projected trees at `last_seen_heads` and `target_heads` by stable `NodeId` that classifies domain operations (`add`, `delete`, `rename`, `edit`, `move`) and preserves compound/multi-author conflicts. |
| **Change Digest** | `Proposed` | The user-facing, attributed summary generated from a semantic diff and Automerge change metadata, presenting *what* changed, *who* changed it, and any *optional author rationale note* supplied for that edit batch. |
| **Silent-Merge Mode** | `Proposed` | The conventional baseline study mode in Weft's desktop UI where the same tree editor and on-demand LAN sync run with the review digest panel hidden, allowing remote changes to merge silently for controlled usability comparison (`OBJ-6`). |
| **Post-Merge Catch-Up Review** | `Proposed` | Weft's synchronization-and-review workflow in which incoming peer changes converge immediately into the local CRDT replica while remaining flagged as unreviewed relative to `last_seen_heads` until inspected and marked reviewed. |
| **Local-First** | `Confirmed` | Software architecture where primary data lives durably on the user's own device, full editing works offline, and network synchronization enhances collaboration without requiring cloud ownership. |
| **Tauri** | `Confirmed` | A cross-platform desktop application framework combining a Rust backend process with a native OS webview frontend, used in Weft to isolate `weft-core` from the UI layer (`OBJ-2`). |
