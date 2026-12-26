//! Ranks what the palette lists: tabs and commands whose names (titles, URLs) match what's typed,
//! and which tabs to look for it in the text of. See .agents/PALETTE.md.

use std::{cmp::Ordering, collections::HashSet, ops::Range};

use super::{
    Command,
    matching::{self, Letters, Word},
};

/// How well a word of the query matches a word of a name, from 0 to 1.
mod quality {
    pub const EXACT: f64 = 1.;
    pub const PREFIX: f64 = 0.9;
    /// The start of a camel case part: "hub" in GitHub.
    pub const PART_PREFIX: f64 = 0.8;
    /// Inside a word of a script without spaces.
    pub const UNSPACED: f64 = 0.8;
    /// The starts of consecutive words or parts: "nyt", "gh".
    pub const INITIALS: f64 = 0.75;
    pub const ONE_TYPO: f64 = 0.65;
    pub const TWO_TYPOS: f64 = 0.5;
    pub const INSIDE: f64 = 0.4;

    /// A name matches strongly when every word of the query matches at least this well somewhere.
    pub const STRONG: f64 = INITIALS;
    /// Commands aren't listed for anything weaker: a few letters inside a word don't mean one.
    pub const COMMAND: f64 = TWO_TYPOS;
}

mod bonus {
    /// The first word of the query starts a title or site.
    pub const LEADING: f64 = 0.1;
    /// The query's words are in the name's order, next to each other, or apart.
    pub const PHRASE: f64 = 0.1;
    pub const ORDER: f64 = 0.05;
    /// Times the share of a title's words that match: "Print" is a better match for "print" than
    /// "Print CSS - MDN".
    pub const COVERAGE: f64 = 0.1;
    /// Most for a tab used just now, halving every `HALF_LIFE` seconds.
    pub const RECENCY: f64 = 0.05;
    pub const HALF_LIFE: f64 = 6. * 3600.;
    /// For commands, which have no recency.
    pub const COMMAND: f64 = 0.03;
    /// The tab the user is on, which they rarely want to switch to.
    pub const CURRENT_TAB: f64 = -0.05;
    /// For a closed window or earlier session, below a tab that's open.
    pub const RESTORABLE: f64 = -0.1;
}

/// What the user typed, as words to match.
#[derive(Clone, Default)]
pub struct Query {
    pub tokens: Vec<Token>,
}

#[derive(Clone)]
pub struct Token {
    pub letters: Letters,
    /// The last word, still being typed (no space after it yet), so it's matched as the start of a
    /// word, typos and all.
    pub is_open: bool,
    /// Written in a script without spaces between words, so it can be inside a word of text.
    pub is_unspaced: bool,
}

impl Query {
    pub fn new(text: &str) -> Self {
        let words = matching::words(text);
        let ends_in_word = text.chars().next_back().is_some_and(matching::is_word);
        let last = words.len().saturating_sub(1);
        let tokens = words.into_iter().enumerate().map(|(index, word)| Token {
            is_open: ends_in_word && index == last,
            is_unspaced: word.letters.iter().any(|c| matching::is_unspaced(*c)),
            letters: word.letters,
        });
        Self { tokens: tokens.collect() }
    }

    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    /// Whether there's enough of it to look for in pages' text, where a letter or two starts too
    /// many words to mean anything.
    pub fn searches_pages(&self) -> bool {
        self.tokens.iter().map(|token| token.letters.len()).sum::<usize>() >= 3
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Title,
    Subtitle,
    /// Matched, but not shown, like a command's other names.
    Hidden,
}

/// Text to match a query against, like a tab's title or a part of its URL.
#[derive(Clone)]
struct Field {
    words: Vec<Word>,
    /// How much a match here counts, from 0 to 1.
    weight: f64,
    target: Target,
    /// A match on its first word counts extra: it starts the item's name (a title, a site).
    is_leading: bool,
}

/// The names of something in the palette, split up for matching.
#[derive(Clone)]
pub struct Candidate {
    fields: Vec<Field>,
}

impl Candidate {
    fn title(title: &str) -> Field {
        let words = matching::words(title);
        Field { words, weight: 1., target: Target::Title, is_leading: true }
    }

    fn aliases(aliases: &[&str]) -> impl Iterator<Item = Field> {
        aliases.iter().map(|alias| Field {
            words: matching::words(alias),
            weight: 0.85,
            target: Target::Hidden,
            is_leading: true,
        })
    }

