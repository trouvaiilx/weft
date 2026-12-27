use std::sync::{Arc, Mutex};

use automerge::sync::{State as SyncState, SyncDoc};
use automerge::transaction::{CommitOptions, Transactable};
use automerge::{ActorId, Author, AutoCommit, ChangeHash, ObjType, ReadDoc, ROOT};
use proptest::prelude::*;
use weft_core::rich_text::{normalize_blocks, plain_blocks};
use weft_core::{
    BlockType, BodyBlock, CellStart, DocumentId, InMemoryStore, InlineMarks, InlineSpan, NodeId,
    ParentKind, ProjectedTree, ProjectionAnomaly, RationaleStatus, ReviewState, SemanticFacet,
    SyncRoundHandler, WeftDocument, WeftError, WeftService,
};
use weft_eval::{
    assert_deterministic_projection, assert_forward_mirror_converged, assert_replicas_converged,
    assert_save_reload_roundtrip, assert_valid_projected_tree, full_mesh_sync_fresh,
    full_mesh_sync_with_states, permuted_pair_edges, split_two_mut, sync_pair_fresh,
    sync_pair_interrupted, sync_pair_with_states, SeededJitter,
};

fn proptest_config() -> ProptestConfig {
    let cases = std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|raw| raw.trim().parse::<u32>().ok())
        .filter(|&c| c > 0)
        .unwrap_or(256);
    ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::with_cases(cases)
    }
}

fn actor(byte: u8) -> ActorId {
    ActorId::from([byte; 16])
}

fn actor_with_prefix(b0: u8, b1: u8, b2: u8, b3: u8) -> ActorId {
    let mut bytes = [0x99u8; 16];
    bytes[0] = b0;
    bytes[1] = b1;
    bytes[2] = b2;
    bytes[3] = b3;
    ActorId::from(bytes)
}

fn parse_heads(strs: &[String]) -> Vec<ChangeHash> {
    strs.iter()
        .map(|s| s.parse::<ChangeHash>().expect("valid ChangeHash hex"))
        .collect()
}

fn nth_live_id(tree: &ProjectedTree, slot: usize) -> Option<NodeId> {
    if tree.nodes.is_empty() {
        return None;
    }
    tree.nodes.keys().nth(slot % tree.nodes.len()).copied()
}

fn nth_sibling_under(
    tree: &ProjectedTree,
    parent: Option<NodeId>,
    slot: Option<usize>,
) -> Option<NodeId> {
    let slot = slot?;
    let siblings: &[NodeId] = match parent {
        None => &tree.roots,
        Some(pid) => tree.nodes.get(&pid)?.children.as_slice(),
    };
    if siblings.is_empty() {
        None
    } else {
        Some(siblings[slot % siblings.len()])
    }
}

fn is_self_or_descendant(tree: &ProjectedTree, ancestor: NodeId, candidate: NodeId) -> bool {
    let mut cur = Some(candidate);
    while let Some(id) = cur {
        if id == ancestor {
            return true;
        }
        cur = tree.nodes.get(&id).and_then(|n| n.parent_id);
    }
    false
}

fn find_first_descendant(tree: &ProjectedTree, node_id: NodeId) -> Option<NodeId> {
    tree.nodes
        .get(&node_id)
        .and_then(|n| n.children.first().copied())
}

#[derive(Debug, Clone)]
enum SymbolicAction {
    Add {
        replica_slot: usize,
        parent_slot: Option<usize>,
        after_slot: Option<usize>,
        title_seed: u8,
        body_seed: u8,
        crlf: bool,
        force_tie: bool,
    },
    Delete {
        replica_slot: usize,
        target_slot: usize,
    },
    Rename {
        replica_slot: usize,
        target_slot: usize,
        title_seed: u8,
        collide_pool: bool,
    },
    /// Stage 6d: rename the document itself (`root.title`, `FR-033`).
    RenameDocument {
        replica_slot: usize,
        title_seed: u8,
        collide_pool: bool,
    },
    Edit {
        replica_slot: usize,
        target_slot: usize,
        edit_mode: u8,
        text_seed: u8,
    },
    /// Stage 6e: format a section body (`FR-035`): marks, block types, nesting, links.
    Format {
        replica_slot: usize,
        target_slot: usize,
        format_mode: u8,
        seed: u8,
    },
    Move {
        replica_slot: usize,
        node_slot: usize,
        target_parent_slot: Option<usize>,
        after_slot: Option<usize>,
        test_cycle_guard: bool,
        force_tie: bool,
    },
    Reorder {
        replica_slot: usize,
        node_slot: usize,
        slot_position: usize,
        force_tie: bool,
    },
    Checkpoint {
        replica_slot: usize,
        note_seed: u8,
        test_blank_guard: bool,
    },
    Sync {
        peer_a_slot: usize,
        peer_b_slot: usize,
        include_duplicate_replay: bool,
    },
    InterruptedSync {
        peer_a_slot: usize,
        peer_b_slot: usize,
        deliver_frames: usize,
        post_edit_seed: u8,
    },
}

fn arb_symbolic_action() -> impl Strategy<Value = SymbolicAction> {
    prop_oneof![
        4 => (
            0usize..5,
            prop::option::of(0usize..24),
            prop::option::of(0usize..24),
            any::<u8>(),
            any::<u8>(),
            any::<bool>(),
            prop::bool::weighted(0.25),
        )
            .prop_map(|(replica_slot, parent_slot, after_slot, title_seed, body_seed, crlf, force_tie)| {
                SymbolicAction::Add {
                    replica_slot,
                    parent_slot,
                    after_slot,
                    title_seed,
                    body_seed,
                    crlf,
                    force_tie,
                }
            }),
        2 => (0usize..5, 0usize..24)
            .prop_map(|(replica_slot, target_slot)| SymbolicAction::Delete {
                replica_slot,
                target_slot,
            }),
        2 => (0usize..5, 0usize..24, any::<u8>(), prop::bool::weighted(0.35))
            .prop_map(|(replica_slot, target_slot, title_seed, collide_pool)| SymbolicAction::Rename {
                replica_slot,
                target_slot,
                title_seed,
                collide_pool,
            }),
        1 => (0usize..5, any::<u8>(), prop::bool::weighted(0.35))
            .prop_map(|(replica_slot, title_seed, collide_pool)| SymbolicAction::RenameDocument {
                replica_slot,
                title_seed,
                collide_pool,
            }),
        3 => (0usize..5, 0usize..24, 0u8..5, any::<u8>())
            .prop_map(|(replica_slot, target_slot, edit_mode, text_seed)| SymbolicAction::Edit {
                replica_slot,
                target_slot,
                edit_mode,
                text_seed,
            }),
        3 => (0usize..5, 0usize..24, any::<u8>(), any::<u8>())
            .prop_map(|(replica_slot, target_slot, format_mode, seed)| SymbolicAction::Format {
                replica_slot,
                target_slot,
                format_mode,
                seed,
            }),
        4 => (
            0usize..5,
            0usize..24,
            prop::option::of(0usize..24),
            prop::option::of(0usize..24),
            prop::bool::weighted(0.25),
            prop::bool::weighted(0.25),
        )
            .prop_map(|(replica_slot, node_slot, target_parent_slot, after_slot, test_cycle_guard, force_tie)| {
                SymbolicAction::Move {
                    replica_slot,
                    node_slot,
                    target_parent_slot,
                    after_slot,
                    test_cycle_guard,
                    force_tie,
                }
            }),
        3 => (0usize..5, 0usize..24, 0usize..24, prop::bool::weighted(0.25))
            .prop_map(|(replica_slot, node_slot, slot_position, force_tie)| SymbolicAction::Reorder {
                replica_slot,
                node_slot,
                slot_position,
                force_tie,
            }),
        2 => (0usize..5, any::<u8>(), prop::bool::weighted(0.3))
            .prop_map(|(replica_slot, note_seed, test_blank_guard)| SymbolicAction::Checkpoint {
                replica_slot,
                note_seed,
                test_blank_guard,
            }),
        3 => (0usize..5, 0usize..5, prop::bool::weighted(0.4))
            .prop_map(|(peer_a_slot, peer_b_slot, include_duplicate_replay)| SymbolicAction::Sync {
                peer_a_slot,
                peer_b_slot,
                include_duplicate_replay,
            }),
        2 => (0usize..5, 0usize..5, 1usize..=3, any::<u8>())
            .prop_map(|(peer_a_slot, peer_b_slot, deliver_frames, post_edit_seed)| {
                SymbolicAction::InterruptedSync {
                    peer_a_slot,
                    peer_b_slot,
                    deliver_frames,
                    post_edit_seed,
                }
            }),
    ]
}

struct ReplicaCluster {
    doc_id: DocumentId,
    actors: Vec<ActorId>,
    replicas: Vec<WeftDocument>,
    sync_states: Vec<Vec<SyncState>>,
    genesis_heads: Vec<ChangeHash>,
}

