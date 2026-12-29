//! The text of the pages in a profile's tabs, split into passages of about a paragraph and indexed
//! by word. Search scores passages with BM25, expanding each word of the query to the indexed words
//! it's a start or likely typo of.

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

use super::{
    matching::{self, Letters, Word},
    search::{PageCandidate, Query, Token},
};

/// Lines (the page's blocks) are gathered into passages of about this many words; longer lines are
/// split.
const WORDS_PER_PASSAGE: usize = 100;
const RESULTS: usize = 20;

/// BM25's, at their usual values: how soon more of the same word stops counting, and how much a
/// passage's length does.
const K1: f64 = 1.2;
const B: f64 = 0.75;

/// How much a word of the query counts when it matched an indexed word by its start (while being
/// typed, or as a crude stem), or with typos.
mod weight {
    pub const EXACT: f64 = 1.;
    pub const OPEN_PREFIX: f64 = 0.9;
    pub const PREFIX: f64 = 0.7;
    pub const UNSPACED: f64 = 0.8;
    pub const ONE_TYPO: f64 = 0.65;
    pub const TWO_TYPOS: f64 = 0.5;
    /// A word of the query that also matched the tab's name.
    pub const OPTIONAL: f64 = 0.5;
    /// Times the share of the query's pairs of words that are side by side in the passage.
    pub const PHRASE: f64 = 0.3;
    /// Times how well the tab's name matched.
    pub const NAME: f64 = 0.5;
}

/// The most words that one of the query's expands to.
const PREFIXES: usize = 32;
const TYPOS: usize = 16;
const UNSPACED: usize = 32;
/// A word of the query is only taken for a typo if the pages have it, or words it starts, in fewer
/// passages than this: most words that look like typos of others aren't.
const TYPO_GATE: u32 = 3;

const SNIPPET_WORDS: usize = 28;
/// Shown before the first match.
const SNIPPET_LEAD: usize = 4;

/// A tab whose page has the query's words, in one passage.
#[derive(Clone, Debug)]
pub struct PageMatch {
    pub tab: i32,
    score: f64,
    /// The words around the match, on one line.
    pub snippet: String,
    pub ranges: Vec<Range<usize>>,
    /// Text from the passage that finds the match in the page, and likely only it.
    pub find: String,
}

type Term = usize;

struct Posting {
    passage: usize,
    count: u32,
}

#[derive(Default)]
struct Page {
    /// Lines separated by "\n", other whitespace collapsed to one space.
    passages: Vec<String>,
    /// In words.
    lengths: Vec<usize>,
    postings: HashMap<Term, Vec<Posting>>,
}

#[derive(Default)]
pub struct Pages {
    pages: HashMap<i32, Page>,
    terms: Vec<Letters>,
    ids: HashMap<String, Term>,
    /// For each term, how many passages have it: none, for terms that are gone.
    frequency: Vec<u32>,
    by_first: HashMap<char, Vec<Term>>,
    unspaced: Vec<Term>,
    passage_count: usize,
    total_length: usize,
}

/// Terms a word of the query could mean, each weighted for how sure that is.
type Expanded = HashMap<Term, f64>;

impl Pages {
    pub fn set_text(&mut self, tab: i32, text: &str) {
        self.remove(tab);
        let mut page = Page::default();
        for passage in passages(text) {
            let terms = matching::terms(&passage);
            if terms.is_empty() {
                continue;
            }
            page.lengths.push(terms.len());
            let mut counts: HashMap<Term, u32> = HashMap::new();
            for term in terms {
                *counts.entry(self.term(term)).or_default() += 1;
            }
            for (term, count) in counts {
                let posting = Posting { passage: page.passages.len(), count };
                page.postings.entry(term).or_default().push(posting);
                self.frequency[term] += 1;
            }
            page.passages.push(passage);
        }
        if !page.passages.is_empty() {
            self.passage_count += page.passages.len();
            self.total_length += page.lengths.iter().sum::<usize>();
            self.pages.insert(tab, page);
        }
    }

