//! Rich section bodies (Stage 6e, `ADR-0010`): formatting stored as Automerge marks and block
//! markers inside the node's existing body `Text`.
//!
//! A body is **plain** until someone first formats it: it holds no block marker and `\n`
//! separates paragraphs, exactly as before Stage 6e. A **rich** body starts every block with a
//! block marker, a map `{type, parents, attrs}` embedded at a `U+FFFC` placeholder, the
//! convention of Automerge's own block tests. Inline formats are marks: `bold`, `italic`,
//! `strike` and `code` (value `true`, expanding after) and `link` (value: the target, not
//! expanding). Readers that need a string use the plain projection: block texts joined with
//! `\n`.

use std::collections::HashMap;
use std::sync::Arc;

use automerge::hydrate;
use automerge::iter::Span;
use automerge::marks::{ExpandMark, MarkSet, UpdateSpansConfig};
use automerge::transaction::Transactable;
use automerge::{AutoCommit, ChangeHash, ObjId, ReadDoc, ScalarValue, Value};

use crate::error::WeftError;
use crate::projection::{crdt_err, normalize_line_endings};
use crate::types::{
    BlockFormat, BlockFormatChange, BlockType, BodyBlock, CellStart, ChangeKind, ChangedRange,
    FormatChange, InlineMarks, InlineSpan, ParentKind,
};

/// The character Automerge stores in a `Text` where a block marker sits.
pub const BLOCK_PLACEHOLDER: char = '\u{fffc}';
/// Deepest nesting a block may have.
pub const MAX_PARENTS: usize = 6;
/// Longest link target accepted, in characters.
pub const MAX_LINK_CHARS: usize = 2048;
/// Longest excerpt of the text a formatting change applies to, in characters.
const MAX_FORMAT_EXCERPT_CHARS: usize = 80;

const MARK_BOLD: &str = "bold";
const MARK_ITALIC: &str = "italic";
const MARK_STRIKE: &str = "strike";
const MARK_CODE: &str = "code";
const MARK_LINK: &str = "link";

/// A body as read from its `Text`: the plain projection, and the blocks when it is rich.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BodyContent {
    pub plain: String,
    pub blocks: Option<Vec<BodyBlock>>,
}

/// Reads a body `Text` at `heads` (or the latest state).
///
/// It is rich only when its text holds a placeholder and Automerge reports a block marker
/// there, so a plain body that happens to contain a literal `U+FFFC` stays plain.
pub(crate) fn read_body(
    doc: &AutoCommit,
    body_obj: &ObjId,
    heads: Option<&[ChangeHash]>,
) -> Result<BodyContent, WeftError> {
    let text = match heads {
        Some(h) => doc.text_at(body_obj, h),
        None => doc.text(body_obj),
    }
    .map_err(crdt_err)?;
    if !text.contains(BLOCK_PLACEHOLDER) {
        return Ok(BodyContent {
            plain: text,
            blocks: None,
        });
    }
    let spans: Vec<Span> = match heads {
        Some(h) => doc.spans_at(body_obj, h).map_err(crdt_err)?.collect(),
        None => doc.spans(body_obj).map_err(crdt_err)?.collect(),
    };
    if !spans.iter().any(|span| matches!(span, Span::Block(_))) {
        return Ok(BodyContent {
            plain: text,
            blocks: None,
        });
    }
    let blocks = blocks_from_spans(spans);
    Ok(BodyContent {
        plain: plain_text(&blocks),
        blocks: Some(blocks),
    })
}