fn init_k_replicas(k: usize, jitter_seed: u64) -> ReplicaCluster {
    assert!((2..=5).contains(&k));
    let doc_id = DocumentId::new();
    let actors: Vec<ActorId> = (0..k).map(|i| actor((i as u8) + 1)).collect();
    let mut jitter = SeededJitter::new(jitter_seed);

    let mut r0 = WeftDocument::create_document(doc_id, actors[0].clone(), "Multi-Replica Eval")
        .expect("create genesis");
    r0.upsert_actor("Replica 0", 1_000).expect("upsert actor 0");
    let seed_a = r0
        .add_node_with_jitter(
            None,
            "Seed A".into(),
            "alpha\nbeta".into(),
            None,
            &mut jitter,
        )
        .expect("add Seed A");
    let _seed_b = r0
        .add_node_with_jitter(
            Some(seed_a),
            "Seed B".into(),
            "gamma".into(),
            None,
            &mut jitter,
        )
        .expect("add Seed B");
    let _seed_c = r0
        .add_node_with_jitter(
            None,
            "Seed C".into(),
            "delta".into(),
            Some(seed_a),
            &mut jitter,
        )
        .expect("add Seed C");
    r0.flush_commit().expect("flush genesis");

    let mut replicas = Vec::with_capacity(k);
    replicas.push(r0);
    for (idx, actor_id) in actors.iter().enumerate().skip(1) {
        let mut r = WeftDocument::empty_for_sync(doc_id, actor_id.clone());
        let (left, right) = (&mut replicas[0], &mut r);
        sync_pair_fresh(left, right).expect("bootstrap sync");
        r.upsert_actor(&format!("Replica {idx}"), 1_000 + idx as i64)
            .expect("upsert actor");
        r.flush_commit().expect("flush actor upsert");
        replicas.push(r);
    }

    let mut states = vec![vec![SyncState::new(); k]; k];
    let init_edges = permuted_pair_edges(k, jitter_seed ^ 0x5555);
    full_mesh_sync_with_states(&mut replicas, &mut states, &init_edges).expect("initial mesh sync");
    let genesis_heads = replicas[0].heads();
    for r in &replicas {
        assert_deterministic_projection(r, None);
    }

    ReplicaCluster {
        doc_id,
        actors,
        replicas,
        sync_states: states,
        genesis_heads,
    }
}

fn distinct_pair(k: usize, slot_a: usize, slot_b: usize) -> (usize, usize) {
    let a = slot_a % k;
    let b = (a + 1 + (slot_b % (k - 1))) % k;
    (a, b)
}

fn apply_edit_mode(existing: &str, mode: u8, step_idx: usize, seed: u8) -> String {
    match mode % 5 {
        0 => format!("Edited-{step_idx}-{seed}\nline two"),
        1 => format!("{existing}\nAppended-{step_idx}-{seed}"),
        2 => format!("Prefix-{seed}\r\n{existing}"),
        3 => {
            if existing.is_empty() {
                format!("Replaced-{seed}")
            } else {
                let half = existing
                    .char_indices()
                    .nth(existing.chars().count() / 2)
                    .map(|(idx, _)| idx)
                    .unwrap_or(existing.len());
                format!("{}[mid:{seed}]{}", &existing[..half], &existing[half..])
            }
        }
        _ => String::new(),
    }
}

/// The node's body as blocks: its rich blocks, or one paragraph per line of a plain body.
fn current_blocks(tree: &ProjectedTree, id: NodeId) -> Vec<BodyBlock> {
    let node = &tree.nodes[&id];
    node.body_blocks
        .clone()
        .unwrap_or_else(|| plain_blocks(&node.body))
}

/// Edits a body's text the way the editor would: a plain body as a string; a rich body by
/// rewriting the text of its last run, keeping the marks (`edit_node_body` refuses rich bodies).
fn edit_body_text(
    doc: &mut WeftDocument,
    tree: &ProjectedTree,
    id: NodeId,
    f: impl FnOnce(&str) -> String,
) {
    let node = &tree.nodes[&id];
    match node.body_blocks.clone() {
        None => doc
            .edit_node_body(id, &f(&node.body))
            .expect("edit_node_body must succeed on a plain body"),
        Some(mut blocks) => {
            let block = blocks.last_mut().expect("a rich body has a block");
            match block.spans.last_mut() {
                Some(span) => span.text = f(&span.text),
                None => block.spans.push(InlineSpan {
                    text: f(""),
                    marks: InlineMarks::default(),
                }),
            }
            doc.edit_node_body_blocks(id, &blocks)
                .expect("edit_node_body_blocks must succeed on a rich body");
        }
    }
}

/// One formatting step, chosen by `mode`, on the block and run picked by `seed`.
fn apply_format_mode(
    mut blocks: Vec<BodyBlock>,
    mode: u8,
    step_idx: usize,
    seed: u8,
) -> Vec<BodyBlock> {
    let bi = seed as usize % blocks.len();
    let block = &mut blocks[bi];
    match mode % 10 {
        // Toggle bold (or italic) on the first run, splitting off its first half.
        0 | 1 => {
            if block.spans.is_empty() {
                block.spans.push(InlineSpan {
                    text: format!("Fmt-{step_idx}"),
                    marks: InlineMarks::default(),
                });
            }
            let first = block.spans.remove(0);
            let cut = first
                .text
                .char_indices()
                .nth(first.text.chars().count() / 2)
                .map_or(first.text.len(), |(i, _)| i);
            let mut toggled = first.marks.clone();
            if mode.is_multiple_of(10) {
                toggled.bold = !toggled.bold;
            } else {
                toggled.italic = !toggled.italic;
            }
            block.spans.insert(
                0,
                InlineSpan {
                    text: first.text[cut..].to_string(),
                    marks: first.marks,
                },
            );
            block.spans.insert(
                0,
                InlineSpan {
                    text: first.text[..cut].to_string(),
                    marks: toggled,
                },
            );
        }
        // Cycle the block type: paragraph -> heading 1..3 -> bullet -> numbered -> paragraph.
        2 => {
            let (next, level) = match (block.block_type, block.level) {
                (BlockType::Paragraph, _) => (BlockType::Heading, Some(1)),
                (BlockType::Heading, Some(l)) if l < 3 => (BlockType::Heading, Some(l + 1)),
                (BlockType::Heading, _) => (BlockType::UnorderedListItem, None),
                (BlockType::UnorderedListItem, _) => (BlockType::OrderedListItem, None),
                (BlockType::OrderedListItem, _) => (BlockType::Paragraph, None),
            };
            block.block_type = next;
            block.level = level;
        }
        // Indent (push a parent) or, at the depth limit, outdent.
        3 => {
            if block.parents.len() >= 6 || seed.is_multiple_of(3) {
                block.parents.pop();
            } else {
                block.parents.push(match seed % 3 {
                    1 => ParentKind::UnorderedListItem,
                    _ => ParentKind::Blockquote,
                });
            }
        }
        // Link (or unlink) the last run.
        4 => {
            if let Some(span) = block.spans.last_mut() {
                span.marks.link = match span.marks.link {
                    Some(_) => None,
                    None => Some(format!("https://example.org/{step_idx}")),
                };
            }
        }
        // Split: a new formatted block after this one.
        5 => {
            let new_block = BodyBlock {
                block_type: BlockType::UnorderedListItem,
                level: None,
                parents: block.parents.clone(),
                starts: None,
                spans: vec![InlineSpan {
                    text: format!("Item-{step_idx}-{seed}"),
                    marks: InlineMarks {
                        code: seed.is_multiple_of(2),
                        strike: seed % 2 == 1,
                        ..InlineMarks::default()
                    },
                }],
            };
            blocks.insert(bi + 1, new_block);
        }
        // Tables: a new one after this block, or a row or column more or less in this one.
        7..=9 => return apply_table_mode(blocks, bi, mode, step_idx, seed),
        // Join: merge this block's runs into the previous block.
        _ => {
            if bi > 0 {
                let removed = blocks.remove(bi);
                blocks[bi - 1].spans.extend(removed.spans);
            } else {
                block.spans.push(InlineSpan {
                    text: "\nbreak".into(),
                    marks: InlineMarks::default(),
                });
            }
        }
    }
    blocks
}