    /// Forgets the text of tabs that are gone.
    pub fn keep(&mut self, tabs: &HashSet<i32>) {
        let gone: Vec<i32> = self.pages.keys().filter(|tab| !tabs.contains(tab)).copied().collect();
        gone.into_iter().for_each(|tab| self.remove(tab));
    }

    fn remove(&mut self, tab: i32) {
        let Some(page) = self.pages.remove(&tab) else {
            return;
        };
        for (term, postings) in page.postings {
            self.frequency[term] -= postings.len() as u32;
        }
        self.passage_count -= page.passages.len();
        self.total_length -= page.lengths.iter().sum::<usize>();
        // Words of pages long gone would otherwise pile up.
        let live = || self.frequency.iter().filter(|frequency| **frequency > 0).count();
        if self.terms.len() > 50_000 && self.terms.len() > 50_000 + 2 * live() {
            self.renumber();
        }
    }

    fn term(&mut self, term: String) -> Term {
        if let Some(id) = self.ids.get(&term) {
            return *id;
        }
        let id = self.terms.len();
        let letters: Letters = term.chars().collect();
        self.by_first.entry(letters[0]).or_default().push(id);
        if letters.iter().any(|c| matching::is_unspaced(*c)) {
            self.unspaced.push(id);
        }
        self.terms.push(letters);
        self.frequency.push(0);
        self.ids.insert(term, id);
        id
    }

    /// Leaves only the terms still in some page.
    fn renumber(&mut self) {
        let (terms, frequency) =
            (std::mem::take(&mut self.terms), std::mem::take(&mut self.frequency));
        self.ids.clear();
        self.by_first.clear();
        self.unspaced.clear();
        let mut renumbered = HashMap::new();
        for (old, letters) in terms.into_iter().enumerate().filter(|(old, _)| frequency[*old] > 0) {
            let new = self.term(letters.into_iter().collect());
            self.frequency[new] = frequency[old];
            renumbered.insert(old, new);
        }
        for page in self.pages.values_mut() {
            let postings = std::mem::take(&mut page.postings).into_iter();
            page.postings = postings.map(|(term, list)| (renumbered[&term], list)).collect();
        }
    }