    /// With other words that find it too.
    pub fn page(title: &str, url: &str, aliases: &[&str]) -> Self {
        let fields = [Self::title(title)].into_iter().chain(url_fields(url));
        Self { fields: fields.chain(Self::aliases(aliases)).collect() }
    }

    pub fn command(title: &str, aliases: &[&str]) -> Self {
        Self { fields: [Self::title(title)].into_iter().chain(Self::aliases(aliases)).collect() }
    }

    /// Found only by what it is.
    pub fn unnamed(aliases: &[&str]) -> Self {
        Self { fields: Self::aliases(aliases).collect() }
    }
}

/// A URL as it's shown (no https://, a Unicode host): its scheme, if shown, its host, and its path.
/// The host's "www." and top level domain count for little, and the query and fragment for nothing.
fn url_fields(url: &str) -> Vec<Field> {
    let words = |range: Range<usize>| -> Vec<Word> {
        let start = range.start;
        matching::words(&url[range]).into_iter().map(|word| word.moved(start)).collect()
    };
    let field =
        |words, weight, is_leading| Field { words, weight, target: Target::Subtitle, is_leading };
    let mut fields = vec![];
    let mut host_start = 0;
    if let Some(end) = url.find("://") {
        fields.push(field(words(0..end), 0.5, false));
        host_start = end + 3;
    }
    let host_end = url[host_start..].find('/').map_or(url.len(), |at| host_start + at);
    let mut host = words(host_start..host_end);
    if host.first().is_some_and(|word| word.letters == ['w', 'w', 'w']) {
        host.remove(0);
    }
    let is_domain = |word: &Word| !word.letters.iter().any(|c| c.is_numeric());
    if host.len() > 1 && host.last().is_some_and(is_domain) {
        fields.push(field(vec![host.pop().expect("there's one")], 0.3, false));
    }
    fields.push(field(host, 0.9, true));
    let path_end = url[host_end..].find(['?', '#']).map_or(url.len(), |at| host_end + at);
    fields.push(field(words(host_end..path_end), 0.6, false));
    fields
}

#[derive(Clone, Debug, PartialEq)]
pub enum Id {
    Tab(i32),
    Command(Command),
    /// A closed window or earlier session, by one of its pages, or by what it is.
    Restorable(String, Option<usize>),
}

pub struct Entry<'a> {
    pub id: Id,
    pub candidate: &'a Candidate,
    /// In seconds. None for commands; when a restorable closed or ended.
    pub last_active: Option<f64>,
    pub is_current: bool,
}

impl Entry<'_> {
    /// Matched like a tab, by any word of its name.
    fn is_page(&self) -> bool {
        matches!(self.id, Id::Tab(_) | Id::Restorable(_, Some(_)))
    }
}

/// Where a name matched, for highlighting.
pub type Ranges = Vec<Range<usize>>;

#[derive(Debug)]
pub struct Found {
    pub id: Id,
    is_strong: bool,
    score: f64,
    last_active: f64,
    pub title: Ranges,
    pub subtitle: Ranges,
}

/// A tab that matched some of the query's words by name, or none: it's listed if the rest are in
/// the text of its page.
#[derive(Clone, Debug)]
pub struct PageCandidate {
    pub tab: i32,
    /// The query's words that must be in one passage of the page.
    pub required: Vec<usize>,
    /// Those that matched the tab's name, which count for less there.
    pub optional: Vec<usize>,
    /// How well the name matched, from 0 to 1.
    pub name_score: f64,
    pub title: Ranges,
    pub subtitle: Ranges,
}

