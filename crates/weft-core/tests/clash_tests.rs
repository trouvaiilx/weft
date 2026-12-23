//! Clashing edits: words that several people changed at once (`FR-053`, `ADR-0013`).

use automerge::sync::State;
use automerge::ActorId;
use weft_core::rich_text::plain_blocks;
use weft_core::{ClashChoice, ClashKind, DocumentId, NodeId, TextClash, WeftDocument, WeftError};

mod common;

/// Two or more copies of one document with a single section, each owned by its own person.
struct Copies {
    docs: Vec<WeftDocument>,
    node: NodeId,
    start: Vec<automerge::ChangeHash>,
}

fn actor(n: usize) -> ActorId {
    ActorId::from([n as u8 + 1; 16])
}

fn sync(a: &mut WeftDocument, b: &mut WeftDocument) {
    let (mut a_state, mut b_state) = (State::new(), State::new());
    loop {
        let to_b = a.generate_sync_message(&mut a_state);
        if let Some(message) = &to_b {
            b.receive_sync_message(&mut b_state, message).expect("to b");
        }
        let to_a = b.generate_sync_message(&mut b_state);
        if let Some(message) = &to_a {
            a.receive_sync_message(&mut a_state, message).expect("to a");
        }
        if to_a.is_none() && to_b.is_none() {
            return;
        }
    }
}

fn copies(body: &str, people: usize) -> Copies {
    let names = ["Avery", "Noor", "Sam", "Kit"];
    let mut first =
        WeftDocument::create_document(DocumentId::new(), actor(0), "Plan").expect("create");
    let node = first
        .add_node(None, "Notes".into(), body.into(), None)
        .expect("node");
    let bytes = first.save();
    let mut docs = vec![first];
    for n in 1..people {
        docs.push(WeftDocument::open_document(docs[0].doc_id(), &bytes, actor(n)).expect("open"));
    }
    for (doc, name) in docs.iter_mut().zip(names) {
        doc.upsert_actor(name, 1).expect("name");
    }
    let mut all = Copies {
        docs,
        node,
        start: Vec::new(),
    };
    all.meet();
    all.start = all.docs[0].heads();
    all
}

impl Copies {
    fn write(&mut self, who: usize, body: &str) {
        self.docs[who]
            .edit_node_body(self.node, body)
            .expect("edit");
        self.docs[who].flush_commit().expect("commit");
    }

    /// Everyone gets everyone's changes.
    fn meet(&mut self) {
        for _ in 0..2 {
            for b in 1..self.docs.len() {
                let (first, rest) = self.docs.split_at_mut(b);
                sync(&mut first[0], &mut rest[0]);
            }
        }
    }

    fn body(&self, who: usize) -> String {
        self.docs[who].project_tree(None).expect("tree").nodes[&self.node]
            .body
            .clone()
    }

    /// Settles the only clash `who` sees.
    fn settle(&mut self, who: usize, choice: ClashChoice) -> Result<(), WeftError> {
        let clashes = self.clashes(who);
        assert_eq!(clashes.len(), 1, "{clashes:#?}");
        self.settle_id(who, &clashes[0].id, choice)
    }

    fn settle_id(&mut self, who: usize, id: &str, choice: ClashChoice) -> Result<(), WeftError> {
        let start = self.start.clone();
        self.docs[who].settle_clash(&start, self.node, id, choice)?;
        self.docs[who].flush_commit().expect("commit");
        Ok(())
    }

    fn clashes(&mut self, who: usize) -> Vec<TextClash> {
        let start = self.start.clone();
        self.clashes_since(who, &start)
    }

    fn clashes_since(&mut self, who: usize, from: &[automerge::ChangeHash]) -> Vec<TextClash> {
        let heads = self.docs[who].heads();
        let digest = self.docs[who]
            .compute_digest(from, &heads, &[actor(who)])
            .expect("digest");
        digest
            .entries
            .into_iter()
            .find(|entry| entry.node_id == self.node)
            .map(|entry| entry.clashes)
            .unwrap_or_default()
    }
}