    /// The tabs among `candidates` whose pages have, in one passage, the query's words each needs,
    /// best first.
    pub fn search(&self, query: &Query, candidates: &[PageCandidate]) -> Vec<PageMatch> {
        if self.passage_count == 0 {
            return vec![];
        }
        let expansions: Vec<Expanded> =
            query.tokens.iter().map(|token| self.expand(token)).collect();
        let mut matches: Vec<PageMatch> = candidates
            .iter()
            .filter_map(|candidate| self.search_page(candidate, &expansions))
            .collect();
        matches.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.tab.cmp(&b.tab)));
        matches.truncate(RESULTS);
        matches
    }

    fn search_page(&self, candidate: &PageCandidate, expansions: &[Expanded]) -> Option<PageMatch> {
        let page = self.pages.get(&candidate.tab)?;
        let mut required = candidate.required.iter();
        let mut scores = self.score_passages(&expansions[*required.next()?], page);
        for token in required {
            let more = self.score_passages(&expansions[*token], page);
            scores.retain(|passage, score| {
                more.get(passage).inspect(|more| *score += **more).is_some()
            });
        }
        for token in &candidate.optional {
            for (passage, score) in self.score_passages(&expansions[*token], page) {
                if let Some(total) = scores.get_mut(&passage) {
                    *total += weight::OPTIONAL * score;
                }
            }
        }
        // The best few by words alone, then which has them side by side.
        let mut best: Vec<(usize, f64)> = scores.into_iter().collect();
        best.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let laid_out = best.into_iter().take(3).map(|(passage, score)| {
            let text = &page.passages[passage];
            let snippet = self.lay_out(text, expansions, &candidate.required);
            (score * (1. + weight::PHRASE * snippet.phrase_share), text, snippet)
        });
        let (score, text, snippet) = laid_out.rev().max_by(|a, b| a.0.total_cmp(&b.0))?;
        Some(PageMatch {
            tab: candidate.tab,
            score: score * (1. + weight::NAME * candidate.name_score.min(1.)),
            find: find_text(&snippet, page, text),
            snippet: snippet.text,
            ranges: snippet.ranges,
        })
    }

    /// Each passage with one of the terms, scored for the best of them.
    fn score_passages(&self, expansion: &Expanded, page: &Page) -> HashMap<usize, f64> {
        let average = self.total_length as f64 / self.passage_count as f64;
        let mut scores: HashMap<usize, f64> = HashMap::new();
        for (term, weight) in expansion {
            let frequency = f64::from(self.frequency[*term]);
            let rarity =
                (1. + (self.passage_count as f64 - frequency + 0.5) / (frequency + 0.5)).ln();
            for posting in page.postings.get(term).into_iter().flatten() {
                let count = f64::from(posting.count);
                let length = page.lengths[posting.passage] as f64;
                let saturated = count * (K1 + 1.) / (count + K1 * (1. - B + B * length / average));
                let score = scores.entry(posting.passage).or_default();
                *score = score.max(weight * rarity * saturated);
            }
        }
        scores
    }

    fn expand(&self, token: &Token) -> Expanded {
        let query = &token.letters[..];
        let is_live = |term: &Term| self.frequency[*term] > 0;
        let mut weights = Expanded::new();
        let mut add = |term: Term, weight: f64| {
            let known = weights.entry(term).or_default();
            *known = known.max(weight);
        };
        let exact = self.ids.get(&query.iter().collect::<String>()).copied().filter(is_live);
        if let Some(term) = exact {
            add(term, weight::EXACT);
        }
        if query.len() < 2 {
            return weights;
        }
        if token.is_unspaced {
            let has = |term: &&Term| {
                is_live(term) && matching::find(query, &self.terms[**term]).is_some()
            };
            for term in self.unspaced.iter().filter(has).take(UNSPACED) {
                add(*term, weight::UNSPACED);
            }
        }
        let starting = |c: &char| self.by_first.get(c).map_or(&[][..], Vec::as_slice);
        let bucket = starting(&query[0]);
        let is_longer = |term: &&Term| {
            let letters = &self.terms[**term];
            is_live(term) && letters.len() > query.len() && letters.starts_with(query)
        };
        let mut longer: Vec<Term> = bucket.iter().filter(is_longer).copied().collect();
        longer.sort_by_key(|term| std::cmp::Reverse(self.frequency[*term]));
        for term in longer.into_iter().take(PREFIXES) {
            add(term, if token.is_open { weight::OPEN_PREFIX } else { weight::PREFIX });
        }
        let limit = matching::typo_limit(query.len());
        let known: u32 = weights.keys().map(|term| self.frequency[*term]).sum();
        if limit > 0 && known < TYPO_GATE {
            let swapped = if query[1] == query[0] { &[][..] } else { starting(&query[1]) };
            let mut typos: Vec<(usize, Term)> = vec![];
            for term in bucket.iter().chain(swapped).copied().filter(is_live) {
                let letters = &self.terms[term][..];
                if (token.is_open || letters.len().abs_diff(query.len()) <= limit)
                    && matching::could_be_typo(query, letters)
                    && let Some(distance) =
                        matching::edit_distance(query, letters, limit, token.is_open)
                    && distance > 0
                {
                    typos.push((distance, term));
                }
            }
            typos.sort_by_key(|(distance, term)| {
                (*distance, std::cmp::Reverse(self.frequency[*term]))
            });
            for (distance, term) in typos.into_iter().take(TYPOS) {
                let weight = if distance <= 1 { weight::ONE_TYPO } else { weight::TWO_TYPOS };
                let known = weights.entry(term).or_default();
                *known = known.max(weight);
            }
        }
        weights
    }

    /// Which of the passage's words match the query, and the snippet around the most of them.
    fn lay_out(&self, passage: &str, expansions: &[Expanded], required: &[usize]) -> Snippet {
        let words = matching::words(passage);
        let tokens: Vec<Option<usize>> = words
            .iter()
            .map(|word| {
                let term = self.ids.get(&word.letters.iter().collect::<String>())?;
                expansions.iter().position(|expansion| expansion.contains_key(term))
            })
            .collect();
        let pairs: HashSet<usize> = tokens
            .windows(2)
            .filter_map(|pair| match pair {
                [Some(a), Some(b)] if *b == a + 1 => Some(*a),
                _ => None,
            })
            .collect();
        let phrase_share = match expansions.len() {
            ..2 => 0.,
            count => pairs.len() as f64 / (count - 1) as f64,
        };

        // The words with the most of the query's, earliest first. They start a few before the
        // first match, or where its line does.
        let starts_line = |at: usize| at == 0 || is_line_break(passage, &words, at - 1);
        let (mut start, mut most) = (0, None);
        for position in (0..words.len()).filter(|at| tokens[*at].is_some()) {
            let mut from = position;
            while !starts_line(from) && position - from < SNIPPET_LEAD {
                from -= 1;
            }
            let shown = &tokens[from..(from + SNIPPET_WORDS).min(tokens.len())];
            let covered: HashSet<usize> = shown.iter().flatten().copied().collect();
            let needed = required.iter().filter(|token| covered.contains(token)).count();
            if Some((needed, covered.len())) > most {
                (start, most) = (from, Some((needed, covered.len())));
            }
        }
        let window = start..(start + SNIPPET_WORDS).min(words.len());
        let (text, ranges) = snippet(passage, &words, &tokens, window.clone());
        Snippet { words, tokens, phrase_share, text, ranges, window }
    }
}

