//! Where words and sentences begin in a text (`ADR-0013` §2).
//!
//! Words follow Unicode's rules (UAX #29), so accents, apostrophes and emoji stay in one piece.
//! A number is one word together with what is written as part of it: `$45`, `9:00`, `50%`,
//! `2026-12-23`. Languages written without spaces have no word list here; their characters
//! count as words of their own.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

/// The words of a text as byte ranges, in order and without gaps: a space or a punctuation mark
/// is a word of its own.
pub(crate) fn word_ranges(text: &str) -> Vec<Range<usize>> {
    let pieces: Vec<(usize, &str)> = text.split_word_bound_indices().collect();
    let mut words = Vec::with_capacity(pieces.len());
    let mut at = 0;
    while at < pieces.len() {
        let start = pieces[at].0;
        let after_word = at > 0 && ends_word(pieces[at - 1].1);
        let mut last = at;
        if is_number_sign(pieces[at].1, after_word) && starts_with_digit(pieces.get(at + 1)) {
            last += 1;
        }
        if starts_with_digit(pieces.get(last)) {
            loop {
                match pieces.get(last + 1) {
                    Some((_, "%" | "‰" | "°")) => {
                        last += 1;
                        break;
                    }
                    Some((_, ":" | "/" | "-" | "–" | "." | ","))
                        if starts_with_digit(pieces.get(last + 2)) =>
                    {
                        last += 2;
                    }
                    _ => break,
                }
            }
        }
        words.push(start..pieces[last].0 + pieces[last].1.len());
        at = last + 1;
    }
    words
}

/// The words of a text that are not only spaces or punctuation.
pub(crate) fn spoken_words(text: &str) -> Vec<&str> {
    word_ranges(text)
        .into_iter()
        .map(|range| &text[range])
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .collect()
}

/// The numbers in a text.
pub(crate) fn numbers(text: &str) -> Vec<&str> {
    spoken_words(text)
        .into_iter()
        .filter(|word| word.chars().any(char::is_numeric))
        .collect()
}

/// How many words turn a sentence into its opposite. English only.
pub(crate) fn negations(text: &str) -> usize {
    spoken_words(text)
        .into_iter()
        .filter(|word| {
            let word = word.to_lowercase().replace('’', "'");
            matches!(
                word.as_str(),
                "not" | "no" | "never" | "none" | "nor" | "cannot" | "without"
            ) || word.ends_with("n't")
        })
        .count()
}

/// The sentences of a text as byte ranges, without the spaces and line ends after them.
pub(crate) fn sentence_ranges(text: &str) -> Vec<Range<usize>> {
    text.split_sentence_bound_indices()
        .map(|(start, sentence)| start..start + sentence.trim_end().len())
        .filter(|range| !range.is_empty())
        .collect()
}

/// True when the text ends the way a finished sentence does.
pub(crate) fn ends_sentence(text: &str) -> bool {
    text.trim_end()
        .trim_end_matches(['"', '\'', '”', '’', ')', ']'])
        .ends_with(['.', '!', '?', '…', '。', '！', '？'])
}

fn starts_with_digit(piece: Option<&(usize, &str)>) -> bool {
    piece.is_some_and(|(_, text)| text.starts_with(char::is_numeric))
}

fn ends_word(piece: &str) -> bool {
    piece.ends_with(char::is_alphanumeric)
}

/// A sign written against the front of a number. After a word a `-` or `+` joins two things.
fn is_number_sign(piece: &str, after_word: bool) -> bool {
    matches!(piece, "$" | "€" | "£" | "¥" | "₹")
        || (!after_word && matches!(piece, "-" | "−" | "+" | "~" | "±"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<&str> {
        word_ranges(text).into_iter().map(|r| &text[r]).collect()
    }

    #[test]
    fn a_number_is_one_word_with_what_belongs_to_it() {
        for number in [
            "10",
            "$45",
            "$1,250.50",
            "9:00",
            "9:00pm",
            "50%",
            "-5",
            "12/03/2026",
            "2026-12-23",
            "10-15",
        ] {
            assert_eq!(
                words(&format!("at {number} now")),
                ["at", " ", number, " ", "now"]
            );
        }
        assert_eq!(words("costs 10."), ["costs", " ", "10", "."]);
        assert_eq!(words("5, 6"), ["5", ",", " ", "6"]);
    }

    #[test]
    fn words_keep_their_apostrophes_and_accents() {
        assert_eq!(words("don't café"), ["don't", " ", "café"]);
        assert_eq!(words("ready!?"), ["ready", "!", "?"]);
        assert_eq!(spoken_words("Well, no."), ["Well", "no"]);
    }

    #[test]
    fn word_ranges_leave_no_gaps() {
        for text in ["", " ", "a 1:2:3 $5 -- 7%% é\n\n👩‍👩‍👧 ไทย 日本語", "$", "-"]
        {
            let ranges = word_ranges(text);
            let mut at = 0;
            for range in ranges {
                assert_eq!(range.start, at);
                assert!(range.end > at);
                at = range.end;
            }
            assert_eq!(at, text.len());
        }
    }

    #[test]
    fn sentences_leave_out_the_space_after_them() {
        let text = "Lunch is at 12.30 today. Bring water!\nNo full stop";
        let sentences: Vec<&str> = sentence_ranges(text)
            .into_iter()
            .map(|r| &text[r])
            .collect();
        assert_eq!(
            sentences,
            ["Lunch is at 12.30 today.", "Bring water!", "No full stop"]
        );
        assert!(ends_sentence("He said \"no.\" "));
        assert!(!ends_sentence("No full stop"));
    }

    #[test]
    fn negations_are_counted_in_any_spelling() {
        assert_eq!(negations("It is not ready, and never was."), 2);
        assert_eq!(negations("It isn’t. It can't."), 2);
        assert_eq!(negations("A knot, a note."), 0);
    }
}
