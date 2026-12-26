//! Words that several people changed at once (`FR-053`, `FR-054`, `ADR-0013`).
//!
//! Automerge keeps every character everyone typed, which is right for changes in different
//! places and can be wrong for the same word: `10` made `15` here and `20` there merges to
//! `25`. This module finds those places after the merge, from the history alone, so every
//! computer with the same document sees the same ones. A clash is over once someone who had
//! every version changes the words again, or settles it.
//!
//! It never decides which version is right. Only a person's choice writes to the document: if
//! computers settled clashes by themselves, two of them would write the same words twice.

mod compare;
mod history;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;

use automerge::transaction::Transactable;
use automerge::{AutoCommit, Change, ChangeHash, ObjId};

use crate::attribution::ActorDirectory;
use crate::body_merge::{from_units, Unit};
use crate::diff::{body_obj_at, node_obj_at, ObjIndex, TextOps};
use crate::error::WeftError;
use crate::projection::{crdt_err, get_field};
use crate::rich_text::{normalize_blocks, read_body, write_blocks, BodyElements};
use crate::types::{
    BlockType, ClashChoice, ClashKind, ClashVersion, InlineMarks, NodeId, TextClash,
};

use compare::{compare, Found, Text};
use history::{meetings, Meeting};

/// Starts the name of a section's field that says someone settled a clash.
pub(crate) const SETTLED_PREFIX: &str = "settled:";

/// A clash that nobody has settled yet.
pub(crate) struct Clash {
    id: String,
    kind: ClashKind,
    before: String,
    now: String,
    versions: Vec<Version>,
    /// Where its words are in the body, by element.
    pub range: Range<usize>,
}

#[derive(Clone)]
struct Version {
    text: String,
    units: Vec<Unit>,
    actors: BTreeSet<String>,
}

impl Clash {
    fn settled_key(&self) -> String {
        format!("{SETTLED_PREFIX}{}", self.id)
    }

    /// The clash as the review shows it.
    pub(crate) fn describe(&self, actors: &ActorDirectory, own: &HashSet<String>) -> TextClash {
        TextClash {
            id: self.id.clone(),
            kind: self.kind,
            before: self.before.clone(),
            now: self.now.clone(),
            versions: self
                .versions
                .iter()
                .map(|version| ClashVersion {
                    text: version.text.clone(),
                    contributors: version
                        .actors
                        .iter()
                        .map(|actor| actors.resolve_one(actor, None))
                        .collect(),
                    is_own: version.actors.iter().any(|actor| own.contains(actor)),
                })
                .collect(),
            both: match self.kind {
                ClashKind::Meaning => Some(self.now.clone()),
                ClashKind::Wording => Some(self.joined().iter().map(unit_char).collect()),
                _ => None,
            },
        }
    }

    /// Every version, one after the other, with a space between where there is none.
    fn joined(&self) -> Vec<Unit> {
        let is_space =
            |unit: Option<&Unit>| unit.is_none_or(|unit| unit_char(unit).is_whitespace());
        let mut joined: Vec<Unit> = Vec::new();
        for version in &self.versions {
            if !is_space(joined.last()) && !is_space(version.units.first()) {
                joined.push(Unit::Char(' ', InlineMarks::default()));
            }
            joined.extend(version.units.iter().cloned());
        }
        joined
    }
}

fn unit_char(unit: &Unit) -> char {
    match unit {
        Unit::Header { .. } => '\n',
        Unit::Char(c, _) => *c,
    }
}

/// False when the changes since the last review follow one another, so none can have missed
/// another. Saves reading the whole history.
pub(crate) fn can_exist(new_changes: &[Change], target_heads: &[ChangeHash]) -> bool {
    target_heads.len() > 1 || new_changes.iter().any(|change| change.deps().len() > 1)
}

