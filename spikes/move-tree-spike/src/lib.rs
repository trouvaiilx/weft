//! Throwaway Stage 3c architectural spike validating `ADR-0003` move-tree projection,
//! `ADR-0004` rationale batch checkpoints, and `automerge 0.12.0` APIs.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::str::FromStr;

use automerge::sync::{self, SyncDoc};
use automerge::transaction::{CommitOptions, Transactable};
use automerge::{ActorId, AutoCommit, AutomergeError, Change, ChangeHash, ObjId, ObjType, ReadDoc, ScalarValue, Value, ROOT};
use uuid::Uuid;

pub type NodeId = Uuid;

const NODES_KEY: &str = "nodes";
const CHECKPOINTS_KEY: &str = "checkpoints";
const BASE62_ALPHABET: &[u8; 62] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// Error surface for the Stage 3c move-tree spike.
#[derive(Debug)]
pub enum SpikeError {
    Automerge(AutomergeError),
    SyncDecode(sync::ReadMessageError),
    NodeNotFound(NodeId),
    NodeTombstoned(NodeId),
    InvalidParent(NodeId),
    InvalidMoveCycle {
        node_id: NodeId,
        target_parent: NodeId,
    },
    EmptyRationaleNote,
    InvalidHeads(String),
    CorruptDocument(String),
    SyncDidNotConverge,
}

impl fmt::Display for SpikeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Automerge(e) => write!(f, "automerge error: {e}"),
            Self::SyncDecode(e) => write!(f, "sync decode error: {e}"),
            Self::NodeNotFound(id) => write!(f, "node not found: {id}"),
            Self::NodeTombstoned(id) => write!(f, "node tombstoned: {id}"),
            Self::InvalidParent(id) => write!(f, "invalid parent: {id}"),
            Self::InvalidMoveCycle {
                node_id,
                target_parent,
            } => write!(
                f,
                "invalid local move cycle: {node_id} cannot move under {target_parent}"
            ),
            Self::EmptyRationaleNote => write!(f, "rationale note cannot be empty"),
            Self::InvalidHeads(detail) => write!(f, "invalid heads: {detail}"),
            Self::CorruptDocument(detail) => write!(f, "corrupt document: {detail}"),
            Self::SyncDidNotConverge => write!(f, "sync exceeded max rounds without converging"),
        }
    }
}

impl std::error::Error for SpikeError {}

impl From<AutomergeError> for SpikeError {
    fn from(value: AutomergeError) -> Self {
        Self::Automerge(value)
    }
}

impl From<sync::ReadMessageError> for SpikeError {
    fn from(value: sync::ReadMessageError) -> Self {
        Self::SyncDecode(value)
    }
}

/// Live node materialized in deterministic tree projection (`ADR-0003`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectedNode {
    pub id: NodeId,
    pub parent_id: Option<NodeId>,
    pub raw_parent_id: Option<NodeId>,
    pub order_key: String,
    pub title: String,
    pub body: String,
    pub children: Vec<NodeId>,
    pub rescued: bool,
    pub cycle_broken: bool,
}

/// Preserved tombstone record for a deleted node (`ADR-0003`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TombstoneRecord {
    pub id: NodeId,
    pub last_parent_id: Option<NodeId>,
    pub title: String,
    pub body: String,
}

/// Explicit structural anomaly surfaced by `project_tree` (`ADR-0003`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectionAnomaly {
    CycleBroken {
        node_id: NodeId,
        broken_parent_id: NodeId,
        reassigned_parent_id: Option<NodeId>,
    },
    ChildRescued {
        child_id: NodeId,
        deleted_parent_id: NodeId,
        rescued_parent_id: Option<NodeId>,
    },
}

/// Canonical cycle-free projection of a `SpikeDoc` snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProjectedView {
    pub roots: Vec<NodeId>,
    pub nodes: BTreeMap<NodeId, ProjectedNode>,
    pub tombstones: BTreeMap<NodeId, TombstoneRecord>,
    pub anomalies: Vec<ProjectionAnomaly>,
}

/// Optional author rationale batch record stored in `checkpoints` (`ADR-0004`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointRecord {
    pub id: Uuid,
    pub author_actor: String,
    pub start_heads: Vec<ChangeHash>,
    pub end_heads: Vec<ChangeHash>,
    pub note: String,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone)]
