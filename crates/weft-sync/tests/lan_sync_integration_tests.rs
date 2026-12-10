use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpListener;
use tokio_tungstenite::accept_hdr_async;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::Message;
use weft_core::{
    encode_peer_key_hex, DocumentId, FsLocalStore, InMemoryStore, PeerAddress, RationaleStatus,
    ReviewState, SyncRoundHandler, SyncTransport, WeftError, WeftService,
};
use weft_sync::{
    decode_control_frame, encode_control_frame, format_endpoint, ControlFrame, LanSyncClient,
    LanSyncServer, SyncDiagnosticEvent, SyncDiagnosticSink, WS_PATH,
};

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("{prefix}-{}", DocumentId::new()));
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

#[derive(Default)]
struct RecordingSink {
    events: Mutex<Vec<SyncDiagnosticEvent>>,
}

impl RecordingSink {
    fn snapshot(&self) -> Vec<SyncDiagnosticEvent> {
        self.events.lock().expect("events lock").clone()
    }
}

impl SyncDiagnosticSink for RecordingSink {
    fn emit(&self, event: SyncDiagnosticEvent) {
        self.events.lock().expect("events lock").push(event);
    }
}

fn make_mem_service(name: &str) -> Arc<Mutex<WeftService<InMemoryStore>>> {
    let mut svc = WeftService::new(InMemoryStore::new()).expect("in-memory service");
    svc.set_local_profile(name.to_string())
        .expect("set local profile");
    Arc::new(Mutex::new(svc))
}

fn make_fs_service(dir: &Path, name: &str) -> Arc<Mutex<WeftService<FsLocalStore>>> {
    let store = FsLocalStore::new(dir).expect("fs store");
    let mut svc = WeftService::new(store).expect("fs service");
    svc.set_local_profile(name.to_string())
        .expect("set local profile");
    Arc::new(Mutex::new(svc))
}

#[tokio::test]
async fn test_016_server_bind_ephemeral_port_local_addr_and_client_connect() {
    let server_svc = make_mem_service("Alice");
    let server_sink = Arc::new(RecordingSink::default());
    let server = LanSyncServer::bind(
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
        Arc::clone(&server_svc),
    )
    .await
    .expect("bind loopback ephemeral port")
    .with_diagnostic_sink(server_sink.clone());

    let bound_addr = server.local_addr().clone();
    assert_eq!(bound_addr.host, "127.0.0.1");
    assert_ne!(bound_addr.port, 0);

    let mut handle = server.spawn();
    assert_eq!(handle.local_addr(), &bound_addr);

    let client_sink = Arc::new(RecordingSink::default());
    let client = LanSyncClient::new(2_000).with_diagnostic_sink(client_sink.clone());
    let docs = client
        .list_shared_docs(&bound_addr)
        .await
        .expect("list_shared_docs succeeds on live server");
    assert!(docs.is_empty());

    // Wrong WebSocket path must be rejected with HTTP 404 during upgrade.
    let wrong_url = format!("ws://{}/wrong", format_endpoint(&bound_addr));
    let wrong_err = tokio_tungstenite::connect_async(&wrong_url)
        .await
        .expect_err("wrong WS path must be rejected");
    assert!(
        matches!(
            &wrong_err,
            tokio_tungstenite::tungstenite::Error::Http(resp)
                if resp.status() == tokio_tungstenite::tungstenite::http::StatusCode::NOT_FOUND
        ),
        "expected HTTP 404 for wrong WS path, got {wrong_err:?}"
    );

    handle.shutdown_and_wait().await;

    let server_events = server_sink.snapshot();
    assert!(server_events.iter().any(|e| matches!(
        e,
        SyncDiagnosticEvent::ServerListening { endpoint } if endpoint == &format_endpoint(&bound_addr)
    )));
    assert!(server_events.iter().any(|e| matches!(
        e,
        SyncDiagnosticEvent::CatalogServed {
            shared_doc_count: 0,
            ..
        }
    )));
    assert!(server_events.iter().any(|e| matches!(
        e,
        SyncDiagnosticEvent::ServerStopped { endpoint } if endpoint == &format_endpoint(&bound_addr)
    )));

    let client_events = client_sink.snapshot();
    assert!(client_events.iter().any(|e| matches!(
        e,
        SyncDiagnosticEvent::CatalogFetched { endpoint, shared_doc_count: 0 }
            if endpoint == &format_endpoint(&bound_addr)
    )));
}

