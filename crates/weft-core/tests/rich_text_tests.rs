//! TEST-055: rich section bodies in `weft-core` (Stage 6e, `ADR-0010`, `FR-035`).

use automerge::{ActorId, ChangeHash};
use weft_core::rich_text::{is_plain_content, normalize_blocks, plain_blocks, plain_text};
use weft_core::{
    BlockType, BodyBlock, DocumentId, InlineMarks, InlineSpan, NodeId, ParentKind, WeftDocument,
    WeftError,
};

fn actor(byte: u8) -> ActorId {
    ActorId::from([byte; 16])
}

fn sync_docs(a: &mut WeftDocument, b: &mut WeftDocument) {
    let mut a_state = automerge::sync::State::new();
    let mut b_state = automerge::sync::State::new();
    for _ in 0..128 {
        let msg_a = a.generate_sync_message(&mut a_state);
        let sent_a = msg_a.is_some();
        if let Some(bytes) = msg_a {
            b.receive_sync_message(&mut b_state, &bytes)
                .expect("b receive");
        }
        let msg_b = b.generate_sync_message(&mut b_state);
        let sent_b = msg_b.is_some();
        if let Some(bytes) = msg_b {
            a.receive_sync_message(&mut a_state, &bytes)
                .expect("a receive");
        }
        if !sent_a && !sent_b {
            return;
        }
    }
    panic!("sync did not settle");
}

/// A document with one section whose body is `body`, committed.
fn doc_with_body(body: &str) -> (WeftDocument, NodeId) {
    let mut doc = WeftDocument::create_document(DocumentId::new(), actor(1), "Rich").unwrap();
    let id = doc
        .add_node(None, "Section".into(), body.into(), None)
        .unwrap();
    doc.flush_commit().unwrap();
    (doc, id)
}

/// A second replica that has everything `a` has, editing as another actor.
fn peer_of(a: &mut WeftDocument, byte: u8) -> WeftDocument {
    let mut b = WeftDocument::empty_for_sync(a.doc_id(), actor(byte));
    sync_docs(a, &mut b);
    b
}

fn text(t: &str) -> InlineSpan {
    InlineSpan {
        text: t.into(),
        marks: InlineMarks::default(),
    }
}

fn styled(t: &str, marks: InlineMarks) -> InlineSpan {
    InlineSpan {
        text: t.into(),
        marks,
    }
}

fn bold() -> InlineMarks {
    InlineMarks {
        bold: true,
        ..InlineMarks::default()
    }
}

fn italic() -> InlineMarks {
    InlineMarks {
        italic: true,
        ..InlineMarks::default()
    }
}

fn link(target: &str) -> InlineMarks {
    InlineMarks {
        link: Some(target.into()),
        ..InlineMarks::default()
    }
}

fn block(block_type: BlockType, parents: Vec<ParentKind>, spans: Vec<InlineSpan>) -> BodyBlock {
    BodyBlock {
        block_type,
        level: None,
        parents,
        row_start: false,
        cell_start: false,
        spans,
    }
}

fn para(spans: Vec<InlineSpan>) -> BodyBlock {
    block(BlockType::Paragraph, vec![], spans)
}

fn heading(level: u8, t: &str) -> BodyBlock {
    BodyBlock {
        block_type: BlockType::Heading,
        level: Some(level),
        parents: vec![],
        row_start: false,
        cell_start: false,
        spans: vec![text(t)],
    }
}

fn blocks_of(doc: &WeftDocument, id: NodeId) -> Option<Vec<BodyBlock>> {
    doc.project_tree(None).unwrap().nodes[&id]
        .body_blocks
        .clone()
}

fn body_of(doc: &WeftDocument, id: NodeId) -> String {
    doc.project_tree(None).unwrap().nodes[&id].body.clone()
}

#[test]
fn plain_bodies_stay_plain_through_unformatted_block_writes() {
    let (mut doc, id) = doc_with_body("first\nsecond");
    assert_eq!(blocks_of(&doc, id), None);

    doc.edit_node_body_blocks(id, &plain_blocks("first\n\nsecond, longer"))
        .unwrap();
    doc.flush_commit().unwrap();

    let tree = doc.project_tree(None).unwrap();
    assert_eq!(tree.nodes[&id].body, "first\n\nsecond, longer");
    // No block marker was written: a body with one would read back as rich.
    assert_eq!(tree.nodes[&id].body_blocks, None);
    assert!(is_plain_content(&plain_blocks("a\n\nb")));
    assert_eq!(plain_text(&plain_blocks("a\n\nb\n")), "a\n\nb\n");
}

