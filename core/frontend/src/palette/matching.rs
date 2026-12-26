//! How the palette compares text: case, accents and width folded away, and split into words at
//! anything that isn't a letter, digit or mark.

use std::ops::Range;

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub type Letters = Vec<char>;

/// A word of some text: folded for matching, and where it is in the text.
#[derive(Clone, Debug)]
pub struct Word {
    pub letters: Letters,
    pub range: Range<usize>,
    /// Where each folded letter ends in the text, from the word's start. None when folding changed
    /// how many there are, so that only where the whole word is is known.
    ends: Option<Vec<usize>>,
    /// Where camel case starts a new part ("GitHub": Hub), or digits start or end ("HTML5").
    pub parts: Vec<usize>,
}

impl Word {
    /// Where its letters `from..to` are in the text.
    pub fn range(&self, from: usize, to: usize) -> Range<usize> {
        match &self.ends {
            Some(ends) if to <= ends.len() && from < to => {
                let start = if from == 0 { 0 } else { ends[from - 1] };
                self.range.start + start..self.range.start + ends[to - 1]
            }
            _ => self.range.clone(),
        }
    }

    pub fn moved(self, by: usize) -> Self {
        Self { range: self.range.start + by..self.range.end + by, ..self }
    }
}

/// The marks that are accents. Others, like vowel signs, are letters of their script.
fn is_accent(c: char) -> bool {
    matches!(c,
        '\u{300}'..='\u{36f}' | '\u{591}'..='\u{5c7}' | '\u{64b}'..='\u{65f}'
        | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}')
}

pub fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    // Compatibility forms only of what's there for its width.
    let is_width = |c: char| matches!(c, '\u{3000}' | '\u{ff01}'..='\u{ffee}');
    let narrow = text.chars().flat_map(|c| {
        let wide = is_width(c).then(|| c.nfkc());
        let same = (!is_width(c)).then_some(c);
        wide.into_iter().flatten().chain(same)
    });
    let lower: String = narrow.flat_map(char::to_lowercase).collect();
    lower.nfd().filter(|c| !is_accent(*c)).nfc().collect()
}

pub fn is_word(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_alphanumeric()
    } else {
        c.is_alphanumeric() || is_combining_mark(c)
    }
}

/// Scripts written without spaces between words, where a word of text can hold many words of the
/// query.
pub fn is_unspaced(c: char) -> bool {
    matches!(u32::from(c),
        0x3040..=0x30ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff
        | 0x20000..=0x2fa1f)
}

pub fn words(text: &str) -> Vec<Word> {
    let mut words = vec![];
    let mut start = None;
    let mut finish = |start: &mut Option<usize>, end: usize| {
        if let Some(start) = start.take() {
            words.push(word(&text[start..end], start));
        }
    };
    for (at, c) in text.char_indices() {
        if is_word(c) {
            start.get_or_insert(at);
        } else {
            finish(&mut start, at);
        }
    }
    finish(&mut start, text.len());
    words
}

fn word(original: &str, start: usize) -> Word {
    let letters: Letters = fold(original).chars().collect();
    let is_same_length = original.chars().count() == letters.len();
    let ends = || original.char_indices().map(|(at, c)| at + c.len_utf8()).collect();
    Word {
        range: start..start + original.len(),
        ends: is_same_length.then(ends),
        parts: if is_same_length { parts(original) } else { vec![] },
        letters,
    }
}

/// Before folding, which loses case.
fn parts(original: &str) -> Vec<usize> {
    let pairs = original.chars().zip(original.chars().skip(1)).enumerate();
    pairs
        .filter(|(_, (before, c))| {
            let is_capital = c.is_uppercase() && !before.is_uppercase() && !before.is_numeric();
            is_capital || c.is_numeric() != before.is_numeric()
        })
        .map(|(index, _)| index + 1)
        .collect()
}

/// The folded words, without where they are: for indexing lots of text.
pub fn terms(text: &str) -> Vec<String> {
    fold(text).split(|c| !is_word(c)).filter(|term| !term.is_empty()).map(str::to_owned).collect()
}

/// How many typos a word of `length` letters may have and still match.
pub fn typo_limit(length: usize) -> usize {
    match length {
        ..4 => 0,
        4..=6 => 1,
        _ => 2,
    }
}