/// One table step at block `bi`, as the editor's table commands write it.
fn apply_table_mode(
    mut blocks: Vec<BodyBlock>,
    bi: usize,
    mode: u8,
    step_idx: usize,
    seed: u8,
) -> Vec<BodyBlock> {
    let cell = |starts, text: String| BodyBlock {
        block_type: BlockType::Paragraph,
        level: None,
        parents: vec![ParentKind::TableCell],
        starts: Some(starts),
        spans: vec![InlineSpan {
            text,
            marks: InlineMarks::default(),
        }],
    };
    // The table around the block, as rows of cells of blocks.
    let begins = |block: &BodyBlock| block.starts == Some(CellStart::Table);
    let start = (0..=bi)
        .rev()
        .take_while(|&i| blocks[i].cell().is_some())
        .find(|&i| begins(&blocks[i]));
    let Some(start) = start else {
        let new = [
            CellStart::Table,
            CellStart::Cell,
            CellStart::Row,
            CellStart::Cell,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, starts)| cell(starts, format!("Cell-{step_idx}-{i}")));
        blocks.splice(bi + 1..bi + 1, new);
        return blocks;
    };
    let end = (start + 1..blocks.len())
        .find(|&i| blocks[i].cell().is_none() || begins(&blocks[i]))
        .unwrap_or(blocks.len());
    let mut rows: Vec<Vec<Vec<BodyBlock>>> = Vec::new();
    for block in blocks[start..end].iter().cloned() {
        match block.starts {
            Some(CellStart::Cell) => rows.last_mut().expect("a row").push(vec![block]),
            Some(_) => rows.push(vec![vec![block]]),
            None => rows
                .last_mut()
                .and_then(|row| row.last_mut())
                .expect("a cell")
                .push(block),
        }
    }
    let (y, x) = (seed as usize % rows.len(), seed as usize / 16);
    let width = rows[y].len();
    match (mode % 10, seed % 2) {
        (7, _) => {
            let row = (0..width).map(|i| vec![cell(CellStart::Cell, format!("R{step_idx}-{i}"))]);
            rows.insert(y + 1, row.collect());
        }
        (8, _) => {
            for row in &mut rows {
                let new = vec![cell(CellStart::Cell, format!("C{step_idx}"))];
                row.insert((x % width + 1).min(row.len()), new);
            }
        }
        (_, 0) => {
            rows.remove(y);
        }
        _ => {
            for row in &mut rows {
                if x % width < row.len() {
                    row.remove(x % width);
                }
            }
            rows.retain(|row| !row.is_empty());
        }
    }
    let mut table = Vec::new();
    for (y, row) in rows.into_iter().enumerate() {
        for (x, mut cell) in row.into_iter().enumerate() {
            cell[0].starts = Some(match (y, x) {
                (0, 0) => CellStart::Table,
                (_, 0) => CellStart::Row,
                _ => CellStart::Cell,
            });
            table.extend(cell);
        }
    }
    blocks.splice(start..end, table);
    blocks
}

/// Every formatted body reads in the form it is written in, so opening one and typing in it
/// changes only what was typed.
fn assert_bodies_normalized(tree: &ProjectedTree) {
    for blocks in tree.nodes.values().filter_map(|n| n.body_blocks.as_ref()) {
        assert_eq!(&normalize_blocks(blocks).expect("valid blocks"), blocks);
    }
}

