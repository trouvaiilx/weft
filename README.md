# Weft

**Design and Evaluation of a Review-Oriented, Offline-First Synchronization Layer for Hierarchical Collaborative Documents Using Automerge in Rust**

Weft is an offline-first, review-oriented synchronization layer built in Rust on top of the Automerge CRDT engine for tree-structured collaborative documents (`add`, `delete`, `rename`, `edit`, and `move`). Delivered as a cross-platform Tauri desktop application, it surfaces synchronized changes since each peer's `last-seen` checkpoint as attributed, reviewable semantic diffs rather than silently merged updates.

## Project Status

- **Current Stage:** `Stage 0–2 Planning / Documentation Baseline` (no product code scaffolded yet)
- **Context:** BIT304 Final Year Project I (`E2400077`, `E2400067`, `E2400072`)

## Key Documentation

- **Obsidian Vault Entry Point:** [docs/00-Home.md](docs/00-Home.md)
- **Approved System Design Specification:** [docs/superpowers/specs/2026-12-09-weft-design.md](docs/superpowers/specs/2026-12-09-weft-design.md)
- **Confirmed Project Outline Reference:** [docs/00-project/Project-Outline-Reference.md](docs/00-project/Project-Outline-Reference.md)