struct RawNode {
    id: NodeId,
    raw_parent_id: Option<NodeId>,
    order_key: String,
    title: String,
    body: String,
    deleted: bool,
    move_seq: u64,
    move_actor: String,
}

/// Minimal `AutoCommit`-backed wrapper proving `ADR-0003` and `ADR-0004`.
#[derive(Debug, Clone)]
pub struct SpikeDoc {
    doc: AutoCommit,
}

impl SpikeDoc {
    /// Creates a new document initialized with root `nodes` and `checkpoints` maps
    /// and commits the genesis state.
    pub fn new(actor: ActorId) -> Result<Self, SpikeError> {
        let mut doc = AutoCommit::new().with_actor(actor);
        doc.put_object(ROOT, NODES_KEY, ObjType::Map)?;
        doc.put_object(ROOT, CHECKPOINTS_KEY, ObjType::Map)?;
        doc.commit();
        Ok(Self { doc })
    }

    /// Creates an empty replica ready to receive initial state via `sync_pair`.
    pub fn empty_for_sync(actor: ActorId) -> Self {
        Self {
            doc: AutoCommit::new().with_actor(actor),
        }
    }

    /// Forks the document for another peer with a distinct `ActorId`.
    pub fn fork_with_actor(&mut self, actor: ActorId) -> Self {
        Self {
            doc: self.doc.fork().with_actor(actor),
        }
    }

    /// Returns the lowercase hex encoding of this replica's `ActorId`.
    pub fn actor_hex(&self) -> String {
        self.doc.get_actor().to_hex_string()
    }

    /// Returns current frontier heads (closing any open transaction first).
    pub fn heads(&mut self) -> Vec<ChangeHash> {
        self.doc.get_heads()
    }

    /// Commits pending local operations via debounced `AutoCommit::commit()`.
    pub fn commit(&mut self) -> Option<ChangeHash> {
        self.doc.commit()
    }

    /// Serializes the Automerge document to bytes.
    pub fn save(&mut self) -> Vec<u8> {
        self.doc.save()
    }

    /// Loads an Automerge document from bytes with the specified local `ActorId`.
    pub fn load(bytes: &[u8], actor: ActorId) -> Result<Self, SpikeError> {
        let doc = AutoCommit::load(bytes)?.with_actor(actor);
        Ok(Self { doc })
    }

    /// Adds a live node at root (`None`) or under a live parent, computing a fractional `order_key`.
    pub fn add_node(
        &mut self,
        parent_id: Option<NodeId>,
        title: &str,
        initial_body: &str,
        after_sibling: Option<NodeId>,
    ) -> Result<NodeId, SpikeError> {
        let view = self.project_tree(None)?;
        if let Some(pid) = parent_id {
            ensure_live_node(&view, pid)?;
        }

        let new_id = Uuid::new_v4();
        let order_key = compute_sibling_order_key(&view, parent_id, after_sibling, new_id)?;
        let next_seq = self.max_move_seq()? + 1;
        let actor_hex = self.actor_hex();

        let nodes_obj = self.ensure_root_map(NODES_KEY)?;
        let node_obj = self
            .doc
            .put_object(&nodes_obj, new_id.to_string(), ObjType::Map)?;

        put_parent_id(&mut self.doc, &node_obj, parent_id)?;
        self.doc.put(&node_obj, "order_key", order_key)?;
        self.doc.put(&node_obj, "title", title)?;
        let body_obj = self.doc.put_object(&node_obj, "body", ObjType::Text)?;
        if !initial_body.is_empty() {
            self.doc.splice_text(&body_obj, 0, 0, initial_body)?;
        }
        self.doc.put(&node_obj, "deleted", false)?;
        self.doc.put(&node_obj, "move_seq", next_seq)?;
        self.doc.put(&node_obj, "move_actor", actor_hex)?;

        Ok(new_id)
    }

    /// Updates a live node's `ObjType::Text` `body` using Myers diff splicing.
    pub fn edit_body(&mut self, node_id: NodeId, new_body: &str) -> Result<(), SpikeError> {
        let view = self.project_tree(None)?;
        ensure_live_node(&view, node_id)?;
        let node_obj = self.node_obj_id(node_id)?;
        let body_obj = match self.doc.get(&node_obj, "body")? {
            Some((Value::Object(ObjType::Text), id)) => id,
            _ => {
                return Err(SpikeError::CorruptDocument(format!(
                    "node {node_id} missing Text body"
                )));
            }
        };
        self.doc.update_text(&body_obj, new_body)?;
        Ok(())
    }