/// The plain projection of a block list: block texts joined with `\n`.
pub fn plain_text(blocks: &[BodyBlock]) -> String {
    blocks
        .iter()
        .map(BodyBlock::text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The blocks a plain body reads as in the editor: one paragraph per line.
pub fn plain_blocks(plain: &str) -> Vec<BodyBlock> {
    normalize_line_endings(plain)
        .split('\n')
        .map(|line| BodyBlock {
            block_type: BlockType::Paragraph,
            level: None,
            parents: Vec::new(),
            starts: None,
            spans: if line.is_empty() {
                Vec::new()
            } else {
                vec![InlineSpan {
                    text: line.to_string(),
                    marks: InlineMarks::default(),
                }]
            },
        })
        .collect()
}

/// Checks a block list from a client and puts it in the form the projection reads back:
/// `\r\n` as `\n`, no placeholder characters, no empty runs, adjacent runs with equal marks
/// merged, and at least one block. Any rule broken is `InvalidOperation`, before anything
/// is written. Messages never quote body text or link targets (`NFR-010`).
pub fn normalize_blocks(blocks: &[BodyBlock]) -> Result<Vec<BodyBlock>, WeftError> {
    let mut normalized = Vec::with_capacity(blocks.len().max(1));
    for block in blocks {
        match (block.block_type, block.level) {
            (BlockType::Heading, Some(1..=3)) => {}
            (BlockType::Heading, _) => {
                return Err(WeftError::InvalidOperation(
                    "a heading needs a level from 1 to 3".into(),
                ));
            }
            (_, Some(_)) => {
                return Err(WeftError::InvalidOperation(
                    "only a heading has a level".into(),
                ));
            }
            (_, None) => {}
        }
        if block.parents.len() > MAX_PARENTS {
            return Err(WeftError::InvalidOperation(format!(
                "a block can be nested at most {MAX_PARENTS} levels deep"
            )));
        }
        if block.parents.iter().skip(1).any(|parent| parent.is_cell()) {
            return Err(WeftError::InvalidOperation(
                "a table cannot be inside a list, a quote or another table".into(),
            ));
        }
        let mut spans = Vec::with_capacity(block.spans.len());
        for span in &block.spans {
            if let Some(target) = &span.marks.link {
                validate_link(target)?;
            }
            let text: String = normalize_line_endings(&span.text)
                .chars()
                .filter(|&c| c != BLOCK_PLACEHOLDER)
                .collect();
            push_span(&mut spans, text, span.marks.clone());
        }
        normalized.push(BodyBlock {
            block_type: block.block_type,
            level: block.level,
            parents: block.parents.clone(),
            starts: block.starts,
            spans,
        });
    }
    if normalized.is_empty() {
        normalized.push(BodyBlock {
            block_type: BlockType::Paragraph,
            level: None,
            parents: Vec::new(),
            starts: None,
            spans: Vec::new(),
        });
    }
    settle_cells(&mut normalized);
    Ok(normalized)
}

/// Makes every block agree with the one before it about the table they are in. Edits that met,
/// or another build, can leave a table without its first block, and a cell with two kinds.
///
/// Rows may still have different numbers of cells: two people can add a row and a column at the
/// same moment. The editor shows the missing cells empty, and writes none of them.
pub(crate) fn settle_cells(blocks: &mut [BodyBlock]) {
    let mut previous = None;
    for block in blocks {
        settle_cell(block, previous);
        previous = block.cell();
    }
}

/// [`settle_cells`] for one block; `previous` is the cell the block before it is in.
fn settle_cell(block: &mut BodyBlock, previous: Option<ParentKind>) {
    block.starts = match (block.cell(), previous, block.starts) {
        (None, ..) => None,
        (Some(_), None, _) => Some(CellStart::Table),
        (Some(_), Some(cell), None) => {
            block.parents[0] = cell;
            None
        }
        (Some(_), Some(_), starts) => starts,
    };
}

/// A link target must be an `http`, `https` or `mailto` address of at most
/// [`MAX_LINK_CHARS`] characters, with no spaces or control characters.
pub fn validate_link(target: &str) -> Result<(), WeftError> {
    let lower = target.to_ascii_lowercase();
    let rest = ["https://", "http://", "mailto:"]
        .iter()
        .find_map(|scheme| lower.strip_prefix(scheme));
    let ok = matches!(rest, Some(rest) if !rest.is_empty())
        && target.chars().count() <= MAX_LINK_CHARS
        && !target.chars().any(|c| c.is_control() || c.is_whitespace());
    if ok {
        Ok(())
    } else {
        Err(WeftError::InvalidOperation(format!(
            "a link must be an http, https or mailto address of at most {MAX_LINK_CHARS} characters"
        )))
    }
}

/// True when the blocks carry nothing a plain body cannot hold: top-level paragraphs with no
/// formats and no hard line breaks.
pub fn is_plain_content(blocks: &[BodyBlock]) -> bool {
    blocks.iter().all(|block| {
        block.block_type == BlockType::Paragraph
            && block.parents.is_empty()
            && block
                .spans
                .iter()
                .all(|span| span.marks.is_empty() && !span.text.contains('\n'))
    })
}

/// Writes normalized `blocks` to a body whose current content is `current`.
///
/// A plain body given plain content stays plain and is written with `update_text`, so
/// unformatted editing makes the same operations as before Stage 6e. Anything else is
/// written with `update_spans`; on a plain body that first write turns its `\n` characters
/// into block markers. Returns false, writing nothing, when the content is unchanged.
pub(crate) fn write_blocks(
    doc: &mut AutoCommit,
    body_obj: &ObjId,
    current: &BodyContent,
    blocks: &[BodyBlock],
) -> Result<bool, WeftError> {
    if current.blocks.is_none() && is_plain_content(blocks) {
        let joined = plain_text(blocks);
        if joined == current.plain {
            return Ok(false);
        }
        doc.update_text(body_obj, &joined).map_err(crdt_err)?;
        return Ok(true);
    }
    if current.blocks.as_deref() == Some(blocks) {
        return Ok(false);
    }
    doc.update_spans(body_obj, update_config(), to_spans(blocks))
        .map_err(crdt_err)?;
    Ok(true)
}

/// How a character is shown: its block's type, level and parents, and its marks. A `\n` in a
/// plain body separates paragraphs, so it differs from a `\n` line break inside a rich block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CharFormat {
    pub block: BlockFormat,
    pub marks: InlineMarks,
    pub paragraph_break: bool,
}

/// One element of a body's `Text` in order: a block marker, or some text.
pub(crate) struct BodyElement {
    pub id: ObjId,
    /// `None` for a block marker.
    pub text: Option<ElementText>,
    /// The block a marker starts; `None` for text.
    pub block: Option<BlockFormat>,
    /// What that block begins in a table.
    pub starts: Option<CellStart>,
    /// Where it ends in the plain projection, in UTF-16 code units.
    pub end: u32,
}

pub(crate) struct ElementText {
    pub text: String,
    /// Index into the interned formats.
    pub format: usize,
    pub start: u32,
}

impl ElementText {
    /// A line end has nothing to show, so it is never reported as changed text.
    fn is_line_end(&self) -> bool {
        self.text.chars().all(|c| c == '\n' || c == '\r')
    }
}

/// A body's elements, and the formats they point into.
pub(crate) struct BodyElements {
    pub elements: Vec<BodyElement>,
    pub formats: Vec<CharFormat>,
}

/// Every element of a body at `heads` in order, with the format of its characters, so the
/// same character can be found at other heads by its element id (`ADR-0010` §5).
///
/// `None` when the elements could not be lined up with the spans, which a well-formed body
/// never causes.
pub(crate) fn body_elements(
    doc: &AutoCommit,
    body_obj: &ObjId,
    heads: &[ChangeHash],
) -> Result<Option<BodyElements>, WeftError> {
    enum Token {
        Block(BlockFormat, Option<CellStart>),
        Char(char, usize),
    }
    fn intern(formats: &mut Vec<CharFormat>, format: CharFormat) -> usize {
        match formats.iter().position(|f| *f == format) {
            Some(index) => index,
            None => {
                formats.push(format);
                formats.len() - 1
            }
        }
    }

    let spans: Vec<Span> = doc.spans_at(body_obj, heads).map_err(crdt_err)?.collect();
    let plain = !spans.iter().any(|span| matches!(span, Span::Block(_)));
    let mut formats: Vec<CharFormat> = Vec::new();
    let mut tokens: Vec<Token> = Vec::new();
    let mut block = empty_paragraph();
    for span in spans {
        match span {
            Span::Block(map) => {
                let previous = block.cell();
                block = block_from_map(&map);
                settle_cell(&mut block, previous);
                tokens.push(Token::Block(block_format(&block), block.starts));
            }
            Span::Text { text, marks } => {
                let format = CharFormat {
                    block: block_format(&block),
                    marks: marks_from_set(marks.as_deref()),
                    paragraph_break: false,
                };
                let index = intern(&mut formats, format.clone());
                let break_index = plain.then(|| {
                    intern(
                        &mut formats,
                        CharFormat {
                            paragraph_break: true,
                            ..format
                        },
                    )
                });
                tokens.extend(text.chars().map(|c| match break_index {
                    Some(break_index) if c == '\n' => Token::Char(c, break_index),
                    _ => Token::Char(c, index),
                }));
            }
        }
    }

    // Walk the elements in order: block markers are objects; mark boundaries read as the
    // strings `markBegin` and `markEnd` and are skipped; every other string is text.
    let mut elements = Vec::with_capacity(tokens.len());
    let mut at: u32 = 0;
    let mut block_open = false;
    let mut next = tokens.iter().peekable();
    for (value, id) in doc.values_at(body_obj, heads) {
        match value {
            Value::Object(_) => {
                let Some(Token::Block(block, starts)) = next.next() else {
                    return Ok(None);
                };
                // The plain projection joins blocks with a line end.
                at += u32::from(block_open);
                block_open = true;
                elements.push(BodyElement {
                    id,
                    text: None,
                    block: Some(block.clone()),
                    starts: *starts,
                    end: at,
                });
            }
            Value::Scalar(scalar) => {
                let ScalarValue::Str(text) = scalar.as_ref() else {
                    continue;
                };
                if text.as_str() == "markBegin" || text.as_str() == "markEnd" {
                    continue;
                }
                let start = at;
                let mut first = None;
                for c in text.chars() {
                    match next.next() {
                        Some(Token::Char(expected, index)) if *expected == c => {
                            first.get_or_insert(*index);
                        }
                        _ => return Ok(None),
                    }
                    // The projection reads `\r\n` as `\n`.
                    let folded = c == '\r' && matches!(next.peek(), Some(Token::Char('\n', _)));
                    at += if folded { 0 } else { c.len_utf16() as u32 };
                }
                if let Some(format) = first {
                    block_open = true;
                    elements.push(BodyElement {
                        id,
                        text: Some(ElementText {
                            text: text.to_string(),
                            format,
                            start,
                        }),
                        block: None,
                        starts: None,
                        end: at,
                    });
                }
            }
        }
    }
    if next.next().is_some() {
        return Ok(None);
    }
    Ok(Some(BodyElements { elements, formats }))
}

/// What happened to a body between two states of it.
#[derive(Debug, Default)]
pub(crate) struct BodyChanges {
    /// True when some character present at both is shown differently: other marks, or
    /// another block type, level or nesting (`FR-036`). Text added or removed alone is not a
    /// formatting change, nor is a block with no characters changing type.
    pub formatting_changed: bool,
    /// Those formatting changes, in the order of the text.
    pub format_changes: Vec<FormatChange>,
    /// Where the later body differs, for showing it in the text.
    pub ranges: Vec<ChangedRange>,
}

/// Compares a body at two heads by the identity of its characters, not by their text:
/// retyping the same word is a change, and moving past a concurrent edit is not. `None` when
/// the elements could not be lined up with the spans.
pub(crate) fn compare_bodies(
    doc: &AutoCommit,
    body_before: (&ObjId, &[ChangeHash]),
    body_after: (&ObjId, &[ChangeHash]),
) -> Result<Option<BodyChanges>, WeftError> {
    let (Some(before), Some(after)) = (
        body_elements(doc, body_before.0, body_before.1)?,
        body_elements(doc, body_after.0, body_after.1)?,
    ) else {
        return Ok(None);
    };
    let before_format: HashMap<&ObjId, &CharFormat> = before
        .elements
        .iter()
        .filter_map(|element| {
            let text = element.text.as_ref()?;
            Some((&element.id, &before.formats[text.format]))
        })
        .collect();

    let mut formatting_changed = false;
    // Kept apart, so a heading with one word made bold as well is two changes, not three.
    let mut block_changes = FormatRuns::default();
    let mut mark_changes = FormatRuns::default();
    let mut ranges = Ranges::default();
    for element in &after.elements {
        let Some(ElementText {
            text,
            format,
            start,
        }) = &element.text
        else {
            ranges.pass("\n");
            block_changes.end_block();
            mark_changes.end_block();
            continue;
        };
        let now = &after.formats[*format];
        let was = before_format.get(&element.id).copied();
        formatting_changed |= was.is_some_and(|was| was != now);
        if element.text.as_ref().is_some_and(ElementText::is_line_end) {
            ranges.pass(text);
            block_changes.end_block();
            mark_changes.end_block();
            continue;
        }
        let Some(was) = was else {
            ranges.push(ChangeKind::Text, *start, element.end);
            block_changes.inserted(text);
            mark_changes.inserted(text);
            continue;
        };
        let block = FormatDelta::of_block(was, now);
        let marks = FormatDelta::of_marks(was, now);
        if block.is_some() || marks.is_some() {
            ranges.push(ChangeKind::Format, *start, element.end);
        } else {
            ranges.pass(text);
        }
        block_changes.kept(block, *start, text);
        mark_changes.kept(marks, *start, text);
    }

    Ok(Some(BodyChanges {
        formatting_changed,
        format_changes: in_text_order(block_changes, mark_changes),
        ranges: ranges.finish(&removals(&before.elements, &after.elements)),
    }))
}

/// Where text was removed, as offsets in the later body: after the last thing before it
/// that is still there.
fn removals(before: &[BodyElement], after: &[BodyElement]) -> Vec<u32> {
    let kept: HashMap<&ObjId, u32> = after.iter().map(|e| (&e.id, e.end)).collect();
    let mut removed = Vec::new();
    let mut at = 0;
    for element in before {
        match (kept.get(&element.id), &element.text) {
            (Some(&end), _) => at = end,
            (None, Some(text)) if !text.is_line_end() && removed.last() != Some(&at) => {
                removed.push(at);
            }
            (None, _) => {}
        }
    }
    removed
}

/// Changed text as ranges, in order.
#[derive(Default)]
struct Ranges {
    ranges: Vec<ChangedRange>,
    /// Unchanged text since the last range ended a word, so the next one stands alone.
    apart: bool,
}

impl Ranges {
    /// A replaced word shares letters with the old one by chance, so changes within one
    /// word are one range.
    fn push(&mut self, kind: ChangeKind, start: u32, end: u32) {
        match self.ranges.last_mut() {
            Some(last) if last.kind == kind && (last.end == start || !self.apart) => {
                last.end = end;
            }
            _ => self.ranges.push(ChangedRange { start, end, kind }),
        }
        self.apart = false;
    }

    fn pass(&mut self, text: &str) {
        self.apart |= text.chars().any(char::is_whitespace);
    }

    /// Adds the places where text was removed. One with new text beside it was replaced,
    /// and the new text says so.
    fn finish(mut self, removals: &[u32]) -> Vec<ChangedRange> {
        for &at in removals {
            let replaced = self
                .ranges
                .iter()
                .any(|r| r.kind == ChangeKind::Text && r.start <= at && at <= r.end);
            if !replaced {
                self.ranges.push(ChangedRange {
                    start: at,
                    end: at,
                    kind: ChangeKind::Removed,
                });
            }
        }
        self.ranges.sort_by_key(|r| (r.start, r.end));
        self.ranges
    }
}

/// How one character's format changed: its block, or its marks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct FormatDelta {
    added: InlineMarks,
    removed: InlineMarks,
    block: Option<BlockFormatChange>,
}

