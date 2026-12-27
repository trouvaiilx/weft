//! TEST-055: tables in section bodies (`FR-035`, `ADR-0010` §8).

use automerge::ActorId;
use weft_core::rich_text::normalize_blocks;
use weft_core::{
    merge_body_blocks, BlockType, BodyBlock, CellStart, DocumentId, InlineMarks, InlineSpan,
    NodeId, ParentKind, SemanticFacet, WeftDocument, WeftError,
};

const CELL: ParentKind = ParentKind::TableCell;
const HEADER: ParentKind = ParentKind::TableHeader;

fn actor(byte: u8) -> ActorId {
    ActorId::from([byte; 16])
}

fn block(parents: &[ParentKind], starts: Option<CellStart>, text: &str) -> BodyBlock {
    BodyBlock {
        block_type: BlockType::Paragraph,
        level: None,
        parents: parents.to_vec(),
        starts,
        spans: if text.is_empty() {
            Vec::new()
        } else {
            vec![InlineSpan {
                text: text.into(),
                marks: InlineMarks::default(),
            }]
        },
    }
}

fn para(text: &str) -> BodyBlock {
    block(&[], None, text)
}

/// A table with one paragraph in each cell; the first row holds header cells.
fn table(rows: &[&[&str]]) -> Vec<BodyBlock> {
    let mut blocks = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        for (x, text) in row.iter().enumerate() {
            let starts = match (y, x) {
                (0, 0) => CellStart::Table,
                (_, 0) => CellStart::Row,
                _ => CellStart::Cell,
            };
            blocks.push(block(
                &[if y == 0 { HEADER } else { CELL }],
                Some(starts),
                text,
            ));
        }
    }
    blocks
}

/// The text of every cell, row by row. Text outside a table is a row of its own.
fn rows(blocks: &[BodyBlock]) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    for block in blocks {
        match block.starts {
            Some(CellStart::Cell) => rows.last_mut().unwrap().push(block.text()),
            None if block.cell().is_some() => {
                let cell = rows.last_mut().unwrap().last_mut().unwrap();
                *cell = format!("{cell}/{}", block.text());
            }
            _ => rows.push(vec![block.text()]),
        }
    }
    rows
}

fn doc_with(blocks: &[BodyBlock]) -> (WeftDocument, NodeId) {
    let mut doc = WeftDocument::create_document(DocumentId::new(), actor(1), "Tables").unwrap();
    doc.upsert_actor("One", 100).unwrap();
    let id = doc
        .add_node(None, "Section".into(), String::new(), None)
        .unwrap();
    doc.edit_node_body_blocks(id, blocks).unwrap();
    doc.flush_commit().unwrap();
    (doc, id)
}

fn sync_docs(a: &mut WeftDocument, b: &mut WeftDocument) {
    let mut a_state = automerge::sync::State::new();
    let mut b_state = automerge::sync::State::new();
    for _ in 0..64 {
        let to_b = a.generate_sync_message(&mut a_state);
        if let Some(bytes) = &to_b {
            b.receive_sync_message(&mut b_state, bytes).unwrap();
        }
        let to_a = b.generate_sync_message(&mut b_state);
        if let Some(bytes) = &to_a {
            a.receive_sync_message(&mut a_state, bytes).unwrap();
        }
        if to_a.is_none() && to_b.is_none() {
            return;
        }
    }
    panic!("sync did not settle");
}

fn blocks_of(doc: &WeftDocument, id: NodeId) -> Vec<BodyBlock> {
    doc.project_tree(None).unwrap().nodes[&id]
        .body_blocks
        .clone()
        .expect("a rich body")
}

/// `one` and `two` are written to the same body at the same moment, once with each author's
/// changes winning a tie. Gives both outcomes, each the same on both copies.
fn at_once(base: &[BodyBlock], one: &[BodyBlock], two: &[BodyBlock]) -> [Vec<BodyBlock>; 2] {
    [(5, 9), (9, 5)].map(|(first, second)| {
        let (mut origin, id) = doc_with(base);
        let mut a = WeftDocument::empty_for_sync(origin.doc_id(), actor(first));
        sync_docs(&mut origin, &mut a);
        let mut b = WeftDocument::empty_for_sync(origin.doc_id(), actor(second));
        sync_docs(&mut origin, &mut b);
        a.edit_node_body_blocks(id, one).unwrap();
        a.flush_commit().unwrap();
        b.edit_node_body_blocks(id, two).unwrap();
        b.flush_commit().unwrap();
        sync_docs(&mut a, &mut b);
        let merged = blocks_of(&a, id);
        assert_eq!(merged, blocks_of(&b, id), "both copies read the same");
        assert_eq!(
            normalize_blocks(&merged).unwrap(),
            merged,
            "a merged body is in the form the editor writes"
        );
        merged
    })
}