#[test]
fn the_first_formatted_write_converts_and_the_projection_reads_it_back() {
    let (mut doc, id) = doc_with_body("Title\nsome bold words");
    let before = doc.heads();
    let blocks = vec![
        heading(1, "Title"),
        para(vec![text("some "), styled("bold", bold()), text(" words")]),
    ];
    doc.edit_node_body_blocks(id, &blocks).unwrap();
    doc.flush_commit().unwrap();

    assert_eq!(blocks_of(&doc, id), Some(blocks.clone()));
    assert_eq!(body_of(&doc, id), "Title\nsome bold words");

    // History still reads the plain body as it was.
    let old = doc.project_tree(Some(&before)).unwrap();
    assert_eq!(old.nodes[&id].body, "Title\nsome bold words");
    assert_eq!(old.nodes[&id].body_blocks, None);

    // Saved bytes load back to the same blocks.
    let bytes = doc.save();
    let reopened = WeftDocument::open_document(doc.doc_id(), &bytes, actor(9)).unwrap();
    assert_eq!(blocks_of(&reopened, id), Some(blocks));
}

#[test]
fn lists_nesting_quotes_links_and_hard_breaks_round_trip() {
    let (mut doc, id) = doc_with_body("");
    let blocks = vec![
        heading(2, "Plan"),
        block(BlockType::UnorderedListItem, vec![], vec![text("one")]),
        block(
            BlockType::UnorderedListItem,
            vec![ParentKind::UnorderedListItem],
            vec![text("nested")],
        ),
        block(
            BlockType::OrderedListItem,
            vec![ParentKind::UnorderedListItem, ParentKind::UnorderedListItem],
            vec![styled("deeper", italic())],
        ),
        block(
            BlockType::Paragraph,
            vec![ParentKind::Blockquote],
            vec![text("quoted\nsecond line")],
        ),
        para(vec![
            text("see "),
            styled("the docs", link("https://example.org/docs")),
            text(" or "),
            styled("mail", link("mailto:team@example.org")),
        ]),
        para(vec![styled(
            "code",
            InlineMarks {
                code: true,
                strike: true,
                ..InlineMarks::default()
            },
        )]),
    ];
    doc.edit_node_body_blocks(id, &blocks).unwrap();
    doc.flush_commit().unwrap();
    assert_eq!(blocks_of(&doc, id), Some(blocks));
    assert_eq!(
        body_of(&doc, id),
        "Plan\none\nnested\ndeeper\nquoted\nsecond line\nsee the docs or mail\ncode"
    );
}

#[test]
fn text_edits_keep_formatting_and_unformatting_removes_it() {
    let (mut doc, id) = doc_with_body("");
    doc.edit_node_body_blocks(id, &[para(vec![styled("bold", bold()), text(" tail")])])
        .unwrap();
    doc.flush_commit().unwrap();

    doc.edit_node_body_blocks(
        id,
        &[para(vec![styled("bold", bold()), text(" tail, longer")])],
    )
    .unwrap();
    doc.flush_commit().unwrap();
    assert_eq!(
        blocks_of(&doc, id),
        Some(vec![para(vec![
            styled("bold", bold()),
            text(" tail, longer")
        ])])
    );

    doc.edit_node_body_blocks(id, &[para(vec![text("bold tail, longer")])])
        .unwrap();
    doc.flush_commit().unwrap();
    // Still a rich body (it never converts back), now with no marks.
    assert_eq!(
        blocks_of(&doc, id),
        Some(vec![para(vec![text("bold tail, longer")])])
    );
}

#[test]
fn writes_are_normalized_like_the_projection() {
    let blocks = vec![para(vec![
        text("a\r\nb"),
        text(""),
        text("c\u{fffc}d"),
        styled("x", bold()),
        styled("y", bold()),
    ])];
    let normalized = normalize_blocks(&blocks).unwrap();
    assert_eq!(
        normalized,
        vec![para(vec![text("a\nbcd"), styled("xy", bold())])]
    );
    assert_eq!(normalize_blocks(&[]).unwrap(), vec![para(vec![])]);
}

#[test]
fn invalid_blocks_are_refused_before_anything_is_written() {
    let (mut doc, id) = doc_with_body("keep me");
    let secret = "https://intranet.example/secret path";
    let cases: Vec<Vec<BodyBlock>> = vec![
        vec![BodyBlock {
            level: Some(4),
            ..heading(1, "x")
        }],
        vec![BodyBlock {
            level: None,
            ..heading(1, "x")
        }],
        vec![BodyBlock {
            level: Some(1),
            ..para(vec![text("x")])
        }],
        vec![block(
            BlockType::UnorderedListItem,
            vec![ParentKind::UnorderedListItem; 7],
            vec![text("too deep")],
        )],
        vec![para(vec![styled("x", link("javascript:alert(1)"))])],
        vec![para(vec![styled("x", link("ftp://example.org"))])],
        vec![para(vec![styled("x", link("https://"))])],
        vec![para(vec![styled("x", link(secret))])],
        vec![para(vec![styled(
            "x",
            link(&format!("https://example.org/{}", "a".repeat(2048))),
        )])],
    ];
    for blocks in cases {
        let err = doc.edit_node_body_blocks(id, &blocks).unwrap_err();
        assert!(matches!(err, WeftError::InvalidOperation(_)), "{err:?}");
        assert!(
            !err.to_string().contains("intranet"),
            "error quotes a link target"
        );
        assert_eq!(doc.pending_ops(), 0, "nothing may be written");
    }
    assert_eq!(body_of(&doc, id), "keep me");
    assert_eq!(blocks_of(&doc, id), None);
}