impl FormatDelta {
    fn of_block(was: &CharFormat, now: &CharFormat) -> Option<Self> {
        (was.block != now.block).then(|| Self {
            block: Some(BlockFormatChange {
                from: was.block.clone(),
                to: now.block.clone(),
            }),
            ..Self::default()
        })
    }

    fn of_marks(was: &CharFormat, now: &CharFormat) -> Option<Self> {
        let gained = |a: &InlineMarks, b: &InlineMarks| InlineMarks {
            bold: b.bold && !a.bold,
            italic: b.italic && !a.italic,
            strike: b.strike && !a.strike,
            code: b.code && !a.code,
            link: b.link.clone().filter(|_| a.link != b.link),
        };
        (was.marks != now.marks).then(|| Self {
            added: gained(&was.marks, &now.marks),
            removed: gained(&now.marks, &was.marks),
            block: None,
        })
    }
}

/// Text whose format changed the same way throughout.
struct FormatRun {
    delta: FormatDelta,
    start: u32,
    text: String,
}

/// Runs of text whose format changed, in order.
#[derive(Default)]
struct FormatRuns {
    runs: Vec<FormatRun>,
    /// New text since the last run, which joins it only if the run goes on after.
    inserted: String,
    /// The last run can go on: nothing unchanged came after it.
    open: bool,
}