/// The rows after two edits met through Automerge (both ways round), and through the editor's
/// own merge of an edit made on an older text (both ways round).
fn every_way(base: &[BodyBlock], one: &[BodyBlock], two: &[BodyBlock]) -> Vec<Vec<Vec<String>>> {
    let mut outcomes: Vec<_> = at_once(base, one, two)
        .iter()
        .map(|blocks| rows(blocks))
        .collect();
    for (current, new) in [(one, two), (two, one)] {
        let merged = merge_body_blocks(base, current, new);
        assert_eq!(normalize_blocks(&merged).unwrap(), merged);
        outcomes.push(rows(&merged));
    }
    outcomes
}

fn words(rows: &[Vec<String>]) -> Vec<&str> {
    let mut words: Vec<&str> = rows
        .iter()
        .flatten()
        .flat_map(|cell| cell.split('/'))
        .filter(|text| !text.is_empty())
        .collect();
    words.sort_unstable();
    words
}

#[test]
fn tables_read_back_as_written_and_two_in_a_row_stay_two() {
    let mut blocks = vec![para("before")];
    blocks.extend(table(&[&["Name", "Role"], &["Ada", ""]]));
    blocks.push(block(&[CELL], None, "second paragraph of the last cell"));
    blocks.push(BodyBlock {
        block_type: BlockType::UnorderedListItem,
        ..block(&[CELL, ParentKind::UnorderedListItem], None, "a list in it")
    });
    blocks.extend(table(&[&["only"]]));
    assert_eq!(normalize_blocks(&blocks).unwrap(), blocks);

    let (mut doc, id) = doc_with(&blocks);
    let reopened = WeftDocument::open_document(doc.doc_id(), &doc.save(), actor(3)).unwrap();
    assert_eq!(blocks_of(&reopened, id), blocks);
}

#[test]
fn a_table_inside_anything_is_refused() {
    let (mut doc, id) = doc_with(&[para("keep me"), block(&[CELL], None, "x")]);
    let before = blocks_of(&doc, id);
    for parents in [
        [ParentKind::UnorderedListItem, CELL],
        [ParentKind::Blockquote, HEADER],
        [CELL, CELL],
    ] {
        let err = doc
            .edit_node_body_blocks(id, &[block(&parents, None, "x")])
            .unwrap_err();
        assert!(matches!(err, WeftError::InvalidOperation(_)), "{err:?}");
        assert_eq!(doc.pending_ops(), 0, "nothing may be written");
    }
    assert_eq!(blocks_of(&doc, id), before);
}

#[test]
fn cells_agree_with_the_block_before_them() {
    let normalized = normalize_blocks(&[
        // Not in a table, so it begins nothing.
        block(&[], Some(CellStart::Row), "text"),
        // The first cell after other text begins a table, whatever it says.
        block(&[HEADER], Some(CellStart::Cell), "a"),
        // More of the same cell, so it is a header too.
        block(&[CELL], None, "b"),
        block(&[CELL], Some(CellStart::Cell), "c"),
    ])
    .unwrap();
    assert_eq!(
        normalized,
        [
            block(&[], None, "text"),
            block(&[HEADER], Some(CellStart::Table), "a"),
            block(&[HEADER], None, "b"),
            block(&[CELL], Some(CellStart::Cell), "c"),
        ]
    );
}

#[test]
fn typing_in_two_cells_at_once_keeps_both() {
    let base = table(&[&["Name", "Role"], &["Ada", "Lead"]]);
    let one = table(&[&["Name", "Role"], &["Ada L.", "Lead"]]);
    let two = table(&[&["Name", "Role"], &["Ada", "Lead engineer"]]);
    for outcome in every_way(&base, &one, &two) {
        assert_eq!(outcome[1], ["Ada L.", "Lead engineer"]);
    }
}

#[test]
fn a_row_and_a_column_added_at_once_lose_nothing() {
    let base = table(&[&["Name", "Role"], &["Ada", "Lead"]]);
    let row = table(&[&["Name", "Role"], &["Ada", "Lead"], &["Bo", "Design"]]);
    let column = table(&[&["Name", "Role", "Since"], &["Ada", "Lead", "2024"]]);
    for outcome in every_way(&base, &row, &column) {
        assert_eq!(outcome[0], ["Name", "Role", "Since"], "{outcome:?}");
        assert_eq!(outcome[1][..2], ["Ada", "Lead"], "{outcome:?}");
        assert_eq!(outcome.len(), 3, "still three rows: {outcome:?}");
        assert_eq!(
            words(&outcome),
            ["2024", "Ada", "Bo", "Design", "Lead", "Name", "Role", "Since"]
        );
    }
}

