use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{oneshot, Notify};
use tokio_tungstenite::accept_hdr_async;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http;
use tokio_tungstenite::tungstenite::Message;
use weft_core::{
    encode_peer_key_hex, DocumentId, FsLocalStore, InMemoryStore, PeerAddress, ReviewState,
    SyncRoundHandler, SyncTransport, WeftError, WeftService,
};
use weft_sync::{
    decode_control_frame, encode_control_frame, format_endpoint, format_redacted_line,
    ControlFrame, LanSyncClient, LanSyncServer, SyncDiagnosticEvent, SyncDiagnosticSink, WS_PATH,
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
    lines: Mutex<Vec<String>>,
}

impl RecordingSink {
    fn snapshot_events(&self) -> Vec<SyncDiagnosticEvent> {
        self.events.lock().expect("events lock").clone()
    }

    fn snapshot_lines(&self) -> Vec<String> {
        self.lines.lock().expect("lines lock").clone()
    }
}

impl SyncDiagnosticSink for RecordingSink {
    fn emit(&self, event: SyncDiagnosticEvent) {
        let line = format_redacted_line(&event);
        self.lines.lock().expect("lines lock").push(line);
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

fn require_ws_path(req: &Request, resp: Response) -> Result<Response, ErrorResponse> {
    if req.uri().path() == WS_PATH {
        Ok(resp)
    } else {
        Err(http::Response::builder()
            .status(http::StatusCode::NOT_FOUND)
            .body(Some("Not Found".to_string()))
            .unwrap())
    }
}

async fn run_server_session_loop(
    ws: &mut tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>,
    session: &mut dyn SyncRoundHandler,
) {
    loop {
        let peer_quiescent = loop {
            match ws.next().await {
                Some(Ok(Message::Binary(bytes))) => {
                    session.receive_message(&bytes).expect("session recv");
                    break false;
                }
                Some(Ok(Message::Text(txt))) => match decode_control_frame(txt.as_str()).unwrap() {
                    ControlFrame::SyncTurnIdle => break true,
                    ControlFrame::SyncEnd { converged } => {
                        let _ = session.finalize(converged);
                        let _ = ws.close(None).await;
                        return;
                    }
                    other => panic!("unexpected control frame in scripted server: {other:?}"),
                },
                Some(Ok(Message::Ping(_))) | Some(Ok(Message::Pong(_))) => continue,
                other => panic!("unexpected ws state in scripted server: {other:?}"),
            }
        };

        match session.generate_next_message().expect("session generate") {
            Some(out_bytes) => {
                ws.send(Message::Binary(out_bytes.into()))
                    .await
                    .expect("send binary");
            }
            None if peer_quiescent && session.is_converged() => {
                ws.send(Message::Text(
                    encode_control_frame(&ControlFrame::SyncEnd { converged: true })
                        .unwrap()
                        .into(),
                ))
                .await
                .expect("send SyncEnd");
                let _ = session.finalize(true);
                break;
            }
            None => {
                ws.send(Message::Text(
                    encode_control_frame(&ControlFrame::SyncTurnIdle)
                        .unwrap()
                        .into(),
                ))
                .await
                .expect("send SyncTurnIdle");
            }
        }
    }
    let _ = ws.close(None).await;
}

#[tokio::test]
async fn test_013_046_unreachable_closed_port_and_silent_handshake_non_blocking() {
    let dir_cli = TempDir::new("weft-fault-013-cli");
    let client_svc = make_fs_service(dir_cli.path(), "Bob");

    let (local_doc, local_node) = {
        let mut cli = client_svc.lock().unwrap();
        let doc = cli.create_document("Local Offline Doc").expect("create");
        let n = cli
            .add_node(
                doc,
                None,
                "Existing Node".into(),
                "Initial body".into(),
                None,
            )
            .expect("add node");
        cli.flush_document(doc).expect("flush");
        (doc, n)
    };

    // (a) Refused / closed port returns PeerUnreachable promptly and evicts staged empty_for_sync.
    let closed_listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("bind ephemeral");
    let closed_port = closed_listener.local_addr().unwrap().port();
    drop(closed_listener);

    let closed_addr = PeerAddress {
        host: "127.0.0.1".to_string(),
        port: closed_port,
    };
    let closed_key = format_endpoint(&closed_addr);
    let fast_client = LanSyncClient::new(400);

    let started = Instant::now();
    let cat_err = fast_client
        .list_shared_docs(&closed_addr)
        .await
        .expect_err("closed port must reject catalog");
    assert!(
        matches!(cat_err, WeftError::PeerUnreachable { .. }),
        "expected PeerUnreachable for closed port catalog, got {cat_err:?}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "closed port catalog took too long: {:?}",
        started.elapsed()
    );

    let missing_doc = DocumentId::new();
    let sync_started = Instant::now();
    let sync_err = WeftService::sync_with_peer(
        &client_svc,
        &fast_client,
        &closed_addr,
        &closed_key,
        missing_doc,
    )
    .await
    .expect_err("closed port must reject sync");
    assert!(
        matches!(sync_err, WeftError::PeerUnreachable { .. }),
        "expected PeerUnreachable for closed port sync, got {sync_err:?}"
    );
    assert!(
        sync_started.elapsed() < Duration::from_secs(3),
        "closed port sync took too long: {:?}",
        sync_started.elapsed()
    );

    {
        let mut cli = client_svc.lock().unwrap();
        assert_eq!(
            cli.project_tree(missing_doc, None),
            Err(WeftError::DocumentNotFound(missing_doc))
        );
        assert!(!dir_cli
            .path()
            .join("docs")
            .join(missing_doc.to_string())
            .exists());
        assert_eq!(cli.list_documents().unwrap().len(), 1);
    }

    // (b) Silent TCP acceptor accepts TCP without answering HTTP/WS upgrade:
    //     triggers connect_timeout_ms -> PeerUnreachable while concurrent WeftService edits proceed.
    let silent_listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("bind silent listener");
    let silent_addr = PeerAddress {
        host: "127.0.0.1".to_string(),
        port: silent_listener.local_addr().unwrap().port(),
    };
    let silent_key = format_endpoint(&silent_addr);

    let (accepted_tx, accepted_rx) = oneshot::channel::<()>();
    let (release_tx, release_rx) = oneshot::channel::<()>();
    let silent_task = tokio::spawn(async move {
        let (_tcp, _) = silent_listener.accept().await.expect("accept silent tcp");
        let _ = accepted_tx.send(());
        let _ = release_rx.await;
    });

    let silent_doc = DocumentId::new();
    let svc_for_sync = Arc::clone(&client_svc);
    let silent_addr_clone = silent_addr.clone();
    let silent_key_clone = silent_key.clone();
    let sync_handle = tokio::spawn(async move {
        let client = LanSyncClient::new(450);
        WeftService::sync_with_peer(
            &svc_for_sync,
            &client,
            &silent_addr_clone,
            &silent_key_clone,
            silent_doc,
        )
        .await
    });

    accepted_rx.await.expect("silent TCP accepted");

    // While sync_with_peer awaits the hung WS upgrade, local WeftService calls succeed immediately.
    let added_during_hang = {
        let mut cli = client_svc
            .try_lock()
            .expect("WeftService mutex MUST NOT be held across hung WS handshake");
        cli.edit_node_body(local_doc, local_node, "Edited while handshake hung")
            .expect("edit_node_body during hung handshake");
        let extra = cli
            .add_node(
                local_doc,
                None,
                "Added During Hang".into(),
                "Concurrent body".into(),
                Some(local_node),
            )
            .expect("add_node during hung handshake");
        let tree = cli
            .project_tree(local_doc, None)
            .expect("project_tree during hung handshake");
        assert!(tree.nodes.contains_key(&extra));
        assert_eq!(
            tree.nodes.get(&local_node).unwrap().body,
            "Edited while handshake hung"
        );
        extra
    };

    let silent_res = sync_handle.await.expect("sync task join");
    assert!(
        matches!(silent_res, Err(WeftError::PeerUnreachable { .. })),
        "expected PeerUnreachable on silent WS handshake timeout, got {silent_res:?}"
    );
    let _ = release_tx.send(());
    silent_task.await.expect("silent task");

    {
        let mut cli = client_svc.lock().unwrap();
        assert_eq!(
            cli.project_tree(silent_doc, None),
            Err(WeftError::DocumentNotFound(silent_doc))
        );
        assert!(!dir_cli
            .path()
            .join("docs")
            .join(silent_doc.to_string())
            .exists());
        let docs = cli.list_documents().unwrap();
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].doc_id, local_doc);
        let tree = cli.project_tree(local_doc, None).unwrap();
        assert!(tree.nodes.contains_key(&added_during_hang));
    }