#[tokio::test]
async fn test_018_shared_only_catalog_unshared_rejection_and_initial_pull_synced() {
    let dir_server = TempDir::new("weft-test-018-srv");
    let dir_client = TempDir::new("weft-test-018-cli");

    let server_svc = make_fs_service(dir_server.path(), "Alice");
    let client_svc = make_fs_service(dir_client.path(), "Bob");

    let (shared_doc, private_doc, shared_node) = {
        let mut srv = server_svc.lock().unwrap();
        let shared = srv
            .create_document("Shared Design Spec")
            .expect("create shared");
        let n1 = srv
            .add_node(
                shared,
                None,
                "Architecture".into(),
                "Shared notes".into(),
                None,
            )
            .expect("add node");
        srv.flush_document(shared).expect("flush shared");
        srv.set_doc_shared(shared, true).expect("share doc");

        let private = srv
            .create_document("Private Journal")
            .expect("create private");
        srv.add_node(
            private,
            None,
            "Secret Entry".into(),
            "Do not advertise".into(),
            None,
        )
        .expect("add private node");
        srv.flush_document(private).expect("flush private");

        (shared, private, n1)
    };

    let server = LanSyncServer::bind(
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
        Arc::clone(&server_svc),
    )
    .await
    .expect("bind server");
    let mut handle = server.spawn();
    let addr = handle.local_addr().clone();
    let peer_key = format_endpoint(&addr);

    let client = LanSyncClient::new(2_000);

    // 1. Catalog strictly includes shared_doc and excludes private_doc.
    let catalog = client
        .list_shared_docs(&addr)
        .await
        .expect("list_shared_docs");
    assert_eq!(catalog.len(), 1);
    assert_eq!(catalog[0].doc_id, shared_doc);
    assert_eq!(catalog[0].title, "Shared Design Spec");
    assert!(catalog[0].head_count >= 1);

    // 2. Syncing private_doc or unknown doc is rejected cleanly without polluting client state.
    let err_private =
        WeftService::sync_with_peer(&client_svc, &client, &addr, &peer_key, private_doc)
            .await
            .expect_err("unshared doc must be rejected");
    assert!(
        matches!(&err_private, WeftError::ProtocolError(msg) if msg.contains("document not shared")),
        "expected ProtocolError('document not shared'), got {err_private:?}"
    );

    let unknown_doc = DocumentId::new();
    let err_unknown =
        WeftService::sync_with_peer(&client_svc, &client, &addr, &peer_key, unknown_doc)
            .await
            .expect_err("unknown doc must be rejected");
    assert!(
        matches!(&err_unknown, WeftError::ProtocolError(msg) if msg.contains("document not shared")),
        "expected ProtocolError('document not shared'), got {err_unknown:?}"
    );

    {
        let mut cli = client_svc.lock().unwrap();
        assert_eq!(
            cli.project_tree(private_doc, None),
            Err(WeftError::DocumentNotFound(private_doc))
        );
        assert_eq!(
            cli.project_tree(unknown_doc, None),
            Err(WeftError::DocumentNotFound(unknown_doc))
        );
        assert!(cli.list_documents().unwrap().is_empty());
        assert!(!dir_client
            .path()
            .join("docs")
            .join(private_doc.to_string())
            .exists());
        assert!(!dir_client
            .path()
            .join("docs")
            .join(unknown_doc.to_string())
            .exists());
    }

    // 3. First-time pull of shared_doc converges and initializes ReviewState::Synced.
    let outcome = WeftService::sync_with_peer(&client_svc, &client, &addr, &peer_key, shared_doc)
        .await
        .expect("initial pull converges");
    assert!(outcome.converged);
    assert_eq!(outcome.doc_id, shared_doc);
    assert!(!outcome.new_heads.is_empty());
    assert!(outcome.bytes_received > 0);

    let srv_tree = server_svc
        .lock()
        .unwrap()
        .project_tree(shared_doc, None)
        .expect("server tree");
    {
        let mut cli = client_svc.lock().unwrap();
        let cli_tree = cli.project_tree(shared_doc, None).expect("client tree");
        assert_eq!(cli_tree.heads, srv_tree.heads);
        assert_eq!(cli_tree.roots, srv_tree.roots);
        assert_eq!(cli_tree.nodes, srv_tree.nodes);
        assert_eq!(outcome.new_heads, cli_tree.heads);
        assert!(cli_tree.nodes.contains_key(&shared_node));

        let docs = cli.list_documents().expect("client list_documents");
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].review_state, ReviewState::Synced);
        assert_eq!(docs[0].last_seen_heads, Some(cli_tree.heads.clone()));
    }
    handle.shutdown_and_wait().await;
}

