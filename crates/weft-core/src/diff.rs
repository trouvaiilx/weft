//! Causal history bounding (`changes_between`) and hybrid snapshot + DAG
//! semantic diff engine (`FR-025`, `FR-027`..`FR-030`, `ADR-0007`).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use automerge::legacy;
use automerge::{
    ActorId, AutoCommit, Change, ChangeHash, ObjId, ObjType, ReadDoc, ScalarValue, Value, ROOT,
};
use uuid::Uuid;

use crate::attribution::{get_checkpoints_impl, ActorDirectory};
use crate::clash;
use crate::error::WeftError;
use crate::projection::{
    crdt_err, get_field, normalize_line_endings, project_snapshot, root_map_id, validate_heads,
    NODES_KEY,
};
use crate::rich_text::{compare_bodies, first_chars, read_body, BodyChanges};
use crate::types::{
    CheckpointRecord, DiffDigest, DiffEntry, DocumentId, DocumentRenameEntry, ExcerptCut, NodeId,
    ProjectedTree, ProjectionAnomaly, RationaleStatus, SemanticFacet,
};

/// Root key of the document title (`root.title`, `FR-033`).
const DOC_TITLE_KEY: &str = "title";
const CONFLICT_CHECK_FIELDS: [&str; 4] = ["title", "parent_id", "order_key", "deleted"];
const MAX_EXCERPT_CHARS: usize = 160;
const EXCERPT_CONTEXT_CHARS: usize = 36;

/// Returns exact causal `Change` entries in `Ancestors(end_heads) \ Ancestors(start_heads)` (`ADR-0004`, `ADR-0007`).
pub(crate) fn changes_between_impl(
    doc: &mut AutoCommit,
    start_heads: &[ChangeHash],
    end_heads: &[ChangeHash],
) -> Result<Vec<Change>, WeftError> {
    validate_heads(doc, start_heads)?;
    validate_heads(doc, end_heads)?;

    // `get_changes(start_heads)` excludes `Ancestors(start_heads)` across the whole doc;
    // intersecting with `fork_at(end_heads)` bounds strictly to `Ancestors(end_heads)` even
    // when `start_heads` and `end_heads` sit on concurrent branches (`H_A || H_C`).
    let end_fork = doc.fork_at(end_heads).map_err(crdt_err)?;
    let filtered: Vec<Change> = doc
        .get_changes(start_heads)
        .into_iter()
        .filter(|c| end_fork.get_change_by_hash(&c.hash()).is_some())
        .collect();
    Ok(toposort_changes(filtered))
}

/// Computes a snapshot-locked hybrid semantic `DiffDigest` between `last_seen_heads` and `target_heads`.
pub(crate) fn compute_digest_impl(
    doc_id: DocumentId,
    doc: &mut AutoCommit,
    last_committed_heads: &mut Vec<ChangeHash>,
    last_seen_heads: &[ChangeHash],
    target_heads: &[ChangeHash],
    local_actor_ids: &[ActorId],
) -> Result<DiffDigest, WeftError> {
    validate_heads(doc, last_seen_heads)?;
    validate_heads(doc, target_heads)?;

    let from_heads: Vec<String> = last_seen_heads.iter().map(ToString::to_string).collect();
    let target_heads_hex: Vec<String> = target_heads.iter().map(ToString::to_string).collect();

    if same_head_set(last_seen_heads, target_heads) {
        return Ok(DiffDigest {
            doc_id,
            from_heads,
            target_heads: target_heads_hex,
            solo_local_nodes_excluded: 0,
            entries: Vec::new(),
            document_rename: None,
        });
    }

    // 1. Pure `&AutoCommit` snapshot reads prior to any `&mut AutoCommit` DAG calls.
    let t_before = project_snapshot(doc, last_committed_heads, Some(last_seen_heads))?;
    let t_after = project_snapshot(doc, last_committed_heads, Some(target_heads))?;
    let checkpoints_at_target = get_checkpoints_impl(doc, Some(target_heads))?;
    let actor_profiles = ActorDirectory::read_profiles(doc, Some(target_heads))?;
    let mut obj_index = ObjIndex::from_snapshots(doc, last_seen_heads, target_heads)?;

    let valid_checkpoints: Vec<CheckpointRecord> = checkpoints_at_target
        .into_iter()
        .filter(|cp| {
            validate_heads(doc, &cp.start_heads).is_ok()
                && validate_heads(doc, &cp.end_heads).is_ok()
        })
        .collect();

    // 2. Causal DAG delta `Ancestors(target_heads) \ Ancestors(last_seen_heads)`.
    let delta_changes = changes_between_impl(doc, last_seen_heads, target_heads)?;
    *last_committed_heads = doc.get_heads();

    // 3. Per-change operation inspection across `delta_changes`.
    let delta_inspection = inspect_delta_changes(&delta_changes, &mut obj_index);

    // 4. Match rationale checkpoints via `(start_heads..end_heads] ∩ Δ`.
    let matched_checkpoints = match_checkpoints(
        doc,
        last_committed_heads,
        &valid_checkpoints,
        &delta_inspection.delta_hashes,
        &delta_inspection.per_change_touched,
        &delta_inspection.title_change_hashes(),
    )?;

    // 5. Resolve actor directory across `actors` at `target_heads`, `Δ`, and checkpoints.
    let mut extra_actors = delta_inspection.delta_actor_hexes.clone();
    for cp in &valid_checkpoints {
        extra_actors.insert(cp.author_actor.to_ascii_lowercase());
    }
    let actor_dir = ActorDirectory::build(actor_profiles, &extra_actors);

    // 6. Gather candidate nodes from delta traces, snapshot diffs, and new anomalies.
    let candidates = collect_candidates(&t_before, &t_after, &delta_inspection.traces);
    let local_hex_set: HashSet<String> =
        local_actor_ids.iter().map(|a| a.to_hex_string()).collect();

    let mut clashes = if clash::can_exist(&delta_changes, target_heads) {
        clash::find(doc, last_seen_heads, target_heads, &obj_index, None)?
    } else {
        BTreeMap::new()
    };
    let mut entries = Vec::new();
    let mut solo_local_nodes_excluded = 0usize;

    for node_id in candidates {
        let trace = delta_inspection.traces.get(&node_id);
        let new_rescued = find_new_rescued(&t_before, &t_after, node_id);
        let new_cycle = find_new_cycle(&t_before, &t_after, node_id);

        let actors_for_node = collect_node_actors(
            node_id,
            trace,
            new_rescued.as_ref(),
            new_cycle.as_ref(),
            &t_after,
            &delta_inspection.traces,
        );

        let classification = classify_node_facets(
            doc,
            last_committed_heads,
            (last_seen_heads, target_heads),
            node_id,
            &t_before,
            &t_after,
            trace,
            &obj_index,
            new_rescued.as_ref(),
            new_cycle.as_ref(),
        )?;

        if classification.facets.is_empty() {
            continue;
        }

        // Solo local edit exclusion (`FR-025`).
        let has_remote_actor = actors_for_node
            .keys()
            .any(|hex| !local_hex_set.contains(hex));
        if !actors_for_node.is_empty() && !has_remote_actor {
            solo_local_nodes_excluded += 1;
            continue;
        }

        let contributors = actor_dir.resolve_many(&actors_for_node);
        let rationales = resolve_rationales(
            matched_checkpoints.by_node.get(&node_id).map(Vec::as_slice),
            &actors_for_node,
            &actor_dir,
        );

        let has_structural_anomaly = classification.facets.iter().any(|f| {
            matches!(
                f,
                SemanticFacet::Rescued { .. } | SemanticFacet::CycleResolved { .. }
            )
        });
        let is_compound_or_conflict = classification.facets.len() > 1
            || contributors.len() > 1
            || has_structural_anomaly
            || classification.has_lww_or_churn_conflict;

        let is_tombstoned = t_after.tombstones.contains_key(&node_id);
        let (display_title, current_path) = if is_tombstoned {
            let tomb = &t_after.tombstones[&node_id];
            (
                tomb.title.clone(),
                resolve_ancestor_path(tomb.last_parent_id, &t_after, Some(&t_before)),
            )
        } else {
            let node = &t_after.nodes[&node_id];
            (
                node.title.clone(),
                resolve_ancestor_path(node.parent_id, &t_after, None),
            )
        };

        entries.push(DiffEntry {
            node_id,
            display_title,
            is_tombstoned,
            current_path,
            facets: classification.facets,
            contributors,
            is_compound_or_conflict,
            rationales,
            clashes: clashes
                .remove(&node_id)
                .filter(|_| !is_tombstoned)
                .unwrap_or_default()
                .into_iter()
                .map(|clash| clash.describe(&actor_dir, &local_hex_set))
                .collect(),
        });
    }

    // 7. Document-level title change (`FR-033`, `ADR-0009` §2).
    let document_rename = classify_document_rename(
        doc,
        last_seen_heads,
        target_heads,
        &delta_inspection.title_writes,
        &local_hex_set,
        &actor_dir,
        &matched_checkpoints.document_title,
    )?;

    Ok(DiffDigest {
        doc_id,
        from_heads,
        target_heads: target_heads_hex,
        solo_local_nodes_excluded,
        entries,
        document_rename,
    })
}