#[test]
fn a_plain_write_never_drops_formatting() {
    let (mut doc, id) = doc_with_body("");
    doc.edit_node_body_blocks(id, &[para(vec![styled("bold", bold())])])
        .unwrap();
    doc.flush_commit().unwrap();
    let err = doc.edit_node_body(id, "bold").unwrap_err();
    assert!(matches!(err, WeftError::InvalidOperation(_)));
    assert_eq!(
        blocks_of(&doc, id),
        Some(vec![para(vec![styled("bold", bold())])])
    );
}

#[test]
fn writing_the_current_content_writes_nothing() {
    let (mut doc, id) = doc_with_body("plain");
    doc.edit_node_body_blocks(id, &plain_blocks("plain"))
        .unwrap();
    assert_eq!(doc.pending_ops(), 0);

    let blocks = vec![heading(3, "h"), para(vec![styled("b", bold())])];
    doc.edit_node_body_blocks(id, &blocks).unwrap();
    doc.flush_commit().unwrap();
    doc.edit_node_body_blocks(id, &blocks).unwrap();
    assert_eq!(doc.pending_ops(), 0);
}

#[test]
fn a_literal_placeholder_in_a_plain_body_stays_plain() {
    let (mut doc, id) = doc_with_body("");
    doc.edit_node_body(id, "x\u{fffc}y").unwrap();
    doc.flush_commit().unwrap();
    assert_eq!(body_of(&doc, id), "x\u{fffc}y");
    assert_eq!(blocks_of(&doc, id), None);
}

#[test]
fn concurrent_formatting_and_text_edits_converge() {
    let (mut a, id) = doc_with_body("");
    // A heading makes the body rich from the start, so both peers edit the same markers.
    a.edit_node_body_blocks(id, &[heading(1, "Title"), para(vec![text("hello world")])])
        .unwrap();
    a.flush_commit().unwrap();
    let mut b = peer_of(&mut a, 2);

    // A bolds "hello"; B, at the same time, adds text and turns the paragraph into a list item.
    a.edit_node_body_blocks(
        id,
        &[
            heading(1, "Title"),
            para(vec![styled("hello", bold()), text(" world")]),
        ],
    )
    .unwrap();
    a.flush_commit().unwrap();
    b.edit_node_body_blocks(
        id,
        &[
            heading(1, "Title"),
            block(
                BlockType::OrderedListItem,
                vec![],
                vec![text("hello world again")],
            ),
        ],
    )
    .unwrap();
    b.flush_commit().unwrap();

    sync_docs(&mut a, &mut b);
    let merged = blocks_of(&a, id);
    assert_eq!(merged, blocks_of(&b, id));
    assert_eq!(
        merged,
        Some(vec![
            heading(1, "Title"),
            block(
                BlockType::OrderedListItem,
                vec![],
                vec![styled("hello", bold()), text(" world again")],
            ),
        ])
    );
}

#[test]
fn concurrent_typing_beside_formatted_runs_converges() {
    let (mut a, id) = doc_with_body("");
    a.edit_node_body_blocks(id, &[heading(1, "H"), para(vec![text("bold | site.")])])
        .unwrap();
    a.flush_commit().unwrap();
    let mut b = peer_of(&mut a, 2);

    // A formats two words while B, at the same time, types right after each of them.
    a.edit_node_body_blocks(
        id,
        &[
            heading(1, "H"),
            para(vec![
                styled("bold", bold()),
                text(" | "),
                styled("site", link("https://example.org")),
                text("."),
            ]),
        ],
    )
    .unwrap();
    a.flush_commit().unwrap();
    b.edit_node_body_blocks(id, &[heading(1, "H"), para(vec![text("bolder | sites.")])])
        .unwrap();
    b.flush_commit().unwrap();

    sync_docs(&mut a, &mut b);
    let merged = blocks_of(&a, id).expect("rich");
    assert_eq!(Some(merged.clone()), blocks_of(&b, id));
    assert_eq!(body_of(&a, id), "H\nbolder | sites.");
    // Both formats survive. Whether text typed exactly at a run's edge joins the run depends
    // on Automerge's operation order (Known-Limitations §17); every replica agrees.
    let runs = &merged[1].spans;
    assert!(runs
        .iter()
        .any(|r| r.marks.bold && r.text.starts_with("bold")));
    assert!(runs
        .iter()
        .any(|r| r.marks.link.as_deref() == Some("https://example.org")
            && r.text.starts_with("site")));
}

