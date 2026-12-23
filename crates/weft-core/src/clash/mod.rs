//! Words that several people changed at once (`FR-053`, `FR-054`, `ADR-0013`).
//!
//! Automerge keeps every character everyone typed, which is right for changes in different
//! places and can be wrong for the same word: `10` made `15` here and `20` there merges to
//! `25`. This module finds those places after the merge, from the history alone. Nothing about
//! a clash is stored, so every computer with the same document sees the same ones, and a clash
//! is over once someone who had every version changes the words again.
//!
//! It never decides which version is right. Only a person's choice writes to the document: if
//! computers settled clashes by themselves, two of them would write the same words twice.

mod compare;
mod history;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;

use automerge::{AutoCommit, Change, ChangeHash, ObjId};

use crate::attribution::ActorDirectory;
use crate::body_merge::Unit;
use crate::diff::{body_obj_at, ObjIndex, TextOps};
use crate::error::WeftError;
use crate::rich_text::BodyElements;
use crate::types::{BlockType, ClashKind, ClashVersion, InlineMarks, NodeId, TextClash};

use compare::{compare, Found, Text};
use history::{meetings, Meeting};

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

struct Version {
    text: String,
    units: Vec<Unit>,
    actors: BTreeSet<String>,
}

impl Clash {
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
        if !clashes.is_empty() {
            found.insert(node_id, clashes);
        }
    }
    Ok(found)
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
        let versions: Vec<Version> = clash
            .versions
            .iter()
            .map(|version| read_version(version, base, &sides, meeting))
            .collect();
        let now_text = now.text(range.clone());
        if clash.kind == ClashKind::Same && now_text.trim() == versions[0].text.trim() {
            continue;
        }
        clashes.push(Clash {
            id: clash_id(meeting, &clash.base),
            kind: clash.kind,
            before: base.text(clash.base.clone()),
            now: now_text,
            versions,
            range,
        });
    }
    Ok(clashes)
}

fn clash_id(meeting: &Meeting, base: &Range<usize>) -> String {
    let sides: Vec<String> = meeting
        .sides
        .iter()
        .map(|side| side.to_string().chars().take(16).collect())
        .collect();
    format!("{}:{}-{}", sides.join("."), base.start, base.end)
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
                    }
                } else {
                    Unit::Char(c, format.marks.clone())
                }
            }));
        }
    }
    units
}
