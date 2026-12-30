//! Stage 6f live collaboration over iroh (`FR-037`..`FR-046`, `ADR-0011`), on loopback with
//! relays off: joining by invite, convergence across a three-peer mesh, presence, checkpoint
//! notices and review digests that fill in without a manual sync.

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use automerge::ChangeHash;
use weft_core::{
    DocumentId, InMemoryStore, LocalProfile, LocalStore, LocalUserId, NodeId, RationaleStatus,
    SyncRoundHandler, WeftError, WeftService,
};
use weft_sync::live::{
    generate_secret_key, ActivityKind, GoneLive, Invite, LiveConfig, LiveEvent, LiveEventSink,
    LiveNode, LiveRelay, LiveStart, PathKind, PresenceField, PresenceUpdate, REJECT_BAD_INVITE,
    REJECT_NOT_LIVE,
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
    key: [u8; 32],
}

async fn peer(name: &str) -> Peer {
    let mut svc = WeftService::new(InMemoryStore::new()).expect("service");
    svc.set_local_profile(name.to_string()).expect("profile");
    let svc = Arc::new(Mutex::new(svc));
    let events = Arc::new(Recorder::default());
    let key = generate_secret_key();
    let node = start_node(&svc, &events, key).await;
    Peer {
        svc,
        node,
        events,
        key,
    }
}

