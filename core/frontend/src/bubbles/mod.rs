//! The windows extensions open: for each a bubble with the extension's icon, over the page, and its
//! own page in a panel beside that. The browser puts the page there.

mod layout;

use std::collections::VecDeque;

use rune::{
    Anim, Color, Drag, El, Phase, Pixels, Spring, SpringPair, SurfaceFit, Transition, Tx, el, row,
    text,
};

use crate::{
    icons::{CLOSE, PUZZLE},
    panel::HEADING,
    rect::Rect,
    style::{glass_border, glass_fill, ink, place, rgba, solid, weigh},
    ui::Ui,
};
use layout::{Anchor, CLOSE_OFFSET, DIAMETER, MARGIN};

pub const RADIUS: f32 = DIAMETER / 2.;
pub const PANEL_RADIUS: f32 = 22.;
/// Around the page.
const RIM: f32 = 6.;
pub const PAGE_RADIUS: f32 = PANEL_RADIUS - RIM;
/// Of what's over the page when it isn't the extension's own: its site.
const SITE: f32 = 26.;
const GAP: f32 = 8.;
const ICON: f32 = 22.;
/// However little the extension asks for, or there's room for.
const LEAST: (f32, f32) = (240., 200.);
/// How far the pointer moves before it's dragging rather than pressing.
const THRESHOLD: f32 = 3.;

const COME: Spring = Spring::new(0.35, 0.3);
const GROW: Spring = Spring::new(0.32, 0.2);
const PANEL_COMES: Spring = Spring::new(0.18, 0.);
const PANEL_GOES: Spring = Spring::new(0.14, 0.);

pub fn key(id: i32) -> String {
    format!("bubble-{id}")
}

pub fn close_key(id: i32) -> String {
    format!("bubble-{id}-close")
}

pub fn panel_key(id: i32) -> String {
    format!("bubble-{id}-panel")
}

/// What the browser says of one.
#[derive(Clone, Default)]
pub struct Window {
    pub title: String,
    /// Empty for the extension's own page.
    pub site: String,
    pub icon: Option<Pixels>,
    /// Its page's, as the extension asked.
    pub size: (f32, f32),
}

struct Bubble {
    id: i32,
    window: Window,
    anchor: Anchor,
    is_shown: bool,
    is_open: bool,
    /// While it's dragged, where its center was.
    dragged_from: Option<(f32, f32)>,
}

/// By its ID.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// The user opened its panel, or it closed for another's.
    Open(i32, bool),
    Close(i32),
}

#[derive(Default)]
pub struct Bubbles {
    pub events: VecDeque<Event>,
    bubbles: Vec<Bubble>,
    /// The page's size, and what's in the bubbles' way.
    room: ((f32, f32), Vec<Rect>),
    /// Whether something covers the window, where a panel's page would be over it.
    is_covered: bool,
    /// While a page is in full screen by itself.
    pub is_hidden: bool,
}

impl Bubbles {
    pub fn set_window(&mut self, id: i32, window: Window) {
        if let Some(bubble) = self.get_mut(id) {
            bubble.window = window;
            return;
        }
        let (size, obstacles) = &self.room;
        let centers: Vec<_> = self.bubbles.iter().map(|it| it.anchor.center(*size)).collect();
        self.bubbles.push(Bubble {
            id,
            window,
            anchor: Anchor::new(layout::free_spot(&centers, obstacles, *size), *size),
            is_shown: false,
            is_open: false,
            dragged_from: None,
        });
    }

    pub fn remove(&mut self, id: i32) {
        self.bubbles.retain(|bubble| bubble.id != id);
    }

    /// Shows its bubble with its panel open, closing any other, or closed.
    pub fn show(&mut self, id: i32, is_open: bool) {
        for bubble in &mut self.bubbles {
            if bubble.id == id {
                (bubble.is_shown, bubble.is_open) = (true, is_open);
            } else if is_open && std::mem::take(&mut bubble.is_open) {
                self.events.push_back(Event::Open(bubble.id, false));
            }
        }
    }