/// What everyone sees after two people change `base` without seeing each other's change.
fn meet(base: &str, a: &str, b: &str) -> Vec<TextClash> {
    let mut copies = copies(base, 2);
    copies.write(0, a);
    copies.write(1, b);
    copies.meet();
    let (first, second) = (copies.clashes(0), copies.clashes(1));
    let plain = |clashes: &[TextClash]| {
        clashes
            .iter()
            .map(|c| (c.id.clone(), c.kind, c.now.clone(), c.both.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(plain(&first), plain(&second), "both people see the same");
    first
}

fn versions(clash: &TextClash) -> Vec<&str> {
    let mut texts: Vec<&str> = clash.versions.iter().map(|v| v.text.trim()).collect();
    texts.sort_unstable();
    texts
}

#[test]
fn two_numbers_for_one_are_a_clash() {
    for (base, a, b, before, now) in [
        ("10", "15", "20", "10", "25"),
        ("$45", "$40", "$55", "$45", "$50"),
        ("9:00", "9:30", "8:00", "9:00", "8:30"),
        (
            "12/03/2026",
            "15/03/2026",
            "22/03/2026",
            "12/03/2026",
            "25/03/2026",
        ),
    ] {
        let say = |n: &str| format!("We need {n} today.");
        let clashes = meet(&say(base), &say(a), &say(b));
        assert_eq!(clashes.len(), 1, "{base}");
        let clash = &clashes[0];
        assert_eq!(clash.kind, ClashKind::Number);
        assert_eq!(clash.before, before);
        assert_eq!(clash.now, now);
        let mut expected = vec![a, b];
        expected.sort_unstable();
        assert_eq!(versions(clash), expected);
        assert_eq!(clash.both, None);
    }
}

#[test]
fn a_clash_says_who_wrote_what() {
    let mut copies = copies("The budget is 10 dollars.", 2);
    copies.write(0, "The budget is 15 dollars.");
    copies.write(1, "The budget is 20 dollars.");
    copies.meet();
    for who in 0..2 {
        let clashes = copies.clashes(who);
        for version in &clashes[0].versions {
            let avery = version.text == "15";
            assert_eq!(version.contributors.len(), 1);
            assert_eq!(
                version.contributors[0].display_label,
                if avery { "Avery" } else { "Noor" }
            );
            assert_eq!(version.is_own, avery == (who == 0));
        }
    }
}

#[test]
fn two_words_for_one_can_stand_together() {
    let clashes = meet(
        "We meet on Friday.",
        "We meet on Monday.",
        "We meet on Tuesday.",
    );
    assert_eq!(clashes.len(), 1);
    assert_eq!(clashes[0].kind, ClashKind::Wording);
    assert_eq!(clashes[0].before, "Friday");
    assert_eq!(versions(&clashes[0]), ["Monday", "Tuesday"]);
    let both = clashes[0].both.as_deref().expect("both");
    assert!(
        both == "Monday Tuesday" || both == "Tuesday Monday",
        "{both}"
    );
}

#[test]
fn a_number_for_a_word_is_a_wording() {
    let clashes = meet(
        "Bring some chairs.",
        "Bring 20 chairs.",
        "Bring folding chairs.",
    );
    assert_eq!(clashes.len(), 1);
    assert_eq!(clashes[0].kind, ClashKind::Wording);
    assert_eq!(versions(&clashes[0]), ["20", "folding"]);
}

#[test]
fn the_same_change_twice_is_one_version() {
    for (base, change, before, version) in [
        (
            "The recieve step.",
            "The receive step.",
            "recieve",
            "receive",
        ),
        ("Bring water.", "Bring cold water.", "", "cold"),
        ("We are ready", "We are ready.", "", "."),
    ] {
        let clashes = meet(base, change, change);
        assert_eq!(clashes.len(), 1, "{base}");
        assert_eq!(clashes[0].kind, ClashKind::Same);
        assert_eq!(clashes[0].before, before);
        assert_eq!(clashes[0].versions.len(), 1);
        assert_eq!(clashes[0].versions[0].text.trim(), version);
        assert_eq!(clashes[0].versions[0].contributors.len(), 2);
        assert_ne!(clashes[0].now.trim(), version);
    }
}

#[test]
fn the_same_removal_twice_is_no_clash() {
    assert!(meet("Bring cold water.", "Bring water.", "Bring water.").is_empty());
}

#[test]
fn two_marks_at_one_place_are_a_clash() {
    let clashes = meet("We are ready", "We are ready.", "We are ready!");
    assert_eq!(clashes.len(), 1);
    assert_eq!(clashes[0].kind, ClashKind::Punctuation);
    assert_eq!(versions(&clashes[0]), ["!", "."]);
}

#[test]
fn a_removal_and_a_change_are_a_clash() {
    let clashes = meet(
        "Keep this. Parking is free. End.",
        "Keep this. End.",
        "Keep this. Parking is free after 6pm. End.",
    );
    assert_eq!(clashes.len(), 1);
    assert_eq!(clashes[0].kind, ClashKind::Removed);
    let texts = versions(&clashes[0]);
    assert_eq!(texts[0], "");
    assert_eq!(texts[1].trim(), "Parking is free after 6pm.");
}

#[test]
fn a_sentence_written_twice_is_one_clash() {
    let (a, b) = (
        "Our group plans to release the app in May.",
        "The team will launch the product next week.",
    );
    let clashes = meet(
        "First. The team will ship the app soon. Last.",
        &format!("First. {a} Last."),
        &format!("First. {b} Last."),
    );
    assert_eq!(clashes.len(), 1, "{clashes:#?}");
    assert_eq!(clashes[0].kind, ClashKind::Wording);
    assert_eq!(clashes[0].before, "The team will ship the app soon.");
    assert_eq!(versions(&clashes[0]), [a, b]);
}

#[test]
fn a_not_beside_another_change_is_worth_a_look() {
    let clashes = meet(
        "The venue is confirmed.",
        "The venue is not confirmed.",
        "The venue is confirmed and paid.",
    );
    assert_eq!(clashes.len(), 1);
    assert_eq!(clashes[0].kind, ClashKind::Meaning);
    assert_eq!(clashes[0].now, "The venue is not confirmed and paid.");
    assert_eq!(
        clashes[0].both.as_deref(),
        Some("The venue is not confirmed and paid.")
    );
    assert_eq!(
        versions(&clashes[0]),
        [
            "The venue is confirmed and paid.",
            "The venue is not confirmed."
        ]
    );

    // In another sentence it says nothing about this one.
    assert!(meet(
        "The venue is confirmed. Lunch is at noon.",
        "The venue is not confirmed. Lunch is at noon.",
        "The venue is confirmed. Lunch is served at noon.",
    )
    .is_empty());
}

#[test]
fn changes_that_fit_together_are_no_clash() {
    for (base, a, b) in [
        // Different words, also side by side.
        (
            "The quick brown fox jumps.",
            "The slow brown fox jumps.",
            "The quick brown fox sleeps.",
        ),
        (
            "The quick brown fox.",
            "The slow brown fox.",
            "The quick red fox.",
        ),
        // Different sentences and lines.
        ("One. Two.", "One! Two.", "One. Two and a half."),
        ("milk\neggs", "milk\nbread\neggs", "milk\neggs\ntea"),
        // Two sentences or list items added at one place.
        ("Start.", "Start. Call the bank.", "Start. Book the room."),
        ("Bring:", "Bring:\nmilk", "Bring:\ntea"),
        // Two mistakes in one word, each corrected by one person.
        (
            "An accomodation adress.",
            "An accommodation adress.",
            "An accomodation address.",
        ),
        (
            "They recieveed it.",
            "They receiveed it.",
            "They recieved it.",
        ),
        // A mark beside a changed number.
        ("Order 10", "Order 15", "Order 10."),
    ] {
        let clashes = meet(base, a, b);
        assert!(clashes.is_empty(), "{base}: {clashes:#?}");
    }
}

#[test]
fn one_person_after_the_other_is_no_clash() {
    let mut copies = copies("The budget is 10 dollars.", 2);
    copies.write(0, "The budget is 15 dollars.");
    copies.meet();
    copies.write(1, "The budget is 20 dollars.");
    copies.meet();
    assert!(copies.clashes(0).is_empty());
    assert!(copies.clashes(1).is_empty());
}

#[test]
fn a_clash_is_over_when_someone_changes_the_words_again() {
    let mut copies = copies("The budget is 10 dollars. Lunch is at noon.", 2);
    copies.write(0, "The budget is 15 dollars. Lunch is at noon.");
    copies.write(1, "The budget is 20 dollars. Lunch is at noon.");
    copies.meet();

    // Work elsewhere, also right beside it, leaves it open.
    copies.write(0, "The whole budget is 25 dollars. Lunch is at 1.");
    copies.meet();
    assert_eq!(copies.clashes(0).len(), 1);
    assert_eq!(copies.clashes(1).len(), 1);

    copies.write(1, "The whole budget is 250 dollars. Lunch is at 1.");
    copies.meet();
    assert!(copies.clashes(0).is_empty());
    assert!(copies.clashes(1).is_empty());
}

#[test]
fn a_clash_with_words_reviewed_before_is_found() {
    let mut copies = copies("The budget is 10 dollars.", 2);
    copies.write(0, "The budget is 15 dollars.");
    // Avery marks their own work as reviewed, and only then hears from Noor.
    let reviewed = copies.docs[0].heads();
    copies.write(1, "The budget is 20 dollars.");
    copies.meet();
    let clashes = copies.clashes_since(0, &reviewed);
    assert_eq!(clashes.len(), 1);
    assert_eq!(versions(&clashes[0]), ["15", "20"]);

    // Reviewed once, it is not brought up again.
    let reviewed = copies.docs[0].heads();
    copies.write(1, "The budget is 25 dollars, all in.");
    copies.meet();
    assert!(copies.clashes_since(0, &reviewed).is_empty());
}

#[test]
fn a_reviewed_clash_stays_reviewed_when_a_late_change_arrives() {
    let mut copies = copies("The budget is 10 dollars. Lunch is at noon.", 3);
    copies.write(0, "The budget is 15 dollars. Lunch is at noon.");
    copies.write(1, "The budget is 20 dollars. Lunch is at noon.");
    // Sam only ever heard from Avery, and writes about something else.
    let (first, rest) = copies.docs.split_at_mut(1);
    sync(&mut first[0], &mut rest[1]);
    copies.write(2, "The budget is 15 dollars. Lunch is served at noon.");
    let (first, rest) = copies.docs.split_at_mut(1);
    sync(&mut first[0], &mut rest[0]);
    assert_eq!(copies.clashes(0).len(), 1);
    let reviewed = copies.docs[0].heads();

    copies.meet();
    assert!(copies.clashes_since(0, &reviewed).is_empty());
    // Sam has reviewed nothing yet.
    assert_eq!(copies.clashes(2).len(), 1);
}

#[test]
fn a_clash_far_from_other_live_typing_is_found() {
    let filler = "Something else entirely. ".repeat(6);
    let body =
        |start: &str, n: &str, end: &str| format!("{start}. {filler}We need {n}. {filler}{end}");
    let mut copies = copies(&body("S", "10", "E"), 2);
    for step in 1..6 {
        let (start, end) = ("S".repeat(step), "E".repeat(step));
        let old = (
            "S".repeat(step - 1).max("S".into()),
            "E".repeat(step - 1).max("E".into()),
        );
        let (a, b) = if step < 3 { ("10", "10") } else { ("15", "20") };
        if step > 3 {
            let now = copies.body(0);
            copies.write(0, &now.replacen('S', "SS", 1));
            copies.write(1, &format!("{now}E"));
        } else {
            copies.write(0, &body(&start, a, &old.1));
            copies.write(1, &body(&old.0, b, &end));
        }
        copies.meet();
    }
    let clashes = copies.clashes(0);
    assert_eq!(clashes.len(), 1, "{clashes:#?}");
    assert_eq!(versions(&clashes[0]), ["15", "20"]);
}

#[test]
fn three_people_can_clash_at_one_place() {
    let mut copies = copies("Order 10 chairs.", 3);
    copies.write(0, "Order 15 chairs.");
    copies.write(1, "Order 20 chairs.");
    copies.write(2, "Order 30 chairs.");
    copies.meet();
    for who in 0..3 {
        let clashes = copies.clashes(who);
        assert_eq!(clashes.len(), 1);
        assert_eq!(versions(&clashes[0]), ["15", "20", "30"]);
    }
}

#[test]
fn many_small_changes_on_each_side_are_one_version_each() {
    let mut copies = copies("Order 10 chairs.", 2);
    for body in [
        "Order 1 chairs.",
        "Order 15 chairs.",
        "Order 15 big chairs.",
    ] {
        copies.write(0, body);
    }
    for body in ["Order chairs.", "Order 2 chairs.", "Order 20 chairs."] {
        copies.write(1, body);
    }
    copies.meet();
    let clashes = copies.clashes(0);
    assert_eq!(clashes.len(), 1, "{clashes:#?}");
    assert_eq!(versions(&clashes[0]), ["15", "20"]);
}

/// Which version of the only clash has this text.
fn version(clashes: &[TextClash], text: &str) -> ClashChoice {
    let at = clashes[0]
        .versions
        .iter()
        .position(|v| v.text.trim() == text);
    ClashChoice::Version(at.expect("version"))
}

#[test]
fn choosing_a_version_gives_that_text_to_everyone() {
    for (base, a, b) in [
        ("Order 10 chairs.", "Order 15 chairs.", "Order 20 chairs."),
        (
            "We meet on Friday.",
            "We meet on Monday.",
            "We meet on Tuesday.",
        ),
        ("We are ready", "We are ready.", "We are ready!"),
        ("Bring water.", "Bring cold water.", "Bring clean water."),
        (
            "Keep this. Parking is free. End.",
            "Keep this. End.",
            "Keep this. Parking is free after 6pm. End.",
        ),
        (
            "The venue is confirmed.",
            "The venue is not confirmed.",
            "The venue is confirmed and paid.",
        ),
        (
            "One\nOrder 10\nThree",
            "One\nOrder 15\nThree",
            "One\nOrder 20\nThree",
        ),
        ("\nOrder 10", "\nOrder 15", "\nOrder 20"),
    ] {
        for chosen in 0..2 {
            let mut copies = copies(base, 2);
            copies.write(0, a);
            copies.write(1, b);
            copies.meet();
            let clashes = copies.clashes(0);
            // The version that Avery (0) or Noor (1) wrote.
            let at = clashes[0]
                .versions
                .iter()
                .position(|v| v.is_own == (chosen == 0))
                .expect("version");
            copies.settle(0, ClashChoice::Version(at)).expect("settle");
            copies.meet();
            for who in 0..2 {
                assert_eq!(copies.body(who), [a, b][chosen], "{base}");
                assert!(copies.clashes(who).is_empty(), "{base}");
            }
        }
    }
}

#[test]
fn keeping_one_of_the_same_change_removes_the_double() {
    for (base, change) in [
        ("The recieve step.", "The receive step."),
        ("Bring water.", "Bring cold water."),
        ("We are ready", "We are ready."),
    ] {
        let mut copies = copies(base, 2);
        copies.write(0, change);
        copies.write(1, change);
        copies.meet();
        // Both fix it before hearing from each other, and it is still fixed only once.
        for who in 0..2 {
            copies.settle(who, ClashChoice::Version(0)).expect("settle");
            assert_eq!(copies.body(who), change);
        }
        copies.meet();
        for who in 0..2 {
            assert_eq!(copies.body(who), change);
            assert!(copies.clashes(who).is_empty());
        }
    }
}

#[test]
fn both_versions_can_be_kept() {
    let mut copies = copies("We meet on Friday.", 2);
    copies.write(0, "We meet on Monday.");
    copies.write(1, "We meet on Tuesday.");
    copies.meet();
    copies.settle(1, ClashChoice::Both).expect("settle");
    copies.meet();
    for who in 0..2 {
        assert_eq!(copies.body(who), "We meet on Monday Tuesday.");
        assert!(copies.clashes(who).is_empty());
    }
}

#[test]
fn a_sentence_that_is_right_as_it_is_stays_untouched() {
    let mut copies = copies("The venue is confirmed.", 2);
    copies.write(0, "The venue is not confirmed.");
    copies.write(1, "The venue is confirmed and paid.");
    copies.meet();
    // Both say so before hearing from each other.
    for who in 0..2 {
        copies.settle(who, ClashChoice::Both).expect("settle");
    }
    let reviewed = copies.docs[0].heads();
    copies.meet();
    for who in 0..2 {
        assert_eq!(copies.body(who), "The venue is not confirmed and paid.");
        assert!(copies.clashes(who).is_empty());
    }
    // Saying so is nothing to review.
    let heads = copies.docs[0].heads();
    let digest = copies.docs[0]
        .compute_digest(&reviewed, &heads, &[actor(0)])
        .expect("digest");
    assert!(digest.entries.is_empty(), "{digest:#?}");
}

#[test]
fn two_people_choosing_differently_is_a_new_clash() {
    let mut copies = copies("Order 10 chairs.", 2);
    copies.write(0, "Order 15 chairs.");
    copies.write(1, "Order 20 chairs.");
    copies.meet();
    let clashes = copies.clashes(0);
    copies.settle(0, version(&clashes, "15")).expect("settle");
    copies.settle(1, version(&clashes, "20")).expect("settle");
    copies.meet();
    for who in 0..2 {
        let clashes = copies.clashes(who);
        assert_eq!(clashes.len(), 1);
        assert_eq!(versions(&clashes[0]), ["15", "20"]);
    }
    copies.settle(0, version(&clashes, "15")).expect("settle");
    copies.meet();
    assert_eq!(copies.body(1), "Order 15 chairs.");
    assert!(copies.clashes(1).is_empty());
}

#[test]
fn two_people_choosing_alike_are_asked_once_more_at_most() {
    let parking = "Keep this. Parking is free after 6pm. End.";
    for (base, a, b, keep, expected, doubled) in [
        // Nothing has to be typed, so nothing is typed twice.
        (
            "We meet on Friday.",
            "We meet on Monday.",
            "We meet on Tuesday.",
            "Tuesday",
            "We meet on Tuesday.",
            false,
        ),
        (
            "Order 10 chairs.",
            "Order 15 chairs.",
            "Order 20 chairs.",
            "15",
            "Order 15 chairs.",
            true,
        ),
        (
            "Keep this. Parking is free. End.",
            "Keep this. End.",
            parking,
            "Parking is free after 6pm.",
            parking,
            true,
        ),
    ] {
        let mut copies = copies(base, 2);
        copies.write(0, a);
        copies.write(1, b);
        copies.meet();
        let clashes = copies.clashes(0);
        for who in 0..2 {
            copies.settle(who, version(&clashes, keep)).expect("settle");
        }
        copies.meet();
        if doubled {
            let clashes = copies.clashes(0);
            assert_eq!(clashes.len(), 1, "{}: {clashes:#?}", copies.body(0));
            assert_eq!(clashes[0].kind, ClashKind::Same);
            // It can reach into a word that the merge had joined to the old ones.
            assert_eq!(clashes[0].versions.len(), 1);
            assert!(clashes[0].versions[0].text.trim().starts_with(keep));
            // Both take the double out: that is the same removal, and the end of it.
            for who in 0..2 {
                copies.settle(who, ClashChoice::Version(0)).expect("settle");
            }
            copies.meet();
        }
        for who in 0..2 {
            assert_eq!(copies.body(who), expected);
            assert!(copies.clashes(who).is_empty());
        }
    }
}

#[test]
fn a_clash_keeps_its_name_while_people_work_elsewhere() {
    let mut copies = copies("Order 10 chairs. Lunch is at noon.", 2);
    copies.write(0, "Order 15 chairs. Lunch is at noon.");
    copies.write(1, "Order 20 chairs. Lunch is at noon.");
    copies.meet();
    let clashes = copies.clashes(0);
    let (id, choice) = (clashes[0].id.clone(), version(&clashes, "20"));

    copies.write(1, "Order 25 chairs. Lunch is served at noon.");
    copies.meet();
    copies.settle_id(0, &id, choice).expect("settle");
    copies.meet();
    assert_eq!(copies.body(1), "Order 20 chairs. Lunch is served at noon.");

    // Settled, it is gone, and nothing is written.
    let before = copies.docs[0].heads();
    let again = copies.settle_id(0, &id, choice);
    assert!(matches!(again, Err(WeftError::InvalidOperation(_))));
    assert_eq!(copies.docs[0].heads(), before);
}

#[test]
fn a_choice_that_is_not_there_changes_nothing() {
    let mut copies = copies("Order 10 chairs.", 2);
    copies.write(0, "Order 15 chairs.");
    copies.write(1, "Order 20 chairs.");
    copies.meet();
    for choice in [ClashChoice::Version(2), ClashChoice::Both] {
        let result = copies.settle(0, choice);
        assert!(matches!(result, Err(WeftError::InvalidOperation(_))));
    }
    assert_eq!(copies.body(0), "Order 25 chairs.");
}

#[test]
fn a_formatted_section_keeps_its_formatting() {
    let mut blocks = plain_blocks("Title\nOrder 10 chairs today.");
    blocks[0].block_type = weft_core::BlockType::Heading;
    blocks[0].level = Some(2);
    let mut bold = blocks[1].spans[0].clone();
    bold.text = "today".into();
    bold.marks.bold = true;
    let mut end = blocks[1].spans[0].clone();
    end.text = ".".into();
    blocks[1].spans[0].text = "Order 10 chairs ".into();
    blocks[1].spans.extend([bold, end]);

    let mut copies = copies("", 2);
    let node = copies.node;
    let write = |copies: &mut Copies, who: usize, number: &str| {
        let mut blocks = blocks.clone();
        blocks[1].spans[0].text = format!("Order {number} chairs ");
        copies.docs[who]
            .edit_node_body_blocks(node, &blocks)
            .expect("edit");
        copies.docs[who].flush_commit().expect("commit");
        blocks
    };
    write(&mut copies, 0, "10");
    copies.meet();
    copies.start = copies.docs[0].heads();
    write(&mut copies, 0, "15");
    let chosen = write(&mut copies, 1, "20");
    copies.meet();
    let clashes = copies.clashes(0);
    assert_eq!(versions(&clashes[0]), ["15", "20"]);
    copies.settle(0, version(&clashes, "20")).expect("settle");
    copies.meet();
    for doc in &copies.docs {
        let tree = doc.project_tree(None).expect("tree");
        assert_eq!(tree.nodes[&node].body_blocks.as_ref(), Some(&chosen));
    }
}

#[test]
fn a_settled_clash_survives_a_restart_and_reaches_the_other_computer() {
    let (avery, noor) = (
        common::Computer::new("Avery"),
        common::Computer::new("Noor"),
    );
    let (mut a, mut b) = (avery.start(), noor.start());
    let doc_id = a.create_document("Plan").expect("create");
    let node = a
        .add_node(
            doc_id,
            None,
            "Notes".into(),
            "Order 10 chairs.".into(),
            None,
        )
        .expect("node");
    common::join(doc_id, &mut a, &mut b);
    for svc in [&mut a, &mut b] {
        let heads = svc
            .compute_digest(doc_id, None)
            .expect("digest")
            .target_heads;
        let heads: Vec<_> = heads.iter().map(|h| h.parse().expect("hash")).collect();
        svc.mark_reviewed(doc_id, &heads).expect("reviewed");
    }

    a.edit_node_body(doc_id, node, "Order 15 chairs.")
        .expect("a");
    b.edit_node_body(doc_id, node, "Order 20 chairs.")
        .expect("b");
    a.flush_document(doc_id).expect("save a");
    b.flush_document(doc_id).expect("save b");
    common::sync(doc_id, &mut a, &mut b).expect("sync");
    assert_eq!(common::body_of(&a, doc_id, node), "Order 25 chairs.");

    let digest = a.compute_digest(doc_id, None).expect("digest");
    let clashes = &digest.entries[0].clashes;
    a.settle_clash(doc_id, node, &clashes[0].id, version(clashes, "20"))
        .expect("settle");
    a.flush_document(doc_id).expect("save");
    drop(a);
    let mut a = avery.start();
    a.open_document(doc_id).expect("open");
    assert_eq!(common::body_of(&a, doc_id, node), "Order 20 chairs.");
    common::sync(doc_id, &mut a, &mut b).expect("sync");
    assert_eq!(common::body_of(&b, doc_id, node), "Order 20 chairs.");
    for svc in [&mut a, &mut b] {
        let digest = svc.compute_digest(doc_id, None).expect("digest");
        assert!(digest.entries.iter().all(|entry| entry.clashes.is_empty()));
    }
}
