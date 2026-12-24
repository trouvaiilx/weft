//! Where changes to a section's text met without having seen each other (`ADR-0013` §1).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use automerge::{ActorId, AutoCommit, Change, ChangeHash};

use crate::diff::TextOps;
use crate::types::NodeId;

/// Changes to one section's text, made without seeing each other, that the document now holds
/// together.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Meeting {
    /// The last change of each side, sorted. The text at one of them is what its author saw.
    pub sides: Vec<ChangeHash>,
    /// Who made each of them, as a hex actor id.
    pub actors: Vec<String>,
    /// The last state every side started from.
    pub base: Vec<ChangeHash>,
    /// Every change each side made to the text since then, as indexes into
    /// [`SectionMeetings::ops`]. One that all new changes build on is left out: whatever it
    /// clashed with was there at the last review.
    pub changes: Vec<Vec<usize>>,
}

/// The meetings of one section's changes.
pub(super) struct SectionMeetings {
    pub meetings: Vec<Meeting>,
    /// What the changes in them typed and removed.
    pub ops: HashMap<usize, TextOps>,
}

struct Entry {
    hash: ChangeHash,
    actor: usize,
    seq: usize,
    /// How many of each actor's changes this one builds on, itself included.
    clock: Clock,
}

type Clock = Vec<usize>;

/// Every change of a document with what it builds on. An actor's changes always build on each
/// other, so counting them per actor says exactly which changes another one had seen.
struct History {
    entries: Vec<Entry>,
    by_hash: HashMap<ChangeHash, usize>,
    /// The entries of each actor, by sequence number less one.
    by_actor: Vec<Vec<usize>>,
    /// Hex actor ids.
    actors: Vec<String>,
}

impl History {
    fn read(doc: &mut AutoCommit) -> Self {
        let changes = doc.get_changes_meta(&[]);
        let mut actors: HashMap<ActorId, usize> = HashMap::new();
        for change in &changes {
            let next = actors.len();
            actors.entry(change.actor.as_ref().clone()).or_insert(next);
        }

        let mut history = Self {
            entries: Vec::with_capacity(changes.len()),
            by_hash: HashMap::with_capacity(changes.len()),
            by_actor: vec![Vec::new(); actors.len()],
            actors: vec![String::new(); actors.len()],
        };
        for (actor, &index) in &actors {
            history.actors[index] = actor.to_hex_string();
        }
        // A change comes after everything it depends on.
        for change in &changes {
            let actor = actors[change.actor.as_ref()];
            let mut clock = history.clock_of(&change.deps);
            let index = history.entries.len();
            history.by_actor[actor].push(index);
            let seq = history.by_actor[actor].len();
            clock[actor] = seq;
            history.by_hash.insert(change.hash, index);
            history.entries.push(Entry {
                hash: change.hash,
                actor,
                seq,
                clock,
            });
        }
        history
    }

    fn clock_of(&self, heads: &[ChangeHash]) -> Clock {
        let mut clock = vec![0; self.by_actor.len()];
        for index in heads.iter().filter_map(|hash| self.by_hash.get(hash)) {
            for (at, seen) in clock.iter_mut().zip(&self.entries[*index].clock) {
                *at = (*at).max(*seen);
            }
        }
        clock
    }

    fn contains(&self, clock: &Clock, index: usize) -> bool {
        let entry = &self.entries[index];
        entry.seq <= clock[entry.actor]
    }

    /// Leaves out every change that another one in the list builds on.
    fn latest(&self, mut indexes: Vec<usize>) -> Vec<usize> {
        let all = indexes.clone();
        indexes.retain(|&index| {
            !all.iter()
                .any(|&other| other != index && self.contains(&self.entries[other].clock, index))
        });
        indexes
    }

    fn heads_at(&self, clock: &Clock) -> Vec<ChangeHash> {
        let last = self
            .by_actor
            .iter()
            .zip(clock)
            .filter_map(|(entries, &seq)| entries.get(seq.checked_sub(1)?).copied())
            .collect();
        self.latest(last)
            .into_iter()
            .map(|index| self.entries[index].hash)
            .collect()
    }
}

/// The changes to one section's text, by actor, in order.
type TextChanges = BTreeMap<usize, Vec<usize>>;

