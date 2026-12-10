//! Deterministic seeded 3x3 workload generator (`50/500/2000` nodes x `100/1000/10000` changes)
//! for `criterion` Track A benchmarks and Track C footprint probes (`Performance-Evaluation.md`).

use std::collections::BTreeSet;
use std::ops::Range;

use automerge::transaction::{CommitOptions, Transactable};
use automerge::{ActorId, AutoCommit, ChangeHash, ObjId, ObjType, ScalarValue, ROOT};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use weft_core::{fractional_between, CheckpointId, DocumentId, NodeId, WeftDocument, WeftError};

use crate::invariants::assert_valid_projected_tree;
use crate::{sync_pair_with_states, SeededJitter};

/// Fixed PRNG seed used across reproducible Stage 6a/7 performance evaluations (`NFR-011`).
pub const DEFAULT_WORKLOAD_SEED: u64 = 0x5745_4654_5F45_5641;

/// Tail history window percentages defined in `Performance-Evaluation.md` §2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TailWindow {
    Pct10,
    Pct50,
    Pct100,
}

impl TailWindow {
    /// All three evaluation tail windows (`10%`, `50%`, `100%`).
    pub const ALL: [TailWindow; 3] = [TailWindow::Pct10, TailWindow::Pct50, TailWindow::Pct100];

    /// Short display label used in `criterion` benchmark IDs.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pct10 => "10pct",
            Self::Pct50 => "50pct",
            Self::Pct100 => "100pct",
        }
    }

    /// Expected commit count covered by this tail window for `total_changes`.
    pub const fn expected_changes(self, total_changes: usize) -> usize {
        match self {
            Self::Pct10 => total_changes / 10,
            Self::Pct50 => total_changes / 2,
            Self::Pct100 => total_changes,
        }
    }
}

/// Parameterized workload configuration matching the 3x3 matrix in `Performance-Evaluation.md` §2.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WorkloadSpec {
    pub id: String,
    pub live_nodes: usize,
    pub total_changes: usize,
    pub tombstone_count: usize,
    pub checkpoint_count: usize,
    pub max_depth: usize,
    pub seed: u64,
}

impl WorkloadSpec {
    /// Returns all 9 canonical matrix cells (`50/500/2000` x `100/1000/10000`).
    pub fn matrix_3x3() -> Vec<WorkloadSpec> {
        let mut specs = Vec::with_capacity(9);
        for &nodes in &[50usize, 500, 2000] {
            for &changes in &[100usize, 1000, 10000] {
                specs.push(
                    Self::for_dims(nodes, changes, DEFAULT_WORKLOAD_SEED)
                        .expect("canonical matrix cell is valid"),
                );
            }
        }
        specs
    }

    /// Resolves a canonical preset or validated custom `(nodes, changes)` spec.
    pub fn for_dims(nodes: usize, changes: usize, seed: u64) -> Result<Self, WeftError> {
        if nodes == 0 {
            return Err(WeftError::InvalidOperation(
                "--nodes must be >= 1".to_string(),
            ));
        }
        if changes < 2 {
            return Err(WeftError::InvalidOperation(
                "--changes must be >= 2".to_string(),
            ));
        }

        let tombstone_count = if nodes >= 15 {
            (nodes * 8 / 100).max(1)
        } else {
            0
        };
        let checkpoint_count = match changes {
            0..=9 => 0,
            10..=150 => (changes / 20).clamp(1, 5),
            151..=2000 => 15,
            _ => 25,
        };
        let max_depth = if nodes <= 100 { 3 } else { 4 };

        Ok(Self {
            id: format!("W_{nodes}_{changes}"),
            live_nodes: nodes,
            total_changes: changes,
            tombstone_count,
            checkpoint_count,
            max_depth,
            seed,
        })
    }
}

/// Pre-built deterministic replicas, tail windows, and serialized payloads for benchmarking and probes.
#[derive(Debug, Clone)]
pub struct GeneratedWorkload {
    pub spec: WorkloadSpec,
    pub doc: WeftDocument,
    pub local_actor: ActorId,
    pub all_actors: Vec<ActorId>,
    pub genesis_heads: Vec<ChangeHash>,
    pub target_heads: Vec<ChangeHash>,
    pub tail_10_heads: Vec<ChangeHash>,
    pub tail_50_heads: Vec<ChangeHash>,
    pub tail_100_heads: Vec<ChangeHash>,
    pub peer_a_base: WeftDocument,
    pub peer_a_sync_state: automerge::sync::State,
    pub peer_b_diverged: WeftDocument,
    pub peer_b_sync_state: automerge::sync::State,
    pub saved_doc_bytes: Vec<u8>,
    pub weft_archive_bytes: Vec<u8>,
    pub verified_live_nodes: usize,
    pub verified_tombstones: usize,
    pub verified_total_changes: usize,
    pub verified_checkpoints: usize,
    pub order_key_median_bytes: usize,
    pub order_key_max_bytes: usize,
}

