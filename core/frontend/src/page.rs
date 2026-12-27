//! What goes over the page itself: how far it has loaded, and the link the pointer's on.

use rune::{
    Anim, El, Spring, SpringPair, Transition, el, row, text,
    tok::{TextStyle, type_::BODY},
};

use crate::{
    rect::Rect,
    style::{accent, glass_border, glass_fill, place, rgba},
};

const BAR: f32 = 3.;
/// How long a load takes before the bar shows, so that quick ones never show it.
const BAR_DELAY: f64 = 0.5;
/// How long the bar stays full.
const BAR_FULL: f64 = 0.15;
const FILL: Spring = Spring::new(0.2, 0.);
/// Of the status, as another link's takes its place or it gets more room.
const PLACE: Spring = Spring::new(0.3, 0.);

pub const STATUS: f32 = 28.;
const STATUS_TEXT: TextStyle = TextStyle { size: 12., line_height: 16., ..BODY };
/// From the page's edges.
const INSET: f32 = 10.;
/// How near the pointer comes before the status moves out of its way.
const CLEARANCE: f32 = 20.;
/// So that links the pointer only crosses don't flash it.
const SHOW_DELAY: f64 = 0.08;
/// For the pointer to reach the next link.
const HIDE_DELAY: f64 = 0.25;
/// How long the pointer rests on a link before a long URL gets all the room there is.
const EXPAND_DELAY: f64 = 1.6;

const LEFT_KEY: &str = "status-left";
const RIGHT_KEY: &str = "status-right";
pub const STATUS_KEYS: [&str; 2] = [LEFT_KEY, RIGHT_KEY];
pub const BAR_KEY: &str = "load-bar";
pub const FILL_KEY: &str = "load-fill";
pub const GRIP_KEY: &str = "split-grip";

#[derive(Default)]
enum Load {
    #[default]
    Idle,
    Slow {
        progress: f32,
        shows_at: f64,
        shown: bool,
    },
    Done {
        goes_at: f64,
    },
}

#[derive(Default)]
struct Status {
    /// What it's to show, or empty.
    text: String,
    /// What it shows.
    shown: Option<String>,
    /// When it goes from one to the other.
    due: Option<f64>,
    expands_at: Option<f64>,
    expanded: bool,
    on_right: bool,
}

/// Methods that change it return whether it looks any different.
#[derive(Default)]
pub struct Page {
    pub now: f64,
    place: Rect,
    radius: f32,
    load: Load,
    status: Status,
    pointer: Option<(f32, f32)>,
    /// Between a split's pages.
    pub gap: Rect,
}

impl Page {
    pub fn place(&self) -> (Rect, f32) {
        (self.place, self.radius)
    }

    pub fn shows_anything(&self) -> bool {
        self.fill().is_some() || self.status.shown.is_some() || self.gap.w > 0.
    }

    pub fn set_place(&mut self, place: Rect, radius: f32) {
        (self.place, self.radius) = (place, radius);
    }

    /// How much of the bar is full, while it shows.
    fn fill(&self) -> Option<f32> {
        match self.load {
            Load::Slow { progress, shown: true, .. } => Some(progress),
            Load::Done { .. } => Some(1.),
            _ => None,
        }
    }

    pub fn set_loading(&mut self, loading: bool, progress: f32) -> bool {
        let before = self.fill();
        let now = self.now;
        self.load = match self.load {
            Load::Slow { shows_at, shown, .. } if loading => {
                Load::Slow { progress, shows_at, shown }
            }
            _ if loading => Load::Slow { progress, shows_at: now + BAR_DELAY, shown: false },
            Load::Slow { shown: true, .. } => Load::Done { goes_at: now + BAR_FULL },
            Load::Done { goes_at } => Load::Done { goes_at },
            _ => Load::Idle,
        };
        self.fill() != before
    }

    /// Empty has it go after a moment.
    pub fn set_status(&mut self, text: &str) -> bool {
        let status = &mut self.status;
        if status.text == text {
            return false;
        }
        status.text = text.into();
        status.due = None;
        status.expands_at = (!text.is_empty()).then_some(self.now + EXPAND_DELAY);
        match (&mut status.shown, text) {
            (None, "") => {}
            (None, _) => status.due = Some(self.now + SHOW_DELAY),
            (Some(_), "") => status.due = Some(self.now + HIDE_DELAY),
            (Some(shown), _) => {
                *shown = text.into();
                self.keep_clear();
                return true;
            }
        }
        false
    }

    /// At once, as the page goes.
    pub fn hide_status(&mut self) -> bool {
        std::mem::take(&mut self.status).shown.is_some()
    }

    pub fn point(&mut self, at: (f32, f32)) -> bool {
        let before = (self.status.on_right, self.status_width());
        let was_over_gap = self.is_over_gap();
        self.pointer = Some(at);
        if self.status.shown.is_some() {
            self.keep_clear();
        }
        was_over_gap != self.is_over_gap()
            || self.status.shown.is_some() && before != (self.status.on_right, self.status_width())
    }

