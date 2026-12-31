//! A peek: a page in a card over the page it came from. The browser has both pages, and moves the
//! card's to where this has it, and blurs the other as much as this says.

use std::collections::VecDeque;

use rune::{Anim, El, Icon, Pixels, Spring, SpringPair, SurfaceFit, Transition, el, row};

use crate::{
    icons::{CLOSE, EXPAND},
    rect::Rect,
    style::{glass_border, glass_fill, ink, place, rgba},
    ui::Ui,
};

const GROW: Spring = Spring::new(0.42, 0.22);
const FILL: Spring = Spring::new(0.4, 0.);
/// How long the card is still there once it's expanded, to grow into the page area.
const FILL_TIME: f64 = 0.5;
const COVER: Spring = Spring::new(0.35, 0.);
/// How big the card is as it starts to grow, of its full size.
const SEED: f32 = 0.1;
pub const CARD_RADIUS: f32 = 12.;

/// The buttons' size in a margin with room around them, down to that in the narrowest margin, where
/// they're over the card's edge.
const BUTTON: f32 = 32.;
const MIN_BUTTON: f32 = 22.;
const MIN_MARGIN: f32 = 20.;
const ROOMY_MARGIN: f32 = 40.;
const EDGE_INSET: f32 = 3.;

pub const CLOSE_KEY: &str = "peek-close";
pub const EXPAND_KEY: &str = "peek-expand";
pub const CARD_KEY: &str = "peek-card";
const COVER_KEY: &str = "peek-cover";

/// What the user did with the peek's tab.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Close(i32),
    Expand(i32),
}

/// How a peek comes, or goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    /// The window went to its tab, or another.
    AtOnce,
    /// From the pointer.
    Opened,
    /// Into a tab of its own.
    Expanded,
    Closed,
}

#[derive(Clone, Copy, PartialEq)]
enum Card {
    Seed,
    Open,
    /// Until when.
    Filling(f64),
}

#[derive(Default)]
pub struct Peek {
    pub now: f64,
    pub pointer: (f32, f32),
    pub events: VecDeque<Event>,
    /// Its tab, while it's on show.
    tab: Option<i32>,
    /// What the card is doing, which outlasts the peek as it's expanded.
    card: Option<Card>,
    /// Where the page it's over is, and where it is.
    area: Rect,
    rect: Rect,
    /// Whether it came with the window going to its tab.
    at_once: bool,
    snapshot: Option<Pixels>,
    /// What the card goes as, once it's closed: its page's picture, if there's one.
    leaving: Option<Option<Pixels>>,
}

/// The card and its opacity, and how covered the page behind is, from 0 to 1.
pub struct Frame {
    pub card: Option<([f32; 4], f32)>,
    pub cover: f32,
}

impl Peek {
    /// What the peek's page looks like, for `set()` to close it with.
    pub fn set_snapshot(&mut self, snapshot: Option<Pixels>) {
        self.snapshot = snapshot;
    }

    pub fn set(&mut self, tab: Option<i32>, how: How, area: Rect, rect: Rect) {
        let had = std::mem::replace(&mut self.tab, tab);
        (self.area, self.at_once) = (area, how == How::AtOnce);
        if let Some(tab) = tab {
            self.rect = rect;
            if had != Some(tab) {
                self.leaving = None;
                self.card = Some(if how == How::Opened { Card::Seed } else { Card::Open });
            }
            return;
        }
        if had.is_none() {
            return;
        }
        self.card = (how == How::Expanded).then(|| Card::Filling(self.now + FILL_TIME));
        self.leaving = (how == How::Closed).then(|| self.snapshot.take());
        self.snapshot = None;
    }

    pub fn shows_anything(&self) -> bool {
        self.card.is_some() || self.leaving.is_some()
    }

    /// Whether the pointer there is on what's around the card, which closes it.
    pub fn is_around(&self, at: (f32, f32)) -> bool {
        self.tab.is_some() && self.area.contains(at) && !self.rect.contains(at)
    }

    pub fn tick(&mut self) {
        match self.card {
            // Once it has been drawn.
            Some(Card::Seed) => self.card = Some(Card::Open),
            Some(Card::Filling(until)) if self.now >= until => self.card = None,
            _ => {}
        }
        self.leaving = None;
    }

    pub fn due(&self) -> Option<f64> {
        match self.card {
            Some(Card::Filling(until)) => Some(until),
            Some(Card::Seed) => Some(self.now),
            _ => self.leaving.as_ref().map(|_| self.now),
        }
    }