impl GeneratedWorkload {
    /// Returns the `last_seen_heads` frontier corresponding to `window`.
    pub fn window_start_heads(&self, window: TailWindow) -> &[ChangeHash] {
        match window {
            TailWindow::Pct10 => &self.tail_10_heads,
            TailWindow::Pct50 => &self.tail_50_heads,
            TailWindow::Pct100 => &self.tail_100_heads,
        }
    }
}

#[derive(Debug, Clone)]
struct ShadowNode {
    id: NodeId,
    node_obj: ObjId,
    body_obj: ObjId,
    parent: Option<usize>,
    children: Vec<usize>,
    order_key: String,
    title: String,
    body: String,
    deleted: bool,
    depth: usize,
    seq_num: usize,
}

struct ShadowBuilder {
    doc: AutoCommit,
    nodes_obj: ObjId,
    actors_obj: ObjId,
    checkpoints_obj: ObjId,
    nodes: Vec<ShadowNode>,
    roots: Vec<usize>,
    registered_actors: BTreeSet<String>,
    max_move_seq: u64,
    op_counter: usize,
    rng: SeededJitter,
    max_depth: usize,
    target_root_count: usize,
    target_branch_cap: usize,
    base_timestamp_ms: i64,
}

impl ShadowBuilder {
    fn new(
        spec: &WorkloadSpec,
        local_actor: &ActorId,
        local_name: &str,
    ) -> Result<(Self, Vec<ChangeHash>), WeftError> {
        let rng = SeededJitter::new(spec.seed);
        let mut doc = AutoCommit::new().with_actor(local_actor.clone());
        let title = format!("Weft Evaluation {}", spec.id);
        doc.put(ROOT, "title", title.as_str()).map_err(crdt_err)?;
        let nodes_obj = doc
            .put_object(ROOT, "nodes", ObjType::Map)
            .map_err(crdt_err)?;
        let actors_obj = doc
            .put_object(ROOT, "actors", ObjType::Map)
            .map_err(crdt_err)?;
        let checkpoints_obj = doc
            .put_object(ROOT, "checkpoints", ObjType::Map)
            .map_err(crdt_err)?;

        let base_timestamp_ms = 1_765_000_000_000i64;
        let actor_hex = local_actor.to_hex_string();
        put_actor_entry(
            &mut doc,
            &actors_obj,
            &actor_hex,
            local_name,
            base_timestamp_ms,
        )?;
        doc.commit_with(CommitOptions::default().with_time(base_timestamp_ms / 1000));
        let genesis_heads = doc.get_heads();

        let target_root_count = if spec.live_nodes <= 100 {
            4
        } else if spec.live_nodes <= 800 {
            6
        } else {
            8
        };
        let target_branch_cap = if spec.live_nodes <= 100 {
            4
        } else if spec.live_nodes <= 800 {
            11
        } else {
            15
        };

        let mut registered_actors = BTreeSet::new();
        registered_actors.insert(actor_hex);

        Ok((
            Self {
                doc,
                nodes_obj,
                actors_obj,
                checkpoints_obj,
                nodes: Vec::with_capacity(spec.live_nodes + spec.tombstone_count),
                roots: Vec::new(),
                registered_actors,
                max_move_seq: 0,
                op_counter: 0,
                rng,
                max_depth: spec.max_depth,
                target_root_count,
                target_branch_cap,
                base_timestamp_ms,
            },
            genesis_heads,
        ))
    }

    fn set_active_actor(
        &mut self,
        actor: &ActorId,
        display_name: &str,
        ts_ms: i64,
    ) -> Result<(), WeftError> {
        debug_assert_eq!(
            self.doc.pending_ops(),
            0,
            "set_active_actor must only be called between commits"
        );
        self.doc.set_actor(actor.clone());
        let hex = actor.to_hex_string();
        if self.registered_actors.insert(hex.clone()) {
            put_actor_entry(&mut self.doc, &self.actors_obj, &hex, display_name, ts_ms)?;
        }
        Ok(())
    }