    /// Updates a live node's `title`.
    pub fn rename_node(&mut self, node_id: NodeId, new_title: &str) -> Result<(), SpikeError> {
        let view = self.project_tree(None)?;
        ensure_live_node(&view, node_id)?;
        let node_obj = self.node_obj_id(node_id)?;
        self.doc.put(&node_obj, "title", new_title)?;
        Ok(())
    }

    /// Tombstones `node_id` and all descendants currently live in the local `ProjectedView`.
    pub fn delete_subtree(&mut self, node_id: NodeId) -> Result<(), SpikeError> {
        let view = self.project_tree(None)?;
        ensure_live_node(&view, node_id)?;

        let mut to_delete = Vec::new();
        let mut queue = VecDeque::from([node_id]);
        while let Some(cur) = queue.pop_front() {
            to_delete.push(cur);
            if let Some(node) = view.nodes.get(&cur) {
                queue.extend(node.children.iter().copied());
            }
        }

        for id in to_delete {
            let node_obj = self.node_obj_id(id)?;
            self.doc.put(&node_obj, "deleted", true)?;
        }
        Ok(())
    }

    /// Reparents a live node under `new_parent` (or root), guarding against local cycles.
    pub fn move_node(
        &mut self,
        node_id: NodeId,
        new_parent: Option<NodeId>,
        after_sibling: Option<NodeId>,
    ) -> Result<(), SpikeError> {
        let view = self.project_tree(None)?;
        ensure_live_node(&view, node_id)?;

        if let Some(target) = new_parent {
            ensure_live_node(&view, target)?;
            // Walk projected ancestors of `target` to reject self/descendant cycles locally.
            let mut cur = Some(target);
            while let Some(anc) = cur {
                if anc == node_id {
                    return Err(SpikeError::InvalidMoveCycle {
                        node_id,
                        target_parent: target,
                    });
                }
                cur = view.nodes.get(&anc).and_then(|n| n.parent_id);
            }
        }

        let order_key = compute_sibling_order_key(&view, new_parent, after_sibling, node_id)?;
        let next_seq = self.max_move_seq()? + 1;
        let actor_hex = self.actor_hex();
        let node_obj = self.node_obj_id(node_id)?;

        put_parent_id(&mut self.doc, &node_obj, new_parent)?;
        self.doc.put(&node_obj, "order_key", order_key)?;
        self.doc.put(&node_obj, "move_seq", next_seq)?;
        self.doc.put(&node_obj, "move_actor", actor_hex)?;
        Ok(())
    }

    /// Records an optional rationale checkpoint over `[start_heads..end_heads]` (`ADR-0004`).
    pub fn add_checkpoint(
        &mut self,
        start_heads: &[ChangeHash],
        end_heads: &[ChangeHash],
        note: &str,
        created_at_ms: i64,
    ) -> Result<Uuid, SpikeError> {
        let trimmed = note.trim();
        if trimmed.is_empty() {
            return Err(SpikeError::EmptyRationaleNote);
        }

        // Flush any uncommitted local edits so all referenced heads are finalized ChangeHashes.
        self.doc.commit();
        self.validate_heads(start_heads)?;
        self.validate_heads(end_heads)?;

        let cp_id = Uuid::new_v4();
        let actor_hex = self.actor_hex();
        let cps_obj = self.ensure_root_map(CHECKPOINTS_KEY)?;
        let cp_obj = self
            .doc
            .put_object(&cps_obj, cp_id.to_string(), ObjType::Map)?;

        self.doc.put(&cp_obj, "author_actor", actor_hex)?;
        let start_list = self.doc.put_object(&cp_obj, "start_heads", ObjType::List)?;
        for (idx, hash) in start_heads.iter().enumerate() {
            self.doc.insert(&start_list, idx, hash.to_string())?;
        }
        let end_list = self.doc.put_object(&cp_obj, "end_heads", ObjType::List)?;
        for (idx, hash) in end_heads.iter().enumerate() {
            self.doc.insert(&end_list, idx, hash.to_string())?;
        }
        self.doc.put(&cp_obj, "note", trimmed)?;
        self.doc.put(&cp_obj, "created_at_ms", created_at_ms)?;

        self.doc
            .commit_with(CommitOptions::default().with_time(created_at_ms));
        Ok(cp_id)
    }

