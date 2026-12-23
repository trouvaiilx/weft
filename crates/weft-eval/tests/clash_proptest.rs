//! Clashing edits under random edits and syncs (`FR-053`, `FR-054`, `TEST-075`): every copy
//! finds the same clashes, and settling them ends them for everyone.

use automerge::{ActorId, ChangeHash};
use proptest::prelude::*;
use weft_core::{ClashChoice, ClashKind, DocumentId, NodeId, TextClash, WeftDocument};
use weft_eval::sync_pair_fresh;

const BASE: &str = "We meet on Friday at 9:00. The venue is ready. Order 10 chairs for $45!\n\
                    The cat is not here. Ask the dog. It costs 25.";
const WORDS: [&str; 12] = [
    "cat",
    "10",
    "25",
    "not",
    "is",
    "ready",
    "Friday",
    "9:00",
    "$45",
    "never",
    "café",
    "👩‍👧",
];

#[derive(Debug, Clone)]
enum Step {
    /// One person changes the text and does not say so yet.
    Edit {
        who: usize,
        how: usize,
        at: usize,
        word: usize,
    },
    /// Two people hear from each other.
    Meet { a: usize, b: usize },
}

fn step(people: usize) -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => (0..people, 0..7usize, any::<usize>(), 0..WORDS.len())
            .prop_map(|(who, how, at, word)| Step::Edit { who, how, at, word }),
        1 => (0..people, 1..people)
            .prop_map(move |(a, by)| Step::Meet { a, b: (a + by) % people }),
    ]
}

fn changed(body: &str, how: usize, at: usize, word: &str) -> String {
    let mut words: Vec<String> = body.split(' ').map(str::to_string).collect();
    let i = at % words.len();
    match how {
        0 | 1 => words[i] = word.to_string(),
        2 => words.insert(i, word.to_string()),
        3 => {
            words.remove(i);
        }
        4 => words[i].push(['.', '!', '\n', '7', ','][at % 5]),
        5 => {
            words[i].pop();
        }
        _ => words.push(format!("{word}.")),
    }
    words.join(" ")
}

fn actor(who: usize) -> ActorId {
    ActorId::from([who as u8 + 1; 16])
}

fn body(doc: &WeftDocument, node: NodeId) -> String {
    doc.project_tree(None).expect("tree").nodes[&node]
        .body
        .clone()
}

fn meet(docs: &mut [WeftDocument], a: usize, b: usize) {
    let (low, high) = (a.min(b), a.max(b));
    let (left, right) = docs.split_at_mut(high);
    sync_pair_fresh(&mut left[low], &mut right[0]).expect("sync");
}

fn meet_all(docs: &mut [WeftDocument]) {
    for _ in 0..2 {
        for b in 1..docs.len() {
            meet(docs, 0, b);
        }
    }
}

/// The clashes a copy finds, without who is looking.
fn clashes(doc: &mut WeftDocument, from: &[ChangeHash]) -> Vec<TextClash> {
    let heads = doc.heads();
    let digest = doc.compute_digest(from, &heads, &[]).expect("digest");
    digest
        .entries
        .into_iter()
        .flat_map(|entry| entry.clashes)
        .collect()
}

fn choice(clash: &TextClash, pick: usize) -> ClashChoice {
    match (clash.kind, pick % 3) {
        (ClashKind::Wording | ClashKind::Meaning, 2) => ClashChoice::Both,
        _ => ClashChoice::Version(pick % clash.versions.len()),
    }
}

fn config() -> ProptestConfig {
    let cases = std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|raw| raw.trim().parse().ok())
        .filter(|&cases| cases > 0)
        .unwrap_or(48);
    ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::with_cases(cases)
    }
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn every_copy_finds_and_settles_the_same_clashes(
        (people, steps) in (2..4usize)
            .prop_flat_map(|people| (Just(people), prop::collection::vec(step(people), 2..16))),
        picks in prop::collection::vec(any::<usize>(), 1..8),
    ) {
        let mut first =
            WeftDocument::create_document(DocumentId::new(), actor(0), "Plan").expect("create");
        let node = first.add_node(None, "Notes".into(), BASE.into(), None).expect("node");
        let bytes = first.save();
        let mut docs = vec![first];
        for who in 1..people {
            docs.push(
                WeftDocument::open_document(docs[0].doc_id(), &bytes, actor(who)).expect("open"),
            );
        }
        let start = docs[0].heads();

        for step in steps {
            match step {
                Step::Edit { who, how, at, word } => {
                    let next = changed(&body(&docs[who], node), how, at, WORDS[word]);
                    docs[who].edit_node_body(node, &next).expect("edit");
                    docs[who].flush_commit().expect("commit");
                }
                Step::Meet { a, b } => meet(&mut docs, a, b),
            }
        }
        meet_all(&mut docs);

        // Everyone settles their first clash at once, then again with what came of that.
        for (round, pick) in picks.iter().enumerate() {
            let found = clashes(&mut docs[0], &start);
            for doc in &mut docs[1..] {
                prop_assert_eq!(&clashes(doc, &start), &found);
            }
            let Some(clash) = found.first() else { break };
            for (who, doc) in docs.iter_mut().enumerate() {
                doc.settle_clash(&start, node, &clash.id, choice(clash, pick + who * round))
                    .expect("settle");
                doc.flush_commit().expect("commit");
                let left = clashes(doc, &start);
                prop_assert!(left.iter().all(|other| other.id != clash.id));
            }
            meet_all(&mut docs);
        }

        // One person settling alone always comes to an end.
        for left in (0..64).rev() {
            let found = clashes(&mut docs[0], &start);
            let Some(clash) = found.first() else { break };
            prop_assert!(left > 0, "still clashing: {found:#?}");
            docs[0]
                .settle_clash(&start, node, &clash.id, choice(clash, left))
                .expect("settle");
            docs[0].flush_commit().expect("commit");
        }
        meet_all(&mut docs);
        for doc in &mut docs {
            prop_assert!(clashes(doc, &start).is_empty());
        }
        let text = body(&docs[0], node);
        for doc in &docs[1..] {
            prop_assert_eq!(&body(doc, node), &text);
        }
    }
}