    pub fn frame(&self, presented: impl Fn(&str) -> Option<([f32; 4], f32)>) -> Option<Frame> {
        // Rune still has what's on its way out.
        let card = self.card.and_then(|_| presented(CARD_KEY));
        let covers = self.tab.is_some() || !self.at_once;
        let cover = presented(COVER_KEY).filter(|_| covers).map_or(0., |(_, opacity)| opacity);
        (card.is_some() || cover > 0.).then_some(Frame { card, cover })
    }

    fn seed(&self) -> Rect {
        let Rect { x, y, w, h } = self.rect;
        let (px, py) =
            if self.area.contains(self.pointer) { self.pointer } else { (x + w / 2., y + h / 2.) };
        let (w, h) = ((w * SEED).max(24.), (h * SEED).max(24.));
        Rect { x: px - w / 2., y: py - h / 2., w, h }
    }

    /// Close above Expand, by the card's top right corner, in the middle of the margin.
    fn buttons(&self) -> [Rect; 2] {
        let margin = self.area.right() - self.rect.right();
        let share = ((margin - MIN_MARGIN) / (ROOMY_MARGIN - MIN_MARGIN)).clamp(0., 1.);
        let size = (MIN_BUTTON + share * (BUTTON - MIN_BUTTON)).round();
        let spacing = (size / 4.).round();
        let x = self.rect.right() + (margin - size) / 2.;
        let x = x.min(self.area.right() - EDGE_INSET - size).round();
        let close = Rect { x, y: self.rect.y, w: size, h: size };
        [close, Rect { y: close.bottom() + spacing, ..close }]
    }
}

fn button(key: &'static str, label: &'static str, icon: &'static Icon, rect: Rect) -> El {
    place(row(), rect)
        .key(key)
        .label(label)
        .help(label)
        .center()
        .radius(rect.h / 2.)
        .fill(glass_fill())
        .hover_fill(rgba(0x3c3c42a6))
        .border(1., glass_border())
        .press_scale(0.92)
        .transition(
            Transition::scale(0.4)
                .combined(Transition::opacity())
                .springs(SpringPair::new(Spring::new(0.35, 0.3), Spring::new(0.25, 0.))),
        )
        .child(rune::icon(icon, (rect.h * 0.36).round()).color(ink(0xe6)))
}

pub fn view(peek: &Peek, window: (f32, f32)) -> El {
    let cover = Transition::opacity().springs(SpringPair::new(COVER, COVER));
    let backdrop = peek.tab.map(|tab| {
        place(el(), peek.area)
            .key(COVER_KEY)
            .transition(cover)
            .on_press(move |ui: &mut Ui| ui.peek.events.push_back(Event::Close(tab)))
    });
    let card = peek.card.map(|card| {
        let rect = match card {
            Card::Seed => peek.seed(),
            Card::Open => peek.rect,
            Card::Filling(_) => peek.area,
        };
        let motion = match card {
            _ if peek.at_once => Anim::INSTANT,
            Card::Filling(_) => FILL.into(),
            _ => GROW.into(),
        };
        // Its page is under this, and shows through.
        place(el(), rect)
            .key(CARD_KEY)
            .radius(CARD_RADIUS)
            .frame_motion(motion)
            .border(1., ink(if matches!(card, Card::Filling(_)) { 0 } else { 0x24 }))
    });
    let leaving = peek.leaving.as_ref().map(|snapshot| {
        let picture = place(el(), peek.rect)
            .key("peek-leaving")
            .clip_rounded(CARD_RADIUS)
            .fill(rgba(0x2a2a2eff))
            .transition(
                Transition::scale(0.92)
                    .combined(Transition::opacity())
                    .springs(SpringPair::new(Spring::new(0.001, 0.), Spring::new(0.28, 0.))),
            );
        match snapshot {
            Some(pixels) => picture
                .child(el().size(peek.rect.w, peek.rect.h).pixels_fit(pixels, SurfaceFit::Fill)),
            None => picture,
        }
    });
    let buttons = peek.tab.into_iter().flat_map(|tab| {
        let [close, expand] = peek.buttons();
        [
            button(CLOSE_KEY, "Close", &CLOSE, close)
                .on_press(move |ui: &mut Ui| ui.peek.events.push_back(Event::Close(tab))),
            button(EXPAND_KEY, "Expand", &EXPAND, expand)
                .enter_delay(0.04)
                .on_press(move |ui: &mut Ui| ui.peek.events.push_back(Event::Expand(tab))),
        ]
    });
    let all = el().key("peek").absolute(0., 0.).size(window.0, window.1);
    // This is all on the active tab's page, so on its way out it would be over the next one's.
    let all =
        if peek.at_once { all.instant_entrances().child_exit(Transition::none()) } else { all };
    all.children(backdrop.into_iter().chain(leaving).chain(card).chain(buttons))
}