fn execute_schedule(k: usize, actions: &[SymbolicAction], jitter_seed: u64, sync_perm_seed: u64) {
    let ReplicaCluster {
        doc_id,
        actors,
        mut replicas,
        mut sync_states,
        genesis_heads,
    } = init_k_replicas(k, jitter_seed);
    let mut jitter = SeededJitter::new(jitter_seed.wrapping_add(17));
    let mut baselines = vec![genesis_heads.clone(); k];

    for (step_idx, action) in actions.iter().enumerate() {
        match action {
            SymbolicAction::Add {
                replica_slot,
                parent_slot,
                after_slot,
                title_seed,
                body_seed,
                crlf,
                force_tie,
            } => {
                let r = replica_slot % k;
                let tree = assert_deterministic_projection(&replicas[r], None);
                let parent = parent_slot.and_then(|s| nth_live_id(&tree, s));
                let after = nth_sibling_under(&tree, parent, *after_slot);
                let title = format!("Node-{step_idx}-{title_seed}");
                let body = if *crlf {
                    format!("Line1 {step_idx}\r\nLine2 {body_seed}")
                } else {
                    format!("Body-{step_idx}-{body_seed}")
                };
                let mut tie_jitter = SeededJitter::fixed_zero();
                let new_id = if *force_tie {
                    replicas[r].add_node_with_jitter(parent, title, body, after, &mut tie_jitter)
                } else {
                    replicas[r].add_node_with_jitter(parent, title, body, after, &mut jitter)
                }
                .expect("add_node_with_jitter must succeed");
                let after_tree = assert_deterministic_projection(&replicas[r], None);
                assert!(after_tree.nodes.contains_key(&new_id));
            }
            SymbolicAction::Delete {
                replica_slot,
                target_slot,
            } => {
                let r = replica_slot % k;
                let tree = assert_deterministic_projection(&replicas[r], None);
                if let Some(target_id) = nth_live_id(&tree, *target_slot) {
                    replicas[r]
                        .delete_node_subtree(target_id)
                        .expect("delete_node_subtree must succeed");
                    let after_tree = assert_deterministic_projection(&replicas[r], None);
                    assert!(!after_tree.nodes.contains_key(&target_id));
                    assert!(after_tree.tombstones.contains_key(&target_id));
                }
            }
            SymbolicAction::Rename {
                replica_slot,
                target_slot,
                title_seed,
                collide_pool,
            } => {
                let r = replica_slot % k;
                let tree = assert_deterministic_projection(&replicas[r], None);
                if let Some(target_id) = nth_live_id(&tree, *target_slot) {
                    let new_title = if *collide_pool {
                        const POOL: [&str; 3] = ["Shared Title", "Architecture", "Section Alpha"];
                        POOL[(*title_seed as usize) % POOL.len()].to_string()
                    } else {
                        format!("Renamed-{step_idx}-{title_seed}")
                    };
                    replicas[r]
                        .rename_node(target_id, new_title)
                        .expect("rename_node must succeed");
                    assert_deterministic_projection(&replicas[r], None);
                }
            }
            SymbolicAction::RenameDocument {
                replica_slot,
                title_seed,
                collide_pool,
            } => {
                let r = replica_slot % k;
                let new_title = if *collide_pool {
                    const POOL: [&str; 3] = ["Shared Doc", "Plan", "Multi-Replica Eval"];
                    POOL[(*title_seed as usize) % POOL.len()].to_string()
                } else {
                    format!("  Doc-{step_idx}-{title_seed} ")
                };
                let before = replicas[r].title().expect("title before");
                let wrote = replicas[r]
                    .set_title(&new_title)
                    .expect("set_title must succeed");
                assert_eq!(wrote, before != new_title.trim());
                assert_eq!(replicas[r].title().expect("title after"), new_title.trim());
                assert_deterministic_projection(&replicas[r], None);
            }
            SymbolicAction::Edit {
                replica_slot,
                target_slot,
                edit_mode,
                text_seed,
            } => {
                let r = replica_slot % k;
                let tree = assert_deterministic_projection(&replicas[r], None);
                if let Some(target_id) = nth_live_id(&tree, *target_slot) {
                    edit_body_text(&mut replicas[r], &tree, target_id, |existing| {
                        apply_edit_mode(existing, *edit_mode, step_idx, *text_seed)
                    });
                    assert_deterministic_projection(&replicas[r], None);
                }
            }
            SymbolicAction::Format {
                replica_slot,
                target_slot,
                format_mode,
                seed,
            } => {
                let r = replica_slot % k;
                let tree = assert_deterministic_projection(&replicas[r], None);
                if let Some(target_id) = nth_live_id(&tree, *target_slot) {
                    let blocks = apply_format_mode(
                        current_blocks(&tree, target_id),
                        *format_mode,
                        step_idx,
                        *seed,
                    );
                    replicas[r]
                        .edit_node_body_blocks(target_id, &blocks)
                        .expect("edit_node_body_blocks must succeed");
                    let after = assert_deterministic_projection(&replicas[r], None);
                    if let Some(written) = &after.nodes[&target_id].body_blocks {
                        let expected =
                            weft_core::rich_text::normalize_blocks(&blocks).expect("valid blocks");
                        assert_eq!(written, &expected, "a local write reads back exactly");
                    }
                }
            }
            SymbolicAction::Move {
                replica_slot,
                node_slot,
                target_parent_slot,
                after_slot,
                test_cycle_guard,
                force_tie,
            } => {
                let r = replica_slot % k;
                let tree = assert_deterministic_projection(&replicas[r], None);
                if let Some(node_id) = nth_live_id(&tree, *node_slot) {
                    if *test_cycle_guard {
                        let invalid_target =
                            find_first_descendant(&tree, node_id).unwrap_or(node_id);
                        let heads_before = replicas[r].last_committed_heads().to_vec();
                        let err = replicas[r]
                            .move_node_with_jitter(node_id, Some(invalid_target), None, &mut jitter)
                            .expect_err("self/descendant move must fail with InvalidMoveCycle");
                        assert_eq!(
                            err,
                            WeftError::InvalidMoveCycle {
                                node_id,
                                target_parent: invalid_target,
                            }
                        );
                        assert_eq!(replicas[r].last_committed_heads(), heads_before.as_slice());
                        assert_eq!(assert_deterministic_projection(&replicas[r], None), tree);
                    }

                    let candidate_parent = target_parent_slot.and_then(|s| nth_live_id(&tree, s));
                    if let Some(pid) = candidate_parent {
                        if is_self_or_descendant(&tree, node_id, pid) {
                            let err = replicas[r]
                                .move_node_with_jitter(node_id, Some(pid), None, &mut jitter)
                                .expect_err("self/descendant move must return InvalidMoveCycle");
                            assert!(matches!(err, WeftError::InvalidMoveCycle { .. }));
                            assert_deterministic_projection(&replicas[r], None);
                            continue;
                        }
                    }

                    let after = nth_sibling_under(&tree, candidate_parent, *after_slot)
                        .filter(|&sib| sib != node_id);
                    let mut tie_jitter = SeededJitter::fixed_zero();
                    if *force_tie {
                        replicas[r].move_node_with_jitter(
                            node_id,
                            candidate_parent,
                            after,
                            &mut tie_jitter,
                        )
                    } else {
                        replicas[r].move_node_with_jitter(
                            node_id,
                            candidate_parent,
                            after,
                            &mut jitter,
                        )
                    }
                    .expect("valid move_node_with_jitter must succeed");
                    assert_deterministic_projection(&replicas[r], None);
                }
            }
            SymbolicAction::Reorder {
                replica_slot,
                node_slot,
                slot_position,
                force_tie,
            } => {
                let r = replica_slot % k;
                let tree = assert_deterministic_projection(&replicas[r], None);
                if let Some(node_id) = nth_live_id(&tree, *node_slot) {
                    let parent_id = tree.nodes[&node_id].parent_id;
                    let siblings: &[NodeId] = match parent_id {
                        None => &tree.roots,
                        Some(pid) => &tree.nodes[&pid].children,
                    };
                    let siblings_without: Vec<NodeId> = siblings
                        .iter()
                        .copied()
                        .filter(|&id| id != node_id)
                        .collect();
                    if !siblings_without.is_empty() {
                        let pos = slot_position % (siblings_without.len() + 1);
                        let prev_sib = if pos == 0 {
                            None
                        } else {
                            Some(siblings_without[pos - 1])
                        };
                        let next_sib = if pos == siblings_without.len() {
                            None
                        } else {
                            Some(siblings_without[pos])
                        };
                        let mut tie_jitter = SeededJitter::fixed_zero();
                        if *force_tie {
                            replicas[r].reorder_node_with_jitter(
                                node_id,
                                prev_sib,
                                next_sib,
                                &mut tie_jitter,
                            )
                        } else {
                            replicas[r].reorder_node_with_jitter(
                                node_id,
                                prev_sib,
                                next_sib,
                                &mut jitter,
                            )
                        }
                        .expect("reorder_node_with_jitter must succeed");
                        let after_tree = assert_deterministic_projection(&replicas[r], None);
                        if let Some(p) = prev_sib {
                            assert!(
                                after_tree.nodes[&p].order_key
                                    < after_tree.nodes[&node_id].order_key
                            );
                        }
                        if let Some(n) = next_sib {
                            assert!(
                                after_tree.nodes[&node_id].order_key
                                    < after_tree.nodes[&n].order_key
                            );
                        }
                    }
                }
            }
            SymbolicAction::Checkpoint {
                replica_slot,
                note_seed,
                test_blank_guard,
            } => {
                let r = replica_slot % k;
                let start = baselines[r].clone();
                let end = replicas[r].flush_commit().expect("flush before checkpoint");
                if *test_blank_guard {
                    let heads_before = replicas[r].last_committed_heads().to_vec();
                    let err = replicas[r]
                        .add_rationale_checkpoint(&start, &end, "  \t\n ".into(), 1_765_000_000_000)
                        .expect_err("whitespace-only rationale must fail");
                    assert_eq!(err, WeftError::EmptyRationaleNote);
                    assert_eq!(replicas[r].last_committed_heads(), heads_before.as_slice());
                }
                let cp_id = replicas[r]
                    .add_rationale_checkpoint(
                        &start,
                        &end,
                        format!("  Rationale step {step_idx} ({note_seed})  "),
                        1_765_000_000_000 + (step_idx as i64) * 1_000,
                    )
                    .expect("add_rationale_checkpoint must succeed");
                let cps = replicas[r].get_checkpoints(None).expect("get_checkpoints");
                assert!(cps.iter().any(|cp| cp.id == cp_id));
                baselines[r] = end;
                assert_deterministic_projection(&replicas[r], None);
            }
            SymbolicAction::Sync {
                peer_a_slot,
                peer_b_slot,
                include_duplicate_replay,
            } => {
                let (a, b) = distinct_pair(k, *peer_a_slot, *peer_b_slot);
                let stale_msg = {
                    let (doc_a, _) = split_two_mut(&mut replicas, a, b);
                    let mut probe_state = sync_states[a][b].clone();
                    doc_a.generate_sync_message(&mut probe_state)
                };

                {
                    let (doc_a, doc_b) = split_two_mut(&mut replicas, a, b);
                    let (row_a, row_b) = split_two_mut(&mut sync_states, a, b);
                    sync_pair_with_states(doc_a, doc_b, &mut row_a[b], &mut row_b[a])
                        .expect("pairwise sync must succeed");
                }

                if *include_duplicate_replay {
                    if let Some(msg) = stale_msg {
                        let (doc_a, doc_b) = split_two_mut(&mut replicas, a, b);
                        let (row_a, row_b) = split_two_mut(&mut sync_states, a, b);
                        doc_b
                            .receive_sync_message(&mut row_b[a], &msg)
                            .expect("duplicate stale frame replay must remain idempotent");
                        sync_pair_with_states(doc_a, doc_b, &mut row_a[b], &mut row_b[a])
                            .expect("post-duplicate resync must succeed");
                    }
                }

                let ta = assert_deterministic_projection(&replicas[a], None);
                let tb = assert_deterministic_projection(&replicas[b], None);
                assert_eq!(ta, tb, "synced pair ({a}, {b}) must have identical tree");
            }
            SymbolicAction::InterruptedSync {
                peer_a_slot,
                peer_b_slot,
                deliver_frames,
                post_edit_seed,
            } => {
                let (a, b) = distinct_pair(k, *peer_a_slot, *peer_b_slot);
                let (_delivered, _converged) = {
                    let (doc_a, doc_b) = split_two_mut(&mut replicas, a, b);
                    let (row_a, row_b) = split_two_mut(&mut sync_states, a, b);
                    sync_pair_interrupted(
                        doc_a,
                        doc_b,
                        &mut row_a[b],
                        &mut row_b[a],
                        *deliver_frames,
                    )
                    .expect("interrupted sync step must succeed")
                };

                // Persist and reload both doc.automerge and encoded sync::State across drop boundary.
                let bytes_a = replicas[a].save();
                let bytes_b = replicas[b].save();
                let enc_ab = sync_states[a][b].encode();
                let enc_ba = sync_states[b][a].encode();

                replicas[a] = WeftDocument::open_document(doc_id, &bytes_a, actors[a].clone())
                    .expect("reload replica a after interrupt");
                replicas[b] = WeftDocument::open_document(doc_id, &bytes_b, actors[b].clone())
                    .expect("reload replica b after interrupt");
                sync_states[a][b] =
                    SyncState::decode(&enc_ab).expect("decode sync state a->b after interrupt");
                sync_states[b][a] =
                    SyncState::decode(&enc_ba).expect("decode sync state b->a after interrupt");

                let tree_a = assert_deterministic_projection(&replicas[a], None);
                let _tree_b = assert_deterministic_projection(&replicas[b], None);

                // Exercise local authoring immediately after interrupted sync before resumption.
                if post_edit_seed & 1 == 1 {
                    if let Some(target_id) = nth_live_id(&tree_a, *post_edit_seed as usize) {
                        edit_body_text(&mut replicas[a], &tree_a, target_id, |_| {
                            format!("PostDrop-{step_idx}")
                        });
                    } else {
                        replicas[a]
                            .add_node_with_jitter(
                                None,
                                format!("PostDropAdd-{step_idx}"),
                                "resumed".into(),
                                None,
                                &mut jitter,
                            )
                            .expect("post-interrupt add on a");
                    }
                    assert_deterministic_projection(&replicas[a], None);
                }
            }
        }
    }

    // Flush open transactions on all replicas before cloning so Forward and Mirror schedules
    // operate over identical committed ChangeHashes.
    for r in &mut replicas {
        assert_deterministic_projection(r, None);
        r.flush_commit().expect("flush pre-convergence");
    }

    let mut forward = replicas.clone();
    let mut mirror = replicas;
    let mut forward_states = sync_states;

    let forward_edges = permuted_pair_edges(k, sync_perm_seed);
    let mirror_edges: Vec<(usize, usize)> = forward_edges.iter().copied().rev().collect();

    full_mesh_sync_with_states(&mut forward, &mut forward_states, &forward_edges)
        .expect("Forward full-mesh sync must converge");
    full_mesh_sync_fresh(&mut mirror, &mirror_edges).expect("Mirror full-mesh sync must converge");

    let converged_tree = assert_forward_mirror_converged(&mut forward, &mut mirror);
    assert_valid_projected_tree(&converged_tree);
    assert_bodies_normalized(&converged_tree);

    // Concurrent document renames converge to one title on every replica (`FR-033`, `NFR-001`).
    let converged_title = forward[0].title().expect("converged title");
    for replica in forward.iter().chain(mirror.iter()) {
        assert_eq!(
            replica.title().expect("replica title"),
            converged_title,
            "document title must converge on Forward and Mirror replicas"
        );
    }

    // Verify causal DAG history and semantic diff also converge identically between Forward and Mirror.
    let final_heads = forward[0].heads();
    let forward_changes = forward[0]
        .changes_between(&genesis_heads, &final_heads)
        .expect("forward changes_between");
    let mirror_changes = mirror[0]
        .changes_between(&genesis_heads, &final_heads)
        .expect("mirror changes_between");
    let forward_hashes: Vec<ChangeHash> = forward_changes.iter().map(|c| c.hash()).collect();
    let mirror_hashes: Vec<ChangeHash> = mirror_changes.iter().map(|c| c.hash()).collect();
    assert_eq!(
        forward_hashes, mirror_hashes,
        "changes_between must yield identical deterministic order on Forward and Mirror replicas"
    );

    let forward_digest = forward[0]
        .compute_digest(&genesis_heads, &final_heads, &[])
        .expect("forward compute_digest");
    let mirror_digest = mirror[0]
        .compute_digest(&genesis_heads, &final_heads, &[])
        .expect("mirror compute_digest");
    assert_eq!(
        forward_digest, mirror_digest,
        "compute_digest must be identical across Forward and Mirror converged replicas"
    );
}