impl FormatRuns {
    /// Text that was there before, with how its format changed, if it did.
    fn kept(&mut self, delta: Option<FormatDelta>, start: u32, text: &str) {
        let Some(delta) = delta else {
            self.open = false;
            return;
        };
        match self.runs.last_mut() {
            Some(run) if self.open && run.delta == delta => {
                run.text.push_str(&self.inserted);
                run.text.push_str(text);
            }
            _ => self.runs.push(FormatRun {
                delta,
                start,
                text: text.to_string(),
            }),
        }
        self.inserted.clear();
        self.open = true;
    }

    fn inserted(&mut self, text: &str) {
        self.inserted.push_str(text);
    }

    /// Blocks changed alike one after another are one change.
    fn end_block(&mut self) {
        self.inserted.push('\n');
    }
}

/// Every formatting change by where it starts, a block before what is in it.
fn in_text_order(blocks: FormatRuns, marks: FormatRuns) -> Vec<FormatChange> {
    let mut runs = blocks.runs;
    runs.extend(marks.runs);
    runs.sort_by_key(|run| run.start);
    runs.into_iter()
        .filter(|run| !run.text.trim().is_empty())
        .map(|FormatRun { delta, text, .. }| {
            let (text, cut) = first_chars(text.trim(), MAX_FORMAT_EXCERPT_CHARS);
            FormatChange {
                text: text.to_string(),
                cut,
                added: delta.added,
                removed: delta.removed,
                block: delta.block,
            }
        })
        .collect()
}