/// The unsettled clashes at `target` that a change since `from` had part in, by section, in the
/// order of the text; those of one section when `only` is given.
pub(crate) fn find(
    doc: &mut AutoCommit,
    from: &[ChangeHash],
    target: &[ChangeHash],
    index: &ObjIndex,
    only: Option<NodeId>,
) -> Result<BTreeMap<NodeId, Vec<Clash>>, WeftError> {
    let met = meetings(doc, from, target, |change| {
        let mut ops = index.text_changed_by(change);
        if let Some(only) = only {
            ops.retain(|&node_id, _| node_id == only);
        }
        ops
    });

    let mut found = BTreeMap::new();
    for (node_id, section) in met {
        let Some(body_obj) = body_obj_at(doc, node_id, target)? else {
            continue;
        };
        let Some(now) = Text::read(doc, &body_obj, target)? else {
            continue;
        };
        let reviewed = match body_obj_at(doc, node_id, from)? {
            Some(body_obj) => Text::read(doc, &body_obj, from)?,
            None => None,
        };
        let mut places = Places::new(&now);
        if let Some(reviewed) = &reviewed {
            places.learn(&now, reviewed);
        }
        let node_obj = node_obj_at(doc, node_id, target)?;
        let mut clashes: Vec<Clash> = Vec::new();
        for meeting in &section.meetings {
            let Some(base) = places.base_if_close(doc, &body_obj, meeting, &section.ops, &now)?
            else {
                continue;
            };
            let known = (&now, reviewed.as_ref());
            clashes.extend(unsettled(doc, &body_obj, meeting, &base, known)?);
        }
        clashes.sort_by(|a, b| {
            (a.range.start, a.range.end, &a.id).cmp(&(b.range.start, b.range.end, &b.id))
        });
        // One place is asked about once, however many times its changes met.
        clashes.dedup_by(|b, a| b.range.start < a.range.end || b.range == a.range);
        if let Some(node_obj) = node_obj {
            let mut open = Vec::with_capacity(clashes.len());
            for clash in clashes {
                if get_field(doc, &node_obj, &clash.settled_key(), Some(target))?.is_none() {
                    open.push(clash);
                }
            }
            clashes = open;
        }
        if !clashes.is_empty() {
            found.insert(node_id, clashes);
        }
    }
    Ok(found)
}

/// Makes the words of a clash what the user chose (`FR-054`).
///
/// A note on the section says that this clash is over. The words alone cannot always say so: the
/// choice may be to leave them as they are, and writing them again would double them if two
/// people did it at once.
pub(crate) fn settle(
    doc: &mut AutoCommit,
    from: &[ChangeHash],
    target: &[ChangeHash],
    node_id: NodeId,
    id: &str,
    choice: ClashChoice,
) -> Result<(), WeftError> {
    let index = ObjIndex::from_snapshots(doc, from, target)?;
    let clash = find(doc, from, target, &index, Some(node_id))?
        .remove(&node_id)
        .and_then(|clashes| clashes.into_iter().find(|clash| clash.id == id))
        .ok_or_else(|| {
            WeftError::InvalidOperation("these words have changed since the review opened".into())
        })?;
    let chosen = match (choice, clash.kind) {
        (ClashChoice::Version(index), _) => clash.versions.get(index).map(|v| v.units.clone()),
        (ClashChoice::Both, ClashKind::Wording) => Some(clash.joined()),
        (ClashChoice::Both, ClashKind::Meaning) => None,
        (ClashChoice::Both, _) => {
            return Err(WeftError::InvalidOperation(
                "these versions cannot both be kept".into(),
            ))
        }
    };
    let missing = || WeftError::NodeNotFound(node_id);
    let body_obj = body_obj_at(doc, node_id, target)?.ok_or_else(missing)?;
    let text = Text::read(doc, &body_obj, target)?.ok_or_else(missing)?;

    let keep = matches!(
        (choice, clash.kind),
        (ClashChoice::Both, ClashKind::Meaning)
    );
    if !keep {
        let chosen = chosen.ok_or_else(|| {
            WeftError::InvalidOperation("there is no such version of these words".into())
        })?;
        let present = units(&text.body, clash.range.clone());
        // When something has to be typed, take the old words out first. Two people who keep the
        // same version before hearing from each other then leave it there twice in one piece,
        // which is one more question, and not a few letters here and there.
        let in_one_line = |units: &[Unit]| units.iter().all(|u| matches!(u, Unit::Char(..)));
        if !only_removes(&chosen, &present) && in_one_line(&chosen) && in_one_line(&present) {
            write_instead(doc, &body_obj, &text, &clash.range, Vec::new())?;
        }
        write_instead(doc, &body_obj, &text, &clash.range, chosen)?;
    }
    let node_obj = node_obj_at(doc, node_id, target)?.ok_or_else(missing)?;
    doc.put(&node_obj, clash.settled_key(), true)
        .map_err(crdt_err)
}