/// Entries whose names match, best first, and the tabs to look for the rest in. With nothing typed,
/// every tab: the current one, then the most recently used.
pub fn rank(query: &Query, entries: &[Entry], now: f64) -> (Vec<Found>, Vec<PageCandidate>) {
    let newest_first = |a: f64, b: f64| b.total_cmp(&a);
    if query.is_empty() {
        let mut tabs: Vec<_> =
            entries.iter().filter(|entry| matches!(entry.id, Id::Tab(_))).collect();
        let used = |entry: &Entry| entry.last_active.unwrap_or(f64::MIN);
        tabs.sort_by(|a, b| b.is_current.cmp(&a.is_current).then(newest_first(used(a), used(b))));
        let found = tabs.into_iter().map(|entry| Found {
            id: entry.id.clone(),
            is_strong: true,
            score: 0.,
            last_active: used(entry),
            title: vec![],
            subtitle: vec![],
        });
        return (found.collect(), vec![]);
    }
    let (mut ranked, mut pages) = (vec![], vec![]);
    for entry in entries {
        let found = match_name(query, entry.candidate);
        // A page matches by any word of its name; other names (a command's, a page's aliases)
        // need more than a few letters inside a word.
        let is_enough = |hit: &Hit| {
            let is_hidden = entry.candidate.fields[hit.field].target == Target::Hidden;
            (entry.is_page() && !is_hidden) || hit.quality >= quality::COMMAND
        };
        if found.hits.iter().all(|hit| hit.as_ref().is_some_and(is_enough)) {
            let mut score = found.score;
            if let Some(used) = entry.last_active {
                score += bonus::RECENCY * 0.5_f64.powf((now - used).max(0.) / bonus::HALF_LIFE);
            }
            score += match entry.id {
                Id::Tab(_) if entry.is_current => bonus::CURRENT_TAB,
                Id::Tab(_) => 0.,
                Id::Command(_) => bonus::COMMAND,
                Id::Restorable(..) => bonus::RESTORABLE,
            };
            ranked.push(Found {
                id: entry.id.clone(),
                is_strong: found.is_strong,
                score,
                last_active: entry.last_active.unwrap_or(f64::MIN),
                title: found.title,
                subtitle: found.subtitle,
            });
        } else if let Id::Tab(tab) = entry.id
            && query.searches_pages()
        {
            let (optional, required) =
                (0..query.tokens.len()).partition(|token| found.hits[*token].is_some());
            pages.push(PageCandidate {
                tab,
                required,
                optional,
                name_score: found.score,
                title: found.title,
                subtitle: found.subtitle,
            });
        }
    }
    ranked.sort_by(|a, b| {
        let strong: Ordering = b.is_strong.cmp(&a.is_strong);
        strong.then(b.score.total_cmp(&a.score)).then(newest_first(a.last_active, b.last_active))
    });
    (ranked, pages)
}

#[derive(Clone)]
struct Hit {
    quality: f64,
    /// `quality` times the field's weight.
    score: f64,
    field: usize,
    first_word: usize,
    last_word: usize,
    ranges: Ranges,
}

struct NameMatch {
    /// The best hit for each word of the query, if it has one.
    hits: Vec<Option<Hit>>,
    /// Whether each word of the query matches strongly somewhere, if not in its best hit.
    is_strong: bool,
    score: f64,
    title: Ranges,
    subtitle: Ranges,
}

/// Each word of the query on its own, wherever it matches best, plus bonuses for how they match
/// together.
fn match_name(query: &Query, candidate: &Candidate) -> NameMatch {
    let mut is_strong = true;
    let hits: Vec<Option<Hit>> = query
        .tokens
        .iter()
        .map(|token| {
            let fields = 0..candidate.fields.len();
            let all: Vec<_> =
                fields.filter_map(|field| best_hit(token, candidate, field)).collect();
            is_strong &= all.iter().any(|hit| hit.quality >= quality::STRONG);
            // The first of equals.
            all.into_iter().rev().max_by(|a, b| a.score.total_cmp(&b.score))
        })
        .collect();
    let found: Vec<&Hit> = hits.iter().flatten().collect();
    let mut score = found.iter().map(|hit| hit.score).sum::<f64>() / hits.len().max(1) as f64;
    if let Some(Some(first)) = hits.first()
        && first.first_word == 0
        && candidate.fields[first.field].is_leading
    {
        score += bonus::LEADING;
    }
    if found.len() > 1
        && found.len() == hits.len()
        && found.iter().all(|hit| hit.field == found[0].field)
    {
        let mut pairs = found.iter().zip(&found[1..]);
        if pairs.clone().all(|(a, b)| b.first_word == a.last_word + 1) {
            score += bonus::PHRASE;
        } else if pairs.all(|(a, b)| b.first_word > a.last_word) {
            score += bonus::ORDER;
        }
    }
    if let Some(title) = candidate.fields.first()
        && !title.words.is_empty()
    {
        let in_title = found.iter().filter(|hit| hit.field == 0);
        let covered: HashSet<usize> =
            in_title.flat_map(|hit| hit.first_word..=hit.last_word).collect();
        score += bonus::COVERAGE * covered.len() as f64 / title.words.len() as f64;
    }
    let ranges = |target| {
        let hits = found.iter().filter(|hit| candidate.fields[hit.field].target == target);
        let mut ranges: Ranges = hits.flat_map(|hit| hit.ranges.clone()).collect();
        ranges.sort_by_key(|range| range.start);
        ranges
    };
    let (title, subtitle) = (ranges(Target::Title), ranges(Target::Subtitle));
    NameMatch { is_strong, score, title, subtitle, hits }
}

