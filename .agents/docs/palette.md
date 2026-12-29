# Command palette

The command palette (⌘P) replaces Chrome's Tab Search: it finds tabs across the profile's windows, by name or by the text on their pages, runs a few commands, and brings back closed windows and earlier sessions. The omnibar (⌘L) is separate: Chrome's omnibox, scoped to the tab.

- Before the user types, it lists every tab, the current one first and the rest by recency, with the second row selected, so ⌘P then Return goes back to the last tab.
- Commands are `palette::Command`s, which `WindowUI` maps to Chrome's command IDs, but for Key Passthrough, which is Fiber's own. On Linux, which has no menu bar, they include what the Mac has there. Chrome's Search Tabs command opens the palette too.
- Closed windows (Chrome's recently closed) and earlier sessions are found by a page of theirs that isn't open now, or as a whole by words like "closed window" and "previous session".

## Where it runs

`browser/palette/tab_index_source.cc` is one per profile: it sends the tabs of all its windows, and the windows it can bring back, to the index those windows share (`palette/index.rs`), and keeps a `PageText` per tab. `page_text.cc` reads a tab's inner text a second after it loads, two after the page changes its own URL, when the user leaves the tab and when the palette opens on it, and on Return finds the match with Chrome's find in page.

Page text is untrusted, and Chromium's rule is not to parse it in the browser process in an unsafe language. So `browser/` only cuts it to 64 KiB and passes it on, and Rust does everything else, which also means all the ranking runs in tests, without Chromium. It lives in memory only, dropped when the tab navigates away or closes.

## Ranking

The query is split into words with case, accents and width folded away, and the last word counts as still being typed until a space follows it.

- **Names** (titles, URLs, commands) are short and typed a few letters at a time, so they match like a fuzzy finder: each query word takes its best match in any field, by kind (exact, word start, camel case part, initials, typos, inside a word) times the field's weight, plus bonuses for order, coverage and recency. Typos are optimal string alignment distance, keep the first letter or swap it with the second, and can't shorten a word still being typed below five letters. Commands need every word to match at least as well as two typos.
- **Page text** is long, so it's BM25 over passages of about 100 words rather than whole pages: words in one passage are near each other, and the best passage is the snippet. Each query word expands to the indexed words it could mean (itself, words it starts, likely typos), and typos are tried only when the pages have the word as typed, or words it starts, in fewer than three passages, since most words that look like typos of others aren't. A tab is listed if one passage has every query word its name didn't match.
- **Tiers** sort results before scores: names that match every word strongly, then names that match some only weakly, then page text. Fuzzy name scores and BM25 scores mean different things, so they're never weighed against each other. Names are ranked at once on the main thread; page text is searched on a thread of its own and its results arrive after, always below, so nothing above them moves as the user types.

A query that ranks wrong gets a case in the tests in `palette/search.rs`, which run against a realistic set of tabs. `make frontend-preview` opens the palette against made-up pages.
