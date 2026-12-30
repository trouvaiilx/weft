//! Files and messages that are damaged, or made to do harm. None may take Weft down, change a
//! document that is already here, or keep its owner from their other documents.

use std::fs;

use automerge::sync::State;
use automerge::ChangeHash;
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use weft_core::{InMemoryStore, ReviewState, WeftError, WeftService};

mod common;
use common::Computer;

const SAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../samples/campus-hackathon-plan.weft"
);

/// Malformed inputs tried per test. About one in fifty makes Automerge panic. Set
/// `WEFT_HOSTILE_RUNS` for a longer search.
fn runs() -> u64 {
    std::env::var("WEFT_HOSTILE_RUNS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(1_500)
}

/// Xorshift: the same damage in every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Changes one to four bytes of `data`.
    fn damage(&mut self, data: &mut [u8]) {
        for _ in 0..=self.roll() % 4 {
            let at = self.roll() as usize % data.len();
            data[at] = match self.roll() % 3 {
                0 => self.roll() as u8,
                1 => data[at] ^ (1 << (self.roll() % 8)),
                _ => 0xff,
            };
        }
    }
}

/// Where the content of an Automerge chunk starts: after a magic number, a checksum of the rest,
/// a type and a length.
fn content_start(chunk: &[u8]) -> usize {
    9 + chunk[9..].iter().take_while(|&&b| b & 0x80 != 0).count() + 1
}

/// Damages a chunk's content and corrects its checksum, as someone who means harm would.
fn damage_chunk(dice: &mut Dice, chunk: &mut [u8]) {
    let start = content_start(chunk);
    dice.damage(&mut chunk[start..]);
    let sum = Sha256::digest(&chunk[8..]);
    chunk[4..8].copy_from_slice(&sum[..4]);
}

fn service(name: &str) -> WeftService<InMemoryStore> {
    let mut svc = WeftService::new(InMemoryStore::new()).expect("service");
    svc.set_local_profile(name.into()).expect("profile");
    svc
}

#[test]
fn a_malformed_weft_file_is_refused_or_opens() {
    let mut file: Value = serde_json::from_slice(&fs::read(SAMPLE).expect("sample")).expect("json");
    let good = STANDARD
        .decode(file["automerge_bytes_b64"].as_str().expect("payload"))
        .expect("base64");
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let mut refused = 0;
    for _ in 0..runs() {
        let mut bytes = good.clone();
        damage_chunk(&mut dice, &mut bytes);
        file["automerge_bytes_b64"] = STANDARD.encode(&bytes).into();
        let mut svc = service("Avery");
        match svc.import_weft(&serde_json::to_vec(&file).expect("file")) {
            // What is let in has to work like any other document.
            Ok(doc_id) => {
                svc.project_tree(doc_id, None).expect("tree");
                svc.compute_digest(doc_id, None).expect("digest");
                assert_eq!(svc.list_documents().expect("list").len(), 1);
                svc.create_document("Another").expect("create");
            }
            Err(WeftError::ArchiveDecodeError(_) | WeftError::InvalidHeads { .. }) => {
                refused += 1;
                assert_eq!(svc.list_documents().expect("list").len(), 0);
            }
            Err(err) => panic!("not an error about the file: {err}"),
        }
    }
    assert!(refused > 0, "the damage did nothing");
}

/// A refused message leaves the document as it was, and the exchange can go on.
#[test]
fn a_malformed_sync_message_changes_nothing() {
    let mut avery = service("Avery");
    let doc_id = avery.create_document("Plan").expect("create");
    let node = avery
        .add_node(doc_id, None, "Venue".into(), "Hall A".into(), None)
        .expect("section");
    avery.flush_document(doc_id).expect("flush");
    let before = avery.export_weft(doc_id, false).expect("export");
    let new_edit = "Hall B, from noon until the evening";
    avery.edit_node_body(doc_id, node, new_edit).expect("edit");

    let mut dice = Dice(0x1234_5678_9abc_def1);
    let (mut refused, mut recovered) = (0, 0);
    for run in 0..runs() {
        let mut noor = service("Noor");
        noor.import_weft(&before).expect("Noor's copy");
        let (mut a, mut n) = (State::new(), State::new());
        let hello = noor.live_generate(doc_id, &mut n).expect("generate");
        avery
            .live_receive(doc_id, &mut a, &hello.expect("hello"))
            .expect("receive");
        let message = avery
            .live_generate(doc_id, &mut a)
            .expect("generate")
            .expect("a message with the edit");

        let mut bad = message.clone();
        let change = bad.windows(4).position(|w| w == [0x85, 0x6f, 0x4a, 0x83]);
        match change {
            Some(at) if run % 2 == 0 => damage_chunk(&mut dice, &mut bad[at..]),
            _ => dice.damage(&mut bad),
        }
        let body = |svc: &WeftService<InMemoryStore>| {
            svc.project_tree(doc_id, None).expect("tree").nodes[&node]
                .body
                .clone()
        };
        if noor.live_receive(doc_id, &mut n, &bad).is_err() {
            refused += 1;
            assert_eq!(body(&noor), "Hall A");
            noor.live_receive(doc_id, &mut n, &message)
                .expect("the message as it was sent");
            // About once in a hundred, Automerge's Bloom filter takes the edit for one Noor has
            // and leaves it out of the first message. The next ones bring it.
            for _ in 0..8 {
                if body(&noor) == new_edit {
                    break;
                }
                if let Some(ask) = noor.live_generate(doc_id, &mut n).expect("generate") {
                    avery.live_receive(doc_id, &mut a, &ask).expect("receive");
                }
                if let Some(more) = avery.live_generate(doc_id, &mut a).expect("generate") {
                    noor.live_receive(doc_id, &mut n, &more).expect("receive");
                }
            }
            assert_eq!(body(&noor), new_edit);
            recovered += 1;
        } else {
            // Well formed, only different: whoever has the invite may write what they like.
            body(&noor);
        }
    }
    assert!(refused > 0, "the damage did nothing");
    assert_eq!(refused, recovered);
}