/// The best match for `token` in one of the fields, if any.
fn best_hit(token: &Token, candidate: &Candidate, index: usize) -> Option<Hit> {
    let field = &candidate.fields[index];
    let query = &token.letters[..];
    let mut best: Option<Hit> = None;
    let mut consider = |quality: f64, first_word, last_word, ranges| {
        let score = quality * field.weight;
        if score > best.as_ref().map_or(0., |best| best.score) {
            best = Some(Hit { quality, score, field: index, first_word, last_word, ranges });
        }
    };
    for (at, word) in field.words.iter().enumerate() {
        let letters = &word.letters[..];
        if letters == query {
            consider(quality::EXACT, at, at, vec![word.range.clone()]);
            continue;
        }
        if letters.starts_with(query) {
            consider(quality::PREFIX, at, at, vec![word.range(0, query.len())]);
            continue;
        }
        if let Some(part) = word.parts.iter().find(|part| letters[**part..].starts_with(query)) {
            consider(quality::PART_PREFIX, at, at, vec![word.range(*part, part + query.len())]);
            continue;
        }
        if (token.is_unspaced || query.len() >= 3)
            && let Some(start) = matching::find(query, letters)
        {
            let quality = if token.is_unspaced { quality::UNSPACED } else { quality::INSIDE };
            consider(quality, at, at, vec![word.range(start, start + query.len())]);
        }
        let limit = matching::typo_limit(query.len());
        if limit > 0
            && matching::could_be_typo(query, letters)
            && let Some(distance) = matching::edit_distance(query, letters, limit, token.is_open)
        {
            let quality = if distance <= 1 { quality::ONE_TYPO } else { quality::TWO_TYPOS };
            consider(quality, at, at, vec![word.range.clone()]);
        }
    }
    let is_weak = best.as_ref().is_none_or(|best| best.quality < quality::INITIALS);
    if query.len() >= 2
        && is_weak
        && let Some((first, last, ranges)) = initials(query, field)
    {
        let score = quality::INITIALS * field.weight;
        if score > best.as_ref().map_or(0., |best| best.score) {
            let quality = quality::INITIALS;
            best = Some(Hit {
                quality,
                score,
                field: index,
                first_word: first,
                last_word: last,
                ranges,
            });
        }
    }
    best
}

/// `query` split across the starts of two or more consecutive words or camel case parts: "nyt" for
/// New York Times, "gh" for GitHub, "newyork". With the first and last of the words.
fn initials(query: &[char], field: &Field) -> Option<(usize, usize, Ranges)> {
    struct Part {
        word: usize,
        range: Range<usize>,
    }
    /// The part, and how many of its letters. Longest first, so "nytim" highlights all of "Tim".
    fn fill(
        query: &[char],
        parts: &[Part],
        field: &Field,
        part: usize,
        pieces: &mut Vec<(usize, usize)>,
    ) -> bool {
        if query.is_empty() {
            return pieces.len() >= 2;
        }
        let Some(Part { word, range }) = parts.get(part) else {
            return false;
        };
        let letters = &field.words[*word].letters[range.clone()];
        let common = letters.iter().zip(query).take_while(|(a, b)| a == b).count();
        (1..=common).rev().any(|length| {
            pieces.push((part, length));
            let fits = fill(&query[length..], parts, field, part + 1, pieces);
            if !fits {
                pieces.pop();
            }
            fits
        })
    }
    if query.len() > 24 {
        return None;
    }
    let mut parts = vec![];
    for (index, word) in field.words.iter().enumerate() {
        let ends = word.parts.iter().copied().chain([word.letters.len()]);
        for (start, end) in [0].into_iter().chain(word.parts.iter().copied()).zip(ends) {
            parts.push(Part { word: index, range: start..end });
        }
    }
    let mut pieces = vec![];
    (0..parts.len()).find(|start| fill(query, &parts, field, *start, &mut pieces))?;
    let ranges = pieces.iter().map(|(part, length)| {
        let Part { word, range } = &parts[*part];
        field.words[*word].range(range.start, range.start + length)
    });
    let (first, last) = (pieces.first()?.0, pieces.last()?.0);
    Some((parts[first].word, parts[last].word, ranges.collect()))
}