    fn live_indices(&self) -> Vec<usize> {
        self.nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| if !n.deleted { Some(i) } else { None })
            .collect()
    }

    fn live_leaf_indices(&self) -> Vec<usize> {
        self.nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                if !n.deleted && n.children.is_empty() {
                    Some(i)
                } else {
                    None
                }
            })
            .collect()
    }

    fn choose_parent_for_add(&mut self) -> Option<usize> {
        if self.roots.len() < self.target_root_count {
            return None;
        }

        let candidates: Vec<(usize, usize, usize)> = self
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(idx, n)| {
                if !n.deleted && n.depth < self.max_depth {
                    Some((n.depth, n.children.len(), idx))
                } else {
                    None
                }
            })
            .collect();

        if candidates.is_empty() {
            return None;
        }

        let mut preferred: Vec<(usize, usize, usize)> = candidates
            .iter()
            .copied()
            .filter(|&(_, child_len, _)| child_len < self.target_branch_cap)
            .collect();
        if preferred.is_empty() {
            preferred = candidates;
        }
        preferred.sort_by_key(|&(depth, child_len, idx)| (depth, child_len, idx));

        let min_depth = preferred[0].0;
        let same_depth: Vec<usize> = preferred
            .iter()
            .filter(|&&(d, _, _)| d == min_depth)
            .map(|&(_, _, idx)| idx)
            .collect();
        let pick = (self.rng.next_u64() as usize) % same_depth.len().min(4);
        Some(same_depth[pick])
    }

    fn sort_siblings(&mut self, parent: Option<usize>) {
        let mut sorted = match parent {
            None => std::mem::take(&mut self.roots),
            Some(pid) => std::mem::take(&mut self.nodes[pid].children),
        };
        sorted.sort_by(|&a, &b| {
            (self.nodes[a].order_key.as_str(), self.nodes[a].id)
                .cmp(&(self.nodes[b].order_key.as_str(), self.nodes[b].id))
        });
        match parent {
            None => self.roots = sorted,
            Some(pid) => self.nodes[pid].children = sorted,
        }
    }

    fn add_node(&mut self, actor: &ActorId, pin_local_only: bool) -> Result<usize, WeftError> {
        let parent = self.choose_parent_for_add();
        let depth = parent.map_or(0, |p| self.nodes[p].depth + 1);
        let sibs = match parent {
            None => &self.roots,
            Some(p) => &self.nodes[p].children,
        };
        let prev_key = sibs.last().map(|&idx| self.nodes[idx].order_key.as_str());
        let new_key = fractional_between(prev_key, None, &mut self.rng)?;

        let seq_num = self.nodes.len() + 1;
        let node_id = NodeId(deterministic_uuid(&mut self.rng));
        let title = if pin_local_only {
            format!("Local Draft {seq_num}")
        } else {
            format!("Section {seq_num}")
        };
        let body = format!(
            "Specification block {seq_num} at depth {depth}.\nTracks deterministic CRDT state and attribution."
        );

        self.max_move_seq += 1;
        let move_seq = self.max_move_seq;
        let move_actor = actor.to_hex_string();

        let node_obj = self
            .doc
            .put_object(&self.nodes_obj, node_id.to_string(), ObjType::Map)
            .map_err(crdt_err)?;
        match parent {
            None => self
                .doc
                .put(&node_obj, "parent_id", ScalarValue::Null)
                .map_err(crdt_err)?,
            Some(pid) => self
                .doc
                .put(&node_obj, "parent_id", self.nodes[pid].id.to_string())
                .map_err(crdt_err)?,
        }
        self.doc
            .put(&node_obj, "order_key", new_key.as_str())
            .map_err(crdt_err)?;
        self.doc
            .put(&node_obj, "title", title.as_str())
            .map_err(crdt_err)?;
        let body_obj = self
            .doc
            .put_object(&node_obj, "body", ObjType::Text)
            .map_err(crdt_err)?;
        self.doc
            .splice_text(&body_obj, 0, 0, &body)
            .map_err(crdt_err)?;
        self.doc
            .put(&node_obj, "deleted", false)
            .map_err(crdt_err)?;
        self.doc
            .put(&node_obj, "move_seq", move_seq)
            .map_err(crdt_err)?;
        self.doc
            .put(&node_obj, "move_actor", move_actor.as_str())
            .map_err(crdt_err)?;

        let idx = self.nodes.len();
        self.nodes.push(ShadowNode {
            id: node_id,
            node_obj,
            body_obj,
            parent,
            children: Vec::new(),
            order_key: new_key,
            title,
            body,
            deleted: false,
            depth,
            seq_num,
        });
        match parent {
            None => self.roots.push(idx),
            Some(p) => self.nodes[p].children.push(idx),
        }
        self.sort_siblings(parent);
        self.op_counter += 1;
        Ok(idx)
    }

    fn edit_node(&mut self, idx: usize) -> Result<(), WeftError> {
        self.op_counter += 1;
        let step = self.op_counter;
        let seq = self.nodes[idx].seq_num;
        let new_body = format!(
            "Specification block {seq} revision {step}.\nUpdated collaborative content for evaluation."
        );
        self.doc
            .update_text(&self.nodes[idx].body_obj, &new_body)
            .map_err(crdt_err)?;
        self.nodes[idx].body = new_body;
        Ok(())
    }

    fn rename_node(&mut self, idx: usize) -> Result<(), WeftError> {
        self.op_counter += 1;
        let step = self.op_counter;
        let seq = self.nodes[idx].seq_num;
        let new_title = format!("Section {seq} r{step}");
        self.doc
            .put(&self.nodes[idx].node_obj, "title", new_title.as_str())
            .map_err(crdt_err)?;
        self.nodes[idx].title = new_title;
        Ok(())
    }

    fn delete_leaf(&mut self, idx: usize) -> Result<(), WeftError> {
        debug_assert!(!self.nodes[idx].deleted && self.nodes[idx].children.is_empty());
        self.doc
            .put(&self.nodes[idx].node_obj, "deleted", true)
            .map_err(crdt_err)?;
        self.nodes[idx].deleted = true;
        if let Some(pid) = self.nodes[idx].parent {
            self.nodes[pid].children.retain(|&c| c != idx);
        } else {
            self.roots.retain(|&c| c != idx);
        }
        self.op_counter += 1;
        Ok(())
    }

    fn is_ancestor(&self, ancestor: usize, mut cur: Option<usize>) -> bool {
        while let Some(id) = cur {
            if id == ancestor {
                return true;
            }
            cur = self.nodes[id].parent;
        }
        false
    }

    fn try_move_node(&mut self, idx: usize, actor: &ActorId) -> Result<bool, WeftError> {
        let cur_parent = self.nodes[idx].parent;
        if !self.nodes[idx].children.is_empty() {
            return Ok(false);
        }

        let live = self.live_indices();
        if live.len() < 3 {
            return Ok(false);
        }

        for _ in 0..8 {
            let pick = (self.rng.next_u64() as usize) % (live.len() + 1);
            let target_parent = if pick == live.len() {
                None
            } else {
                let p = live[pick];
                if p == idx
                    || self.nodes[p].depth >= self.max_depth
                    || self.is_ancestor(idx, Some(p))
                {
                    continue;
                }
                Some(p)
            };
            if target_parent == cur_parent {
                continue;
            }

            let target_sibs = match target_parent {
                None => &self.roots,
                Some(p) => &self.nodes[p].children,
            };
            if target_sibs.len() >= self.target_branch_cap + 4 {
                continue;
            }

            let prev_key = target_sibs
                .last()
                .map(|&s| self.nodes[s].order_key.as_str());
            let new_key = fractional_between(prev_key, None, &mut self.rng)?;

            if let Some(old_p) = cur_parent {
                self.nodes[old_p].children.retain(|&c| c != idx);
            } else {
                self.roots.retain(|&c| c != idx);
            }

            self.max_move_seq += 1;
            let move_seq = self.max_move_seq;
            let actor_hex = actor.to_hex_string();
            let node_obj = self.nodes[idx].node_obj.clone();

            match target_parent {
                None => self
                    .doc
                    .put(&node_obj, "parent_id", ScalarValue::Null)
                    .map_err(crdt_err)?,
                Some(p) => self
                    .doc
                    .put(&node_obj, "parent_id", self.nodes[p].id.to_string())
                    .map_err(crdt_err)?,
            }
            self.doc
                .put(&node_obj, "order_key", new_key.as_str())
                .map_err(crdt_err)?;
            self.doc
                .put(&node_obj, "move_seq", move_seq)
                .map_err(crdt_err)?;
            self.doc
                .put(&node_obj, "move_actor", actor_hex.as_str())
                .map_err(crdt_err)?;

            self.nodes[idx].parent = target_parent;
            self.nodes[idx].order_key = new_key;
            self.nodes[idx].depth = target_parent.map_or(0, |p| self.nodes[p].depth + 1);
            match target_parent {
                None => self.roots.push(idx),
                Some(p) => self.nodes[p].children.push(idx),
            }
            self.sort_siblings(target_parent);
            self.op_counter += 1;
            return Ok(true);
        }
        Ok(false)
    }

    fn try_reorder_sibling(&mut self) -> Result<bool, WeftError> {
        let mut parents_with_multi: Vec<Option<usize>> = Vec::new();
        if self.roots.len() >= 2 {
            parents_with_multi.push(None);
        }
        for (idx, n) in self.nodes.iter().enumerate() {
            if !n.deleted && n.children.len() >= 2 {
                parents_with_multi.push(Some(idx));
            }
        }
        if parents_with_multi.is_empty() {
            return Ok(false);
        }

        let parent_pick =
            parents_with_multi[(self.rng.next_u64() as usize) % parents_with_multi.len()];
        let sibs: Vec<usize> = match parent_pick {
            None => self.roots.clone(),
            Some(p) => self.nodes[p].children.clone(),
        };
        if sibs.len() < 2 {
            return Ok(false);
        }

        // Choose a target node and insert either at a middle gap, front, or end so keys stay diverse.
        let slot_mode = (self.rng.next_u64() as usize) % 3;
        let (target_idx, prev_key, next_key) = if slot_mode == 0 && sibs.len() >= 3 {
            let moved = sibs[0];
            let gap = 1 + ((self.rng.next_u64() as usize) % (sibs.len() - 1));
            let left = self.nodes[sibs[gap - 1]].order_key.clone();
            let right = self.nodes[sibs[gap]].order_key.clone();
            if left >= right {
                return Ok(false);
            }
            (moved, Some(left), Some(right))
        } else if slot_mode == 1 {
            let moved = *sibs.last().expect("len >= 2");
            let first = sibs[0];
            (moved, None, Some(self.nodes[first].order_key.clone()))
        } else {
            let moved = sibs[0];
            let last = *sibs.last().expect("len >= 2");
            (moved, Some(self.nodes[last].order_key.clone()), None)
        };

        let new_key = fractional_between(prev_key.as_deref(), next_key.as_deref(), &mut self.rng)?;
        if new_key == self.nodes[target_idx].order_key {
            return Ok(false);
        }

        let node_obj = self.nodes[target_idx].node_obj.clone();
        self.doc
            .put(&node_obj, "order_key", new_key.as_str())
            .map_err(crdt_err)?;
        self.nodes[target_idx].order_key = new_key;
        self.sort_siblings(parent_pick);
        self.op_counter += 1;
        Ok(true)
    }

    fn write_checkpoint(
        &mut self,
        actor: &ActorId,
        start_heads: &[ChangeHash],
        end_heads: &[ChangeHash],
        cp_num: usize,
        created_at_ms: i64,
    ) -> Result<(), WeftError> {
        let cp_id = CheckpointId(deterministic_uuid(&mut self.rng));
        let cp_obj = self
            .doc
            .put_object(&self.checkpoints_obj, cp_id.to_string(), ObjType::Map)
            .map_err(crdt_err)?;
        self.doc
            .put(&cp_obj, "author_actor", actor.to_hex_string())
            .map_err(crdt_err)?;

        let start_list = self
            .doc
            .put_object(&cp_obj, "start_heads", ObjType::List)
            .map_err(crdt_err)?;
        for (i, h) in start_heads.iter().enumerate() {
            self.doc
                .insert(&start_list, i, h.to_string())
                .map_err(crdt_err)?;
        }

        let end_list = self
            .doc
            .put_object(&cp_obj, "end_heads", ObjType::List)
            .map_err(crdt_err)?;
        for (i, h) in end_heads.iter().enumerate() {
            self.doc
                .insert(&end_list, i, h.to_string())
                .map_err(crdt_err)?;
        }

        let note = format!("Evaluation batch rationale checkpoint #{cp_num}");
        self.doc.put(&cp_obj, "note", note).map_err(crdt_err)?;
        self.doc
            .put(&cp_obj, "created_at_ms", created_at_ms)
            .map_err(crdt_err)?;

        self.doc
            .commit_with(CommitOptions::default().with_time(created_at_ms / 1000));
        Ok(())
    }
}