/// Writes `text` to the body with `words` instead of those in `range`.
fn write_instead(
    doc: &mut AutoCommit,
    body_obj: &ObjId,
    text: &Text,
    range: &Range<usize>,
    words: Vec<Unit>,
) -> Result<(), WeftError> {
    let mut body = Vec::with_capacity(text.len());
    // A plain body has no marker before its first paragraph.
    if text.len() > 0 && text.body.elements[0].block.is_none() {
        body.push(Unit::Header {
            block_type: BlockType::Paragraph,
            level: None,
            parents: Vec::new(),
            row_start: false,
            cell_start: false,
        });
    }
    body.extend(units(&text.body, 0..range.start));
    body.extend(words);
    body.extend(units(&text.body, range.end..text.len()));
    let current = read_body(doc, body_obj, None)?;
    let blocks = normalize_blocks(&from_units(body))?;
    write_blocks(doc, body_obj, &current, &blocks)?;
    Ok(())
}

/// True when `chosen` is what `present` leaves after taking characters out.
fn only_removes(chosen: &[Unit], present: &[Unit]) -> bool {
    let mut present = present.iter();
    chosen.iter().all(|unit| present.any(|other| other == unit))
}

/// Which sentence of the present text each character is in, or was between before it was removed.
///
/// While people type live, their changes keep meeting, almost always in different places. This
/// tells those apart without reading every text at each meeting. It may only skip a meeting that
/// cannot hold a clash nobody settled: the words of one are still next to each other today.
struct Places {
    sentences: HashMap<ObjId, (usize, usize)>,
    numbers: Vec<usize>,
}

impl Places {
    fn new(now: &Text) -> Self {
        let numbers = now.sentence_numbers();
        let sentences = numbers
            .iter()
            .enumerate()
            .map(|(index, &number)| (now.id(index).clone(), (number, number)))
            .collect();
        Self { sentences, numbers }
    }

    /// Adds the characters of an older text that were removed since. Each one was between those
    /// around it that are still there.
    fn learn(&mut self, now: &Text, older: &Text) {
        let mut before = 0;
        let mut removed: Vec<&ObjId> = Vec::new();
        let last = self.numbers.last().copied().unwrap_or(0);
        for index in 0..=older.len() {
            let id = (index < older.len()).then(|| older.id(index));
            let here = match id {
                Some(id) => now.position(id).map(|at| self.numbers[at]),
                None => Some(last),
            };
            match (here, id) {
                (Some(number), _) => {
                    for id in removed.drain(..) {
                        self.sentences
                            .entry(id.clone())
                            .or_insert((before, number.max(before)));
                    }
                    before = number;
                }
                (None, Some(id)) => removed.push(id),
                (None, None) => {}
            }
        }
    }

    /// The text a meeting started from, or `None` when no two sides of it can have touched the
    /// same or neighbouring sentences.
    fn base_if_close(
        &mut self,
        doc: &AutoCommit,
        body_obj: &ObjId,
        meeting: &Meeting,
        ops: &HashMap<usize, TextOps>,
        now: &Text,
    ) -> Result<Option<Text>, WeftError> {
        let mut base = None;
        let mut close = self.are_close(meeting, ops);
        if close.is_none() {
            base = Text::read(doc, body_obj, &meeting.base)?;
            if let Some(base) = &base {
                self.learn(now, base);
            }
            close = self.are_close(meeting, ops);
        }
        if close == Some(false) {
            return Ok(None);
        }
        match base {
            Some(base) => Ok(Some(base)),
            None => Text::read(doc, body_obj, &meeting.base),
        }
    }