#[test]
fn concurrent_first_formatting_on_two_peers_converges() {
    let (mut a, id) = doc_with_body("one\ntwo");
    let mut b = peer_of(&mut a, 2);

    a.edit_node_body_blocks(
        id,
        &[para(vec![styled("one", bold())]), para(vec![text("two")])],
    )
    .unwrap();
    a.flush_commit().unwrap();
    b.edit_node_body_blocks(
        id,
        &[para(vec![text("one")]), para(vec![styled("two", italic())])],
    )
    .unwrap();
    b.flush_commit().unwrap();

    sync_docs(&mut a, &mut b);
    let merged_a = a.project_tree(None).unwrap();
    let merged_b = b.project_tree(None).unwrap();
    assert_eq!(merged_a.nodes[&id], merged_b.nodes[&id]);
    // Both formats survive. Each peer split the same plain text, so the merge can hold empty
    // paragraphs where both inserted a block marker (Known-Limitations §17).
    let blocks = merged_a.nodes[&id].body_blocks.clone().expect("rich");
    let texts: Vec<String> = blocks
        .iter()
        .map(BodyBlock::text)
        .filter(|t| !t.is_empty())
        .collect();
    assert_eq!(texts, vec!["one".to_string(), "two".to_string()]);
    assert!(blocks.iter().any(|b| b.spans.iter().any(|s| s.marks.bold)));
    assert!(blocks
        .iter()
        .any(|b| b.spans.iter().any(|s| s.marks.italic)));
}

#[test]
fn projected_nodes_serialize_blocks_and_older_json_still_reads() {
    let (mut doc, id) = doc_with_body("");
    doc.edit_node_body_blocks(id, &[heading(2, "H"), para(vec![styled("b", bold())])])
        .unwrap();
    doc.flush_commit().unwrap();
    let node = doc.project_tree(None).unwrap().nodes[&id].clone();
    let json = serde_json::to_value(&node).unwrap();
    assert_eq!(
        json["body_blocks"],
        serde_json::json!([
            { "type": "heading", "level": 2, "parents": [], "spans": [{ "text": "H", "marks": {} }] },
            { "type": "paragraph", "parents": [], "spans": [{ "text": "b", "marks": { "bold": true } }] }
        ])
    );

    let mut older = json.clone();
    older.as_object_mut().unwrap().remove("body_blocks");
    let read: weft_core::ProjectedNode = serde_json::from_value(older).unwrap();
    assert_eq!(read.body_blocks, None);
}

#[test]
fn heads_type_is_still_a_change_hash_list() {
    // Guards the signature the desktop shell relies on for historical reads.
    let (mut doc, _id) = doc_with_body("x");
    let heads: Vec<ChangeHash> = doc.heads();
    assert!(doc.project_tree(Some(&heads)).is_ok());
}

/// The fixtures `apps/desktop/src/__tests__/rich_text.test.ts` also checks, so `richText.ts` and
/// `rich_text` agree on blocks and the plain projection (`TEST-058`).
#[test]
fn shared_fixtures_round_trip_through_automerge() {
    #[derive(serde::Deserialize)]
    struct Fixture {
        name: String,
        plain: String,
        blocks: Vec<BodyBlock>,
    }
    let fixtures: Vec<Fixture> =
        serde_json::from_str(include_str!("fixtures/rich_text_fixtures.json")).unwrap();
    assert!(fixtures.len() >= 8);
    for fixture in fixtures {
        assert_eq!(
            plain_text(&fixture.blocks),
            fixture.plain,
            "{}",
            fixture.name
        );
        assert_eq!(
            normalize_blocks(&fixture.blocks).unwrap(),
            fixture.blocks,
            "{} is already normalized",
            fixture.name
        );
        let (mut doc, id) = doc_with_body("");
        doc.edit_node_body_blocks(id, &fixture.blocks).unwrap();
        doc.flush_commit().unwrap();
        let reopened = WeftDocument::open_document(doc.doc_id(), &doc.save(), actor(7)).unwrap();
        let node = reopened.project_tree(None).unwrap().nodes[&id].clone();
        assert_eq!(node.body, fixture.plain, "{}", fixture.name);
        let expected = if is_plain_content(&fixture.blocks) {
            None
        } else {
            Some(fixture.blocks.clone())
        };
        assert_eq!(node.body_blocks, expected, "{}", fixture.name);
    }
}