/// The first `max_chars` characters, and whether there were more.
pub(crate) fn first_chars(text: &str, max_chars: usize) -> (&str, bool) {
    match text.char_indices().nth(max_chars) {
        Some((end, _)) => (&text[..end], true),
        None => (text, false),
    }
}

fn update_config() -> UpdateSpansConfig {
    UpdateSpansConfig::default()
        .with_default_expand(ExpandMark::After)
        .with_mark_expand(MARK_LINK, ExpandMark::None)
}

fn block_type_name(block_type: BlockType) -> &'static str {
    match block_type {
        BlockType::Paragraph => "paragraph",
        BlockType::Heading => "heading",
        BlockType::UnorderedListItem => "unordered-list-item",
        BlockType::OrderedListItem => "ordered-list-item",
    }
}

fn parent_name(parent: ParentKind) -> &'static str {
    match parent {
        ParentKind::UnorderedListItem => "unordered-list-item",
        ParentKind::OrderedListItem => "ordered-list-item",
        ParentKind::Blockquote => "blockquote",
        ParentKind::TableCell => "table-cell",
        ParentKind::TableHeader => "table-header",
    }
}

fn cell_start_name(starts: CellStart) -> &'static str {
    match starts {
        CellStart::Table => "table",
        CellStart::Row => "row",
        CellStart::Cell => "cell",
    }
}