    /// `None` when a side removed a character this has not learned about.
    fn are_close(&self, meeting: &Meeting, ops: &HashMap<usize, TextOps>) -> Option<bool> {
        let mut sides: Vec<BTreeSet<(usize, usize)>> = Vec::with_capacity(meeting.changes.len());
        for changes in &meeting.changes {
            let changes = || changes.iter().filter_map(|index| ops.get(index));
            let typed: HashSet<&ObjId> = changes().flat_map(|ops| &ops.typed).collect();
            // Typed and gone again: whatever it clashed with was changed since.
            let mut touched: BTreeSet<(usize, usize)> = typed
                .iter()
                .filter_map(|id| self.sentences.get(id))
                .copied()
                .collect();
            for id in changes().flat_map(|ops| &ops.removed) {
                if !typed.contains(id) {
                    touched.insert(*self.sentences.get(id)?);
                }
            }
            sides.push(touched);
        }
        Some(sides.iter().enumerate().any(|(index, a)| {
            sides[index + 1..].iter().any(|b| {
                a.iter()
                    .any(|a| b.iter().any(|b| a.0 <= b.1 + 1 && b.0 <= a.1 + 1))
            })
        }))
    }
}

fn unsettled(
    doc: &AutoCommit,
    body_obj: &ObjId,
    meeting: &Meeting,
    base: &Text,
    (now, reviewed): (&Text, Option<&Text>),
) -> Result<Vec<Clash>, WeftError> {
    let mut sides = Vec::with_capacity(meeting.sides.len());
    for side in &meeting.sides {
        let Some(text) = Text::read(doc, body_obj, std::slice::from_ref(side))? else {
            return Ok(Vec::new());
        };
        sides.push(text);
    }
    let found = compare(base, &sides);
    if found.is_empty() {
        return Ok(Vec::new());
    }
    let Some(merged) = Text::read(doc, body_obj, &meeting.sides)? else {
        return Ok(Vec::new());
    };

    let mut clashes = Vec::new();
    for clash in found {
        let range = range_in_merge(&clash, base, &sides, &merged);
        // It was there at the last review, and only changes elsewhere are new.
        if reviewed.is_some_and(|text| same_place(&merged, range.clone(), text).is_some()) {
            continue;
        }
        let Some(range) = same_place(&merged, range, now) else {
            continue;
        };
        let mut versions: Vec<Version> = clash
            .versions
            .iter()
            .map(|version| read_version(version, base, &sides, meeting))
            .collect();
        versions.sort_by(|a, b| a.text.cmp(&b.text));
        let now_text = now.text(range.clone());
        if clash.kind == ClashKind::Same && now_text.trim() == versions[0].text.trim() {
            continue;
        }
        clashes.push(Clash {
            id: clash_id(clash.kind, now, &range, &versions),
            kind: clash.kind,
            before: base.text(clash.base.clone()),
            now: now_text,
            versions,
            range,
        });
    }
    Ok(clashes)
}

