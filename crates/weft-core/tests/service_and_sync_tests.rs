use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use automerge::sync::SyncDoc;
use automerge::{AutoCommit, ChangeHash};
use uuid::Uuid;
use weft_core::{
    BoxFuture, DocumentId, FsLocalStore, InMemoryStore, LocalProfile, LocalStore, LocalUserId,
    PeerAddress, RationaleStatus, ReviewState, SharedDocSummary, SyncRoundHandler,
    SyncSessionOutcome, SyncTransport, WeftDocument, WeftError, WeftService,
};

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("{prefix}-{}", Uuid::new_v4()));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[derive(Clone)]
struct SharedInMemoryStore(Arc<InMemoryStore>);

impl LocalStore for SharedInMemoryStore {
    fn save_doc_bytes(&self, doc_id: &DocumentId, bytes: &[u8]) -> Result<(), WeftError> {
        self.0.save_doc_bytes(doc_id, bytes)
    }
    fn append_doc_changes(&self, doc_id: &DocumentId, changes: &[u8]) -> Result<(), WeftError> {
        self.0.append_doc_changes(doc_id, changes)
    }
    fn flush_doc_changes(&self, doc_id: &DocumentId) -> Result<(), WeftError> {
        self.0.flush_doc_changes(doc_id)
    }
    fn load_doc_bytes(&self, doc_id: &DocumentId) -> Result<Option<Vec<u8>>, WeftError> {
        self.0.load_doc_bytes(doc_id)
    }
    fn save_doc_actor(&self, doc_id: &DocumentId, actor_id_hex: &str) -> Result<(), WeftError> {
        self.0.save_doc_actor(doc_id, actor_id_hex)
    }
    fn load_doc_actor(&self, doc_id: &DocumentId) -> Result<Option<String>, WeftError> {
        self.0.load_doc_actor(doc_id)
    }
    fn save_last_seen(
        &self,
        doc_id: &DocumentId,
        user_id: &LocalUserId,
        heads: &[ChangeHash],
    ) -> Result<(), WeftError> {
        self.0.save_last_seen(doc_id, user_id, heads)
    }
    fn load_last_seen(
        &self,
        doc_id: &DocumentId,
        user_id: &LocalUserId,
    ) -> Result<Option<Vec<ChangeHash>>, WeftError> {
        self.0.load_last_seen(doc_id, user_id)
    }
    fn save_sync_state(
        &self,
        doc_id: &DocumentId,
        peer_key: &str,
        encoded_state: &[u8],
    ) -> Result<(), WeftError> {
        self.0.save_sync_state(doc_id, peer_key, encoded_state)
    }
    fn load_sync_state(
        &self,
        doc_id: &DocumentId,
        peer_key: &str,
    ) -> Result<Option<Vec<u8>>, WeftError> {
        self.0.load_sync_state(doc_id, peer_key)
    }
    fn save_local_profile(&self, profile: &LocalProfile) -> Result<(), WeftError> {
        self.0.save_local_profile(profile)
    }
    fn load_local_profile(&self) -> Result<Option<LocalProfile>, WeftError> {
        self.0.load_local_profile()
    }
    fn list_document_ids(&self) -> Result<Vec<DocumentId>, WeftError> {
        self.0.list_document_ids()
    }
    fn delete_document(&self, doc_id: &DocumentId) -> Result<(), WeftError> {
        self.0.delete_document(doc_id)
    }
}

