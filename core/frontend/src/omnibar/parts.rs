//! The parts of a URL, which Alt selects by their numbers or with a click: the URL up to and
//! including one ("reddit.com/r/abc" of reddit.com/r/abc/some/thread), or with Shift, it and the
//! rest.

use std::ops::Range;

const SEPARATORS: [char; 4] = ['/', '?', '&', '#'];
/// The most that have a number.
const NUMBERED: usize = 9;

/// Text with spaces is a search, which has none.
fn is_search(text: &str) -> bool {
    text.contains(char::is_whitespace)
}

/// Each between runs of separators, from `start` on.
fn parts(text: &str, start: usize) -> impl Iterator<Item = Range<usize>> {
    let from = move |part: &str| {
        let start = part.as_ptr() as usize - text.as_ptr() as usize;
        start..start + part.len()
    };
    text[start..].split(SEPARATORS).filter(|part| !part.is_empty()).map(from)
}

/// The part that `index` is in. A separator belongs to the part after it.
pub fn part_at(text: &str, index: usize) -> Option<Range<usize>> {
    (!is_search(text)).then(|| parts(text, 0).find(|part| index < part.end)).flatten()
}

/// Those after the host. Text without a scheme starts with its host.
pub fn numbered(text: &str) -> Vec<Range<usize>> {
    if is_search(text) {
        return vec![];
    }
    let is_scheme = |start: &str| {
        start.starts_with(|c: char| c.is_ascii_alphabetic())
            && start.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
    };
    let host = text.find("://").filter(|end| is_scheme(&text[..*end])).map_or(0, |end| end + 3);
    let rest = text[host..].find(SEPARATORS).map_or(text.len(), |end| host + end);
    parts(text, rest).take(NUMBERED).collect()
}

/// What's selected for a part.
pub fn selection(part: &Range<usize>, text: &str, takes_rest: bool) -> Range<usize> {
    if takes_rest { part.start..text.len() } else { 0..part.end }
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "reddit.com/r/abc/some/thread?a=1&b=2#top";

    #[test]
    fn the_part_under_a_letter() {
        let part = |text: &'static str, index| part_at(text, index).map(|part| &text[part]);
        assert_eq!(part(URL, 0), Some("reddit.com"));
        assert_eq!(part(URL, URL.find("abc").unwrap() + 1), Some("abc"));
        assert_eq!(
            part(URL, URL.find("/some").unwrap()),
            Some("some"),
            "a separator is the next's"
        );
        assert_eq!(part("example.com/", 11), None);
        assert_eq!(part("two words", 1), None);
    }

    #[test]
    fn what_a_part_selects() {
        let abc = part_at(URL, URL.find("abc").unwrap()).unwrap();
        assert_eq!(&URL[selection(&abc, URL, false)], "reddit.com/r/abc");
        assert_eq!(&URL[selection(&abc, URL, true)], "abc/some/thread?a=1&b=2#top");
    }

    #[test]
    fn numbered_parts_come_after_the_host() {
        let all = |text: &'static str| {
            numbered(text).into_iter().map(|part| &text[part]).collect::<Vec<_>>()
        };
        assert_eq!(all(URL), ["r", "abc", "some", "thread", "a=1", "b=2", "top"]);
        assert_eq!(all("http://example.com:8080//a//b/"), ["a", "b"]);
        assert_eq!(all("fiber://settings/privacy"), ["privacy"]);
        assert_eq!(all("example.com"), [""; 0]);
        assert_eq!(all("a search/with a slash"), [""; 0]);
        assert_eq!(all("x.com/1/2/3/4/5/6/7/8/9/10").len(), 9);
    }
}
