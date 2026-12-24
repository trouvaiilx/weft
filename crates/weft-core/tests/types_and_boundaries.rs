use std::collections::BTreeMap;
use std::error::Error;

use automerge::ChangeHash;
use uuid::Uuid;
use weft_core::{
    BlockFormat, BlockFormatChange, BlockType, BoxFuture, ChangeKind, ChangedRange, CheckpointId,
    CheckpointRecord, ClashKind, ClashVersion, ContributorInfo, DefaultRngJitter, DiffDigest,
    DiffEntry, DocumentId, DocumentRenameEntry, DocumentSummary, ExcerptCut, FormatChange,
    InMemoryStore, InlineMarks, JitterSource, LocalProfile, LocalStore, LocalUserId, NodeId,
    ParentKind, PeerAddress, ProjectedNode, ProjectedTree, ProjectionAnomaly, RationaleStatus,
    ReviewState, SemanticFacet, SharedDocSummary, SyncRoundHandler, SyncSessionOutcome,
    SyncTransport, TextClash, TombstoneRecord, WeftError,
};

fn roundtrip_json<T>(value: &T) -> T
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json = serde_json::to_string(value).expect("serialize to json");
    let decoded: T = serde_json::from_str(&json).expect("deserialize from json");
    assert_eq!(&decoded, value);
    decoded
}

fn sample_hash(byte: u8) -> ChangeHash {
    ChangeHash([byte; 32])
}

#[test]
fn ids_and_core_records_serde_roundtrip() {
    let doc_id = DocumentId(Uuid::new_v4());
    let node_id = NodeId(Uuid::new_v4());
    let user_id = LocalUserId(Uuid::new_v4());
    let cp_id = CheckpointId(Uuid::new_v4());

    roundtrip_json(&doc_id);
    roundtrip_json(&node_id);
    roundtrip_json(&user_id);
    roundtrip_json(&cp_id);

    roundtrip_json(&ReviewState::Reviewed);
    roundtrip_json(&ReviewState::Unreviewed {
        unreviewed_change_count: 7,
    });
    roundtrip_json(&ReviewState::Synced);

    let profile = LocalProfile {
        local_user_id: user_id,
        actor_id_hex: "01020304".to_string(),
        display_name: "Alice".to_string(),
        updated_at_ms: 1_700_000_000_000,
    };
    roundtrip_json(&profile);

    let checkpoint = CheckpointRecord {
        id: cp_id,
        author_actor: "01020304".to_string(),
        start_heads: vec![sample_hash(1)],
        end_heads: vec![sample_hash(2)],
        note: "Restructured architecture section".to_string(),
        created_at_ms: 1_700_000_001_000,
    };
    roundtrip_json(&checkpoint);

    let summary = DocumentSummary {
        doc_id,
        title: "Design Doc".to_string(),
        current_heads: vec!["aa".repeat(32)],
        last_seen_heads: Some(vec!["bb".repeat(32)]),
        review_state: ReviewState::Unreviewed {
            unreviewed_change_count: 3,
        },
        shared_for_session: true,
    };
    roundtrip_json(&summary);

    let shared = SharedDocSummary {
        doc_id,
        title: "Design Doc".to_string(),
        head_count: 2,
    };
    roundtrip_json(&shared);

    let peer = PeerAddress {
        host: "192.168.1.42".to_string(),
        port: 9000,
    };
    roundtrip_json(&peer);

    let outcome = SyncSessionOutcome {
        doc_id,
        rounds_completed: 3,
        bytes_sent: 512,
        bytes_received: 1024,
        converged: true,
        new_heads: vec!["cc".repeat(32)],
    };
    roundtrip_json(&outcome);
}