    /// Returns whether that's a change.
    pub fn set_room(&mut self, size: (f32, f32), obstacles: Vec<Rect>, is_covered: bool) -> bool {
        let room = (size, obstacles);
        let changed =
            !self.bubbles.is_empty() && (self.room != room || self.is_covered != is_covered);
        (self.room, self.is_covered) = (room, is_covered);
        changed
    }

    pub fn shows_anything(&self) -> bool {
        !self.is_hidden && self.bubbles.iter().any(|bubble| bubble.is_shown)
    }

    /// The keys of their glass, and its corner radius.
    pub fn glass_keys(&self) -> impl Iterator<Item = (String, f32)> {
        self.bubbles
            .iter()
            .flat_map(|bubble| [(key(bubble.id), RADIUS), (panel_key(bubble.id), PANEL_RADIUS)])
    }

    fn get_mut(&mut self, id: i32) -> Option<&mut Bubble> {
        self.bubbles.iter_mut().find(|bubble| bubble.id == id)
    }

    /// The middle of each one's icon, out of the way of what they keep clear of.
    fn centers(&self) -> Vec<(f32, f32)> {
        let ((_, height), obstacles) = &self.room;
        let wanted: Vec<_> = self.bubbles.iter().map(|it| it.anchor.center(self.room.0)).collect();
        let lowest = height - MARGIN - RADIUS;
        layout::clear(&wanted, obstacles).into_iter().map(|(x, y)| (x, y.min(lowest))).collect()
    }

    fn panel(&self, bubble: &Bubble, (x, y): (f32, f32)) -> Rect {
        let (width, height) = self.room.0;
        let size = &bubble.window.size;
        let above = if bubble.window.site.is_empty() { 0. } else { SITE };
        let size = (size.0.max(LEAST.0) + 2. * RIM, size.1.max(LEAST.1) + 2. * RIM + above);
        let circle = Rect { x: x - RADIUS, y: y - RADIUS, w: DIAMETER, h: DIAMETER };
        let bounds = Rect { x: 0., y: 0., w: width, h: height }.inset(MARGIN, MARGIN);
        let rect = layout::panel(size, circle, bounds, GAP, LEAST.0 + 2. * RIM);
        Rect { x: rect.x.round(), y: rect.y.round(), w: rect.w.round(), h: rect.h.round() }
    }

    /// Where its page goes over the page, whether or not its panel is open.
    pub fn page(&self, id: i32) -> Option<Rect> {
        let index = self.bubbles.iter().position(|bubble| bubble.id == id)?;
        let bubble = &self.bubbles[index];
        let above = if bubble.window.site.is_empty() { 0. } else { SITE };
        let rect = self.panel(bubble, self.centers()[index]).inset(RIM, RIM);
        Some(Rect { y: rect.y + above, h: rect.h - above, ..rect })
    }

    fn drag(&mut self, id: i32, center: (f32, f32), drag: &Drag) {
        let size = self.room.0;
        let Some(bubble) = self.get_mut(id) else {
            return;
        };
        match drag.phase {
            Phase::Move if bubble.dragged_from.is_some() || drag.dx.hypot(drag.dy) > THRESHOLD => {
                let from = *bubble.dragged_from.get_or_insert(center);
                bubble.anchor = Anchor::new((from.0 + drag.dx, from.1 + drag.dy), size);
            }
            Phase::Up if bubble.dragged_from.take().is_none() && !drag.cancelled() => {
                let is_open = !bubble.is_open;
                self.events.push_back(Event::Open(id, is_open));
                self.show(id, is_open);
            }
            _ => {}
        }
    }
}