    /// Reads persisted `CheckpointRecord` entries at `at_heads` (or latest if `None`).
    pub fn get_checkpoints(
        &self,
        at_heads: Option<&[ChangeHash]>,
    ) -> Result<Vec<CheckpointRecord>, SpikeError> {
        if let Some(h) = at_heads {
            self.validate_heads(h)?;
        }
        let Some(cps_obj) = self.root_map_id(CHECKPOINTS_KEY, at_heads)? else {
            return Ok(Vec::new());
        };

        let mut records = Vec::new();
        for key in map_keys(&self.doc, &cps_obj, at_heads) {
            let Some((Value::Object(ObjType::Map), cp_obj)) =
                get_field(&self.doc, &cps_obj, &key, at_heads)?
            else {
                continue;
            };
            let id = Uuid::parse_str(&key).map_err(|e| {
                SpikeError::CorruptDocument(format!("invalid checkpoint uuid {key}: {e}"))
            })?;
            let author_actor = read_req_str(&self.doc, &cp_obj, "author_actor", at_heads)?;
            let start_heads = read_heads_list(&self.doc, &cp_obj, "start_heads", at_heads)?;
            let end_heads = read_heads_list(&self.doc, &cp_obj, "end_heads", at_heads)?;
            let note = read_req_str(&self.doc, &cp_obj, "note", at_heads)?;
            let created_at_ms = read_req_i64(&self.doc, &cp_obj, "created_at_ms", at_heads)?;

            records.push(CheckpointRecord {
                id,
                author_actor,
                start_heads,
                end_heads,
                note,
                created_at_ms,
            });
        }

        records.sort_by_key(|r| (r.created_at_ms, r.id));
        Ok(records)
    }

    /// Returns exact causal changes in `Ancestors(end_heads) \ Ancestors(start_heads)`.
    pub fn changes_between(
        &mut self,
        start_heads: &[ChangeHash],
        end_heads: &[ChangeHash],
    ) -> Result<Vec<Change>, SpikeError> {
        self.doc.commit();
        self.validate_heads(start_heads)?;
        self.validate_heads(end_heads)?;

        // `get_changes(start_heads)` excludes `Ancestors(start_heads)` across the whole doc;
        // intersecting with `fork_at(end_heads)` bounds strictly to `Ancestors(end_heads)` even
        // when `start_heads` and `end_heads` sit on concurrent branches.
        let end_fork = self.doc.fork_at(end_heads)?;
        let changes = self
            .doc
            .get_changes(start_heads)
            .into_iter()
            .filter(|c| end_fork.get_change_by_hash(&c.hash()).is_some())
            .collect();
        Ok(changes)
    }

