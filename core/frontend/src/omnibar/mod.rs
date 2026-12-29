//! The omnibar: Chrome's omnibox, which says what's in the field and what there is to suggest. This
//! keeps what it's given, and says what the user does; `view` draws it.

mod parts;
mod view;

use std::{collections::VecDeque, ops::Range};

use rune::{Key, KeyEvent, Mods, Pixels, TextEdit, Tx};

pub use view::{FIELD_KEY, KEY, number_key, numbers, part_key, row_key, text_width, view};

/// More than enough for it to have gone.
const GOES: f64 = 0.3;

/// Where the UTF-16 unit `utf16` is in `text`'s bytes.
pub fn utf8_offset(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    text.char_indices()
        .find(|(_, c)| {
            let here = units >= utf16;
            units += c.len_utf16();
            here
        })
        .map_or(text.len(), |(i, _)| i)
}

/// Text with the styles of its ranges.
#[derive(Default)]
pub struct RichText {
    text: String,
    runs: Vec<Run>,
}

/// In bytes.
struct Run {
    range: Range<usize>,
    /// What the user typed.
    is_match: bool,
    is_dim: bool,
}

impl RichText {
    /// `runs` are in UTF-16 units, with the bits of `FiberUiTextRun`'s style.
    pub fn new(text: String, runs: impl IntoIterator<Item = (Range<usize>, u32)>) -> Self {
        let runs = runs
            .into_iter()
            .map(|(range, style)| Run {
                range: utf8_offset(&text, range.start)..utf8_offset(&text, range.end),
                is_match: style & 2 != 0,
                is_dim: style & 4 != 0,
            })
            .filter(|run| !run.range.is_empty())
            .collect();
        Self { text, runs }
    }
}

pub struct Suggestion {
    /// `SuggestionKind` in omnibox_ui.h.
    pub kind: i32,
    pub contents: RichText,
    pub detail: RichText,
    pub header: String,
    pub keyword: String,
    /// What else it can do, like switch to its tab.
    pub actions: Vec<String>,
    pub favicon: Option<Pixels>,
    /// Whether it can be taken out of the history.
    pub is_removable: bool,
    pub hidden: bool,
}

/// What of a suggestion is selected, or clicked.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Part {
    #[default]
    Row,
    /// Starts searching with the keyword.
    Keyword,
    Action(usize),
    Remove,
}

/// What the field has in it. The selection is in UTF-16 units, and starts after its end if it's
/// reversed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contents {
    pub text: String,
    pub selection: (usize, usize),
    pub composing: bool,
}

impl Contents {
    pub fn of(field: &TextEdit) -> Self {
        let units = |end| field.text[..end].encode_utf16().count();
        Self {
            text: field.text.to_string(),
            selection: (units(field.anchor), units(field.focus)),
            composing: field.preedit().is_some(),
        }
    }

