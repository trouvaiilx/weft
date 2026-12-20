//! Pure `&self` deterministic 3-phase tree projection over Automerge snapshots (`ADR-0003`).

use std::collections::{BTreeMap, BTreeSet};

use automerge::transaction::Transactable;
use automerge::{AutoCommit, ChangeHash, ObjId, ObjType, ReadDoc, Value, ROOT};
use uuid::Uuid;

use crate::error::WeftError;
use crate::rich_text::read_body;
use crate::types::{
    BodyBlock, NodeId, ProjectedNode, ProjectedTree, ProjectionAnomaly, TombstoneRecord,
};

pub(crate) const NODES_KEY: &str = "nodes";
pub(crate) const ACTORS_KEY: &str = "actors";
pub(crate) const CHECKPOINTS_KEY: &str = "checkpoints";

#[derive(Debug, Clone)]
struct RawNode {
    id: NodeId,
    raw_parent_id: Option<NodeId>,
    order_key: String,
    title: String,
    body: String,
    body_blocks: Option<Vec<BodyBlock>>,
    deleted: bool,
    move_seq: u64,
    move_actor: String,
}

pub(crate) fn crdt_err(err: impl std::fmt::Display) -> WeftError {
    WeftError::CrdtError(err.to_string())
}

pub(crate) fn normalize_line_endings(input: &str) -> String {
    input.replace("\r\n", "\n")
}

pub(crate) fn current_epoch_ms() -> i64 {
    let dur = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(dur.as_millis()).unwrap_or(i64::MAX)
}

/// Verifies every `ChangeHash` in `heads` exists in `doc` before historical `ReadDoc::*_at` reads.
pub(crate) fn validate_heads(doc: &AutoCommit, heads: &[ChangeHash]) -> Result<(), WeftError> {
    for hash in heads {
        if doc.get_change_by_hash(hash).is_none() {
            return Err(WeftError::InvalidHeads {
                detail: format!("unknown ChangeHash {hash}"),
            });
        }
    }
    Ok(())
}

pub(crate) fn get_field<'a>(
    doc: &'a AutoCommit,
    obj: &ObjId,
    key: &str,
    heads: Option<&[ChangeHash]>,
) -> Result<Option<(Value<'a>, ObjId)>, WeftError> {
    match heads {
        Some(h) => doc.get_at(obj, key, h).map_err(crdt_err),
        None => doc.get(obj, key).map_err(crdt_err),
    }
}

pub(crate) fn map_keys(doc: &AutoCommit, obj: &ObjId, heads: Option<&[ChangeHash]>) -> Vec<String> {
    match heads {
        Some(h) => doc.keys_at(obj, h).collect(),
        None => doc.keys(obj).collect(),
    }
}

pub(crate) fn root_map_id(
    doc: &AutoCommit,
    key: &str,
    heads: Option<&[ChangeHash]>,
) -> Result<Option<ObjId>, WeftError> {
    match get_field(doc, &ROOT, key, heads)? {
        Some((Value::Object(ObjType::Map), id)) => Ok(Some(id)),
        Some(_) => Err(WeftError::CrdtError(format!(
            "root.{key} is not an Automerge Map"
        ))),
        None => Ok(None),
    }
}

pub(crate) fn ensure_root_map(doc: &mut AutoCommit, key: &str) -> Result<ObjId, WeftError> {
    if let Some((Value::Object(ObjType::Map), id)) = doc.get(ROOT, key).map_err(crdt_err)? {
        return Ok(id);
    }
    doc.put_object(ROOT, key, ObjType::Map).map_err(crdt_err)
}