/// Generates and verifies a deterministic `GeneratedWorkload` from `spec`.
pub fn generate_workload(spec: &WorkloadSpec) -> Result<GeneratedWorkload, WeftError> {
    let actors = vec![
        ActorId::from([0x11; 16]),
        ActorId::from([0x22; 16]),
        ActorId::from([0x33; 16]),
    ];
    let actor_names = ["Alice", "Bob", "Carol"];
    let local_actor = actors[0].clone();

    let (mut builder, genesis_heads) = ShadowBuilder::new(spec, &local_actor, actor_names[0])?;

    let mut commit_heads: Vec<Vec<ChangeHash>> = Vec::with_capacity(spec.total_changes);
    commit_heads.push(genesis_heads.clone());

    let rem_commits = spec.total_changes - 1;
    let cp_positions = plan_checkpoint_positions(rem_commits, spec.checkpoint_count);
    let cp_set: BTreeSet<usize> = cp_positions.iter().copied().collect();

    let work_commits = rem_commits - cp_positions.len();
    let total_adds = spec.live_nodes + spec.tombstone_count;
    let total_deletes = spec.tombstone_count;

    let early_end = work_commits / 2;
    let mid_end = (work_commits * 9) / 10;

    let (adds_early, adds_mid, adds_late) =
        split_adds_across_phases(total_adds, early_end, mid_end, work_commits);
    let (dels_early, dels_mid, dels_late) =
        split_dels_across_phases(total_deletes, early_end, mid_end, work_commits);

    let add_plan = distribute_over_phases(
        work_commits,
        (0..early_end, adds_early),
        (early_end..mid_end, adds_mid),
        (mid_end..work_commits, adds_late),
    );
    let del_start = (early_end / 4).min(early_end);
    let del_plan = distribute_over_phases(
        work_commits,
        (del_start..early_end, dels_early),
        (early_end..mid_end, dels_mid),
        (mid_end..work_commits, dels_late),
    );

    let idx_50_target = spec.total_changes - (spec.total_changes / 2);
    let mut base_50_bytes: Option<Vec<u8>> = None;
    if idx_50_target == 1 {
        base_50_bytes = Some(builder.doc.save());
    }

    let mut work_step = 0usize;
    let mut cp_counter = 0usize;
    let mut last_cp_actor1_heads = genesis_heads.clone();
    let mut last_cp_actor2_heads = genesis_heads.clone();
    let mut local_solo_node: Option<usize> = None;
    let mut pending_deletes = 0usize;

    for slot in 0..rem_commits {
        let ts_ms = builder.base_timestamp_ms + ((slot as i64 + 1) * 1_000);

        if cp_set.contains(&slot) {
            cp_counter += 1;
            let use_actor_1 = (cp_counter % 2) == 1;
            let (actor_idx, start_heads) = if use_actor_1 {
                (1usize, last_cp_actor1_heads.clone())
            } else {
                (2usize, last_cp_actor2_heads.clone())
            };
            let end_heads = commit_heads.last().expect("non-empty commit_heads").clone();
            let actor = actors[actor_idx].clone();
            builder.set_active_actor(&actor, actor_names[actor_idx], ts_ms)?;
            builder.write_checkpoint(&actor, &start_heads, &end_heads, cp_counter, ts_ms)?;
            let new_heads = builder.doc.get_heads();
            if use_actor_1 {
                last_cp_actor1_heads = new_heads.clone();
            } else {
                last_cp_actor2_heads = new_heads.clone();
            }
            commit_heads.push(new_heads);
        } else {
            let adds_here = add_plan[work_step];
            pending_deletes += del_plan[work_step];

            // Keep a dedicated solo-local node created and edited strictly by Actor 0.
            let is_solo_commit =
                (local_solo_node.is_none() && adds_here > 0 && spec.live_nodes >= 10)
                    || (work_step > early_end && work_step.is_multiple_of(11));
            let actor_idx = if is_solo_commit {
                0usize
            } else if work_step.is_multiple_of(2) {
                1usize
            } else {
                2usize
            };
            let actor = actors[actor_idx].clone();
            builder.set_active_actor(&actor, actor_names[actor_idx], ts_ms)?;

            let mut ops_in_commit = 0usize;

            for _ in 0..adds_here {
                let pin_local =
                    local_solo_node.is_none() && spec.live_nodes >= 10 && actor_idx == 0;
                let added = builder.add_node(&actor, pin_local)?;
                if pin_local {
                    local_solo_node = Some(added);
                }
                ops_in_commit += 1;
            }

            // Drain scheduled deletions (or all remaining deletions on the final work commit).
            let dels_to_run = pending_deletes;
            pending_deletes = 0;
            for _ in 0..dels_to_run {
                let leaves = builder.live_leaf_indices();
                let candidate = leaves.into_iter().find(|&idx| Some(idx) != local_solo_node);
                if let Some(leaf_idx) = candidate {
                    builder.delete_leaf(leaf_idx)?;
                    ops_in_commit += 1;
                } else {
                    pending_deletes += 1;
                }
            }

            let should_mutate =
                ops_in_commit == 0 || work_step >= mid_end || work_step.is_multiple_of(3);
            if should_mutate {
                let mut live = builder.live_indices();
                if !is_solo_commit {
                    if let Some(solo) = local_solo_node {
                        if live.len() > 1 {
                            live.retain(|&i| i != solo);
                        }
                    }
                }
                if !live.is_empty() {
                    let target_idx = if is_solo_commit {
                        local_solo_node.unwrap_or(live[0])
                    } else {
                        let pick = (builder.rng.next_u64() as usize) % live.len();
                        live[pick]
                    };

                    let kind = (builder.rng.next_u64() as usize) % 10;
                    let did_op = match kind {
                        0..=3 => {
                            builder.edit_node(target_idx)?;
                            true
                        }
                        4..=5 => {
                            builder.rename_node(target_idx)?;
                            true
                        }
                        6..=7 => builder.try_move_node(target_idx, &actor)?,
                        _ => builder.try_reorder_sibling()?,
                    };
                    if !did_op {
                        builder.edit_node(target_idx)?;
                    }
                    ops_in_commit += 1;
                }
            }

            if ops_in_commit == 0 {
                builder.add_node(&actor, false)?;
            }

            builder
                .doc
                .commit_with(CommitOptions::default().with_time(ts_ms / 1000));
            let new_heads = builder.doc.get_heads();
            commit_heads.push(new_heads);
            work_step += 1;
        }

        if commit_heads.len() == idx_50_target && base_50_bytes.is_none() {
            base_50_bytes = Some(builder.doc.save());
        }
    }

    debug_assert_eq!(commit_heads.len(), spec.total_changes);

    let saved_doc_bytes = builder.doc.save();
    let mut doc = WeftDocument::open_document(
        DocumentId(deterministic_uuid(&mut builder.rng)),
        &saved_doc_bytes,
        local_actor.clone(),
    )?;
    let target_heads = doc.heads();

    let total_changes = doc.changes_between(&[], &target_heads)?.len();
    let tree = doc.project_tree(None)?;
    assert_valid_projected_tree(&tree);

    let tail_10_heads = head_for_tail_window(&commit_heads, spec.total_changes / 10, &target_heads);
    let tail_50_heads = head_for_tail_window(&commit_heads, spec.total_changes / 2, &target_heads);
    let tail_100_heads = Vec::new();

    let weft_archive_bytes = doc.export_weft(Some(&tail_50_heads))?;

    let base_bytes = base_50_bytes.unwrap_or_else(|| saved_doc_bytes.clone());
    let mut peer_a_base =
        WeftDocument::open_document(doc.doc_id(), &base_bytes, local_actor.clone())?;
    let mut peer_b_snap =
        WeftDocument::open_document(doc.doc_id(), &base_bytes, actors[1].clone())?;
    let mut peer_a_sync_state = automerge::sync::State::new();
    let mut peer_b_sync_state = automerge::sync::State::new();
    let _ = sync_pair_with_states(
        &mut peer_a_base,
        &mut peer_b_snap,
        &mut peer_a_sync_state,
        &mut peer_b_sync_state,
    )?;
    let peer_b_diverged =
        WeftDocument::open_document(doc.doc_id(), &saved_doc_bytes, actors[1].clone())?;

    let mut key_lengths: Vec<usize> = tree.nodes.values().map(|n| n.order_key.len()).collect();
    key_lengths.sort_unstable();
    let order_key_median_bytes = if key_lengths.is_empty() {
        0
    } else {
        key_lengths[key_lengths.len() / 2]
    };
    let order_key_max_bytes = key_lengths.last().copied().unwrap_or(0);
    let verified_checkpoints = doc.get_checkpoints(None)?.len();

    Ok(GeneratedWorkload {
        spec: spec.clone(),
        doc,
        local_actor,
        all_actors: actors,
        genesis_heads,
        target_heads,
        tail_10_heads,
        tail_50_heads,
        tail_100_heads,
        peer_a_base,
        peer_a_sync_state,
        peer_b_diverged,
        peer_b_sync_state,
        saved_doc_bytes,
        weft_archive_bytes,
        verified_live_nodes: tree.nodes.len(),
        verified_tombstones: tree.tombstones.len(),
        verified_total_changes: total_changes,
        verified_checkpoints,
        order_key_median_bytes,
        order_key_max_bytes,
    })
}