    /// Changes only what's different, which would otherwise end what's being composed.
    pub fn set(field: &mut TextEdit, text: &str, (anchor, caret): (usize, usize)) {
        let now = Self::of(field);
        if now.text != text {
            field.replace_text(text);
        }
        if now.text != text || now.selection != (anchor, caret) {
            field.set_selection(utf8_offset(text, anchor), utf8_offset(text, caret));
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Event {
    Text(Contents),
    Move(i32),
    Tab(i32),
    Open(Mods),
    OpenAt(usize, Part),
    Remove(usize),
    ClearKeyword,
    Close,
    /// A key had nothing to do.
    Refuse,
}

pub struct Omnibar {
    pub field: TextEdit,
    pub keyword: String,
    pub suggestions: Vec<Suggestion>,
    pub selected: Option<(usize, Part)>,
    hovered: Option<usize>,
    pub now: f64,
    pub open: bool,
    /// Until when it's still seen going.
    goes_until: f64,
    /// The tab whose page it's on, for as long as it's seen.
    pub tab: Option<i32>,
    /// Which of the column's moves that page came with, if it's come since.
    pub trip: u32,
    pub events: VecDeque<Event>,
    /// What both sides last knew the field to have in it.
    known: Contents,
    /// While Alt is held, where the URL's parts are, for their numbers.
    pub parts: Option<PartsPlace>,
    /// The anchor and caret to have next.
    selecting: Option<(usize, usize)>,
}

/// Where the field's text starts, which is out of sight if it has scrolled, and where the field is.
#[derive(Clone, Copy, PartialEq)]
pub struct PartsPlace {
    pub text_x: f32,
    pub field: [f32; 4],
}

impl Default for Omnibar {
    fn default() -> Self {
        let mut field = TextEdit::new("");
        field.focused = true;
        Self {
            field,
            keyword: String::new(),
            suggestions: vec![],
            selected: None,
            hovered: None,
            now: 0.,
            open: false,
            goes_until: 0.,
            tab: None,
            trip: 0,
            events: VecDeque::new(),
            known: Contents::default(),
            parts: None,
            selecting: None,
        }
    }
}

impl Omnibar {
    pub fn set_open(&mut self, open: bool) {
        if self.open && !open {
            self.goes_until = self.now + GOES;
        }
        self.open = open;
    }

    /// Whether any of it shows.
    pub fn is_seen(&self) -> bool {
        self.open || self.now < self.goes_until
    }

    pub fn set(&mut self, text: &str, selection: (usize, usize)) {
        Contents::set(&mut self.field, text, selection);
        self.known = Contents::of(&self.field);
    }

    /// Says what the user did to the text, if anything.
    pub fn tell_text(&mut self) {
        let contents = Contents::of(&self.field);
        if contents != self.known {
            self.known = contents.clone();
            self.events.push_back(Event::Text(contents));
        }
    }

    /// The anchor and caret that select the URL up to the part, or with `takes_rest`, from it on.
    /// The caret is by the part.
    fn ends_of(&self, part: &Range<usize>, takes_rest: bool) -> (usize, usize) {
        let Range { start, end } = parts::selection(part, &self.field.text, takes_rest);
        if takes_rest { (end, start) } else { (start, end) }
    }

    /// The field only scrolls as far as its caret, which could leave all that's selected out of
    /// sight. So the caret goes to one end of it for a frame, and then to the other.
    fn show_part(&mut self, part: &Range<usize>, takes_rest: bool) {
        let (anchor, caret) = self.ends_of(part, takes_rest);
        self.field.set_selection(anchor, anchor);
        self.selecting = Some((anchor, caret));
    }

    /// Whether there was more to select, now that a frame has been worked out.
    pub fn finish_selecting(&mut self) -> bool {
        let selecting = self.selecting.take();
        if let Some((anchor, caret)) = selecting {
            self.field.set_selection(anchor, caret);
        }
        selecting.is_some()
    }

    pub fn has_numbered_parts(&self) -> bool {
        !parts::numbered(&self.field.text).is_empty()
    }

    /// Selects up to the part of the URL there, if there's one, or with `takes_rest`, it and what's
    /// after it.
    pub fn select_part_at(&mut self, x: f32, takes_rest: bool) -> bool {
        let Some(place) = self.parts else {
            return false;
        };
        let text = self.field.text.to_string();
        let ends = text.char_indices().map(|(at, c)| (at, at + c.len_utf8()));
        let mut under = ends.filter(|(_, end)| place.text_x + view::text_width(&text[..*end]) > x);
        let part = under.next().and_then(|(at, _)| parts::part_at(&text, at));
        if let Some(part) = &part {
            let (anchor, caret) = self.ends_of(part, takes_rest);
            self.field.set_selection(anchor, caret);
        }
        part.is_some()
    }

    fn key(&mut self, ev: &KeyEvent, _: &mut Tx) -> bool {
        if ev.mods.alt
            && let Key::Text(digit) = &ev.key
            && let Ok(number) = digit.parse::<usize>()
        {
            if let Some(part) = parts::numbered(&self.field.text).get(number.wrapping_sub(1)) {
                self.show_part(part, ev.mods.shift);
            } else {
                self.events.push_back(Event::Refuse);
            }
            return true;
        }
        if ev.key == Key::Enter && self.field.text.is_empty() && self.keyword.is_empty() {
            // There's nothing to open.
            return true;
        }
        let empty = self.field.focus == 0 && self.field.anchor == 0;
        self.events.push_back(match ev.key {
            Key::Up => Event::Move(-1),
            Key::Down => Event::Move(1),
            Key::PageUp => Event::Move(-2),
            Key::PageDown => Event::Move(2),
            Key::Tab => Event::Tab(if ev.mods.shift { -1 } else { 1 }),
            Key::Enter => Event::Open(ev.mods),
            Key::Escape => Event::Close,
            Key::Backspace if empty => Event::ClearKeyword,
            Key::Delete if ev.mods.shift => match self.selected {
                Some((i, _)) if self.suggestions.get(i).is_some_and(|it| it.is_removable) => {
                    Event::Remove(i)
                }
                _ => return false,
            },
            _ => return false,
        });
        true
    }
}