#[test]
fn projected_tree_and_diff_digest_serde_roundtrip() {
    let doc_id = DocumentId(Uuid::new_v4());
    let root_id = NodeId(Uuid::new_v4());
    let child_id = NodeId(Uuid::new_v4());
    let dead_id = NodeId(Uuid::new_v4());
    let cp_id = CheckpointId(Uuid::new_v4());

    let mut nodes = BTreeMap::new();
    nodes.insert(
        root_id,
        ProjectedNode {
            id: root_id,
            parent_id: None,
            raw_parent_id: None,
            order_key: "1".to_string(),
            title: "Root".to_string(),
            body: "Intro".to_string(),
            body_blocks: None,
            children: vec![child_id],
            rescued: false,
            cycle_broken: false,
        },
    );
    nodes.insert(
        child_id,
        ProjectedNode {
            id: child_id,
            parent_id: Some(root_id),
            raw_parent_id: Some(dead_id),
            order_key: "2".to_string(),
            title: "Child".to_string(),
            body: "Detail".to_string(),
            body_blocks: None,
            children: vec![],
            rescued: true,
            cycle_broken: false,
        },
    );

    let mut tombstones = BTreeMap::new();
    tombstones.insert(
        dead_id,
        TombstoneRecord {
            id: dead_id,
            last_parent_id: Some(root_id),
            title: "Old Parent".to_string(),
            body: "Removed".to_string(),
        },
    );

    let tree = ProjectedTree {
        heads: vec!["01".repeat(32)],
        has_uncommitted_ops: true,
        roots: vec![root_id],
        nodes,
        tombstones,
        anomalies: vec![
            ProjectionAnomaly::CycleBroken {
                node_id: root_id,
                broken_parent_id: child_id,
                reassigned_parent_id: None,
            },
            ProjectionAnomaly::ChildRescued {
                child_id,
                deleted_parent_id: dead_id,
                rescued_parent_id: Some(root_id),
            },
        ],
    };
    roundtrip_json(&tree);

    let contributor = ContributorInfo {
        actor_id_hex: "abcd1234".to_string(),
        short_id: "abcd12".to_string(),
        display_label: "Alice".to_string(),
        is_unknown_actor: false,
        latest_timestamp_ms: Some(1_700_000_005_000),
    };

    let facets = vec![
        SemanticFacet::Add,
        SemanticFacet::Delete,
        SemanticFacet::Rename {
            old_title: "Before".to_string(),
            new_title: "After".to_string(),
        },
        SemanticFacet::Edit {
            before_excerpt: "old text".to_string(),
            after_excerpt: "new text".to_string(),
            formatting_changed: true,
            before_cut: ExcerptCut::default(),
            after_cut: ExcerptCut {
                start: false,
                end: true,
            },
            format_changes: vec![FormatChange {
                text: "old".to_string(),
                cut: true,
                added: InlineMarks {
                    bold: true,
                    ..InlineMarks::default()
                },
                removed: InlineMarks::default(),
                block: Some(BlockFormatChange {
                    from: BlockFormat {
                        block_type: BlockType::Paragraph,
                        level: None,
                        parents: vec![],
                    },
                    to: BlockFormat {
                        block_type: BlockType::Heading,
                        level: Some(2),
                        parents: vec![ParentKind::Blockquote],
                    },
                }),
            }],
            changed_ranges: vec![ChangedRange {
                start: 0,
                end: 3,
                kind: ChangeKind::Text,
            }],
            body_length: 8,
        },
        SemanticFacet::Move {
            old_path: vec!["Root".to_string()],
            new_path: vec!["Section".to_string(), "Child".to_string()],
            old_parent: Some(root_id),
            new_parent: Some(dead_id),
        },
        SemanticFacet::Rescued {
            deleted_parent_id: dead_id,
            rescued_parent_id: Some(root_id),
        },
        SemanticFacet::CycleResolved {
            broken_parent_id: child_id,
            reassigned_parent_id: None,
        },
    ];
    for facet in &facets {
        roundtrip_json(facet);
    }

    let provided = RationaleStatus::Provided {
        checkpoint_id: cp_id,
        note: "Clarified edge case".to_string(),
        author: contributor.clone(),
        created_at_ms: 1_700_000_006_000,
    };
    let not_provided = RationaleStatus::NotProvided;
    roundtrip_json(&provided);
    roundtrip_json(&not_provided);

    let digest = DiffDigest {
        doc_id,
        from_heads: vec!["11".repeat(32)],
        target_heads: vec!["22".repeat(32)],
        solo_local_nodes_excluded: 2,
        entries: vec![DiffEntry {
            node_id: child_id,
            display_title: "Child".to_string(),
            is_tombstoned: false,
            current_path: vec!["Root".to_string(), "Child".to_string()],
            facets,
            contributors: vec![contributor.clone()],
            is_compound_or_conflict: true,
            rationales: vec![provided, not_provided],
            clashes: vec![TextClash {
                id: "a.b:0-1".to_string(),
                kind: ClashKind::Number,
                before: "10".to_string(),
                now: "25".to_string(),
                versions: vec![ClashVersion {
                    text: "15".to_string(),
                    contributors: vec![contributor.clone()],
                    is_own: true,
                }],
                both: None,
            }],
        }],
        document_rename: Some(DocumentRenameEntry {
            old_title: "Plan".to_string(),
            new_title: "Plan v2".to_string(),
            contributors: vec![contributor],
            is_conflict: false,
            rationales: vec![RationaleStatus::NotProvided],
        }),
    };
    roundtrip_json(&digest);
    assert_eq!(digest.review_item_count(), 2);
    assert!(!digest.is_empty());

    // Digests serialized before Stage 6d (no `document_rename` key) still deserialize.
    let mut legacy = serde_json::to_value(&digest).expect("to value");
    legacy
        .as_object_mut()
        .expect("object")
        .remove("document_rename");
    let decoded: DiffDigest = serde_json::from_value(legacy).expect("legacy digest");
    assert_eq!(decoded.document_rename, None);
    assert_eq!(decoded.review_item_count(), 1);

    // Edit facets serialized before Stage 6e (no `formatting_changed`) read as `false`.
    let old_edit = serde_json::json!({ "Edit": { "before_excerpt": "a", "after_excerpt": "b" } });
    let facet: SemanticFacet = serde_json::from_value(old_edit).expect("pre-6e edit facet");
    assert_eq!(
        facet,
        SemanticFacet::Edit {
            before_excerpt: "a".into(),
            after_excerpt: "b".into(),
            formatting_changed: false,
            before_cut: ExcerptCut::default(),
            after_cut: ExcerptCut::default(),
            format_changes: vec![],
            changed_ranges: vec![],
            body_length: 0,
        }
    );
}