fn head_for_tail_window(
    commit_heads: &[Vec<ChangeHash>],
    tail_len: usize,
    target_heads: &[ChangeHash],
) -> Vec<ChangeHash> {
    if tail_len == 0 {
        return target_heads.to_vec();
    }
    if tail_len >= commit_heads.len() {
        return Vec::new();
    }
    let idx = commit_heads.len() - tail_len;
    commit_heads[idx - 1].clone()
}

fn plan_checkpoint_positions(rem_commits: usize, checkpoint_count: usize) -> Vec<usize> {
    if checkpoint_count == 0 || rem_commits < 2 {
        return Vec::new();
    }
    let count = checkpoint_count.min(rem_commits / 2).max(1);
    let mut positions = Vec::with_capacity(count);
    for i in 1..=count {
        let pos = ((i * rem_commits) / count).saturating_sub(1);
        let candidate = pos.max(1).min(rem_commits - 1);
        if positions.last().copied() != Some(candidate) {
            positions.push(candidate);
        }
    }
    positions
}

fn split_adds_across_phases(
    total: usize,
    early_end: usize,
    mid_end: usize,
    work_commits: usize,
) -> (usize, usize, usize) {
    if total == 0 || work_commits == 0 {
        return (0, 0, 0);
    }
    let mid_len = mid_end.saturating_sub(early_end);
    let late_len = work_commits.saturating_sub(mid_end);
    if total <= 2 || early_end == 0 {
        return (total, 0, 0);
    }
    let late = if late_len > 0 {
        (total / 20).max(1).min(total.saturating_sub(2))
    } else {
        0
    };
    let mid = if mid_len > 0 {
        ((total - late) / 10).min(total.saturating_sub(late + 1))
    } else {
        0
    };
    let early = total - mid - late;
    (early, mid, late)
}

