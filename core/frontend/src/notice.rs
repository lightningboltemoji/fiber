//! What the window says for a moment, in its top right corner: that pressing a key again closes
//! something, or that a tab opened from the one the user is on.

use rune::{
    Color, Drag, El, GesturePhase, Phase, Spring, SpringPair, Transition, Tx, el, rich, row, text,
    tok::{TextStyle, type_::BODY},
};

use crate::{
    find,
    host::FINGERS,
    icons::CLOSE,
    rect::Rect,
    style::{glass_border, glass_fill, ink, moved, place, rgba, solid, weigh},
    tabs::{self, Tab, favicon},
    ui::Ui,
};

const WIDTH: f32 = 264.;
pub const RADIUS: f32 = 22.;
const INSET: f32 = 10.;
const ROW: f32 = 34.;
const ROW_STEP: f32 = 36.;
const CLOSE_BUTTON: f32 = 24.;
/// How far it drops into place.
const TRAVEL: f32 = 6.;
const TITLE: TextStyle = TextStyle { size: 13., line_height: 18., ..BODY };

const COME: Spring = Spring::new(0.35, 0.);
const GO: Spring = Spring::new(0.3, 0.);
const GROW: Spring = Spring::new(0.4, 0.15);
/// With the pointer, and off to the right.
const FOLLOW: Spring = Spring::new(0.03, 0.);
const OFF: Spring = Spring::new(0.3, 0.);

const AGAIN_TIME: f64 = 2.5;
/// How long the tab it opened from shows alone, how long the new one then shows, and how long after
/// the pointer leaves.
const GROW_DELAY: f64 = 0.4;
const HOLD: f64 = 1.8;
const LINGER: f64 = 0.8;
/// How far to the right it's swiped before it goes, for how long it slides off, and how far the
/// pointer moves before it's swiping rather than pressing.
const SWIPE: f32 = 64.;
const SLIDE: f64 = 0.3;
const DRAG: f32 = 4.;
/// The most tabs opened behind one that it lists, the latest.
const MAX_OPENED: usize = 4;

pub const AGAIN_KEY: &str = "again";
pub const OPENED_KEY: &str = "opened";

pub fn row_key(tab: i32) -> String {
    format!("opened-{tab}")
}

pub fn close_key(tab: i32) -> String {
    format!("opened-{tab}-close")
}

/// What pressing the key again does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Again {
    CloseWindow,
    ClosePeek,
}

struct Opened {
    from: i32,
    /// In the order they opened.
    tabs: Vec<i32>,
    has_grown: bool,
    /// When it grows, or else goes, unless the pointer is on it.
    next: f64,
    hovered: Option<i32>,
    is_held: bool,
    swipe: Swipe,
}

#[derive(Clone, Copy, PartialEq)]
enum Swipe {
    None,
    /// By this far.
    By(f32),
    /// It slides off, until then.
    Off(f64),
}

#[derive(Default)]
pub struct Notices {
    pub now: f64,
    /// Until when it shows.
    again: Option<(Again, f64)>,
    opened: Option<Opened>,
    active_tab: Option<i32>,
}

impl Notices {
    pub fn say_again(&mut self, action: Again) {
        self.opened = None;
        self.again = Some((action, self.now + AGAIN_TIME));
    }

    pub fn says_again(&self, action: Again) -> bool {
        self.again.is_some_and(|(said, _)| said == action)
    }

    /// `tab` opened from `from`, behind it, or in front of it as the active tab.
    pub fn show_opened(&mut self, tab: i32, from: i32) {
        match &mut self.opened {
            Some(opened) if opened.from == from && self.active_tab == Some(from) => {
                opened.tabs.push(tab);
                if opened.has_grown {
                    opened.next = self.now + HOLD;
                }
            }
            opened => {
                self.again = None;
                *opened = Some(Opened {
                    from,
                    tabs: vec![tab],
                    has_grown: false,
                    next: self.now + GROW_DELAY,
                    hovered: None,
                    is_held: false,
                    swipe: Swipe::None,
                });
            }
        }
    }

    pub fn shows_opened(&self) -> bool {
        self.opened.is_some()
    }

    pub fn shows_anything(&self) -> bool {
        self.opened.is_some() || self.again.is_some()
    }

    pub fn dismiss(&mut self) {
        (self.opened, self.again) = (None, None);
    }

    /// Going to another tab answers either.
    pub fn set_active_tab(&mut self, tab: Option<i32>) {
        if std::mem::replace(&mut self.active_tab, tab) != tab {
            self.dismiss();
        }
    }