/// Reads `root.title` at `heads`, or `None` when the document had no title yet.
fn read_root_title(doc: &AutoCommit, heads: &[ChangeHash]) -> Result<Option<String>, WeftError> {
    Ok(doc
        .get_at(ROOT, DOC_TITLE_KEY, heads)
        .map_err(crdt_err)?
        .and_then(|(val, _)| match val {
            Value::Scalar(s) => match s.as_ref() {
                ScalarValue::Str(text) => Some(text.to_string()),
                _ => None,
            },
            _ => None,
        }))
}

/// Builds the document-level rename entry from `root.title` writes in `Δ` (`ADR-0009` §2).
///
/// Reported when the title at `last_seen_heads` differs from the title at `target_heads`, or
/// when a write inside the window set a different title that did not survive (rename and
/// revert, or a concurrent write lost to last-writer-wins). Not reported when every title
/// write was made by a local actor (`FR-025`) or when the title did not exist at
/// `last_seen_heads` (document creation is not a rename).
fn classify_document_rename(
    doc: &AutoCommit,
    last_seen_heads: &[ChangeHash],
    target_heads: &[ChangeHash],
    title_writes: &[DocTitleWrite],
    local_hex_set: &HashSet<String>,
    actor_dir: &ActorDirectory,
    title_checkpoints: &[MatchedCheckpoint<'_>],
) -> Result<Option<DocumentRenameEntry>, WeftError> {
    if title_writes.is_empty() {
        return Ok(None);
    }
    let Some(before) = read_root_title(doc, last_seen_heads)? else {
        return Ok(None);
    };
    let after = read_root_title(doc, target_heads)?.unwrap_or_default();

    let mut actors: BTreeMap<String, Option<i64>> = BTreeMap::new();
    for write in title_writes {
        NodeDeltaTrace::record_actor(&mut actors, &write.actor_hex, write.ts_ms);
    }
    if !actors.keys().any(|hex| !local_hex_set.contains(hex)) {
        return Ok(None);
    }

    let (new_title, overridden) = if before != after {
        (after, false)
    } else if let Some(lost) = title_writes.iter().rev().find(|w| w.value != before) {
        (lost.value.clone(), true)
    } else {
        return Ok(None);
    };

    let concurrent_at_target = doc
        .get_all_at(ROOT, DOC_TITLE_KEY, target_heads)
        .map_err(crdt_err)?
        .len()
        > 1;

    Ok(Some(DocumentRenameEntry {
        old_title: before,
        new_title,
        contributors: actor_dir.resolve_many(&actors),
        is_conflict: overridden || concurrent_at_target || actors.len() > 1,
        rationales: resolve_rationales(Some(title_checkpoints), &actors, actor_dir),
    }))
}

fn same_head_set(a: &[ChangeHash], b: &[ChangeHash]) -> bool {
    a.iter().copied().collect::<BTreeSet<_>>() == b.iter().copied().collect::<BTreeSet<_>>()
}

/// Ensures changes appear in causal dependency order (parents before children).
fn toposort_changes(changes: Vec<Change>) -> Vec<Change> {
    let n = changes.len();
    if n <= 1 {
        return changes;
    }

    let hash_to_idx: HashMap<ChangeHash, usize> = changes
        .iter()
        .enumerate()
        .map(|(i, c)| (c.hash(), i))
        .collect();
    let mut indegree = vec![0usize; n];
    let mut dependents = vec![Vec::<usize>::new(); n];

    for (idx, change) in changes.iter().enumerate() {
        for dep in change.deps() {
            if let Some(&dep_idx) = hash_to_idx.get(dep) {
                if dep_idx != idx {
                    indegree[idx] += 1;
                    dependents[dep_idx].push(idx);
                }
            }
        }
    }

    let mut ready = BTreeSet::new();
    for (idx, &deg) in indegree.iter().enumerate() {
        if deg == 0 {
            ready.insert((changes[idx].hash(), idx));
        }
    }

    let mut order = Vec::with_capacity(n);
    while let Some((_, idx)) = ready.pop_first() {
        order.push(idx);
        for &dep_idx in &dependents[idx] {
            indegree[dep_idx] -= 1;
            if indegree[dep_idx] == 0 {
                ready.insert((changes[dep_idx].hash(), dep_idx));
            }
        }
    }

    if order.len() < n {
        // Fallback preserving original slice order if any unexpected cycle existed.
        return changes;
    }

    let mut slots: Vec<Option<Change>> = changes.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|idx| slots[idx].take())
        .collect()
}