/// Typos rarely hit the first letter, so it has to match, unless the first two are swapped.
pub fn could_be_typo(query: &[char], word: &[char]) -> bool {
    match (query, word) {
        ([a, ..], [b, ..]) if a == b => true,
        ([a, b, ..], [c, d, ..]) => a == d && b == c,
        _ => false,
    }
}

/// The optimal string alignment distance between `a` and `b` (edits, counting a swap of neighbors
/// as one), or none if it's over `limit`. With `prefix`, the least distance between `a` and a start
/// of `b`: one as long as `a`, or nearly, since dropping letters of a short word leaves a start too
/// many words share ("rmen" isn't "ren...").
pub fn edit_distance(a: &[char], b: &[char], limit: usize, prefix: bool) -> Option<usize> {
    /// The fewest letters of a word that a start of it may drop the query to.
    const SHORTEST: usize = 5;
    let b = if prefix { &b[..b.len().min(a.len() + limit)] } else { b };
    if !prefix && a.len().abs_diff(b.len()) > limit {
        return None;
    }
    // Rows of the table for a[..i - 2], a[..i - 1] and a[..i], against b[..j].
    let mut older = vec![0; b.len() + 1];
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        current[0] = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut value = (previous[j] + 1).min(current[j - 1] + 1).min(previous[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                value = value.min(older[j - 2] + 1);
            }
            current[j] = value;
        }
        if current.iter().all(|value| *value > limit) {
            return None;
        }
        (older, previous, current) = (previous, current, older);
    }
    let shortest = a.len().saturating_sub(limit).max(a.len().min(SHORTEST)).min(b.len());
    let distance =
        if prefix { previous[shortest..].iter().copied().min()? } else { previous[b.len()] };
    (distance <= limit).then_some(distance)
}

/// Where `needle` first is in `letters`.
pub fn find(needle: &[char], letters: &[char]) -> Option<usize> {
    if needle.is_empty() {
        return None;
    }
    letters.windows(needle.len()).position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn distance(a: &str, b: &str, limit: usize, prefix: bool) -> Option<usize> {
        let letters = |text: &str| text.chars().collect::<Letters>();
        edit_distance(&letters(a), &letters(b), limit, prefix)
    }

    #[test]
    fn distances() {
        assert_eq!(distance("github", "github", 2, false), Some(0));
        assert_eq!(distance("githbu", "github", 1, false), Some(1), "a swap is one edit");
        assert_eq!(distance("gthb", "github", 1, false), None);
        assert_eq!(distance("gthb", "github", 2, false), Some(2));
    }

    #[test]
    fn distances_to_a_start() {
        assert_eq!(distance("githb", "github", 1, true), Some(1));
        assert_eq!(distance("borow", "borrowing", 1, true), Some(1));
        assert_eq!(distance("brrwing", "borrowing", 1, true), None);
        assert_eq!(distance("rmen", "renewal", 1, true), None, "\"ren\" starts too much");
        assert_eq!(distance("gitthub", "github", 2, true), Some(1));
    }

    #[test]
    fn words_are_folded_with_their_ranges() {
        let text = "Café Déjà-Vu, 2026";
        let found = words(text);
        let letters: Vec<String> = found.iter().map(|word| word.letters.iter().collect()).collect();
        assert_eq!(letters, ["cafe", "deja", "vu", "2026"]);
        let shown: Vec<_> = found.iter().map(|word| &text[word.range.clone()]).collect();
        assert_eq!(shown, ["Café", "Déjà", "Vu", "2026"]);
        assert_eq!(&text[found[0].range(3, 4)], "é");
    }

    #[test]
    fn accents_apart_from_their_letters_fold_too() {
        let found = words("Cafe\u{301} ＧｉｔＨｕｂ が");
        let letters: Vec<String> = found.iter().map(|word| word.letters.iter().collect()).collect();
        assert_eq!(letters, ["cafe", "github", "が"]);
    }

    #[test]
    fn parts_of_camel_case_and_digits() {
        let text = "GitHub HTML5Parser iPhone";
        let found = words(text);
        let parts: Vec<_> = found.iter().map(|word| word.parts.clone()).collect();
        assert_eq!(parts, [vec![3], vec![4, 5], vec![1]]);
        assert_eq!(&text[found[0].range(3, 6)], "Hub");
    }

    #[test]
    fn terms_of_text() {
        let found = terms("The Borrow-Checker's rules\nSÜSS");
        assert_eq!(found, ["the", "borrow", "checker", "s", "rules", "suss"]);
    }
}