/// The meetings between `from` and `target`, by section: those where a side has a change that is
/// new since `from`. `text_ops` says what a change typed and removed in which sections.
pub(super) fn meetings(
    doc: &mut AutoCommit,
    from: &[ChangeHash],
    target: &[ChangeHash],
    mut text_ops: impl FnMut(&Change) -> BTreeMap<NodeId, TextOps>,
) -> BTreeMap<NodeId, SectionMeetings> {
    let history = History::read(doc);
    let seen = history.clock_of(from);
    let now = history.clock_of(target);
    let in_target: Vec<usize> = (0..history.entries.len())
        .filter(|&index| history.contains(&now, index))
        .collect();
    let is_new = |index: usize| !history.contains(&seen, index);

    // What every new change builds on cannot meet any of them.
    let Some(settled) = in_target
        .iter()
        .filter(|&&index| is_new(index))
        .map(|&index| history.entries[index].clock.clone())
        .reduce(|a, b| least(&a, &b))
    else {
        return BTreeMap::new();
    };

    let mut by_node: BTreeMap<NodeId, (TextChanges, HashMap<usize, TextOps>)> = BTreeMap::new();
    for &index in &in_target {
        if !is_new(index) && history.contains(&settled, index) {
            continue;
        }
        let entry = &history.entries[index];
        let Some(change) = doc.get_change_by_hash(&entry.hash) else {
            continue;
        };
        for (node_id, written) in text_ops(&change) {
            let (changes, ops) = by_node.entry(node_id).or_default();
            changes.entry(entry.actor).or_default().push(index);
            ops.insert(index, written);
        }
    }

    by_node
        .into_iter()
        .filter(|(_, (changes, _))| changes.len() > 1)
        .map(|(node_id, (changes, ops))| {
            let meetings = section_meetings(&history, &changes, &now, is_new);
            (node_id, SectionMeetings { meetings, ops })
        })
        .filter(|(_, section)| !section.meetings.is_empty())
        .collect()
}

fn section_meetings(
    history: &History,
    changes: &TextChanges,
    now: &Clock,
    is_new: impl Fn(usize) -> bool,
) -> Vec<Meeting> {
    // The latest changes to this text that a state has, one for each side.
    let sides_at = |clock: &Clock| {
        let last = changes
            .iter()
            .filter_map(|(&actor, indexes)| {
                let count = indexes.partition_point(|&i| history.entries[i].seq <= clock[actor]);
                indexes.get(count.checked_sub(1)?).copied()
            })
            .collect();
        history.latest(last)
    };

    let mut met: BTreeSet<Vec<usize>> = BTreeSet::new();
    met.insert(sides_at(now));
    for &index in changes.values().flatten() {
        let entry = &history.entries[index];
        let mut before = entry.clock.clone();
        before[entry.actor] -= 1;
        met.insert(sides_at(&before));
    }

    let mut meetings: Vec<Meeting> = met
        .into_iter()
        .filter(|sides| sides.len() > 1 && sides.iter().any(|&side| is_new(side)))
        .filter_map(|sides| {
            let shared = sides
                .iter()
                .map(|&side| history.entries[side].clock.clone())
                .reduce(|a, b| least(&a, &b))?;
            let mut base = history.heads_at(&shared);
            base.sort();
            let mut sides: Vec<(ChangeHash, String)> = sides
                .into_iter()
                .map(|side| &history.entries[side])
                .map(|side| (side.hash, history.actors[side.actor].clone()))
                .collect();
            sides.sort();
            let (sides, actors): (Vec<ChangeHash>, Vec<String>) = sides.into_iter().unzip();
            let since_base = |side: &ChangeHash| {
                let clock = &history.entries[history.by_hash[side]].clock;
                changes
                    .iter()
                    .flat_map(|(&actor, indexes)| {
                        let seq = |&i: &usize| history.entries[i].seq;
                        let start = indexes.partition_point(|i| seq(i) <= shared[actor]);
                        let end = indexes.partition_point(|i| seq(i) <= clock[actor]);
                        indexes[start..end.max(start)].iter().copied()
                    })
                    .collect()
            };
            let changes = sides.iter().map(since_base).collect();
            (!base.is_empty()).then_some(Meeting {
                sides,
                actors,
                base,
                changes,
            })
        })
        .collect();
    meetings.sort();
    meetings
}

fn least(a: &Clock, b: &Clock) -> Clock {
    a.iter().zip(b).map(|(a, b)| *a.min(b)).collect()
}