fn block_on<F: Future>(fut: F) -> F::Output {
    let mut cx = Context::from_waker(Waker::noop());
    let mut fut = std::pin::pin!(fut);
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(val) => return val,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

/// Yields once (`Poll::Pending` -> `Poll::Ready`) so async `.await` suspension boundaries are exercised.
struct YieldOnce(bool);

impl Future for YieldOnce {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            Poll::Ready(())
        } else {
            self.0 = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

fn parse_heads(strs: &[String]) -> Vec<ChangeHash> {
    strs.iter()
        .map(|s| s.parse::<ChangeHash>().expect("valid change hash hex"))
        .collect()
}

/// Mock `SyncTransport` wired to a remote `WeftService` that checks lock-freedom across `.await`
/// and optionally simulates mid-stream disconnects (`deliver_frames`) or unreachable peers.
struct MockSyncTransport<SLocal: LocalStore, SRemote: LocalStore> {
    local_service: Arc<Mutex<WeftService<SLocal>>>,
    remote_service: Arc<Mutex<WeftService<SRemote>>>,
    fail_with_unreachable: bool,
    max_inbound_frames: Option<usize>,
    lock_free_verified: AtomicBool,
    lock_check_points: AtomicUsize,
    concurrent_local_doc: Option<DocumentId>,
    expect_doc_not_found_during_io: bool,
}

impl<SLocal: LocalStore + 'static, SRemote: LocalStore + 'static>
    MockSyncTransport<SLocal, SRemote>
{
    fn new(
        local_service: Arc<Mutex<WeftService<SLocal>>>,
        remote_service: Arc<Mutex<WeftService<SRemote>>>,
    ) -> Self {
        Self {
            local_service,
            remote_service,
            fail_with_unreachable: false,
            max_inbound_frames: None,
            lock_free_verified: AtomicBool::new(false),
            lock_check_points: AtomicUsize::new(0),
            concurrent_local_doc: None,
            expect_doc_not_found_during_io: false,
        }
    }

    fn assert_local_lock_free(&self, doc_id: DocumentId, perform_local_edit: bool) {
        let mut guard = self
            .local_service
            .try_lock()
            .expect("local WeftService mutex MUST NOT be held across transport .await");
        self.lock_check_points.fetch_add(1, Ordering::SeqCst);
        if self.expect_doc_not_found_during_io {
            assert_eq!(
                guard.project_tree(doc_id, None),
                Err(WeftError::DocumentNotFound(doc_id))
            );
        }
        if perform_local_edit {
            if let Some(doc_id) = self.concurrent_local_doc {
                let _ = guard.add_node(
                    doc_id,
                    None,
                    "Concurrent Local Note".into(),
                    "Authored while sync transport is suspended".into(),
                    None,
                );
            }
        }
        self.lock_free_verified.store(true, Ordering::SeqCst);
    }
}

impl<SLocal: LocalStore + 'static, SRemote: LocalStore + 'static> SyncTransport
    for MockSyncTransport<SLocal, SRemote>
{
    fn list_shared_docs<'a>(
        &'a self,
        _peer: &'a PeerAddress,
    ) -> BoxFuture<'a, Result<Vec<SharedDocSummary>, WeftError>> {
        Box::pin(async move {
            YieldOnce(false).await;
            let mut remote = self.remote_service.lock().expect("remote lock");
            remote.shared_doc_summaries()
        })
    }

    fn exchange_sync_messages<'a>(
        &'a self,
        peer: &'a PeerAddress,
        doc_id: &'a DocumentId,
        handler: &'a mut dyn SyncRoundHandler,
    ) -> BoxFuture<'a, Result<SyncSessionOutcome, WeftError>> {
        Box::pin(async move {
            let endpoint = format!("{}:{}", peer.host, peer.port);
            // Verify lock is NOT held when entering transport future.
            self.assert_local_lock_free(*doc_id, true);
            YieldOnce(false).await;
            self.assert_local_lock_free(*doc_id, false);

            if self.fail_with_unreachable {
                return Err(WeftError::PeerUnreachable {
                    endpoint,
                    detail: "simulated connection refused".into(),
                });
            }

            let mut inbound = WeftService::open_inbound_sync_session(
                Arc::clone(&self.remote_service),
                "mock-client".into(),
                *doc_id,
            )?;

            let mut rounds_completed = 0usize;
            let mut bytes_sent = 0usize;
            let mut bytes_received = 0usize;
            let mut inbound_frames_delivered = 0usize;
            let mut peer_quiescent = false;

            for _ in 0..128 {
                self.assert_local_lock_free(*doc_id, false);
                if let Some(out_bytes) = handler.generate_next_message()? {
                    self.assert_local_lock_free(*doc_id, false);
                    peer_quiescent = false;
                    bytes_sent += out_bytes.len();
                    inbound.receive_message(&out_bytes)?;
                } else if peer_quiescent && handler.is_converged() {
                    let _ = inbound.finalize(true)?;
                    let new_heads = handler.finalize(true)?;
                    self.assert_local_lock_free(*doc_id, false);
                    return Ok(SyncSessionOutcome {
                        doc_id: *doc_id,
                        rounds_completed,
                        bytes_sent,
                        bytes_received,
                        converged: true,
                        new_heads,
                    });
                } else {
                    peer_quiescent = true;
                }

                YieldOnce(false).await;
                self.assert_local_lock_free(*doc_id, false);

                if let Some(in_bytes) = inbound.generate_next_message()? {
                    peer_quiescent = false;
                    bytes_received += in_bytes.len();
                    handler.receive_message(&in_bytes)?;
                    self.assert_local_lock_free(*doc_id, false);
                    inbound_frames_delivered += 1;
                    rounds_completed += 1;

                    if let Some(limit) = self.max_inbound_frames {
                        if inbound_frames_delivered >= limit {
                            let _ = inbound.finalize(false);
                            let _ = handler.finalize(false)?;
                            return Err(WeftError::TransportInterrupted {
                                endpoint,
                                partial_state_saved: inbound_frames_delivered > 0,
                                detail: format!("simulated drop after {limit} inbound frame(s)"),
                            });
                        }
                    }
                } else if peer_quiescent && inbound.is_converged() {
                    let _ = inbound.finalize(true)?;
                    let new_heads = handler.finalize(true)?;
                    self.assert_local_lock_free(*doc_id, false);
                    return Ok(SyncSessionOutcome {
                        doc_id: *doc_id,
                        rounds_completed,
                        bytes_sent,
                        bytes_received,
                        converged: true,
                        new_heads,
                    });
                } else {
                    peer_quiescent = true;
                    rounds_completed += 1;
                }
            }

            let _ = inbound.finalize(false);
            let _ = handler.finalize(false)?;
            Err(WeftError::TransportInterrupted {
                endpoint,
                partial_state_saved: inbound_frames_delivered > 0,
                detail: "exceeded max sync rounds".into(),
            })
        })
    }
}

