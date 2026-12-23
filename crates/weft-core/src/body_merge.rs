//! Three-way merge of a section body (Stage 6f, `ADR-0011` §4).
//!
//! The editor writes a whole body at a time. When a peer's change to the same body has been
//! merged into the document since the editor last read it, writing the editor's body as is
//! would quietly undo that change: Automerge's `update_text` and `update_spans` make the stored
//! text equal to what they are given. A write therefore carries the body the editor started
//! from (`base`), and this module combines the editor's edit (`base` → `new`) with whatever
//! reached the document meanwhile (`base` → `current`).
//!
//! A body is compared as a sequence of units: one block-header unit (type, level, parents) at
//! the start of every block, then one unit per character with its inline marks. Each side's
//! edit is the single range left after trimming the common prefix and suffix, which is what one
//! keystroke, paste or format command produces. The merge keeps everything the peer added,
//! applies the editor's deletions only to units that are still there, and places the editor's
//! insertion where it was made (after the peer's insertion when both landed on one spot). It is
//! deterministic, so the result never depends on timing.

use crate::types::{BlockType, BodyBlock, InlineMarks, InlineSpan, ParentKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unit {
    Header {
        block_type: BlockType,
        level: Option<u8>,
        parents: Vec<ParentKind>,
    },
    Char(char, InlineMarks),
}

/// One side's edit of `base`: `base[lo..hi]` was replaced by `ins`.
struct Edit {
    lo: usize,
    hi: usize,
    ins: Vec<Unit>,
}

fn to_units(blocks: &[BodyBlock]) -> Vec<Unit> {
    let mut units = Vec::new();
    for block in blocks {
        units.push(Unit::Header {
            block_type: block.block_type,
            level: block.level,
            parents: block.parents.clone(),
        });
        for span in &block.spans {
            units.extend(span.text.chars().map(|c| Unit::Char(c, span.marks.clone())));
        }
    }
    units
}

pub(crate) fn from_units(units: Vec<Unit>) -> Vec<BodyBlock> {
    let mut blocks: Vec<BodyBlock> = Vec::new();
    for unit in units {
        match unit {
            Unit::Header {
                block_type,
                level,
                parents,
            } => blocks.push(BodyBlock {
                block_type,
                level,
                parents,
                spans: Vec::new(),
            }),
            Unit::Char(c, marks) => {
                if blocks.is_empty() {
                    blocks.push(empty_paragraph());
                }
                let block = blocks.last_mut().expect("a block exists");
                match block.spans.last_mut() {
                    Some(span) if span.marks == marks => span.text.push(c),
                    _ => block.spans.push(InlineSpan {
                        text: c.to_string(),
                        marks,
                    }),
                }
            }
        }
    }
    if blocks.is_empty() {
        blocks.push(empty_paragraph());
    }
    blocks
}

fn empty_paragraph() -> BodyBlock {
    BodyBlock {
        block_type: BlockType::Paragraph,
        level: None,
        parents: Vec::new(),
        spans: Vec::new(),
    }
}

fn edit_between(base: &[Unit], other: &[Unit]) -> Edit {
    let max_prefix = base.len().min(other.len());
    let prefix = base
        .iter()
        .zip(other)
        .take_while(|(a, b)| a == b)
        .count()
        .min(max_prefix);
    let max_suffix = max_prefix - prefix;
    let suffix = base
        .iter()
        .rev()
        .zip(other.iter().rev())
        .take(max_suffix)
        .take_while(|(a, b)| a == b)
        .count();
    Edit {
        lo: prefix,
        hi: base.len() - suffix,
        ins: other[prefix..other.len() - suffix].to_vec(),
    }
}

/// Merges the editor's edit (`base` → `new`) into the document's body (`current`).
///
/// All three are expected in the normalized form `rich_text::normalize_blocks` returns.
/// `current == base` gives `new`; `new == base` gives `current`.
pub fn merge_body_blocks(
    base: &[BodyBlock],
    current: &[BodyBlock],
    new: &[BodyBlock],
) -> Vec<BodyBlock> {
    if current == base {
        return new.to_vec();
    }
    if new == base || new == current {
        return current.to_vec();
    }

    let base_units = to_units(base);
    let local = edit_between(&base_units, &to_units(new));
    let remote = edit_between(&base_units, &to_units(current));

    let m_lo = local.lo.min(remote.lo);
    let m_hi = local.hi.max(remote.hi);
    let deleted_locally = |i: usize| i >= local.lo && i < local.hi;

    let mut out: Vec<Unit> =
        Vec::with_capacity(base_units.len() + local.ins.len() + remote.ins.len());
    out.extend_from_slice(&base_units[..m_lo]);

    let mut inserted = false;
    // Before the peer's range: base content, minus the editor's deletions.
    for (i, unit) in base_units.iter().enumerate().take(remote.lo).skip(m_lo) {
        if !inserted && i == local.lo {
            out.extend(local.ins.iter().cloned());
            inserted = true;
        }
        if !deleted_locally(i) {
            out.push(unit.clone());
        }
    }
    // The peer's new content is kept whole: the editor never saw it, so cannot have removed it.
    out.extend(remote.ins.iter().cloned());
    if !inserted && local.lo >= remote.lo && local.lo < remote.hi {
        out.extend(local.ins.iter().cloned());
        inserted = true;
    }
    // After the peer's range: base content, minus the editor's deletions.
    for (i, unit) in base_units.iter().enumerate().take(m_hi).skip(remote.hi) {
        if !inserted && i == local.lo {
            out.extend(local.ins.iter().cloned());
            inserted = true;
        }
        if !deleted_locally(i) {
            out.push(unit.clone());
        }
    }
    if !inserted {
        out.extend(local.ins.iter().cloned());
    }
    out.extend_from_slice(&base_units[m_hi..]);

    if !matches!(out.first(), Some(Unit::Header { .. })) {
        out.insert(
            0,
            Unit::Header {
                block_type: BlockType::Paragraph,
                level: None,
                parents: Vec::new(),
            },
        );
    }
    from_units(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn para(text: &str) -> BodyBlock {
        BodyBlock {
            block_type: BlockType::Paragraph,
            level: None,
            parents: Vec::new(),
            spans: if text.is_empty() {
                Vec::new()
            } else {
                vec![InlineSpan {
                    text: text.to_string(),
                    marks: InlineMarks::default(),
                }]
            },
        }
    }

    fn plain(blocks: &[BodyBlock]) -> String {
        blocks
            .iter()
            .map(BodyBlock::text)
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn unchanged_document_takes_the_editor_body() {
        let base = vec![para("hello")];
        let new = vec![para("hello!")];
        assert_eq!(merge_body_blocks(&base, &base, &new), new);
    }

    #[test]
    fn unchanged_editor_takes_the_document_body() {
        let base = vec![para("hello")];
        let current = vec![para("hello there")];
        assert_eq!(merge_body_blocks(&base, &current, &base), current);
    }

    #[test]
    fn edits_at_both_ends_are_both_kept() {
        let base = vec![para("middle")];
        let current = vec![para("[peer] middle")];
        let new = vec![para("middle [me]")];
        assert_eq!(
            plain(&merge_body_blocks(&base, &current, &new)),
            "[peer] middle [me]"
        );
    }

    #[test]
    fn insertions_at_one_spot_put_the_peer_first() {
        let base = vec![para("ab")];
        let current = vec![para("aPb")];
        let new = vec![para("aMb")];
        assert_eq!(plain(&merge_body_blocks(&base, &current, &new)), "aPMb");
    }

    #[test]
    fn a_local_delete_never_removes_peer_text() {
        let base = vec![para("one two three")];
        // The peer rewrites "two"; the editor deletes "two three".
        let current = vec![para("one 2 three")];
        let new = vec![para("one ")];
        assert_eq!(plain(&merge_body_blocks(&base, &current, &new)), "one 2");
    }

    #[test]
    fn edits_in_different_blocks_are_both_kept() {
        let base = vec![para("first"), para("second")];
        let current = vec![para("first"), para("second, edited by peer")];
        let new = vec![para("first, edited by me"), para("second")];
        assert_eq!(
            plain(&merge_body_blocks(&base, &current, &new)),
            "first, edited by me\nsecond, edited by peer"
        );
    }

    #[test]
    fn a_peer_format_survives_local_typing_elsewhere() {
        let bold = InlineMarks {
            bold: true,
            ..InlineMarks::default()
        };
        let base = vec![para("alpha beta")];
        let current = vec![BodyBlock {
            spans: vec![
                InlineSpan {
                    text: "alpha".into(),
                    marks: bold.clone(),
                },
                InlineSpan {
                    text: " beta".into(),
                    marks: InlineMarks::default(),
                },
            ],
            ..para("")
        }];
        let new = vec![para("alpha beta gamma")];
        let merged = merge_body_blocks(&base, &current, &new);
        assert_eq!(plain(&merged), "alpha beta gamma");
        assert_eq!(merged[0].spans[0].marks, bold);
    }

    #[test]
    fn a_split_block_keeps_a_leading_header() {
        let base = vec![para("ab")];
        let current = vec![para("abc")];
        let new = vec![para("a"), para("b")];
        let merged = merge_body_blocks(&base, &current, &new);
        assert_eq!(plain(&merged), "a\nbc");
    }
}