    /// Deterministically projects a cycle-free, child-rescued tree at `at_heads` (or latest).
    pub fn project_tree(
        &self,
        at_heads: Option<&[ChangeHash]>,
    ) -> Result<ProjectedView, SpikeError> {
        if let Some(h) = at_heads {
            self.validate_heads(h)?;
        }

        let Some(nodes_obj) = self.root_map_id(NODES_KEY, at_heads)? else {
            return Ok(ProjectedView::default());
        };

        let mut raw_parents: BTreeMap<NodeId, Option<NodeId>> = BTreeMap::new();
        let mut live_raw: BTreeMap<NodeId, RawNode> = BTreeMap::new();
        let mut tombstones: BTreeMap<NodeId, TombstoneRecord> = BTreeMap::new();

        for key in map_keys(&self.doc, &nodes_obj, at_heads) {
            let Some((Value::Object(ObjType::Map), node_obj)) =
                get_field(&self.doc, &nodes_obj, &key, at_heads)?
            else {
                continue;
            };
            let raw = read_raw_node(&self.doc, &key, &node_obj, at_heads)?;
            raw_parents.insert(raw.id, raw.raw_parent_id);
            if raw.deleted {
                tombstones.insert(
                    raw.id,
                    TombstoneRecord {
                        id: raw.id,
                        last_parent_id: raw.raw_parent_id,
                        title: raw.title,
                        body: raw.body,
                    },
                );
            } else {
                live_raw.insert(raw.id, raw);
            }
        }

        // Phase A: Deleted / Missing Parent Rescue (`ADR-0003` §2).
        let mut candidate_parent: BTreeMap<NodeId, Option<NodeId>> = BTreeMap::new();
        let mut rescued_flag: BTreeMap<NodeId, bool> = BTreeMap::new();
        let mut anomalies: Vec<ProjectionAnomaly> = Vec::new();

        for (&u, node) in &live_raw {
            match node.raw_parent_id {
                None => {
                    candidate_parent.insert(u, None);
                    rescued_flag.insert(u, false);
                }
                Some(p) if p != u && live_raw.contains_key(&p) => {
                    candidate_parent.insert(u, Some(p));
                    rescued_flag.insert(u, false);
                }
                Some(p) => {
                    let rescued_parent = rescue_ancestor(u, p, &raw_parents, &live_raw);
                    candidate_parent.insert(u, rescued_parent);
                    rescued_flag.insert(u, true);
                    anomalies.push(ProjectionAnomaly::ChildRescued {
                        child_id: u,
                        deleted_parent_id: p,
                        rescued_parent_id: rescued_parent,
                    });
                }
            }
        }

        // Phase B: Total-Order Cycle Breaking (`ADR-0003` §2).
        let mut priority_order: Vec<NodeId> = live_raw.keys().copied().collect();
        priority_order.sort_by(|a, b| {
            let na = &live_raw[a];
            let nb = &live_raw[b];
            (nb.move_seq, nb.move_actor.as_str(), *b).cmp(&(
                na.move_seq,
                na.move_actor.as_str(),
                *a,
            ))
        });

        let mut effective_parent: BTreeMap<NodeId, Option<NodeId>> =
            live_raw.keys().map(|&id| (id, None)).collect();
        let mut cycle_broken_flag: BTreeMap<NodeId, bool> =
            live_raw.keys().map(|&id| (id, false)).collect();

        for u in priority_order {
            if let Some(p) = candidate_parent[&u] {
                if forms_cycle(u, p, &effective_parent) {
                    cycle_broken_flag.insert(u, true);
                    anomalies.push(ProjectionAnomaly::CycleBroken {
                        node_id: u,
                        broken_parent_id: p,
                        reassigned_parent_id: None,
                    });
                } else {
                    effective_parent.insert(u, Some(p));
                }
            }
        }

        // Phase C: Materialize nodes, roots, and sorted sibling lists.
        let mut roots = Vec::new();
        let mut children_map: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();

        for (&id, &parent) in &effective_parent {
            match parent {
                None => roots.push(id),
                Some(pid) => children_map.entry(pid).or_default().push(id),
            }
        }

        let sort_siblings = |ids: &mut Vec<NodeId>| {
            ids.sort_by(|a, b| {
                (live_raw[a].order_key.as_str(), *a).cmp(&(live_raw[b].order_key.as_str(), *b))
            });
        };
        sort_siblings(&mut roots);
        for children in children_map.values_mut() {
            sort_siblings(children);
        }

        let mut nodes = BTreeMap::new();
        for (id, raw) in live_raw {
            let children = children_map.remove(&id).unwrap_or_default();
            nodes.insert(
                id,
                ProjectedNode {
                    id,
                    parent_id: effective_parent[&id],
                    raw_parent_id: raw.raw_parent_id,
                    order_key: raw.order_key,
                    title: raw.title,
                    body: raw.body,
                    children,
                    rescued: rescued_flag[&id],
                    cycle_broken: cycle_broken_flag[&id],
                },
            );
        }

        Ok(ProjectedView {
            roots,
            nodes,
            tombstones,
            anomalies,
        })
    }

    fn validate_heads(&self, heads: &[ChangeHash]) -> Result<(), SpikeError> {
        for h in heads {
            if self.doc.get_change_by_hash(h).is_none() {
                return Err(SpikeError::InvalidHeads(format!("unknown head {h}")));
            }
        }
        Ok(())
    }

    fn ensure_root_map(&mut self, key: &str) -> Result<ObjId, SpikeError> {
        if let Some((Value::Object(ObjType::Map), id)) = self.doc.get(ROOT, key)? {
            return Ok(id);
        }
        Ok(self.doc.put_object(ROOT, key, ObjType::Map)?)
    }

    fn root_map_id(
        &self,
        key: &str,
        heads: Option<&[ChangeHash]>,
    ) -> Result<Option<ObjId>, SpikeError> {
        match get_field(&self.doc, &ROOT, key, heads)? {
            Some((Value::Object(ObjType::Map), id)) => Ok(Some(id)),
            Some(_) => Err(SpikeError::CorruptDocument(format!(
                "root.{key} is not an Automerge Map"
            ))),
            None => Ok(None),
        }
    }