proptest! {
    #![proptest_config(proptest_config())]

    #[test]
    fn multi_replica_10_action_convergence_and_continuous_invariants(
        k in 2usize..=5,
        actions in prop::collection::vec(arb_symbolic_action(), 1..40),
        jitter_seed in any::<u64>(),
        sync_perm_seed in any::<u64>(),
    ) {
        execute_schedule(k, &actions, jitter_seed, sync_perm_seed);
    }

    /// Everyone changes the same table at the same time: rows, columns, formats and text.
    #[test]
    fn concurrent_table_edits_converge_on_a_table_that_can_be_written_back(
        k in 2usize..=4,
        rounds in prop::collection::vec(
            prop::collection::vec((0u8..10, any::<u8>()), 4),
            1..4,
        ),
        jitter_seed in any::<u64>(),
    ) {
        let mut cluster = init_k_replicas(k, jitter_seed);
        let edges = permuted_pair_edges(k, jitter_seed);
        let node = cluster.replicas[0].project_tree(None).expect("tree").roots[0];
        let table = apply_format_mode(plain_blocks("before\nafter"), 7, 0, 0);
        cluster.replicas[0].edit_node_body_blocks(node, &table).expect("table");
        cluster.replicas[0].flush_commit().expect("flush");
        full_mesh_sync_with_states(&mut cluster.replicas, &mut cluster.sync_states, &edges)
            .expect("sync");
        for (step, round) in rounds.iter().enumerate() {
            for (replica, (mode, seed)) in cluster.replicas.iter_mut().zip(round) {
                let tree = replica.project_tree(None).expect("tree");
                let blocks = tree.nodes[&node].body_blocks.clone().expect("rich");
                let next = apply_format_mode(blocks, *mode, step, *seed);
                replica.edit_node_body_blocks(node, &next).expect("write");
                replica.flush_commit().expect("flush");
            }
            full_mesh_sync_with_states(&mut cluster.replicas, &mut cluster.sync_states, &edges)
                .expect("sync");
            let tree = assert_replicas_converged(&mut cluster.replicas);
            assert_bodies_normalized(&tree);
        }
    }

    #[test]
    fn concurrent_offline_cycles_rescues_and_ties_converge_order_invariantly(
        k in 2usize..=5,
        actions in prop::collection::vec(
            prop_oneof![
                3 => (0usize..5, prop::option::of(0usize..12), prop::option::of(0usize..12), any::<u8>(), any::<u8>(), prop::bool::weighted(0.5))
                    .prop_map(|(r, p, a, ts, bs, tie)| SymbolicAction::Add {
                        replica_slot: r,
                        parent_slot: p,
                        after_slot: a,
                        title_seed: ts,
                        body_seed: bs,
                        crlf: false,
                        force_tie: tie,
                    }),
                2 => (0usize..5, 0usize..12).prop_map(|(r, t)| SymbolicAction::Delete {
                    replica_slot: r,
                    target_slot: t,
                }),
                5 => (0usize..5, 0usize..12, prop::option::of(0usize..12), prop::option::of(0usize..12), prop::bool::weighted(0.5))
                    .prop_map(|(r, n, p, a, tie)| SymbolicAction::Move {
                        replica_slot: r,
                        node_slot: n,
                        target_parent_slot: p,
                        after_slot: a,
                        test_cycle_guard: false,
                        force_tie: tie,
                    }),
                3 => (0usize..5, 0usize..12, 0usize..12, prop::bool::weighted(0.5))
                    .prop_map(|(r, n, pos, tie)| SymbolicAction::Reorder {
                        replica_slot: r,
                        node_slot: n,
                        slot_position: pos,
                        force_tie: tie,
                    }),
            ],
            2..28
        ),
        jitter_seed in any::<u64>(),
        sync_perm_seed in any::<u64>(),
    ) {
        execute_schedule(k, &actions, jitter_seed, sync_perm_seed);
    }

    #[test]
    fn solo_local_edit_exclusion_and_multi_author_oracle_prop(
        solo_count in 1usize..=4,
        remote_count in 1usize..=4,
        both_count in 1usize..=3,
        use_rotated_local_actor in any::<bool>(),
    ) {
        let doc_id = DocumentId::new();
        let local_1 = actor(0x11);
        let local_2 = actor(0x12);
        let remote = actor(0x21);

        let mut local_doc = WeftDocument::create_document(doc_id, local_1.clone(), "Solo Exclusion")
            .expect("create");
        local_doc.upsert_actor("Local Primary", 100).expect("up 1");

        let mut solo_nodes = Vec::with_capacity(solo_count);
        for i in 0..solo_count {
            let n = local_doc
                .add_node(None, format!("Solo-{i}"), format!("solo-init-{i}"), None)
                .expect("add solo");
            solo_nodes.push(n);
        }
        let mut remote_nodes = Vec::with_capacity(remote_count);
        for i in 0..remote_count {
            let n = local_doc
                .add_node(None, format!("Remote-{i}"), format!("rem-init-{i}"), None)
                .expect("add remote");
            remote_nodes.push(n);
        }
        let mut both_nodes = Vec::with_capacity(both_count);
        for i in 0..both_count {
            let n = local_doc
                .add_node(None, format!("Both-{i}"), format!("both-init-{i}"), None)
                .expect("add both");
            both_nodes.push(n);
        }
        let h_seen = local_doc.flush_commit().expect("flush h_seen");

        let mut remote_doc = WeftDocument::empty_for_sync(doc_id, remote.clone());
        sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("sync init");
        remote_doc.upsert_actor("Remote Collaborator", 200).expect("up r");

        // Local solo edits (optionally split across two local ActorIds).
        let mut local_rotated = if use_rotated_local_actor {
            Some(
                WeftDocument::open_document(doc_id, &local_doc.save(), local_2.clone())
                    .expect("rotated"),
            )
        } else {
            None
        };
        for (i, &nid) in solo_nodes.iter().enumerate() {
            if use_rotated_local_actor && i % 2 == 1 {
                let rot = local_rotated.as_mut().expect("rot");
                rot.edit_node_body(nid, &format!("solo-edited-{i}"))
                    .expect("rot edit");
            } else {
                local_doc
                    .edit_node_body(nid, &format!("solo-edited-{i}"))
                    .expect("local edit");
            }
        }
        for (i, &nid) in both_nodes.iter().enumerate() {
            local_doc
                .rename_node(nid, format!("Local-Both-{i}"))
                .expect("local both rename");
        }
        local_doc.flush_commit().expect("flush local");
        if let Some(rot) = local_rotated.as_mut() {
            rot.flush_commit().expect("flush rotated");
            sync_pair_fresh(&mut local_doc, rot).expect("sync local rotated");
        }

        for (i, &nid) in remote_nodes.iter().enumerate() {
            remote_doc
                .edit_node_body(nid, &format!("remote-edited-{i}"))
                .expect("remote edit");
        }
        for (i, &nid) in both_nodes.iter().enumerate() {
            remote_doc
                .edit_node_body(nid, &format!("remote-both-edited-{i}"))
                .expect("remote both edit");
        }
        remote_doc.flush_commit().expect("flush remote");

        sync_pair_fresh(&mut local_doc, &mut remote_doc).expect("converge");
        let h_target = local_doc.heads();

        let local_actors = if use_rotated_local_actor {
            vec![local_1, local_2]
        } else {
            vec![local_1]
        };
        let digest = local_doc
            .compute_digest(&h_seen, &h_target, &local_actors)
            .expect("compute digest");

        prop_assert_eq!(digest.solo_local_nodes_excluded, solo_count);
        for &nid in &solo_nodes {
            prop_assert!(digest.entries.iter().all(|e| e.node_id != nid));
        }
        for &nid in &remote_nodes {
            let entry = digest
                .entries
                .iter()
                .find(|e| e.node_id == nid)
                .expect("remote node must appear");
            prop_assert_eq!(entry.contributors.len(), 1);
            prop_assert_eq!(entry.rationales.as_slice(), &[RationaleStatus::NotProvided]);
        }
        for &nid in &both_nodes {
            let entry = digest
                .entries
                .iter()
                .find(|e| e.node_id == nid)
                .expect("concurrent local+remote node must appear");
            prop_assert!(entry.is_compound_or_conflict);
            prop_assert_eq!(entry.contributors.len(), 2);
        }
    }

    #[test]
    fn unknown_actor_ignores_opaque_author_bytes_prop(
        actor_byte in 0x40u8..=0xEFu8,
        opaque_author in prop::collection::vec(any::<u8>(), 1..32),
        new_title_seed in any::<u32>(),
    ) {
        let doc_id = DocumentId::new();
        let local = actor(0x01);
        let unknown = actor(actor_byte);

        let mut doc =
            WeftDocument::create_document(doc_id, local.clone(), "Unknown Oracle").expect("create");
        doc.upsert_actor("Reviewer", 100).expect("up");
        let n1 = doc
            .add_node(None, "Original".into(), "body".into(), None)
            .expect("add");
        let h_seen = doc.flush_commit().expect("flush");

        let mut raw = AutoCommit::load(&doc.save())
            .expect("load raw")
            .with_author(Some(Author::from(opaque_author)))
            .with_actor(unknown.clone());
        let nodes_obj = match raw.get(ROOT, "nodes").expect("nodes") {
            Some((automerge::Value::Object(ObjType::Map), id)) => id,
            other => panic!("unexpected nodes {other:?}"),
        };
        let node_obj = match raw.get(&nodes_obj, n1.to_string()).expect("node") {
            Some((automerge::Value::Object(ObjType::Map), id)) => id,
            other => panic!("unexpected node {other:?}"),
        };
        raw.put(&node_obj, "title", format!("Ext-{new_title_seed}"))
            .expect("put title");
        raw.commit_with(CommitOptions::default().with_time(1_765_000_010))
            .expect("commit");

        // Sync raw Automerge commit back into `doc`.
        let mut doc_state = SyncState::new();
        let mut raw_state = SyncState::new();
        for _ in 0..32 {
            let m_d = doc.generate_sync_message(&mut doc_state);
            let sent_d = m_d.is_some();
            if let Some(bytes) = m_d {
                let msg = automerge::sync::Message::decode(&bytes).expect("decode");
                raw.sync()
                    .receive_sync_message(&mut raw_state, msg)
                    .expect("raw recv");
            }
            let m_r = raw.sync().generate_sync_message(&mut raw_state);
            let sent_r = m_r.is_some();
            if let Some(msg) = m_r {
                doc.receive_sync_message(&mut doc_state, &msg.encode())
                    .expect("doc recv");
            }
            if !sent_d && !sent_r {
                break;
            }
        }

        let h_target = doc.heads();
        let digest = doc
            .compute_digest(&h_seen, &h_target, &[local])
            .expect("digest");
        prop_assert_eq!(digest.entries.len(), 1);
        let entry = &digest.entries[0];
        prop_assert_eq!(entry.contributors.len(), 1);
        let c = &entry.contributors[0];
        prop_assert!(c.is_unknown_actor);
        let expected_prefix = format!("{actor_byte:02x}{actor_byte:02x}{actor_byte:02x}");
        prop_assert_eq!(&c.short_id, &expected_prefix);
        prop_assert_eq!(
            &c.display_label,
            &format!("Unknown actor ({expected_prefix})")
        );
        prop_assert_eq!(entry.rationales.as_slice(), &[RationaleStatus::NotProvided]);
    }

    #[test]
    fn snapshot_locked_mark_reviewed_oracle_prop(
        batch_1_len in 1usize..=4,
        batch_2_len in 1usize..=4,
    ) {
        let mut alice = WeftService::new(InMemoryStore::new()).expect("alice");
        alice.set_local_profile("Alice".into()).expect("alice prof");
        let doc_id = alice.create_document("Snapshot Lock").expect("create");
        alice.set_doc_shared(doc_id, true).expect("share");

        let mut bob = WeftService::new(InMemoryStore::new()).expect("bob");
        bob.set_local_profile("Bob".into()).expect("bob prof");

        // Bob performs initial pull via service sync sessions -> ReviewState::Synced.
        let alice_arc = Arc::new(Mutex::new(alice));
        let bob_arc = Arc::new(Mutex::new(bob));
        sync_service_pair(&bob_arc, &alice_arc, doc_id, "alice", "bob");
        {
            let mut b = bob_arc.lock().unwrap();
            prop_assert_eq!(b.list_documents().unwrap()[0].review_state.clone(), ReviewState::Synced);
        }

        // Batch 1 on Alice -> H1; Bob syncs and freezes digest at H1.
        let mut batch_1_nodes = Vec::new();
        {
            let mut a = alice_arc.lock().unwrap();
            for i in 0..batch_1_len {
                let n = a
                    .add_node(doc_id, None, format!("B1-{i}"), format!("b1-{i}"), None)
                    .expect("add b1");
                batch_1_nodes.push(n);
            }
            a.flush_document(doc_id).expect("flush b1");
        }
        sync_service_pair(&bob_arc, &alice_arc, doc_id, "alice", "bob");

        let digest_h1 = bob_arc
            .lock()
            .unwrap()
            .compute_digest(doc_id, None)
            .expect("digest h1");
        prop_assert_eq!(digest_h1.entries.len(), batch_1_len);
        let h1_hashes = parse_heads(&digest_h1.target_heads);

        // Mid-review Batch 2 arrives at Bob before Bob invokes mark_reviewed(doc_id, H1).
        let mut batch_2_nodes = Vec::new();
        {
            let mut a = alice_arc.lock().unwrap();
            for i in 0..batch_2_len {
                let n = a
                    .add_node(doc_id, None, format!("B2-{i}"), format!("b2-{i}"), None)
                    .expect("add b2");
                batch_2_nodes.push(n);
            }
            a.flush_document(doc_id).expect("flush b2");
        }
        sync_service_pair(&bob_arc, &alice_arc, doc_id, "alice", "bob");

        {
            let mut b = bob_arc.lock().unwrap();
            b.mark_reviewed(doc_id, &h1_hashes)
                .expect("mark H1 reviewed");
            let summary = b.list_documents().unwrap().into_iter().next().unwrap();
            prop_assert_eq!(summary.last_seen_heads, Some(digest_h1.target_heads.clone()));
            prop_assert_eq!(
                summary.review_state,
                ReviewState::Unreviewed {
                    unreviewed_change_count: batch_2_len
                }
            );

            let digest_h2 = b.compute_digest(doc_id, None).expect("digest h1..h2");
            prop_assert_eq!(digest_h2.from_heads, digest_h1.target_heads);
            prop_assert_eq!(digest_h2.entries.len(), batch_2_len);
            for &n in &batch_1_nodes {
                prop_assert!(digest_h2.entries.iter().all(|e| e.node_id != n));
            }
            for &n in &batch_2_nodes {
                prop_assert!(digest_h2.entries.iter().any(|e| e.node_id == n));
            }
        }
    }
}

