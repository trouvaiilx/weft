//! Stage 6f live collaboration over iroh (`FR-037`..`FR-046`, `ADR-0011`), on loopback with
//! relays off: joining by invite, convergence across a three-peer mesh, presence, checkpoint
//! notices and review digests that fill in without a manual sync.

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use weft_core::{DocumentId, InMemoryStore, NodeId, RationaleStatus, WeftService};
use weft_sync::live::{
    generate_secret_key, ActivityKind, Invite, LiveConfig, LiveEvent, LiveEventSink, LiveNode,
    LiveRelay, PathKind, PresenceField, PresenceUpdate,
};

type Service = Arc<Mutex<WeftService<InMemoryStore>>>;

#[derive(Default)]
struct Recorder {
    events: Mutex<Vec<LiveEvent>>,
}

impl LiveEventSink for Recorder {
    fn emit(&self, event: LiveEvent) {
        self.events.lock().unwrap().push(event);
    }
}

impl Recorder {
    fn any(&self, pred: impl Fn(&LiveEvent) -> bool) -> bool {
        self.events.lock().unwrap().iter().any(pred)
    }
}

struct Peer {
    svc: Service,
    node: LiveNode<InMemoryStore>,
    events: Arc<Recorder>,
}

async fn peer(name: &str) -> Peer {
    let mut svc = WeftService::new(InMemoryStore::new()).expect("service");
    svc.set_local_profile(name.to_string()).expect("profile");
    let svc = Arc::new(Mutex::new(svc));
    let events = Arc::new(Recorder::default());
    let node = LiveNode::start(
        LiveConfig {
            secret_key: generate_secret_key(),
            relay: LiveRelay::Disabled,
            loopback_only: true,
            port: 0,
        },
        Arc::clone(&svc),
        events.clone(),
    )
    .await
    .expect("start live node");
    Peer { svc, node, events }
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
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("timed out waiting for: {what}");
}

fn body(svc: &Service, doc_id: DocumentId, node: NodeId) -> Option<String> {
    let svc = svc.lock().unwrap();
    let tree = svc.project_tree(doc_id, None).ok()?;
    tree.nodes.get(&node).map(|n| n.body.clone())
}

fn title(svc: &Service, doc_id: DocumentId, node: NodeId) -> Option<String> {
    let svc = svc.lock().unwrap();
    let tree = svc.project_tree(doc_id, None).ok()?;
    tree.nodes.get(&node).map(|n| n.title.clone())
}