fn block_map(block: &BodyBlock) -> hydrate::Map {
    let mut attrs: HashMap<&str, hydrate::Value> = HashMap::new();
    if let Some(level) = block.level {
        attrs.insert(
            "level",
            hydrate::Value::Scalar(ScalarValue::Int(i64::from(level))),
        );
    }
    if let Some(starts) = block.starts {
        attrs.insert("starts", hydrate::Value::from(cell_start_name(starts)));
    }
    let parents: Vec<hydrate::Value> = block
        .parents
        .iter()
        .map(|&parent| hydrate::Value::from(parent_name(parent)))
        .collect();
    let mut map: HashMap<&str, hydrate::Value> = HashMap::new();
    map.insert(
        "type",
        hydrate::Value::from(block_type_name(block.block_type)),
    );
    map.insert("parents", hydrate::Value::from(parents));
    map.insert("attrs", hydrate::Value::from(attrs));
    hydrate::Map::from(map)
}

fn mark_set(marks: &InlineMarks) -> Option<Arc<MarkSet>> {
    let mut entries: Vec<(String, ScalarValue)> = Vec::new();
    for (name, on) in [
        (MARK_BOLD, marks.bold),
        (MARK_ITALIC, marks.italic),
        (MARK_STRIKE, marks.strike),
        (MARK_CODE, marks.code),
    ] {
        if on {
            entries.push((name.to_string(), ScalarValue::Boolean(true)));
        }
    }
    if let Some(target) = &marks.link {
        entries.push((
            MARK_LINK.to_string(),
            ScalarValue::Str(target.as_str().into()),
        ));
    }
    if entries.is_empty() {
        None
    } else {
        Some(Arc::new(entries.into_iter().collect()))
    }
}

