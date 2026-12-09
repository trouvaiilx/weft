//! Per-document rationale checkpoints, actor directory lookup, normalization,
//! collision disambiguation, and honest attribution resolution (`FR-026`, `FR-028`, `NFR-007`).

use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use automerge::transaction::{CommitOptions, Transactable};
use automerge::{AutoCommit, ChangeHash, ObjId, ObjType, ReadDoc, Value};
use uuid::Uuid;

use crate::error::WeftError;
use crate::projection::{
    crdt_err, ensure_root_map, get_field, map_keys, read_req_i64, read_req_str, root_map_id,
    validate_heads, ACTORS_KEY, CHECKPOINTS_KEY,
};
use crate::types::{CheckpointId, CheckpointRecord, ContributorInfo};

/// Records an explicit rationale checkpoint under root `checkpoints` (`FR-026`, `ADR-0004`).
///
/// Rejects blank/whitespace-only notes before committing or mutating CRDT state.
/// Flushes pending edits into a separate commit first, then commits the checkpoint
/// using `CommitOptions::with_time(created_at_ms / 1000)` while preserving exact `created_at_ms`.
pub(crate) fn add_rationale_checkpoint_impl(
    doc: &mut AutoCommit,
    start_heads: &[ChangeHash],
    end_heads: &[ChangeHash],
    note: String,
    created_at_ms: i64,
) -> Result<CheckpointId, WeftError> {
    let trimmed = note.trim();
    if trimmed.is_empty() {
        return Err(WeftError::EmptyRationaleNote);
    }

    validate_heads(doc, start_heads)?;
    validate_heads(doc, end_heads)?;

    // Flush any uncommitted node operations before recording the checkpoint entry so
    // checkpoint metadata commits cleanly on its own (`ADR-0004` §3).
    doc.commit();

    let cp_id = CheckpointId::new();
    let actor_hex = doc.get_actor().to_hex_string();
    let cps_obj = ensure_root_map(doc, CHECKPOINTS_KEY)?;
    let cp_obj = doc
        .put_object(&cps_obj, cp_id.to_string(), ObjType::Map)
        .map_err(crdt_err)?;

    doc.put(&cp_obj, "author_actor", actor_hex)
        .map_err(crdt_err)?;

    let start_list = doc
        .put_object(&cp_obj, "start_heads", ObjType::List)
        .map_err(crdt_err)?;
    for (idx, hash) in start_heads.iter().enumerate() {
        doc.insert(&start_list, idx, hash.to_string())
            .map_err(crdt_err)?;
    }

    let end_list = doc
        .put_object(&cp_obj, "end_heads", ObjType::List)
        .map_err(crdt_err)?;
    for (idx, hash) in end_heads.iter().enumerate() {
        doc.insert(&end_list, idx, hash.to_string())
            .map_err(crdt_err)?;
    }

    doc.put(&cp_obj, "note", trimmed).map_err(crdt_err)?;
    doc.put(&cp_obj, "created_at_ms", created_at_ms)
        .map_err(crdt_err)?;

    doc.commit_with(CommitOptions::default().with_time(created_at_ms / 1000));
    Ok(cp_id)
}