/// The characters one change typed into a body and removed from it.
#[derive(Debug, Default)]
pub(crate) struct TextOps {
    pub typed: Vec<ObjId>,
    pub removed: Vec<ObjId>,
}

pub(crate) struct ObjIndex {
    nodes_objs: HashSet<legacy::ObjectId>,
    node_obj_to_id: HashMap<legacy::ObjectId, NodeId>,
    body_obj_to_id: HashMap<legacy::ObjectId, NodeId>,
    target_conflict_fields: BTreeMap<NodeId, BTreeSet<String>>,
}

impl ObjIndex {
    /// The characters a change typed and removed, by section. Formatting is not text.
    pub(crate) fn text_changed_by(&self, change: &Change) -> BTreeMap<NodeId, TextOps> {
        let change = change.decode();
        let mut changed: BTreeMap<NodeId, TextOps> = BTreeMap::new();
        for (index, op) in change.operations.iter().enumerate() {
            let Some(&node_id) = self.body_obj_to_id.get(&op.obj) else {
                continue;
            };
            if op.insert {
                if !matches!(
                    op.action,
                    legacy::OpType::MarkBegin(..) | legacy::OpType::MarkEnd(..)
                ) {
                    let id = change.start_op.get() + index as u64;
                    changed.entry(node_id).or_default().typed.push(ObjId::Id(
                        id,
                        change.actor_id.clone(),
                        0,
                    ));
                }
            } else if let (legacy::OpType::Delete, legacy::Key::Seq(legacy::ElementId::Id(id))) =
                (&op.action, &op.key)
            {
                let id = ObjId::Id(id.counter(), id.actor().clone(), 0);
                changed.entry(node_id).or_default().removed.push(id);
            }
        }
        changed
    }