struct Snippet {
    /// The passage's, and for each, the word of the query it matches.
    words: Vec<Word>,
    tokens: Vec<Option<usize>>,
    /// Of the query's pairs of neighboring words, the share side by side in the passage.
    phrase_share: f64,
    text: String,
    ranges: Vec<Range<usize>>,
    /// The words it shows.
    window: Range<usize>,
}

/// Whether word `at` ends its line.
fn is_line_break(passage: &str, words: &[Word], at: usize) -> bool {
    passage[words[at].range.end..words[at + 1].range.start].contains('\n')
}

/// The window's words and what's between them, with line breaks as dots.
fn snippet(
    passage: &str,
    words: &[Word],
    tokens: &[Option<usize>],
    window: Range<usize>,
) -> (String, Vec<Range<usize>>) {
    let (Some(first), Some(last)) = (words.get(window.start), words.get(window.end - 1)) else {
        return (passage.into(), vec![]);
    };
    let mut text = String::from(if window.start == 0 { "" } else { "…" });
    let mut ranges = vec![];
    // Punctuation just before the first word, like "#" or "(".
    let before = &passage[..first.range.start];
    text += &before[before.trim_end_matches(|c: char| !c.is_whitespace()).len()..];
    for at in window.clone() {
        if at > window.start {
            let gap = &passage[words[at - 1].range.end..words[at].range.start];
            match gap.split_once('\n') {
                Some((before, _)) => text.extend([before, " · "]),
                None => text += gap,
            }
        }
        let start = text.len();
        text += &passage[words[at].range.clone()];
        if tokens[at].is_some() {
            ranges.push(start..text.len());
        }
    }
    // Punctuation just after the last.
    let end = words.get(window.end).map_or(passage.len(), |next| next.range.start);
    text.extend(passage[last.range.end..end].chars().take_while(|c| !c.is_whitespace()));
    if window.end < words.len() {
        text += "…";
    }
    (text, ranges)
}