fn sync_service_pair(
    outbound_svc: &Arc<Mutex<WeftService<InMemoryStore>>>,
    inbound_svc: &Arc<Mutex<WeftService<InMemoryStore>>>,
    doc_id: DocumentId,
    outbound_peer_key: &str,
    inbound_peer_key: &str,
) {
    let mut out_sess = WeftService::open_outbound_sync_session(
        Arc::clone(outbound_svc),
        outbound_peer_key.into(),
        doc_id,
    )
    .expect("open outbound");
    let mut in_sess = WeftService::open_inbound_sync_session(
        Arc::clone(inbound_svc),
        inbound_peer_key.into(),
        doc_id,
    )
    .expect("open inbound");

    let mut peer_quiescent = false;
    for _ in 0..128 {
        if let Some(bytes) = out_sess.generate_next_message().expect("out gen") {
            peer_quiescent = false;
            in_sess.receive_message(&bytes).expect("in recv");
        } else if peer_quiescent && out_sess.is_converged() {
            in_sess.finalize(true).expect("in fin");
            out_sess.finalize(true).expect("out fin");
            return;
        } else {
            peer_quiescent = true;
        }

        if let Some(bytes) = in_sess.generate_next_message().expect("in gen") {
            peer_quiescent = false;
            out_sess.receive_message(&bytes).expect("out recv");
        } else if peer_quiescent && in_sess.is_converged() {
            in_sess.finalize(true).expect("in fin");
            out_sess.finalize(true).expect("out fin");
            return;
        } else {
            peer_quiescent = true;
        }
    }
    panic!("sync_service_pair exceeded 128 rounds");
}