#[test]
fn weft_error_implements_std_error_display_and_serde() {
    let doc_id = DocumentId(Uuid::new_v4());
    let node_id = NodeId(Uuid::new_v4());
    let other_node = NodeId(Uuid::new_v4());

    let errors = vec![
        WeftError::DocumentNotFound(doc_id),
        WeftError::DocumentAlreadyExists(doc_id),
        WeftError::NodeNotFound(node_id),
        WeftError::NodeTombstoned(node_id),
        WeftError::InvalidParent(other_node),
        WeftError::InvalidMoveCycle {
            node_id,
            target_parent: other_node,
        },
        WeftError::InvalidOperation("blank title".to_string()),
        WeftError::InvalidHeads {
            detail: "unknown hash".to_string(),
        },
        WeftError::EmptyRationaleNote,
        WeftError::MissingLocalProfile,
        WeftError::CrdtError("corrupt automerge bytes".to_string()),
        WeftError::PersistenceError {
            operation: "save_doc_bytes".to_string(),
            detail: "disk full".to_string(),
        },
        WeftError::ArchiveDecodeError("bad json".to_string()),
        WeftError::UnsupportedArchiveVersion {
            found: 99,
            supported: 1,
        },
        WeftError::PeerUnreachable {
            endpoint: "127.0.0.1:9000".to_string(),
            detail: "timeout".to_string(),
        },
        WeftError::TransportInterrupted {
            endpoint: "127.0.0.1:9000".to_string(),
            partial_state_saved: true,
            detail: "reset".to_string(),
        },
        WeftError::ProtocolError("unexpected frame".to_string()),
    ];

    for err in &errors {
        let msg = err.to_string();
        assert!(!msg.is_empty(), "Display output should not be empty");
        let as_std_err: &dyn Error = err;
        assert!(as_std_err.source().is_none());
        roundtrip_json(err);
    }
}