async fn start_node<S: LocalStore + 'static>(
    svc: &Arc<Mutex<WeftService<S>>>,
    events: &Arc<Recorder>,
    secret_key: [u8; 32],
) -> LiveNode<S> {
    LiveNode::start(
        LiveConfig {
            secret_key,
            relay: LiveRelay::Disabled,
            loopback_only: true,
            port: 0,
        },
        Arc::clone(svc),
        events.clone(),
    )
    .await
    .expect("start live node")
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

fn body<S: LocalStore>(
    svc: &Mutex<WeftService<S>>,
    doc_id: DocumentId,
    node: NodeId,
) -> Option<String> {
    let svc = svc.lock().unwrap();
    let tree = svc.project_tree(doc_id, None).ok()?;
    tree.nodes.get(&node).map(|n| n.body.clone())
}

fn title<S: LocalStore>(
    svc: &Mutex<WeftService<S>>,
    doc_id: DocumentId,
    node: NodeId,
) -> Option<String> {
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
        .go_live(doc_id, "Hackathon".into(), false)
        .await
        .expect("go live")
        .invite
        .expect("invite");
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
    // Sent just after `join` is let go, so it can come a moment later.
    eventually("Noor's UI is told about the join", || async {
        noor.events.any(|e| matches!(e, LiveEvent::Joined { .. }))
    })
    .await;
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
        {
            // One lock for both: an edit arriving in between would be overwritten, as this
            // write carries no base (`FR-044`).
            let mut svc = p.svc.lock().unwrap();
            let current = svc.project_tree(doc_id, None).unwrap().nodes[&node]
                .body
                .clone();
            svc.edit_node_body(doc_id, node, &format!("{text}{current}"))
                .expect("edit");
        }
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

fn names(p: &Peer, doc_id: DocumentId) -> Vec<(String, PathKind)> {
    p.node
        .statuses()
        .iter()
        .find(|s| s.doc_id == doc_id)
        .map(|s| s.members.iter().map(|m| (m.name.clone(), m.path)).collect())
        .unwrap_or_default()
}

async fn linked(p: &Peer, doc_id: DocumentId, with: &[&str]) {
    eventually(&format!("linked with {with:?}"), || async {
        let mut seen = names(p, doc_id);
        seen.sort_by(|a, b| a.0.cmp(&b.0));
        seen.len() == with.len()
            && seen
                .iter()
                .zip(with)
                .all(|((name, path), want)| name == want && *path == PathKind::Lan)
    })
    .await;
}

async fn go_live_again(p: &Peer, doc_id: DocumentId) -> GoneLive {
    p.node
        .go_live(doc_id, "Hackathon".into(), false)
        .await
        .expect("go live again")
}

/// The report of 2026-12-22: someone who stops live was shown to the others as reconnecting,
/// and going live again made a new code that reached nobody.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stopping_leaves_the_list_and_going_live_again_reconnects_with_the_same_code() {
    let (avery, doc_id, node, invite) = hosted().await;
    let noor = peer("Noor").await;
    let kai = peer("Kai").await;
    noor.node.join(&invite).await.expect("noor joins");
    kai.node.join(&invite).await.expect("kai joins");
    linked(&noor, doc_id, &["Avery", "Kai"]).await;
    linked(&kai, doc_id, &["Avery", "Noor"]).await;

    // Avery stops: gone from the list, not "reconnecting", and the others carry on.
    avery.node.stop(doc_id);
    linked(&noor, doc_id, &["Kai"]).await;
    linked(&kai, doc_id, &["Noor"]).await;
    noor.svc
        .lock()
        .unwrap()
        .edit_node_body(doc_id, node, "Pizza for 60")
        .expect("edit");
    noor.node.local_change(doc_id);
    eventually("Kai still gets Noor's edits", || async {
        body(&kai.svc, doc_id, node).as_deref() == Some("Pizza for 60")
    })
    .await;
    // Avery stays gone through the next redial rounds.
    tokio::time::sleep(Duration::from_millis(5_500)).await;
    assert_eq!(names(&noor, doc_id), vec![("Kai".into(), PathKind::Lan)]);
    // Avery works on alone meanwhile.
    avery
        .svc
        .lock()
        .unwrap()
        .rename_node(doc_id, node, "Food".into())
        .expect("rename");

    // Avery goes live again: same code, and everyone is back without doing anything.
    let again = go_live_again(&avery, doc_id).await;
    assert_eq!(again.start, LiveStart::Resumed);
    assert_eq!(again.people, 2);
    assert_eq!(
        Invite::decode(&again.invite.expect("invite"))
            .unwrap()
            .secret,
        Invite::decode(&invite).unwrap().secret
    );
    linked(&avery, doc_id, &["Kai", "Noor"]).await;
    linked(&noor, doc_id, &["Avery", "Kai"]).await;
    eventually("both sides' offline work is merged", || async {
        [&avery, &noor, &kai].iter().all(|p| {
            body(&p.svc, doc_id, node).as_deref() == Some("Pizza for 60")
                && title(&p.svc, doc_id, node).as_deref() == Some("Food")
        })
    })
    .await;

    for p in [kai, noor, avery] {
        p.node.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_guest_goes_live_again_with_the_code_they_were_given() {
    let (avery, doc_id, _node, invite) = hosted().await;
    let noor = peer("Noor").await;
    noor.node.join(&invite).await.expect("join");
    linked(&avery, doc_id, &["Noor"]).await;

    noor.node.stop(doc_id);
    linked(&avery, doc_id, &[]).await;
    let again = go_live_again(&noor, doc_id).await;
    assert_eq!(again.start, LiveStart::Rejoined);
    assert_eq!(again.invited_by.as_deref(), Some("Avery"));
    linked(&noor, doc_id, &["Avery"]).await;
    linked(&avery, doc_id, &["Noor"]).await;

    // Both stop; Noor goes live first and waits alone, then Avery comes back.
    noor.node.stop(doc_id);
    avery.node.stop(doc_id);
    assert_eq!(
        go_live_again(&noor, doc_id).await.start,
        LiveStart::Rejoined
    );
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(names(&noor, doc_id).is_empty(), "nobody is here yet");
    go_live_again(&avery, doc_id).await;
    linked(&noor, doc_id, &["Avery"]).await;

    noor.node.shutdown().await;
    avery.node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_changed_code_is_reported_and_the_new_one_replaces_it() {
    let (avery, doc_id, node, invite) = hosted().await;
    let noor = peer("Noor").await;
    noor.node.join(&invite).await.expect("join");
    linked(&avery, doc_id, &["Noor"]).await;

    // Noor is off live while Avery makes a new code, so Noor finds out by going live.
    noor.node.stop(doc_id);
    linked(&avery, doc_id, &[]).await;
    let fresh = avery.node.reset_invite(doc_id).expect("reset");
    go_live_again(&noor, doc_id).await;
    let expired = |p: &Peer| {
        p.events.any(|e| {
            matches!(e, LiveEvent::CodeExpired { doc_id: d, name, .. } if *d == doc_id && name == "Avery")
        })
    };
    eventually("Noor is told the code no longer works", || async {
        expired(&noor) && !noor.node.is_live(doc_id)
    })
    .await;
    // Trying again says so at once, without going live; so does joining with the old code.
    let again = go_live_again(&noor, doc_id).await;
    assert_eq!(again.start, LiveStart::Expired);
    assert_eq!(again.invited_by.as_deref(), Some("Avery"));
    assert!(again.invite.is_none() && !noor.node.is_live(doc_id));
    let err = noor.node.join(&invite).await.expect_err("old code");
    assert!(format!("{err}").contains(REJECT_BAD_INVITE), "{err}");

    // The new code brings Noor back.
    noor.node.join(&fresh).await.expect("new code");
    linked(&avery, doc_id, &["Noor"]).await;

    // Changed while Noor is live: told at once, and the next code works without stopping first.
    let newest = avery.node.reset_invite(doc_id).expect("reset again");
    eventually("Noor hears Avery changed the code", || async {
        noor.events.any(|e| {
            matches!(e, LiveEvent::Activity { name, activity: ActivityKind::CodeChanged, .. } if name == "Avery")
        })
    })
    .await;
    noor.node.join(&newest).await.expect("newest code");
    linked(&avery, doc_id, &["Noor"]).await;
    avery
        .svc
        .lock()
        .unwrap()
        .edit_node_body(doc_id, node, "Pizza for 70")
        .expect("edit");
    avery.node.local_change(doc_id);
    eventually("edits flow on the new code", || async {
        body(&noor.svc, doc_id, node).as_deref() == Some("Pizza for 70")
    })
    .await;

    // Or Noor starts a session of their own: another code, their copy.
    noor.node.stop(doc_id);
    let own = noor
        .node
        .go_live(doc_id, "Hackathon".into(), true)
        .await
        .expect("own session");
    assert_eq!(own.start, LiveStart::New);
    let own = Invite::decode(&own.invite.expect("invite")).unwrap();
    assert_ne!(own.secret, Invite::decode(&newest).unwrap().secret);
    assert_eq!(own.inviter_name, "Noor");

    noor.node.shutdown().await;
    avery.node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn joining_says_when_the_document_is_not_live_and_keeps_the_earlier_session() {
    let (avery, doc_id, _node, invite) = hosted().await;
    let noor = peer("Noor").await;
    avery.node.stop(doc_id);
    let err = noor.node.join(&invite).await.expect_err("not live");
    assert!(format!("{err}").contains(REJECT_NOT_LIVE), "{err}");
    assert!(noor
        .svc
        .lock()
        .unwrap()
        .list_documents()
        .unwrap()
        .is_empty());

    // Noor joins, then tries a wrong code: the working session stays.
    go_live_again(&avery, doc_id).await;
    noor.node.join(&invite).await.expect("join");
    let mut forged = Invite::decode(&invite).expect("decode");
    forged.secret = "ab".repeat(32);
    noor.node
        .join(&forged.encode())
        .await
        .expect_err("rejected");
    assert!(noor.node.is_live(doc_id));
    linked(&noor, doc_id, &["Avery"]).await;

    noor.node.shutdown().await;
    avery.node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stopped_rooms_are_remembered_across_restarts_and_forgotten_on_delete() {
    let (avery, doc_id, _node, invite) = hosted().await;
    let noor = peer("Noor").await;
    noor.node.join(&invite).await.expect("join");
    noor.node.stop(doc_id);
    let records = noor.node.records();
    assert_eq!(records.len(), 1);
    assert!(!records[0].live, "stopped: not resumed at the next start");
    assert_eq!(records[0].members.len(), 1);

    // The next start loads what was saved; going live reaches Avery with it.
    let json = serde_json::to_string(&records).expect("json");
    noor.node.shutdown().await;
    let node = start_node(&noor.svc, &noor.events, noor.key).await;
    let noor = Peer { node, ..noor };
    noor.node
        .remember(serde_json::from_str(&json).expect("parse"));
    assert!(!noor.node.is_live(doc_id));
    assert_eq!(
        go_live_again(&noor, doc_id).await.start,
        LiveStart::Rejoined
    );
    linked(&noor, doc_id, &["Avery"]).await;

    noor.node.forget(doc_id);
    assert!(!noor.node.is_live(doc_id) && noor.node.records().is_empty());

    noor.node.shutdown().await;
    avery.node.shutdown().await;
}

/// People left on a replaced code keep working with each other, and are only asked for a new one
/// once the last of the others has gone.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn people_still_on_a_replaced_code_keep_working_until_they_are_alone() {
    let (avery, doc_id, _node, invite) = hosted().await;
    let (noor, kai) = (peer("Noor").await, peer("Kai").await);
    noor.node.join(&invite).await.expect("Noor joins");
    kai.node.join(&invite).await.expect("Kai joins");
    linked(&noor, doc_id, &["Avery", "Kai"]).await;
    linked(&kai, doc_id, &["Avery", "Noor"]).await;

    let fresh = avery.node.reset_invite(doc_id).expect("reset");
    linked(&noor, doc_id, &["Kai"]).await;
    linked(&kai, doc_id, &["Noor"]).await;
    let heard = |p: &Peer, who: &str| {
        p.events.any(|e| {
            matches!(e, LiveEvent::Activity { name, activity: ActivityKind::CodeChanged, .. } if name == who)
        })
    };
    let expired = |p: &Peer| p.events.any(|e| matches!(e, LiveEvent::CodeExpired { .. }));
    eventually("both hear Avery changed the code", || async {
        heard(&noor, "Avery") && heard(&kai, "Avery")
    })
    .await;
    // Longer than an unused replaced code is kept open.
    tokio::time::sleep(Duration::from_millis(3_500)).await;
    assert!(noor.node.is_live(doc_id) && kai.node.is_live(doc_id));
    assert!(!expired(&noor) && !expired(&kai));

    // Noor moves to the new code: Kai is alone on the old one, and is told it no longer works.
    noor.node.join(&fresh).await.expect("new code");
    linked(&avery, doc_id, &["Noor"]).await;
    eventually("Kai is told", || async {
        heard(&kai, "Noor") && expired(&kai) && !kai.node.is_live(doc_id)
    })
    .await;
    kai.node.join(&fresh).await.expect("Kai follows");
    linked(&kai, doc_id, &["Avery", "Noor"]).await;

    for p in [avery, noor, kai] {
        p.node.shutdown().await;
    }
}

/// A computer's disk: it outlives the app, and holds only what was written to it. While
/// `before_save` is set, the once-a-second write of whole documents has not happened yet.
#[derive(Clone, Default)]
struct Disk {
    files: Arc<InMemoryStore>,
    before_save: Arc<AtomicBool>,
    /// While set, a flush does not finish, as on a slow disk.
    slow: Arc<AtomicBool>,
}

impl LocalStore for Disk {
    fn save_doc_bytes(&self, doc_id: &DocumentId, bytes: &[u8]) -> Result<(), WeftError> {
        if self.before_save.load(Ordering::SeqCst) {
            return Err(WeftError::PersistenceError {
                operation: "save_doc_bytes".into(),
                detail: "not yet".into(),
            });
        }
        self.files.save_doc_bytes(doc_id, bytes)
    }
    fn append_doc_changes(&self, doc_id: &DocumentId, changes: &[u8]) -> Result<(), WeftError> {
        self.files.append_doc_changes(doc_id, changes)
    }
    fn flush_doc_changes(&self, doc_id: &DocumentId) -> Result<(), WeftError> {
        while self.slow.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        self.files.flush_doc_changes(doc_id)
    }
    fn load_doc_bytes(&self, doc_id: &DocumentId) -> Result<Option<Vec<u8>>, WeftError> {
        self.files.load_doc_bytes(doc_id)
    }
    fn save_doc_actor(&self, doc_id: &DocumentId, actor_id_hex: &str) -> Result<(), WeftError> {
        self.files.save_doc_actor(doc_id, actor_id_hex)
    }
    fn load_doc_actor(&self, doc_id: &DocumentId) -> Result<Option<String>, WeftError> {
        self.files.load_doc_actor(doc_id)
    }
    fn save_last_seen(
        &self,
        doc_id: &DocumentId,
        user_id: &LocalUserId,
        heads: &[ChangeHash],
    ) -> Result<(), WeftError> {
        self.files.save_last_seen(doc_id, user_id, heads)
    }
    fn load_last_seen(
        &self,
        doc_id: &DocumentId,
        user_id: &LocalUserId,
    ) -> Result<Option<Vec<ChangeHash>>, WeftError> {
        self.files.load_last_seen(doc_id, user_id)
    }
    fn save_sync_state(
        &self,
        doc_id: &DocumentId,
        peer_key: &str,
        state: &[u8],
    ) -> Result<(), WeftError> {
        self.files.save_sync_state(doc_id, peer_key, state)
    }
    fn load_sync_state(
        &self,
        doc_id: &DocumentId,
        peer_key: &str,
    ) -> Result<Option<Vec<u8>>, WeftError> {
        self.files.load_sync_state(doc_id, peer_key)
    }
    fn save_local_profile(&self, profile: &LocalProfile) -> Result<(), WeftError> {
        self.files.save_local_profile(profile)
    }
    fn load_local_profile(&self) -> Result<Option<LocalProfile>, WeftError> {
        self.files.load_local_profile()
    }
    fn list_document_ids(&self) -> Result<Vec<DocumentId>, WeftError> {
        self.files.list_document_ids()
    }
    fn delete_document(&self, doc_id: &DocumentId) -> Result<(), WeftError> {
        self.files.delete_document(doc_id)
    }
}

impl Disk {
    /// Starts Weft on this disk.
    fn start(&self) -> Arc<Mutex<WeftService<Disk>>> {
        let svc = WeftService::new(self.clone()).expect("service");
        Arc::new(Mutex::new(svc))
    }

    /// As [`hosted`], on this disk.
    async fn hosted(
        &self,
        events: &Arc<Recorder>,
        key: [u8; 32],
    ) -> (
        Arc<Mutex<WeftService<Disk>>>,
        LiveNode<Disk>,
        DocumentId,
        NodeId,
        String,
    ) {
        let avery = self.start();
        let (doc_id, node) = {
            let mut svc = avery.lock().unwrap();
            svc.set_local_profile("Avery".into()).expect("profile");
            let doc_id = svc.create_document("Hackathon").expect("create");
            let node = svc
                .add_node(doc_id, None, "Catering".into(), "Pizza for 40".into(), None)
                .expect("node");
            svc.flush_document(doc_id).expect("flush");
            (doc_id, node)
        };
        let live = start_node(&avery, events, key).await;
        let invite = live
            .go_live(doc_id, "Hackathon".into(), false)
            .await
            .expect("go live")
            .invite
            .expect("invite");
        (avery, live, doc_id, node, invite)
    }
}

/// An edit does not leave before it is safe from a power loss, and neither typing nor anything
/// else that needs the workspace waits for the disk meanwhile.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_edit_waits_for_the_disk_and_typing_does_not() {
    let noor = peer("Noor").await;
    let disk = Disk::default();
    let events = Arc::new(Recorder::default());
    let (avery, live, doc_id, node, invite) = disk.hosted(&events, generate_secret_key()).await;
    noor.node.join(&invite).await.expect("join");

    disk.slow.store(true, Ordering::SeqCst);
    for text in ["Pizza for 50", "Pizza for 60"] {
        avery
            .try_lock()
            .expect("the workspace is free")
            .edit_node_body(doc_id, node, text)
            .expect("edit");
        live.local_change(doc_id);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(
            body(&noor.svc, doc_id, node).as_deref(),
            Some("Pizza for 40"),
            "sent before it was on disk"
        );
    }
    disk.slow.store(false, Ordering::SeqCst);
    eventually("Noor receives both edits", || async {
        body(&noor.svc, doc_id, node).as_deref() == Some("Pizza for 60")
    })
    .await;

    live.shutdown().await;
    noor.node.shutdown().await;
}

/// On-demand sync waits for the disk too before it hands over a message, without the lock.
#[test]
fn an_on_demand_sync_message_waits_for_the_disk() {
    let disk = Disk::default();
    let avery = disk.start();
    let doc_id = {
        let mut svc = avery.lock().unwrap();
        svc.set_local_profile("Avery".into()).expect("profile");
        svc.create_document("Hackathon").expect("create")
    };
    let mut session =
        WeftService::open_outbound_sync_session(Arc::clone(&avery), "noor".into(), doc_id)
            .expect("session");
    disk.slow.store(true, Ordering::SeqCst);
    let sending = std::thread::spawn(move || session.generate_next_message().expect("generate"));
    std::thread::sleep(Duration::from_millis(200));
    let waits = !sending.is_finished();
    let free = avery.try_lock().is_ok();
    disk.slow.store(false, Ordering::SeqCst);
    assert!(sending.join().expect("thread").is_some());
    assert!(waits, "sent before it was on disk");
    assert!(free, "the workspace is free meanwhile");
}

/// Avery's app dies after Noor received an edit and before the document was written. Avery
/// edits again before reconnecting: the two copies must still sync.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_edit_sent_just_before_a_crash_still_syncs_after_the_restart() {
    let noor = peer("Noor").await;
    let disk = Disk::default();
    let key = generate_secret_key();
    let events = Arc::new(Recorder::default());
    let (avery, live, doc_id, node, invite) = disk.hosted(&events, key).await;
    noor.node.join(&invite).await.expect("join");

    disk.before_save.store(true, Ordering::SeqCst);
    avery
        .lock()
        .unwrap()
        .edit_node_body(doc_id, node, "Pizza for 50")
        .expect("edit");
    live.local_change(doc_id);
    eventually("Noor receives the edit", || async {
        body(&noor.svc, doc_id, node).as_deref() == Some("Pizza for 50")
    })
    .await;
    let records = live.records();
    live.shutdown().await;
    drop(avery);
    disk.before_save.store(false, Ordering::SeqCst);

    // The next start: Avery edits, then the session resumes.
    let avery = disk.start();
    {
        let mut svc = avery.lock().unwrap();
        svc.rename_node(doc_id, node, "Food".into())
            .expect("rename");
        svc.flush_document(doc_id).expect("flush");
    }
    let live = start_node(&avery, &events, key).await;
    live.remember(records);
    live.go_live(doc_id, "Hackathon".into(), false)
        .await
        .expect("go live again");
    eventually("both have both edits", || async {
        [body(&avery, doc_id, node), body(&noor.svc, doc_id, node)]
            .iter()
            .all(|b| b.as_deref() == Some("Pizza for 50"))
            && [title(&avery, doc_id, node), title(&noor.svc, doc_id, node)]
                .iter()
                .all(|t| t.as_deref() == Some("Food"))
    })
    .await;

    live.shutdown().await;
    noor.node.shutdown().await;
}