    // (c) TCP peer that accepts and immediately drops before HTTP upgrade -> PeerUnreachable.
    let drop_listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("bind drop listener");
    let drop_addr = PeerAddress {
        host: "127.0.0.1".to_string(),
        port: drop_listener.local_addr().unwrap().port(),
    };
    let drop_task = tokio::spawn(async move {
        let (stream, _) = drop_listener.accept().await.expect("accept drop");
        drop(stream);
    });

    let drop_err = LanSyncClient::new(1_000)
        .list_shared_docs(&drop_addr)
        .await
        .expect_err("accept+drop must fail");
    assert!(
        matches!(drop_err, WeftError::PeerUnreachable { .. }),
        "expected PeerUnreachable when peer drops TCP before HTTP response, got {drop_err:?}"
    );
    drop_task.await.expect("drop task");
}

#[tokio::test]
async fn test_046_slow_ws_peer_allows_concurrent_service_mutations_mid_exchange() {
    let dir_srv = TempDir::new("weft-fault-046-srv");
    let dir_cli = TempDir::new("weft-fault-046-cli");

    let server_svc = make_fs_service(dir_srv.path(), "Alice");
    let client_svc = make_fs_service(dir_cli.path(), "Bob");

    let shared_doc = {
        let mut srv = server_svc.lock().unwrap();
        let id = srv
            .create_document("Concurrent Shared Doc")
            .expect("create");
        srv.add_node(id, None, "Base".into(), "Initial shared".into(), None)
            .expect("base");
        srv.flush_document(id).expect("flush");
        srv.set_doc_shared(id, true).expect("share");
        id
    };

    let (local_doc, local_node) = {
        let mut cli = client_svc.lock().unwrap();
        let id = cli.create_document("Local Concurrent Doc").expect("create");
        let n = cli
            .add_node(id, None, "Local".into(), "Before sync".into(), None)
            .expect("local");
        cli.flush_document(id).expect("flush");
        (id, n)
    };

    // Baseline sync so client has shared_doc locally.
    let direct_srv = LanSyncServer::bind(
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
        Arc::clone(&server_svc),
    )
    .await
    .expect("bind");
    let mut direct_handle = direct_srv.spawn();
    let direct_addr = direct_handle.local_addr().clone();
    let direct_client = LanSyncClient::new(2_000);
    WeftService::sync_with_peer(
        &client_svc,
        &direct_client,
        &direct_addr,
        "slow-peer",
        shared_doc,
    )
    .await
    .expect("baseline sync");
    direct_handle.shutdown_and_wait().await;

    // Server adds a new update to transmit during the slow WS exchange.
    let srv_new_node = {
        let mut srv = server_svc.lock().unwrap();
        let n = srv
            .add_node(
                shared_doc,
                None,
                "Server Delayed Update".into(),
                "Arrives after pause".into(),
                None,
            )
            .expect("srv update");
        srv.flush_document(shared_doc).expect("flush");
        n
    };

    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let slow_addr = PeerAddress {
        host: "127.0.0.1".to_string(),
        port: listener.local_addr().unwrap().port(),
    };

    let (ack_paused_tx, ack_paused_rx) = oneshot::channel::<()>();
    let (ack_release_tx, ack_release_rx) = oneshot::channel::<()>();
    let (turn_paused_tx, turn_paused_rx) = oneshot::channel::<()>();
    let (turn_release_tx, turn_release_rx) = oneshot::channel::<()>();

    let srv_svc_clone = Arc::clone(&server_svc);
    let slow_peer_task = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = accept_hdr_async(stream, require_ws_path).await.unwrap();

        let start = ws.next().await.unwrap().unwrap();
        let ControlFrame::SyncStart { doc_id } =
            decode_control_frame(start.to_text().unwrap()).unwrap()
        else {
            panic!("expected SyncStart");
        };

        // Pause 1: before sending SyncAck.
        let _ = ack_paused_tx.send(());
        let _ = ack_release_rx.await;

        let mut session = WeftService::open_inbound_sync_session(
            srv_svc_clone,
            "slow-client".to_string(),
            doc_id,
        )
        .unwrap();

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

        // Receive round 1 from client, then pause before sending server turn!
        let first_frame = ws.next().await.unwrap().unwrap();
        if let Message::Binary(bytes) = first_frame {
            session.receive_message(&bytes).unwrap();
        }
        let _ = turn_paused_tx.send(());
        let _ = turn_release_rx.await;

        if let Some(reply) = session.generate_next_message().unwrap() {
            ws.send(Message::Binary(reply.into())).await.unwrap();
        } else {
            ws.send(Message::Text(
                encode_control_frame(&ControlFrame::SyncTurnIdle)
                    .unwrap()
                    .into(),
            ))
            .await
            .unwrap();
        }

        run_server_session_loop(&mut ws, &mut session).await;
    });

    let cli_svc_clone = Arc::clone(&client_svc);
    let slow_addr_clone = slow_addr.clone();
    let sync_handle = tokio::spawn(async move {
        let client = LanSyncClient::new(2_000).with_io_timeout_ms(5_000);
        WeftService::sync_with_peer(
            &cli_svc_clone,
            &client,
            &slow_addr_clone,
            "slow-peer",
            shared_doc,
        )
        .await
    });

    // Mutate local_doc during Pause 1 (awaiting SyncAck).
    ack_paused_rx.await.expect("paused before SyncAck");
    let ack_pause_node = {
        let mut cli = client_svc
            .try_lock()
            .expect("WeftService mutex MUST NOT be held while awaiting SyncAck");
        cli.edit_node_body(local_doc, local_node, "Edited during SyncAck pause")
            .expect("edit during ack pause");
        let n = cli
            .add_node(
                local_doc,
                None,
                "Ack Pause Node".into(),
                "Created while SyncAck paused".into(),
                Some(local_node),
            )
            .expect("add during ack pause");
        assert!(cli
            .project_tree(local_doc, None)
            .unwrap()
            .nodes
            .contains_key(&n));
        n
    };
    let _ = ack_release_tx.send(());

    // Mutate local_doc AND inspect shared_doc during Pause 2 (mid-exchange).
    turn_paused_rx.await.expect("paused mid-exchange");
    let mid_pause_node = {
        let mut cli = client_svc
            .try_lock()
            .expect("WeftService mutex MUST NOT be held while awaiting peer sync turn");
        cli.edit_node_body(local_doc, local_node, "Edited mid sync exchange")
            .expect("edit mid-exchange");
        let n = cli
            .add_node(
                local_doc,
                None,
                "Mid Pause Node".into(),
                "Created mid sync exchange".into(),
                Some(ack_pause_node),
            )
            .expect("add mid-exchange");
        // Reading shared_doc mid-sync must also succeed without blocking.
        let shared_tree = cli.project_tree(shared_doc, None).unwrap();
        assert_eq!(shared_tree.nodes.len(), 1);
        n
    };
    let _ = turn_release_tx.send(());

    let outcome = sync_handle
        .await
        .expect("sync task join")
        .expect("slow peer sync succeeds");
    slow_peer_task.await.expect("slow peer task");
    assert!(outcome.converged);

    let cli = client_svc.lock().unwrap();
    let shared_tree = cli.project_tree(shared_doc, None).unwrap();
    assert!(shared_tree.nodes.contains_key(&srv_new_node));
    let local_tree = cli.project_tree(local_doc, None).unwrap();
    assert!(local_tree.nodes.contains_key(&ack_pause_node));
    assert!(local_tree.nodes.contains_key(&mid_pause_node));
    assert_eq!(
        local_tree.nodes.get(&local_node).unwrap().body,
        "Edited mid sync exchange"
    );
}

