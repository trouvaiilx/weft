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
//!
//! One word is not taken apart when that would make something nobody typed (`ADR-0013` §6): when
//! both sides replaced the same letters of it, or it is a number, both words are kept side by
//! side for the two people to see.

use std::ops::Range;

use crate::types::{BlockType, BodyBlock, InlineMarks, InlineSpan, ParentKind};
use crate::words::{numbers, word_ranges};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unit {
    Header {
        block_type: BlockType,
        level: Option<u8>,
        parents: Vec<ParentKind>,
        row_start: bool,
        cell_start: bool,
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
            row_start: block.row_start,
            cell_start: block.cell_start,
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
                row_start,
                cell_start,
            } => blocks.push(BodyBlock {
                block_type,
                level,
                parents,
                row_start,
                cell_start,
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
        row_start: false,
        cell_start: false,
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

/// The word an edit is inside of, as a range of `base`, with the word it became. `None` when the
/// edit is not to exactly one word.
fn changed_word(base: &[Unit], edit: &Edit) -> Option<(Range<usize>, Vec<Unit>)> {
    let edited: Vec<Unit> = [&base[..edit.lo], &edit.ins, &base[edit.hi..]].concat();
    let end = edit.lo + edit.ins.len();
    let (words, now) = (words_of(base), words_of(&edited));
    let word = words.into_iter().find(|word| {
        word.start <= edit.lo && edit.hi <= word.end && !is_blank(&base[word.clone()])
    })?;
    let became = now
        .into_iter()
        .find(|word| word.start <= edit.lo && end <= word.end)?;
    let same_place =
        became.start == word.start && edited.len() - became.end == base.len() - word.end;
    let became = &edited[became];
    (same_place && !is_blank(became)).then(|| (word, became.to_vec()))
}

fn words_of(units: &[Unit]) -> Vec<Range<usize>> {
    let text = text_of(units);
    let mut at = 0;
    word_ranges(&text)
        .into_iter()
        .map(|word| {
            let start = at;
            at += text[word].chars().count();
            start..at
        })
        .collect()
}

fn text_of(units: &[Unit]) -> String {
    units
        .iter()
        .map(|unit| match unit {
            Unit::Header { .. } => '\n',
            Unit::Char(c, _) => *c,
        })
        .collect()
}

fn is_blank(units: &[Unit]) -> bool {
    text_of(units).trim().is_empty()
}

/// The body with both sides' words side by side, when putting the letters of both into one word
/// would make a third word or number.
fn keep_both_words(base: &[Unit], remote: &Edit, local: &Edit) -> Option<Vec<Unit>> {
    let (word, theirs) = changed_word(base, remote)?;
    let (own_word, ours) = changed_word(base, local)?;
    if word != own_word {
        return None;
    }
    let same_letters = remote.lo < local.hi && local.lo < remote.hi;
    let both_new = !remote.ins.is_empty() && !local.ins.is_empty();
    let is_number = |units: &[Unit]| !numbers(&text_of(units)).is_empty();
    let number = is_number(&theirs) && is_number(&ours);
    (number || (same_letters && both_new)).then(|| {
        let space = Unit::Char(' ', InlineMarks::default());
        [
            &base[..word.start],
            &theirs,
            &[space],
            &ours,
            &base[word.end..],
        ]
        .concat()
    })
}

/// An edit to a word as an edit of the whole word, when the other side's edit reaches into that
/// word from outside. Someone who changed `10` to `15` in a sentence another person removed
/// leaves `15` behind, not a stray `5`.
fn whole_word(base: &[Unit], edit: &Edit, other: &Edit) -> Option<Edit> {
    let (word, ins) = changed_word(base, edit)?;
    let reaches_in = other.lo < word.end && word.start < other.hi;
    let inside = word.start <= other.lo && other.hi <= word.end;
    (reaches_in && !inside).then_some(Edit {
        lo: word.start,
        hi: word.end,
        ins,
    })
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

    if let Some(units) = keep_both_words(&base_units, &remote, &local) {
        return from_units(units);
    }
    let whole_local = whole_word(&base_units, &local, &remote);
    let remote = whole_word(&base_units, &remote, &local).unwrap_or(remote);
    let local = whole_local.unwrap_or(local);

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
                row_start: false,
                cell_start: false,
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
            row_start: false,
            cell_start: false,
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
    fn a_word_both_replaced_is_kept_twice() {
        for (base, theirs, ours, merged) in [
            // Numbers: any two changes to one would make a third.
            (
                "Order 10 chairs",
                "Order 15 chairs",
                "Order 20 chairs",
                "Order 15 20 chairs",
            ),
            ("Order 10", "Order 100", "Order 15", "Order 100 15"),
            ("At 9:00.", "At 9:30.", "At 8:00.", "At 9:30 8:00."),
            // Words where both replaced the same letters.
            ("On Friday", "On Monday", "On Tuesday", "On Monday Tuesday"),
        ] {
            let merge = merge_body_blocks(&[para(base)], &[para(theirs)], &[para(ours)]);
            assert_eq!(plain(&merge), merged);
        }
    }

    #[test]
    fn changes_that_fit_into_one_word_are_joined() {
        for (base, theirs, ours, merged) in [
            // Two corrections in one word.
            ("adress lsit", "address lsit", "adress list", "address list"),
            ("recieveed", "receiveed", "recieved", "received"),
            // Something else beside a number.
            ("Order 10", "Order 10 chairs", "Order 15", "Order 15 chairs"),
            ("Order 10", "Order 15", "Order 10.", "Order 15."),
        ] {
            let merge = merge_body_blocks(&[para(base)], &[para(theirs)], &[para(ours)]);
            assert_eq!(plain(&merge), merged);
        }
    }

    #[test]
    fn a_word_changed_in_removed_text_is_left_whole() {
        let base = [para("Keep. Order 10 chairs. End.")];
        let changed = [para("Keep. Order 15 chairs. End.")];
        let removed = [para("Keep. End.")];
        for (theirs, ours) in [(&changed, &removed), (&removed, &changed)] {
            let merge = merge_body_blocks(&base, theirs, ours);
            assert_eq!(plain(&merge), "Keep. 15End.");
        }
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
