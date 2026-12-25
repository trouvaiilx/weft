//! Automerge-backed `WeftDocument` wrapper for collaborative hierarchical documents.

use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};

use automerge::sync::SyncDoc;
use automerge::transaction::Transactable;
use automerge::{
    ActorId, AutoCommit, ChangeHash, ObjId, ObjType, ReadDoc, ScalarValue, Value, ROOT,
};

use crate::archive::{decode_weft_archive, encode_weft_archive};
use crate::attribution::{add_rationale_checkpoint_impl, get_checkpoints_impl};
use crate::body_merge::merge_body_blocks;
use crate::clash;
use crate::diff::{changes_between_impl, compute_digest_impl};
use crate::error::WeftError;
use crate::order_key::{fractional_between, fractional_keys_between};
use crate::projection::{
    crdt_err, current_epoch_ms, ensure_root_map, normalize_line_endings, project_snapshot,
    root_map_id, validate_heads, ACTORS_KEY, CHECKPOINTS_KEY, NODES_KEY,
};
use crate::rich_text::{normalize_blocks, plain_blocks, read_body, write_blocks, BodyContent};
use crate::traits::{DefaultRngJitter, JitterSource};
use crate::types::{
    BodyBlock, CheckpointId, CheckpointRecord, ClashChoice, DiffDigest, DocumentId, NodeId,
    ProjectedTree,
};

const TITLE_KEY: &str = "title";

/// In-memory Automerge-backed hierarchical document wrapper (`crates/weft-core`).
#[derive(Debug, Clone)]
pub struct WeftDocument {
    doc_id: DocumentId,
    doc: AutoCommit,
    /// Cached committed frontier updated on `create_document`, `open_document`, `empty_for_sync`,
    /// `flush_commit`, `heads`, `save`, `generate_sync_message`, and `receive_sync_message`,
    /// allowing `project_tree(&self, None)` to avoid calling `AutoCommit::get_heads(&mut self)`.
    last_committed_heads: Vec<ChangeHash>,
    /// The heads as they were last written to disk, by a save or to the change log; empty for a
    /// document never written. See [`Self::unsaved_changes`].
    saved_heads: Vec<ChangeHash>,
}

impl WeftDocument {
    /// Creates an empty `WeftDocument` initialized with root `title`, `nodes`, `actors`, and `checkpoints`.
    pub fn create_document(
        doc_id: DocumentId,
        actor_id: ActorId,
        title: &str,
    ) -> Result<Self, WeftError> {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(WeftError::InvalidOperation(
                "document title cannot be blank".into(),
            ));
        }

        let mut doc = AutoCommit::new().with_actor(actor_id);
        doc.put(ROOT, TITLE_KEY, trimmed).map_err(crdt_err)?;
        doc.put_object(ROOT, NODES_KEY, ObjType::Map)
            .map_err(crdt_err)?;
        doc.put_object(ROOT, ACTORS_KEY, ObjType::Map)
            .map_err(crdt_err)?;
        doc.put_object(ROOT, CHECKPOINTS_KEY, ObjType::Map)
            .map_err(crdt_err)?;
        doc.commit();