/// Materializes a cycle-free, child-rescued `ProjectedTree` purely via `&AutoCommit`.
pub(crate) fn project_snapshot(
    doc: &AutoCommit,
    last_committed_heads: &[ChangeHash],
    at_heads: Option<&[ChangeHash]>,
) -> Result<ProjectedTree, WeftError> {
    if let Some(heads) = at_heads {
        validate_heads(doc, heads)?;
    }

    let heads_hex = match at_heads {
        Some(h) => h.iter().map(ToString::to_string).collect(),
        None => last_committed_heads
            .iter()
            .map(ToString::to_string)
            .collect(),
    };
    let has_uncommitted_ops = at_heads.is_none() && doc.pending_ops() > 0;

    let Some(nodes_obj) = root_map_id(doc, NODES_KEY, at_heads)? else {
        return Ok(ProjectedTree {
            heads: heads_hex,
            has_uncommitted_ops,
            roots: Vec::new(),
            nodes: BTreeMap::new(),
            tombstones: BTreeMap::new(),
            anomalies: Vec::new(),
        });
    };

    let mut raw_parents: BTreeMap<NodeId, Option<NodeId>> = BTreeMap::new();
    let mut live_raw: BTreeMap<NodeId, RawNode> = BTreeMap::new();
    let mut tombstones: BTreeMap<NodeId, TombstoneRecord> = BTreeMap::new();

    for key in map_keys(doc, &nodes_obj, at_heads) {
        let Some((Value::Object(ObjType::Map), node_obj)) =
            get_field(doc, &nodes_obj, &key, at_heads)?
        else {
            continue;
        };
        let raw = read_raw_node(doc, &key, &node_obj, at_heads)?;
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

    // Phase A: Ancestor rescue for tombstoned, missing, or self-loop parents (`FR-023`).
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

    // Phase B: Total-order cycle breaking descending by `(move_seq, move_actor, NodeId)` (`FR-022`).
    let mut priority_order: Vec<NodeId> = live_raw.keys().copied().collect();
    priority_order.sort_by(|a, b| {
        let na = &live_raw[a];
        let nb = &live_raw[b];
        (nb.move_seq, nb.move_actor.as_str(), *b).cmp(&(na.move_seq, na.move_actor.as_str(), *a))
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

    // Phase C: Materialize roots and deterministic `(order_key, NodeId)` sibling lists (`ADR-0002`).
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
                body_blocks: raw.body_blocks,
                children,
                rescued: rescued_flag[&id],
                cycle_broken: cycle_broken_flag[&id],
            },
        );
    }

    Ok(ProjectedTree {
        heads: heads_hex,
        has_uncommitted_ops,
        roots,
        nodes,
        tombstones,
        anomalies,
    })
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

pub(crate) fn read_req_str(
    doc: &AutoCommit,
    obj: &ObjId,
    key: &str,
    heads: Option<&[ChangeHash]>,
) -> Result<String, WeftError> {
    match get_field(doc, obj, key, heads)? {
        Some((val, _)) => val
            .as_str()
            .map(ToOwned::to_owned)
            .ok_or_else(|| WeftError::CrdtError(format!("field {key} is not a string"))),
        None => Err(WeftError::CrdtError(format!("missing field {key}"))),
    }
}

pub(crate) fn read_req_i64(
    doc: &AutoCommit,
    obj: &ObjId,
    key: &str,
    heads: Option<&[ChangeHash]>,
) -> Result<i64, WeftError> {
    match get_field(doc, obj, key, heads)? {
        Some((val, _)) => val
            .as_i64()
            .ok_or_else(|| WeftError::CrdtError(format!("field {key} is not an i64"))),
        None => Err(WeftError::CrdtError(format!("missing field {key}"))),
    }
}

fn read_req_bool(
    doc: &AutoCommit,
    obj: &ObjId,
    key: &str,
    heads: Option<&[ChangeHash]>,
) -> Result<bool, WeftError> {
    match get_field(doc, obj, key, heads)? {
        Some((val, _)) => val
            .as_bool()
            .ok_or_else(|| WeftError::CrdtError(format!("field {key} is not a bool"))),
        None => Err(WeftError::CrdtError(format!("missing field {key}"))),
    }
}

fn read_req_u64(
    doc: &AutoCommit,
    obj: &ObjId,
    key: &str,
    heads: Option<&[ChangeHash]>,
) -> Result<u64, WeftError> {
    match get_field(doc, obj, key, heads)? {
        Some((val, _)) => val
            .as_u64()
            .ok_or_else(|| WeftError::CrdtError(format!("field {key} is not a u64"))),
        None => Err(WeftError::CrdtError(format!("missing field {key}"))),
    }
}

fn read_opt_parent(
    doc: &AutoCommit,
    obj: &ObjId,
    heads: Option<&[ChangeHash]>,
) -> Result<Option<NodeId>, WeftError> {
    match get_field(doc, obj, "parent_id", heads)? {
        Some((val, _)) if val.is_null() => Ok(None),
        Some((val, _)) => {
            let s = val.as_str().ok_or_else(|| {
                WeftError::CrdtError("parent_id is neither null nor string".to_string())
            })?;
            let uuid = Uuid::parse_str(s)
                .map_err(|e| WeftError::CrdtError(format!("invalid parent_id uuid {s}: {e}")))?;
            Ok(Some(NodeId(uuid)))
        }
        None => Err(WeftError::CrdtError("missing field parent_id".to_string())),
    }
}

fn read_raw_node(
    doc: &AutoCommit,
    key: &str,
    node_obj: &ObjId,
    heads: Option<&[ChangeHash]>,
) -> Result<RawNode, WeftError> {
    let uuid = Uuid::parse_str(key)
        .map_err(|e| WeftError::CrdtError(format!("invalid node uuid {key}: {e}")))?;
    let id = NodeId(uuid);
    let raw_parent_id = read_opt_parent(doc, node_obj, heads)?;
    let order_key = read_req_str(doc, node_obj, "order_key", heads)?;
    let title = read_req_str(doc, node_obj, "title", heads)?;
    let deleted = read_req_bool(doc, node_obj, "deleted", heads)?;
    let move_seq = read_req_u64(doc, node_obj, "move_seq", heads)?;
    let move_actor = read_req_str(doc, node_obj, "move_actor", heads)?;

    let body = match get_field(doc, node_obj, "body", heads)? {
        Some((Value::Object(ObjType::Text), body_obj)) => read_body(doc, &body_obj, heads)?,
        _ => {
            return Err(WeftError::CrdtError(format!("node {id} missing Text body")));
        }
    };

    Ok(RawNode {
        id,
        raw_parent_id,
        order_key,
        title,
        body: body.plain,
        body_blocks: body.blocks,
        deleted,
        move_seq,
        move_actor,
    })
}