#[tokio::test]
async fn test_019_two_diverged_fs_peers_converge_to_identical_heads_and_projected_tree() {
    let dir_server = TempDir::new("weft-test-019-srv");
    let dir_client = TempDir::new("weft-test-019-cli");

    let server_svc = make_fs_service(dir_server.path(), "Alice");
    let client_svc = make_fs_service(dir_client.path(), "Bob");

    let (doc_id, root_a, root_b) = {
        let mut srv = server_svc.lock().unwrap();
        let doc_id = srv.create_document("Diverged Plan").expect("create");
        let r1 = srv
            .add_node(
                doc_id,
                None,
                "Section 1".into(),
                "Initial body".into(),
                None,
            )
            .expect("r1");
        let r2 = srv
            .add_node(
                doc_id,
                None,
                "Section 2".into(),
                "Second body".into(),
                Some(r1),
            )
            .expect("r2");
        srv.flush_document(doc_id).expect("flush baseline");
        srv.set_doc_shared(doc_id, true).expect("share doc");
        (doc_id, r1, r2)
    };

    let server = LanSyncServer::bind(
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
        Arc::clone(&server_svc),
    )
    .await
    .expect("bind server");
    let mut handle = server.spawn();
    let addr = handle.local_addr().clone();
    let peer_key = format_endpoint(&addr);
    let client = LanSyncClient::new(2_000);

    // Baseline sync so both peers share genesis state.
    let base_outcome = WeftService::sync_with_peer(&client_svc, &client, &addr, &peer_key, doc_id)
        .await
        .expect("baseline sync");
    assert!(base_outcome.converged);

    // Diverge concurrently on both peers while offline from each other.
    let srv_child = {
        let mut srv = server_svc.lock().unwrap();
        let c = srv
            .add_node(
                doc_id,
                Some(root_a),
                "Alice Detail".into(),
                "Added on server".into(),
                None,
            )
            .expect("alice child");
        srv.rename_node(doc_id, root_a, "Section 1 (Alice)".into())
            .expect("alice rename");
        srv.add_rationale_checkpoint(doc_id, None, None, "Alice structured section 1".into())
            .expect("alice checkpoint");
        c
    };

    let cli_child = {
        let mut cli = client_svc.lock().unwrap();
        let c = cli
            .add_node(
                doc_id,
                Some(root_b),
                "Bob Detail".into(),
                "Added on client".into(),
                None,
            )
            .expect("bob child");
        cli.edit_node_body(doc_id, root_b, "Second body revised by Bob")
            .expect("bob edit");
        cli.add_rationale_checkpoint(doc_id, None, None, "Bob fleshed out section 2".into())
            .expect("bob checkpoint");
        c
    };

    let outcome = WeftService::sync_with_peer(&client_svc, &client, &addr, &peer_key, doc_id)
        .await
        .expect("diverged convergence");
    assert!(outcome.converged);
    assert!(outcome.bytes_sent > 0);
    assert!(outcome.bytes_received > 0);
    assert!(!outcome.new_heads.is_empty());

    let srv_tree = server_svc
        .lock()
        .unwrap()
        .project_tree(doc_id, None)
        .expect("srv tree");
    let cli_tree = client_svc
        .lock()
        .unwrap()
        .project_tree(doc_id, None)
        .expect("cli tree");

    assert_eq!(srv_tree.heads, cli_tree.heads);
    assert_eq!(srv_tree.roots, cli_tree.roots);
    assert_eq!(srv_tree.nodes, cli_tree.nodes);
    assert_eq!(srv_tree.tombstones, cli_tree.tombstones);
    assert_eq!(srv_tree.anomalies, cli_tree.anomalies);
    assert!(cli_tree.nodes.contains_key(&srv_child));
    assert!(cli_tree.nodes.contains_key(&cli_child));
    assert_eq!(outcome.new_heads, cli_tree.heads);

    handle.shutdown_and_wait().await;

    // Reopen both FsLocalStore directories from disk to confirm durable atomic persistence.
    let reopened_srv =
        WeftService::new(FsLocalStore::new(dir_server.path()).expect("reopen srv store"))
            .expect("reopen srv svc");
    let reopened_cli =
        WeftService::new(FsLocalStore::new(dir_client.path()).expect("reopen cli store"))
            .expect("reopen cli svc");
    let persisted_srv_tree = reopened_srv
        .project_tree(doc_id, None)
        .expect("persisted srv tree");
    let persisted_cli_tree = reopened_cli
        .project_tree(doc_id, None)
        .expect("persisted cli tree");
    assert_eq!(persisted_srv_tree.heads, srv_tree.heads);
    assert_eq!(persisted_cli_tree.heads, cli_tree.heads);
    assert_eq!(persisted_srv_tree.nodes, persisted_cli_tree.nodes);
}