    pub(crate) fn from_snapshots(
        doc: &AutoCommit,
        last_seen_heads: &[ChangeHash],
        target_heads: &[ChangeHash],
    ) -> Result<Self, WeftError> {
        let mut nodes_objs = HashSet::new();
        let mut node_obj_to_id = HashMap::new();
        let mut body_obj_to_id = HashMap::new();
        let mut target_conflict_fields: BTreeMap<NodeId, BTreeSet<String>> = BTreeMap::new();

        for (heads, is_target) in [(last_seen_heads, false), (target_heads, true)] {
            let root_nodes = doc.get_all_at(&ROOT, NODES_KEY, heads).map_err(crdt_err)?;
            for (val, nodes_exid) in root_nodes {
                if !matches!(val, Value::Object(ObjType::Map)) {
                    continue;
                }
                nodes_objs.insert(exid_to_legacy_obj(&nodes_exid));

                let keys: Vec<String> = doc.keys_at(&nodes_exid, heads).collect();
                for key in keys {
                    let Ok(uuid) = Uuid::parse_str(&key) else {
                        continue;
                    };
                    let node_id = NodeId(uuid);
                    let node_entries = doc
                        .get_all_at(&nodes_exid, key.as_str(), heads)
                        .map_err(crdt_err)?;
                    for (node_val, node_exid) in node_entries {
                        if !matches!(node_val, Value::Object(ObjType::Map)) {
                            continue;
                        }
                        node_obj_to_id.insert(exid_to_legacy_obj(&node_exid), node_id);

                        let body_entries = doc
                            .get_all_at(&node_exid, "body", heads)
                            .map_err(crdt_err)?;
                        for (body_val, body_exid) in body_entries {
                            if matches!(body_val, Value::Object(ObjType::Text)) {
                                body_obj_to_id.insert(exid_to_legacy_obj(&body_exid), node_id);
                                index_body_objects(
                                    doc,
                                    &body_exid,
                                    heads,
                                    node_id,
                                    &mut body_obj_to_id,
                                );
                            }
                        }

                        if is_target {
                            for field in CONFLICT_CHECK_FIELDS {
                                let vals =
                                    doc.get_all_at(&node_exid, field, heads).map_err(crdt_err)?;
                                if vals.len() > 1 {
                                    target_conflict_fields
                                        .entry(node_id)
                                        .or_default()
                                        .insert(field.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(Self {
            nodes_objs,
            node_obj_to_id,
            body_obj_to_id,
            target_conflict_fields,
        })
    }
}

/// Registers the objects inside a body `Text` (block markers and their `parents` and `attrs`),
/// so operations on them count as edits of that node's body (`ADR-0010` §5).
fn index_body_objects(
    doc: &AutoCommit,
    obj: &ObjId,
    heads: &[ChangeHash],
    node_id: NodeId,
    out: &mut HashMap<legacy::ObjectId, NodeId>,
) {
    let children: Vec<ObjId> = doc
        .values_at(obj, heads)
        .filter_map(|(value, id)| matches!(value, Value::Object(_)).then_some(id))
        .collect();
    for child in children {
        out.insert(exid_to_legacy_obj(&child), node_id);
        index_body_objects(doc, &child, heads, node_id, out);
    }
}

fn exid_to_legacy_obj(exid: &ObjId) -> legacy::ObjectId {
    match exid {
        ObjId::Root => legacy::ObjectId::Root,
        ObjId::Id(ctr, actor, _) => legacy::ObjectId::Id(legacy::OpId::new(*ctr, actor)),
    }
}

#[derive(Debug, Default)]
struct NodeDeltaTrace {
    created_in_change: Option<ChangeHash>,
    created_deleted: bool,
    initial_title: Option<String>,
    initial_parent: Option<Option<NodeId>>,
    subsequent_title_writes: Vec<String>,
    subsequent_body_touched: bool,
    had_explicit_move_or_reorder: bool,
    touched_fields: BTreeSet<String>,
    /// Maps lowercase `actor_id_hex` -> latest commit timestamp ms observed on this node in `Δ`.
    actors: BTreeMap<String, Option<i64>>,
    move_actors: BTreeMap<String, Option<i64>>,
    delete_actors: BTreeMap<String, Option<i64>>,
}

impl NodeDeltaTrace {
    fn record_actor(map: &mut BTreeMap<String, Option<i64>>, actor_hex: &str, ts_ms: Option<i64>) {
        let entry = map.entry(actor_hex.to_string()).or_insert(ts_ms);
        *entry = merge_opt_ts(*entry, ts_ms);
    }
}

fn merge_opt_ts(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.max(y)),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

/// One `root.title` write observed in `Δ`, in causal (toposorted) order.
struct DocTitleWrite {
    change: ChangeHash,
    actor_hex: String,
    ts_ms: Option<i64>,
    value: String,
}

struct DeltaInspection {
    delta_hashes: HashSet<ChangeHash>,
    delta_actor_hexes: BTreeSet<String>,
    traces: BTreeMap<NodeId, NodeDeltaTrace>,
    per_change_touched: HashMap<ChangeHash, (String, BTreeSet<NodeId>)>,
    title_writes: Vec<DocTitleWrite>,
}

impl DeltaInspection {
    fn title_change_hashes(&self) -> HashSet<ChangeHash> {
        self.title_writes.iter().map(|w| w.change).collect()
    }
}

fn inspect_delta_changes(delta_changes: &[Change], obj_index: &mut ObjIndex) -> DeltaInspection {
    let mut delta_hashes = HashSet::new();
    let mut delta_actor_hexes = BTreeSet::new();
    let mut traces: BTreeMap<NodeId, NodeDeltaTrace> = BTreeMap::new();
    let mut per_change_touched: HashMap<ChangeHash, (String, BTreeSet<NodeId>)> = HashMap::new();
    let mut title_writes = Vec::new();

    for change in delta_changes {
        let ch_hash = change.hash();
        delta_hashes.insert(ch_hash);

        let actor_hex = change.actor_id().to_hex_string();
        delta_actor_hexes.insert(actor_hex.clone());
        let ts_ms = (change.timestamp() > 0).then(|| change.timestamp().saturating_mul(1000));
        let expanded = change.decode();
        let mut touched_in_change = BTreeSet::new();

        for (op_idx, op) in expanded.operations.iter().enumerate() {
            let op_id =
                legacy::OpId::new(expanded.start_op.get() + op_idx as u64, &expanded.actor_id);

            if op.obj == legacy::ObjectId::Root {
                if let legacy::Key::Map(k) = &op.key {
                    if k.as_str() == NODES_KEY
                        && matches!(op.action, legacy::OpType::Make(ObjType::Map))
                    {
                        obj_index.nodes_objs.insert(legacy::ObjectId::Id(op_id));
                    } else if k.as_str() == DOC_TITLE_KEY {
                        if let Some(ScalarValue::Str(s)) = op.primitive_value() {
                            title_writes.push(DocTitleWrite {
                                change: ch_hash,
                                actor_hex: actor_hex.clone(),
                                ts_ms,
                                value: s.to_string(),
                            });
                        }
                    }
                }
                continue;
            }

            if obj_index.nodes_objs.contains(&op.obj) {
                if let legacy::Key::Map(k) = &op.key {
                    if let Ok(uuid) = Uuid::parse_str(k.as_str()) {
                        let node_id = NodeId(uuid);
                        if matches!(op.action, legacy::OpType::Make(ObjType::Map)) {
                            obj_index
                                .node_obj_to_id
                                .insert(legacy::ObjectId::Id(op_id), node_id);
                            let trace = traces.entry(node_id).or_default();
                            trace.created_in_change.get_or_insert(ch_hash);
                            NodeDeltaTrace::record_actor(&mut trace.actors, &actor_hex, ts_ms);
                            touched_in_change.insert(node_id);
                        }
                    }
                }
                continue;
            }

            if let Some(&node_id) = obj_index.node_obj_to_id.get(&op.obj) {
                // Saying that a clash is settled changes nothing to review.
                if matches!(&op.key, legacy::Key::Map(k) if k.starts_with(clash::SETTLED_PREFIX)) {
                    continue;
                }
                let trace = traces.entry(node_id).or_default();
                NodeDeltaTrace::record_actor(&mut trace.actors, &actor_hex, ts_ms);
                touched_in_change.insert(node_id);
                let is_creation_commit = trace.created_in_change == Some(ch_hash);

                if let legacy::Key::Map(k) = &op.key {
                    let field = k.as_str();
                    trace.touched_fields.insert(field.to_string());
                    match field {
                        "body" => {
                            if matches!(op.action, legacy::OpType::Make(ObjType::Text)) {
                                obj_index
                                    .body_obj_to_id
                                    .insert(legacy::ObjectId::Id(op_id), node_id);
                            }
                        }
                        "title" => {
                            if let Some(ScalarValue::Str(s)) = op.primitive_value() {
                                if is_creation_commit {
                                    trace.initial_title = Some(s.to_string());
                                } else {
                                    trace.subsequent_title_writes.push(s.to_string());
                                }
                            }
                        }
                        "parent_id" => {
                            let parsed = match op.primitive_value() {
                                Some(ScalarValue::Null) => Some(None),
                                Some(ScalarValue::Str(s)) => {
                                    Uuid::parse_str(&s).ok().map(|u| Some(NodeId(u)))
                                }
                                _ => None,
                            };
                            if is_creation_commit {
                                if let Some(p) = parsed {
                                    trace.initial_parent = Some(p);
                                }
                            } else {
                                trace.had_explicit_move_or_reorder = true;
                                NodeDeltaTrace::record_actor(
                                    &mut trace.move_actors,
                                    &actor_hex,
                                    ts_ms,
                                );
                            }
                        }
                        "order_key" => {
                            if !is_creation_commit {
                                trace.had_explicit_move_or_reorder = true;
                                NodeDeltaTrace::record_actor(
                                    &mut trace.move_actors,
                                    &actor_hex,
                                    ts_ms,
                                );
                            }
                        }
                        "move_seq" | "move_actor" => {
                            if !is_creation_commit {
                                NodeDeltaTrace::record_actor(
                                    &mut trace.move_actors,
                                    &actor_hex,
                                    ts_ms,
                                );
                            }
                        }
                        "deleted" => {
                            if let Some(ScalarValue::Boolean(deleted_val)) = op.primitive_value() {
                                if is_creation_commit {
                                    trace.created_deleted = deleted_val;
                                }
                                if deleted_val {
                                    NodeDeltaTrace::record_actor(
                                        &mut trace.delete_actors,
                                        &actor_hex,
                                        ts_ms,
                                    );
                                }
                            }
                        }
                        _ => {}
                    }
                }
                continue;
            }

            if let Some(&node_id) = obj_index.body_obj_to_id.get(&op.obj) {
                if matches!(op.action, legacy::OpType::Make(_)) {
                    // A block marker, or its `parents` / `attrs`, created inside the body.
                    obj_index
                        .body_obj_to_id
                        .insert(legacy::ObjectId::Id(op_id), node_id);
                }
                let trace = traces.entry(node_id).or_default();
                NodeDeltaTrace::record_actor(&mut trace.actors, &actor_hex, ts_ms);
                touched_in_change.insert(node_id);
                if trace.created_in_change != Some(ch_hash) {
                    trace.subsequent_body_touched = true;
                }
            }
        }

        per_change_touched.insert(ch_hash, (actor_hex, touched_in_change));
    }

    DeltaInspection {
        delta_hashes,
        delta_actor_hexes,
        traces,
        per_change_touched,
        title_writes,
    }
}

struct MatchedCheckpoint<'a> {
    record: &'a CheckpointRecord,
    author_ts_ms: Option<i64>,
}

/// Rationale checkpoints matched to the nodes, and to the document title, whose changes they cover.
struct MatchedCheckpoints<'a> {
    by_node: BTreeMap<NodeId, Vec<MatchedCheckpoint<'a>>>,
    document_title: Vec<MatchedCheckpoint<'a>>,
}

fn match_checkpoints<'a>(
    doc: &mut AutoCommit,
    last_committed_heads: &mut Vec<ChangeHash>,
    checkpoints: &'a [CheckpointRecord],
    delta_hashes: &HashSet<ChangeHash>,
    per_change_touched: &HashMap<ChangeHash, (String, BTreeSet<NodeId>)>,
    title_change_hashes: &HashSet<ChangeHash>,
) -> Result<MatchedCheckpoints<'a>, WeftError> {
    let mut matched: BTreeMap<NodeId, Vec<MatchedCheckpoint<'a>>> = BTreeMap::new();
    let mut document_title = Vec::new();

    for cp in checkpoints {
        let cp_changes = changes_between_impl(doc, &cp.start_heads, &cp.end_heads)?;
        *last_committed_heads = doc.get_heads();

        let cp_author = cp.author_actor.to_ascii_lowercase();
        let mut node_ts: BTreeMap<NodeId, Option<i64>> = BTreeMap::new();
        let mut title_ts: Option<Option<i64>> = None;

        for change in cp_changes {
            let hash = change.hash();
            if !delta_hashes.contains(&hash) {
                continue;
            }
            let Some((change_actor, touched_nodes)) = per_change_touched.get(&hash) else {
                continue;
            };
            if *change_actor != cp_author {
                continue;
            }
            let ts_ms = (change.timestamp() > 0).then(|| change.timestamp().saturating_mul(1000));
            for &node_id in touched_nodes {
                let entry = node_ts.entry(node_id).or_insert(ts_ms);
                *entry = merge_opt_ts(*entry, ts_ms);
            }
            if title_change_hashes.contains(&hash) {
                title_ts = Some(merge_opt_ts(title_ts.flatten(), ts_ms));
            }
        }

        for (node_id, ts_ms) in node_ts {
            matched.entry(node_id).or_default().push(MatchedCheckpoint {
                record: cp,
                author_ts_ms: ts_ms,
            });
        }
        if let Some(ts_ms) = title_ts {
            document_title.push(MatchedCheckpoint {
                record: cp,
                author_ts_ms: ts_ms,
            });
        }
    }

    Ok(MatchedCheckpoints {
        by_node: matched,
        document_title,
    })
}

fn collect_candidates(
    t_before: &ProjectedTree,
    t_after: &ProjectedTree,
    traces: &BTreeMap<NodeId, NodeDeltaTrace>,
) -> BTreeSet<NodeId> {
    let mut candidates: BTreeSet<NodeId> = traces.keys().copied().collect();

    let all_ids: BTreeSet<NodeId> = t_before
        .nodes
        .keys()
        .chain(t_before.tombstones.keys())
        .chain(t_after.nodes.keys())
        .chain(t_after.tombstones.keys())
        .copied()
        .collect();

    for id in all_ids {
        if node_snapshot_differs(t_before, t_after, id) {
            candidates.insert(id);
        }
    }

    for anomaly in &t_after.anomalies {
        if !t_before.anomalies.contains(anomaly) {
            match anomaly {
                ProjectionAnomaly::CycleBroken { node_id, .. } => {
                    candidates.insert(*node_id);
                }
                ProjectionAnomaly::ChildRescued { child_id, .. } => {
                    candidates.insert(*child_id);
                }
            }
        }
    }

    candidates
}

fn node_snapshot_differs(t_before: &ProjectedTree, t_after: &ProjectedTree, id: NodeId) -> bool {
    match (
        t_before.nodes.get(&id),
        t_before.tombstones.get(&id),
        t_after.nodes.get(&id),
        t_after.tombstones.get(&id),
    ) {
        (Some(b), None, Some(a), None) => {
            b.parent_id != a.parent_id
                || b.raw_parent_id != a.raw_parent_id
                || b.order_key != a.order_key
                || b.title != a.title
                || b.body != a.body
                || b.rescued != a.rescued
                || b.cycle_broken != a.cycle_broken
        }
        (None, Some(b), None, Some(a)) => {
            b.last_parent_id != a.last_parent_id || b.title != a.title || b.body != a.body
        }
        (None, None, None, None) => false,
        _ => true,
    }
}

#[derive(Debug, Clone)]
struct RescuedInfo {
    deleted_parent_id: NodeId,
    rescued_parent_id: Option<NodeId>,
}

#[derive(Debug, Clone)]
struct CycleInfo {
    broken_parent_id: NodeId,
    reassigned_parent_id: Option<NodeId>,
}

fn find_new_rescued(
    t_before: &ProjectedTree,
    t_after: &ProjectedTree,
    node_id: NodeId,
) -> Option<RescuedInfo> {
    t_after.anomalies.iter().find_map(|a| {
        if t_before.anomalies.contains(a) {
            return None;
        }
        match a {
            ProjectionAnomaly::ChildRescued {
                child_id,
                deleted_parent_id,
                rescued_parent_id,
            } if *child_id == node_id => Some(RescuedInfo {
                deleted_parent_id: *deleted_parent_id,
                rescued_parent_id: *rescued_parent_id,
            }),
            _ => None,
        }
    })
}

fn find_new_cycle(
    t_before: &ProjectedTree,
    t_after: &ProjectedTree,
    node_id: NodeId,
) -> Option<CycleInfo> {
    t_after.anomalies.iter().find_map(|a| {
        if t_before.anomalies.contains(a) {
            return None;
        }
        match a {
            ProjectionAnomaly::CycleBroken {
                node_id: broken_id,
                broken_parent_id,
                reassigned_parent_id,
            } if *broken_id == node_id => Some(CycleInfo {
                broken_parent_id: *broken_parent_id,
                reassigned_parent_id: *reassigned_parent_id,
            }),
            _ => None,
        }
    })
}

fn collect_node_actors(
    node_id: NodeId,
    trace: Option<&NodeDeltaTrace>,
    new_rescued: Option<&RescuedInfo>,
    new_cycle: Option<&CycleInfo>,
    t_after: &ProjectedTree,
    traces: &BTreeMap<NodeId, NodeDeltaTrace>,
) -> BTreeMap<String, Option<i64>> {
    let mut actors: BTreeMap<String, Option<i64>> = BTreeMap::new();

    if let Some(tr) = trace {
        for (hex, &ts) in &tr.actors {
            NodeDeltaTrace::record_actor(&mut actors, hex, ts);
        }
    }

    // Include remote/local deleters along the tombstoned parent chain for `Rescued` (`ADR-0007` §3).
    if let Some(rescued) = new_rescued {
        let mut visited = BTreeSet::from([node_id]);
        let mut cur = Some(rescued.deleted_parent_id);
        while let Some(anc_id) = cur {
            if Some(anc_id) == rescued.rescued_parent_id || !visited.insert(anc_id) {
                break;
            }
            if let Some(anc_trace) = traces.get(&anc_id) {
                for (hex, &ts) in &anc_trace.delete_actors {
                    NodeDeltaTrace::record_actor(&mut actors, hex, ts);
                }
            }
            cur = t_after
                .tombstones
                .get(&anc_id)
                .and_then(|t| t.last_parent_id);
        }
    }

    // Walk the accepted `effective_parent` cycle path `[broken_parent_id, ..., node_id]`
    // so every cycle participant is attributed on the broken node (`ADR-0007` §3).
    if let Some(cycle) = new_cycle {
        let mut visited = BTreeSet::from([node_id]);
        let mut cur = Some(cycle.broken_parent_id);
        while let Some(peer_id) = cur {
            if !visited.insert(peer_id) {
                break;
            }
            if let Some(peer_trace) = traces.get(&peer_id) {
                for (hex, &ts) in &peer_trace.move_actors {
                    NodeDeltaTrace::record_actor(&mut actors, hex, ts);
                }
            }
            cur = t_after
                .nodes
                .get(&peer_id)
                .and_then(|n| n.parent_id)
                .or_else(|| {
                    t_after
                        .tombstones
                        .get(&peer_id)
                        .and_then(|t| t.last_parent_id)
                });
        }
    }

    actors
}

struct FacetClassification {
    facets: Vec<SemanticFacet>,
    has_lww_or_churn_conflict: bool,
}

#[allow(clippy::too_many_arguments)]
fn classify_node_facets(
    doc: &AutoCommit,
    last_committed_heads: &[ChangeHash],
    (last_seen_heads, target_heads): (&[ChangeHash], &[ChangeHash]),
    node_id: NodeId,
    t_before: &ProjectedTree,
    t_after: &ProjectedTree,
    trace: Option<&NodeDeltaTrace>,
    obj_index: &ObjIndex,
    new_rescued: Option<&RescuedInfo>,
    new_cycle: Option<&CycleInfo>,
) -> Result<FacetClassification, WeftError> {
    let mut facets = Vec::new();
    let mut has_lww_or_churn_conflict = false;

    let before_live = t_before.nodes.get(&node_id);
    let before_tomb = t_before.tombstones.get(&node_id);
    let after_live = t_after.nodes.get(&node_id);
    let after_tomb = t_after.tombstones.get(&node_id);

    let existed_before = before_live.is_some() || before_tomb.is_some();
    let exists_after = after_live.is_some() || after_tomb.is_some();
    if !exists_after {
        return Ok(FacetClassification {
            facets,
            has_lww_or_churn_conflict,
        });
    }

    let was_live_before = before_live.is_some();
    let is_tombstoned_after = after_tomb.is_some();
    let created_live_in_delta = !existed_before
        && trace.is_some_and(|t| t.created_in_change.is_some() && !t.created_deleted);

    let after_title = after_live
        .map(|n| n.title.as_str())
        .or_else(|| after_tomb.map(|t| t.title.as_str()))
        .unwrap_or_default();
    let after_body = normalize_line_endings(
        after_live
            .map(|n| n.body.as_str())
            .or_else(|| after_tomb.map(|t| t.body.as_str()))
            .unwrap_or_default(),
    );

    if let (Some(tr), Some(conflict_fields)) =
        (trace, obj_index.target_conflict_fields.get(&node_id))
    {
        if conflict_fields
            .iter()
            .any(|f| tr.touched_fields.contains(f))
        {
            has_lww_or_churn_conflict = true;
        }
    }

    // 1. Add
    if !existed_before && exists_after {
        facets.push(SemanticFacet::Add);
    }

    // 2. Delete
    if (was_live_before || created_live_in_delta) && is_tombstoned_after {
        facets.push(SemanticFacet::Delete);
    }

    // 3. Rename
    let title_touched_in_delta = trace.is_some_and(|t| t.touched_fields.contains("title"));
    let title_conflict = obj_index
        .target_conflict_fields
        .get(&node_id)
        .is_some_and(|s| s.contains("title"));

    if existed_before {
        let before_title = before_live
            .map(|n| n.title.as_str())
            .or_else(|| before_tomb.map(|t| t.title.as_str()))
            .unwrap_or_default();
        if before_title != after_title {
            facets.push(SemanticFacet::Rename {
                old_title: before_title.to_string(),
                new_title: after_title.to_string(),
            });
        } else if let Some(tr) = trace {
            if !tr.subsequent_title_writes.is_empty() || (title_touched_in_delta && title_conflict)
            {
                let concurrent_title = tr
                    .subsequent_title_writes
                    .iter()
                    .rev()
                    .find(|t| t.as_str() != before_title)
                    .cloned()
                    .unwrap_or_else(|| after_title.to_string());
                facets.push(SemanticFacet::Rename {
                    old_title: before_title.to_string(),
                    new_title: concurrent_title,
                });
                has_lww_or_churn_conflict = true;
            }
        }
    } else if let Some(tr) = trace {
        if let Some(t0) = &tr.initial_title {
            if t0.as_str() != after_title {
                facets.push(SemanticFacet::Rename {
                    old_title: t0.clone(),
                    new_title: after_title.to_string(),
                });
            } else if let Some(intermediate) = tr
                .subsequent_title_writes
                .iter()
                .rev()
                .find(|t| t.as_str() != t0.as_str())
            {
                facets.push(SemanticFacet::Rename {
                    old_title: t0.clone(),
                    new_title: intermediate.clone(),
                });
                has_lww_or_churn_conflict = true;
            }
        }
    }

    // 4. Edit (text, formatting, or both; `FR-006`, `FR-036`)
    let subsequent_body_touched = trace.is_some_and(|t| t.subsequent_body_touched);
    if subsequent_body_touched || existed_before {
        // Before the window: the body at `last_seen_heads`, or for a node created in the
        // window, its body as created.
        let creation_heads = trace.and_then(|t| t.created_in_change).map(|h| vec![h]);
        let before_heads = if existed_before {
            Some(last_seen_heads)
        } else {
            creation_heads.as_deref()
        };
        let before_body = match (existed_before, before_heads) {
            (true, _) => normalize_line_endings(
                before_live
                    .map(|n| n.body.as_str())
                    .or_else(|| before_tomb.map(|t| t.body.as_str()))
                    .unwrap_or_default(),
            ),
            (false, Some(heads)) => read_node_body_at(doc, node_id, heads)?,
            (false, None) => String::new(),
        };
        let changes = match before_heads {
            Some(heads) if subsequent_body_touched => {
                body_changes(doc, node_id, heads, target_heads)?
            }
            _ => BodyChanges::default(),
        };
        let text_changed = before_body != after_body;
        if text_changed || subsequent_body_touched {
            let ((before_excerpt, before_cut), (after_excerpt, after_cut)) = if text_changed {
                compute_edit_excerpts(&before_body, &after_body)
            } else {
                let excerpt = whole_or_start(&after_body);
                (excerpt.clone(), excerpt)
            };
            // Same text, formatted differently, is an edit. Neither changed means concurrent
            // edits that cancelled out, or an edit reverted.
            if !text_changed && !changes.formatting_changed {
                has_lww_or_churn_conflict = true;
            }
            facets.push(SemanticFacet::Edit {
                before_excerpt,
                after_excerpt,
                formatting_changed: changes.formatting_changed,
                before_cut,
                after_cut,
                format_changes: changes.format_changes,
                changed_ranges: changes.ranges,
                body_length: after_body.encode_utf16().count() as u32,
            });
        }
    }

    // 5. Move (cross-parent reparent, same-parent sibling reorder, or SC-E03 concurrent move+delete)
    let had_explicit_move = trace.is_some_and(|t| t.had_explicit_move_or_reorder);
    let has_new_anomaly = new_rescued.is_some() || new_cycle.is_some();

    let (projected_changed, raw_changed) = match (before_live, after_live) {
        (Some(b), Some(a)) => (
            b.parent_id != a.parent_id || b.order_key != a.order_key,
            b.raw_parent_id != a.raw_parent_id || b.order_key != a.order_key,
        ),
        _ => (false, false),
    };

    let move_triggered = if existed_before {
        if !is_tombstoned_after {
            had_explicit_move
                || (was_live_before && projected_changed && (!has_new_anomaly || raw_changed))
        } else {
            had_explicit_move
        }
    } else {
        had_explicit_move
    };

    if move_triggered {
        if existed_before && !is_tombstoned_after && !projected_changed && had_explicit_move {
            has_lww_or_churn_conflict = true;
        }

        let old_parent = if existed_before {
            before_live
                .map(|n| n.parent_id)
                .or_else(|| before_tomb.map(|t| t.last_parent_id))
                .flatten()
        } else {
            trace.and_then(|t| t.initial_parent).flatten()
        };

        let old_path = if existed_before {
            resolve_ancestor_path(old_parent, t_before, Some(t_after))
        } else if let (Some(pid), Some(ch_hash)) =
            (old_parent, trace.and_then(|t| t.created_in_change))
        {
            if t_before.nodes.contains_key(&pid) || t_before.tombstones.contains_key(&pid) {
                resolve_ancestor_path(Some(pid), t_before, Some(t_after))
            } else {
                let add_snap = project_snapshot(doc, last_committed_heads, Some(&[ch_hash]))?;
                resolve_ancestor_path(Some(pid), &add_snap, Some(t_after))
            }
        } else {
            Vec::new()
        };

        let new_parent = if is_tombstoned_after {
            after_tomb.and_then(|t| t.last_parent_id)
        } else {
            after_live.and_then(|n| n.parent_id)
        };
        let new_path = if is_tombstoned_after {
            resolve_ancestor_path(new_parent, t_after, Some(t_before))
        } else {
            resolve_ancestor_path(new_parent, t_after, None)
        };

        facets.push(SemanticFacet::Move {
            old_path,
            new_path,
            old_parent,
            new_parent,
        });
    }

    // 6. Rescued
    if let Some(rescued) = new_rescued {
        facets.push(SemanticFacet::Rescued {
            deleted_parent_id: rescued.deleted_parent_id,
            rescued_parent_id: rescued.rescued_parent_id,
        });
    }

    // 7. CycleResolved
    if let Some(cycle) = new_cycle {
        facets.push(SemanticFacet::CycleResolved {
            broken_parent_id: cycle.broken_parent_id,
            reassigned_parent_id: cycle.reassigned_parent_id,
        });
    }

    Ok(FacetClassification {
        facets,
        has_lww_or_churn_conflict,
    })
}

fn resolve_rationales(
    matches: Option<&[MatchedCheckpoint<'_>]>,
    actors_for_node: &BTreeMap<String, Option<i64>>,
    actor_dir: &ActorDirectory,
) -> Vec<RationaleStatus> {
    let Some(matches) = matches else {
        return vec![RationaleStatus::NotProvided];
    };

    let mut entries: Vec<RationaleStatus> = matches
        .iter()
        .map(|m| {
            let author_hex = m.record.author_actor.to_ascii_lowercase();
            let latest_ts = actors_for_node
                .get(&author_hex)
                .copied()
                .flatten()
                .or(m.author_ts_ms);
            RationaleStatus::Provided {
                checkpoint_id: m.record.id,
                note: m.record.note.clone(),
                author: actor_dir.resolve_one(&author_hex, latest_ts),
                created_at_ms: m.record.created_at_ms,
            }
        })
        .collect();

    entries.sort_by_key(|r| match r {
        RationaleStatus::Provided {
            created_at_ms,
            checkpoint_id,
            ..
        } => (*created_at_ms, *checkpoint_id),
        RationaleStatus::NotProvided => (i64::MAX, crate::types::CheckpointId(Uuid::nil())),
    });

    if entries.is_empty() {
        vec![RationaleStatus::NotProvided]
    } else {
        entries
    }
}

fn resolve_ancestor_path(
    start_parent: Option<NodeId>,
    primary: &ProjectedTree,
    fallback: Option<&ProjectedTree>,
) -> Vec<String> {
    let mut titles = Vec::new();
    let mut visited = BTreeSet::new();
    let mut cur = start_parent;

    while let Some(pid) = cur {
        if !visited.insert(pid) {
            break;
        }
        if let Some(node) = primary.nodes.get(&pid) {
            titles.push(node.title.clone());
            cur = node.parent_id;
        } else if let Some(tomb) = primary.tombstones.get(&pid) {
            titles.push(tomb.title.clone());
            cur = tomb.last_parent_id;
        } else if let Some(fb) = fallback {
            if let Some(node) = fb.nodes.get(&pid) {
                titles.push(node.title.clone());
                cur = node.parent_id;
            } else if let Some(tomb) = fb.tombstones.get(&pid) {
                titles.push(tomb.title.clone());
                cur = tomb.last_parent_id;
            } else {
                break;
            }
        } else {
            break;
        }
    }

    titles.reverse();
    titles
}

/// The node's own `Map` object at `heads`, if there was one then.
pub(crate) fn node_obj_at(
    doc: &AutoCommit,
    node_id: NodeId,
    heads: &[ChangeHash],
) -> Result<Option<ObjId>, WeftError> {
    let Some(nodes_obj) = root_map_id(doc, NODES_KEY, Some(heads))? else {
        return Ok(None);
    };
    match get_field(doc, &nodes_obj, &node_id.to_string(), Some(heads))? {
        Some((Value::Object(ObjType::Map), node_obj)) => Ok(Some(node_obj)),
        _ => Ok(None),
    }
}

/// The node's body `Text` object at `heads`, if the node had one then.
pub(crate) fn body_obj_at(
    doc: &AutoCommit,
    node_id: NodeId,
    heads: &[ChangeHash],
) -> Result<Option<ObjId>, WeftError> {
    let Some(node_obj) = node_obj_at(doc, node_id, heads)? else {
        return Ok(None);
    };
    match get_field(doc, &node_obj, "body", Some(heads))? {
        Some((Value::Object(ObjType::Text), body_obj)) => Ok(Some(body_obj)),
        _ => Ok(None),
    }
}

/// The node's body at `heads` as plain text (for a rich body, its plain projection).
fn read_node_body_at(
    doc: &AutoCommit,
    node_id: NodeId,
    heads: &[ChangeHash],
) -> Result<String, WeftError> {
    match body_obj_at(doc, node_id, heads)? {
        Some(body_obj) => Ok(normalize_line_endings(
            &read_body(doc, &body_obj, Some(heads))?.plain,
        )),
        None => Ok(String::new()),
    }
}

/// What changed in the node's body between the two heads: its text and its formatting
/// (`FR-036`, `ADR-0010` §5). A node with no body at one of them has nothing to compare.
fn body_changes(
    doc: &AutoCommit,
    node_id: NodeId,
    before_heads: &[ChangeHash],
    after_heads: &[ChangeHash],
) -> Result<BodyChanges, WeftError> {
    let (Some(before_obj), Some(after_obj)) = (
        body_obj_at(doc, node_id, before_heads)?,
        body_obj_at(doc, node_id, after_heads)?,
    ) else {
        return Ok(BodyChanges::default());
    };
    if let Some(changes) =
        compare_bodies(doc, (&before_obj, before_heads), (&after_obj, after_heads))?
    {
        return Ok(changes);
    }
    // Never expected: the elements did not line up with the spans. Compare the blocks when
    // the text is unchanged.
    let before = read_body(doc, &before_obj, Some(before_heads))?;
    let after = read_body(doc, &after_obj, Some(after_heads))?;
    Ok(BodyChanges {
        formatting_changed: before.plain == after.plain && before.blocks != after.blocks,
        ..BodyChanges::default()
    })
}

/// An excerpt, with `...` where text was left out, and which ends those are.
type Excerpt = (String, ExcerptCut);

/// The start of a text whose words did not change.
fn whole_or_start(text: &str) -> Excerpt {
    let (start, end) = first_chars(text, MAX_EXCERPT_CHARS);
    let more = if end { "..." } else { "" };
    (format!("{start}{more}"), ExcerptCut { start: false, end })
}

fn compute_edit_excerpts(before: &str, after: &str) -> (Excerpt, Excerpt) {
    let common_prefix_bytes = before
        .char_indices()
        .zip(after.chars())
        .take_while(|((_, bc), ac)| bc == ac)
        .map(|((idx, bc), _)| idx + bc.len_utf8())
        .last()
        .unwrap_or(0);

    let common_suffix_bytes = before[common_prefix_bytes..]
        .chars()
        .rev()
        .zip(after[common_prefix_bytes..].chars().rev())
        .take_while(|(bc, ac)| bc == ac)
        .map(|(bc, _)| bc.len_utf8())
        .sum::<usize>();

    let before_end = before.len() - common_suffix_bytes;
    let after_end = after.len() - common_suffix_bytes;

    (
        extract_bounded_span(before, common_prefix_bytes, before_end),
        extract_bounded_span(after, common_prefix_bytes, after_end),
    )
}

fn extract_bounded_span(text: &str, diff_start: usize, diff_end: usize) -> Excerpt {
    if text.chars().count() <= MAX_EXCERPT_CHARS {
        return (text.to_string(), ExcerptCut::default());
    }

    // Back up up to EXCERPT_CONTEXT_CHARS before `diff_start` (stopping at line start if closer).
    let mut ctx_start = diff_start;
    for (lead_chars, (idx, ch)) in text[..diff_start].char_indices().rev().enumerate() {
        if lead_chars >= EXCERPT_CONTEXT_CHARS {
            break;
        }
        ctx_start = idx;
        if ch == '\n' && lead_chars > 0 {
            // Start cleanly at the beginning of the preceding line or current line.
            ctx_start = idx + ch.len_utf8();
            break;
        }
    }

    // Ensure at least the changed span (up to MAX_EXCERPT_CHARS) plus trailing context fits.
    let min_end = diff_end.max(diff_start);
    let mut total_chars = text[ctx_start..min_end].chars().count();
    let mut ctx_end = min_end;

    if total_chars > MAX_EXCERPT_CHARS {
        ctx_end = advance_chars(text, ctx_start, MAX_EXCERPT_CHARS);
    } else {
        for (trail_chars, (rel_idx, ch)) in text[min_end..].char_indices().enumerate() {
            if total_chars >= MAX_EXCERPT_CHARS || trail_chars >= EXCERPT_CONTEXT_CHARS {
                break;
            }
            ctx_end = min_end + rel_idx + ch.len_utf8();
            total_chars += 1;
        }
    }

    let cut = ExcerptCut {
        start: ctx_start > 0,
        end: ctx_end < text.len(),
    };
    let mark = |cut| if cut { "..." } else { "" };
    let shown = &text[ctx_start..ctx_end];
    (format!("{}{shown}{}", mark(cut.start), mark(cut.end)), cut)
}

fn advance_chars(text: &str, start: usize, count: usize) -> usize {
    let mut end = start;
    for (i, (rel_idx, ch)) in text[start..].char_indices().enumerate() {
        if i >= count {
            break;
        }
        end = start + rel_idx + ch.len_utf8();
    }
    end
}