fn split_dels_across_phases(
    total: usize,
    early_end: usize,
    mid_end: usize,
    work_commits: usize,
) -> (usize, usize, usize) {
    if total == 0 || work_commits == 0 {
        return (0, 0, 0);
    }
    let mid_len = mid_end.saturating_sub(early_end);
    let late_len = work_commits.saturating_sub(mid_end);
    if total == 1 || early_end == 0 {
        return (total, 0, 0);
    }
    let late = if late_len > 0 {
        (total / 5).max(1).min(total - 1)
    } else {
        0
    };
    let mid = if mid_len > 0 && total - late >= 2 {
        (total / 5).max(1).min(total - late - 1)
    } else {
        0
    };
    let early = total - mid - late;
    (early, mid, late)
}

fn distribute_over_phases(
    work_commits: usize,
    early: (Range<usize>, usize),
    mid: (Range<usize>, usize),
    late: (Range<usize>, usize),
) -> Vec<usize> {
    let mut plan = vec![0usize; work_commits];
    for (range, count) in [early, mid, late] {
        let len = range.end.saturating_sub(range.start);
        if len == 0 || count == 0 {
            continue;
        }
        let base = count / len;
        let rem = count % len;
        for (offset, idx) in range.enumerate() {
            plan[idx] += base;
            if offset < rem {
                plan[idx] += 1;
            }
        }
    }
    plan
}

fn put_actor_entry(
    doc: &mut AutoCommit,
    actors_obj: &ObjId,
    actor_hex: &str,
    display_name: &str,
    ts_ms: i64,
) -> Result<(), WeftError> {
    let entry = doc
        .put_object(actors_obj, actor_hex, ObjType::Map)
        .map_err(crdt_err)?;
    doc.put(&entry, "display_name", display_name)
        .map_err(crdt_err)?;
    doc.put(&entry, "first_seen_ms", ts_ms).map_err(crdt_err)?;
    doc.put(&entry, "updated_at_ms", ts_ms).map_err(crdt_err)?;
    Ok(())
}

fn deterministic_uuid(rng: &mut SeededJitter) -> Uuid {
    let hi = rng.next_u64();
    let lo = rng.next_u64();
    let raw = ((hi as u128) << 64) | (lo as u128);
    uuid::Builder::from_u128(raw)
        .with_variant(uuid::Variant::RFC4122)
        .with_version(uuid::Version::Random)
        .into_uuid()
}

fn crdt_err(err: impl std::fmt::Display) -> WeftError {
    WeftError::CrdtError(err.to_string())
}