/// Queries and what should come first for them, against a realistic set of tabs. Add a case
/// whenever the ranking gets one wrong.
#[cfg(test)]
mod tests {
    use super::*;

    const NOW: f64 = 800_000_000.;
    const CURRENT: i32 = 6;
    /// Titles, URLs, and how many minutes ago each was used. The first is tab 1.
    const TABS: [(&str, &str, f64); 11] = [
        ("GitHub", "github.com", 30.),
        (
            "rust-lang/rust: Empowering everyone to build reliable software",
            "github.com/rust-lang/rust",
            5.,
        ),
        ("The New York Times - Breaking News", "nytimes.com", 120.),
        ("Print CSS - MDN Web Docs", "developer.mozilla.org/en-US/docs/Web/CSS/Paged_Media", 1.),
        (
            "References and Borrowing - The Rust Programming Language",
            "doc.rust-lang.org/book/ch04-02-references-and-borrowing.html",
            60.,
        ),
        ("Inbox (3) - Gmail", "mail.google.com/mail/u/0/#inbox", 10.),
        ("Pull requests · fiber/fiber", "github.com/fiber/fiber/pulls", 15.),
        ("YouTube", "youtube.com", 300.),
        ("Settings", "chrome://settings", 600.),
        ("Café Déjà Vu — Menu", "cafedejavu.example/menu", 240.),
        ("日本語のページ", "example.jp/nihongo", 100.),
    ];
    const WINDOW: &str = "window:1";

    fn rank_all(query: &str, with_window: bool) -> (Vec<Found>, Vec<PageCandidate>) {
        let mut names: Vec<(Id, Candidate, Option<f64>)> = vec![];
        for (id, (title, url, minutes)) in (1..).zip(TABS) {
            let used = NOW - minutes * 60.;
            names.push((Id::Tab(id), Candidate::page(title, url, &[]), Some(used)));
        }
        // Enough to get in the way.
        for command in [Command::NewTab, Command::Print, Command::KeyPassthrough] {
            let candidate = Candidate::command(command.title(), command.aliases());
            names.push((Id::Command(command), candidate, None));
        }
        // Closed an hour ago: GitHub's settings, and a Linear issue.
        if with_window {
            let aliases = ["Closed Window", "Reopen Window", "Recently Closed"];
            let pages =
                [("GitHub", "github.com/settings"), ("FIB-12 Restore sessions", "linear.app")];
            for (index, (title, url)) in pages.into_iter().enumerate() {
                let id = Id::Restorable(WINDOW.into(), Some(index));
                names.push((id, Candidate::page(title, url, &aliases), Some(NOW - 3600.)));
            }
            let id = Id::Restorable(WINDOW.into(), None);
            names.push((id, Candidate::unnamed(&aliases), Some(NOW - 3600.)));
        }
        let entries: Vec<_> = names
            .iter()
            .map(|(id, candidate, last_active)| Entry {
                id: id.clone(),
                candidate,
                last_active: *last_active,
                is_current: *id == Id::Tab(CURRENT),
            })
            .collect();
        rank(&Query::new(query), &entries, NOW)
    }

    fn ids(query: &str) -> Vec<Id> {
        rank_all(query, false).0.into_iter().map(|found| found.id).collect()
    }

    #[test]
    fn first_results() {
        use Command::*;
        for (query, expected) in [
            ("github", Id::Tab(1)),
            ("gh", Id::Tab(1)),
            ("githbu", Id::Tab(1)),
            ("nyt", Id::Tab(3)),
            ("new york", Id::Tab(3)),
            ("print", Id::Command(Print)),
            ("prnt", Id::Command(Print)),
            ("save as pdf", Id::Command(Print)),
            ("new tab", Id::Command(NewTab)),
            ("rust borrow", Id::Tab(5)),
            ("rust book", Id::Tab(5)),
            ("pulls", Id::Tab(7)),
            ("fiber pul", Id::Tab(7)),
            ("cafe deja", Id::Tab(10)),
            ("日本語", Id::Tab(11)),
            ("settings", Id::Tab(9)),
            ("mozilla", Id::Tab(4)),
            ("mdn", Id::Tab(4)),
            ("gmail", Id::Tab(6)),
        ] {
            assert_eq!(ids(query).first(), Some(&expected), "{query}");
        }
    }