#[test]
fn missing_local_profile_guards_and_profile_propagation_to_active_docs() {
    let raw_store = Arc::new(InMemoryStore::new());
    let store = SharedInMemoryStore(Arc::clone(&raw_store));
    let svc_arc = Arc::new(Mutex::new(WeftService::new(store).expect("new service")));
    let missing_doc = DocumentId::new();
    let missing_node = weft_core::NodeId::new();
    let dummy_heads = vec![ChangeHash([0x01; 32])];

    // All profile-dependent operations return MissingLocalProfile prior to setup.
    {
        let mut svc = svc_arc.lock().unwrap();
        assert_eq!(svc.get_local_profile().unwrap(), None);
        assert_eq!(
            svc.create_document("Spec"),
            Err(WeftError::MissingLocalProfile)
        );
        assert_eq!(
            svc.add_node(missing_doc, None, "A".into(), String::new(), None),
            Err(WeftError::MissingLocalProfile)
        );
        assert_eq!(
            svc.edit_node_body(missing_doc, missing_node, "body"),
            Err(WeftError::MissingLocalProfile)
        );
        assert_eq!(
            svc.rename_node(missing_doc, missing_node, "B".into()),
            Err(WeftError::MissingLocalProfile)
        );
        assert_eq!(
            svc.delete_node_subtree(missing_doc, missing_node),
            Err(WeftError::MissingLocalProfile)
        );
        assert_eq!(
            svc.move_node(missing_doc, missing_node, None, None),
            Err(WeftError::MissingLocalProfile)
        );
        assert_eq!(
            svc.reorder_node(missing_doc, missing_node, None, None),
            Err(WeftError::MissingLocalProfile)
        );
        assert_eq!(
            svc.add_rationale_checkpoint(missing_doc, None, None, "note".into()),
            Err(WeftError::MissingLocalProfile)
        );
        assert_eq!(
            svc.compute_digest(missing_doc, None),
            Err(WeftError::MissingLocalProfile)
        );
        assert_eq!(
            svc.mark_reviewed(missing_doc, &dummy_heads),
            Err(WeftError::MissingLocalProfile)
        );
        assert_eq!(svc.import_weft(b"{}"), Err(WeftError::MissingLocalProfile));

        // Blank display_name is rejected without creating a profile.
        assert!(matches!(
            svc.set_local_profile("   \n\t ".into()),
            Err(WeftError::InvalidOperation(_))
        ));
        assert_eq!(svc.get_local_profile().unwrap(), None);
    }

    assert!(matches!(
        WeftService::open_outbound_sync_session(
            Arc::clone(&svc_arc),
            "127.0.0.1:9000".into(),
            missing_doc,
        ),
        Err(WeftError::MissingLocalProfile)
    ));

    let remote_arc = Arc::new(Mutex::new(
        WeftService::new(InMemoryStore::new()).expect("remote"),
    ));
    let transport = MockSyncTransport::new(Arc::clone(&svc_arc), Arc::clone(&remote_arc));
    let peer = PeerAddress {
        host: "127.0.0.1".into(),
        port: 9000,
    };
    let sync_err = block_on(WeftService::sync_with_peer(
        &svc_arc,
        &transport,
        &peer,
        "127.0.0.1:9000",
        missing_doc,
    ))
    .expect_err("sync_with_peer must reject missing profile");
    assert_eq!(sync_err, WeftError::MissingLocalProfile);

    // Configure profile, create Doc A (participating) and import Doc B (authored solely by Bob).
    let mut bob_svc = WeftService::new(InMemoryStore::new()).expect("bob svc");
    bob_svc
        .set_local_profile("Bob".into())
        .expect("bob profile");
    let doc_b = bob_svc.create_document("Bob Spec").expect("bob create");
    bob_svc
        .add_node(doc_b, None, "Bob Node".into(), "Bob body".into(), None)
        .expect("bob node");
    bob_svc.flush_document(doc_b).expect("bob flush");
    let doc_b_archive = bob_svc.export_weft(doc_b, false).expect("export bob doc");

    let mut svc = svc_arc.lock().unwrap();
    let prof_1 = svc
        .set_local_profile("  Alice  ".into())
        .expect("set initial profile");
    assert_eq!(prof_1.display_name, "Alice");

    // Blank update does not overwrite existing profile.
    assert!(matches!(
        svc.set_local_profile("   ".into()),
        Err(WeftError::InvalidOperation(_))
    ));
    assert_eq!(svc.get_local_profile().unwrap(), Some(prof_1.clone()));

    let doc_a = svc.create_document("Alice Doc").expect("create doc a");
    svc.add_node(doc_a, None, "Intro".into(), "text".into(), None)
        .expect("add node");
    svc.flush_document(doc_a).expect("flush doc a");

    svc.import_weft(&doc_b_archive).expect("import doc b");
    let doc_b_heads_before = svc.project_tree(doc_b, None).expect("tree b").heads;

    // Update display_name: preserves LocalUserId + ActorId, propagates to Doc A and flushes to store,
    // while leaving read-only/unauthored Doc B heads untouched!
    let prof_2 = svc
        .set_local_profile("  Alice Renamed  ".into())
        .expect("update profile");
    assert_eq!(prof_2.local_user_id, prof_1.local_user_id);
    assert_eq!(prof_2.actor_id_hex, prof_1.actor_id_hex);
    assert_eq!(prof_2.display_name, "Alice Renamed");

    let doc_b_heads_after = svc.project_tree(doc_b, None).expect("tree b after").heads;
    assert_eq!(doc_b_heads_before, doc_b_heads_after);

    // Verify `set_local_profile` immediately flushed updated Doc A directly to `LocalStore`!
    let persisted_doc_a = raw_store
        .load_doc_bytes(&doc_a)
        .expect("load doc a")
        .expect("doc a bytes on store");
    let mut reopened_doc_a = WeftDocument::open_document(
        doc_a,
        &persisted_doc_a,
        automerge::ActorId::from([0x44; 16]),
    )
    .expect("open persisted doc a");
    let reopened_heads = reopened_doc_a.heads();
    let digest = reopened_doc_a
        .compute_digest(&[], &reopened_heads, &[])
        .expect("digest");
    assert_eq!(digest.entries.len(), 1);
    assert_eq!(
        digest.entries[0].contributors[0].display_label,
        "Alice Renamed"
    );
    drop(svc);
}