/// Text that find in page will find the match by: the run of matched words in the snippet with the
/// most of the query's, with words around it added (on the same line) until nothing else on the
/// page has it.
fn find_text(snippet: &Snippet, page: &Page, passage: &str) -> String {
    let Snippet { words, tokens, window, .. } = snippet;
    let is_break = |at: usize| is_line_break(passage, words, at);
    let mut best: Option<(Range<usize>, usize)> = None;
    let mut run: Option<(Range<usize>, HashSet<usize>)> = None;
    for at in window.clone() {
        let Some(token) = tokens[at] else {
            run = None;
            continue;
        };
        let (range, covered) = match run.take() {
            Some((range, mut covered)) if !is_break(at - 1) => {
                covered.insert(token);
                (range.start..at + 1, covered)
            }
            _ => (at..at + 1, HashSet::from([token])),
        };
        if best.as_ref().is_none_or(|(_, most)| covered.len() > *most) {
            best = Some((range.clone(), covered.len()));
        }
        run = Some((range, covered));
    }
    let Some((Range { mut start, mut end }, _)) = best else {
        return String::new();
    };
    let mut grows_right = true;
    for _ in 0..8 {
        if !is_ambiguous(&passage[words[start].range.start..words[end - 1].range.end], page) {
            break;
        }
        let can_grow_right = end < words.len() && !is_break(end - 1);
        let can_grow_left = start > 0 && !is_break(start - 1);
        if can_grow_right && (grows_right || !can_grow_left) {
            end += 1;
        } else if can_grow_left {
            start -= 1;
        } else {
            break;
        }
        grows_right = !grows_right;
    }
    passage[words[start].range.start..words[end - 1].range.end].into()
}

fn is_ambiguous(phrase: &str, page: &Page) -> bool {
    let phrase = matching::fold(phrase);
    let mut count = 0;
    page.passages.iter().any(|passage| {
        count += matching::fold(passage).matches(&phrase).take(2).count();
        count > 1
    })
}