#[tokio::test]
async fn test_047_all_four_turn_topologies_incremental_review_state_concurrency_and_shutdown() {
    let dir_server = TempDir::new("weft-test-047-srv");
    let dir_client_a = TempDir::new("weft-test-047-cli-a");
    let dir_client_b = TempDir::new("weft-test-047-cli-b");

    let server_svc = make_fs_service(dir_server.path(), "Alice");
    let client_a_svc = make_fs_service(dir_client_a.path(), "Bob");
    let client_b_svc = make_fs_service(dir_client_b.path(), "Carol");

    let (doc_id, doc_2, seed_node) = {
        let mut srv = server_svc.lock().unwrap();
        let d1 = srv.create_document("Topology Doc 1").expect("create d1");
        let n1 = srv
            .add_node(d1, None, "Seed".into(), "Initial".into(), None)
            .expect("seed");
        srv.flush_document(d1).expect("flush d1");
        srv.set_doc_shared(d1, true).expect("share d1");

        let d2 = srv.create_document("Topology Doc 2").expect("create d2");
        srv.add_node(d2, None, "Doc2 Node".into(), "Concurrent".into(), None)
            .expect("d2 node");
        srv.flush_document(d2).expect("flush d2");
        srv.set_doc_shared(d2, true).expect("share d2");
        (d1, d2, n1)
    };

    let server = LanSyncServer::bind(
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
        Arc::clone(&server_svc),
    )
    .await
    .expect("bind server");
    let mut handle = server.spawn();
    let addr = handle.local_addr().clone();
    let peer_key = format_endpoint(&addr);
    let client = LanSyncClient::new(2_000);

    // Initial pull for Bob (`doc_id`) -> ReviewState::Synced.
    let initial = WeftService::sync_with_peer(&client_a_svc, &client, &addr, &peer_key, doc_id)
        .await
        .expect("initial pull");
    assert!(initial.converged);
    let initial_heads = initial.new_heads.clone();

    // Verify server persisted `inbound:127.0.0.1` sync_state on disk so reconnects reuse it.
    let server_sync_state_path = dir_server
        .path()
        .join("docs")
        .join(doc_id.to_string())
        .join("sync_states")
        .join(format!("{}.bin", encode_peer_key_hex("inbound:127.0.0.1")));
    assert!(
        server_sync_state_path.is_file(),
        "server must persist peer-IP-keyed sync_state at {}",
        server_sync_state_path.display()
    );

    // Topology 1: Already-synced with cached sync_state -> Automerge sends only tiny shared_heads
    // handshake frames (zero document changes resent) followed by SyncTurnIdle -> SyncEnd { converged: true }.
    let t1 = WeftService::sync_with_peer(&client_a_svc, &client, &addr, &peer_key, doc_id)
        .await
        .expect("topology 1 already-synced");
    assert!(t1.converged);
    assert!(
        t1.bytes_received < initial.bytes_received,
        "cached sync_state must avoid resending document changes (t1={}, initial={})",
        t1.bytes_received,
        initial.bytes_received
    );
    assert_eq!(t1.new_heads, initial_heads);

    // Topology 2: Server-only edits -> Client SyncTurnIdle -> Server Binary -> ... -> SyncEnd.
    // Must preserve Bob's `last_seen_heads` and transition Bob to ReviewState::Unreviewed!
    let srv_edit_node = {
        let mut srv = server_svc.lock().unwrap();
        let n = srv
            .add_node(
                doc_id,
                None,
                "Server Only Node".into(),
                "server content".into(),
                Some(seed_node),
            )
            .expect("srv edit");
        srv.add_rationale_checkpoint(doc_id, None, None, "Server-only addition".into())
            .expect("srv cp");
        n
    };

    let t2 = WeftService::sync_with_peer(&client_a_svc, &client, &addr, &peer_key, doc_id)
        .await
        .expect("topology 2 server-only");
    assert!(t2.converged);
    assert!(t2.bytes_received > 0);
    assert_eq!(
        client_a_svc
            .lock()
            .unwrap()
            .project_tree(doc_id, None)
            .unwrap()
            .heads,
        server_svc
            .lock()
            .unwrap()
            .project_tree(doc_id, None)
            .unwrap()
            .heads
    );

    {
        let mut bob = client_a_svc.lock().unwrap();
        let summary = bob
            .list_documents()
            .unwrap()
            .into_iter()
            .find(|s| s.doc_id == doc_id)
            .expect("bob summary");
        assert_eq!(summary.last_seen_heads, Some(initial_heads.clone()));
        assert_eq!(
            summary.review_state,
            ReviewState::Unreviewed {
                unreviewed_change_count: 1
            }
        );

        let digest = bob.compute_digest(doc_id, None).expect("bob digest");
        assert_eq!(digest.from_heads, initial_heads);
        assert_eq!(digest.entries.len(), 1);
        assert_eq!(digest.entries[0].node_id, srv_edit_node);
        assert!(matches!(
            &digest.entries[0].rationales[..],
            [RationaleStatus::Provided { note, .. }] if note == "Server-only addition"
        ));

        let reviewed_heads: Vec<_> = digest
            .target_heads
            .iter()
            .map(|s| s.parse().expect("valid ChangeHash hex"))
            .collect();
        bob.mark_reviewed(doc_id, &reviewed_heads)
            .expect("bob mark reviewed");
        assert_eq!(
            bob.list_documents().unwrap()[0].review_state,
            ReviewState::Reviewed
        );
    }

    // Topology 3: Client-only edits -> Client Binary -> Server SyncTurnIdle -> Client SyncEnd { converged: true }.
    let cli_only_node = {
        let mut bob = client_a_svc.lock().unwrap();
        let n = bob
            .add_node(
                doc_id,
                None,
                "Bob Solo Addition".into(),
                "client only".into(),
                Some(srv_edit_node),
            )
            .expect("bob solo add");
        bob.flush_document(doc_id).expect("bob flush");
        n
    };

    let t3 = WeftService::sync_with_peer(&client_a_svc, &client, &addr, &peer_key, doc_id)
        .await
        .expect("topology 3 client-only");
    assert!(t3.converged);
    assert!(t3.bytes_sent > 0);
    let srv_tree_t3 = server_svc
        .lock()
        .unwrap()
        .project_tree(doc_id, None)
        .unwrap();
    let cli_tree_t3 = client_a_svc
        .lock()
        .unwrap()
        .project_tree(doc_id, None)
        .unwrap();
    assert_eq!(srv_tree_t3.heads, cli_tree_t3.heads);
    assert!(srv_tree_t3.nodes.contains_key(&cli_only_node));
    // Solo local edits remain Reviewed for Bob.
    assert_eq!(
        client_a_svc.lock().unwrap().list_documents().unwrap()[0].review_state,
        ReviewState::Reviewed
    );

    // Topology 4: Bidirectional multi-round divergence (larger batch of distinct edits on both sides).
    let mut srv_multi_nodes = Vec::new();
    {
        let mut srv = server_svc.lock().unwrap();
        for i in 0..15 {
            let n = srv
                .add_node(
                    doc_id,
                    None,
                    format!("Srv Batch {i}"),
                    format!("Server multi-round payload {i}"),
                    None,
                )
                .expect("srv batch");
            srv.flush_document(doc_id).expect("srv flush batch");
            srv_multi_nodes.push(n);
        }
    }
    let mut cli_multi_nodes = Vec::new();
    {
        let mut bob = client_a_svc.lock().unwrap();
        for i in 0..15 {
            let n = bob
                .add_node(
                    doc_id,
                    None,
                    format!("Cli Batch {i}"),
                    format!("Client multi-round payload {i}"),
                    None,
                )
                .expect("cli batch");
            bob.flush_document(doc_id).expect("cli flush batch");
            cli_multi_nodes.push(n);
        }
    }

    let t4 = WeftService::sync_with_peer(&client_a_svc, &client, &addr, &peer_key, doc_id)
        .await
        .expect("topology 4 bidirectional multi-round");
    assert!(t4.converged);
    assert!(
        t4.rounds_completed >= 2,
        "expected multi-round bidirectional exchange, got rounds_completed={}",
        t4.rounds_completed
    );
    assert!(t4.bytes_sent > 0);
    assert!(t4.bytes_received > 0);

    let srv_tree_t4 = server_svc
        .lock()
        .unwrap()
        .project_tree(doc_id, None)
        .unwrap();
    let cli_tree_t4 = client_a_svc
        .lock()
        .unwrap()
        .project_tree(doc_id, None)
        .unwrap();
    assert_eq!(srv_tree_t4.heads, cli_tree_t4.heads);
    assert_eq!(srv_tree_t4.nodes, cli_tree_t4.nodes);
    for id in srv_multi_nodes.iter().chain(cli_multi_nodes.iter()) {
        assert!(cli_tree_t4.nodes.contains_key(id));
    }

    // Concurrent client connections hitting the same LanSyncServer simultaneously.
    let (res_cat_a, res_cat_b, res_sync_b) = tokio::join!(
        client.list_shared_docs(&addr),
        client.list_shared_docs(&addr),
        WeftService::sync_with_peer(&client_b_svc, &client, &addr, &peer_key, doc_2),
    );
    assert_eq!(res_cat_a.expect("cat a").len(), 2);
    assert_eq!(res_cat_b.expect("cat b").len(), 2);
    assert!(res_sync_b.expect("carol sync doc_2").converged);

    // Clean shutdown via shutdown_and_wait and idempotent shutdown().
    handle.shutdown_and_wait().await;
    handle.shutdown();

    let after_shutdown = client.list_shared_docs(&addr).await;
    assert!(
        matches!(after_shutdown, Err(WeftError::PeerUnreachable { .. })),
        "expected PeerUnreachable after server shutdown, got {after_shutdown:?}"
    );
}