#[tokio::test]
async fn test_020_036_interrupted_initial_pull_survives_restart_and_converges_on_reconnect() {
    let dir_srv = TempDir::new("weft-fault-020-srv");
    let dir_cli = TempDir::new("weft-fault-020-cli");

    let server_svc = make_fs_service(dir_srv.path(), "Alice");

    // Step 1: Server commits Batch 1 (5 nodes) and captures an authentic partial snapshot.
    let (doc_id, batch1_nodes, partial_archive) = {
        let mut srv = server_svc.lock().unwrap();
        let doc_id = srv
            .create_document("Interrupted Recovery Spec")
            .expect("create");
        let mut b1 = Vec::new();
        for i in 0..5 {
            let n = srv
                .add_node(
                    doc_id,
                    None,
                    format!("Batch1 Node {i}"),
                    format!("Initial partial body {i}"),
                    b1.last().copied(),
                )
                .expect("add batch1");
            b1.push(n);
        }
        srv.flush_document(doc_id).expect("flush batch1");
        let archive = srv.export_weft(doc_id, false).expect("export partial");
        (doc_id, b1, archive)
    };

    let partial_srv_svc = make_mem_service("AlicePartial");
    {
        let mut p = partial_srv_svc.lock().unwrap();
        p.import_weft(&partial_archive).expect("import partial");
        p.set_doc_shared(doc_id, true).expect("share partial");
    }

    // Step 2: Server commits Batch 2 (5 more nodes + rationale) and exposes full doc via LanSyncServer.
    let batch2_nodes = {
        let mut srv = server_svc.lock().unwrap();
        let mut b2 = Vec::new();
        for i in 0..5 {
            let parent = if i == 0 {
                None
            } else {
                Some(batch1_nodes[i - 1])
            };
            let n = srv
                .add_node(
                    doc_id,
                    parent,
                    format!("Batch2 Node {i}"),
                    format!("Remaining body {i}"),
                    None,
                )
                .expect("add batch2");
            b2.push(n);
        }
        srv.add_rationale_checkpoint(doc_id, None, None, "Batch 2 completion rationale".into())
            .expect("checkpoint");
        srv.set_doc_shared(doc_id, true).expect("share full doc");
        b2
    };

    let real_server = LanSyncServer::bind(
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
        Arc::clone(&server_svc),
    )
    .await
    .expect("bind real server");
    let mut server_handle = real_server.spawn();
    let server_addr = server_handle.local_addr().clone();
    let peer_key = format_endpoint(&server_addr);

    // Step 3: Scripted WS fault server delivers Batch 1 binary frame, waits for client round-2 frame
    // (confirming step_sync_receive flushed Batch 1 to FsLocalStore), then drops TCP abruptly (no WS Close).
    let fault_listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let fault_addr = PeerAddress {
        host: "127.0.0.1".to_string(),
        port: fault_listener.local_addr().unwrap().port(),
    };
    let fault_task = tokio::spawn(async move {
        let (stream, _) = fault_listener.accept().await.unwrap();
        let mut ws = accept_hdr_async(stream, require_ws_path).await.unwrap();

        let start = ws.next().await.unwrap().unwrap();
        assert!(matches!(
            decode_control_frame(start.to_text().unwrap()).unwrap(),
            ControlFrame::SyncStart { doc_id: id } if id == doc_id
        ));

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

        let mut partial_session = WeftService::open_inbound_sync_session(
            partial_srv_svc,
            "fault-peer".to_string(),
            doc_id,
        )
        .unwrap();

        let c1 = ws.next().await.unwrap().unwrap();
        let Message::Binary(c1_bytes) = c1 else {
            panic!("expected client round-1 binary frame");
        };
        partial_session.receive_message(&c1_bytes).unwrap();
        let s1 = partial_session
            .generate_next_message()
            .unwrap()
            .expect("partial snapshot must generate binary payload");
        ws.send(Message::Binary(s1.into())).await.unwrap();

        // Wait for client's next frame -> guarantees client completed `step_sync_receive` on disk.
        let _client_round_2 = ws.next().await;

        // Abrupt TCP drop without WS Close frame -> triggers ResetWithoutClosingHandshake.
        drop(ws);
    });

    let client = LanSyncClient::new(2_000).with_io_timeout_ms(2_000);
    {
        let client_svc = make_fs_service(dir_cli.path(), "Bob");
        let err = WeftService::sync_with_peer(&client_svc, &client, &fault_addr, &peer_key, doc_id)
            .await
            .expect_err("abrupt TCP drop after 1st binary frame must fail");
        assert!(
            matches!(
                err,
                WeftError::TransportInterrupted {
                    partial_state_saved: true,
                    ..
                }
            ),
            "expected TransportInterrupted {{ partial_state_saved: true }}, got {err:?}"
        );

        let mut cli = client_svc.lock().unwrap();
        let partial_tree = cli.project_tree(doc_id, None).expect("partial tree saved");
        for id in &batch1_nodes {
            assert!(
                partial_tree.nodes.contains_key(id),
                "missing Batch1 node {id}"
            );
        }
        for id in &batch2_nodes {
            assert!(
                !partial_tree.nodes.contains_key(id),
                "Batch2 node {id} should not exist yet"
            );
        }
        let summary = cli
            .list_documents()
            .unwrap()
            .into_iter()
            .find(|d| d.doc_id == doc_id)
            .expect("partial doc listed");
        assert_eq!(summary.last_seen_heads, None);
        assert_eq!(summary.review_state, ReviewState::Synced);
    }
    fault_task.await.expect("fault task");

    let doc_dir = dir_cli.path().join("docs").join(doc_id.to_string());
    assert!(doc_dir.join("doc.automerge").is_file());
    assert!(doc_dir
        .join("sync_states")
        .join(format!("{}.bin", encode_peer_key_hex(&peer_key)))
        .is_file());
    assert!(!doc_dir.join("last_seen.json").exists());

    // Step 4: Fresh `WeftService` reopen from `FsLocalStore` (restart recovery),
    // then reconnect directly to `LanSyncServer`.
    let reopened_store = FsLocalStore::new(dir_cli.path()).expect("reopen fs store");
    let reopened_client = Arc::new(Mutex::new(
        WeftService::new(reopened_store).expect("reopen client service"),
    ));
    {
        let mut cli = reopened_client.lock().unwrap();
        let tree_after_restart = cli
            .project_tree(doc_id, None)
            .expect("partial tree survives restart");
        assert_eq!(tree_after_restart.nodes.len(), 5);
        assert_eq!(
            cli.list_documents().unwrap()[0].last_seen_heads,
            None,
            "last_seen must remain None before initial pull convergence"
        );
    }

    let outcome =
        WeftService::sync_with_peer(&reopened_client, &client, &server_addr, &peer_key, doc_id)
            .await
            .expect("reconnect directly to LanSyncServer converges");
    assert!(outcome.converged);

    {
        let srv_tree = server_svc
            .lock()
            .unwrap()
            .project_tree(doc_id, None)
            .expect("srv tree");
        let mut cli = reopened_client.lock().unwrap();
        let cli_tree = cli.project_tree(doc_id, None).expect("cli tree");

        assert_eq!(cli_tree.heads, srv_tree.heads);
        assert_eq!(cli_tree.roots, srv_tree.roots);
        assert_eq!(cli_tree.nodes, srv_tree.nodes);
        assert_eq!(cli_tree.tombstones, srv_tree.tombstones);
        assert_eq!(cli_tree.anomalies, srv_tree.anomalies);
        assert_eq!(cli_tree.nodes.len(), 10);
        for id in batch1_nodes.iter().chain(batch2_nodes.iter()) {
            assert!(cli_tree.nodes.contains_key(id));
        }

        let summary = cli
            .list_documents()
            .unwrap()
            .into_iter()
            .find(|d| d.doc_id == doc_id)
            .expect("converged doc summary");
        assert_eq!(summary.last_seen_heads, Some(cli_tree.heads.clone()));
        assert_eq!(summary.review_state, ReviewState::Synced);
    }

    server_handle.shutdown_and_wait().await;
}