#[test]
fn checkpoint_baselines_defaulting_after_debounced_edits() {
    let mut svc = WeftService::new(InMemoryStore::new()).expect("svc");
    svc.set_local_profile("Alice".into()).expect("profile");

    let doc_id = svc.create_document("Rationale Flow").expect("create");
    let h0 = svc.project_tree(doc_id, None).expect("initial tree").heads;

    // Debounced edits remain uncommitted until flush / checkpoint.
    let n1 = svc
        .add_node(doc_id, None, "Draft Section".into(), "v1".into(), None)
        .expect("add n1");
    svc.edit_node_body(doc_id, n1, "v2 expanded")
        .expect("edit n1");
    let uncommitted = svc.project_tree(doc_id, None).expect("live projection");
    assert!(uncommitted.has_uncommitted_ops);
    assert_eq!(uncommitted.heads, h0);
    assert_eq!(uncommitted.nodes[&n1].body, "v2 expanded");

    // Blank rationale note fails without flushing pending edits.
    assert_eq!(
        svc.add_rationale_checkpoint(doc_id, None, None, "   \t  ".into()),
        Err(WeftError::EmptyRationaleNote)
    );
    assert!(svc.project_tree(doc_id, None).unwrap().has_uncommitted_ops);

    // Default `start_heads = None`, `end_heads = None` flushes edits and uses checkpoint_baselines[doc_id] = H0.
    let cp1 = svc
        .add_rationale_checkpoint(doc_id, None, None, "  Initial structure  ".into())
        .expect("cp1");
    let tree_after_cp1 = svc.project_tree(doc_id, None).expect("tree after cp1");
    assert!(!tree_after_cp1.has_uncommitted_ops);
    let h1 = tree_after_cp1.heads.clone();
    assert_ne!(h1, h0);

    // Second debounced batch defaults start_heads to H1 (updated baseline)!
    let n2 = svc
        .add_node(
            doc_id,
            None,
            "Second Section".into(),
            "sec 2".into(),
            Some(n1),
        )
        .expect("add n2");
    let cp2 = svc
        .add_rationale_checkpoint(doc_id, None, None, "Added follow-up section".into())
        .expect("cp2");
    let h2 = svc.project_tree(doc_id, None).unwrap().heads;
    assert_ne!(h2, h1);

    // Verify checkpoints + rationales attach cleanly to their exact node batches from a peer perspective.
    let archive = svc.export_weft(doc_id, false).expect("export");
    let (mut peer_doc, _) =
        WeftDocument::import_weft(&archive, automerge::ActorId::from([0x77; 16])).expect("import");
    let cps = peer_doc.get_checkpoints(None).expect("get checkpoints");
    assert_eq!(cps.len(), 2);
    assert_eq!(cps[0].id, cp1);
    assert_eq!(
        cps[0]
            .start_heads
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        h0
    );
    assert_eq!(cps[1].id, cp2);
    assert_eq!(
        cps[1]
            .start_heads
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        cps[0]
            .end_heads
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );

    let full_heads = peer_doc.heads();
    let digest = peer_doc
        .compute_digest(&parse_heads(&h0), &full_heads, &[])
        .expect("digest");
    let n1_entry = digest.entries.iter().find(|e| e.node_id == n1).expect("n1");
    let n2_entry = digest.entries.iter().find(|e| e.node_id == n2).expect("n2");
    assert!(matches!(
        &n1_entry.rationales[..],
        [RationaleStatus::Provided { note, .. }] if note == "Initial structure"
    ));
    assert!(matches!(
        &n2_entry.rationales[..],
        [RationaleStatus::Provided { note, .. }] if note == "Added follow-up section"
    ));
}

#[test]
fn snapshot_locked_mark_reviewed_preserves_mid_review_arrivals() {
    let svc_a = Arc::new(Mutex::new(
        WeftService::new(InMemoryStore::new()).expect("svc a"),
    ));
    let svc_b = Arc::new(Mutex::new(
        WeftService::new(InMemoryStore::new()).expect("svc b"),
    ));
    svc_a
        .lock()
        .unwrap()
        .set_local_profile("Alice".into())
        .unwrap();
    svc_b
        .lock()
        .unwrap()
        .set_local_profile("Bob".into())
        .unwrap();

    let doc_id = {
        let mut a = svc_a.lock().unwrap();
        let doc_id = a.create_document("Review Lock Doc").expect("create");
        a.set_doc_shared(doc_id, true).expect("share");
        doc_id
    };

    let transport_b_to_a = MockSyncTransport::new(Arc::clone(&svc_b), Arc::clone(&svc_a));
    let peer = PeerAddress {
        host: "127.0.0.1".into(),
        port: 9010,
    };

    // Initial pull by Bob (`H0`) -> ReviewState::Synced.
    let outcome_0 = block_on(WeftService::sync_with_peer(
        &svc_b,
        &transport_b_to_a,
        &peer,
        "127.0.0.1:9010",
        doc_id,
    ))
    .expect("initial sync");
    assert!(outcome_0.converged);
    assert_eq!(
        svc_b.lock().unwrap().list_documents().unwrap()[0].review_state,
        ReviewState::Synced
    );

    // Peer A makes edit E1 -> H1, Bob syncs and freezes digest at H1.
    let n_e1 = {
        let mut a = svc_a.lock().unwrap();
        let n = a
            .add_node(doc_id, None, "First Peer Edit".into(), "e1".into(), None)
            .expect("e1");
        a.flush_document(doc_id).expect("flush e1");
        n
    };
    block_on(WeftService::sync_with_peer(
        &svc_b,
        &transport_b_to_a,
        &peer,
        "127.0.0.1:9010",
        doc_id,
    ))
    .expect("sync h1");

    let digest_h1 = svc_b
        .lock()
        .unwrap()
        .compute_digest(doc_id, None)
        .expect("digest h1");
    assert_eq!(digest_h1.entries.len(), 1);
    assert_eq!(digest_h1.entries[0].node_id, n_e1);
    let h1_hashes = parse_heads(&digest_h1.target_heads);

    // Mid-review: Peer A makes edit E2 -> H2 and Bob receives H2 before clicking "Mark reviewed".
    let n_e2 = {
        let mut a = svc_a.lock().unwrap();
        let n = a
            .add_node(
                doc_id,
                None,
                "Second Mid-Review Edit".into(),
                "e2".into(),
                Some(n_e1),
            )
            .expect("e2");
        a.flush_document(doc_id).expect("flush e2");
        n
    };
    block_on(WeftService::sync_with_peer(
        &svc_b,
        &transport_b_to_a,
        &peer,
        "127.0.0.1:9010",
        doc_id,
    ))
    .expect("sync h2");

    // Snapshot-locked mark_reviewed(H1) advances last_seen strictly to H1, preserving (H1..H2]!
    {
        let mut b = svc_b.lock().unwrap();
        b.mark_reviewed(doc_id, &h1_hashes)
            .expect("mark H1 reviewed");
        let summary = &b.list_documents().unwrap()[0];
        assert_eq!(
            summary.last_seen_heads,
            Some(digest_h1.target_heads.clone())
        );
        assert_eq!(
            summary.review_state,
            ReviewState::Unreviewed {
                unreviewed_change_count: 1
            }
        );

        let digest_h2 = b.compute_digest(doc_id, None).expect("digest h1..h2");
        assert_eq!(digest_h2.from_heads, digest_h1.target_heads);
        assert_eq!(digest_h2.entries.len(), 1);
        assert_eq!(digest_h2.entries[0].node_id, n_e2);

        let h2_hashes = parse_heads(&digest_h2.target_heads);
        b.mark_reviewed(doc_id, &h2_hashes)
            .expect("mark H2 reviewed");
        assert_eq!(
            b.list_documents().unwrap()[0].review_state,
            ReviewState::Reviewed
        );
        assert!(b.compute_digest(doc_id, None).unwrap().entries.is_empty());
    }
}

