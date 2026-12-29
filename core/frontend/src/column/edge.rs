//! The edges of pages in the column that aren't there. The tabs a page opened behind it are the
//! next ones: theirs show for a moment at the bottom of the window, where each falls from where it
//! was opened. That of the page a new tab was opened from is at the top.

use rune::{
    Anim, Color, Drag, El, GesturePhase, Phase, Spring, SpringPair, Transition, Tx, el, row, text,
};

use crate::{
    host::FINGERS,
    icons::CLOSE,
    rect::Rect,
    stand_in,
    style::{ink, moved, place, rgba, solid, weigh},
    tabs::{self, TITLE, Tab, favicon},
    ui::Ui,
};

/// How much of the first shows, and how much more of each one behind it, and how far in it is.
pub const SHOWN: f32 = 54.;
const STACKED: f32 = 11.;
const INSET: f32 = 32.;
const STACKED_INSET: f32 = 16.;
/// How many show at once, the latest.
const MOST: usize = 3;
const RADIUS: f32 = 16.;
/// How far over a new tab's page the one at its top goes: far enough for the window to cut off all
/// of its round corners once it's there, and not as far as the page before, a `GAP` away.
pub const OVER: f32 = 18.;
const FILL: u32 = 0x26262aff;
/// How long it's there, and how long after the pointer leaves.
const TIME: f64 = 2.8;
const LINGER: f64 = 0.9;
/// How long the pointer holds it for without moving, as it may only have been left there.
const HELD: f64 = 6.;
/// How long one falls for, before its edge rises.
const FALL: f64 = 0.24;
const FALLING: Spring = Spring::new(0.4, 0.);
const RISE: Spring = Spring::new(0.4, 0.2);
const SINK: Spring = Spring::new(0.3, 0.);
/// Of the one on a new tab that's a card itself, whose page may be light or dark.
const OUTLINE: u32 = 0x80808040;
const QUIET: u32 = 0x808080ff;
const SEED: (f32, f32) = (96., 60.);
/// How far down it's pulled before it goes, and how far the pointer moves before it's pulling.
const PULL: f32 = 24.;
const DRAG: f32 = 4.;
const CLOSE_BUTTON: f32 = 24.;

pub const KEY: &str = "edge";

pub fn edge_key(tab: i32) -> String {
    format!("edge-{tab}")
}

pub fn close_key(tab: i32) -> String {
    format!("edge-{tab}-close")
}

struct Falling {
    tab: i32,
    from: (f32, f32),
    since: f64,
    /// Whether it has been drawn where it starts.
    is_off: bool,
}

#[derive(Default)]
pub struct Edge {
    pub now: f64,
    pub still: bool,
    /// Where the pointer last was over the page.
    pub pointer: (f32, f32),
    from: Option<i32>,
    /// In the order they opened.
    tabs: Vec<i32>,
    falling: Option<Falling>,
    until: f64,
    is_held: bool,
    /// When the pointer last moved on it.
    moved: f64,
    hovered: Option<i32>,
    pulled: f32,
}

impl Edge {
    /// `tab` opened behind `from`, the active one.
    pub fn show(&mut self, tab: i32, from: i32) {
        if self.from != Some(from) {
            self.dismiss();
        }
        self.from = Some(from);
        self.tabs.retain(|other| *other != tab);
        self.tabs.push(tab);
        self.pulled = 0.;
        self.until = self.now + TIME;
        self.falling = (!self.still).then_some(Falling {
            tab,
            from: self.pointer,
            since: self.now,
            is_off: false,
        });
    }

    pub fn is_shown(&self) -> bool {
        !self.tabs.is_empty()
    }

    pub fn dismiss(&mut self) {
        let (now, still, pointer) = (self.now, self.still, self.pointer);
        *self = Self { now, still, pointer, ..Self::default() };
    }

    /// Going to another tab is an answer to it.
    pub fn set_active_tab(&mut self, tab: Option<i32>) {
        if self.from.is_some() && self.from != tab {
            self.dismiss();
        }
    }

    pub fn set_tabs(&mut self, tabs: &[Tab]) {
        let is_open = |id: i32| tabs.iter().any(|tab| tab.id == id);
        self.tabs.retain(|tab| is_open(*tab));
        if !self.is_shown() || self.from.is_some_and(|from| !is_open(from)) {
            self.dismiss();
        }
    }

