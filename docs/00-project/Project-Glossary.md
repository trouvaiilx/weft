---
title: Project Glossary
status: Confirmed
created: 2026-12-09
updated: 2026-12-21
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
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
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
| **ProseMirror** | `Confirmed` | An open-source (MIT) toolkit for rich-text editors in the browser: a schema-checked document model, transactions as steps, decorations and plugins over a `contenteditable` view (`SRC-29`). Weft's section body editor is built on it from Stage 6e ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]). |
| **TipTap** | `Confirmed` | An open-source (MIT) framework of extensions and React bindings over ProseMirror (`SRC-30`). Weft uses its core, React, StarterKit and Link extensions for the section body; it never stores the document itself. |
| **Mark** | `Proposed` | An inline format over a character range, such as bold, italic, strikethrough, inline code or a link with its `href`. In Weft's rich body, marks are Automerge text marks with a fixed expand rule, so concurrent formatting merges by character (`SRC-31`, `SRC-32`). |
| **Block marker** | `Proposed` | A placeholder character (`U+FFFC`) in an Automerge `Text` that carries a small map `{type, parents, attrs}` and starts a new block (paragraph, heading, list item, or a quoted block). Weft's rich body uses Automerge's own block convention (`SRC-31`). |
| **Span** | `Proposed` | One run of a rich `Text` as Automerge reports it: either text with one set of marks, or a block marker. A rich body is read and written as a list of spans. |
| **Plain projection** | `Proposed` | The plain string of a section body: its block texts joined with line breaks, without markers or marks. Find, search, excerpts, export summaries and the review digest's before/after text all read this string, so they behave the same for plain and rich bodies. |
| **Plain-until-formatted** | `Proposed` | Weft's write rule for section bodies: a body stays a plain `Text` with no markers until someone first applies a format or a non-paragraph block, so older documents, the sample file and the Stage 5 corpus are unchanged ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]). |