#[test]
fn concurrent_dag_ha_parallel_hc_diff_isolation_and_lww_override_oracle() {
    let doc_id = DocumentId::new();
    let actor_a = actor(0xFF);
    let actor_b = actor(0x55);
    let actor_c = actor(0x10);

    let mut peer_a =
        WeftDocument::create_document(doc_id, actor_a.clone(), "DAG Oracle").expect("create");
    peer_a.upsert_actor("Peer A", 5_000).expect("up A");
    let n_shared = peer_a
        .add_node(None, "Shared Initial".into(), "init".into(), None)
        .expect("add shared");
    let n_a_only = peer_a
        .add_node(None, "Pre-Join A".into(), "only A".into(), Some(n_shared))
        .expect("add pre-join A");
    peer_a.flush_commit().expect("flush H0");

    // Peer C forks off H0 offline and registers its actor before diverging from Peer A.
    let mut peer_c = WeftDocument::empty_for_sync(doc_id, actor_c.clone());
    sync_pair_fresh(&mut peer_a, &mut peer_c).expect("sync H0 -> C");
    peer_c.upsert_actor("Peer C", 1_000).expect("up C");
    peer_c.flush_commit().expect("flush C actor");
    sync_pair_fresh(&mut peer_a, &mut peer_c).expect("sync C actor -> A");

    // Peer A bumps Lamport op counter above Peer C and commits "Spec v2" -> H_A; Peer B joins at H_A.
    let h0 = peer_a.heads();
    peer_a.rename_node(n_shared, "Temp 1".into()).expect("t1");
    peer_a.rename_node(n_shared, "Temp 2".into()).expect("t2");
    peer_a
        .rename_node(n_shared, "Spec v2".into())
        .expect("Spec v2");
    peer_a
        .edit_node_body(n_a_only, "pre-join A update")
        .expect("edit A only");
    let h_a_edits = peer_a.flush_commit().expect("H_A edits");
    peer_a
        .add_rationale_checkpoint(
            &h0,
            &h_a_edits,
            "Peer A pre-join batch".into(),
            1_765_000_000_000,
        )
        .expect("add Peer A checkpoint");
    let h_a = peer_a.heads();

    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor_b.clone());
    sync_pair_fresh(&mut peer_a, &mut peer_b).expect("sync H_A -> B");
    assert_eq!(peer_b.last_committed_heads(), h_a.as_slice());

    // Peer C offline creates concurrent commits on H_C || H_A with strictly lower wall-clock
    // timestamp (CommitOptions::with_time(100)) and LWW-overridden title write ("Draft Alt").
    let mut raw_c = AutoCommit::load(&peer_c.save())
        .expect("load peer_c raw")
        .with_actor(actor_c.clone());
    let nodes_obj = match raw_c.get(ROOT, "nodes").expect("nodes") {
        Some((automerge::Value::Object(ObjType::Map), id)) => id,
        other => panic!("expected nodes map, got {other:?}"),
    };
    let shared_obj = match raw_c.get(&nodes_obj, n_shared.to_string()).expect("shared") {
        Some((automerge::Value::Object(ObjType::Map), id)) => id,
        other => panic!("expected shared map, got {other:?}"),
    };
    raw_c
        .put(&shared_obj, "title", "Draft Alt")
        .expect("C concurrent rename");
    raw_c
        .commit_with(CommitOptions::default().with_time(100))
        .expect("commit C with skewed earlier timestamp");
    peer_c =
        WeftDocument::open_document(doc_id, &raw_c.save(), actor_c.clone()).expect("reload peer_c");
    let n_c_new = peer_c
        .add_node(
            None,
            "Peer C Section".into(),
            "from C".into(),
            Some(n_shared),
        )
        .expect("C add");
    peer_c.flush_commit().expect("H_C");

    sync_pair_fresh(&mut peer_b, &mut peer_c).expect("sync C -> B");
    let h_ac = peer_b.heads();

    // Verify skewed timestamp (C.timestamp < A.timestamp) and Peer A's LWW win (`Spec v2`).
    let delta_changes = peer_b.changes_between(&h_a, &h_ac).expect("delta");
    let c_min_ts = delta_changes
        .iter()
        .map(|c| c.timestamp())
        .min()
        .expect("c change");
    let a_ts = peer_a
        .changes_between(&h0, &h_a)
        .expect("a changes")
        .iter()
        .map(|c| c.timestamp())
        .max()
        .expect("a max ts");
    assert!(
        c_min_ts < a_ts,
        "expected C.timestamp ({c_min_ts}) < A.timestamp ({a_ts})"
    );

    assert_eq!(
        peer_b.project_tree(Some(&h_a)).unwrap().nodes[&n_shared].title,
        "Spec v2"
    );
    assert_eq!(
        peer_b.project_tree(Some(&h_ac)).unwrap().nodes[&n_shared].title,
        "Spec v2"
    );

    let digest = peer_b
        .compute_digest(&h_a, &h_ac, &[actor_b])
        .expect("digest H_A..H_AC");

    // Zero pre-join Peer A commits surface; Peer C's changes surface with conflict flag
    // and without leaking Peer A's pre-join checkpoint rationale.
    assert!(digest.entries.iter().all(|e| e.node_id != n_a_only));
    let shared_entry = digest
        .entries
        .iter()
        .find(|e| e.node_id == n_shared)
        .expect("n_shared must surface despite losing LWW");
    assert_eq!(
        shared_entry.facets,
        vec![SemanticFacet::Rename {
            old_title: "Spec v2".into(),
            new_title: "Draft Alt".into(),
        }]
    );
    assert!(shared_entry.is_compound_or_conflict);
    assert_eq!(shared_entry.contributors.len(), 1);
    assert_eq!(
        shared_entry.contributors[0].actor_id_hex,
        actor_c.to_hex_string()
    );
    assert_eq!(shared_entry.rationales, vec![RationaleStatus::NotProvided]);

    let c_new_entry = digest
        .entries
        .iter()
        .find(|e| e.node_id == n_c_new)
        .expect("n_c_new must surface");
    assert_eq!(c_new_entry.facets, vec![SemanticFacet::Add]);
}

#[test]
fn unknown_actor_duplicate_disambiguation_and_missing_rationale_oracle() {
    let doc_id = DocumentId::new();
    let reviewer = actor(0x01);
    let sam_1 = actor_with_prefix(0x11, 0x22, 0x33, 0x44);
    let sam_2 = actor_with_prefix(0x11, 0x22, 0x33, 0x55);
    let unknown = actor(0x7E);

    let mut doc = WeftDocument::create_document(doc_id, reviewer.clone(), "Attribution Oracle")
        .expect("create");
    doc.upsert_actor("Reviewer", 100).expect("up rev");
    let n_sam = doc
        .add_node(None, "Sam Target".into(), "init".into(), None)
        .expect("add n_sam");
    let n_unk = doc
        .add_node(None, "Unknown Target".into(), "init".into(), Some(n_sam))
        .expect("add n_unk");
    let h_seen = doc.flush_commit().expect("h_seen");

    let mut r1 = WeftDocument::open_document(doc_id, &doc.save(), sam_1.clone()).expect("open s1");
    r1.upsert_actor("Sam", 200).expect("up s1");
    r1.edit_node_body(n_sam, "edited by sam 1").expect("e1");
    r1.flush_commit().expect("f1");

    let mut r2 = WeftDocument::open_document(doc_id, &doc.save(), sam_2.clone()).expect("open s2");
    r2.upsert_actor("  sam ", 300).expect("up s2");
    r2.rename_node(n_sam, "Sam Target Revised".into())
        .expect("r2");
    r2.flush_commit().expect("f2");

    let mut r_unk =
        WeftDocument::open_document(doc_id, &doc.save(), unknown.clone()).expect("open unknown");
    r_unk
        .edit_node_body(n_unk, "edited without actors entry")
        .expect("unk edit");
    r_unk.flush_commit().expect("f unk");

    sync_pair_fresh(&mut doc, &mut r1).expect("sync 1");
    sync_pair_fresh(&mut doc, &mut r2).expect("sync 2");
    sync_pair_fresh(&mut doc, &mut r_unk).expect("sync unk");
    let h_target = doc.heads();

    let digest = doc
        .compute_digest(&h_seen, &h_target, &[reviewer])
        .expect("compute digest");

    let sam_entry = digest
        .entries
        .iter()
        .find(|e| e.node_id == n_sam)
        .expect("n_sam");
    assert_eq!(sam_entry.contributors.len(), 2);
    assert!(sam_entry.is_compound_or_conflict);
    assert_eq!(sam_entry.rationales, vec![RationaleStatus::NotProvided]);
    let s1_info = sam_entry
        .contributors
        .iter()
        .find(|c| c.actor_id_hex == sam_1.to_hex_string())
        .expect("s1 info");
    let s2_info = sam_entry
        .contributors
        .iter()
        .find(|c| c.actor_id_hex == sam_2.to_hex_string())
        .expect("s2 info");
    assert_ne!(s1_info.short_id, s2_info.short_id);
    assert_eq!(s1_info.display_label, format!("Sam ({})", s1_info.short_id));
    assert_eq!(s2_info.display_label, format!("sam ({})", s2_info.short_id));

    let unk_entry = digest
        .entries
        .iter()
        .find(|e| e.node_id == n_unk)
        .expect("n_unk");
    assert_eq!(unk_entry.contributors.len(), 1);
    assert!(unk_entry.contributors[0].is_unknown_actor);
    assert_eq!(
        unk_entry.contributors[0].display_label,
        format!("Unknown actor ({})", unk_entry.contributors[0].short_id)
    );
    assert_eq!(unk_entry.rationales, vec![RationaleStatus::NotProvided]);
}

