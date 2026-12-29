//! The column the window's pages sit in, and how it gets from one to another. The browser has the
//! pages and the pictures of those that aren't there, and moves them to where this says: they
//! aren't part of what the UI draws, which would be all of the window, each frame.

pub mod back;
pub mod edge;

use rune::{El, Spring, Transition, el};

use crate::{
    mark::MARK,
    rect::Rect,
    stand_in::{FAINT, MARK_SIZE},
    style::{place, rgba},
    swipe::snapped,
};

/// Between two pages.
pub const GAP: f32 = 24.;
/// How far off a page starts, of its length the way it goes, and the least and most that comes to.
const THROW: f32 = 0.16;
const THROW_RANGE: (f32, f32) = (80., 180.);
/// One that takes over from a page that closed, which has to be seen going.
const CLOSE_THROW: f32 = 0.5;
/// How fast what's left of the way goes: to a third in one over this many seconds.
const SPEED: f64 = 15.;
const DROP_SPEED: f64 = 9.;
/// How far off a new tab starts, of the page's height, and the page that it's dropped for.
const OPEN_THROW: f32 = 0.42;
const TIME: f64 = 0.5;
/// How long after a page set out something that opens on it still came with it.
const SETS_OUT: f64 = 0.1;
/// What a page that closed drops back to, and how dark it is by then.
const FAR: f32 = 0.84;
const FAR_DARKNESS: f32 = 0.75;
pub const RADIUS: f32 = 12.;
const SHADOW: f32 = 0.45;
/// The dark New Tab page's.
const NEW_TAB: u32 = 0x1e1e1eff;
/// The sheet of the page that closed.
pub const CLOSED: &str = "closed";

/// Which way the window goes to another page: along the column, or along a row of the pins that are
/// on top of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Up,
    Down,
    Left,
    Right,
}

impl Way {
    pub fn vertical(is_down: bool) -> Self {
        if is_down { Self::Down } else { Self::Up }
    }

    pub fn is_sideways(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    /// Where the page it goes to is, from the one it leaves.
    fn toward(self) -> (f32, f32) {
        match self {
            Self::Up => (0., -1.),
            Self::Down => (0., 1.),
            Self::Left => (-1., 0.),
            Self::Right => (1., 0.),
        }
    }
}

/// How the window came to show another page. In fiber_ui.h's order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    Switched,
    Closed,
    Reopened,
    /// It's a new tab.
    Opened,
    /// Back from a new tab that nothing was opened in, which falls.
    Dropped,
}

struct Moving {
    how: How,
    way: Way,
    /// Where they both show.
    area: Rect,
    /// From when it's first drawn, however long the browser takes to get there.
    since: Option<f64>,
    /// How far off the page that's come starts.
    from: f32,
}

#[derive(Default)]
pub struct Column {
    pub now: f64,
    /// For a user who would rather that things didn't move.
    pub still: bool,
    /// Whether the next page comes from its edge at the bottom of the window.
    pub comes_from_edge: bool,
    /// How many times the window has gone to another page.
    pub trips: u32,
    /// The tab that the new tab which was left was opened from, for as long as that's going.
    left_from: Option<i32>,
    moving: Option<Moving>,
}

/// Where the browser puts all of what an area shows, and how round its corners are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub rect: Rect,
    pub radius: f32,
}

/// What the browser draws of a page that isn't there, or over or under one that is.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    /// What it's of, which is the same for as long as it's there.
    pub key: String,
    pub tab: Option<i32>,
    pub placed: Placed,
    pub opacity: f32,
    /// How much of the page's picture there is over the page, from 0 to 1.
    pub picture: f32,
    pub dimming: f32,
    /// How bright its edge is, for one as dark as what's behind it.
    pub edge: f32,
    pub shadow: f32,
    /// Under the pages rather than over them.
    pub is_behind: bool,
}

impl Sheet {
    fn new(key: impl Into<String>, placed: Placed) -> Self {
        let (key, opacity) = (key.into(), 1.);
        let (picture, dimming, edge, shadow) = (0., 0., 0., 0.);
        Self { key, tab: None, placed, opacity, picture, dimming, edge, shadow, is_behind: false }
    }
}

/// The pages that have come, and the ones that have been left, if they're still there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub front: Placed,
    pub left: Option<Placed>,
}