#[tokio::test]
async fn test_016_sync_handle_shutdown_and_builders_including_ipv6_brackets() {
    let server_svc = make_mem_service("Alice");
    let server = LanSyncServer::bind(
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
        Arc::clone(&server_svc),
    )
    .await
    .expect("bind")
    .with_io_timeout_ms(5_000)
    .with_max_message_bytes(4 * 1024 * 1024);

    let mut handle = server.spawn();
    let addr = handle.local_addr().clone();
    let client = LanSyncClient::new(2_000)
        .with_io_timeout_ms(5_000)
        .with_max_message_bytes(4 * 1024 * 1024);
    assert!(client.list_shared_docs(&addr).await.unwrap().is_empty());

    // Synchronous shutdown() must stop accepting new connections promptly.
    handle.shutdown();
    let mut disconnected = false;
    for _ in 0..50 {
        if matches!(
            client.list_shared_docs(&addr).await,
            Err(WeftError::PeerUnreachable { .. })
        ) {
            disconnected = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(
        disconnected,
        "expected PeerUnreachable after synchronous shutdown()"
    );

    // Verify bracketed IPv6 bind/connect when IPv6 loopback is available on the host.
    if let Ok(v6_server) = LanSyncServer::bind(
        PeerAddress {
            host: "[::1]".to_string(),
            port: 0,
        },
        Arc::clone(&server_svc),
    )
    .await
    {
        let mut v6_handle = v6_server.spawn();
        let bound_v6 = v6_handle.local_addr().clone();
        let bracketed_target = PeerAddress {
            host: format!("[{}]", bound_v6.host),
            port: bound_v6.port,
        };
        let docs = client
            .list_shared_docs(&bracketed_target)
            .await
            .expect("bracketed IPv6 connect succeeds");
        assert!(docs.is_empty());
        v6_handle.shutdown_and_wait().await;
    }
}

struct QuiescentProbeHandler {
    finalized_with: Arc<Mutex<Option<bool>>>,
    next_msg: Option<Vec<u8>>,
    converged: bool,
}

impl SyncRoundHandler for QuiescentProbeHandler {
    fn generate_next_message(&mut self) -> Result<Option<Vec<u8>>, WeftError> {
        let msg = self.next_msg.take();
        self.converged = msg.is_none();
        Ok(msg)
    }

    fn receive_message(&mut self, _msg_bytes: &[u8]) -> Result<(), WeftError> {
        self.converged = false;
        Ok(())
    }

    fn is_converged(&self) -> bool {
        self.converged
    }

    fn finalize(&mut self, converged: bool) -> Result<Vec<String>, WeftError> {
        *self.finalized_with.lock().expect("finalized lock") = Some(converged);
        Ok(vec!["deadbeef".to_string()])
    }
}

#[tokio::test]
async fn test_047_ping_pong_and_sync_end_finalization_across_client_and_server() {
    // 1. Server cleanly answers/skips Ping and Pong frames during catalog + sync handshake.
    let server_svc = make_mem_service("Alice");
    let doc_id = {
        let mut srv = server_svc.lock().unwrap();
        let id = srv.create_document("Ping Doc").unwrap();
        srv.set_doc_shared(id, true).unwrap();
        id
    };
    let server = LanSyncServer::bind(
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
        Arc::clone(&server_svc),
    )
    .await
    .expect("bind");
    let mut handle = server.spawn();
    let srv_url = format!("ws://{}{WS_PATH}", format_endpoint(handle.local_addr()));

    let (mut raw_ws, _) = tokio_tungstenite::connect_async(&srv_url)
        .await
        .expect("connect raw client");
    raw_ws
        .send(Message::Ping(vec![1, 2, 3].into()))
        .await
        .unwrap();
    raw_ws.send(Message::Pong(vec![9].into())).await.unwrap();
    raw_ws
        .send(Message::Text(
            encode_control_frame(&ControlFrame::CatalogRequest)
                .unwrap()
                .into(),
        ))
        .await
        .unwrap();

    let mut saw_pong = false;
    let mut saw_catalog = false;
    while let Some(msg) = raw_ws.next().await {
        match msg.expect("ws frame") {
            Message::Pong(data) => {
                if data.as_ref() == [1, 2, 3] {
                    saw_pong = true;
                }
            }
            Message::Text(txt) => {
                if let ControlFrame::CatalogResponse { shared_docs } =
                    decode_control_frame(txt.as_str()).unwrap()
                {
                    assert_eq!(shared_docs.len(), 1);
                    assert_eq!(shared_docs[0].doc_id, doc_id);
                    saw_catalog = true;
                    break;
                }
            }
            _ => {}
        }
    }
    assert!(saw_pong, "server must reply Pong to Ping");
    assert!(
        saw_catalog,
        "server must process CatalogRequest after Ping/Pong"
    );
    let _ = raw_ws.close(None).await;
    handle.shutdown_and_wait().await;

    // 2. Client skips/answers Ping/Pong, runs literal SyncTurnIdle -> SyncEnd { converged: false },
    //    and forwards exact `converged` boolean to `handler.finalize(converged)`.
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let mock_addr = PeerAddress {
        host: "127.0.0.1".to_string(),
        port: listener.local_addr().unwrap().port(),
    };

    let client_replied_pong = Arc::new(AtomicBool::new(false));
    let client_replied_pong_srv = Arc::clone(&client_replied_pong);
    let saw_turn_idle = Arc::new(AtomicBool::new(false));
    let saw_turn_idle_srv = Arc::clone(&saw_turn_idle);

    let mock_task = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let cb = |req: &Request, resp: Response| {
            assert_eq!(req.uri().path(), WS_PATH);
            Ok(resp)
        };
        let mut ws = accept_hdr_async(stream, cb).await.unwrap();

        let start = ws.next().await.unwrap().unwrap();
        assert!(matches!(
            decode_control_frame(start.to_text().unwrap()).unwrap(),
            ControlFrame::SyncStart { .. }
        ));
        ws.send(Message::Ping(vec![7, 8].into())).await.unwrap();
        ws.send(Message::Pong(vec![0].into())).await.unwrap();
        ws.send(Message::Text(
            encode_control_frame(&ControlFrame::SyncAck {
                accepted: true,
                reason: None,
            })
            .unwrap()
            .into(),
        ))
        .await
        .unwrap();

        loop {
            match ws.next().await.unwrap().unwrap() {
                Message::Pong(data) if data.as_ref() == [7, 8] => {
                    client_replied_pong_srv.store(true, Ordering::SeqCst);
                }
                Message::Text(txt) => {
                    if matches!(
                        decode_control_frame(txt.as_str()).unwrap(),
                        ControlFrame::SyncTurnIdle
                    ) {
                        saw_turn_idle_srv.store(true, Ordering::SeqCst);
                        break;
                    }
                }
                _ => {}
            }
        }

        ws.send(Message::Ping(vec![4, 5].into())).await.unwrap();
        ws.send(Message::Text(
            encode_control_frame(&ControlFrame::SyncEnd { converged: false })
                .unwrap()
                .into(),
        ))
        .await
        .unwrap();
        let _ = ws.close(None).await;
    });

    let finalized_with = Arc::new(Mutex::new(None));
    let mut handler = QuiescentProbeHandler {
        finalized_with: Arc::clone(&finalized_with),
        next_msg: None,
        converged: false,
    };
    let client = LanSyncClient::new(2_000);
    let outcome = client
        .exchange_sync_messages(&mock_addr, &doc_id, &mut handler)
        .await
        .expect("exchange handles SyncEnd(false) cleanly");

    mock_task.await.unwrap();
    assert!(client_replied_pong.load(Ordering::SeqCst));
    assert!(saw_turn_idle.load(Ordering::SeqCst));
    assert!(!outcome.converged);
    assert_eq!(outcome.bytes_sent, 0);
    assert_eq!(outcome.bytes_received, 0);
    assert_eq!(outcome.new_heads, vec!["deadbeef".to_string()]);
    assert_eq!(*finalized_with.lock().unwrap(), Some(false));
}