#[test]
fn a_damaged_document_is_left_out_of_the_list_and_kept_on_disk() {
    let pc = Computer::new("Avery");
    let mut avery = pc.start();
    let good = avery.create_document("Good").expect("create");
    let bad = avery.create_document("Bad").expect("create");
    drop(avery);
    let file = pc.doc_dir(bad).join("doc.automerge");
    fs::write(&file, b"not a document").expect("damage");

    let mut avery = pc.start();
    let listed = avery.list_documents().expect("list");
    assert_eq!(listed.iter().map(|d| d.doc_id).collect::<Vec<_>>(), [good]);
    assert_eq!(
        avery.unreadable_documents().iter().collect::<Vec<_>>(),
        [&bad]
    );
    assert_eq!(fs::read(&file).expect("still there"), b"not a document");
}

/// What was reviewed is worth less than the document it belongs to.
#[test]
fn a_document_opens_whatever_its_review_file_holds() {
    let pc = Computer::new("Avery");
    let doc_id = pc.start().create_document("Plan").expect("create");
    let file = pc.doc_dir(doc_id).join("last_seen.json");
    let good = fs::read_to_string(&file).expect("read");
    let (key, _) = good.split_once(':').expect("one user");
    let elsewhere = "ab".repeat(32);
    for damaged in [
        String::new(),
        "{".to_string(),
        format!("{key}: [\"not a hash\"] }}"),
        // Reviewed further than the document on disk goes, as after a power loss.
        format!("{key}: [\"{elsewhere}\"] }}"),
    ] {
        fs::write(&file, &damaged).expect("damage");
        let mut avery = pc.start();
        let listed = avery.list_documents().expect("list");
        assert_eq!(listed.len(), 1, "with {damaged:?}");
        assert!(!matches!(
            listed[0].review_state,
            ReviewState::Unreviewed { .. }
        ));
        avery.open_document(doc_id).expect("open");
        let digest = avery.compute_digest(doc_id, None).expect("digest");
        let heads: Vec<ChangeHash> = digest
            .target_heads
            .iter()
            .map(|head| head.parse().expect("hash"))
            .collect();
        avery
            .mark_reviewed(doc_id, &heads)
            .expect("the next review writes the file again");
        assert_eq!(fs::read_to_string(&file).expect("read"), good);
    }
}

#[test]
fn a_damaged_profile_is_asked_for_again() {
    let pc = Computer::new("Avery");
    let mut avery = pc.start();
    let doc_id = avery.create_document("Plan").expect("create");
    drop(avery);
    let file = pc
        .doc_dir(doc_id)
        .ancestors()
        .nth(2)
        .expect("workspace")
        .join("local_profile.json");
    fs::write(&file, b"{\"local_user_id\":").expect("damage");

    let mut avery = pc.start();
    assert_eq!(avery.get_local_profile().expect("read"), None);
    avery.set_local_profile("Avery".into()).expect("name");
    assert_eq!(avery.list_documents().expect("list").len(), 1);
    let node = avery
        .add_node(doc_id, None, "Venue".into(), "Hall A".into(), None)
        .expect("edit");
    avery.flush_document(doc_id).expect("save");
    drop(avery);
    let tree = pc.start().project_tree(doc_id, None).expect("tree");
    assert_eq!(tree.nodes[&node].body, "Hall A");
}