    pub fn tick(&mut self) {
        if let Some(falling) = &mut self.falling {
            falling.is_off = true;
        }
        self.falling.take_if(|falling| self.now >= falling.since + FALL);
        if self.is_shown() && self.now >= self.end() {
            self.dismiss();
        }
    }

    pub fn due(&self) -> Option<f64> {
        let falling = self.falling.as_ref();
        let falls = falling.map(|it| if it.is_off { it.since + FALL } else { self.now });
        falls.or(self.is_shown().then(|| self.end()))
    }

    fn end(&self) -> f64 {
        if self.is_held { self.until.max(self.moved + HELD) } else { self.until }
    }

    fn hold(&mut self, held: bool) {
        (self.is_held, self.moved) = (held, self.now);
        if !held {
            self.hovered = None;
            self.until = self.until.max(self.now + LINGER);
        }
    }

    /// `by` is how far down it's pulled, from where it rests. If that's far enough, it goes once
    /// it's let go of.
    fn pull(&mut self, by: f32, lets_go: bool) {
        self.pulled = by.clamp(-6., SHOWN);
        if lets_go {
            if self.pulled >= PULL {
                self.dismiss();
            }
            self.pulled = 0.;
        }
    }

    /// Fingers on it, which pull it down.
    pub fn scroll(&mut self, dy: f32, phase: GesturePhase) {
        let is_over = !matches!(phase, GesturePhase::Began | GesturePhase::Moved);
        self.pull(self.pulled + dy * FINGERS, is_over);
    }

    /// Those that show, the latest first, once they've fallen.
    fn shown(&self) -> impl Iterator<Item = i32> {
        let falls = self.falling.as_ref().map(|falling| falling.tab);
        self.tabs.iter().rev().copied().filter(move |tab| Some(*tab) != falls).take(MOST)
    }
}

fn title(tab: &Tab, width: f32, top: f32, color: Color) -> El {
    row()
        .absolute(48., top)
        .size((width - 96.).max(0.), SHOWN)
        .center()
        .gap(9.)
        .child(favicon(tab.favicon.as_ref(), &tab.url.0, tab.loading))
        .child(
            text(tabs::title_of(&tab.title))
                .font(weigh(TITLE, 500.))
                .color(color)
                .min_w(0.)
                .truncate(),
        )
}

/// The end of a tab's card that's in sight, whose title is `top` down it.
fn card(tab: &Tab, rect: Rect, top: f32, is_hovered: bool) -> El {
    let id = tab.id;
    let title = title(tab, rect.w, top, if is_hovered { Color::WHITE } else { ink(0xd9) });
    let close = is_hovered.then(|| {
        row()
            .key(close_key(id))
            .label("Close tab")
            .absolute(rect.w - 15. - CLOSE_BUTTON, top + (SHOWN - CLOSE_BUTTON) / 2.)
            .size(CLOSE_BUTTON, CLOSE_BUTTON)
            .center()
            .radius(CLOSE_BUTTON / 2.)
            .hover_fill(ink(0x24))
            .transition(Transition::opacity())
            .on_press(move |ui: &mut Ui| ui.tabs.events.push_back(tabs::Event::Close(id)))
            .child(rune::icon(&CLOSE, 10.).color(ink(0xcc)))
    });
    solid(place(el(), rect))
        .key(edge_key(id))
        .role("button")
        .label(tabs::title_of(&tab.title))
        .radius(RADIUS)
        .continuous_corners()
        .fill(rgba(if is_hovered { 0x323238ff } else { FILL }))
        .border(1., ink(0x24))
        .motion(RISE)
        .on_secondary_press(move |ui: &mut Ui, at, _| {
            ui.menu.show((at.x, at.y), ui.tabs.menu(&tabs::Item::Tab(id)));
        })
        .child(title)
        .children(close)
}

