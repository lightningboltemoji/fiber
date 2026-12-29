//! What shows in place of a page: Fiber's mark on a New Tab page, which is otherwise empty, and
//! what there is to say when a page has crashed.

use rune::{
    Color, El, Spring, SpringPair, Transition, col, el, row, text,
    tok::{TextStyle, type_::BODY},
};

use crate::{
    icons::{INCOGNITO, WARNING},
    mark::MARK,
    rect::Rect,
    style::{accent, ink, place, rgba, solid, weigh},
    ui::Ui,
};

const TITLE: TextStyle = TextStyle { size: 22., line_height: 28., weight: 600., ..BODY };
const WORDS: TextStyle = TextStyle { size: 13., line_height: 18., ..BODY };
const CODE: TextStyle = TextStyle { size: 11., line_height: 15., ..BODY };
pub const MARK_SIZE: f32 = 184.;
const SYMBOL: f32 = 48.;
/// On a page of its own color, light or dark.
pub const FAINT: u32 = 0x80808038;
const GRAY: u32 = 0x808080ff;

pub const KEY: &str = "stand-in";
pub const BUTTON_KEY: &str = "stand-in-button";
pub const HELP_KEY: &str = "stand-in-help";

/// Chrome's words for a page that crashed.
#[derive(Clone, Default, PartialEq)]
pub struct Crash {
    pub title: String,
    pub message: String,
    pub suggestions: Vec<String>,
    pub code: String,
    pub button: String,
    pub help: String,
}

#[derive(Clone, Default, PartialEq)]
pub enum StandIn {
    #[default]
    None,
    NewTab,
    Incognito,
    Crash(Crash),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// The page was clicked, which is empty.
    OpenOmnibar,
    /// Back to the page that the new tab was opened from.
    GoBack,
    Button,
    Help,
}

fn words(string: &str, width: f32, color: Color) -> El {
    text(string).font(WORDS).color(color).wrap().align(rune::Align::Center).max_w(width)
}

fn crash(crash: &Crash, width: f32) -> El {
    let button = row()
        .key(BUTTON_KEY)
        .label(crash.button.as_str())
        .h(32.)
        .px(18.)
        .center()
        .radius(16.)
        .fill(accent(0xff))
        .hover_fill(rgba(0x5c9dffff))
        .press_scale(0.96)
        .on_press(|ui: &mut Ui| ui.stand_in_events.push_back(Event::Button))
        .child(text(crash.button.as_str()).font(weigh(WORDS, 500.)).color(Color::WHITE));
    let help = row()
        .key(HELP_KEY)
        .label(crash.help.as_str())
        .h(32.)
        .px(8.)
        .center()
        .on_press(|ui: &mut Ui| ui.stand_in_events.push_back(Event::Help))
        .child(text(crash.help.as_str()).font(WORDS).color(rgba(0x6ea8ffff)));
    let suggestions = crash.suggestions.iter();
    col()
        .items_center()
        .gap(8.)
        .child(rune::icon(&WARNING, SYMBOL).color(ink(0x59)))
        .child(text(crash.title.as_str()).font(TITLE).color(Color::WHITE).pt(8.))
        .child(words(&crash.message, width, ink(0x99)))
        .children(suggestions.map(|line| words(&format!("• {line}"), width, ink(0x99))))
        .child(text(crash.code.as_str()).font(CODE).color(ink(0x59)))
        .child(row().pt(12.).gap(8.).child(help).child(button))
}

fn incognito() -> El {
    let kept = "Fiber won't keep your history, cookies or site data. Sites and your network can \
                still see what you do.";
    col()
        .items_center()
        .gap(8.)
        .child(rune::icon(&INCOGNITO, SYMBOL).color(rgba(FAINT | 0xff)).opacity(0.6))
        .child(text("Incognito").font(TITLE).color(rgba(GRAY)).pt(8.))
        .child(words(kept, 340., rgba(GRAY)))
}

fn content(stand_in: &StandIn, page: Rect) -> Option<El> {
    Some(match stand_in {
        StandIn::None => return None,
        StandIn::NewTab => rune::icon(&MARK, MARK_SIZE).color(rgba(FAINT)),
        StandIn::Incognito => incognito(),
        StandIn::Crash(words) => crash(words, (page.w - 64.).clamp(0., 420.)),
    })
}

/// On the side of a split that isn't in front, where a click is the page's.
pub fn beside(stand_in: &StandIn, page: Rect) -> Option<El> {
    Some(place(row(), page).key("stand-in-beside").center().child(content(stand_in, page)?))
}

pub fn view(stand_in: &StandIn, page: Rect, radius: f32) -> Option<El> {
    let content = content(stand_in, page)?;
    let ground = place(row(), page).key(KEY).center().radius(radius).transition(
        Transition::opacity().springs(SpringPair::new(Spring::new(0.2, 0.), Spring::new(0.01, 0.))),
    );
    let ground = match stand_in {
        // Crashed, the page is gone, and what's there can be any color.
        StandIn::Crash(_) => solid(ground).fill(rgba(0x1e1e1eff)),
        _ => ground.on_press(|ui: &mut Ui| ui.stand_in_events.push_back(Event::OpenOmnibar)),
    };
    Some(ground.child(el().child(content)))
}