#[test]
fn text_typed_in_a_row_or_column_someone_deletes_is_kept() {
    let base = table(&[&["Name", "Role"], &["Ada", "Lead"], &["Bo", "Design"]]);
    let typed = table(&[&["Name", "Role"], &["Ada", "Lead"], &["Bo Li", "Design"]]);
    let without_row = table(&[&["Name", "Role"], &["Ada", "Lead"]]);
    let without_column = table(&[&["Role"], &["Lead"], &["Design"]]);
    for deleted in [without_row, without_column] {
        for outcome in every_way(&base, &typed, &deleted) {
            assert!(outcome.concat().concat().contains("Li"), "{outcome:?}");
        }
    }
}

#[test]
fn deleting_the_first_row_keeps_the_table_and_an_edit_in_the_next_row() {
    let base = [
        vec![para("before")],
        table(&[&["Name", "Role"], &["Ada", "Lead"]]),
    ]
    .concat();
    let one = [
        vec![para("before")],
        vec![
            block(&[CELL], Some(CellStart::Table), "Ada"),
            block(&[CELL], Some(CellStart::Cell), "Lead"),
        ],
    ]
    .concat();
    let two = [
        vec![para("before")],
        table(&[&["Name", "Role"], &["Ada L.", "Lead"]]),
    ]
    .concat();
    for outcome in every_way(&base, &one, &two) {
        assert_eq!(outcome[0], ["before"]);
        assert_eq!(outcome[1], ["Ada L.", "Lead"], "{outcome:?}");
    }
}

#[test]
fn both_making_the_same_cell_a_header_makes_it_one() {
    let base = [
        block(&[CELL], Some(CellStart::Table), "Name"),
        block(&[CELL], None, "again"),
    ];
    let header = [
        block(&[HEADER], Some(CellStart::Table), "Name"),
        block(&[HEADER], None, "again"),
    ];
    let split = [
        block(&[CELL], Some(CellStart::Table), "Name"),
        block(&[CELL], None, "aga"),
        block(&[CELL], None, "in"),
    ];
    for merged in at_once(&base, &header, &header) {
        assert_eq!(merged, header);
    }
    // One cell never ends up with two kinds.
    for merged in at_once(&base, &header, &split) {
        assert!(
            merged.iter().all(|block| block.parents == [HEADER]),
            "{merged:?}"
        );
    }
}

/// The digest's excerpts and format words for a peer's edit of a table, or `None` when it is
/// not listed.
fn digest_of(before: &[BodyBlock], after: &[BodyBlock]) -> Option<(String, String, bool)> {
    let (mut a, id) = doc_with(before);
    let seen = a.heads();
    let mut b = WeftDocument::empty_for_sync(a.doc_id(), actor(2));
    sync_docs(&mut a, &mut b);
    b.upsert_actor("Two", 200).unwrap();
    b.edit_node_body_blocks(id, after).unwrap();
    b.flush_commit().unwrap();
    sync_docs(&mut a, &mut b);
    let now = a.heads();
    let digest = a.compute_digest(&seen, &now, &[actor(1)]).unwrap();
    digest.entries.iter().find_map(|entry| {
        entry.facets.iter().find_map(|facet| match facet {
            SemanticFacet::Edit {
                before_excerpt,
                after_excerpt,
                formatting_changed,
                ..
            } => Some((
                before_excerpt.clone(),
                after_excerpt.clone(),
                *formatting_changed,
            )),
            _ => None,
        })
    })
}

#[test]
fn the_digest_tells_a_moved_row_start_from_a_format() {
    let base = table(&[&["Name", "Role"], &["Ada", "Lead"], &["Bo", "Design"]]);
    // Without the header row, "Ada" begins the table. Nothing about how it looks changed.
    let mut without_header = base[2..].to_vec();
    without_header[0].starts = Some(CellStart::Table);
    let (_, _, formatting) = digest_of(&base, &without_header).expect("an edit");
    assert!(!formatting);

    // A cell that became a header looks different.
    let mut header = base.clone();
    header[2].parents = vec![HEADER];
    let (_, _, formatting) = digest_of(&base, &header).expect("an edit");
    assert!(formatting);

    // An empty row is listed like an empty line.
    let added = table(&[
        &["Name", "Role"],
        &["Ada", "Lead"],
        &["Bo", "Design"],
        &["", ""],
    ]);
    let row = digest_of(&base, &added);
    let mut line = base.clone();
    line.extend([para(""), para("")]);
    assert_eq!(row, digest_of(&base, &line));
}