/// On a new tab, at the top of its `page`: the end of the card of the one it was opened from, which
/// is up from there. It's as much a part of the page as its mark is, wherever that goes, and as
/// quiet once that's a card itself, `back` being how far it is from the window to there.
pub fn over_new_tab(tab: &Tab, page: Rect, is_hovered: bool, back: f32) -> El {
    let rect = Rect { x: INSET, y: -OVER, w: page.w - 2. * INSET, h: OVER + SHOWN };
    let goes = Transition::offset(0., -1.5 * SHOWN).springs(SpringPair::new(RISE, SINK));
    let edge = card(tab, rect, OVER, is_hovered)
        .shadow(4., 26., rgba(0x00000073))
        .opacity(1. - back)
        .opacity_motion(Anim::INSTANT)
        .transition(goes)
        .on_hover_change(|ui: &mut Ui, on, _| ui.is_on_new_tab_edge = on)
        .on_press(|ui: &mut Ui| ui.stand_in_events.push_back(stand_in::Event::GoBack));
    let outline = (back > 0.).then(|| {
        place(el(), rect)
            .key("new-tab-edge-outline")
            .radius(RADIUS)
            .continuous_corners()
            .border(1., rgba(OUTLINE))
            .opacity(back)
            .opacity_motion(Anim::INSTANT)
            .transition(Transition::none())
            .child(title(tab, rect.w, OVER, rgba(QUIET)).opacity(0.8))
    });
    let on_page = place(el(), page).key("new-tab-edge").instant_entrances();
    // It would stick out of the page's card, where the window doesn't cut it off.
    let on_page = if back > 0. { on_page.clip_rounded(0.) } else { on_page };
    on_page.child(edge).children(outline)
}

fn edge(edge: &Edge, tab: &Tab, index: usize, window: (f32, f32)) -> El {
    let id = tab.id;
    let inset = INSET + index as f32 * STACKED_INSET;
    let up = SHOWN + index as f32 * STACKED - edge.pulled;
    let rect = Rect { x: inset, y: window.1 - up, w: window.0 - 2. * inset, h: 2. * SHOWN };
    let come = Transition::offset(0., 1.5 * SHOWN).springs(SpringPair::new(RISE, SINK));
    card(tab, rect, 0., edge.hovered == Some(id))
        .shadow(-4., 26., rgba(0x00000073))
        // The latest is in front.
        .paint_order(-(index as i16))
        .transition(come)
        .on_hover_change(|ui: &mut Ui, on, _| ui.edge.hold(on))
        .on_pointer_move_local(move |ui: &mut Ui, _, tx| {
            ui.edge.moved = ui.edge.now;
            moved(ui.edge.hovered.replace(id) != Some(id), tx);
        })
        .on_drag(move |ui: &mut Ui, drag: &mut Drag, _: &mut Tx| {
            let pulls = ui.edge.pulled != 0. || drag.dy.abs() >= DRAG;
            match drag.phase {
                Phase::Move if pulls => ui.edge.pull(drag.dy, false),
                Phase::Up if pulls => ui.edge.pull(drag.dy, !drag.cancelled()),
                Phase::Up if !drag.cancelled() => ui.go_to_edge(id),
                _ => {}
            }
        })
}

pub fn view(shown: &Edge, all: &[Tab], window: (f32, f32)) -> Vec<El> {
    let find = |id: i32| all.iter().find(|tab| tab.id == id);
    let falling = shown.falling.as_ref().map(|falling| {
        let (w, h) = SEED;
        let (x, y) =
            if falling.is_off { ((window.0 - w) / 2., window.1 + h) } else { falling.from };
        let (x, y) = if falling.is_off { (x, y) } else { (x - w / 2., y - h / 2.) };
        let tab = find(falling.tab);
        let icon = tab.map(|tab| favicon(tab.favicon.as_ref(), &tab.url.0, tab.loading));
        place(row(), Rect { x, y, w, h })
            .key(format!("falling-{}", falling.tab))
            .center()
            .radius(10.)
            .continuous_corners()
            .fill(rgba(FILL))
            .border(1., ink(0x2e))
            .shadow(8., 24., rgba(0x00000080))
            .frame_motion(FALLING)
            .transition(
                Transition::scale(0.3)
                    .allow_small_scale()
                    .combined(Transition::opacity())
                    .springs(SpringPair::new(Spring::new(0.16, 0.), Spring::new(0.12, 0.))),
            )
            .children(icon)
    });
    let edges: Vec<El> = (shown.shown().enumerate())
        .filter_map(|(index, id)| Some(edge(shown, find(id)?, index, window)))
        .collect();
    let newest = shown.tabs.last().and_then(|id| find(*id));
    let all = el().key(KEY).absolute(0., 0.).size(window.0, window.1).children(edges);
    // Told as one, however many there are.
    let told = newest.map(|tab| {
        row()
            .key("edge-told")
            .absolute(0., 0.)
            .size(1., 1.)
            .role("status")
            .label(format!("Opened {} behind", tabs::title_of(&tab.title)))
    });
    [all].into_iter().chain(falling).chain(told).collect()
}