/// Reads persisted `CheckpointRecord` entries at `at_heads` (or latest if `None`) via `&AutoCommit`.
pub(crate) fn get_checkpoints_impl(
    doc: &AutoCommit,
    at_heads: Option<&[ChangeHash]>,
) -> Result<Vec<CheckpointRecord>, WeftError> {
    if let Some(heads) = at_heads {
        validate_heads(doc, heads)?;
    }

    let Some(cps_obj) = root_map_id(doc, CHECKPOINTS_KEY, at_heads)? else {
        return Ok(Vec::new());
    };

    let mut records = Vec::new();
    for key in map_keys(doc, &cps_obj, at_heads) {
        let Some((Value::Object(ObjType::Map), cp_obj)) = get_field(doc, &cps_obj, &key, at_heads)?
        else {
            continue;
        };
        let uuid = Uuid::parse_str(&key)
            .map_err(|e| WeftError::CrdtError(format!("invalid checkpoint uuid {key}: {e}")))?;
        let id = CheckpointId(uuid);
        let author_actor = read_req_str(doc, &cp_obj, "author_actor", at_heads)?;
        let start_heads = read_heads_list(doc, &cp_obj, "start_heads", at_heads)?;
        let end_heads = read_heads_list(doc, &cp_obj, "end_heads", at_heads)?;
        let note = read_req_str(doc, &cp_obj, "note", at_heads)?;
        let created_at_ms = read_req_i64(doc, &cp_obj, "created_at_ms", at_heads)?;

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

/// Normalizes a `display_name` for duplicate collision detection (`Identity-and-Attribution` §3.1):
/// trims Unicode whitespace, collapses internal Unicode whitespace runs to `' '`, and applies Unicode `to_lowercase()`.
pub(crate) fn normalize_collision_key(display_name: &str) -> String {
    display_name
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Resolved per-document actor directory snapshot supporting collision-free `short_id`s
/// and honest `"Unknown actor (<short-id>)"` fallback (`FR-028`, `NFR-007`).
#[derive(Debug, Clone)]
pub(crate) struct ActorDirectory {
    /// Trimmed non-empty display names keyed by lowercase `actor_id_hex`.
    profiles: BTreeMap<String, String>,
    /// Counts of normalized collision keys across all valid entries in `actors`.
    collision_counts: BTreeMap<String, usize>,
    /// Deterministic collision-free short prefix per known/observed `actor_id_hex`.
    short_ids: BTreeMap<String, String>,
}

impl ActorDirectory {
    /// Materializes `root.actors` at `at_heads` (pure `&AutoCommit` read) before any `&mut` DAG queries.
    pub(crate) fn read_profiles(
        doc: &AutoCommit,
        at_heads: Option<&[ChangeHash]>,
    ) -> Result<BTreeMap<String, String>, WeftError> {
        let Some(actors_obj) = root_map_id(doc, ACTORS_KEY, at_heads)? else {
            return Ok(BTreeMap::new());
        };

        let mut profiles = BTreeMap::new();
        for key in map_keys(doc, &actors_obj, at_heads) {
            let Some((Value::Object(ObjType::Map), actor_obj)) =
                get_field(doc, &actors_obj, &key, at_heads)?
            else {
                continue;
            };
            if let Some((val, _)) = get_field(doc, &actor_obj, "display_name", at_heads)? {
                if let Some(raw_name) = val.as_str() {
                    let trimmed = raw_name.trim();
                    if !trimmed.is_empty() {
                        profiles.insert(key.to_ascii_lowercase(), trimmed.to_string());
                    }
                }
            }
        }
        Ok(profiles)
    }

    /// Constructs an `ActorDirectory` combining `root.actors` profiles with all observed `actor_id_hex` values.
    pub(crate) fn build(
        profiles: BTreeMap<String, String>,
        extra_actor_hexes: &BTreeSet<String>,
    ) -> Self {
        let mut collision_counts: BTreeMap<String, usize> = BTreeMap::new();
        for trimmed in profiles.values() {
            let key = normalize_collision_key(trimmed);
            *collision_counts.entry(key).or_insert(0) += 1;
        }

        let mut all_actors: BTreeSet<String> = profiles.keys().cloned().collect();
        all_actors.extend(extra_actor_hexes.iter().cloned());
        let short_ids = derive_unique_short_ids(&all_actors);

        Self {
            profiles,
            collision_counts,
            short_ids,
        }
    }

    /// Resolves a single `actor_id_hex` into an honest `ContributorInfo`.
    pub(crate) fn resolve_one(
        &self,
        actor_id_hex: &str,
        latest_timestamp_ms: Option<i64>,
    ) -> ContributorInfo {
        let normalized_hex = actor_id_hex.to_ascii_lowercase();
        let short_id = self
            .short_ids
            .get(&normalized_hex)
            .cloned()
            .unwrap_or_else(|| prefix_hex(&normalized_hex, 6));

        match self.profiles.get(&normalized_hex) {
            Some(trimmed) if !trimmed.is_empty() => {
                let key = normalize_collision_key(trimmed);
                let count = self.collision_counts.get(&key).copied().unwrap_or(0);
                let display_label = if count > 1 {
                    format!("{trimmed} ({short_id})")
                } else {
                    trimmed.clone()
                };
                ContributorInfo {
                    actor_id_hex: normalized_hex,
                    short_id,
                    display_label,
                    is_unknown_actor: false,
                    latest_timestamp_ms,
                }
            }
            _ => ContributorInfo {
                actor_id_hex: normalized_hex,
                display_label: format!("Unknown actor ({short_id})"),
                short_id,
                is_unknown_actor: true,
                latest_timestamp_ms,
            },
        }
    }

    /// Resolves all contributing actors for a `DiffEntry`, sorted by `(display_label, actor_id_hex)`.
    pub(crate) fn resolve_many(
        &self,
        observed_actors: &BTreeMap<String, Option<i64>>,
    ) -> Vec<ContributorInfo> {
        let mut contributors: Vec<ContributorInfo> = observed_actors
            .iter()
            .map(|(hex, &ts)| self.resolve_one(hex, ts))
            .collect();
        contributors.sort_by(|a, b| {
            (a.display_label.as_str(), a.actor_id_hex.as_str())
                .cmp(&(b.display_label.as_str(), b.actor_id_hex.as_str()))
        });
        contributors
    }
}

fn derive_unique_short_ids(actors: &BTreeSet<String>) -> BTreeMap<String, String> {
    let mut lengths: BTreeMap<String, usize> = actors
        .iter()
        .map(|hex| (hex.clone(), hex.len().min(6)))
        .collect();

    loop {
        let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (hex, &len) in &lengths {
            let p = prefix_hex(hex, len);
            groups.entry(p).or_default().push(hex.clone());
        }

        let mut extended = false;
        for colliding in groups.into_values() {
            if colliding.len() > 1 {
                for hex in colliding {
                    let cur_len = lengths[&hex];
                    if cur_len < hex.len() {
                        lengths.insert(hex.clone(), (cur_len + 2).min(hex.len()));
                        extended = true;
                    }
                }
            }
        }

        if !extended {
            break;
        }
    }

    lengths
        .into_iter()
        .map(|(hex, len)| {
            let short = prefix_hex(&hex, len);
            (hex, short)
        })
        .collect()
}

fn prefix_hex(hex: &str, len: usize) -> String {
    hex.chars().take(len).collect()
}

fn read_heads_list(
    doc: &AutoCommit,
    cp_obj: &ObjId,
    key: &str,
    heads: Option<&[ChangeHash]>,
) -> Result<Vec<ChangeHash>, WeftError> {
    let Some((Value::Object(ObjType::List), list_obj)) = get_field(doc, cp_obj, key, heads)? else {
        return Err(WeftError::CrdtError(format!(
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
            .ok_or_else(|| WeftError::CrdtError(format!("{key} item is not string")))?;
        let hash = ChangeHash::from_str(s)
            .map_err(|e| WeftError::CrdtError(format!("invalid ChangeHash {s} in {key}: {e}")))?;
        out.push(hash);
    }
    Ok(out)
}