        let last_committed_heads = doc.get_heads();
        Ok(Self {
            doc_id,
            doc,
            last_committed_heads,
            saved_heads: Vec::new(),
        })
    }

    /// Creates an uninitialized empty replica ready to bootstrap root containers via `sync::State`.
    pub fn empty_for_sync(doc_id: DocumentId, local_actor: ActorId) -> Self {
        let mut doc = AutoCommit::new().with_actor(local_actor);
        let last_committed_heads = doc.get_heads();
        Self {
            doc_id,
            doc,
            last_committed_heads,
            saved_heads: Vec::new(),
        }
    }

    /// Loads a `WeftDocument` from persisted Automerge binary bytes.
    pub fn open_document(
        doc_id: DocumentId,
        bytes: &[u8],
        local_actor: ActorId,
    ) -> Result<Self, WeftError> {
        let (doc, last_committed_heads) = contain_panic(|| {
            let mut doc = AutoCommit::load(bytes)
                .map_err(crdt_err)?
                .with_actor(local_actor);
            let heads = doc.get_heads();
            Ok((doc, heads))
        })?;
        Ok(Self {
            doc_id,
            doc,
            saved_heads: last_committed_heads.clone(),
            last_committed_heads,
        })
    }

    /// Returns this document's identifier.
    pub fn doc_id(&self) -> DocumentId {
        self.doc_id
    }

    /// The actor that signs edits made to this replica.
    pub(crate) fn actor(&self) -> &ActorId {
        self.doc.get_actor()
    }

    /// Returns the lowercase hex encoding of this replica's `ActorId`.
    pub fn actor_id_hex(&self) -> String {
        self.doc.get_actor().to_hex_string()
    }

    /// Renames the document by writing `root.title` (`FR-033`, `ADR-0009`).
    ///
    /// Trims `new_title` and rejects a blank one like [`WeftDocument::create_document`].
    /// Writes nothing and returns `Ok(false)` when the trimmed title equals the current one;
    /// returns `Ok(true)` when a pending `root.title` operation was written.
    pub fn set_title(&mut self, new_title: &str) -> Result<bool, WeftError> {
        let trimmed = new_title.trim();
        if trimmed.is_empty() {
            return Err(WeftError::InvalidOperation(
                "document title cannot be blank".into(),
            ));
        }
        if self.title()? == trimmed {
            return Ok(false);
        }
        self.doc.put(ROOT, TITLE_KEY, trimmed).map_err(crdt_err)?;
        Ok(true)
    }

    /// Reads the document-level scalar `title` via `&self` `ReadDoc::get`.
    pub fn title(&self) -> Result<String, WeftError> {
        match self.doc.get(ROOT, TITLE_KEY).map_err(crdt_err)? {
            Some((val, _)) => val
                .as_str()
                .map(ToOwned::to_owned)
                .ok_or_else(|| WeftError::CrdtError("root.title is not a string".into())),
            None => Err(WeftError::CrdtError("missing root.title".into())),
        }
    }

    /// Inserts or updates `actors[local_actor_hex]` with a trimmed `display_name` while preserving `first_seen_ms`.
    pub fn upsert_actor(&mut self, display_name: &str, now_ms: i64) -> Result<(), WeftError> {
        let trimmed = display_name.trim();
        if trimmed.is_empty() {
            return Err(WeftError::InvalidOperation(
                "display_name cannot be blank".into(),
            ));
        }

        let actor_hex = self.actor_id_hex();
        let actors_obj = ensure_root_map(&mut self.doc, ACTORS_KEY)?;
        match self.doc.get(&actors_obj, &actor_hex).map_err(crdt_err)? {
            Some((Value::Object(ObjType::Map), actor_obj)) => {
                if self
                    .doc
                    .get(&actor_obj, "first_seen_ms")
                    .map_err(crdt_err)?
                    .and_then(|(v, _)| v.as_i64())
                    .is_none()
                {
                    self.doc
                        .put(&actor_obj, "first_seen_ms", now_ms)
                        .map_err(crdt_err)?;
                }
                self.doc
                    .put(&actor_obj, "display_name", trimmed)
                    .map_err(crdt_err)?;
                self.doc
                    .put(&actor_obj, "updated_at_ms", now_ms)
                    .map_err(crdt_err)?;
            }
            _ => {
                let actor_obj = self
                    .doc
                    .put_object(&actors_obj, &actor_hex, ObjType::Map)
                    .map_err(crdt_err)?;
                self.doc
                    .put(&actor_obj, "display_name", trimmed)
                    .map_err(crdt_err)?;
                self.doc
                    .put(&actor_obj, "first_seen_ms", now_ms)
                    .map_err(crdt_err)?;
                self.doc
                    .put(&actor_obj, "updated_at_ms", now_ms)
                    .map_err(crdt_err)?;
            }
        }
        Ok(())
    }

    /// Adds a new live node at document root (`parent_id = None`) or beneath a live parent.
    pub fn add_node(
        &mut self,
        parent_id: Option<NodeId>,
        title: String,
        initial_body: String,
        after_sibling: Option<NodeId>,
    ) -> Result<NodeId, WeftError> {
        self.add_node_with_jitter(
            parent_id,
            title,
            initial_body,
            after_sibling,
            &mut DefaultRngJitter,
        )
    }

    /// Adds a new live node using an explicit `JitterSource` for deterministic testing and evaluation.
    pub fn add_node_with_jitter(
        &mut self,
        parent_id: Option<NodeId>,
        title: String,
        initial_body: String,
        after_sibling: Option<NodeId>,
        jitter: &mut (impl JitterSource + ?Sized),
    ) -> Result<NodeId, WeftError> {
        let tree = self.project_tree(None)?;
        if let Some(pid) = parent_id {
            ensure_live_node(&tree, pid)?;
        }

        let siblings = siblings_for_parent(&tree, parent_id);
        let placement = plan_sibling_insertion(&tree, siblings, after_sibling, jitter)?;

        let new_id = NodeId::new();
        let next_seq = self.max_move_seq()? + 1;
        let actor_hex = self.actor_id_hex();
        let normalized_body = normalize_line_endings(&initial_body);

        let nodes_obj = ensure_root_map(&mut self.doc, NODES_KEY)?;
        self.apply_sibling_order_updates(&placement.sibling_updates)?;

        let node_obj = self
            .doc
            .put_object(&nodes_obj, new_id.to_string(), ObjType::Map)
            .map_err(crdt_err)?;

        put_parent_id(&mut self.doc, &node_obj, parent_id)?;
        self.doc
            .put(&node_obj, "order_key", placement.new_key)
            .map_err(crdt_err)?;
        self.doc.put(&node_obj, "title", title).map_err(crdt_err)?;
        let body_obj = self
            .doc
            .put_object(&node_obj, "body", ObjType::Text)
            .map_err(crdt_err)?;
        if !normalized_body.is_empty() {
            self.doc
                .splice_text(&body_obj, 0, 0, &normalized_body)
                .map_err(crdt_err)?;
        }
        self.doc
            .put(&node_obj, "deleted", false)
            .map_err(crdt_err)?;
        self.doc
            .put(&node_obj, "move_seq", next_seq)
            .map_err(crdt_err)?;
        self.doc
            .put(&node_obj, "move_actor", actor_hex)
            .map_err(crdt_err)?;

        Ok(new_id)
    }

    /// Replaces or splices plain-text characters in a live node's Automerge `Text` body.
    ///
    /// A rich body (one someone has formatted, `ADR-0010`) is refused with `InvalidOperation`,
    /// so a plain write never drops its formatting; use [`Self::edit_node_body_blocks`].
    pub fn edit_node_body(&mut self, node_id: NodeId, new_body: &str) -> Result<(), WeftError> {
        let tree = self.project_tree(None)?;
        ensure_live_node(&tree, node_id)?;
        let node = &tree.nodes[&node_id];
        if node.body_blocks.is_some() {
            return Err(WeftError::InvalidOperation(
                "node body has formatting; edit it as blocks".into(),
            ));
        }

        let normalized = normalize_line_endings(new_body);
        if node.body == normalized {
            return Ok(());
        }

        let body_obj = self.body_obj_id(node_id)?;
        self.doc
            .update_text(&body_obj, &normalized)
            .map_err(crdt_err)?;
        Ok(())
    }

    /// Writes a live node's body as a list of blocks (`FR-035`, `ADR-0010` §3).
    ///
    /// The blocks are validated first (types, heading levels, nesting depth, link targets);
    /// a violation is `InvalidOperation` and writes nothing. A plain body given plain content
    /// stays plain; the first formatted write turns it into a rich body. Content equal to the
    /// current body writes nothing.
    pub fn edit_node_body_blocks(
        &mut self,
        node_id: NodeId,
        blocks: &[BodyBlock],
    ) -> Result<(), WeftError> {
        let tree = self.project_tree(None)?;
        ensure_live_node(&tree, node_id)?;
        let normalized = normalize_blocks(blocks)?;
        let node = &tree.nodes[&node_id];
        let current = BodyContent {
            plain: node.body.clone(),
            blocks: node.body_blocks.clone(),
        };
        let body_obj = self.body_obj_id(node_id)?;
        write_blocks(&mut self.doc, &body_obj, &current, &normalized)?;
        Ok(())
    }

    /// Writes the editor's body for a live node without undoing changes it has not seen
    /// (Stage 6f, `FR-044`, `ADR-0011` §4).
    ///
    /// `base` is the body the editor's content started from. When the stored body still equals
    /// it, `blocks` is written exactly as [`Self::edit_node_body_blocks`] would. Otherwise a
    /// peer's change reached the document meanwhile, and the two edits are combined by
    /// [`merge_body_blocks`]; the combined body is written and returned so the editor can show
    /// it. Returns `None` when what was stored is `blocks` itself.
    pub fn edit_node_body_blocks_from(
        &mut self,
        node_id: NodeId,
        base: &[BodyBlock],
        blocks: &[BodyBlock],
    ) -> Result<Option<Vec<BodyBlock>>, WeftError> {
        let tree = self.project_tree(None)?;
        ensure_live_node(&tree, node_id)?;
        let new = normalize_blocks(blocks)?;
        let base = normalize_blocks(base)?;
        let node = &tree.nodes[&node_id];
        let current = BodyContent {
            plain: node.body.clone(),
            blocks: node.body_blocks.clone(),
        };
        let current_blocks = match &current.blocks {
            Some(blocks) => blocks.clone(),
            None => normalize_blocks(&plain_blocks(&current.plain))?,
        };
        let merged = merge_body_blocks(&base, &current_blocks, &new);
        let body_obj = self.body_obj_id(node_id)?;
        write_blocks(&mut self.doc, &body_obj, &current, &merged)?;
        Ok((merged != new).then_some(merged))
    }

    /// A stable Automerge cursor for a caret in a node's body (Stage 6f presence, `FR-040`).
    ///
    /// `plain_utf16` is an offset into the body's plain projection (block texts joined with
    /// `\n`) counted in UTF-16 code units, as the editor counts. The cursor names the character
    /// at that place, so a peer can find the same place after concurrent edits. `None` when the
    /// node or its body is missing.
    pub fn body_cursor(&self, node_id: NodeId, plain_utf16: usize) -> Option<String> {
        let body_obj = self.body_obj_id(node_id).ok()?;
        let content = read_body(&self.doc, &body_obj, None).ok()?;
        let lead = usize::from(content.blocks.is_some());
        let index = utf16_to_chars(&content.plain, plain_utf16) + lead;
        let length = self.doc.length(&body_obj);
        let cursor = if index >= length {
            self.doc
                .get_cursor(&body_obj, automerge::CursorPosition::End, None)
        } else {
            self.doc.get_cursor(&body_obj, index, None)
        };
        cursor.ok().map(|c| c.to_string())
    }

    /// Where a cursor from [`Self::body_cursor`] sits now, as a UTF-16 offset into the body's
    /// plain projection; one whose character was deleted sits where it was. `None` when the
    /// cursor names a character this replica has not received, or one that is not in this body.
    ///
    /// The cursor comes from another computer, and Automerge panics instead of failing on one
    /// that points into a different text. Only reading happens here, so the panic is caught: a
    /// collaborator's caret must never stop the workspace.
    pub fn resolve_body_cursor(&self, node_id: NodeId, cursor: &str) -> Option<usize> {
        let body_obj = self.body_obj_id(node_id).ok()?;
        let cursor = automerge::Cursor::try_from(cursor).ok()?;
        let index = catch_unwind(AssertUnwindSafe(|| {
            self.doc.get_cursor_position(&body_obj, &cursor, None)
        }))
        .ok()?
        .ok()?;
        let content = read_body(&self.doc, &body_obj, None).ok()?;
        let lead = usize::from(content.blocks.is_some());
        Some(chars_to_utf16(&content.plain, index.saturating_sub(lead)))
    }

    /// Updates a live node's `title` while preserving its immutable `NodeId`, `body`, and subtree.
    pub fn rename_node(&mut self, node_id: NodeId, new_title: String) -> Result<(), WeftError> {
        let tree = self.project_tree(None)?;
        ensure_live_node(&tree, node_id)?;

        let trimmed = new_title.trim();
        if trimmed.is_empty() {
            return Err(WeftError::InvalidOperation(
                "node title cannot be blank".into(),
            ));
        }
        if tree.nodes[&node_id].title == trimmed {
            return Ok(());
        }

        let node_obj = self.node_obj_id(node_id)?;
        self.doc
            .put(&node_obj, "title", trimmed)
            .map_err(crdt_err)?;
        Ok(())
    }

    /// Marks `deleted = true` on `node_id`, hiding its subtree while preserving metadata.
    pub fn delete_node_subtree(&mut self, node_id: NodeId) -> Result<(), WeftError> {
        let tree = self.project_tree(None)?;
        ensure_live_node(&tree, node_id)?;

        let mut to_delete = Vec::new();
        let mut queue = VecDeque::from([node_id]);
        while let Some(cur) = queue.pop_front() {
            to_delete.push(cur);
            if let Some(node) = tree.nodes.get(&cur) {
                queue.extend(node.children.iter().copied());
            }
        }

        for id in to_delete {
            let node_obj = self.node_obj_id(id)?;
            self.doc.put(&node_obj, "deleted", true).map_err(crdt_err)?;
        }
        Ok(())
    }

    /// Reparents a live node under `new_parent` (or root), rejecting local self-descendant cycles.
    pub fn move_node(
        &mut self,
        node_id: NodeId,
        new_parent: Option<NodeId>,
        after_sibling: Option<NodeId>,
    ) -> Result<(), WeftError> {
        self.move_node_with_jitter(node_id, new_parent, after_sibling, &mut DefaultRngJitter)
    }

    /// Reparents a live node using an explicit `JitterSource` for deterministic testing and evaluation.
    pub fn move_node_with_jitter(
        &mut self,
        node_id: NodeId,
        new_parent: Option<NodeId>,
        after_sibling: Option<NodeId>,
        jitter: &mut (impl JitterSource + ?Sized),
    ) -> Result<(), WeftError> {
        let tree = self.project_tree(None)?;
        ensure_live_node(&tree, node_id)?;

        if after_sibling == Some(node_id) {
            return Err(WeftError::InvalidOperation(
                "after_sibling cannot equal moved node_id".into(),
            ));
        }

        if let Some(target) = new_parent {
            ensure_live_node(&tree, target)?;
            let mut cur = Some(target);
            while let Some(anc) = cur {
                if anc == node_id {
                    return Err(WeftError::InvalidMoveCycle {
                        node_id,
                        target_parent: target,
                    });
                }
                cur = tree.nodes.get(&anc).and_then(|n| n.parent_id);
            }
        }

        let target_siblings: Vec<NodeId> = siblings_for_parent(&tree, new_parent)
            .iter()
            .copied()
            .filter(|&id| id != node_id)
            .collect();
        let placement = plan_sibling_insertion(&tree, &target_siblings, after_sibling, jitter)?;

        let next_seq = self.max_move_seq()? + 1;
        let actor_hex = self.actor_id_hex();
        let node_obj = self.node_obj_id(node_id)?;

        self.apply_sibling_order_updates(&placement.sibling_updates)?;
        put_parent_id(&mut self.doc, &node_obj, new_parent)?;
        self.doc
            .put(&node_obj, "order_key", placement.new_key)
            .map_err(crdt_err)?;
        self.doc
            .put(&node_obj, "move_seq", next_seq)
            .map_err(crdt_err)?;
        self.doc
            .put(&node_obj, "move_actor", actor_hex)
            .map_err(crdt_err)?;
        Ok(())
    }

    /// Reorders a live sibling under its current parent using fractional `order_key` indexing.
    pub fn reorder_node(
        &mut self,
        node_id: NodeId,
        prev_sibling: Option<NodeId>,
        next_sibling: Option<NodeId>,
    ) -> Result<(), WeftError> {
        self.reorder_node_with_jitter(node_id, prev_sibling, next_sibling, &mut DefaultRngJitter)
    }

    /// Reorders a live sibling using an explicit `JitterSource` for deterministic testing and evaluation.
    pub fn reorder_node_with_jitter(
        &mut self,
        node_id: NodeId,
        prev_sibling: Option<NodeId>,
        next_sibling: Option<NodeId>,
        jitter: &mut (impl JitterSource + ?Sized),
    ) -> Result<(), WeftError> {
        let tree = self.project_tree(None)?;
        ensure_live_node(&tree, node_id)?;

        if prev_sibling == Some(node_id) || next_sibling == Some(node_id) {
            return Err(WeftError::InvalidOperation(
                "reorder_node sibling bound cannot equal node_id".into(),
            ));
        }

        let parent_id = tree.nodes[&node_id].parent_id;
        let siblings = siblings_for_parent(&tree, parent_id);

        let prev_pos = validate_sibling_bound(&tree, siblings, prev_sibling)?;
        let next_pos = validate_sibling_bound(&tree, siblings, next_sibling)?;
        if let (Some(pp), Some(np)) = (prev_pos, next_pos) {
            if pp >= np {
                return Err(WeftError::InvalidOperation(
                    "reorder_node requires prev_sibling to precede next_sibling".into(),
                ));
            }
        }

        let siblings_without: Vec<NodeId> = siblings
            .iter()
            .copied()
            .filter(|&id| id != node_id)
            .collect();
        if siblings_without.is_empty() {
            return Ok(());
        }
        if prev_sibling.is_none() && next_sibling.is_none() {
            return Err(WeftError::InvalidOperation(
                "reorder_node requires at least one sibling bound when other siblings exist".into(),
            ));
        }

        let cur_pos = siblings
            .iter()
            .position(|&id| id == node_id)
            .expect("live node present in parent siblings");
        if is_already_strictly_between(&tree, siblings, cur_pos, prev_sibling, next_sibling) {
            return Ok(());
        }

        let placement = match (prev_sibling, next_sibling) {
            (Some(prev_id), Some(next_id))
                if tree.nodes[&prev_id].order_key == tree.nodes[&next_id].order_key =>
            {
                let prev_idx = siblings_without
                    .iter()
                    .position(|&id| id == prev_id)
                    .expect("validated prev_sibling");
                plan_tied_run_insertion(&tree, &siblings_without, prev_idx, jitter)?
            }
            _ => {
                let prev_key = prev_sibling.map(|id| tree.nodes[&id].order_key.as_str());
                let next_key = next_sibling.map(|id| tree.nodes[&id].order_key.as_str());
                let new_key = fractional_between(prev_key, next_key, jitter)?;
                OrderPlacement {
                    new_key,
                    sibling_updates: Vec::new(),
                }
            }
        };

        self.apply_sibling_order_updates(&placement.sibling_updates)?;
        let node_obj = self.node_obj_id(node_id)?;
        self.doc
            .put(&node_obj, "order_key", placement.new_key)
            .map_err(crdt_err)?;
        Ok(())
    }

    /// Materializes a cycle-free, child-rescued `ProjectedTree` at `at_heads` (or latest live view if `None`).
    ///
    /// Strictly `&self`: reads via `ReadDoc` and `Transactable::pending_ops(&self)` plus cached
    /// `last_committed_heads` without calling `AutoCommit::get_heads(&mut self)`.
    pub fn project_tree(
        &self,
        at_heads: Option<&[ChangeHash]>,
    ) -> Result<ProjectedTree, WeftError> {
        project_snapshot(&self.doc, &self.last_committed_heads, at_heads)
    }

    /// Flushes uncommitted Automerge operations via `AutoCommit::commit()` and updates `last_committed_heads`.
    pub fn flush_commit(&mut self) -> Result<Vec<ChangeHash>, WeftError> {
        self.doc.commit();
        let heads = self.doc.get_heads();
        self.last_committed_heads = heads.clone();
        Ok(heads)
    }

    /// Attaches an optional explicit rationale note covering `[start_heads..end_heads]` and updates `last_committed_heads` (`FR-026`, `ADR-0004`).
    pub fn add_rationale_checkpoint(
        &mut self,
        start_heads: &[ChangeHash],
        end_heads: &[ChangeHash],
        note: String,
        created_at_ms: i64,
    ) -> Result<CheckpointId, WeftError> {
        let cp_id = add_rationale_checkpoint_impl(
            &mut self.doc,
            start_heads,
            end_heads,
            note,
            created_at_ms,
        )?;
        self.last_committed_heads = self.doc.get_heads();
        Ok(cp_id)
    }

    /// Reads persisted `CheckpointRecord` entries at `at_heads` (or latest if `None`) via `&self` `ReadDoc` (`FR-026`, `ADR-0004`).
    pub fn get_checkpoints(
        &self,
        at_heads: Option<&[ChangeHash]>,
    ) -> Result<Vec<CheckpointRecord>, WeftError> {
        get_checkpoints_impl(&self.doc, at_heads)
    }

    /// Returns exact causal `automerge::Change` entries in `Ancestors(end_heads) \ Ancestors(start_heads)` (`ADR-0004`, `ADR-0007`).
    /// Takes `&mut self` because `AutoCommit::fork_at` and `get_changes` require `&mut AutoCommit`.
    pub fn changes_between(
        &mut self,
        start_heads: &[ChangeHash],
        end_heads: &[ChangeHash],
    ) -> Result<Vec<automerge::Change>, WeftError> {
        let changes = changes_between_impl(&mut self.doc, start_heads, end_heads)?;
        self.last_committed_heads = self.doc.get_heads();
        Ok(changes)
    }

    /// Computes a snapshot-locked hybrid semantic `DiffDigest` between `last_seen_heads` and `target_heads` (`FR-025`, `FR-027`, `FR-028`).
    /// Takes `&mut self` because `AutoCommit::get_changes` and `fork_at` require `&mut AutoCommit`.
    pub fn compute_digest(
        &mut self,
        last_seen_heads: &[ChangeHash],
        target_heads: &[ChangeHash],
        local_actor_ids: &[ActorId],
    ) -> Result<DiffDigest, WeftError> {
        compute_digest_impl(
            self.doc_id,
            &mut self.doc,
            &mut self.last_committed_heads,
            last_seen_heads,
            target_heads,
            local_actor_ids,
        )
    }

    /// Makes the words of a clash what the user chose (`FR-054`). `clash_id` is the
    /// [`TextClash::id`](crate::TextClash) a digest from the same `last_seen_heads` gave.
    ///
    /// Fails with [`WeftError::InvalidOperation`], changing nothing, when those words were
    /// changed or settled since.
    pub fn settle_clash(
        &mut self,
        last_seen_heads: &[ChangeHash],
        node_id: NodeId,
        clash_id: &str,
        choice: ClashChoice,
    ) -> Result<(), WeftError> {
        validate_heads(&self.doc, last_seen_heads)?;
        ensure_live_node(&self.project_tree(None)?, node_id)?;
        let now = self.heads();
        clash::settle(
            &mut self.doc,
            last_seen_heads,
            &now,
            node_id,
            clash_id,
            choice,
        )
    }

    /// Serializes the document and metadata into a portable `.weft` archive payload (`FR-031`).
    pub fn export_weft(
        &mut self,
        last_seen_heads: Option<&[ChangeHash]>,
    ) -> Result<Vec<u8>, WeftError> {
        let bytes = self.save();
        if let Some(heads) = last_seen_heads {
            validate_heads(&self.doc, heads)?;
        }
        let title = self.title()?;
        encode_weft_archive(
            self.doc_id,
            title,
            current_epoch_ms(),
            &bytes,
            last_seen_heads,
        )
    }

    /// Imports a `.weft` archive payload into a validated `WeftDocument` plus optional local checkpoint (`FR-031`).
    pub fn import_weft(
        archive_bytes: &[u8],
        local_actor: ActorId,
    ) -> Result<(Self, Option<Vec<ChangeHash>>), WeftError> {
        contain_panic(|| {
            let (doc_id, mut doc, last_seen) = decode_weft_archive(archive_bytes, local_actor)?;
            let last_committed_heads = doc.get_heads();
            let imported = Self {
                doc_id,
                doc,
                last_committed_heads,
                saved_heads: Vec::new(),
            };
            // Damage that loading does not notice shows when the document is read.
            imported.project_tree(None)?;
            Ok((imported, last_seen))
        })
        .map_err(|err| match err {
            WeftError::CrdtError(detail) => WeftError::ArchiveDecodeError(detail),
            err => err,
        })
    }

    /// Returns the number of uncommitted operations currently open in Automerge.
    pub fn pending_ops(&self) -> usize {
        self.doc.pending_ops()
    }

    /// Validates that every `ChangeHash` in `heads` exists in this document DAG.
    pub fn validate_heads(&self, heads: &[ChangeHash]) -> Result<(), WeftError> {
        validate_heads(&self.doc, heads)
    }

    /// Updates the Automerge replica actor if it differs from `actor`.
    pub(crate) fn set_actor(&mut self, actor: ActorId) {
        if self.doc.get_actor() != &actor {
            self.doc.set_actor(actor);
            self.last_committed_heads = self.doc.get_heads();
        }
    }

    /// Ensures `root.actors[local_actor_hex]` exists and matches `display_name` (preserving `first_seen_ms`).
    pub(crate) fn ensure_actor_upserted(
        &mut self,
        display_name: &str,
        now_ms: i64,
    ) -> Result<(), WeftError> {
        let trimmed = display_name.trim();
        let actor_hex = self.actor_id_hex();
        let needs_upsert = match root_map_id(&self.doc, ACTORS_KEY, None)? {
            None => true,
            Some(actors_obj) => match self.doc.get(&actors_obj, &actor_hex).map_err(crdt_err)? {
                Some((Value::Object(ObjType::Map), actor_obj)) => {
                    match self.doc.get(&actor_obj, "display_name").map_err(crdt_err)? {
                        Some((val, _)) => val.as_str() != Some(trimmed),
                        None => true,
                    }
                }
                _ => true,
            },
        };
        if needs_upsert {
            self.upsert_actor(trimmed, now_ms)?;
        }
        Ok(())
    }

    /// Returns `true` if `actor` already has an entry in `root.actors`.
    pub(crate) fn participates_actor(&self, actor: &ActorId) -> Result<bool, WeftError> {
        let Some(actors_obj) = root_map_id(&self.doc, ACTORS_KEY, None)? else {
            return Ok(false);
        };
        let actor_hex = actor.to_hex_string();
        Ok(matches!(
            self.doc.get(&actors_obj, &actor_hex).map_err(crdt_err)?,
            Some((Value::Object(ObjType::Map), _))
        ))
    }

    /// True when every hash in `heads` is part of this document (Stage 6f anti-entropy).
    pub fn has_heads(&self, heads: &[ChangeHash]) -> bool {
        validate_heads(&self.doc, heads).is_ok()
    }

    /// How many changes by `actor` are not ancestors of `since` (Stage 6f, edits waiting to
    /// reach a peer). Walks only the changes after `since`.
    pub fn count_changes_by_since(&mut self, actor: &ActorId, since: &[ChangeHash]) -> usize {
        let count = self
            .doc
            .get_changes(since)
            .iter()
            .filter(|change| change.actor_id() == actor)
            .count();
        self.last_committed_heads = self.doc.get_heads();
        count
    }

    /// Returns cached committed frontier heads without closing open transactions.
    pub fn last_committed_heads(&self) -> &[ChangeHash] {
        &self.last_committed_heads
    }

    /// Closes any open transaction via `AutoCommit::get_heads(&mut self)` and refreshes `last_committed_heads`.
    pub fn heads(&mut self) -> Vec<ChangeHash> {
        let heads = self.doc.get_heads();
        self.last_committed_heads = heads.clone();
        heads
    }

    /// Serializes the Automerge document to binary bytes.
    pub fn save(&mut self) -> Vec<u8> {
        let bytes = self.doc.save();
        self.last_committed_heads = self.doc.get_heads();
        bytes
    }

    /// This document read back from its own saved form, which replays and checks every change
    /// in it: how `WeftService::lock_shared` makes sure of a document after a panic. A panic
    /// while saving or reading counts as failure.
    pub(crate) fn rebuilt(mut self) -> Option<Self> {
        catch_unwind(AssertUnwindSafe(move || {
            let actor = self.doc.get_actor().clone();
            let bytes = self.save();
            let mut rebuilt = Self::open_document(self.doc_id, &bytes, actor).ok()?;
            // Read back from memory, not from disk.
            rebuilt.saved_heads = self.saved_heads;
            Some(rebuilt)
        }))
        .ok()
        .flatten()
    }

    /// Notes that everything committed so far is on disk.
    pub(crate) fn mark_saved(&mut self) {
        self.saved_heads.clone_from(&self.last_committed_heads);
    }

    /// True when the document has been written to disk at least once.
    pub(crate) fn is_stored(&self) -> bool {
        !self.saved_heads.is_empty()
    }

    /// True when an edit made here is not on disk yet. Collaborators' changes do not count:
    /// they can send those again. Nor does anything in a join that is not finished, where even
    /// this installation's own earlier edits came from a collaborator.
    pub(crate) fn has_unsaved_local_changes(&mut self) -> bool {
        if self.doc.pending_ops() > 0 {
            return true;
        }
        if !self.is_stored() || self.last_committed_heads == self.saved_heads {
            return false;
        }
        let actor = self.doc.get_actor().clone();
        self.doc
            .get_changes_meta(&self.saved_heads)
            .iter()
            .any(|change| *change.actor == actor)
    }

    /// Every change that is not on disk yet, encoded. Collaborators' changes are included:
    /// Automerge sets a change aside, without an error, while one it was made on is missing.
    pub(crate) fn unsaved_changes(&mut self) -> Vec<u8> {
        let changes = self.doc.save_after(&self.saved_heads);
        self.last_committed_heads = self.doc.get_heads();
        changes
    }

    /// Generates the next Automerge `sync::Message` bytes for a peer `sync::State`.
    pub fn generate_sync_message(
        &mut self,
        sync_state: &mut automerge::sync::State,
    ) -> Option<Vec<u8>> {
        let msg = self.doc.sync().generate_sync_message(sync_state);
        self.last_committed_heads = self.doc.get_heads();
        msg.map(|m| m.encode())
    }

    /// Decodes and applies an incoming Automerge `sync::Message` into this document and updates `last_committed_heads`.
    pub fn receive_sync_message(
        &mut self,
        sync_state: &mut automerge::sync::State,
        msg_bytes: &[u8],
    ) -> Result<(), WeftError> {
        let msg = automerge::sync::Message::decode(msg_bytes)
            .map_err(|e| WeftError::ProtocolError(format!("invalid sync message: {e}")))?;
        self.doc
            .sync()
            .receive_sync_message(sync_state, msg)
            .map_err(crdt_err)?;
        self.last_committed_heads = self.doc.get_heads();
        Ok(())
    }

    fn body_obj_id(&self, node_id: NodeId) -> Result<ObjId, WeftError> {
        let node_obj = self.node_obj_id(node_id)?;
        match self.doc.get(&node_obj, "body").map_err(crdt_err)? {
            Some((Value::Object(ObjType::Text), id)) => Ok(id),
            _ => Err(WeftError::CrdtError(format!(
                "node {node_id} missing Text body"
            ))),
        }
    }

    fn node_obj_id(&self, node_id: NodeId) -> Result<ObjId, WeftError> {
        let Some(nodes_obj) = root_map_id(&self.doc, NODES_KEY, None)? else {
            return Err(WeftError::NodeNotFound(node_id));
        };
        match self
            .doc
            .get(&nodes_obj, node_id.to_string())
            .map_err(crdt_err)?
        {
            Some((Value::Object(ObjType::Map), id)) => Ok(id),
            _ => Err(WeftError::NodeNotFound(node_id)),
        }
    }

    fn max_move_seq(&self) -> Result<u64, WeftError> {
        let Some(nodes_obj) = root_map_id(&self.doc, NODES_KEY, None)? else {
            return Ok(0);
        };
        let mut max_seq = 0u64;
        for key in self.doc.keys(&nodes_obj) {
            if let Some((Value::Object(ObjType::Map), node_obj)) =
                self.doc.get(&nodes_obj, &key).map_err(crdt_err)?
            {
                if let Some((val, _)) = self.doc.get(&node_obj, "move_seq").map_err(crdt_err)? {
                    if let Some(seq) = val.as_u64() {
                        max_seq = max_seq.max(seq);
                    }
                }
            }
        }
        Ok(max_seq)
    }

    fn apply_sibling_order_updates(
        &mut self,
        updates: &[(NodeId, String)],
    ) -> Result<(), WeftError> {
        for (sib_id, key) in updates {
            let sib_obj = self.node_obj_id(*sib_id)?;
            self.doc
                .put(&sib_obj, "order_key", key.as_str())
                .map_err(crdt_err)?;
        }
        Ok(())
    }
}

