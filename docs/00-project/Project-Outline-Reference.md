---
title: BIT304 Project Outline Reference
status: Confirmed
created: 2026-12-09
updated: 2026-12-09
tags: [fyp, reference, outline]
related:
  - "[[Project-Charter]]"
  - "[[00-Home]]"
---

> Exact reference copy of `E2400077_E2400067_E2400072_BIT304 - Project Outline.md`.

## Design and Evaluation of a Review-Oriented, Offline- First Synchronization Layer for Hierarchical Collaborative Documents Using Automerge in Rust

## Final Year Project I BIT304

## Project Outline Document

## 1. PROJECT TITLE

Design and Evaluation of a Review-Oriented, Offline-First Synchronization Layer for Hierarchical Collaborative Documents Using Automerge in Rust

## 2. PROJECT BACKGROUND Problem Analysis:

Collaborative tools such as Notion rely on real-time, cloud-centred

synchronization. This works while everyone is online, but it has two weaknesses. First, users who return after a period away can see that a document has changed, yet they cannot tell what changed, who changed it, or why, without rereading it from the beginning. Second, the document lives on a provider's servers, which limits users' privacy and their control over their own data.

## Technology to solve the problem:

Local-first software addresses the second problem by keeping the primary

copy of the data on the user's device and treating the network as optional. Conflict-free Replicated Data Types (CRDTs) make this practical, because replicas that edit offline are guaranteed to converge when they sync. However, convergence only guarantees that everyone ends up with the same state. It says nothing about whether each user is aware of what changed. Existing CRDT libraries such as Automerge provide merging and history, but they do not provide a user-facing way to review incoming changes in a structured document.

## Our Solution:

This project addresses that gap. It will build a synchronization layer,

written in Rust, on top of the existing Automerge CRDT engine. The layer lets users see what others changed since they last synced, in the style of a version- control diff, for documents organized as a tree of nodes (add, delete, rename, edit, and move). It will be delivered as a cross-platform desktop application built with Tauri, and evaluated for correctness, performance, and usability.

## 3. PROJECT AIM

To design, implement, and evaluate an offline-first synchronization layer

that gives users control and awareness over collaborative changes to hierarchical documents, by presenting synchronized changes as reviewable, attributed differences instead of silently merged updates.


## 4. PROJECT OBJECTIVES

- 1. To review existing literature and systems on CRDTs, local-first software, and change tracking in collaborative tools, and to identify the gap this project addresses.

- 2. To specify the system requirements, including at least 30 use cases, and to design a layered architecture with a UI-independent Rust core and a Tauri desktop client.

- 3. To design a data model for hierarchical documents on Automerge that supports structural operations (create, edit, rename, delete, and move).

- 4. To implement the synchronization and review layer, including per-user tracking of last-seen state, attributed change digests, and a semantic diff for tree-structured documents.

- 5. To evaluate the system for correctness (replica convergence under random offline edits), performance (sync time, memory, and storage growth against document size and offline duration), and diff accuracy.

- 6. To evaluate usability through a small user study comparing how quickly and accurately users identify changes with the system against a conventional approach.

- 7. To document the findings, limitations, and design trade-offs of the approach.

## 5. FACILITIES REQUIRED

Hardware: A development laptop, plus a second device or virtual machines to simulate multiple peers across Windows, macOS, and Linux.

Software: The Rust toolchain, Tauri, Node.js with pnpm, the Automerge Rust library, Git/GitHub, VS Code, Rust testing and benchmarking tools (proptest, criterion), and a UML/diagramming tool.

Other: About 8-12 volunteer participants for the usability study, and ethics approval if the university requires it. No paid cloud services are needed, because peers can sync over a local network.