#[test]
fn lock_free_over_io_interrupted_recovery_inbound_guard_and_empty_for_sync_cleanup() {
    let svc_a = Arc::new(Mutex::new(
        WeftService::new(InMemoryStore::new()).expect("svc a"),
    ));
    let svc_b = Arc::new(Mutex::new(
        WeftService::new(InMemoryStore::new()).expect("svc b"),
    ));
    svc_a
        .lock()
        .unwrap()
        .set_local_profile("Alice".into())
        .unwrap();
    svc_b
        .lock()
        .unwrap()
        .set_local_profile("Bob".into())
        .unwrap();

    let (shared_doc, private_doc, local_b_doc) = {
        let mut a = svc_a.lock().unwrap();
        let shared = a.create_document("Shared Doc").expect("create shared");
        a.add_node(shared, None, "A1".into(), "from A".into(), None)
            .expect("add a1");
        a.flush_document(shared).expect("flush shared");
        a.set_doc_shared(shared, true).expect("mark shared");

        let private = a.create_document("Private Doc").expect("create private");
        a.flush_document(private).expect("flush private");

        let mut b = svc_b.lock().unwrap();
        let local_doc = b
            .create_document("Bob Local Work")
            .expect("create bob local");
        b.flush_document(local_doc).expect("flush bob local");
        (shared, private, local_doc)
    };

    // 1. Inbound authorization guard (`is_doc_shared`) rejects private and missing docs.
    assert!(matches!(
        WeftService::open_inbound_sync_session(Arc::clone(&svc_a), "peer-b".into(), private_doc),
        Err(WeftError::ProtocolError(_))
    ));
    assert!(matches!(
        WeftService::open_inbound_sync_session(
            Arc::clone(&svc_a),
            "peer-b".into(),
            DocumentId::new(),
        ),
        Err(WeftError::ProtocolError(_))
    ));
    {
        let sess =
            WeftService::open_inbound_sync_session(Arc::clone(&svc_a), "peer-b".into(), shared_doc)
                .expect("shared doc opens inbound");
        drop(sess);
    }

    let peer = PeerAddress {
        host: "127.0.0.1".into(),
        port: 9020,
    };
    let peer_key = "127.0.0.1:9020";

    // 2. Pre-payload transport failure evicts staged `empty_for_sync` from `active_docs` and leaves zero store artifacts.
    let mut failing_transport = MockSyncTransport::new(Arc::clone(&svc_b), Arc::clone(&svc_a));
    failing_transport.fail_with_unreachable = true;
    failing_transport.concurrent_local_doc = Some(local_b_doc);
    failing_transport.expect_doc_not_found_during_io = true;

    let uncached_doc = DocumentId::new();
    let err = block_on(WeftService::sync_with_peer(
        &svc_b,
        &failing_transport,
        &peer,
        peer_key,
        uncached_doc,
    ))
    .expect_err("unreachable peer should fail");
    assert!(matches!(err, WeftError::PeerUnreachable { .. }));
    assert!(failing_transport.lock_free_verified.load(Ordering::SeqCst));
    {
        let mut b = svc_b.lock().unwrap();
        // Concurrent local edit succeeded inside transport pause & staged empty_for_sync was evicted.
        assert_eq!(b.project_tree(local_b_doc, None).unwrap().nodes.len(), 1);
        assert_eq!(
            b.project_tree(uncached_doc, None),
            Err(WeftError::DocumentNotFound(uncached_doc))
        );
        assert_eq!(b.list_documents().unwrap().len(), 1);
    }

    // Also verify direct `Drop` of `ServiceSyncSession` without calling `finalize` evicts `empty_for_sync`.
    {
        let drop_doc = DocumentId::new();
        let session =
            WeftService::open_outbound_sync_session(Arc::clone(&svc_b), peer_key.into(), drop_doc)
                .expect("open outbound");
        drop(session);
        let mut b = svc_b.lock().unwrap();
        assert_eq!(
            b.project_tree(drop_doc, None),
            Err(WeftError::DocumentNotFound(drop_doc))
        );
        assert_eq!(b.list_documents().unwrap().len(), 1);
    }

    // 3. Interrupted initial sync (`deliver_frames = 1`) saves partial state, keeps last_seen uninitialized,
    //    then reconnects and converges cleanly while remaining lock-free across `.await`.
    let mut interrupted_transport = MockSyncTransport::new(Arc::clone(&svc_b), Arc::clone(&svc_a));
    interrupted_transport.max_inbound_frames = Some(1);
    interrupted_transport.concurrent_local_doc = Some(local_b_doc);

    let interrupted_err = block_on(WeftService::sync_with_peer(
        &svc_b,
        &interrupted_transport,
        &peer,
        peer_key,
        shared_doc,
    ))
    .expect_err("simulated drop after 1 frame");
    assert!(matches!(
        interrupted_err,
        WeftError::TransportInterrupted {
            partial_state_saved: true,
            ..
        }
    ));
    assert!(interrupted_transport
        .lock_free_verified
        .load(Ordering::SeqCst));
    assert!(
        interrupted_transport
            .lock_check_points
            .load(Ordering::SeqCst)
            >= 3
    );

    // Partial state persisted on Bob's doc, while last_seen remains None until initial convergence!
    {
        let mut b = svc_b.lock().unwrap();
        let summaries = b.list_documents().unwrap();
        let shared_summary = summaries
            .iter()
            .find(|s| s.doc_id == shared_doc)
            .expect("shared doc persisted");
        assert_eq!(shared_summary.last_seen_heads, None);
        assert_eq!(shared_summary.review_state, ReviewState::Synced);
    }

    // Reconnect without frame limit -> converges cleanly and initializes last_seen_heads!
    let mut normal_transport = MockSyncTransport::new(Arc::clone(&svc_b), Arc::clone(&svc_a));
    normal_transport.concurrent_local_doc = Some(local_b_doc);
    let outcome = block_on(WeftService::sync_with_peer(
        &svc_b,
        &normal_transport,
        &peer,
        peer_key,
        shared_doc,
    ))
    .expect("reconnect sync");
    assert!(outcome.converged);
    assert!(!outcome.new_heads.is_empty());
    assert!(normal_transport.lock_free_verified.load(Ordering::SeqCst));

    let a_tree = svc_a
        .lock()
        .unwrap()
        .project_tree(shared_doc, None)
        .unwrap();
    let mut b = svc_b.lock().unwrap();
    let b_tree = b.project_tree(shared_doc, None).unwrap();
    assert_eq!(a_tree.heads, b_tree.heads);
    assert_eq!(a_tree.nodes, b_tree.nodes);

    let summaries = b.list_documents().unwrap();
    let shared_summary = summaries
        .iter()
        .find(|s| s.doc_id == shared_doc)
        .expect("shared doc present");
    assert_eq!(shared_summary.last_seen_heads, Some(b_tree.heads.clone()));
    assert_eq!(shared_summary.review_state, ReviewState::Synced);
    drop(b);

    // 4. Incremental diverged sync interrupted mid-exchange (`deliver_frames = 1`),
    //    preserves prior `last_seen_heads` and recovers to full convergence on reconnect.
    let pre_diverge_heads = b_tree.heads;
    let a_div_node = {
        let mut a = svc_a.lock().unwrap();
        let n = a
            .add_node(shared_doc, None, "A Diverged".into(), "a div".into(), None)
            .expect("a div");
        a.flush_document(shared_doc).expect("flush a div");
        n
    };
    let b_div_node = {
        let mut b = svc_b.lock().unwrap();
        let n = b
            .add_node(shared_doc, None, "B Diverged".into(), "b div".into(), None)
            .expect("b div");
        b.flush_document(shared_doc).expect("flush b div");
        n
    };

    let mut inc_interrupted = MockSyncTransport::new(Arc::clone(&svc_b), Arc::clone(&svc_a));
    inc_interrupted.max_inbound_frames = Some(1);
    let inc_err = block_on(WeftService::sync_with_peer(
        &svc_b,
        &inc_interrupted,
        &peer,
        peer_key,
        shared_doc,
    ))
    .expect_err("incremental drop after 1 frame");
    assert!(matches!(
        inc_err,
        WeftError::TransportInterrupted {
            partial_state_saved: true,
            ..
        }
    ));
    assert_eq!(
        svc_b
            .lock()
            .unwrap()
            .list_documents()
            .unwrap()
            .iter()
            .find(|s| s.doc_id == shared_doc)
            .unwrap()
            .last_seen_heads,
        Some(pre_diverge_heads.clone())
    );

    let inc_reconnect = MockSyncTransport::new(Arc::clone(&svc_b), Arc::clone(&svc_a));
    let inc_outcome = block_on(WeftService::sync_with_peer(
        &svc_b,
        &inc_reconnect,
        &peer,
        peer_key,
        shared_doc,
    ))
    .expect("incremental reconnect");
    assert!(inc_outcome.converged);

    let a_final = svc_a
        .lock()
        .unwrap()
        .project_tree(shared_doc, None)
        .unwrap();
    let mut b = svc_b.lock().unwrap();
    let b_final = b.project_tree(shared_doc, None).unwrap();
    assert_eq!(a_final.heads, b_final.heads);
    assert!(b_final.nodes.contains_key(&a_div_node));
    assert!(b_final.nodes.contains_key(&b_div_node));
    let inc_summary = b
        .list_documents()
        .unwrap()
        .into_iter()
        .find(|s| s.doc_id == shared_doc)
        .unwrap();
    assert_eq!(inc_summary.last_seen_heads, Some(pre_diverge_heads));
    assert_eq!(
        inc_summary.review_state,
        ReviewState::Unreviewed {
            unreviewed_change_count: 1
        }
    );
}