struct OrderPlacement {
    new_key: String,
    sibling_updates: Vec<(NodeId, String)>,
}

/// Reads bytes that come from outside this run of Weft: a file, or another computer.
///
/// Automerge refuses most malformed ones with an error, but about one in fifty with a correct
/// checksum makes it panic instead, and a panic on the main thread closes the app.
pub(crate) fn contain_panic<T>(
    read: impl FnOnce() -> Result<T, WeftError>,
) -> Result<T, WeftError> {
    catch_unwind(AssertUnwindSafe(read))
        .unwrap_or_else(|_| Err(WeftError::CrdtError("unreadable Automerge data".into())))
}

fn ensure_live_node(tree: &ProjectedTree, id: NodeId) -> Result<(), WeftError> {
    if tree.nodes.contains_key(&id) {
        Ok(())
    } else if tree.tombstones.contains_key(&id) {
        Err(WeftError::NodeTombstoned(id))
    } else {
        Err(WeftError::NodeNotFound(id))
    }
}

fn siblings_for_parent(tree: &ProjectedTree, parent_id: Option<NodeId>) -> &[NodeId] {
    match parent_id {
        None => &tree.roots,
        Some(pid) => &tree.nodes[&pid].children,
    }
}

fn validate_sibling_bound(
    tree: &ProjectedTree,
    siblings: &[NodeId],
    bound: Option<NodeId>,
) -> Result<Option<usize>, WeftError> {
    match bound {
        None => Ok(None),
        Some(id) => {
            ensure_live_node(tree, id)?;
            let pos = siblings
                .iter()
                .position(|&sib_id| sib_id == id)
                .ok_or(WeftError::InvalidParent(id))?;
            Ok(Some(pos))
        }
    }
}