    /// Once the tab it opened from, or all that did, have closed, it goes.
    pub fn set_tabs(&mut self, tabs: &[Tab]) {
        let is_open = |id: i32| tabs.iter().any(|tab| tab.id == id);
        if let Some(opened) = &mut self.opened {
            opened.tabs.retain(|tab| is_open(*tab));
            if opened.tabs.is_empty() || !is_open(opened.from) {
                self.opened = None;
            }
        }
    }

    pub fn tick(&mut self) {
        let now = self.now;
        self.again.take_if(|(_, until)| now >= *until);
        let Some(opened) = &mut self.opened else {
            return;
        };
        if let Swipe::Off(until) = opened.swipe {
            if now >= until {
                self.opened = None;
            }
            return;
        }
        if now < opened.next {
            return;
        }
        if !opened.has_grown {
            opened.has_grown = true;
            opened.next = now + HOLD;
        } else if !opened.is_held {
            self.opened = None;
        }
    }

    pub fn due(&self) -> Option<f64> {
        let opened = self.opened.as_ref().and_then(|opened| match opened.swipe {
            Swipe::Off(until) => Some(until),
            _ if opened.has_grown && opened.is_held => None,
            _ => Some(opened.next),
        });
        let dues = [self.again.map(|(_, until)| until), opened];
        dues.into_iter().flatten().min_by(f64::total_cmp)
    }

    fn hold(&mut self, held: bool) {
        let now = self.now;
        if let Some(opened) = &mut self.opened {
            opened.is_held = held;
            if !held {
                opened.hovered = None;
                opened.next = opened.next.max(now + LINGER);
            }
        }
    }

    /// A press on one of its rows, which goes to the row's tab unless it becomes a swipe.
    fn drag(&mut self, drag: &Drag) -> bool {
        let Some(opened) = &mut self.opened else {
            return false;
        };
        let swiped = matches!(opened.swipe, Swipe::By(_));
        match drag.phase {
            Phase::Move if swiped || drag.dx.abs() >= DRAG => {
                // It only gives a little to the left.
                let by = if drag.dx < 0. { drag.dx / 8. } else { drag.dx };
                opened.swipe = Swipe::By(by);
            }
            Phase::Up if swiped => {
                let goes = !drag.cancelled() && drag.dx >= SWIPE;
                opened.swipe = if goes { Swipe::Off(self.now + SLIDE) } else { Swipe::None };
            }
            Phase::Up => return !drag.cancelled(),
            _ => {}
        }
        false
    }

    pub fn is_swiping(&self) -> bool {
        self.opened.as_ref().is_some_and(|opened| matches!(opened.swipe, Swipe::By(_)))
    }

    /// Fingers on it, which swipe it.
    pub fn scroll(&mut self, dx: f32, phase: GesturePhase) {
        let now = self.now;
        let Some(opened) = &mut self.opened else {
            return;
        };
        let by = if let Swipe::By(by) = opened.swipe { by } else { 0. };
        opened.swipe = match (phase, opened.swipe) {
            (_, Swipe::Off(_)) => opened.swipe,
            (GesturePhase::Began | GesturePhase::Moved, _) => {
                Swipe::By((by + dx * FINGERS).max(-SWIPE / 8.))
            }
            _ if by >= SWIPE => Swipe::Off(now + SLIDE),
            _ => Swipe::None,
        };
    }

    fn hover(&mut self, tab: i32) -> bool {
        let opened = self.opened.as_mut();
        opened.is_some_and(|opened| opened.hovered.replace(tab) != Some(tab))
    }
}

fn panel(el: El, key: &'static str, window: f32, top: f32, rows: usize) -> El {
    let height = 2. * INSET + rows as f32 * ROW_STEP - (ROW_STEP - ROW);
    let width = WIDTH.min(window - 2. * find::EDGE_INSET);
    let rect = Rect { x: window - find::EDGE_INSET - width, y: top, w: width, h: height };
    let come = Transition::offset(0., -TRAVEL).combined(Transition::opacity());
    place(el, rect)
        .key(key)
        .motion(GROW)
        .radius(RADIUS)
        .continuous_corners()
        .fill(glass_fill())
        .border(1., glass_border())
        .shadow(6., 28., rgba(0x00000040))
        .transition(come.springs(SpringPair::new(COME, GO)))
}

fn again(action: Again, window: f32, top: f32) -> El {
    let (key, outcome) = match action {
        Again::CloseWindow if cfg!(target_os = "macos") => ("⌘W", "close window"),
        Again::CloseWindow => ("Ctrl W", "close window"),
        Again::ClosePeek => ("esc", "close peek"),
    };
    let mut span = rune::Span::new(0, key.len());
    (span.weight, span.color) = (Some(600.), Some(Color::WHITE));
    let words = format!("{key} again to {outcome}");
    panel(row().center(), AGAIN_KEY, window, top, 1)
        .role("status")
        .label(words.as_str())
        .child(rich(words, vec![span]).font(TITLE).color(ink(0x99)))
}