fn to_spans(blocks: &[BodyBlock]) -> Vec<Span> {
    let mut spans = Vec::new();
    for block in blocks {
        spans.push(Span::Block(block_map(block)));
        for span in &block.spans {
            spans.push(Span::Text {
                text: span.text.clone(),
                marks: mark_set(&span.marks),
            });
        }
    }
    spans
}

fn push_span(spans: &mut Vec<InlineSpan>, text: String, marks: InlineMarks) {
    if text.is_empty() {
        return;
    }
    match spans.last_mut() {
        Some(last) if last.marks == marks => last.text.push_str(&text),
        _ => spans.push(InlineSpan { text, marks }),
    }
}

fn block_format(block: &BodyBlock) -> BlockFormat {
    BlockFormat {
        block_type: block.block_type,
        level: block.level,
        parents: block.parents.clone(),
    }
}

fn empty_paragraph() -> BodyBlock {
    BodyBlock {
        block_type: BlockType::Paragraph,
        level: None,
        parents: Vec::new(),
        starts: None,
        spans: Vec::new(),
    }
}

fn blocks_from_spans(spans: impl IntoIterator<Item = Span>) -> Vec<BodyBlock> {
    let mut blocks: Vec<BodyBlock> = Vec::new();
    for span in spans {
        match span {
            Span::Block(map) => blocks.push(block_from_map(&map)),
            Span::Text { text, marks } => {
                if blocks.is_empty() {
                    // Text before the first marker reads as a paragraph of its own.
                    blocks.push(empty_paragraph());
                }
                if let Some(block) = blocks.last_mut() {
                    push_span(&mut block.spans, text, marks_from_set(marks.as_deref()));
                }
            }
        }
    }
    settle_cells(&mut blocks);
    blocks
}

fn scalar_str(value: Option<&hydrate::Value>) -> Option<&str> {
    match value {
        Some(hydrate::Value::Scalar(ScalarValue::Str(s))) => Some(s.as_str()),
        _ => None,
    }
}

fn scalar_level(value: Option<&hydrate::Value>) -> Option<i64> {
    match value {
        Some(hydrate::Value::Scalar(ScalarValue::Int(n))) => Some(*n),
        Some(hydrate::Value::Scalar(ScalarValue::Uint(n))) => i64::try_from(*n).ok(),
        Some(hydrate::Value::Scalar(ScalarValue::F64(n))) if n.fract() == 0.0 => Some(*n as i64),
        _ => None,
    }
}