fn is_already_strictly_between(
    tree: &ProjectedTree,
    siblings: &[NodeId],
    cur_pos: usize,
    prev_sibling: Option<NodeId>,
    next_sibling: Option<NodeId>,
) -> bool {
    let cur_key = tree.nodes[&siblings[cur_pos]].order_key.as_str();
    let prev_ok = match prev_sibling {
        None => cur_pos == 0,
        Some(p) => {
            cur_pos > 0 && siblings[cur_pos - 1] == p && tree.nodes[&p].order_key.as_str() < cur_key
        }
    };
    let next_ok = match next_sibling {
        None => cur_pos + 1 == siblings.len(),
        Some(n) => {
            cur_pos + 1 < siblings.len()
                && siblings[cur_pos + 1] == n
                && cur_key < tree.nodes[&n].order_key.as_str()
        }
    };
    prev_ok && next_ok
}

fn plan_sibling_insertion(
    tree: &ProjectedTree,
    siblings: &[NodeId],
    after_sibling: Option<NodeId>,
    jitter: &mut (impl JitterSource + ?Sized),
) -> Result<OrderPlacement, WeftError> {
    let Some(sib) = after_sibling else {
        let prev = siblings.last().map(|id| tree.nodes[id].order_key.as_str());
        let new_key = fractional_between(prev, None, jitter)?;
        return Ok(OrderPlacement {
            new_key,
            sibling_updates: Vec::new(),
        });
    };

    ensure_live_node(tree, sib)?;
    let pos = siblings
        .iter()
        .position(|&id| id == sib)
        .ok_or(WeftError::InvalidParent(sib))?;
    let prev_key = tree.nodes[&sib].order_key.as_str();

    if pos + 1 < siblings.len() && tree.nodes[&siblings[pos + 1]].order_key == prev_key {
        plan_tied_run_insertion(tree, siblings, pos, jitter)
    } else {
        let next_key = siblings
            .get(pos + 1)
            .map(|id| tree.nodes[id].order_key.as_str());
        let new_key = fractional_between(Some(prev_key), next_key, jitter)?;
        Ok(OrderPlacement {
            new_key,
            sibling_updates: Vec::new(),
        })
    }
}

