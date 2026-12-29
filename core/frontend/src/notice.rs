//! What the window says for a moment, in its top right corner: that pressing a key again closes
//! something.

use rune::{
    Color, El, Spring, SpringPair, Transition, rich, row,
    tok::{TextStyle, type_::BODY},
};

use crate::{
    find,
    rect::Rect,
    style::{glass_border, glass_fill, ink, place, rgba},
};

const WIDTH: f32 = 264.;
const HEIGHT: f32 = 54.;
pub const RADIUS: f32 = 22.;
/// How far it drops into place.
const TRAVEL: f32 = 6.;
const TITLE: TextStyle = TextStyle { size: 13., line_height: 18., ..BODY };

const COME: Spring = Spring::new(0.35, 0.);
const GO: Spring = Spring::new(0.3, 0.);

const AGAIN_TIME: f64 = 2.5;

pub const AGAIN_KEY: &str = "again";

/// What pressing the key again does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Again {
    CloseWindow,
    ClosePeek,
}

#[derive(Default)]
pub struct Notices {
    pub now: f64,
    /// Until when it shows.
    again: Option<(Again, f64)>,
    active_tab: Option<i32>,
}

impl Notices {
    pub fn say_again(&mut self, action: Again) {
        self.again = Some((action, self.now + AGAIN_TIME));
    }

    pub fn says_again(&self, action: Again) -> bool {
        self.again.is_some_and(|(said, _)| said == action)
    }

    pub fn shows_anything(&self) -> bool {
        self.again.is_some()
    }

    pub fn dismiss(&mut self) {
        self.again = None;
    }

    /// Going to another tab answers it.
    pub fn set_active_tab(&mut self, tab: Option<i32>) {
        if std::mem::replace(&mut self.active_tab, tab) != tab {
            self.dismiss();
        }
    }

    pub fn tick(&mut self) {
        let now = self.now;
        self.again.take_if(|(_, until)| now >= *until);
    }

    pub fn due(&self) -> Option<f64> {
        self.again.map(|(_, until)| until)
    }
}

/// Under the find bar, if that's open.
pub fn view(notices: &Notices, window: f32, finds: bool) -> Option<El> {
    let (action, _) = notices.again?;
    let (key, outcome) = match action {
        Again::CloseWindow if cfg!(target_os = "macos") => ("⌘W", "close window"),
        Again::CloseWindow => ("Ctrl W", "close window"),
        Again::ClosePeek => ("esc", "close peek"),
    };
    let mut span = rune::Span::new(0, key.len());
    (span.weight, span.color) = (Some(600.), Some(Color::WHITE));
    let words = format!("{key} again to {outcome}");
    let width = WIDTH.min(window - 2. * find::EDGE_INSET);
    let y = find::EDGE_INSET + if finds { find::HEIGHT + 8. } else { 0. };
    let rect = Rect { x: window - find::EDGE_INSET - width, y, w: width, h: HEIGHT };
    let come = Transition::offset(0., -TRAVEL).combined(Transition::opacity());
    Some(
        place(row().center(), rect)
            .key(AGAIN_KEY)
            .radius(RADIUS)
            .continuous_corners()
            .fill(glass_fill())
            .border(1., glass_border())
            .shadow(6., 28., rgba(0x00000040))
            .transition(come.springs(SpringPair::new(COME, GO)))
            .role("status")
            .label(words.as_str())
            .child(rich(words, vec![span]).font(TITLE).color(ink(0x99))),
    )
}