#[test]
fn empty_for_sync_zero_change_handshake_frame_does_not_persist_or_poison_workspace() {
    let dir = TempDir::new("weft-zero-change-handshake");
    let store = FsLocalStore::new(dir.path()).expect("fs store");
    let svc_arc = Arc::new(Mutex::new(WeftService::new(store).expect("service")));

    let existing_doc = {
        let mut svc = svc_arc.lock().unwrap();
        svc.set_local_profile("Bob".into()).expect("profile");
        let doc_id = svc.create_document("Existing Local Doc").expect("create");
        svc.add_node(doc_id, None, "Local Node".into(), "body".into(), None)
            .expect("add node");
        svc.flush_document(doc_id).expect("flush");
        doc_id
    };

    // Build authentic Automerge 0.12 zero-change handshake frames:
    // 1) Initial sync message from a populated WeftDocument before learning peer heads (0 changes, carries heads).
    let doc_1 = DocumentId::new();
    let mut remote_doc_1 =
        WeftDocument::create_document(doc_1, automerge::ActorId::from([0xAA; 16]), "Remote Doc 1")
            .expect("remote doc 1");
    remote_doc_1
        .add_node(None, "Remote Item".into(), "hello".into(), None)
        .expect("remote node");
    remote_doc_1.flush_commit().expect("flush remote");
    let mut remote_state_1 = automerge::sync::State::new();
    let zero_change_msg_1 = remote_doc_1
        .generate_sync_message(&mut remote_state_1)
        .expect("initial handshake message from remote_doc_1");
    let decoded_1 = automerge::sync::Message::decode(&zero_change_msg_1).expect("decode msg 1");
    assert!(
        decoded_1.changes.is_empty(),
        "expected initial handshake frame to carry zero changes"
    );

    // 2) Initial sync message from an empty AutoCommit replica (also 0 changes).
    let mut empty_peer = AutoCommit::new();
    let mut empty_peer_state = automerge::sync::State::new();
    let zero_change_msg_2 = empty_peer
        .sync()
        .generate_sync_message(&mut empty_peer_state)
        .expect("initial handshake message from empty AutoCommit")
        .encode();
    let decoded_2 = automerge::sync::Message::decode(&zero_change_msg_2).expect("decode msg 2");
    assert!(decoded_2.changes.is_empty());

    // Case A: `finalize(false)` after receiving 0-change handshake on `empty_for_sync` initial pull.
    {
        let mut session_1 =
            WeftService::open_outbound_sync_session(Arc::clone(&svc_arc), "peer-1".into(), doc_1)
                .expect("open outbound doc_1");
        assert_eq!(
            svc_arc.lock().unwrap().project_tree(doc_1, None),
            Err(WeftError::DocumentNotFound(doc_1))
        );

        session_1
            .receive_message(&zero_change_msg_1)
            .expect("receive 0-change handshake frame 1");
        assert_eq!(
            svc_arc.lock().unwrap().project_tree(doc_1, None),
            Err(WeftError::DocumentNotFound(doc_1))
        );
        assert!(!dir.path().join("docs").join(doc_1.to_string()).exists());

        let finalized_heads = session_1.finalize(false).expect("finalize(false)");
        assert!(finalized_heads.is_empty());
    }

    {
        let mut svc = svc_arc.lock().unwrap();
        assert_eq!(
            svc.project_tree(doc_1, None),
            Err(WeftError::DocumentNotFound(doc_1))
        );
        assert_eq!(
            svc.open_document(doc_1),
            Err(WeftError::DocumentNotFound(doc_1))
        );
        assert!(!dir.path().join("docs").join(doc_1.to_string()).exists());
        let summaries = svc
            .list_documents()
            .expect("list_documents after finalize(false)");
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].doc_id, existing_doc);
    }

    // Case B: `finalize(true)` after receiving 0-change handshake on `empty_for_sync` initial pull.
    let doc_2 = DocumentId::new();
    {
        let mut session_2 =
            WeftService::open_outbound_sync_session(Arc::clone(&svc_arc), "peer-2".into(), doc_2)
                .expect("open outbound doc_2");
        session_2
            .receive_message(&zero_change_msg_2)
            .expect("receive 0-change handshake frame 2");
        let finalized_heads = session_2.finalize(true).expect("finalize(true)");
        assert!(finalized_heads.is_empty());
    }

    {
        let mut svc = svc_arc.lock().unwrap();
        assert_eq!(
            svc.project_tree(doc_2, None),
            Err(WeftError::DocumentNotFound(doc_2))
        );
        assert_eq!(
            svc.open_document(doc_2),
            Err(WeftError::DocumentNotFound(doc_2))
        );
        assert!(!dir.path().join("docs").join(doc_2.to_string()).exists());
        let summaries = svc
            .list_documents()
            .expect("list_documents after finalize(true)");
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].doc_id, existing_doc);
    }

    // Also verify `finalize(true)` with the populated-peer 0-change frame on a fresh doc_3.
    let doc_3 = DocumentId::new();
    let mut remote_doc_3 =
        WeftDocument::create_document(doc_3, automerge::ActorId::from([0xAB; 16]), "Remote Doc 3")
            .expect("remote doc 3");
    let mut remote_state_3 = automerge::sync::State::new();
    let zero_change_msg_3 = remote_doc_3
        .generate_sync_message(&mut remote_state_3)
        .expect("initial handshake message from remote_doc_3");
    assert!(automerge::sync::Message::decode(&zero_change_msg_3)
        .expect("decode msg 3")
        .changes
        .is_empty());
    {
        let mut session_3 =
            WeftService::open_outbound_sync_session(Arc::clone(&svc_arc), "peer-3".into(), doc_3)
                .expect("open outbound doc_3");
        session_3
            .receive_message(&zero_change_msg_3)
            .expect("receive 0-change handshake frame 3");
        let finalized_heads = session_3.finalize(true).expect("finalize(true) doc_3");
        assert!(finalized_heads.is_empty());
    }

    {
        let mut svc = svc_arc.lock().unwrap();
        assert_eq!(
            svc.project_tree(doc_3, None),
            Err(WeftError::DocumentNotFound(doc_3))
        );
        assert!(!dir.path().join("docs").join(doc_3.to_string()).exists());
        let summaries = svc
            .list_documents()
            .expect("list_documents after finalize(true) doc_3");
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].doc_id, existing_doc);
    }

    // Case C: `Drop` without explicit `finalize` after receiving 0-change handshake frame.
    let doc_4 = DocumentId::new();
    {
        let mut session_4 =
            WeftService::open_outbound_sync_session(Arc::clone(&svc_arc), "peer-4".into(), doc_4)
                .expect("open outbound doc_4");
        session_4
            .receive_message(&zero_change_msg_3)
            .expect("receive 0-change handshake frame 4");
    }
    {
        let mut svc = svc_arc.lock().unwrap();
        assert_eq!(
            svc.project_tree(doc_4, None),
            Err(WeftError::DocumentNotFound(doc_4))
        );
        assert!(!dir.path().join("docs").join(doc_4.to_string()).exists());
        let summaries = svc
            .list_documents()
            .expect("list_documents after drop doc_4");
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].doc_id, existing_doc);
    }

    // Subsequent retry of `doc_1` with full sync converges cleanly and persists valid document.
    {
        let mut session_1_retry =
            WeftService::open_outbound_sync_session(Arc::clone(&svc_arc), "peer-1".into(), doc_1)
                .expect("reopen outbound doc_1");
        let mut peer_state = automerge::sync::State::new();
        let mut peer_quiescent = false;
        for _ in 0..32 {
            if let Some(out_msg) = session_1_retry.generate_next_message().expect("gen out") {
                peer_quiescent = false;
                remote_doc_1
                    .receive_sync_message(&mut peer_state, &out_msg)
                    .expect("remote recv");
            } else if peer_quiescent && session_1_retry.is_converged() {
                break;
            } else {
                peer_quiescent = true;
            }
            if let Some(in_msg) = remote_doc_1.generate_sync_message(&mut peer_state) {
                peer_quiescent = false;
                session_1_retry
                    .receive_message(&in_msg)
                    .expect("local recv");
            } else if peer_quiescent && session_1_retry.is_converged() {
                break;
            } else {
                peer_quiescent = true;
            }
        }
        let heads = session_1_retry.finalize(true).expect("finalize retry");
        assert!(!heads.is_empty());
    }

    let mut svc = svc_arc.lock().unwrap();
    let summaries = svc
        .list_documents()
        .expect("list_documents after full sync");
    assert_eq!(summaries.len(), 2);
    let synced_summary = summaries
        .iter()
        .find(|s| s.doc_id == doc_1)
        .expect("doc_1 present after real payload");
    assert_eq!(synced_summary.title, "Remote Doc 1");
    assert_eq!(synced_summary.review_state, ReviewState::Synced);
}

