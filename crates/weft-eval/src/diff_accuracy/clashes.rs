//! Category I: Clashing Edits (`SC-I01`..`SC-I08`, `FR-053`, `FR-054`).
//!
//! Two peers change one section without hearing from each other, and a third person reviews
//! what came of it. The section counts as an `edit` like any other; the `Clashes` oracle checks
//! which words are asked about, and what each peer made of them.

use super::*;
use weft_core::{ClashChoice, ClashKind};

struct Case {
    id: &'static str,
    name: &'static str,
    base: &'static str,
    a: &'static str,
    b: &'static str,
    merged: &'static str,
    clash: Option<ExpectedClash>,
}

struct ExpectedClash {
    kind: ClashKind,
    before: &'static str,
    now: &'static str,
    versions: &'static [&'static str],
}

pub(super) fn scenarios() -> Vec<ScenarioEvaluation> {
    let clash = |kind, before, now, versions| {
        Some(ExpectedClash {
            kind,
            before,
            now,
            versions,
        })
    };
    let cases = [
        Case {
            id: "SC-I01",
            name: "Two Numbers for One",
            base: "The budget is 10 dollars.",
            a: "The budget is 15 dollars.",
            b: "The budget is 20 dollars.",
            merged: "The budget is 25 dollars.",
            clash: clash(ClashKind::Number, "10", "25", &["15", "20"]),
        },
        Case {
            id: "SC-I02",
            name: "Two Words for One",
            base: "We meet on Friday.",
            a: "We meet on Monday.",
            b: "We meet on Tuesday.",
            merged: "We meet on TuesMonday.",
            clash: clash(
                ClashKind::Wording,
                "Friday",
                "TuesMonday",
                &["Monday", "Tuesday"],
            ),
        },
        Case {
            id: "SC-I03",
            name: "The Same Correction Twice",
            base: "The recieve step.",
            a: "The receive step.",
            b: "The receive step.",
            merged: "The receeive step.",
            clash: clash(ClashKind::Same, "recieve", "receeive", &["receive"]),
        },
        Case {
            id: "SC-I04",
            name: "Two Marks at One Place",
            base: "We are ready",
            a: "We are ready.",
            b: "We are ready!",
            merged: "We are ready!.",
            clash: clash(ClashKind::Punctuation, "", "!.", &["!", "."]),
        },
        Case {
            id: "SC-I05",
            name: "A Sentence Removed and Changed",
            base: "Keep this. Parking is free. End.",
            a: "Keep this. End.",
            b: "Keep this. Parking is free after 6pm. End.",
            merged: "Keep this.  after 6pmEnd.",
            clash: clash(
                ClashKind::Removed,
                "Parking is free.",
                "after 6pm",
                &["", "Parking is free after 6pm."],
            ),
        },
        Case {
            id: "SC-I06",
            name: "A Not Beside Another Change",
            base: "The venue is confirmed.",
            a: "The venue is not confirmed.",
            b: "The venue is confirmed and paid.",
            merged: "The venue is not confirmed and paid.",
            clash: clash(
                ClashKind::Meaning,
                "The venue is confirmed.",
                "The venue is not confirmed and paid.",
                &[
                    "The venue is confirmed and paid.",
                    "The venue is not confirmed.",
                ],
            ),
        },
        Case {
            id: "SC-I07",
            name: "Changes That Fit Together",
            base: "Order 10 chairs. An accomodation adress.",
            a: "Order 15 chairs. An accommodation adress.",
            b: "Order 10 red chairs. An accomodation address. Call first.",
            merged: "Order 15 red chairs. An accommodation address. Call first.",
            clash: None,
        },
    ];
    let mut scenarios: Vec<ScenarioEvaluation> = cases.iter().map(evaluate).collect();
    scenarios.push(settled());
    scenarios
}

struct Met {
    peer_a: WeftDocument,
    peer_b: WeftDocument,
    viewer: WeftDocument,
    viewer_actor: ActorId,
    node: NodeId,
    h0: Vec<ChangeHash>,
}