/// `text` is a page's inner text, a line per block.
fn passages(text: &str) -> Vec<String> {
    let mut passages = vec![];
    let (mut lines, mut line_words): (Vec<String>, usize) = (vec![], 0);
    let is_newline = |c| matches!(c, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
    for line in text.split(is_newline) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let count = words.iter().filter(|word| word.chars().any(matching::is_word)).count();
        if count == 0 {
            continue;
        }
        let is_long = count > WORDS_PER_PASSAGE * 3 / 2;
        if (is_long || line_words + count > WORDS_PER_PASSAGE) && !lines.is_empty() {
            passages.push(std::mem::take(&mut lines).join("\n"));
            line_words = 0;
        }
        if is_long {
            passages.extend(words.chunks(WORDS_PER_PASSAGE).map(|words| words.join(" ")));
        } else {
            lines.push(words.join(" "));
            line_words += count;
        }
    }
    if !lines.is_empty() {
        passages.push(lines.join("\n"));
    }
    passages
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUST_BOOK: &str = "\
References and Borrowing
The issue with the tuple code is that we have to return the String to the calling function so we can still use it after the call.
Instead, we can provide a reference to the String value. A reference is like a pointer in that it's an address we can follow to access the data.
Mutable references have one big restriction: if you have a mutable reference to a value, you can have no other references to that value.
The borrow checker rejects this code because s is still mutably borrowed when the second reference is made.";
    const RECIPE: &str = "\
Weeknight shoyu ramen
Ingredients
Chicken stock, soy sauce, mirin, kombu, dried shiitake, fresh ramen noodles, soft-boiled eggs, scallions.
Method
Cook the noodles for 90 seconds, then assemble in warm bowls.";
    const NEWS: &str = "\
Top stories
City council approves the new waterfront transit line
Markets close higher as chipmakers rally on strong earnings";

    fn store(texts: &[&str]) -> Pages {
        let mut pages = Pages::default();
        for (tab, text) in (1..).zip(texts) {
            pages.set_text(tab, text);
        }
        pages
    }

    /// Every tab, needing all of the query's words.
    fn search(pages: &Pages, query: &str) -> Vec<PageMatch> {
        let query = Query::new(query);
        let candidates = [1, 2, 3].map(|tab| PageCandidate {
            tab,
            required: (0..query.tokens.len()).collect(),
            optional: vec![],
            name_score: 0.,
            title: vec![],
            subtitle: vec![],
        });
        pages.search(&query, &candidates)
    }

    fn tabs(pages: &Pages, query: &str) -> Vec<i32> {
        search(pages, query).iter().map(|found| found.tab).collect()
    }

    fn highlighted(found: &PageMatch) -> Vec<&str> {
        found.ranges.iter().map(|range| &found.snippet[range.clone()]).collect()
    }

    #[test]
    fn passages_gather_lines_and_split_long_ones() {
        let long = vec!["word"; 400].join(" ");
        let found = passages(&format!("Title\n\n  Short   line  \n•\n{long}\nAfter"));
        assert_eq!(found.first().map(String::as_str), Some("Title\nShort line"));
        assert_eq!(found.len(), 2 + 4);
        assert_eq!(found.last().map(String::as_str), Some("After"));
    }

    #[test]
    fn finds_words_together_in_a_passage() {
        let pages = store(&[RUST_BOOK, RECIPE, NEWS]);
        let found = search(&pages, "borrow checker");
        assert_eq!(found.iter().map(|found| found.tab).collect::<Vec<_>>(), [1]);
        // Words the query's start too, as a crude stem.
        assert_eq!(highlighted(&found[0]), ["borrow", "checker", "borrowed"]);
        assert_eq!(found[0].find, "borrow checker");
    }

    #[test]
    fn forgives_typos_and_finishes_the_last_word() {
        let pages = store(&[RUST_BOOK, RECIPE, NEWS]);
        assert_eq!(tabs(&pages, "borow chekcer"), [1]);
        assert_eq!(tabs(&pages, "ramen nood"), [2]);
        assert!(highlighted(&search(&pages, "ramen nood")[0]).contains(&"noodles"));
    }

    #[test]
    fn typos_are_only_for_words_the_pages_dont_have() {
        let pages = store(&["Lease renewal due. Rent payment sent.", RECIPE, "Print this page."]);
        assert_eq!(tabs(&pages, "rmen"), [2]);
        assert_eq!(tabs(&pages, "prnt"), [3]);
        assert_eq!(tabs(&pages, "print"), [3]);
    }

    #[test]
    fn snippets_mark_line_breaks() {
        // From the start of the match's line, and on through the next ones.
        let found = search(&store(&[RUST_BOOK, RECIPE, NEWS]), "stock mirin");
        assert!(found[0].snippet.starts_with("…Chicken stock, soy sauce, mirin"), "{found:?}");
        assert!(found[0].snippet.contains("scallions. · Method · Cook"), "{found:?}");
    }

    #[test]
    fn words_must_share_a_passage() {
        let filler = vec!["lorem ipsum dolor"; 50].join(" ");
        let pages = store(&[&format!("borrow\n{filler}\n{filler}\nchecker")]);
        assert!(search(&pages, "borrow checker").is_empty());
    }

    #[test]
    fn find_text_grows_until_its_unique() {
        let pages = store(&["\
The borrow checker is strict.
Later, the borrow checker rejects code that mutates while borrowed."]);
        assert_eq!(search(&pages, "checker rejects")[0].find, "checker rejects");
        let found = search(&pages, "borrow checker");
        let unique = ["The borrow checker", "the borrow checker rejects", "borrow checker is"];
        assert!(unique.contains(&found[0].find.as_str()), "{found:?}");
    }

    #[test]
    fn forgets_tabs_that_are_gone() {
        let mut pages = store(&[RUST_BOOK, RECIPE, NEWS]);
        pages.keep(&HashSet::from([2, 3]));
        assert!(search(&pages, "borrow checker").is_empty());
        assert_eq!(tabs(&pages, "ramen"), [2]);
    }

    #[test]
    fn replacing_text_replaces_matches() {
        let mut pages = store(&[RUST_BOOK, RECIPE, NEWS]);
        pages.set_text(1, NEWS);
        assert!(search(&pages, "borrow").is_empty());
        assert_eq!(tabs(&pages, "waterfront"), [1, 3]);
    }

    #[test]
    fn words_of_pages_long_gone_dont_pile_up() {
        let mut pages = store(&[RUST_BOOK]);
        for round in 0..12 {
            let words: Vec<String> = (0..5000).map(|word| format!("w{round}x{word}")).collect();
            pages.set_text(2, &words.join(" "));
        }
        assert!(pages.terms.len() < 60_000, "{}", pages.terms.len());
        assert_eq!(tabs(&pages, "borrow checker"), [1]);
        assert_eq!(tabs(&pages, "w11x4999"), [2]);
    }
}