#[tokio::test]
async fn test_020_036_tcp_reset_relay_diverged_recovery_and_pre_payload_eviction() {
    let dir_srv = TempDir::new("weft-fault-036-srv");
    let dir_cli = TempDir::new("weft-fault-036-cli");

    let server_svc = make_fs_service(dir_srv.path(), "Alice");
    let client_svc = make_fs_service(dir_cli.path(), "Bob");

    let (shared_doc, private_doc) = {
        let mut srv = server_svc.lock().unwrap();
        let s = srv.create_document("Shared Relay Doc").expect("create");
        srv.add_node(s, None, "Base Node".into(), "Shared baseline".into(), None)
            .expect("add base");
        srv.flush_document(s).expect("flush shared");
        srv.set_doc_shared(s, true).expect("share doc");

        let p = srv.create_document("Private Doc").expect("create private");
        srv.flush_document(p).expect("flush private");
        (s, p)
    };

    let existing_local_doc = {
        let mut cli = client_svc.lock().unwrap();
        let d = cli.create_document("Client Local Only").expect("create");
        cli.flush_document(d).expect("flush");
        d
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
    let mut server_handle = server.spawn();
    let server_addr = server_handle.local_addr().clone();
    let peer_key = format_endpoint(&server_addr);
    let client = LanSyncClient::new(2_000).with_io_timeout_ms(2_000);

    // Part A: Pre-payload failures leave staged `empty_for_sync` evicted with zero disk files.
    // A1. Rejected SyncAck (unshared doc)
    let err_unshared =
        WeftService::sync_with_peer(&client_svc, &client, &server_addr, &peer_key, private_doc)
            .await
            .expect_err("unshared doc must fail");
    assert!(matches!(err_unshared, WeftError::ProtocolError(_)));

    // A2. Accepted SyncAck followed by immediate abrupt drop before any binary frame
    let pre_drop_doc = DocumentId::new();
    let pre_drop_listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let pre_drop_addr = PeerAddress {
        host: "127.0.0.1".to_string(),
        port: pre_drop_listener.local_addr().unwrap().port(),
    };
    let pre_drop_task = tokio::spawn(async move {
        let (stream, _) = pre_drop_listener.accept().await.unwrap();
        let mut ws = accept_hdr_async(stream, require_ws_path).await.unwrap();
        let _ = ws.next().await; // SyncStart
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
        let _ = ws.next().await; // client round-1 Binary
        drop(ws);
    });
    let err_pre_drop = WeftService::sync_with_peer(
        &client_svc,
        &client,
        &pre_drop_addr,
        "pre-drop",
        pre_drop_doc,
    )
    .await
    .expect_err("pre-payload drop must fail");
    assert!(matches!(
        err_pre_drop,
        WeftError::TransportInterrupted {
            partial_state_saved: false,
            ..
        }
    ));
    pre_drop_task.await.unwrap();

    // A3. Real 0-change Automerge handshake frame followed by hard TCP RST (SO_LINGER(0))
    let zero_change_doc = DocumentId::new();
    let dummy_svc = make_mem_service("Dummy");
    let mut empty_session =
        WeftService::open_outbound_sync_session(dummy_svc, "d".into(), zero_change_doc).unwrap();
    let zero_change_frame = empty_session
        .generate_next_message()
        .unwrap()
        .expect("empty_for_sync generates 0-change handshake frame");
    drop(empty_session);

    let zero_listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let zero_addr = PeerAddress {
        host: "127.0.0.1".to_string(),
        port: zero_listener.local_addr().unwrap().port(),
    };
    let zero_task = tokio::spawn(async move {
        let (stream, _) = zero_listener.accept().await.unwrap();
        let mut ws = accept_hdr_async(stream, require_ws_path).await.unwrap();
        let _ = ws.next().await; // SyncStart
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
        let _ = ws.next().await; // client round-1 Binary
        ws.send(Message::Binary(zero_change_frame.into()))
            .await
            .unwrap();
        let _ = ws.next().await; // client next turn
        let tcp = ws.into_inner();
        let _ = tcp.set_zero_linger();
        drop(tcp);
    });
    let err_zero = WeftService::sync_with_peer(
        &client_svc,
        &client,
        &zero_addr,
        "zero-handshake",
        zero_change_doc,
    )
    .await
    .expect_err("0-change handshake drop must fail");
    assert!(matches!(
        err_zero,
        WeftError::TransportInterrupted {
            partial_state_saved: false,
            ..
        }
    ));
    zero_task.await.unwrap();

    {
        let mut cli = client_svc.lock().unwrap();
        for missing in [private_doc, pre_drop_doc, zero_change_doc] {
            assert_eq!(
                cli.project_tree(missing, None),
                Err(WeftError::DocumentNotFound(missing))
            );
            assert!(!dir_cli
                .path()
                .join("docs")
                .join(missing.to_string())
                .exists());
        }
        let docs = cli.list_documents().unwrap();
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].doc_id, existing_local_doc);
    }

    // Part B: Baseline sync, then diverged incremental sync through a transparent TCP/WS relay
    // in front of `LanSyncServer` that triggers hard TCP RST after 1 server binary frame.
    let base_outcome =
        WeftService::sync_with_peer(&client_svc, &client, &server_addr, &peer_key, shared_doc)
            .await
            .expect("baseline sync");
    assert!(base_outcome.converged);
    let baseline_heads = base_outcome.new_heads.clone();

    let mut srv_div_nodes = Vec::new();
    {
        let mut srv = server_svc.lock().unwrap();
        for i in 0..3 {
            let n = srv
                .add_node(
                    shared_doc,
                    None,
                    format!("Srv Div {i}"),
                    format!("Server diverged body {i}"),
                    None,
                )
                .expect("srv div");
            srv.flush_document(shared_doc).expect("flush srv div");
            srv_div_nodes.push(n);
        }
    }
    let mut cli_div_nodes = Vec::new();
    {
        let mut cli = client_svc.lock().unwrap();
        for i in 0..3 {
            let n = cli
                .add_node(
                    shared_doc,
                    None,
                    format!("Cli Div {i}"),
                    format!("Client diverged body {i}"),
                    None,
                )
                .expect("cli div");
            cli.flush_document(shared_doc).expect("flush cli div");
            cli_div_nodes.push(n);
        }
    }

    // Transparent loopback WS relay forwarding between client and real LanSyncServer.
    let relay_listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let relay_addr = PeerAddress {
        host: "127.0.0.1".to_string(),
        port: relay_listener.local_addr().unwrap().port(),
    };
    let srv_url = format!("ws://{}{WS_PATH}", format_endpoint(&server_addr));
    let relay_task = tokio::spawn(async move {
        let (in_stream, _) = relay_listener.accept().await.unwrap();
        let mut client_ws = accept_hdr_async(in_stream, require_ws_path).await.unwrap();
        let (mut server_ws, _) = tokio_tungstenite::connect_async(&srv_url).await.unwrap();

        let mut forwarded_srv_binary = 0usize;
        loop {
            let c_msg = client_ws.next().await.unwrap().unwrap();
            if forwarded_srv_binary >= 1 {
                // Client sent its next frame after receiving server's binary frame,
                // guaranteeing `step_sync_receive` already committed to FsLocalStore!
                let tcp = client_ws.into_inner();
                let _ = tcp.set_zero_linger();
                drop(tcp);
                drop(server_ws);
                break;
            }
            server_ws.send(c_msg).await.unwrap();

            loop {
                let s_msg = server_ws.next().await.unwrap().unwrap();
                let is_ping_pong = matches!(&s_msg, Message::Ping(_) | Message::Pong(_));
                if matches!(&s_msg, Message::Binary(_)) {
                    forwarded_srv_binary += 1;
                }
                client_ws.send(s_msg).await.unwrap();
                if !is_ping_pong {
                    break;
                }
            }
        }
    });

    let err_relay =
        WeftService::sync_with_peer(&client_svc, &client, &relay_addr, &peer_key, shared_doc)
            .await
            .expect_err("relay RST must interrupt sync");
    assert!(
        matches!(
            err_relay,
            WeftError::TransportInterrupted {
                partial_state_saved: true,
                ..
            }
        ),
        "expected TransportInterrupted {{ partial_state_saved: true }} on RST, got {err_relay:?}"
    );
    relay_task.await.unwrap();

    // Verify last_seen_heads stayed strictly at baseline_heads despite partial sync persistence!
    {
        let mut cli = client_svc.lock().unwrap();
        let summary = cli
            .list_documents()
            .unwrap()
            .into_iter()
            .find(|d| d.doc_id == shared_doc)
            .expect("shared doc summary");
        assert_eq!(summary.last_seen_heads, Some(baseline_heads.clone()));
    }

    // Reopen fresh WeftService from disk and reconnect directly to LanSyncServer.
    drop(client_svc);
    let reopened_client = Arc::new(Mutex::new(
        WeftService::new(FsLocalStore::new(dir_cli.path()).expect("reopen store"))
            .expect("reopen svc"),
    ));
    let reconnect_outcome = WeftService::sync_with_peer(
        &reopened_client,
        &client,
        &server_addr,
        &peer_key,
        shared_doc,
    )
    .await
    .expect("reconnect after RST converges");
    assert!(reconnect_outcome.converged);

    {
        let srv_tree = server_svc
            .lock()
            .unwrap()
            .project_tree(shared_doc, None)
            .unwrap();
        let mut cli = reopened_client.lock().unwrap();
        let cli_tree = cli.project_tree(shared_doc, None).unwrap();
        assert_eq!(cli_tree.heads, srv_tree.heads);
        assert_eq!(cli_tree.nodes, srv_tree.nodes);
        assert_eq!(cli_tree.nodes.len(), 7);
        for id in srv_div_nodes.iter().chain(cli_div_nodes.iter()) {
            assert!(cli_tree.nodes.contains_key(id));
        }

        let summary = cli
            .list_documents()
            .unwrap()
            .into_iter()
            .find(|d| d.doc_id == shared_doc)
            .unwrap();
        assert_eq!(summary.last_seen_heads, Some(baseline_heads));
        assert!(matches!(
            summary.review_state,
            ReviewState::Unreviewed {
                unreviewed_change_count: 3
            }
        ));
    }

    server_handle.shutdown_and_wait().await;
}

