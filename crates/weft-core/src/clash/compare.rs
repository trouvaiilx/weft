//! Compares what several people made of one text, word by word (`ADR-0013` §2, §3).
//!
//! Characters are matched by their Automerge element, not by looking alike, so a word that
//! moved past someone's new sentence is still the same word.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::Range;

use automerge::{AutoCommit, ChangeHash, ObjId};

use crate::error::WeftError;
use crate::rich_text::{body_elements, BodyElements};
use crate::types::ClashKind;
use crate::words::{ends_sentence, negations, numbers, sentence_ranges, spoken_words, word_ranges};

/// A body at one point in its history.
pub(super) struct Text {
    pub body: BodyElements,
    /// Whether a word starts at an element; one longer than the elements, for the end.
    edges: Vec<bool>,
    at: HashMap<ObjId, usize>,
}

impl Text {
    /// `None` when the elements could not be lined up with the text, which a well-formed body
    /// never causes.
    pub fn read(
        doc: &AutoCommit,
        body_obj: &ObjId,
        heads: &[ChangeHash],
    ) -> Result<Option<Self>, WeftError> {
        let Some(body) = body_elements(doc, body_obj, heads)? else {
            return Ok(None);
        };
        let (text, starts) = flatten(&body, 0..body.elements.len());
        let words: HashSet<usize> = word_ranges(&text).iter().map(|word| word.start).collect();
        let mut edges: Vec<bool> = starts.iter().map(|start| words.contains(start)).collect();
        edges.push(true);
        let at = body
            .elements
            .iter()
            .enumerate()
            .map(|(index, element)| (element.id.clone(), index))
            .collect();
        Ok(Some(Self { body, edges, at }))
    }

    pub fn len(&self) -> usize {
        self.body.elements.len()
    }

    pub fn id(&self, index: usize) -> &ObjId {
        &self.body.elements[index].id
    }

    pub fn position(&self, id: &ObjId) -> Option<usize> {
        self.at.get(id).copied()
    }

    /// True when a word starts at this element, or the text ends here.
    pub fn is_edge(&self, index: usize) -> bool {
        self.edges[index]
    }

    pub fn text(&self, range: Range<usize>) -> String {
        flatten(&self.body, range).0
    }

    /// Counts the sentences up to each element.
    pub fn sentence_numbers(&self) -> Vec<usize> {
        let sentences = self.sentences();
        (0..self.len())
            .map(|index| sentences.partition_point(|sentence| sentence.start <= index))
            .collect()
    }

    fn sentences(&self) -> Vec<Range<usize>> {
        let (text, starts) = flatten(&self.body, 0..self.len());
        sentence_ranges(&text)
            .into_iter()
            .map(|sentence| {
                starts.partition_point(|&start| start < sentence.start)
                    ..starts.partition_point(|&start| start < sentence.end)
            })
            .collect()
    }
}

/// The text of some elements, a block marker as a line end, and where each one starts in it.
fn flatten(body: &BodyElements, range: Range<usize>) -> (String, Vec<usize>) {
    let mut text = String::new();
    let mut starts = Vec::with_capacity(range.len());
    for element in &body.elements[range] {
        starts.push(text.len());
        match &element.text {
            Some(run) => text.push_str(&run.text),
            None => text.push('\n'),
        }
    }
    (text, starts)
}

/// Whole words one side replaced, removed or put in.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Edit {
    side: usize,
    /// What it covers in the text everyone started from. Empty for new words.
    base: Range<usize>,
    /// What is there in the side's own text.
    text: Range<usize>,
}

impl Edit {
    fn is_insertion(&self) -> bool {
        self.base.is_empty()
    }
}