    #[test]
    fn commands_are_found_by_what_people_call_them() {
        let candidates = Command::ALL.map(|it| Candidate::command(it.title(), it.aliases()));
        let entries: Vec<_> = Command::ALL
            .iter()
            .zip(&candidates)
            .map(|(command, candidate)| Entry {
                id: Id::Command(*command),
                candidate,
                last_active: None,
                is_current: false,
            })
            .collect();
        for (query, expected) in [
            ("settings", Command::Settings),
            ("preferences", Command::Settings),
            ("setings", Command::Settings),
            ("incognito", Command::NewIncognitoWindow),
            ("private window", Command::NewIncognitoWindow),
            ("new window", Command::NewWindow),
            ("add-ons", Command::Extensions),
            ("ext", Command::Extensions),
            ("history", Command::History),
            ("clear history", Command::DeleteData),
            ("clear cookies", Command::DeleteData),
            ("bookmarks", Command::Bookmarks),
            ("save page", Command::SavePage),
            ("profile", Command::SwitchProfile),
            ("downloads", Command::Downloads),
        ] {
            let (found, _) = rank(&Query::new(query), &entries, NOW);
            let first = found.first().map(|found| found.id.clone());
            assert_eq!(first, Some(Id::Command(expected)), "{query}");
        }
    }

    #[test]
    fn nothing_typed_lists_the_current_tab_then_the_most_recent() {
        assert_eq!(ids(""), [6, 4, 2, 7, 1, 5, 11, 3, 10, 8, 9].map(Id::Tab));
    }

    #[test]
    fn strong_matches_come_first() {
        let (found, _) = rank_all("rust", false);
        assert!(found[..2].iter().all(|found| found.is_strong));
        let mut first: Vec<_> = found[..2].iter().map(|found| found.id.clone()).collect();
        first.sort_by_key(|id| matches!(id, Id::Tab(5)));
        assert_eq!(first, [Id::Tab(2), Id::Tab(5)]);
    }

    #[test]
    fn commands_need_more_than_a_few_letters_inside_a_word() {
        let found = ids("rint");
        assert!(found.contains(&Id::Tab(4)));
        assert!(!found.contains(&Id::Command(Command::Print)));
        assert!(ids("zzzz").is_empty());
    }

    #[test]
    fn highlights_what_matched() {
        let title = |query: &str, id: i32| {
            let (found, _) = rank_all(query, false);
            let found =
                found.into_iter().find(|found| found.id == Id::Tab(id)).expect("it's there");
            let title = TABS[id as usize - 1].0;
            found.title.into_iter().map(|range| &title[range]).collect::<Vec<_>>()
        };
        assert_eq!(title("gh", 1), ["G", "H"]);
        assert_eq!(title("fiber pul", 7), ["Pul", "fiber"]);
    }

    #[test]
    fn tabs_that_match_partly_are_searched_for_the_rest() {
        let (found, pages) = rank_all("borrowing checker", false);
        assert!(found.is_empty());
        let page = |tab| pages.iter().find(|page| page.tab == tab).expect("it's searched");
        assert_eq!((&page(5).required[..], &page(5).optional[..]), (&[1][..], &[0][..]));
        assert_eq!(page(1).required, [0, 1]);
        assert!(rank_all("zq", false).1.is_empty(), "too short to look for in pages");
    }

    #[test]
    fn closed_windows_come_below_open_tabs() {
        let ids = |query: &str| -> Vec<Id> {
            rank_all(query, true).0.into_iter().map(|found| found.id).collect()
        };
        let window = |page| Id::Restorable(WINDOW.into(), page);
        assert_eq!(ids("github")[0], Id::Tab(1));
        assert!(ids("github").contains(&window(Some(0))));
        assert_eq!(ids("restore sessions")[0], window(Some(1)));
        let found = ids("closed window");
        assert!(found.contains(&window(None)));
        assert!(!found.iter().any(|id| matches!(id, Id::Tab(_))));
        assert!(!ids("indo").iter().any(|id| matches!(id, Id::Restorable(..))));
    }
}