#[test]
fn interrupted_one_frame_sync_with_post_drop_edits_and_resume_converges() {
    // 1. WeftDocument partial 1-frame sync -> persist -> edit both replicas -> resume -> Forward == Mirror
    let doc_id = DocumentId::new();
    let actor_a = actor(0x11);
    let actor_b = actor(0x22);

    let mut a =
        WeftDocument::create_document(doc_id, actor_a.clone(), "Partial Sync").expect("create");
    let root_n = a
        .add_node(None, "Root".into(), "v0".into(), None)
        .expect("add root");
    a.flush_commit().expect("flush");
    let mut b = WeftDocument::empty_for_sync(doc_id, actor_b.clone());
    sync_pair_fresh(&mut a, &mut b).expect("init sync");

    // Diverge A and B with multiple sequential commits so sync spans >1 frame.
    let a1 = a
        .add_node(Some(root_n), "A1".into(), "body a1".into(), None)
        .expect("a1");
    a.flush_commit().expect("fa1");
    a.edit_node_body(a1, "body a1 v2").expect("a1 v2");
    a.flush_commit().expect("fa2");

    let b1 = b
        .add_node(Some(root_n), "B1".into(), "body b1".into(), None)
        .expect("b1");
    b.flush_commit().expect("fb1");

    let mut mirror_pair = vec![a.clone(), b.clone()];

    let mut sa = SyncState::new();
    let mut sb = SyncState::new();
    let (delivered, converged) =
        sync_pair_interrupted(&mut a, &mut b, &mut sa, &mut sb, 1).expect("1-frame drop");
    assert_eq!(delivered, 1);
    assert!(!converged, "1-frame interrupt must stop before convergence");

    // Persist and reopen both documents and encoded sync::States.
    let bytes_a = a.save();
    let bytes_b = b.save();
    let enc_sa = sa.encode();
    let enc_sb = sb.encode();

    let mut a_reloaded = WeftDocument::open_document(doc_id, &bytes_a, actor_a).expect("reload a");
    let mut b_reloaded = WeftDocument::open_document(doc_id, &bytes_b, actor_b).expect("reload b");
    let mut sa_reloaded = SyncState::decode(&enc_sa).expect("decode sa");
    let mut sb_reloaded = SyncState::decode(&enc_sb).expect("decode sb");

    assert_valid_projected_tree(&assert_deterministic_projection(&a_reloaded, None));
    assert_valid_projected_tree(&assert_deterministic_projection(&b_reloaded, None));

    // Perform additional local edits after drop before resuming.
    a_reloaded
        .rename_node(root_n, "Root After Drop".into())
        .expect("post-drop rename on A");
    a_reloaded.flush_commit().expect("flush post-drop A");
    b_reloaded
        .edit_node_body(b1, "body b1 after drop")
        .expect("post-drop edit on B");
    b_reloaded.flush_commit().expect("flush post-drop B");

    mirror_pair[0]
        .rename_node(root_n, "Root After Drop".into())
        .expect("mirror rename");
    mirror_pair[0].flush_commit().expect("flush mirror A");
    mirror_pair[1]
        .edit_node_body(b1, "body b1 after drop")
        .expect("mirror edit");
    mirror_pair[1].flush_commit().expect("flush mirror B");

    // Wait: mirror_pair[0] and mirror_pair[1] have different ChangeHashes for post-drop edits
    // because those edits were committed independently; so we verify resumed convergence on
    // `[a_reloaded, b_reloaded]` directly and save/reload roundtrip!
    sync_pair_with_states(
        &mut a_reloaded,
        &mut b_reloaded,
        &mut sa_reloaded,
        &mut sb_reloaded,
    )
    .expect("resume after 1-frame interrupt");

    let mut resumed_pair = vec![a_reloaded, b_reloaded];
    let converged_tree = assert_replicas_converged(&mut resumed_pair);
    assert!(converged_tree.nodes.contains_key(&a1));
    assert!(converged_tree.nodes.contains_key(&b1));
    assert_eq!(converged_tree.nodes[&root_n].title, "Root After Drop");
    assert_eq!(converged_tree.nodes[&b1].body, "body b1 after drop");
    assert_save_reload_roundtrip(&mut resumed_pair[0], actor(0xEE));

    // Mirror pair converged via fresh reverse sync also produces valid identical trees for its own DAG.
    full_mesh_sync_fresh(&mut mirror_pair, &[(0, 1)]).expect("mirror pair sync");
    let mirror_tree = assert_replicas_converged(&mut mirror_pair);
    assert_eq!(mirror_tree.nodes[&root_n].title, "Root After Drop");
    assert_eq!(mirror_tree.nodes[&b1].body, "body b1 after drop");
}

#[test]
fn fixed_seed_replay_determinism_check() {
    let actions = vec![
        SymbolicAction::Add {
            replica_slot: 0,
            parent_slot: Some(0),
            after_slot: None,
            title_seed: 11,
            body_seed: 22,
            crlf: true,
            force_tie: true,
        },
        SymbolicAction::Add {
            replica_slot: 1,
            parent_slot: Some(0),
            after_slot: None,
            title_seed: 33,
            body_seed: 44,
            crlf: false,
            force_tie: true,
        },
        SymbolicAction::Move {
            replica_slot: 0,
            node_slot: 0,
            target_parent_slot: Some(1),
            after_slot: None,
            test_cycle_guard: true,
            force_tie: false,
        },
        SymbolicAction::Move {
            replica_slot: 1,
            node_slot: 1,
            target_parent_slot: Some(0),
            after_slot: None,
            test_cycle_guard: false,
            force_tie: false,
        },
        SymbolicAction::InterruptedSync {
            peer_a_slot: 0,
            peer_b_slot: 1,
            deliver_frames: 1,
            post_edit_seed: 5,
        },
        SymbolicAction::Reorder {
            replica_slot: 2,
            node_slot: 0,
            slot_position: 1,
            force_tie: false,
        },
        SymbolicAction::Checkpoint {
            replica_slot: 0,
            note_seed: 7,
            test_blank_guard: true,
        },
    ];

    // Replay twice under identical seed; both runs must complete identically and detect cycle breaking.
    for _ in 0..2 {
        execute_schedule(
            3,
            &actions,
            0xDEAD_BEEF_CAFE_BABEu64,
            0x1234_5678_9ABC_DEF0u64,
        );
    }

    // Verify Anomaly presence explicitly on the deterministic 2-cycle case.
    let mut cluster = init_k_replicas(2, 0xA5A5_5A5Au64);
    let t = cluster.replicas[0].project_tree(None).expect("proj");
    let x = t.roots[0];
    let y = t.roots[1];
    cluster.replicas[0]
        .move_node(x, Some(y), None)
        .expect("X -> Y");
    cluster.replicas[1]
        .move_node(y, Some(x), None)
        .expect("Y -> X");
    cluster.replicas[0].flush_commit().expect("f0");
    cluster.replicas[1].flush_commit().expect("f1");
    full_mesh_sync_with_states(&mut cluster.replicas, &mut cluster.sync_states, &[(0, 1)])
        .expect("sync");
    let converged = assert_replicas_converged(&mut cluster.replicas);
    assert!(converged
        .anomalies
        .iter()
        .any(|a| matches!(a, ProjectionAnomaly::CycleBroken { .. })));
}