#[test]
fn checkpoint_baseline_heads_reflects_initial_and_checkpoint_frontiers() {
    let raw_store = Arc::new(InMemoryStore::new());
    let mut svc = WeftService::new(SharedInMemoryStore(Arc::clone(&raw_store))).expect("svc");
    let profile = svc.set_local_profile("Alice".into()).expect("profile");

    // Absent / unloaded document returns None.
    assert_eq!(svc.checkpoint_baseline_heads(DocumentId::new()), None);

    // Creation initializes checkpoint baseline to initial heads H0.
    let doc_id = svc.create_document("Baseline Spec").expect("create");
    let h0 = svc.project_tree(doc_id, None).expect("initial tree").heads;
    assert_eq!(svc.checkpoint_baseline_heads(doc_id), Some(h0.clone()));

    // Debounced edits and standalone flushes keep baseline at H0 until a checkpoint is recorded.
    let n1 = svc
        .add_node(doc_id, None, "Section 1".into(), "draft".into(), None)
        .expect("add n1");
    assert_eq!(svc.checkpoint_baseline_heads(doc_id), Some(h0.clone()));

    svc.flush_document(doc_id).expect("flush");
    let h_flushed = svc.project_tree(doc_id, None).expect("flushed tree").heads;
    assert_ne!(h_flushed, h0);
    assert_eq!(svc.checkpoint_baseline_heads(doc_id), Some(h0.clone()));

    // Additional edit followed by rationale checkpoint advances baseline to the checkpoint's end_heads (flushed edit frontier).
    svc.edit_node_body(doc_id, n1, "refined draft")
        .expect("edit n1");
    let cp_id = svc
        .add_rationale_checkpoint(doc_id, None, None, "Baseline milestone".into())
        .expect("checkpoint");
    let h1 = svc.project_tree(doc_id, None).expect("tree after cp").heads;
    assert_ne!(h1, h0);
    assert_ne!(h1, h_flushed);

    let archive = svc.export_weft(doc_id, false).expect("export");
    let (peer_doc, _) =
        WeftDocument::import_weft(&archive, automerge::ActorId::from([0x77; 16])).expect("import");
    let cps = peer_doc.get_checkpoints(None).expect("get checkpoints");
    assert_eq!(cps.len(), 1);
    assert_eq!(cps[0].id, cp_id);
    let cp_end_heads: Vec<String> = cps[0].end_heads.iter().map(ToString::to_string).collect();
    assert_ne!(cp_end_heads, h0);
    assert_ne!(cp_end_heads, h_flushed);
    assert_ne!(cp_end_heads, h1);
    assert_eq!(svc.checkpoint_baseline_heads(doc_id), Some(cp_end_heads));

    // Fresh service over same store returns None until open_document populates baseline from committed heads H1.
    let mut reopened_svc =
        WeftService::new(SharedInMemoryStore(Arc::clone(&raw_store))).expect("reopened svc");
    assert_eq!(reopened_svc.checkpoint_baseline_heads(doc_id), None);
    reopened_svc.open_document(doc_id).expect("open document");
    assert_eq!(
        reopened_svc.checkpoint_baseline_heads(doc_id),
        Some(h1.clone())
    );

    // Imported .weft document also initializes baseline to imported committed heads H1.
    let mut import_svc = WeftService::new(InMemoryStore::new()).expect("import svc");
    import_svc.set_local_profile("Bob".into()).expect("bob");
    let imported_id = import_svc.import_weft(&archive).expect("import");
    assert_eq!(imported_id, doc_id);
    assert_eq!(import_svc.checkpoint_baseline_heads(imported_id), Some(h1));
    let _ = profile;
}