/// Names a clash by its characters and its versions, so it keeps its name while people work
/// elsewhere, and loses it as soon as there is something else to choose from.
fn clash_id(kind: ClashKind, now: &Text, range: &Range<usize>, versions: &[Version]) -> String {
    let mut name = format!("{kind:?}");
    let place = if range.is_empty() {
        range.start.saturating_sub(1)..(range.end + 1).min(now.len())
    } else {
        range.clone()
    };
    for index in place {
        if let ObjId::Id(counter, actor, _) = now.id(index) {
            name.push_str(&format!(" {counter}@{actor}"));
        }
    }
    for version in versions {
        name.push('\0');
        name.push_str(&version.text);
    }
    // FNV-1a: the same on every computer and in every version of Weft.
    let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// Where Automerge put the words of a clash.
fn range_in_merge(clash: &Found, base: &Text, sides: &[Text], merged: &Text) -> Range<usize> {
    let words: HashSet<&ObjId> = clash
        .base
        .clone()
        .map(|index| base.id(index))
        .chain(
            clash
                .versions
                .iter()
                .flatten()
                .flat_map(|(side, range)| range.clone().map(|index| sides[*side].id(index))),
        )
        .collect();
    let places: Vec<usize> = (0..merged.len())
        .filter(|&index| words.contains(merged.id(index)))
        .collect();
    match (places.first(), places.last()) {
        (Some(&first), Some(&last)) => first..last + 1,
        // Nothing of them is left: the place after what came before.
        _ => {
            let before = (0..clash.base.start)
                .rev()
                .find_map(|index| merged.position(base.id(index)));
            let place = before.map_or(0, |index| index + 1);
            place..place
        }
    }
}

/// Where the words of a clash are now, or `None` when someone changed them after the merge.
fn same_place(merged: &Text, range: Range<usize>, now: &Text) -> Option<Range<usize>> {
    let start = if range.start < merged.len() && !range.is_empty() {
        now.position(merged.id(range.start))?
    } else if range.start > 0 {
        now.position(merged.id(range.start - 1))? + 1
    } else {
        0
    };
    let end = start + range.len();
    if end > now.len() {
        return None;
    }
    let unchanged = range
        .clone()
        .zip(start..end)
        .all(|(then, today)| merged.id(then) == now.id(today));
    let next_unchanged = !range.is_empty()
        || match (range.end < merged.len(), end < now.len()) {
            (true, true) => merged.id(range.end) == now.id(end),
            (then, today) => then == today,
        };
    // Letters added to the word since then make it another word.
    let still_whole = (now.is_edge(start) || !merged.is_edge(range.start))
        && (now.is_edge(end) || !merged.is_edge(range.end));
    (unchanged && next_unchanged && still_whole).then_some(start..end)
}

fn read_version(
    version: &[(usize, Range<usize>)],
    base: &Text,
    sides: &[Text],
    meeting: &Meeting,
) -> Version {
    let mut actors = BTreeSet::new();
    for (side, range) in version {
        let writers: BTreeSet<String> = range
            .clone()
            .map(|index| sides[*side].id(index))
            .filter(|id| base.position(id).is_none())
            .filter_map(actor_of)
            .collect();
        if writers.is_empty() {
            // Words were only taken out, which leaves no one's letters.
            actors.insert(meeting.actors[*side].clone());
        }
        actors.extend(writers);
    }
    let (side, range) = &version[0];
    Version {
        text: sides[*side].text(range.clone()),
        units: units(&sides[*side].body, range.clone()),
        actors,
    }
}

fn actor_of(id: &ObjId) -> Option<String> {
    match id {
        ObjId::Root => None,
        ObjId::Id(_, actor, _) => Some(actor.to_hex_string()),
    }
}

/// Some elements of a body as the units a write is made of. A line end between the paragraphs
/// of a plain body starts a paragraph.
pub(crate) fn units(body: &BodyElements, range: Range<usize>) -> Vec<Unit> {
    let mut units = Vec::with_capacity(range.len());
    for element in &body.elements[range] {
        if let Some(block) = &element.block {
            units.push(Unit::Header {
                block_type: block.block_type,
                level: block.level,
                parents: block.parents.clone(),
                row_start: element.row_start,
                cell_start: element.cell_start,
            });
        }
        if let Some(run) = &element.text {
            let format = &body.formats[run.format];
            units.extend(run.text.chars().map(|c| {
                if format.paragraph_break {
                    Unit::Header {
                        block_type: BlockType::Paragraph,
                        level: None,
                        parents: Vec::new(),
                        row_start: false,
                        cell_start: false,
                    }
                } else {
                    Unit::Char(c, format.marks.clone())
                }
            }));
        }
    }
    units
}