/// Two peers who changed one section apart and have now heard from each other, and a third
/// person who saw only the text they started from.
fn meet(id: &str, base: &str, a: &str, b: &str) -> Met {
    let doc_id = DocumentId::new();
    let mut jitter = SeededJitter::new(0x5EED_0009);
    let (actor_a, actor_b, viewer_actor) = (actor(0x11), actor(0x22), actor(0x99));
    let mut peer_a = WeftDocument::create_document(doc_id, actor_a, id).expect("create");
    peer_a.upsert_actor("Peer A", 100).expect("up A");
    let node = peer_a
        .add_node_with_jitter(None, "Target".into(), base.into(), None, &mut jitter)
        .expect("node");
    peer_a.flush_commit().expect("flush A");
    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor_b);
    sync_pair_fresh(&mut peer_a, &mut peer_b).expect("sync A->B");
    peer_b.upsert_actor("Peer B", 200).expect("up B");
    peer_b.flush_commit().expect("flush B");
    sync_pair_fresh(&mut peer_a, &mut peer_b).expect("sync B->A");
    let mut viewer = WeftDocument::empty_for_sync(doc_id, viewer_actor.clone());
    sync_pair_fresh(&mut peer_a, &mut viewer).expect("sync V");
    let h0 = viewer.heads();

    peer_a.edit_node_body(node, a).expect("A edits");
    peer_a.flush_commit().expect("flush A edit");
    peer_b.edit_node_body(node, b).expect("B edits");
    peer_b.flush_commit().expect("flush B edit");
    sync_pair_fresh(&mut peer_a, &mut peer_b).expect("sync edits");
    Met {
        peer_a,
        peer_b,
        viewer,
        viewer_actor,
        node,
        h0,
    }
}

fn review(met: &mut Met) -> DiffDigest {
    sync_pair_fresh(&mut met.peer_a, &mut met.viewer).expect("sync A->V");
    sync_pair_fresh(&mut met.peer_b, &mut met.viewer).expect("sync B->V");
    let target = met.viewer.heads();
    met.viewer
        .compute_digest(&met.h0, &target, std::slice::from_ref(&met.viewer_actor))
        .expect("digest")
}

fn check_body(met: &Met, expected: &str, label: &str) -> AuxOracleCheck {
    let body = met
        .viewer
        .project_tree(None)
        .ok()
        .and_then(|tree| tree.nodes.get(&met.node).map(|node| node.body.clone()));
    bool_check(
        AuxOracleKind::Clashes,
        format!("{label} merged text"),
        body.as_deref() == Some(expected),
        Some(format!("got {body:?}")),
    )
}

fn evaluate(case: &Case) -> ScenarioEvaluation {
    let mut met = meet(case.id, case.base, case.a, case.b);
    let digest = review(&mut met);
    let clashes = entry_for(&digest, met.node).map(|entry| entry.clashes.as_slice());
    let as_expected = match (&case.clash, clashes) {
        (None, Some([])) => true,
        (Some(expected), Some([clash])) => {
            let versions: Vec<&str> = clash.versions.iter().map(|v| v.text.trim()).collect();
            clash.kind == expected.kind
                && clash.before.trim() == expected.before
                && clash.now.trim() == expected.now
                && versions == expected.versions
        }
        _ => false,
    };
    let aux_checks = vec![
        bool_check(
            AuxOracleKind::Clashes,
            format!("{} asks about the right words", case.id),
            as_expected,
            Some(format!("got {clashes:?}")),
        ),
        check_body(&met, case.merged, case.id),
        check_contributor_labels(&digest, met.node, &["Peer A", "Peer B"], case.id),
    ];
    i_eval(case.id, case.name, digest, met.node, aux_checks)
}

/// SC-I08: one of the two peers chose a version before the third person's review.
fn settled() -> ScenarioEvaluation {
    let id = "SC-I08";
    let mut met = meet(
        id,
        "Order 10 chairs.",
        "Order 15 chairs.",
        "Order 20 chairs.",
    );
    let heads = met.peer_b.heads();
    let own = met
        .peer_b
        .compute_digest(&met.h0, &heads, &[actor(0x22)])
        .expect("digest of B");
    let chosen = entry_for(&own, met.node)
        .and_then(|entry| entry.clashes.first())
        .and_then(|clash| {
            let at = clash.versions.iter().position(|v| v.text == "15")?;
            Some((clash.id.clone(), at))
        });
    let settled = chosen.is_some_and(|(clash, at)| {
        met.peer_b
            .settle_clash(&met.h0, met.node, &clash, ClashChoice::Version(at))
            .and_then(|()| met.peer_b.flush_commit())
            .is_ok()
    });
    let digest = review(&mut met);
    let clashes = entry_for(&digest, met.node).map(|entry| entry.clashes.len());
    let aux_checks = vec![
        bool_check(
            AuxOracleKind::Clashes,
            "SC-I08 a settled clash is not asked about again",
            settled && clashes == Some(0),
            Some(format!("settled: {settled}, clashes: {clashes:?}")),
        ),
        check_body(&met, "Order 15 chairs.", id),
    ];
    i_eval(id, "A Clash Someone Settled", digest, met.node, aux_checks)
}

fn i_eval(
    id: &'static str,
    name: &'static str,
    digest: DiffDigest,
    node: NodeId,
    aux_checks: Vec<AuxOracleCheck>,
) -> ScenarioEvaluation {
    ScenarioEvaluation {
        category: ScenarioCategory::I,
        ..h_eval(id, name, digest, &[(node, true)], aux_checks)
    }
}