fn plan_tied_run_insertion(
    tree: &ProjectedTree,
    siblings: &[NodeId],
    anchor_pos: usize,
    jitter: &mut (impl JitterSource + ?Sized),
) -> Result<OrderPlacement, WeftError> {
    let tied_key = tree.nodes[&siblings[anchor_pos]].order_key.as_str();
    let mut run_start = anchor_pos;
    while run_start > 0 && tree.nodes[&siblings[run_start - 1]].order_key == tied_key {
        run_start -= 1;
    }
    let mut run_end = anchor_pos;
    while run_end + 1 < siblings.len() && tree.nodes[&siblings[run_end + 1]].order_key == tied_key {
        run_end += 1;
    }

    let left_bound = if run_start > 0 {
        Some(tree.nodes[&siblings[run_start - 1]].order_key.as_str())
    } else {
        None
    };
    let right_bound = if run_end + 1 < siblings.len() {
        Some(tree.nodes[&siblings[run_end + 1]].order_key.as_str())
    } else {
        None
    };

    let run_len = run_end - run_start + 1;
    let keys = fractional_keys_between(left_bound, right_bound, run_len + 1, jitter)?;

    let mut key_iter = keys.into_iter();
    let mut sibling_updates = Vec::with_capacity(run_len);
    for sib_id in &siblings[run_start..=anchor_pos] {
        sibling_updates.push((*sib_id, key_iter.next().expect("prefix key")));
    }
    let new_key = key_iter.next().expect("inserted node key");
    for sib_id in &siblings[anchor_pos + 1..=run_end] {
        sibling_updates.push((*sib_id, key_iter.next().expect("suffix key")));
    }

    Ok(OrderPlacement {
        new_key,
        sibling_updates,
    })
}

fn put_parent_id(
    doc: &mut AutoCommit,
    node_obj: &ObjId,
    parent_id: Option<NodeId>,
) -> Result<(), WeftError> {
    match parent_id {
        None => doc
            .put(node_obj, "parent_id", ScalarValue::Null)
            .map_err(crdt_err),
        Some(pid) => doc
            .put(node_obj, "parent_id", pid.to_string())
            .map_err(crdt_err),
    }
}

/// Converts a UTF-16 offset into `text` to a count of characters, clamped to its length.
fn utf16_to_chars(text: &str, utf16: usize) -> usize {
    let mut units = 0usize;
    for (chars, c) in text.chars().enumerate() {
        if units >= utf16 {
            return chars;
        }
        units += c.len_utf16();
    }
    text.chars().count()
}

/// Converts a count of characters into `text` to a UTF-16 offset, clamped to its length.
fn chars_to_utf16(text: &str, chars: usize) -> usize {
    text.chars().take(chars).map(char::len_utf16).sum()
}
