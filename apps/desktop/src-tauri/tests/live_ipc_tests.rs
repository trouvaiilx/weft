//! Stage 6f over the desktop IPC layer: going live, previewing and joining an invite, typing
//! reaching the other side's tree and digest within the live cadence, checkpoint notices,
//! base-aware body writes, resuming live documents after a restart, and the refresh event a
//! peer's on-demand LAN sync now sends (`FR-037`..`FR-046`).

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use uuid::Uuid;
use weft_core::{
    BlockType, BodyBlock, DocumentId, InlineMarks, InlineSpan, PeerAddress, RationaleStatus,
};
use weft_desktop::commands::{
    add_node_impl, add_rationale_checkpoint_impl, compute_digest_impl, create_document_impl,
    edit_node_body_blocks_impl, get_projected_tree_impl, live_go_impl, live_invite_impl,
    live_join_impl, live_overview_impl, live_presence_impl, live_stop_impl,
    live_update_presence_impl, preview_invite_impl, set_doc_shared_impl, set_local_profile_impl,
    sync_with_peer_impl,
};
use weft_desktop::live::{LiveOptions, UiEmitter, LIVE_EVENT, SYNC_APPLIED_EVENT};
use weft_desktop::AppState;
use weft_sync::live::{Invite, LiveRelay, PresenceField, PresenceUpdate};

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("{prefix}-{}", Uuid::new_v4()));
        fs::create_dir_all(&path).expect("temp dir");
        Self(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct Recorder(Mutex<Vec<(String, serde_json::Value)>>);

impl UiEmitter for Recorder {
    fn emit_json(&self, event: &str, payload: serde_json::Value) {
        self.0.lock().unwrap().push((event.to_string(), payload));
    }
}

impl Recorder {
    fn any(&self, event: &str, pred: impl Fn(&serde_json::Value) -> bool) -> bool {
        self.0
            .lock()
            .unwrap()
            .iter()
            .any(|(name, payload)| name == event && pred(payload))
    }
}

fn loopback() -> PeerAddress {
    PeerAddress {
        host: "127.0.0.1".into(),
        port: 0,
    }
}

async fn app(dir: &TempDir, name: &str) -> (AppState, Arc<Recorder>) {
    let state = AppState::bootstrap_with(
        dir.path().to_path_buf(),
        loopback(),
        LiveOptions {
            relay: LiveRelay::Disabled,
            loopback_only: true,
        },
    )
    .await
    .expect("bootstrap");
    let recorder = Arc::new(Recorder::default());
    state.events.attach(recorder.clone());
    set_local_profile_impl(&state, name.into()).expect("profile");
    (state, recorder)
}

async fn eventually<F, Fut>(what: &str, mut check: F)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if check().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("timed out waiting for: {what}");
}

fn para(text: &str) -> BodyBlock {
    BodyBlock {
        block_type: BlockType::Paragraph,
        level: None,
        parents: Vec::new(),
        spans: vec![InlineSpan {
            text: text.into(),
            marks: InlineMarks::default(),
        }],
    }
}