fn away(area: Rect, (x, y): (f32, f32)) -> Placed {
    let (x, y) = (snapped(x), snapped(y));
    let radius = RADIUS.min(x.abs().max(y.abs()));
    Placed { rect: Rect { x: area.x + x, y: area.y + y, ..area }, radius }
}

/// About its middle.
fn far(area: Rect, scale: f32) -> Placed {
    let (w, h) = (area.w * scale, area.h * scale);
    let rect = Rect { x: area.x + (area.w - w) / 2., y: area.y + (area.h - h) / 2., w, h };
    Placed { rect, radius: RADIUS }
}

/// How far off the next page starts, for pages that long the way it goes.
fn throw(length: f32) -> f32 {
    (length * THROW).clamp(THROW_RANGE.0, THROW_RANGE.1)
}

fn mix(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

impl Moving {
    fn time(&self, now: f64) -> f64 {
        self.since.map_or(0., |since| now - since)
    }

    /// How much of the way is behind it, from 0 to 1.
    fn share(&self, now: f64, speed: f64) -> f32 {
        1. - (-speed * self.time(now)).exp() as f32
    }

    /// How far from its place the page that's come is.
    fn offset(&self, now: f64) -> (f32, f32) {
        let ((x, y), by) = (self.way.toward(), self.from * (1. - self.share(now, SPEED)));
        (x * by, y * by)
    }

    fn frame(&self, now: f64) -> Frame {
        let (area, (x, y)) = (self.area, self.offset(now));
        let (across, down) = self.way.toward();
        let step = (across * (area.w + GAP), down * (area.h + GAP));
        let back = |share: f32| (-step.0 * share, -step.1 * share);
        match self.how {
            How::Switched | How::Opened => Frame {
                front: away(area, (x, y)),
                left: Some(away(area, (x - step.0, y - step.1))),
            },
            How::Closed | How::Dropped => Frame { front: away(area, (x, y)), left: None },
            How::Reopened => Frame {
                front: far(area, mix(FAR, 1., self.share(now, DROP_SPEED))),
                left: Some(away(area, back(self.share(now, DROP_SPEED)))),
            },
        }
    }

    /// Where the page that was left is, or what's in its place.
    fn left(&self, now: f64) -> Placed {
        match (self.how, self.frame(now).left) {
            (_, Some(left)) => left,
            // The new tab that nothing was opened in, under the page that's come.
            (How::Dropped, None) => away(self.area, (0., self.offset(now).1 + self.area.h + GAP)),
            (_, None) => far(self.area, mix(1., FAR, self.share(now, DROP_SPEED))),
        }
    }

    /// The part of the area that the page in front, or the one that's leaving over it, isn't on.
    fn uncovered(&self, now: f64) -> Rect {
        let area = self.area;
        let over = match self.frame(now) {
            Frame { front, left: None } => front.rect,
            Frame { left: Some(left), .. } => left.rect,
        };
        let (top, bottom) = (over.y.max(area.y), over.bottom().min(area.bottom()));
        if over.y > area.y {
            Rect { h: (top - area.y).max(0.), ..area }
        } else {
            Rect { y: bottom, h: (area.bottom() - bottom).max(0.), ..area }
        }
    }
}

impl Column {
    /// `left_from` is the tab that the page that's left was opened from, if it's a new tab.
    pub fn go(&mut self, how: How, way: Way, area: Rect, left_from: Option<i32>) {
        self.left_from = left_from;
        self.trips += 1;
        let is_shown = area.w > 0. && area.h > 0.;
        let from_edge = std::mem::take(&mut self.comes_from_edge) && way == Way::Down;
        let from = match how {
            How::Switched if from_edge => area.h - edge::SHOWN,
            How::Switched if way.is_sideways() => throw(area.w),
            How::Switched => throw(area.h),
            How::Closed => area.h * CLOSE_THROW,
            How::Reopened => 0.,
            How::Opened | How::Dropped => area.h * OPEN_THROW,
        };
        let moving = Moving { how, way, area, since: None, from };
        self.moving = (!self.still && is_shown).then_some(moving);
    }

    /// Has the pages be where they're going.
    pub fn stop(&mut self) {
        self.moving = None;
    }

    /// Whether the pages are anywhere but where they belong.
    pub fn is_away(&self) -> bool {
        self.moving.is_some()
    }

    pub fn is_moving(&self) -> bool {
        self.moving.is_some()
    }

    /// As a frame is drawn.
    pub fn step(&mut self) {
        let now = self.now;
        if let Some(moving) = &mut self.moving {
            let since = *moving.since.get_or_insert(now);
            if self.still || now - since >= TIME {
                self.moving = None;
            }
        }
    }

    /// Where the pages are, unless it's just where they belong.
    pub fn frame(&self) -> Option<Frame> {
        self.moving.as_ref().map(|moving| moving.frame(self.now))
    }

    /// Whether there's something here that the UI draws, which moves.
    pub fn draws(&self) -> bool {
        self.drops() || self.leaving_new_tab().is_some()
    }

    /// Whether the page that was left is a new tab that falls, which the UI draws.
    pub fn drops(&self) -> bool {
        self.moving.as_ref().is_some_and(|moving| moving.how == How::Dropped)
    }

    /// Whether the page has only now come.
    pub fn sets_out(&self) -> bool {
        self.moving.as_ref().is_some_and(|moving| moving.time(self.now) < SETS_OUT)
    }

    /// Where the page that's come is, or the one that was left, unless `window` is more than what
    /// moves, as it is with a split.
    pub fn place(&self, is_left: bool, window: (f32, f32)) -> Option<Placed> {
        let moving = self.moving.as_ref().filter(|it| (it.area.w, it.area.h) == window)?;
        Some(if is_left { moving.left(self.now) } else { moving.frame(self.now).front })
    }

    /// The tab that the new tab which is going was opened from, and where that is.
    pub fn leaving_new_tab(&self) -> Option<(i32, Rect)> {
        let (moving, from) = (self.moving.as_ref()?, self.left_from?);
        Some((from, moving.left(self.now).rect))
    }

    /// How far off what goes over the page is, to stay with it.
    pub fn offset(&self) -> (f32, f32) {
        let (x, y) = self.moving.as_ref().map_or((0., 0.), |moving| moving.offset(self.now));
        (snapped(x), snapped(y))
    }
}

/// What goes with the pages: the one that closed, which drops back, and the dark over one that
/// comes back from there.
pub fn sheets(column: &Column) -> Vec<Sheet> {
    let Some(moving) = &column.moving else {
        return vec![];
    };
    let (area, frame) = (moving.area, moving.frame(column.now));
    let share = moving.share(column.now, DROP_SPEED);
    let behind = |key: &str, placed: Placed| Sheet { is_behind: true, ..Sheet::new(key, placed) };
    let ground = Sheet { dimming: 1., ..behind("ground", Placed { rect: area, radius: 0. }) };
    match moving.how {
        How::Switched | How::Opened | How::Dropped => vec![],
        How::Closed => {
            let closed = Sheet {
                picture: 1.,
                dimming: FAR_DARKNESS * share,
                ..behind(CLOSED, moving.left(column.now))
            };
            vec![ground, closed, Sheet { shadow: SHADOW, ..behind("shadow", frame.front) }]
        }
        How::Reopened => {
            // Only where the page that leaves over it doesn't have it covered.
            let (front, shown) = (frame.front.rect, moving.uncovered(column.now));
            let (top, bottom) = (front.y.max(shown.y), front.bottom().min(shown.bottom()));
            let rect = Rect { y: top, h: (bottom - top).max(0.), ..front };
            let dark = Sheet::new("dark", Placed { rect, radius: 0. });
            vec![ground, Sheet { dimming: FAR_DARKNESS * (1. - share), ..dark }]
        }
    }
}

/// The new tab that nothing was opened in, which falls away as empty as it was.
pub fn view(column: &Column) -> Option<El> {
    let moving = column.moving.as_ref().filter(|moving| moving.how == How::Dropped)?;
    let now = column.now;
    let shown = moving.uncovered(now);
    let inside =
        |rect: Rect| place(el(), Rect { x: rect.x - shown.x, y: rect.y - shown.y, ..rect });
    let Placed { rect, radius } = moving.left(now);
    let mark = rune::icon(&MARK, MARK_SIZE).color(rgba(FAINT));
    let tab = inside(rect).radius(radius).fill(rgba(NEW_TAB)).center().child(mark);
    Some(
        place(el(), shown)
            .key("column")
            .transition(Transition::none())
            .instant_changes()
            .motion(Spring::NONE)
            .clip_rounded(0.)
            .child(tab.motion(Spring::NONE)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect { x: 0., y: 0., w: 1000., h: 800. };

    fn column(how: How, is_down: bool) -> Column {
        let mut column = Column::default();
        column.go(how, Way::vertical(is_down), AREA, Some(7));
        column.now = 5.;
        column.step();
        column
    }

    fn after(column: &mut Column, time: f64) -> Frame {
        column.now = 5. + time;
        column.step();
        column.frame().expect("it's moving")
    }

    #[test]
    fn starts_near_the_end_however_late_its_first_frame_is() {
        for (is_down, sign) in [(true, 1.), (false, -1.)] {
            let mut column = column(How::Switched, is_down);
            let Frame { front, left } = after(&mut column, 0.);
            assert_eq!(front.rect.y, sign * 128.);
            let left = left.expect("it's still there").rect;
            assert_eq!(left.y, front.rect.y - sign * 824., "they keep their distance");
            let shown = 800. - front.rect.y.abs();
            assert!(shown > 0.8 * AREA.h, "{shown}");
        }
    }

    #[test]
    fn settles_soon_and_never_turns_back() {
        for how in [How::Switched, How::Closed] {
            let mut column = column(how, true);
            let mut last = f32::MAX;
            for frame in 0..60 {
                let y = after(&mut column, f64::from(frame) / 125.).front.rect.y;
                assert!(y <= last && y >= 0., "{how:?}: {y} after {last}");
                last = y;
            }
            assert!(last < 0.5, "{how:?}: {last}");
            column.now += 0.1;
            column.step();
            assert!(!column.is_away() && column.frame().is_none() && column.offset() == (0., 0.));
        }
    }

    #[test]
    fn covers_what_closed_from_the_way_it_goes() {
        for is_down in [true, false] {
            let mut column = column(How::Closed, is_down);
            let covered = |column: &Column| {
                let shown = column.moving.as_ref().unwrap().uncovered(column.now);
                (shown.y, shown.bottom())
            };
            assert_eq!(covered(&column), if is_down { (0., 400.) } else { (400., 800.) });
            after(&mut column, 0.2);
            let (top, bottom) = covered(&column);
            assert!(bottom - top < 30., "{top} to {bottom}");
        }
    }

    #[test]
    fn brings_back_from_afar_under_the_page_it_leaves() {
        let mut column = column(How::Reopened, true);
        let Frame { front, left } = after(&mut column, 0.);
        assert_eq!(front.rect.w, FAR * AREA.w);
        assert_eq!(left.map(|left| left.rect), Some(AREA));
        let Frame { front, left } = after(&mut column, 0.45);
        assert!(front.rect.w > 0.99 * AREA.w);
        assert!(left.unwrap().rect.bottom() < 0., "gone off the top");
    }

    #[test]
    fn a_new_tab_goes_with_what_is_on_it() {
        for (how, is_down) in [(How::Switched, false), (How::Dropped, false)] {
            let mut column = column(how, is_down);
            let (from, rect) = column.leaving_new_tab().expect("it's on its way");
            let front = after(&mut column, 0.).front.rect;
            assert_eq!(
                (from, rect.y),
                (7, front.y + AREA.h + GAP),
                "right after the page that's come"
            );
            column.now += 1.;
            column.step();
            assert_eq!(column.leaving_new_tab(), None);
        }
    }

    #[test]
    fn dropping_one_is_the_same_way_back() {
        let from = |how, is_down| after(&mut column(how, is_down), 0.).front.rect.y;
        assert_eq!(from(How::Dropped, false), -from(How::Opened, true));
    }

    #[test]
    fn pins_in_a_row_go_sideways() {
        for (way, sign) in [(Way::Right, 1.), (Way::Left, -1.)] {
            let mut column = Column::default();
            column.go(How::Switched, way, AREA, None);
            column.now = 5.;
            column.step();
            let Frame { front, left } = after(&mut column, 0.);
            let left = left.expect("it's still there").rect;
            assert_eq!((front.rect.x, front.rect.y), (sign * 160., 0.));
            assert_eq!((left.x, left.y), (front.rect.x - sign * 1024., 0.));
        }
    }

    #[test]
    fn cuts_for_those_who_would_rather() {
        let mut column = Column { still: true, ..Column::default() };
        column.go(How::Switched, Way::Down, AREA, None);
        assert!(!column.is_moving());
    }
}