/// A block marker as a block: an unknown type reads as a paragraph, unknown parents are
/// dropped, a table cell is outermost and there is one, and a heading's level is kept within
/// `1..=3`.
fn block_from_map(map: &hydrate::Map) -> BodyBlock {
    let block_type = match scalar_str(map.get("type")) {
        Some("heading") => BlockType::Heading,
        Some("unordered-list-item") => BlockType::UnorderedListItem,
        Some("ordered-list-item") => BlockType::OrderedListItem,
        _ => BlockType::Paragraph,
    };
    let level = (block_type == BlockType::Heading).then(|| {
        let raw = match map.get("attrs") {
            Some(hydrate::Value::Map(attrs)) => scalar_level(attrs.get("level")),
            _ => None,
        };
        u8::try_from(raw.unwrap_or(1).clamp(1, 3)).unwrap_or(1)
    });
    let mut parents: Vec<ParentKind> = match map.get("parents") {
        Some(hydrate::Value::List(list)) => list
            .iter()
            .filter_map(|item| match scalar_str(Some(&item.value)) {
                Some("unordered-list-item") => Some(ParentKind::UnorderedListItem),
                Some("ordered-list-item") => Some(ParentKind::OrderedListItem),
                Some("blockquote") => Some(ParentKind::Blockquote),
                Some("table-cell") => Some(ParentKind::TableCell),
                Some("table-header") => Some(ParentKind::TableHeader),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    if let Some(cell) = parents.iter().copied().find(|parent| parent.is_cell()) {
        parents.retain(|parent| !parent.is_cell());
        parents.insert(0, cell);
    }
    parents.truncate(MAX_PARENTS);
    let starts = match map.get("attrs") {
        Some(hydrate::Value::Map(attrs)) => match scalar_str(attrs.get("starts")) {
            Some("table") => Some(CellStart::Table),
            Some("row") => Some(CellStart::Row),
            Some("cell") => Some(CellStart::Cell),
            _ => None,
        },
        _ => None,
    };
    BodyBlock {
        block_type,
        level,
        parents,
        starts,
        spans: Vec::new(),
    }
}

fn marks_from_set(set: Option<&MarkSet>) -> InlineMarks {
    let mut marks = InlineMarks::default();
    let Some(set) = set else {
        return marks;
    };
    for (name, value) in set.iter() {
        let on = !matches!(value, ScalarValue::Null | ScalarValue::Boolean(false));
        match name {
            MARK_BOLD => marks.bold = on,
            MARK_ITALIC => marks.italic = on,
            MARK_STRIKE => marks.strike = on,
            MARK_CODE => marks.code = on,
            MARK_LINK => {
                if let ScalarValue::Str(target) = value {
                    marks.link = Some(target.to_string());
                }
            }
            _ => {}
        }
    }
    marks
}

#[cfg(test)]
mod tests {
    use automerge::{ObjType, ROOT};

    use super::*;

    /// Reads a body whose blocks have these parents and `starts`, as another build may store them.
    fn read(stored: &[(&[&str], &str)]) -> Vec<BodyBlock> {
        let mut doc = AutoCommit::new();
        let body = doc.put_object(ROOT, "body", ObjType::Text).unwrap();
        let spans = stored
            .iter()
            .enumerate()
            .flat_map(|(index, (parents, starts))| {
                let parents: Vec<_> = parents.iter().map(|&p| hydrate::Value::from(p)).collect();
                let attrs = HashMap::from([("starts", hydrate::Value::from(*starts))]);
                let map = HashMap::from([
                    ("type", hydrate::Value::from("paragraph")),
                    ("parents", hydrate::Value::from(parents)),
                    ("attrs", hydrate::Value::from(attrs)),
                ]);
                [
                    Span::Block(hydrate::Map::from(map)),
                    Span::Text {
                        text: index.to_string(),
                        marks: None,
                    },
                ]
            });
        let spans: Vec<Span> = spans.collect();
        doc.update_spans(&body, update_config(), spans).unwrap();
        let content = read_body(&doc, &body, None).unwrap();
        let heads = doc.get_heads();
        let elements = body_elements(&doc, &body, &heads).unwrap().unwrap();
        let blocks = content.blocks.unwrap();
        let formats: Vec<_> = blocks.iter().map(|b| (block_format(b), b.starts)).collect();
        let compared: Vec<_> = elements
            .elements
            .iter()
            .filter_map(|element| Some((element.block.clone()?, element.starts)))
            .collect();
        assert_eq!(formats, compared, "the digest reads the same blocks");
        assert_eq!(
            normalize_blocks(&blocks).unwrap(),
            blocks,
            "it can be written back"
        );
        blocks
    }

    #[test]
    fn a_damaged_table_still_reads_as_one() {
        use CellStart::{Cell, Row, Table};
        use ParentKind::{Blockquote, TableCell, TableHeader};

        let blocks = read(&[
            (&["table-cell"], "row"),
            (&["blockquote", "table-header", "table-cell"], "cell"),
            (&["table-cell"], ""),
            (&["table-cell", "from-a-newer-build"], "row"),
            (&["blockquote"], "table"),
            (&["table-cell"], "something else"),
        ]);
        let read: Vec<_> = blocks
            .iter()
            .map(|b| (b.parents.clone(), b.starts))
            .collect();
        assert_eq!(
            read,
            [
                (vec![TableCell], Some(Table)),
                (vec![TableHeader, Blockquote], Some(Cell)),
                (vec![TableHeader], None),
                (vec![TableCell], Some(Row)),
                (vec![Blockquote], None),
                (vec![TableCell], Some(Table)),
            ]
        );
        assert_eq!(plain_text(&blocks), "0\n1\n2\n3\n4\n5");
    }
}