    fn node_obj_id(&self, node_id: NodeId) -> Result<ObjId, SpikeError> {
        let Some(nodes_obj) = self.root_map_id(NODES_KEY, None)? else {
            return Err(SpikeError::NodeNotFound(node_id));
        };
        match self.doc.get(&nodes_obj, node_id.to_string())? {
            Some((Value::Object(ObjType::Map), id)) => Ok(id),
            _ => Err(SpikeError::NodeNotFound(node_id)),
        }
    }

    fn max_move_seq(&self) -> Result<u64, SpikeError> {
        let Some(nodes_obj) = self.root_map_id(NODES_KEY, None)? else {
            return Ok(0);
        };
        let mut max_seq = 0u64;
        for key in self.doc.keys(&nodes_obj) {
            if let Some((Value::Object(ObjType::Map), node_obj)) = self.doc.get(&nodes_obj, &key)? {
                if let Some((val, _)) = self.doc.get(&node_obj, "move_seq")? {
                    if let Some(seq) = val.as_u64() {
                        max_seq = max_seq.max(seq);
                    }
                }
            }
        }
        Ok(max_seq)
    }
}

/// Runs bidirectional `automerge::sync::State` message exchange until both replicas converge.
pub fn sync_pair(a: &mut SpikeDoc, b: &mut SpikeDoc) -> Result<(), SpikeError> {
    const MAX_ROUNDS: usize = 128;
    let mut a_state = sync::State::new();
    let mut b_state = sync::State::new();

    for _ in 0..MAX_ROUNDS {
        let a_to_b = a.doc.sync().generate_sync_message(&mut a_state);
        let sent_a = a_to_b.is_some();
        if let Some(msg) = a_to_b {
            let encoded = msg.encode();
            let decoded = sync::Message::decode(&encoded)?;
            b.doc.sync().receive_sync_message(&mut b_state, decoded)?;
        }

        let b_to_a = b.doc.sync().generate_sync_message(&mut b_state);
        let sent_b = b_to_a.is_some();
        if let Some(msg) = b_to_a {
            let encoded = msg.encode();
            let decoded = sync::Message::decode(&encoded)?;
            a.doc.sync().receive_sync_message(&mut a_state, decoded)?;
        }

        if !sent_a && !sent_b {
            return Ok(());
        }
    }

    Err(SpikeError::SyncDidNotConverge)
}

fn ensure_live_node(view: &ProjectedView, id: NodeId) -> Result<(), SpikeError> {
    if view.nodes.contains_key(&id) {
        Ok(())
    } else if view.tombstones.contains_key(&id) {
        Err(SpikeError::NodeTombstoned(id))
    } else {
        Err(SpikeError::NodeNotFound(id))
    }
}

fn rescue_ancestor(
    node_id: NodeId,
    deleted_parent: NodeId,
    raw_parents: &BTreeMap<NodeId, Option<NodeId>>,
    live_raw: &BTreeMap<NodeId, RawNode>,
) -> Option<NodeId> {
    if deleted_parent == node_id {
        return None;
    }
    let mut visited = BTreeSet::from([node_id, deleted_parent]);
    let mut cur = raw_parents.get(&deleted_parent).copied().flatten();
    while let Some(anc) = cur {
        if !visited.insert(anc) {
            return None;
        }
        if live_raw.contains_key(&anc) {
            return Some(anc);
        }
        cur = raw_parents.get(&anc).copied().flatten();
    }
    None
}

fn forms_cycle(
    node_id: NodeId,
    candidate_parent: NodeId,
    effective_parent: &BTreeMap<NodeId, Option<NodeId>>,
) -> bool {
    let mut cur = Some(candidate_parent);
    while let Some(id) = cur {
        if id == node_id {
            return true;
        }
        cur = effective_parent.get(&id).copied().flatten();
    }
    false
}

fn put_parent_id(
    doc: &mut AutoCommit,
    node_obj: &ObjId,
    parent_id: Option<NodeId>,
) -> Result<(), SpikeError> {
    match parent_id {
        None => doc.put(node_obj, "parent_id", ScalarValue::Null)?,
        Some(pid) => doc.put(node_obj, "parent_id", pid.to_string())?,
    }
    Ok(())
}