fn capsule(bubbles: &Bubbles, bubble: &Bubble, center: (f32, f32)) -> El {
    let id = bubble.id;
    let height = if bubble.is_open { DIAMETER + CLOSE_OFFSET } else { DIAMETER };
    // It grows toward the middle, along the panel.
    let grows_down = center.1 < bubbles.room.0.1 / 2.;
    let top = if grows_down { center.1 - RADIUS } else { center.1 + RADIUS - height };
    let rect = Rect { x: center.0 - RADIUS, y: top, w: DIAMETER, h: height };
    let end = |is_at_top: bool| {
        let y = if is_at_top { 0. } else { height - DIAMETER };
        row().absolute(0., y).size(DIAMETER, DIAMETER).center()
    };
    let icon = match &bubble.window.icon {
        Some(icon) => el().size(ICON, ICON).pixels_fit(icon, SurfaceFit::Fit),
        None => rune::icon(&PUZZLE, ICON).color(ink(0x99)),
    };
    let close = bubble.is_open.then(|| {
        let button = row()
            .key(close_key(id))
            .label("Close")
            .size(26., 26.)
            .center()
            .radius(13.)
            .hover_fill(ink(0x24))
            .on_press(move |ui: &mut Ui| ui.bubbles.events.push_back(Event::Close(id)))
            .child(rune::icon(&CLOSE, 10.).color(ink(0x99)));
        end(!grows_down).key("close").transition(Transition::opacity()).child(button)
    });
    let is_dragged = bubble.dragged_from.is_some();
    solid(place(el(), rect))
        .key(key(id))
        .label(bubble.window.title.as_str())
        .help(bubble.window.title.as_str())
        .motion(GROW)
        .frame_motion(if is_dragged { Anim::INSTANT } else { GROW.into() })
        .scale(if is_dragged { 1.08 } else { 1. })
        .scale_motion(GROW)
        .radius(RADIUS)
        .fill(glass_fill())
        .border(1., glass_border())
        .shadow(8., 28., rgba(0x0000004d))
        .transition(
            Transition::scale(0.4)
                .combined(Transition::opacity())
                .springs(SpringPair::new(COME, PANEL_GOES)),
        )
        .on_drag(move |ui: &mut Ui, drag: &mut Drag, tx: &mut Tx| {
            tx.animated();
            ui.bubbles.drag(id, center, drag);
        })
        .child(end(grows_down).key("icon").child(icon))
        .children(close)
}

fn panel(bubbles: &Bubbles, bubble: &Bubble, center: (f32, f32)) -> El {
    let rect = bubbles.panel(bubble, center);
    let site = (!bubble.window.site.is_empty()).then(|| {
        let words = text(bubble.window.site.as_str())
            .font(weigh(HEADING, 500.))
            .color(ink(0x99))
            .max_lines(1)
            .truncate();
        row().absolute(12., RIM).size(rect.w - 24., SITE).center().child(words)
    });
    let view = solid(place(el(), rect));
    // The browser moves its page at once.
    let is_dragging = bubbles.bubbles.iter().any(|bubble| bubble.dragged_from.is_some());
    let view = if is_dragging { view.instant_changes() } else { view };
    view.key(panel_key(bubble.id))
        .radius(PANEL_RADIUS)
        .continuous_corners()
        .fill(glass_fill())
        .border(1., glass_border())
        .shadow(10., 40., rgba(0x00000073))
        .transition(Transition::opacity().springs(SpringPair::new(PANEL_COMES, PANEL_GOES)))
        .children(site)
        // Under the page, which may not draw a background of its own.
        .child(
            place(el(), {
                let above = if bubble.window.site.is_empty() { 0. } else { SITE };
                Rect { x: RIM, y: RIM + above, w: rect.w - 2. * RIM, h: rect.h - 2. * RIM - above }
            })
            .radius(PAGE_RADIUS)
            .fill(Color::WHITE),
        )
}

pub fn view(bubbles: &Bubbles) -> Vec<El> {
    let centers = bubbles.centers();
    let is_shown = |bubble: &Bubble| bubble.is_shown && !bubbles.is_hidden;
    let shown = || bubbles.bubbles.iter().zip(&centers).filter(|(bubble, _)| is_shown(bubble));
    let open = shown().filter(|(bubble, _)| bubble.is_open && !bubbles.is_covered);
    // Panels under bubbles, in case one has to cover its own.
    open.map(|(bubble, center)| panel(bubbles, bubble, *center))
        .chain(shown().map(|(bubble, center)| capsule(bubbles, bubble, *center)))
        .collect()
}