/// Avery's document with one section, put live.
async fn hosted() -> (Peer, DocumentId, NodeId, String) {
    let avery = peer("Avery").await;
    let (doc_id, node) = {
        let mut svc = avery.svc.lock().unwrap();
        let doc_id = svc.create_document("Hackathon").expect("create");
        let node = svc
            .add_node(doc_id, None, "Catering".into(), "Pizza for 40".into(), None)
            .expect("node");
        svc.flush_document(doc_id).expect("flush");
        (doc_id, node)
    };
    let invite = avery
        .node
        .go_live(doc_id, "Hackathon".into(), None)
        .await
        .expect("go live");
    (avery, doc_id, node, invite)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_join_fetches_the_document_and_edits_flow_both_ways_into_the_digest() {
    let (avery, doc_id, node, invite) = hosted().await;
    let noor = peer("Noor").await;

    let joined = noor.node.join(&invite).await.expect("join");
    assert_eq!(joined, doc_id);
    assert_eq!(
        body(&noor.svc, doc_id, node).as_deref(),
        Some("Pizza for 40")
    );
    assert!(noor.events.any(|e| matches!(e, LiveEvent::Joined { .. })));
    // A joiner starts with nothing to review: the whole document is not "changes".
    let digest = noor
        .svc
        .lock()
        .unwrap()
        .compute_digest(doc_id, None)
        .expect("digest");
    assert_eq!(digest.review_item_count(), 0);

    // Avery types; Noor sees it, and it is in Noor's digest with no Sync button pressed.
    avery
        .svc
        .lock()
        .unwrap()
        .edit_node_body(doc_id, node, "Pizza for 50")
        .expect("edit");
    avery.node.local_change(doc_id);
    eventually("Noor receives Avery's edit", || async {
        body(&noor.svc, doc_id, node).as_deref() == Some("Pizza for 50")
    })
    .await;
    eventually("Noor's UI is told", || async {
        noor.events
            .any(|e| matches!(e, LiveEvent::DocChanged { .. }))
    })
    .await;
    let digest = noor
        .svc
        .lock()
        .unwrap()
        .compute_digest(doc_id, None)
        .expect("digest");
    assert_eq!(
        digest.entries.len(),
        1,
        "Avery's edit is reviewable at once"
    );

    // At the same time Noor renames the section; both edits survive on both sides.
    noor.svc
        .lock()
        .unwrap()
        .rename_node(doc_id, node, "Food".into())
        .expect("rename");
    noor.node.local_change(doc_id);
    eventually("Avery receives Noor's rename", || async {
        title(&avery.svc, doc_id, node).as_deref() == Some("Food")
    })
    .await;
    assert_eq!(
        body(&avery.svc, doc_id, node).as_deref(),
        Some("Pizza for 50")
    );
    let digest = avery
        .svc
        .lock()
        .unwrap()
        .compute_digest(doc_id, None)
        .expect("digest");
    assert_eq!(
        digest.entries.len(),
        1,
        "Noor's rename is reviewable at once"
    );

    noor.node.shutdown().await;
    avery.node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn three_peers_form_a_mesh_from_one_invite() {
    let (avery, doc_id, node, invite) = hosted().await;
    let noor = peer("Noor").await;
    let kai = peer("Kai").await;
    noor.node.join(&invite).await.expect("noor joins");
    kai.node.join(&invite).await.expect("kai joins");

    // Kai learned of Noor from Avery and the two linked directly.
    for p in [&avery, &noor, &kai] {
        eventually("everyone is linked to both others", || async {
            p.node.statuses().iter().any(|s| {
                s.doc_id == doc_id
                    && s.members.len() == 2
                    && s.members.iter().all(|m| m.path == PathKind::Lan)
            })
        })
        .await;
    }
    let names: Vec<String> = kai.node.statuses()[0]
        .members
        .iter()
        .map(|m| m.name.clone())
        .collect();
    assert!(names.contains(&"Avery".to_string()) && names.contains(&"Noor".to_string()));

    // Concurrent edits from all three converge everywhere.
    for (p, text) in [(&avery, "A "), (&noor, "N "), (&kai, "K ")] {
        let current = body(&p.svc, doc_id, node).unwrap();
        p.svc
            .lock()
            .unwrap()
            .edit_node_body(doc_id, node, &format!("{text}{current}"))
            .expect("edit");
        p.node.local_change(doc_id);
    }
    eventually("all three bodies converge with every edit", || async {
        let bodies: Vec<String> = [&avery, &noor, &kai]
            .iter()
            .map(|p| body(&p.svc, doc_id, node).unwrap())
            .collect();
        bodies.iter().all(|b| b == &bodies[0])
            && ["A ", "N ", "K "].iter().all(|t| bodies[0].contains(t))
    })
    .await;

    for p in [kai, noor, avery] {
        p.node.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_wrong_secret_is_rejected_and_leaves_nothing_behind() {
    let (avery, doc_id, _node, invite) = hosted().await;
    let eve = peer("Eve").await;
    let mut forged = Invite::decode(&invite).expect("decode");
    forged.secret = "ab".repeat(32);
    let err = eve.node.join(&forged.encode()).await.expect_err("rejected");
    assert!(!format!("{err}").contains(&"ab".repeat(32)));
    assert!(!eve.node.is_live(doc_id));
    assert!(eve
        .svc
        .lock()
        .unwrap()
        .list_documents()
        .expect("list")
        .is_empty());
    assert!(avery.node.statuses()[0].members.is_empty());

    eve.node.shutdown().await;
    avery.node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn presence_and_checkpoint_notes_reach_the_room() {
    let (avery, doc_id, node, invite) = hosted().await;
    let noor = peer("Noor").await;
    noor.node.join(&invite).await.expect("join");

    // Noor's caret after "Pizza" in the body.
    noor.node.update_presence(
        doc_id,
        PresenceUpdate {
            node_id: Some(node),
            field: Some(PresenceField::Body),
            anchor: Some(5),
            head: Some(5),
            typing: false,
        },
    );
    eventually("Avery sees Noor's caret", || async {
        avery
            .node
            .presence(doc_id)
            .iter()
            .any(|p| p.name == "Noor" && p.node_id == Some(node) && p.head == Some(5))
    })
    .await;
    // Avery inserts before it; the caret stays after "Pizza".
    avery
        .svc
        .lock()
        .unwrap()
        .edit_node_body(doc_id, node, "Hot Pizza for 40")
        .expect("edit");
    avery.node.local_change(doc_id);
    eventually("Noor's caret moves with the text", || async {
        avery
            .node
            .presence(doc_id)
            .iter()
            .any(|p| p.name == "Noor" && p.head == Some(9))
    })
    .await;

    // Avery saves a checkpoint: Noor gets the notice and the note is in Noor's digest.
    eventually("Noor has the edit", || async {
        body(&noor.svc, doc_id, node).as_deref() == Some("Hot Pizza for 40")
    })
    .await;
    {
        let mut svc = avery.svc.lock().unwrap();
        svc.add_rationale_checkpoint(doc_id, None, None, "Warm food is cheaper".into())
            .expect("checkpoint");
    }
    avery.node.local_change(doc_id);
    avery.node.send_activity(
        doc_id,
        ActivityKind::Checkpoint {
            note: "Warm food is cheaper".into(),
        },
    );
    eventually("Noor gets the checkpoint notice", || async {
        noor.events.any(|e| {
            matches!(e, LiveEvent::Activity { name, activity: ActivityKind::Checkpoint { note }, .. }
                if name == "Avery" && note == "Warm food is cheaper")
        })
    })
    .await;
    eventually("the note is in Noor's digest", || async {
        let digest = noor.svc.lock().unwrap().compute_digest(doc_id, None).expect("digest");
        digest.entries.iter().any(|e| {
            e.rationales.iter().any(|r| {
                matches!(r, RationaleStatus::Provided { note, .. } if note == "Warm food is cheaper")
            })
        })
    })
    .await;

    // Noor leaves: Avery gets a notice and Noor's caret goes away.
    noor.node.stop(doc_id);
    eventually("Avery hears Noor left", || async {
        avery.events.any(|e| {
            matches!(e, LiveEvent::Activity { name, activity: ActivityKind::Left, .. } if name == "Noor")
        }) && avery.node.presence(doc_id).is_empty()
    })
    .await;

    noor.node.shutdown().await;
    avery.node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_reset_invite_locks_out_the_old_code() {
    let (avery, doc_id, _node, invite) = hosted().await;
    let fresh = avery.node.reset_invite(doc_id).expect("reset");
    assert_ne!(fresh, invite);
    let noor = peer("Noor").await;
    assert!(noor.node.join(&invite).await.is_err());
    noor.node.join(&fresh).await.expect("new code works");

    noor.node.shutdown().await;
    avery.node.shutdown().await;
}