fn compute_sibling_order_key(
    view: &ProjectedView,
    parent_id: Option<NodeId>,
    after_sibling: Option<NodeId>,
    node_id: NodeId,
) -> Result<String, SpikeError> {
    let siblings: &[NodeId] = match parent_id {
        None => &view.roots,
        Some(pid) => view
            .nodes
            .get(&pid)
            .ok_or(SpikeError::InvalidParent(pid))?
            .children
            .as_slice(),
    };

    let (prev, next) = match after_sibling {
        None => (
            siblings.last().map(|id| view.nodes[id].order_key.as_str()),
            None,
        ),
        Some(sib) => {
            let pos = siblings
                .iter()
                .position(|&id| id == sib)
                .ok_or(SpikeError::InvalidParent(sib))?;
            let prev_key = view.nodes[&sib].order_key.as_str();
            let next_key = siblings[pos + 1..]
                .iter()
                .map(|id| view.nodes[id].order_key.as_str())
                .find(|&k| k > prev_key);
            (Some(prev_key), next_key)
        }
    };

    Ok(fractional_between(prev, next, node_id))
}

fn fractional_between(prev: Option<&str>, next: Option<&str>, salt: Uuid) -> String {
    let prev_bytes = prev.unwrap_or("").as_bytes();
    let mut upper: Option<&[u8]> = next.map(str::as_bytes);
    let mut out = Vec::new();
    let mut i = 0usize;

    loop {
        let lo = prev_bytes
            .get(i)
            .copied()
            .map(digit_from_byte)
            .unwrap_or(0);
        let hi = match upper {
            None => 62,
            Some(u) => u.get(i).copied().map(digit_from_byte).unwrap_or(62),
        };

        if lo == hi {
            out.push(BASE62_ALPHABET[lo as usize]);
            i += 1;
        } else if lo + 1 == hi {
            out.push(BASE62_ALPHABET[lo as usize]);
            upper = None;
            i += 1;
        } else {
            let mid = (lo + hi) / 2;
            out.push(BASE62_ALPHABET[mid as usize]);
            break;
        }
    }

    // Append deterministic 2-digit non-'0'-terminated salt from node UUID to reduce concurrent equal-key collisions.
    let bytes = salt.as_bytes();
    let s1 = (bytes[0] % 62) as usize;
    let s2 = (bytes[1] % 61 + 1) as usize;
    out.push(BASE62_ALPHABET[s1]);
    out.push(BASE62_ALPHABET[s2]);

    String::from_utf8(out).expect("base62 alphabet is valid ASCII")
}

fn digit_from_byte(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'A'..=b'Z' => 10 + (b - b'A'),
        b'a'..=b'z' => 36 + (b - b'a'),
        _ => 0,
    }
}

fn get_field<'a>(
    doc: &'a AutoCommit,
    obj: &ObjId,
    key: &str,
    heads: Option<&[ChangeHash]>,
) -> Result<Option<(Value<'a>, ObjId)>, SpikeError> {
    Ok(match heads {
        Some(h) => doc.get_at(obj, key, h)?,
        None => doc.get(obj, key)?,
    })
}

fn map_keys(doc: &AutoCommit, obj: &ObjId, heads: Option<&[ChangeHash]>) -> Vec<String> {
    match heads {
        Some(h) => doc.keys_at(obj, h).collect(),
        None => doc.keys(obj).collect(),
    }
}

fn read_req_str(
    doc: &AutoCommit,
    obj: &ObjId,
    key: &str,
    heads: Option<&[ChangeHash]>,
) -> Result<String, SpikeError> {
    match get_field(doc, obj, key, heads)? {
        Some((val, _)) => val
            .as_str()
            .map(ToOwned::to_owned)
            .ok_or_else(|| SpikeError::CorruptDocument(format!("field {key} is not a string"))),
        None => Err(SpikeError::CorruptDocument(format!("missing field {key}"))),
    }
}

fn read_req_bool(
    doc: &AutoCommit,
    obj: &ObjId,
    key: &str,
    heads: Option<&[ChangeHash]>,
) -> Result<bool, SpikeError> {
    match get_field(doc, obj, key, heads)? {
        Some((val, _)) => val
            .as_bool()
            .ok_or_else(|| SpikeError::CorruptDocument(format!("field {key} is not a bool"))),
        None => Err(SpikeError::CorruptDocument(format!("missing field {key}"))),
    }
}