#[test]
fn in_memory_store_crud_and_sorted_isolation() {
    let store = InMemoryStore::new();

    // Local profile roundtrip
    assert_eq!(store.load_local_profile().unwrap(), None);
    let user_a = LocalUserId(Uuid::new_v4());
    let user_b = LocalUserId(Uuid::new_v4());
    let profile = LocalProfile {
        local_user_id: user_a,
        actor_id_hex: "aa11bb22".to_string(),
        display_name: "Alice".to_string(),
        updated_at_ms: 42,
    };
    store.save_local_profile(&profile).unwrap();
    assert_eq!(store.load_local_profile().unwrap(), Some(profile));

    // Create two documents with intentionally out-of-order UUIDs to verify sorting
    let uuid_low = Uuid::parse_str("00000000-0000-4000-8000-000000000001").unwrap();
    let uuid_high = Uuid::parse_str("ffffffff-ffff-4fff-8fff-ffffffffffff").unwrap();
    let doc_high = DocumentId(uuid_high);
    let doc_low = DocumentId(uuid_low);

    assert_eq!(store.load_doc_bytes(&doc_high).unwrap(), None);
    store.save_doc_bytes(&doc_high, b"doc-high-v1").unwrap();
    store.save_doc_bytes(&doc_low, b"doc-low-v1").unwrap();

    assert_eq!(
        store.load_doc_bytes(&doc_high).unwrap(),
        Some(b"doc-high-v1".to_vec())
    );
    assert_eq!(
        store.load_doc_bytes(&doc_low).unwrap(),
        Some(b"doc-low-v1".to_vec())
    );

    // Overwrite updates only the targeted doc
    store.save_doc_bytes(&doc_high, b"doc-high-v2").unwrap();
    assert_eq!(
        store.load_doc_bytes(&doc_high).unwrap(),
        Some(b"doc-high-v2".to_vec())
    );
    assert_eq!(
        store.load_doc_bytes(&doc_low).unwrap(),
        Some(b"doc-low-v1".to_vec())
    );

    // list_document_ids is sorted
    assert_eq!(store.list_document_ids().unwrap(), vec![doc_low, doc_high]);

    // last_seen isolation per (doc_id, user_id)
    assert_eq!(store.load_last_seen(&doc_high, &user_a).unwrap(), None);
    let heads_a = vec![sample_hash(10), sample_hash(11)];
    let heads_b = vec![sample_hash(20)];
    store.save_last_seen(&doc_high, &user_a, &heads_a).unwrap();
    store.save_last_seen(&doc_high, &user_b, &heads_b).unwrap();
    assert_eq!(
        store.load_last_seen(&doc_high, &user_a).unwrap(),
        Some(heads_a)
    );
    assert_eq!(
        store.load_last_seen(&doc_high, &user_b).unwrap(),
        Some(heads_b)
    );
    assert_eq!(store.load_last_seen(&doc_low, &user_a).unwrap(), None);

    // sync_state isolation per (doc_id, peer_key)
    assert_eq!(
        store
            .load_sync_state(&doc_high, "192.168.1.10:9000")
            .unwrap(),
        None
    );
    store
        .save_sync_state(&doc_high, "192.168.1.10:9000", b"sync-1")
        .unwrap();
    store
        .save_sync_state(&doc_high, "192.168.1.11:9000", b"sync-2")
        .unwrap();
    store
        .save_sync_state(&doc_low, "192.168.1.10:9000", b"sync-3")
        .unwrap();
    assert_eq!(
        store
            .load_sync_state(&doc_high, "192.168.1.10:9000")
            .unwrap(),
        Some(b"sync-1".to_vec())
    );
    assert_eq!(
        store
            .load_sync_state(&doc_high, "192.168.1.11:9000")
            .unwrap(),
        Some(b"sync-2".to_vec())
    );
    assert_eq!(
        store
            .load_sync_state(&doc_low, "192.168.1.10:9000")
            .unwrap(),
        Some(b"sync-3".to_vec())
    );
    // list_document_ids only includes docs with saved doc bytes, not unrelated docs if ever absent
    assert_eq!(store.list_document_ids().unwrap(), vec![doc_low, doc_high]);
}

#[test]
fn traits_object_safety_and_default_jitter_source() {
    fn _assert_local_store_obj(_: &dyn LocalStore) {}
    fn _assert_sync_transport_obj(_: &dyn SyncTransport) {}
    fn _assert_round_handler_obj(_: &mut dyn SyncRoundHandler) {}
    fn _box_future_compiles<'a>() -> BoxFuture<'a, Result<(), WeftError>> {
        Box::pin(async { Ok(()) })
    }
    let _ = _box_future_compiles;

    let mut jitter = DefaultRngJitter;
    let samples: Vec<u16> = (0..16).map(|_| jitter.next_u16()).collect();
    // 16 independent 16-bit random samples will not all be identical.
    assert!(samples.windows(2).any(|w| w[0] != w[1]));
}