/// The edits that turn `base` into `side`, widened to whole words.
fn edits(base: &Text, side: &Text, index: usize) -> Vec<Edit> {
    let mut raw: Vec<Edit> = Vec::new();
    let (mut b, mut s) = (0, 0);
    let kept = side
        .body
        .elements
        .iter()
        .enumerate()
        .filter_map(|(at, element)| Some((*base.at.get(&element.id)?, at)))
        .chain([(base.len(), side.len())]);
    for (kept_base, kept_side) in kept {
        // Elements never change places, so what is kept is in the same order in both.
        if kept_base < b {
            continue;
        }
        if kept_base > b || kept_side > s {
            raw.push(Edit {
                side: index,
                base: b..kept_base,
                text: s..kept_side,
            });
        }
        b = kept_base + 1;
        s = kept_side + 1;
    }

    let mut edits: Vec<Edit> = Vec::with_capacity(raw.len());
    let mut raw = raw.into_iter().peekable();
    while let Some(mut edit) = raw.next() {
        // Between two edits both texts are the same, so a step in one is a step in the other.
        while !(base.edges[edit.base.start] && side.edges[edit.text.start]) {
            if let Some(last) = edits.pop_if(|last| last.base.end == edit.base.start) {
                edit.base.start = last.base.start;
                edit.text.start = last.text.start;
            } else {
                edit.base.start -= 1;
                edit.text.start -= 1;
            }
        }
        while !(base.edges[edit.base.end] && side.edges[edit.text.end]) {
            if let Some(next) = raw.next_if(|next| next.base.start == edit.base.end) {
                edit.base.end = next.base.end;
                edit.text.end = next.text.end;
            } else {
                edit.base.end += 1;
                edit.text.end += 1;
            }
        }
        edits.push(edit);
    }
    edits
}

/// Part of the text that more than one side worked on.
struct Region {
    base: Range<usize>,
    /// Indexes into the list of all edits.
    edits: BTreeSet<usize>,
    /// Set when the region is a sentence, looked at as a whole.
    kind: Option<ClashKind>,
}

/// One clash between the sides, before looking at what became of it.
pub(super) struct Found {
    pub kind: ClashKind,
    pub base: Range<usize>,
    pub versions: Vec<Sides>,
}

/// Sides that made the same of some words, with where those are in the text of each.
pub(super) type Sides = Vec<(usize, Range<usize>)>;

struct Comparison<'a> {
    base: &'a Text,
    sides: &'a [Text],
    edits: Vec<Edit>,
}

/// Finds where the sides clash.
pub(super) fn compare(base: &Text, sides: &[Text]) -> Vec<Found> {
    let comparison = Comparison {
        base,
        sides,
        edits: sides
            .iter()
            .enumerate()
            .flat_map(|(index, side)| edits(base, side, index))
            .collect(),
    };
    comparison
        .regions()
        .into_iter()
        .filter_map(|region| {
            let versions = comparison.versions(&region);
            Some(Found {
                kind: comparison.kind(&region, &versions)?,
                base: region.base,
                versions,
            })
        })
        .collect()
}