    fn is_over_gap(&self) -> bool {
        self.pointer.is_some_and(|at| self.gap.contains(at))
    }

    pub fn tick(&mut self) {
        let now = self.now;
        match &mut self.load {
            Load::Slow { shows_at, shown, .. } if now >= *shows_at => *shown = true,
            Load::Done { goes_at } if now >= *goes_at => self.load = Load::Idle,
            _ => {}
        }
        let is_due = |due: &mut Option<f64>| due.take_if(|due| now >= *due).is_some();
        if is_due(&mut self.status.due) {
            if self.status.text.is_empty() {
                self.status = Status::default();
            } else {
                self.status.shown = Some(self.status.text.clone());
                self.keep_clear();
            }
        }
        if is_due(&mut self.status.expands_at) {
            self.status.expanded = true;
        }
    }

    pub fn due(&self) -> Option<f64> {
        let bar = match self.load {
            Load::Slow { shows_at, shown: false, .. } => Some(shows_at),
            Load::Done { goes_at } => Some(goes_at),
            _ => None,
        };
        let status = [self.status.due, self.status.expands_at];
        status.into_iter().chain([bar]).flatten().min_by(f64::total_cmp)
    }

    /// The room for the status left and right of the pointer, if it's as low as the status is.
    fn crowding(&self) -> Option<(f32, f32)> {
        let (x, y) = self.pointer?;
        let clearance = INSET + CLEARANCE;
        let is_low = y > self.place.bottom() - STATUS - clearance;
        is_low.then(|| (x - self.place.x - clearance, self.place.right() - x - clearance))
    }

    /// How wide it can be, out of the pointer's way.
    fn status_width(&self) -> f32 {
        let room = self
            .crowding()
            .map_or(f32::MAX, |(left, right)| if self.status.on_right { right } else { left });
        self.status_limit().min(room).max(STATUS)
    }

    fn status_limit(&self) -> f32 {
        let widest = self.place.w - 2. * INSET;
        if self.status.expanded { widest } else { widest.min(self.place.w / 2.) }
    }

    /// Has the status change corners if the pointer is by the one it's in.
    fn keep_clear(&mut self) {
        if let Some((left, right)) = self.crowding() {
            let (here, there) = if self.status.on_right { (right, left) } else { (left, right) };
            self.status.on_right ^= here < self.status_limit() && there > here;
        }
    }
}

fn status_view(page: &Page) -> Option<El> {
    let shown = page.status.shown.as_ref()?;
    let on_right = page.status.on_right;
    let capsule = row()
        .key(if on_right { RIGHT_KEY } else { LEFT_KEY })
        .h(STATUS)
        .max_w(page.status_width())
        .motion(PLACE)
        .px(12.)
        .items_center()
        .radius(STATUS / 2.)
        .fill(glass_fill())
        .border(1., glass_border())
        .transition(
            Transition::scale(0.9)
                .combined(Transition::opacity())
                .springs(SpringPair::new(Spring::new(0.15, 0.), Spring::new(0.2, 0.))),
        )
        .child(text(shown.as_str()).font(STATUS_TEXT).color(rgba(0xffffffb3)).truncate_middle());
    let line = row()
        .key("status")
        .absolute(page.place.x + INSET, page.place.bottom() - INSET - STATUS)
        .size((page.place.w - 2. * INSET).max(0.), STATUS);
    Some(if on_right { line.justify_end() } else { line }.child(capsule))
}

fn bar_view(page: &Page) -> Option<El> {
    let fill = page.fill()?;
    let width = (page.place.w - 2. * page.radius).max(0.);
    let fill = el()
        .key(FILL_KEY)
        .absolute(0., 0.)
        .size(width * fill, BAR)
        .fill(accent(0xff))
        .frame_motion(FILL)
        .transition(Transition::offset(-width * fill, 0.).springs(SpringPair::new(FILL, FILL)));
    let bar = el()
        .key(BAR_KEY)
        .absolute(page.place.x + page.radius, page.place.y)
        .size(width, BAR)
        .clip_rounded(BAR / 2.)
        .transition(
            Transition::opacity()
                .springs(SpringPair::new(Spring::new(0.01, 0.), Spring::new(0.3, 0.))),
        );
    Some(bar.child(fill))
}

/// The grip in the gap between a split's pages.
pub fn grip(page: &Page) -> Option<El> {
    let (gap, is_hovered) = (page.gap, page.is_over_gap());
    let (w, h) = if is_hovered { (5., 52.) } else { (4., 36.) };
    let rect = Rect { x: gap.x + (gap.w - w) / 2., y: gap.y + (gap.h - h) / 2., w, h };
    (gap.w > 0.).then(|| {
        place(el(), rect)
            .key(GRIP_KEY)
            .radius(w / 2.)
            .fill(rgba(if is_hovered { 0x808080ff } else { 0x80808080 }))
            .frame_motion(Anim::INSTANT)
    })
}

pub fn view(page: &Page) -> Vec<El> {
    bar_view(page).into_iter().chain(status_view(page)).collect()
}
