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
use crate::types::{BlockType, BodyBlock, InlineMarks, InlineSpan, ParentKind};

/// The character Automerge stores in a `Text` where a block marker sits.
pub const BLOCK_PLACEHOLDER: char = '\u{fffc}';
/// Deepest nesting a block may have.
pub const MAX_PARENTS: usize = 6;
/// Longest link target accepted, in characters.
pub const MAX_LINK_CHARS: usize = 2048;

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
            spans,
        });
    }
    if normalized.is_empty() {
        normalized.push(BodyBlock {
            block_type: BlockType::Paragraph,
            level: None,
            parents: Vec::new(),
            spans: Vec::new(),
        });
    }
    Ok(normalized)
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
    block_type: BlockType,
    level: Option<u8>,
    parents: Vec<ParentKind>,
    marks: InlineMarks,
    paragraph_break: bool,
}

/// The format of every character of a body at `heads`, keyed by the character's Automerge
/// element id, so the same character can be found at other heads (`ADR-0010` §5).
///
/// Formats are interned: the map points into the returned list. `None` when the elements
/// could not be lined up with the spans, which a well-formed body never causes.
#[allow(clippy::type_complexity)]
pub(crate) fn char_formats(
    doc: &AutoCommit,
    body_obj: &ObjId,
    heads: &[ChangeHash],
) -> Result<Option<(HashMap<ObjId, usize>, Vec<CharFormat>)>, WeftError> {
    enum Token {
        Block,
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
                block = block_from_map(&map);
                tokens.push(Token::Block);
            }
            Span::Text { text, marks } => {
                let format = CharFormat {
                    block_type: block.block_type,
                    level: block.level,
                    parents: block.parents.clone(),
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
    let mut by_id = HashMap::new();
    let mut next = tokens.iter();
    for (value, id) in doc.values_at(body_obj, heads) {
        match value {
            Value::Object(_) => {
                if !matches!(next.next(), Some(Token::Block)) {
                    return Ok(None);
                }
            }
            Value::Scalar(scalar) => {
                let ScalarValue::Str(text) = scalar.as_ref() else {
                    continue;
                };
                if text.as_str() == "markBegin" || text.as_str() == "markEnd" {
                    continue;
                }
                let mut first = None;
                for c in text.chars() {
                    match next.next() {
                        Some(Token::Char(expected, index)) if *expected == c => {
                            first.get_or_insert(*index);
                        }
                        _ => return Ok(None),
                    }
                }
                if let Some(index) = first {
                    by_id.insert(id, index);
                }
            }
        }
    }
    if next.next().is_some() {
        return Ok(None);
    }
    Ok(Some((by_id, formats)))
}

/// True when some character present at both `before` and `after` is shown differently: other
/// marks, or another block type, level or nesting (`FR-036`). Text added or removed alone is
/// not a formatting change, nor is a block with no characters changing type.
pub(crate) fn formatting_changed(
    doc: &AutoCommit,
    body_before: (&ObjId, &[ChangeHash]),
    body_after: (&ObjId, &[ChangeHash]),
) -> Result<Option<bool>, WeftError> {
    let (Some((before_ids, before_formats)), Some((after_ids, after_formats))) = (
        char_formats(doc, body_before.0, body_before.1)?,
        char_formats(doc, body_after.0, body_after.1)?,
    ) else {
        return Ok(None);
    };
    Ok(Some(after_ids.iter().any(|(id, &after)| {
        before_ids
            .get(id)
            .is_some_and(|&before| before_formats[before] != after_formats[after])
    })))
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

fn empty_paragraph() -> BodyBlock {
    BodyBlock {
        block_type: BlockType::Paragraph,
        level: None,
        parents: Vec::new(),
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
/// dropped, and a heading's level is kept within `1..=3`.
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
    let parents = match map.get("parents") {
        Some(hydrate::Value::List(list)) => list
            .iter()
            .filter_map(|item| match scalar_str(Some(&item.value)) {
                Some("unordered-list-item") => Some(ParentKind::UnorderedListItem),
                Some("ordered-list-item") => Some(ParentKind::OrderedListItem),
                Some("blockquote") => Some(ParentKind::Blockquote),
                _ => None,
            })
            .take(MAX_PARENTS)
            .collect(),
        _ => Vec::new(),
    };
    BodyBlock {
        block_type,
        level,
        parents,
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