impl Comparison<'_> {
    fn text_of(&self, edit: &Edit) -> String {
        self.sides[edit.side].text(edit.text.clone())
    }

    fn words(&self, version: &Sides) -> String {
        let (side, range) = &version[0];
        self.sides[*side].text(range.clone())
    }

    fn regions(&self) -> Vec<Region> {
        let words = self.clashing_words();
        self.whole_sentences(words)
    }

    /// Edits of different sides that touch the same words, joined where they overlap.
    fn clashing_words(&self) -> Vec<Region> {
        let mut regions: Vec<Region> = Vec::new();
        for (i, a) in self.edits.iter().enumerate() {
            for (j, b) in self.edits.iter().enumerate().skip(i + 1) {
                if a.side == b.side || !self.touch(a, b) {
                    continue;
                }
                let mut region = Region {
                    base: a.base.start.min(b.base.start)..a.base.end.max(b.base.end),
                    edits: BTreeSet::from([i, j]),
                    kind: None,
                };
                regions.retain_mut(|other| {
                    let joined = !other.edits.is_disjoint(&region.edits);
                    if joined {
                        region.base.start = region.base.start.min(other.base.start);
                        region.base.end = region.base.end.max(other.base.end);
                        region.edits.append(&mut other.edits);
                    }
                    !joined
                });
                regions.push(region);
            }
        }
        regions
    }

    fn touch(&self, a: &Edit, b: &Edit) -> bool {
        match (a.is_insertion(), b.is_insertion()) {
            (false, false) => a.base.start < b.base.end && b.base.start < a.base.end,
            (true, false) => b.base.start < a.base.start && a.base.start < b.base.end,
            (false, true) => a.base.start < b.base.start && b.base.start < a.base.end,
            // Two people adding at one place is fine: both sentences stay, one after the other.
            // Two single words, two marks, or the same text twice are not.
            (true, true) => {
                a.base == b.base && {
                    let (a, b) = (self.text_of(a), self.text_of(b));
                    let small = |text: &str| !text.contains('\n') && spoken_words(text).len() < 2;
                    let same_sort = spoken_words(&a).len() == spoken_words(&b).len();
                    let blank = a.trim().is_empty() || b.trim().is_empty();
                    !blank && (a.trim() == b.trim() || (small(&a) && small(&b) && same_sort))
                }
            }
        }
    }

    /// Looks at a sentence as a whole when it was reworded in several places, which word by word
    /// would only mix the two, or when a "not" came or went beside someone else's edit.
    fn whole_sentences(&self, mut regions: Vec<Region>) -> Vec<Region> {
        for sentence in self.base.sentences() {
            let inside = |region: &Region| {
                (region.base.start < sentence.end && sentence.start < region.base.end)
                    || (region.base.is_empty()
                        && sentence.start <= region.base.start
                        && region.base.end <= sentence.end)
            };
            let reworded = regions
                .iter()
                .filter(|region| inside(region))
                .filter(|region| {
                    matches!(
                        self.kind(region, &self.versions(region)),
                        Some(ClashKind::Wording | ClashKind::Removed)
                    )
                })
                .count();
            let kind = if reworded > 1 {
                ClashKind::Wording
            } else if !regions.iter().any(inside) && self.meaning_in_doubt(&sentence) {
                ClashKind::Meaning
            } else {
                continue;
            };
            let mut whole = self.sentence_region(&sentence, kind);
            regions.retain_mut(|region| {
                let joined = inside(region) || !region.edits.is_disjoint(&whole.edits);
                if joined {
                    whole.base.start = whole.base.start.min(region.base.start);
                    whole.base.end = whole.base.end.max(region.base.end);
                    whole.edits.append(&mut region.edits);
                }
                !joined
            });
            regions.push(whole);
        }
        regions.sort_by_key(|region| (region.base.start, region.base.end));
        regions
    }

    /// A sentence with every edit in it, and as much more as those edits cover.
    fn sentence_region(&self, sentence: &Range<usize>, kind: ClashKind) -> Region {
        let open_end = !ends_sentence(&self.base.text(sentence.clone()));
        let mut region = Region {
            base: sentence.clone(),
            edits: BTreeSet::new(),
            kind: Some(kind),
        };
        loop {
            let before = region.edits.len();
            for (index, edit) in self.edits.iter().enumerate() {
                let belongs = if !edit.is_insertion() {
                    edit.base.start < region.base.end && region.base.start < edit.base.end
                } else if edit.base.start == sentence.start || edit.base.start == sentence.end {
                    // New words at either end are part of it unless they are a sentence of
                    // their own.
                    let text = self.text_of(edit);
                    !text.contains('\n')
                        && if edit.base.start == sentence.end {
                            open_end
                        } else {
                            !ends_sentence(&text)
                        }
                } else {
                    region.base.start < edit.base.start && edit.base.start < region.base.end
                };
                if belongs && region.edits.insert(index) {
                    region.base.start = region.base.start.min(edit.base.start);
                    region.base.end = region.base.end.max(edit.base.end);
                }
            }
            if region.edits.len() == before {
                return region;
            }
        }
    }

    fn meaning_in_doubt(&self, sentence: &Range<usize>) -> bool {
        let region = self.sentence_region(sentence, ClashKind::Meaning);
        let before = self.base.text(region.base.clone());
        let after: Vec<String> = self
            .versions(&region)
            .iter()
            .map(|version| self.words(version))
            .collect();
        let reworded = after
            .iter()
            .filter(|text| spoken_words(text) != spoken_words(&before));
        reworded.count() > 1
            && after
                .iter()
                .any(|text| negations(text) != negations(&before))
    }

    fn versions(&self, region: &Region) -> Vec<Sides> {
        let mut versions: Vec<(String, Sides)> = Vec::new();
        for side in 0..self.sides.len() {
            if !region.edits.iter().any(|&i| self.edits[i].side == side) {
                continue;
            }
            let range = self.range_in(side, region);
            let text = self.sides[side].text(range.clone()).trim().to_string();
            match versions.iter_mut().find(|(other, _)| *other == text) {
                Some((_, sides)) => sides.push((side, range)),
                None => versions.push((text, vec![(side, range)])),
            }
        }
        versions.into_iter().map(|(_, sides)| sides).collect()
    }

    /// Where a region of the base is in a side's text, without words the side put in right
    /// before or after it.
    fn range_in(&self, side: usize, region: &Region) -> Range<usize> {
        let own = || {
            self.edits
                .iter()
                .enumerate()
                .filter(move |(_, edit)| edit.side == side)
        };
        let member = |index: &usize| region.edits.contains(index);
        // Between two edits the texts run in step.
        let start = own()
            .find(|(index, edit)| member(index) && edit.base.start == region.base.start)
            .map(|(_, edit)| edit.text.start)
            .unwrap_or_else(|| {
                own()
                    .rfind(|(_, edit)| edit.base.end <= region.base.start)
                    .map_or(region.base.start, |(_, edit)| {
                        edit.text.end + (region.base.start - edit.base.end)
                    })
            });
        let end = own()
            .rfind(|(index, edit)| member(index) && edit.base.end == region.base.end)
            .map(|(_, edit)| edit.text.end)
            .unwrap_or_else(|| {
                own()
                    .rfind(|(_, edit)| edit.base.end < region.base.end)
                    .map_or(region.base.end, |(_, edit)| {
                        edit.text.end + (region.base.end - edit.base.end)
                    })
            });
        start..end.max(start)
    }

    fn kind(&self, region: &Region, versions: &[Sides]) -> Option<ClashKind> {
        if versions.len() < 2 {
            return Some(ClashKind::Same);
        }
        if region.kind.is_some() {
            return region.kind;
        }
        let texts: Vec<String> = versions.iter().map(|version| self.words(version)).collect();
        let differ = |of: fn(&str) -> Vec<&str>| texts.iter().any(|t| of(t) != of(&texts[0]));
        if texts.iter().any(|text| text.trim().is_empty()) {
            Some(ClashKind::Removed)
        } else if !differ(spoken_words) {
            Some(ClashKind::Punctuation)
        } else if differ(numbers) && texts.iter().all(|text| !numbers(text).is_empty()) {
            Some(ClashKind::Number)
        } else if fit_together(&self.base.text(region.base.clone()), &texts) {
            None
        } else {
            Some(ClashKind::Wording)
        }
    }
}

/// True when everyone changed different letters of one word, as two people correcting two
/// mistakes in it do: the merged word has every correction.
fn fit_together(base: &str, texts: &[String]) -> bool {
    let one_word = |text: &str| spoken_words(text).len() == 1 && word_ranges(text).len() == 1;
    if !one_word(base) || !texts.iter().all(|text| one_word(text)) {
        return false;
    }
    let base: Vec<char> = base.chars().collect();
    let mut changed: Vec<(usize, usize)> = texts
        .iter()
        .map(|text| {
            let text: Vec<char> = text.chars().collect();
            let most = base.len().min(text.len());
            let start = base.iter().zip(&text).take_while(|(a, b)| a == b).count();
            let end = base
                .iter()
                .rev()
                .zip(text.iter().rev())
                .take(most - start)
                .take_while(|(a, b)| a == b)
                .count();
            (start, base.len() - end)
        })
        .collect();
    changed.sort_unstable();
    changed.windows(2).all(|pair| pair[0].1 < pair[1].0)
}