fn body(state: &AppState, doc_id: DocumentId, node: weft_core::NodeId) -> String {
    get_projected_tree_impl(state, doc_id)
        .map(|t| {
            t.nodes
                .get(&node)
                .map(|n| n.body.clone())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn live_editing_over_ipc_reaches_the_other_digest_without_a_sync() {
    let (dir_a, dir_b) = (TempDir::new("weft-live-a"), TempDir::new("weft-live-b"));
    let (avery, avery_events) = app(&dir_a, "Avery").await;
    let (noor, noor_events) = app(&dir_b, "Noor").await;

    let doc_id = create_document_impl(&avery, "Hackathon".into()).expect("create");
    let node = add_node_impl(
        &avery,
        doc_id,
        None,
        "Catering".into(),
        "Pizza".into(),
        None,
    )
    .expect("node");
    assert!(
        live_overview_impl(&avery).endpoint_id.is_none(),
        "no network before going live"
    );

    let session = live_go_impl(&avery, doc_id).await.expect("go live");
    assert!(session.invite.starts_with("weft:"));
    assert_eq!(
        live_invite_impl(&avery, doc_id).expect("invite"),
        Some(session.invite.clone())
    );

    let preview = preview_invite_impl(&noor, session.invite.clone()).expect("preview");
    assert_eq!(preview.title, "Hackathon");
    assert_eq!(preview.inviter_name, "Avery");
    assert!(!preview.already_here);
    let err = preview_invite_impl(&noor, "weft:nonsense".into()).expect_err("bad code");
    assert!(err.message.starts_with("That is not a Weft invite code"));

    let joined = live_join_impl(&noor, session.invite.clone())
        .await
        .expect("join");
    assert_eq!(joined, doc_id);
    assert_eq!(body(&noor, doc_id, node), "Pizza");

    // Avery types (a debounced edit): it reaches Noor on the live cadence, long before the
    // 600 ms debounce would have committed it, and lands in Noor's digest.
    let started = Instant::now();
    edit_node_body_blocks_impl(&avery, doc_id, node, vec![para("Pizza for 40")], None)
        .expect("edit");
    eventually("Noor sees Avery typing", || async {
        body(&noor, doc_id, node) == "Pizza for 40"
    })
    .await;
    assert!(
        started.elapsed() < Duration::from_millis(600),
        "{:?}",
        started.elapsed()
    );
    eventually("Noor's webview is told", || async {
        noor_events.any(LIVE_EVENT, |p| p["type"] == "doc_changed")
    })
    .await;
    let digest = compute_digest_impl(&noor, doc_id, None).expect("digest");
    assert_eq!(digest.entries.len(), 1);

    // Noor's editor still shows "Pizza" (its base) and appends; Avery's words survive.
    let merged = edit_node_body_blocks_impl(
        &noor,
        doc_id,
        node,
        vec![para("Pizza, vegan")],
        Some(vec![para("Pizza")]),
    )
    .expect("stale write");
    let merged = merged.expect("merged body returned to the editor");
    assert_eq!(merged[0].spans[0].text, "Pizza for 40, vegan");

    // Presence: Noor's caret shows up for Avery with Noor's name.
    live_update_presence_impl(
        &noor,
        doc_id,
        PresenceUpdate {
            node_id: Some(node),
            field: Some(PresenceField::Body),
            anchor: Some(2),
            head: Some(2),
            typing: true,
        },
    );
    eventually("Avery sees Noor's caret", || async {
        live_presence_impl(&avery, doc_id)
            .iter()
            .any(|p| p.name == "Noor" && p.head == Some(2) && p.typing)
    })
    .await;

    // Noor saves a checkpoint: Avery gets the notice and the note is in Avery's digest.
    add_rationale_checkpoint_impl(&noor, doc_id, None, None, "Vegan option for 12".into())
        .expect("checkpoint");
    eventually("Avery is told about the checkpoint", || async {
        avery_events.any(LIVE_EVENT, |p| {
            p["type"] == "activity"
                && p["name"] == "Noor"
                && p["activity"]["kind"] == "checkpoint"
                && p["activity"]["note"] == "Vegan option for 12"
        })
    })
    .await;
    eventually("the note is in Avery's digest", || async {
        compute_digest_impl(&avery, doc_id, None)
            .expect("digest")
            .entries
            .iter()
            .any(|e| {
                e.rationales.iter().any(|r| {
                    matches!(r, RationaleStatus::Provided { note, .. } if note == "Vegan option for 12")
                })
            })
    })
    .await;

    // Noor leaves; Avery is told.
    live_stop_impl(&noor, doc_id).expect("stop");
    eventually("Avery hears Noor left", || async {
        avery_events.any(LIVE_EVENT, |p| {
            p["type"] == "activity" && p["activity"]["kind"] == "left"
        })
    })
    .await;

    // Avery restarts: the document goes live again with the same identity and invite.
    let endpoint = live_overview_impl(&avery).endpoint_id.expect("started");
    avery.live.close().await;
    avery.shutdown();
    noor.shutdown();
    drop(avery);
    let (avery, _events) = app(&dir_a, "Avery").await;
    avery.live.resume_saved().await;
    let overview = live_overview_impl(&avery);
    assert_eq!(overview.endpoint_id.as_deref(), Some(endpoint.as_str()));
    assert_eq!(overview.rooms.len(), 1);
    assert_eq!(overview.rooms[0].doc_id, doc_id);
    let again = live_invite_impl(&avery, doc_id)
        .expect("invite")
        .expect("live");
    let (before, after) = (
        Invite::decode(&session.invite).expect("decode"),
        Invite::decode(&again).expect("decode"),
    );
    assert_eq!(after.secret, before.secret, "the room secret is kept");
    assert_eq!(
        after.inviter, before.inviter,
        "same identity and port: earlier invites work"
    );
    avery.shutdown();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_inbound_lan_sync_tells_the_webview_to_refresh() {
    let (dir_a, dir_b) = (TempDir::new("weft-sync-a"), TempDir::new("weft-sync-b"));
    let (avery, avery_events) = app(&dir_a, "Avery").await;
    let (noor, _) = app(&dir_b, "Noor").await;
    let doc_id = create_document_impl(&avery, "Plan".into()).expect("create");
    set_doc_shared_impl(&avery, doc_id, true).expect("share");

    let (host, port) = avery.local_listen_addr.rsplit_once(':').expect("host:port");
    let addr = PeerAddress {
        host: host.trim_matches(['[', ']']).to_string(),
        port: port.parse().expect("port"),
    };
    sync_with_peer_impl(&noor, addr, doc_id)
        .await
        .expect("sync");
    eventually("Avery's webview hears about the inbound sync", || async {
        avery_events.any(SYNC_APPLIED_EVENT, |p| {
            p["doc_id"] == serde_json::to_value(doc_id).unwrap()
        })
    })
    .await;
    avery.shutdown();
    noor.shutdown();
}