#[tokio::test]
async fn test_047_corrupt_sync_state_recovery_over_live_websocket() {
    let dir_srv = TempDir::new("weft-fault-047-corrupt-srv");
    let dir_cli = TempDir::new("weft-fault-047-corrupt-cli");

    let server_svc = make_fs_service(dir_srv.path(), "Alice");
    let client_svc = make_fs_service(dir_cli.path(), "Bob");

    let (doc_id, base_node) = {
        let mut srv = server_svc.lock().unwrap();
        let id = srv
            .create_document("Corrupt SyncState Doc")
            .expect("create");
        let n = srv
            .add_node(id, None, "Base".into(), "Initial".into(), None)
            .expect("base");
        srv.flush_document(id).expect("flush");
        srv.set_doc_shared(id, true).expect("share");
        (id, n)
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
    let addr = handle.local_addr().clone();
    let peer_key = format_endpoint(&addr);
    let client = LanSyncClient::new(2_000);

    // Baseline sync populates both sides' `sync_states/<peer_key_hex>.bin`.
    let initial = WeftService::sync_with_peer(&client_svc, &client, &addr, &peer_key, doc_id)
        .await
        .expect("baseline sync");
    assert!(initial.converged);

    let cli_sync_state_path = dir_cli
        .path()
        .join("docs")
        .join(doc_id.to_string())
        .join("sync_states")
        .join(format!("{}.bin", encode_peer_key_hex(&peer_key)));
    let srv_sync_state_path = dir_srv
        .path()
        .join("docs")
        .join(doc_id.to_string())
        .join("sync_states")
        .join(format!("{}.bin", encode_peer_key_hex("inbound:127.0.0.1")));
    assert!(cli_sync_state_path.is_file());
    assert!(srv_sync_state_path.is_file());

    // Diverge both documents, then corrupt BOTH sync_states/*.bin files on disk.
    let srv_new = {
        let mut srv = server_svc.lock().unwrap();
        let n = srv
            .add_node(
                doc_id,
                Some(base_node),
                "Srv Post-Corrupt".into(),
                "Server edit".into(),
                None,
            )
            .expect("srv add");
        srv.flush_document(doc_id).expect("flush");
        n
    };
    let cli_new = {
        let mut cli = client_svc.lock().unwrap();
        let n = cli
            .add_node(
                doc_id,
                Some(base_node),
                "Cli Post-Corrupt".into(),
                "Client edit".into(),
                None,
            )
            .expect("cli add");
        cli.flush_document(doc_id).expect("flush");
        n
    };

    let corrupt_payload = b"CORRUPT_AUTOMEGE_SYNC_STATE_0xDEADBEEF";
    fs::write(&cli_sync_state_path, corrupt_payload).expect("corrupt client sync_state");
    fs::write(&srv_sync_state_path, corrupt_payload).expect("corrupt server sync_state");

    // Live WebSocket sync recovers cleanly from corrupted caches without duplicating changes.
    let recovered = WeftService::sync_with_peer(&client_svc, &client, &addr, &peer_key, doc_id)
        .await
        .expect("sync recovers from corrupt sync_state");
    assert!(recovered.converged);

    let srv_tree = server_svc
        .lock()
        .unwrap()
        .project_tree(doc_id, None)
        .unwrap();
    let cli_tree = client_svc
        .lock()
        .unwrap()
        .project_tree(doc_id, None)
        .unwrap();
    assert_eq!(srv_tree.heads, cli_tree.heads);
    assert_eq!(srv_tree.nodes, cli_tree.nodes);
    assert_eq!(cli_tree.nodes.len(), 3);
    assert!(cli_tree.nodes.contains_key(&base_node));
    assert!(cli_tree.nodes.contains_key(&srv_new));
    assert!(cli_tree.nodes.contains_key(&cli_new));

    // Corrupted sync_state files were rewritten with valid encoded state.
    assert_ne!(fs::read(&cli_sync_state_path).unwrap(), corrupt_payload);
    assert_ne!(fs::read(&srv_sync_state_path).unwrap(), corrupt_payload);

    // Follow-up sync reuses the healed cache cleanly.
    let followup = WeftService::sync_with_peer(&client_svc, &client, &addr, &peer_key, doc_id)
        .await
        .expect("followup sync after heal");
    assert!(followup.converged);
    assert_eq!(followup.new_heads, cli_tree.heads);

    handle.shutdown_and_wait().await;
}

#[tokio::test]
async fn test_047_wire_guards_wrong_path_malformed_json_oversized_and_read_timeout() {
    let dir_srv = TempDir::new("weft-fault-047-guards-srv");
    let dir_cli = TempDir::new("weft-fault-047-guards-cli");

    let server_svc = make_fs_service(dir_srv.path(), "Alice");
    let client_svc = make_fs_service(dir_cli.path(), "Bob");
    let server_sink = Arc::new(RecordingSink::default());

    let large_doc = {
        let mut srv = server_svc.lock().unwrap();
        let id = srv.create_document("Large Guard Doc").expect("create");
        srv.add_node(id, None, "Large Node".into(), "X".repeat(2048), None)
            .expect("add large");
        srv.flush_document(id).expect("flush");
        srv.set_doc_shared(id, true).expect("share");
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
    .expect("bind")
    .with_diagnostic_sink(server_sink.clone());
    let mut handle = server.spawn();
    let srv_addr = handle.local_addr().clone();
    let srv_url = format!("ws://{}{WS_PATH}", format_endpoint(&srv_addr));

    // 1a. Wrong WS path `/wrong` rejected by LanSyncServer with HTTP 404 + server ProtocolError event.
    let wrong_url = format!("ws://{}/wrong", format_endpoint(&srv_addr));
    let wrong_err = tokio_tungstenite::connect_async(&wrong_url)
        .await
        .expect_err("wrong WS path must be rejected");
    assert!(matches!(
        &wrong_err,
        tokio_tungstenite::tungstenite::Error::Http(resp)
            if resp.status() == http::StatusCode::NOT_FOUND
    ));
    let mut saw_wrong_path_err = false;
    for _ in 0..50 {
        if server_sink.snapshot_events().iter().any(|e| {
            matches!(
                e,
                SyncDiagnosticEvent::SyncSessionFailed {
                    error_code,
                    doc_id: None,
                    inbound: true,
                    ..
                } if error_code == "ProtocolError"
            )
        }) {
            saw_wrong_path_err = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(
        saw_wrong_path_err,
        "server must emit ProtocolError on /wrong path rejection"
    );

    // 1b. Mock HTTP 404 response on `/weft/v1` rejected by LanSyncClient as ProtocolError.
    let http_404_listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let http_404_addr = PeerAddress {
        host: "127.0.0.1".to_string(),
        port: http_404_listener.local_addr().unwrap().port(),
    };
    let http_404_task = tokio::spawn(async move {
        let (mut sock, _) = http_404_listener.accept().await.unwrap();
        let mut buf = [0u8; 1024];
        let _ = sock.read(&mut buf).await;
        let _ = sock
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\n\r\nNot Found")
            .await;
    });
    let err_404 = LanSyncClient::new(1_000)
        .list_shared_docs(&http_404_addr)
        .await
        .expect_err("HTTP 404 must fail");
    assert!(
        matches!(&err_404, WeftError::ProtocolError(msg) if msg.contains("404")),
        "expected ProtocolError containing 404, got {err_404:?}"
    );
    http_404_task.await.unwrap();

    // 2a. Server rejects malformed JSON Message::Text (both initial and mid-sync) with SyncError + ProtocolError.
    {
        let (mut raw_ws, _) = tokio_tungstenite::connect_async(&srv_url).await.unwrap();
        raw_ws
            .send(Message::Text("{not-valid-json".into()))
            .await
            .unwrap();
        let reply = raw_ws.next().await.unwrap().unwrap();
        assert!(matches!(
            decode_control_frame(reply.to_text().unwrap()).unwrap(),
            ControlFrame::SyncError { ref code, .. } if code == "ProtocolError"
        ));
    }
    {
        let (mut raw_ws, _) = tokio_tungstenite::connect_async(&srv_url).await.unwrap();
        raw_ws
            .send(Message::Text(
                encode_control_frame(&ControlFrame::SyncStart { doc_id: large_doc })
                    .unwrap()
                    .into(),
            ))
            .await
            .unwrap();
        let ack = raw_ws.next().await.unwrap().unwrap();
        assert!(matches!(
            decode_control_frame(ack.to_text().unwrap()).unwrap(),
            ControlFrame::SyncAck { accepted: true, .. }
        ));
        raw_ws
            .send(Message::Text(
                r#"{"type":"SyncEnd","converged":"nope"}"#.into(),
            ))
            .await
            .unwrap();
        let reply = raw_ws.next().await.unwrap().unwrap();
        assert!(matches!(
            decode_control_frame(reply.to_text().unwrap()).unwrap(),
            ControlFrame::SyncError { ref code, .. } if code == "ProtocolError"
        ));
    }

    // 2b. Client rejects malformed JSON Message::Text mid-exchange as ProtocolError (and evicts empty_for_sync).
    let bad_json_listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let bad_json_addr = PeerAddress {
        host: "127.0.0.1".to_string(),
        port: bad_json_listener.local_addr().unwrap().port(),
    };
    let bad_json_task = tokio::spawn(async move {
        let (stream, _) = bad_json_listener.accept().await.unwrap();
        let mut ws = accept_hdr_async(stream, require_ws_path).await.unwrap();
        let _ = ws.next().await; // SyncStart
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
        let _ = ws.next().await; // client round-1 Binary
        ws.send(Message::Text("{corrupted-json".into()))
            .await
            .unwrap();
        let _ = ws.close(None).await;
    });
    let malformed_doc = DocumentId::new();
    let err_malformed = WeftService::sync_with_peer(
        &client_svc,
        &LanSyncClient::new(1_000),
        &bad_json_addr,
        "bad-json",
        malformed_doc,
    )
    .await
    .expect_err("malformed JSON must return ProtocolError");
    assert!(
        matches!(err_malformed, WeftError::ProtocolError(_)),
        "expected ProtocolError on malformed JSON, got {err_malformed:?}"
    );
    bad_json_task.await.unwrap();
    assert_eq!(
        client_svc.lock().unwrap().project_tree(malformed_doc, None),
        Err(WeftError::DocumentNotFound(malformed_doc))
    );

    // 3a. Client configured with small `with_max_message_bytes` rejects oversized server frame.
    let small_cap_sink = Arc::new(RecordingSink::default());
    let small_cap_client = LanSyncClient::new(2_000)
        .with_max_message_bytes(256)
        .with_diagnostic_sink(small_cap_sink.clone());
    let err_client_cap = WeftService::sync_with_peer(
        &client_svc,
        &small_cap_client,
        &srv_addr,
        "small-cap",
        large_doc,
    )
    .await
    .expect_err("oversized server binary frame must exceed 256-byte cap");
    assert!(
        matches!(err_client_cap, WeftError::ProtocolError(_)),
        "expected ProtocolError when client max_message_bytes exceeded, got {err_client_cap:?}"
    );
    assert_eq!(
        client_svc.lock().unwrap().project_tree(large_doc, None),
        Err(WeftError::DocumentNotFound(large_doc))
    );
    assert!(!dir_cli
        .path()
        .join("docs")
        .join(large_doc.to_string())
        .exists());
    assert!(small_cap_sink.snapshot_events().iter().any(|e| matches!(
        e,
        SyncDiagnosticEvent::SyncSessionFailed {
            error_code,
            partial_state_saved: Some(false),
            inbound: false,
            ..
        } if error_code == "ProtocolError"
    )));

    // 3b. Server configured with small `with_max_message_bytes` rejects oversized client messages
    // (both oversized initial Text frame and oversized mid-sync Automerge Binary frame) cleanly.
    let small_doc_for_cli_upload = {
        let mut srv = server_svc.lock().unwrap();
        let id = srv.create_document("Small Baseline").expect("create");
        srv.add_node(id, None, "Tiny".into(), "ok".into(), None)
            .expect("tiny");
        srv.flush_document(id).expect("flush");
        srv.set_doc_shared(id, true).expect("share");
        id
    };
    let normal_client = LanSyncClient::new(2_000);
    WeftService::sync_with_peer(
        &client_svc,
        &normal_client,
        &srv_addr,
        "base-cap",
        small_doc_for_cli_upload,
    )
    .await
    .expect("baseline small doc sync");
    {
        let mut cli = client_svc.lock().unwrap();
        cli.add_node(
            small_doc_for_cli_upload,
            None,
            "Huge Client Node".into(),
            "B".repeat(2048),
            None,
        )
        .expect("add huge client node");
        cli.flush_document(small_doc_for_cli_upload)
            .expect("flush huge client node");
    }

    let small_srv_sink = Arc::new(RecordingSink::default());
    let small_server = LanSyncServer::bind(
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
        Arc::clone(&server_svc),
    )
    .await
    .expect("bind small cap server")
    .with_max_message_bytes(256)
    .with_diagnostic_sink(small_srv_sink.clone());
    let mut small_handle = small_server.spawn();
    let small_srv_addr = small_handle.local_addr().clone();
    let small_srv_url = format!("ws://{}{WS_PATH}", format_endpoint(&small_srv_addr));

    {
        let (mut raw_ws, _) = tokio_tungstenite::connect_async(&small_srv_url)
            .await
            .unwrap();
        let oversized_text = format!(r#"{{"type":"CatalogRequest","pad":"{}"}}"#, "A".repeat(512));
        raw_ws
            .send(Message::Text(oversized_text.into()))
            .await
            .unwrap();
        let reply = raw_ws
            .next()
            .await
            .expect("server sends SyncError")
            .expect("valid ws frame");
        assert!(matches!(
            decode_control_frame(reply.to_text().unwrap()).unwrap(),
            ControlFrame::SyncError { ref code, .. } if code == "ProtocolError"
        ));
    }
    let err_srv_bin_cap = WeftService::sync_with_peer(
        &client_svc,
        &normal_client,
        &small_srv_addr,
        "small-srv-bin",
        small_doc_for_cli_upload,
    )
    .await
    .expect_err("server max_message_bytes must reject oversized client binary frame");
    assert!(
        matches!(err_srv_bin_cap, WeftError::ProtocolError(_)),
        "expected ProtocolError from oversized client frame, got {err_srv_bin_cap:?}"
    );

    // Wait until small_srv_sink records at least two ProtocolError events (Text + Binary).
    let mut small_srv_proto_err_count = 0;
    for _ in 0..50 {
        small_srv_proto_err_count = small_srv_sink
            .snapshot_events()
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    SyncDiagnosticEvent::SyncSessionFailed {
                        error_code,
                        inbound: true,
                        ..
                    } if error_code == "ProtocolError"
                )
            })
            .count();
        if small_srv_proto_err_count >= 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(
        small_srv_proto_err_count >= 2,
        "small-cap server must emit ProtocolError on both oversized text and binary messages, got {small_srv_proto_err_count}"
    );
    // Small CatalogRequest still succeeds on small_server!
    let small_docs = LanSyncClient::new(1_000)
        .list_shared_docs(&small_srv_addr)
        .await
        .expect("server stays healthy after oversized rejections");
    assert_eq!(small_docs.len(), 2);
    small_handle.shutdown_and_wait().await;

    // 4a. Read timeout (`with_io_timeout_ms`) mid-exchange on client (pre-payload AND post-1-frame).
    let timeout_listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let timeout_addr = PeerAddress {
        host: "127.0.0.1".to_string(),
        port: timeout_listener.local_addr().unwrap().port(),
    };
    let timeout_hold = Arc::new(Notify::new());
    let timeout_hold_srv = Arc::clone(&timeout_hold);
    let timeout_task = tokio::spawn(async move {
        let (stream, _) = timeout_listener.accept().await.unwrap();
        let mut ws = accept_hdr_async(stream, require_ws_path).await.unwrap();
        let _ = ws.next().await; // SyncStart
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
        let _ = ws.next().await; // client round-1 Binary
        timeout_hold_srv.notified().await;
    });

    let timeout_doc = DocumentId::new();
    let timeout_client = LanSyncClient::new(1_000).with_io_timeout_ms(120);
    let t_start = Instant::now();
    let err_timeout = WeftService::sync_with_peer(
        &client_svc,
        &timeout_client,
        &timeout_addr,
        "timeout-peer",
        timeout_doc,
    )
    .await
    .expect_err("read timeout mid-exchange must fail");
    assert!(
        matches!(
            err_timeout,
            WeftError::TransportInterrupted {
                partial_state_saved: false,
                ..
            }
        ),
        "expected TransportInterrupted on pre-payload read timeout, got {err_timeout:?}"
    );
    assert!(t_start.elapsed() < Duration::from_secs(2));
    assert_eq!(
        client_svc.lock().unwrap().project_tree(timeout_doc, None),
        Err(WeftError::DocumentNotFound(timeout_doc))
    );
    timeout_hold.notify_one();
    timeout_task.await.unwrap();

    // Post-1-binary-frame read timeout on client preserves partial state (`partial_state_saved: true`).
    let post_timeout_listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let post_timeout_addr = PeerAddress {
        host: "127.0.0.1".to_string(),
        port: post_timeout_listener.local_addr().unwrap().port(),
    };
    let post_hold = Arc::new(Notify::new());
    let post_hold_srv = Arc::clone(&post_hold);
    let srv_svc_for_post_timeout = Arc::clone(&server_svc);
    let post_timeout_task = tokio::spawn(async move {
        let (stream, _) = post_timeout_listener.accept().await.unwrap();
        let mut ws = accept_hdr_async(stream, require_ws_path).await.unwrap();
        let _ = ws.next().await; // SyncStart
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
        let mut sess = WeftService::open_inbound_sync_session(
            srv_svc_for_post_timeout,
            "post-timeout".into(),
            large_doc,
        )
        .unwrap();
        let Message::Binary(c1) = ws.next().await.unwrap().unwrap() else {
            panic!("expected client round-1 binary");
        };
        sess.receive_message(&c1).unwrap();
        let s1 = sess.generate_next_message().unwrap().unwrap();
        ws.send(Message::Binary(s1.into())).await.unwrap();
        let _ = ws.next().await; // client round-2 frame after persisting s1
                                 // Now hang silently so client hits io_timeout_ms waiting for round-2 server reply!
        post_hold_srv.notified().await;
    });

    let err_post_timeout = WeftService::sync_with_peer(
        &client_svc,
        &timeout_client,
        &post_timeout_addr,
        "post-timeout",
        large_doc,
    )
    .await
    .expect_err("read timeout after 1 binary frame must fail");
    assert!(
        matches!(
            err_post_timeout,
            WeftError::TransportInterrupted {
                partial_state_saved: true,
                ..
            }
        ),
        "expected TransportInterrupted {{ partial_state_saved: true }} on mid-exchange read timeout, got {err_post_timeout:?}"
    );
    assert_eq!(
        client_svc
            .lock()
            .unwrap()
            .project_tree(large_doc, None)
            .unwrap()
            .nodes
            .len(),
        1
    );
    post_hold.notify_one();
    post_timeout_task.await.unwrap();

    // 4b. Server read timeout (`with_io_timeout_ms`) mid-exchange when client goes silent.
    let timeout_srv_sink = Arc::new(RecordingSink::default());
    let timeout_server = LanSyncServer::bind(
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
        Arc::clone(&server_svc),
    )
    .await
    .expect("bind timeout server")
    .with_io_timeout_ms(120)
    .with_diagnostic_sink(timeout_srv_sink.clone());
    let mut timeout_srv_handle = timeout_server.spawn();
    let timeout_srv_url = format!(
        "ws://{}{WS_PATH}",
        format_endpoint(timeout_srv_handle.local_addr())
    );
    {
        let (mut silent_ws, _) = tokio_tungstenite::connect_async(&timeout_srv_url)
            .await
            .unwrap();
        silent_ws
            .send(Message::Text(
                encode_control_frame(&ControlFrame::SyncStart { doc_id: large_doc })
                    .unwrap()
                    .into(),
            ))
            .await
            .unwrap();
        let _ack = silent_ws.next().await.unwrap().unwrap();
        // Wait for server io_timeout to trigger and close.
        let _ = silent_ws.next().await;
    }
    let mut saw_srv_timeout = false;
    for _ in 0..50 {
        if timeout_srv_sink.snapshot_events().iter().any(|e| {
            matches!(
                e,
                SyncDiagnosticEvent::SyncSessionFailed {
                    error_code,
                    inbound: true,
                    ..
                } if error_code == "TransportInterrupted"
            )
        }) {
            saw_srv_timeout = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(
        saw_srv_timeout,
        "server must emit TransportInterrupted on mid-exchange read timeout"
    );
    timeout_srv_handle.shutdown_and_wait().await;

    // Confirm main server recorded ProtocolError events and stays functional.
    handle.shutdown_and_wait().await;
    let srv_events = server_sink.snapshot_events();
    assert!(srv_events.iter().any(|e| matches!(
        e,
        SyncDiagnosticEvent::SyncSessionFailed {
            error_code,
            inbound: true,
            ..
        } if error_code == "ProtocolError"
    )));
}

#[tokio::test]
async fn test_042_redacted_diagnostics_canary_audit() {
    const CANARY_DOC_TITLE: &str = "SECRET_DOC_TITLE_999";
    const CANARY_PRIVATE_DOC_TITLE: &str = "SECRET_PRIVATE_DOC_TITLE_999";
    const CANARY_NODE_BODY: &str = "SECRET_NODE_BODY_999";
    const CANARY_RATIONALE: &str = "SECRET_RATIONALE_999";
    const CANARY_ACTOR_NAME: &str = "SECRET_ACTOR_NAME_999";
    const CANARY_NODE_TITLE: &str = "SECRET_NODE_TITLE_999";

    let dir_srv = TempDir::new("weft-fault-042-srv");
    let dir_cli = TempDir::new("weft-fault-042-cli");

    let server_svc = make_fs_service(dir_srv.path(), CANARY_ACTOR_NAME);
    let client_svc = make_fs_service(dir_cli.path(), &format!("{CANARY_ACTOR_NAME}_CLIENT"));

    let (shared_doc, private_doc) = {
        let mut srv = server_svc.lock().unwrap();
        let s = srv
            .create_document(CANARY_DOC_TITLE)
            .expect("create shared");
        srv.add_node(
            s,
            None,
            CANARY_NODE_TITLE.into(),
            CANARY_NODE_BODY.into(),
            None,
        )
        .expect("add shared node");
        srv.add_rationale_checkpoint(s, None, None, CANARY_RATIONALE.into())
            .expect("add rationale");
        srv.set_doc_shared(s, true).expect("share doc");

        let p = srv
            .create_document(CANARY_PRIVATE_DOC_TITLE)
            .expect("create private");
        srv.add_node(
            p,
            None,
            CANARY_NODE_TITLE.into(),
            CANARY_NODE_BODY.into(),
            None,
        )
        .expect("add private node");
        srv.flush_document(p).expect("flush private");
        (s, p)
    };

    let server_sink = Arc::new(RecordingSink::default());
    let client_sink = Arc::new(RecordingSink::default());

    let server = LanSyncServer::bind(
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
        Arc::clone(&server_svc),
    )
    .await
    .expect("bind")
    .with_diagnostic_sink(server_sink.clone());
    let mut handle = server.spawn();
    let srv_addr = handle.local_addr().clone();
    let peer_key = format_endpoint(&srv_addr);

    let client = LanSyncClient::new(2_000)
        .with_io_timeout_ms(2_000)
        .with_diagnostic_sink(client_sink.clone());

    // 1. Catalog query
    let catalog = client
        .list_shared_docs(&srv_addr)
        .await
        .expect("catalog succeeds");
    assert_eq!(catalog.len(), 1);
    assert_eq!(catalog[0].title, CANARY_DOC_TITLE);

    // 2. Successful bidirectional sync with canary doc, node body, rationale, and actor name
    let ok_outcome =
        WeftService::sync_with_peer(&client_svc, &client, &srv_addr, &peer_key, shared_doc)
            .await
            .expect("sync succeeds");
    assert!(ok_outcome.converged);

    {
        let mut cli = client_svc.lock().unwrap();
        cli.add_node(
            shared_doc,
            None,
            CANARY_NODE_TITLE.into(),
            format!("{CANARY_NODE_BODY}_REPLY"),
            None,
        )
        .expect("cli add");
        cli.add_rationale_checkpoint(shared_doc, None, None, format!("{CANARY_RATIONALE}_REPLY"))
            .expect("cli rationale");
    }
    let ok_outcome_2 =
        WeftService::sync_with_peer(&client_svc, &client, &srv_addr, &peer_key, shared_doc)
            .await
            .expect("bidirectional canary sync");
    assert!(ok_outcome_2.converged);

    // 3. Unshared document rejection
    let rej_err =
        WeftService::sync_with_peer(&client_svc, &client, &srv_addr, &peer_key, private_doc)
            .await
            .expect_err("unshared doc rejected");
    assert!(matches!(rej_err, WeftError::ProtocolError(_)));

    // 4. Interrupted sync flow over fault WS peer
    let fault_listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let fault_addr = PeerAddress {
        host: "127.0.0.1".to_string(),
        port: fault_listener.local_addr().unwrap().port(),
    };
    let srv_for_fault = Arc::clone(&server_svc);
    let fault_task = tokio::spawn(async move {
        let (stream, _) = fault_listener.accept().await.unwrap();
        let mut ws = accept_hdr_async(stream, require_ws_path).await.unwrap();
        let _ = ws.next().await; // SyncStart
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
        let mut sess =
            WeftService::open_inbound_sync_session(srv_for_fault, "fault".into(), shared_doc)
                .unwrap();
        if let Some(Ok(Message::Binary(bytes))) = ws.next().await {
            let _ = sess.receive_message(&bytes);
        }
        drop(ws);
    });
    let interrupted =
        WeftService::sync_with_peer(&client_svc, &client, &fault_addr, &peer_key, shared_doc)
            .await
            .expect_err("interrupted canary sync");
    assert!(matches!(
        interrupted,
        WeftError::TransportInterrupted { .. }
    ));
    fault_task.await.unwrap();

    handle.shutdown_and_wait().await;

    let server_events = server_sink.snapshot_events();
    let client_events = client_sink.snapshot_events();

    assert!(server_events
        .iter()
        .any(|e| matches!(e, SyncDiagnosticEvent::ServerListening { .. })));
    assert!(server_events
        .iter()
        .any(|e| matches!(e, SyncDiagnosticEvent::CatalogServed { .. })));
    assert!(server_events
        .iter()
        .any(|e| matches!(e, SyncDiagnosticEvent::SyncSessionCompleted { .. })));
    assert!(server_events
        .iter()
        .any(|e| matches!(e, SyncDiagnosticEvent::SyncSessionFailed { .. })));
    assert!(server_events
        .iter()
        .any(|e| matches!(e, SyncDiagnosticEvent::ServerStopped { .. })));

    assert!(client_events
        .iter()
        .any(|e| matches!(e, SyncDiagnosticEvent::CatalogFetched { .. })));
    assert!(client_events
        .iter()
        .any(|e| matches!(e, SyncDiagnosticEvent::SyncSessionCompleted { .. })));
    assert!(client_events
        .iter()
        .any(|e| matches!(e, SyncDiagnosticEvent::SyncSessionFailed { .. })));

    let mut all_serialized = Vec::new();
    for event in server_events.iter().chain(client_events.iter()) {
        all_serialized.push(format_redacted_line(event));
        all_serialized.push(format!("{event:?}"));
        all_serialized.push(serde_json::to_string(event).unwrap());
    }
    all_serialized.extend(server_sink.snapshot_lines());
    all_serialized.extend(client_sink.snapshot_lines());
    let corpus = all_serialized.join("\n");

    for canary in [
        CANARY_DOC_TITLE,
        CANARY_PRIVATE_DOC_TITLE,
        CANARY_NODE_BODY,
        CANARY_RATIONALE,
        CANARY_ACTOR_NAME,
        CANARY_NODE_TITLE,
    ] {
        assert!(
            !corpus.contains(canary),
            "diagnostic output leaked canary `{canary}`:\n{corpus}"
        );
    }
}