fn tab_row(notices: &Notices, opened: &Opened, tab: &Tab, index: usize, width: f32) -> El {
    let id = tab.id;
    let is_active = notices.active_tab == Some(id);
    let is_hovered = opened.hovered == Some(id);
    let is_lit = is_hovered || (opened.hovered.is_none() && is_active);
    let inset = (ROW - CLOSE_BUTTON) / 2.;
    let close = is_hovered.then(|| {
        row()
            .key(close_key(id))
            .label("Close tab")
            .absolute(width - inset - CLOSE_BUTTON, inset)
            .size(CLOSE_BUTTON, CLOSE_BUTTON)
            .center()
            .radius(CLOSE_BUTTON / 2.)
            .hover_fill(ink(0x24))
            .transition(Transition::opacity())
            .on_press(move |ui: &mut Ui| ui.tabs.events.push_back(tabs::Event::Close(id)))
            .child(rune::icon(&CLOSE, 10.).color(ink(0xcc)))
    });
    let title = text(tabs::title_of(&tab.title))
        .font(weigh(TITLE, if is_active { 600. } else { 400. }))
        .color(if is_active { Color::WHITE } else { ink(0xa6) })
        .truncate();
    place(row(), Rect { x: INSET, y: INSET + index as f32 * ROW_STEP, w: width, h: ROW })
        .key(row_key(id))
        .role("button")
        .label(tabs::title_of(&tab.title))
        .pl(10.)
        .pr(if is_hovered { ROW } else { 10. })
        .gap(10.)
        .items_center()
        .radius(12.)
        .continuous_corners()
        .fill(ink(if is_lit { 0x1a } else { 0 }))
        .transition(Transition::opacity())
        .on_pointer_move_local(move |ui: &mut Ui, _, tx| moved(ui.notices.hover(id), tx))
        .on_drag(move |ui: &mut Ui, drag: &mut Drag, _: &mut Tx| {
            if !ui.notices.drag(drag) {
                return;
            }
            if ui.notices.active_tab == Some(id) {
                ui.notices.dismiss();
            } else {
                ui.tabs.events.push_back(tabs::Event::Select(id));
            }
        })
        .on_secondary_press(move |ui: &mut Ui, at, _| {
            ui.menu.show((at.x, at.y), ui.tabs.menu(&tabs::Item::Tab(id)));
        })
        .child(favicon(tab.favicon.as_ref(), &tab.url.0, tab.loading))
        .child(title.grow(1.).min_w(0.))
        .children(close)
}

fn opened(notices: &Notices, opened: &Opened, all: &[Tab], window: f32, top: f32) -> El {
    let latest = &opened.tabs[opened.tabs.len().saturating_sub(MAX_OPENED)..];
    let is_listed =
        |tab: &&Tab| tab.id == opened.from || (opened.has_grown && latest.contains(&tab.id));
    let rows: Vec<&Tab> = all.iter().filter(is_listed).collect();
    let width = WIDTH.min(window - 2. * find::EDGE_INSET) - 2. * INSET;
    let rows_view =
        rows.iter().enumerate().map(|(index, tab)| tab_row(notices, opened, tab, index, width));
    let (by, spring, opacity) = match opened.swipe {
        Swipe::None => (0., GROW, 1.),
        Swipe::By(by) => (by, FOLLOW, 1.),
        Swipe::Off(_) => (WIDTH + 2. * find::EDGE_INSET, OFF, 0.),
    };
    let newest = all.iter().find(|tab| opened.tabs.last() == Some(&tab.id));
    solid(panel(el(), OPENED_KEY, window + by, top, rows.len().max(1)))
        .role("status")
        .label(format!("Opened {}", newest.map_or("a tab", |tab| tabs::title_of(&tab.title))))
        .motion(spring)
        .opacity(opacity)
        .clip_rounded(RADIUS)
        .on_hover_change(|ui: &mut Ui, on, _| ui.notices.hold(on))
        .children(rows_view)
}

/// Under the find bar, if that's open.
pub fn view(notices: &Notices, all: &[Tab], window: f32, finds: bool) -> Vec<El> {
    let top = find::EDGE_INSET + if finds { find::HEIGHT + 8. } else { 0. };
    let again = notices.again.map(|(action, _)| again(action, window, top));
    let opened = notices.opened.as_ref().map(|shown| opened(notices, shown, all, window, top));
    again.into_iter().chain(opened).collect()
}