fn read_req_u64(
    doc: &AutoCommit,
    obj: &ObjId,
    key: &str,
    heads: Option<&[ChangeHash]>,
) -> Result<u64, SpikeError> {
    match get_field(doc, obj, key, heads)? {
        Some((val, _)) => val
            .as_u64()
            .ok_or_else(|| SpikeError::CorruptDocument(format!("field {key} is not a u64"))),
        None => Err(SpikeError::CorruptDocument(format!("missing field {key}"))),
    }
}

fn read_req_i64(
    doc: &AutoCommit,
    obj: &ObjId,
    key: &str,
    heads: Option<&[ChangeHash]>,
) -> Result<i64, SpikeError> {
    match get_field(doc, obj, key, heads)? {
        Some((val, _)) => val
            .as_i64()
            .ok_or_else(|| SpikeError::CorruptDocument(format!("field {key} is not an i64"))),
        None => Err(SpikeError::CorruptDocument(format!("missing field {key}"))),
    }
}

fn read_opt_parent(
    doc: &AutoCommit,
    obj: &ObjId,
    heads: Option<&[ChangeHash]>,
) -> Result<Option<NodeId>, SpikeError> {
    match get_field(doc, obj, "parent_id", heads)? {
        Some((val, _)) if val.is_null() => Ok(None),
        Some((val, _)) => {
            let s = val.as_str().ok_or_else(|| {
                SpikeError::CorruptDocument("parent_id is neither null nor string".to_owned())
            })?;
            let id = Uuid::parse_str(s).map_err(|e| {
                SpikeError::CorruptDocument(format!("invalid parent_id uuid {s}: {e}"))
            })?;
            Ok(Some(id))
        }
        None => Err(SpikeError::CorruptDocument("missing parent_id".to_owned())),
    }
}

fn read_heads_list(
    doc: &AutoCommit,
    cp_obj: &ObjId,
    key: &str,
    heads: Option<&[ChangeHash]>,
) -> Result<Vec<ChangeHash>, SpikeError> {
    let Some((Value::Object(ObjType::List), list_obj)) = get_field(doc, cp_obj, key, heads)?
    else {
        return Err(SpikeError::CorruptDocument(format!(
            "checkpoint field {key} is not a List"
        )));
    };
    let range = match heads {
        Some(h) => doc.list_range_at(&list_obj, .., h),
        None => doc.list_range(&list_obj, ..),
    };
    let mut out = Vec::new();
    for item in range {
        let val = item.value.into_value();
        let s = val
            .as_str()
            .ok_or_else(|| SpikeError::CorruptDocument(format!("{key} item is not string")))?;
        let hash = ChangeHash::from_str(s).map_err(|e| {
            SpikeError::CorruptDocument(format!("invalid ChangeHash {s} in {key}: {e}"))
        })?;
        out.push(hash);
    }
    Ok(out)
}

fn read_raw_node(
    doc: &AutoCommit,
    key: &str,
    node_obj: &ObjId,
    heads: Option<&[ChangeHash]>,
) -> Result<RawNode, SpikeError> {
    let id = Uuid::parse_str(key)
        .map_err(|e| SpikeError::CorruptDocument(format!("invalid node uuid {key}: {e}")))?;
    let raw_parent_id = read_opt_parent(doc, node_obj, heads)?;
    let order_key = read_req_str(doc, node_obj, "order_key", heads)?;
    let title = read_req_str(doc, node_obj, "title", heads)?;
    let deleted = read_req_bool(doc, node_obj, "deleted", heads)?;
    let move_seq = read_req_u64(doc, node_obj, "move_seq", heads)?;
    let move_actor = read_req_str(doc, node_obj, "move_actor", heads)?;

    let body = match get_field(doc, node_obj, "body", heads)? {
        Some((Value::Object(ObjType::Text), body_obj)) => match heads {
            Some(h) => doc.text_at(&body_obj, h)?,
            None => doc.text(&body_obj)?,
        },
        _ => {
            return Err(SpikeError::CorruptDocument(format!(
                "node {id} missing Text body"
            )));
        }
    };

    Ok(RawNode {
        id,
        raw_parent_id,
        order_key,
        title,
        body,
        deleted,
        move_seq,
        move_actor,
    })
}
