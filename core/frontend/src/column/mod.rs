//! The column the window's pages sit in, and how it gets from one to another (.agents/COLUMN.md).
//! The browser has the pages, and moves them to where this says. A page that has closed is a
//! picture, which this draws.

pub mod back;
pub mod edge;

use rune::{El, Pixels, Spring, SurfaceFit, Transition, el};

use crate::{
    mark::MARK,
    rect::Rect,
    stand_in::{FAINT, MARK_SIZE},
    style::{place, rgba},
    swipe::snapped,
};

/// Between two pages.
pub const GAP: f32 = 24.;
/// How far off a page starts, of the page's height, and the least and most that comes to.
const THROW: f32 = 0.16;
const THROW_RANGE: (f32, f32) = (80., 180.);
/// One that takes over from a page that closed, which has to be seen going.
const CLOSE_THROW: f32 = 0.5;
/// How fast what's left of the way goes: to a third in one over this many seconds.
const SPEED: f64 = 15.;
const DROP_SPEED: f64 = 9.;
/// How far short of its place a new tab stops, so that the end of the page before it is in sight,
/// and how far off it starts, of the page's height.
pub const SHORT: f32 = 78.;
const OPEN_THROW: f32 = 0.42;
const TIME: f64 = 0.5;
/// What a page that closed drops back to, and how dark it is by then.
const FAR: f32 = 0.84;
const FAR_DARKNESS: f32 = 0.75;
pub const RADIUS: f32 = 12.;
const SHADOW: f32 = 0.45;
/// The dark New Tab page's.
const NEW_TAB: u32 = 0x1e1e1eff;
const SHADOW_BLUR: f32 = 40.;

/// How the window came to show another page. In fiber_ui.h's order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    Switched,
    Closed,
    Reopened,
    /// It's a new tab, which stops short of its place until something's opened in it.
    Opened,
    /// Back from one of those, which nothing was.
    Dropped,
}

struct Moving {
    how: How,
    /// Whether the page that's come is from further down.
    is_down: bool,
    /// Where they both show.
    area: Rect,
    /// Of the one that closed.
    picture: Option<Pixels>,
    /// From when it's first drawn, however long the browser takes to get there.
    since: Option<f64>,
    /// How far off the page that's come starts, and stops.
    from: f32,
    to: f32,
}

#[derive(Default)]
pub struct Column {
    pub now: f64,
    /// For a user who would rather that things didn't move.
    pub still: bool,
    /// Whether the next page comes from its edge at the bottom of the window.
    pub comes_from_edge: bool,
    moving: Option<Moving>,
}

/// Where the browser puts all of what an area shows, and how round its corners are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub rect: Rect,
    pub radius: f32,
}

/// The pages that have come, and the ones that have been left, if they're still there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub front: Placed,
    pub left: Option<Placed>,
}

fn away(area: Rect, by: f32) -> Placed {
    let by = snapped(by);
    let radius = RADIUS.min(by.abs());
    Placed { rect: Rect { y: area.y + by, ..area }, radius }
}

/// About its middle.
fn far(area: Rect, scale: f32) -> Placed {
    let (w, h) = (area.w * scale, area.h * scale);
    let rect = Rect { x: area.x + (area.w - w) / 2., y: area.y + (area.h - h) / 2., w, h };
    Placed { rect, radius: RADIUS }
}

/// How far off the next of two pages that tall starts.
fn throw(height: f32) -> f32 {
    (height * THROW).clamp(THROW_RANGE.0, THROW_RANGE.1)
}

fn mix(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

impl Moving {
    fn time(&self, now: f64) -> f64 {
        self.since.map_or(0., |since| now - since)
    }

    fn sign(&self) -> f32 {
        if self.is_down { 1. } else { -1. }
    }

    /// How much of the way is behind it, from 0 to 1.
    fn share(&self, now: f64, speed: f64) -> f32 {
        1. - (-speed * self.time(now)).exp() as f32
    }

    /// How far from its place the page that's come is.
    fn offset(&self, now: f64) -> f32 {
        self.sign() * mix(self.from, self.to, self.share(now, SPEED))
    }

    fn frame(&self, now: f64) -> Frame {
        let (area, offset) = (self.area, self.offset(now));
        let step = self.sign() * (area.h + GAP);
        match self.how {
            How::Switched | How::Opened => {
                Frame { front: away(area, offset), left: Some(away(area, offset - step)) }
            }
            How::Closed | How::Dropped => Frame { front: away(area, offset), left: None },
            How::Reopened => Frame {
                front: far(area, mix(FAR, 1., self.share(now, DROP_SPEED))),
                left: Some(away(area, -step * self.share(now, DROP_SPEED))),
            },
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
    pub fn go(&mut self, how: How, is_down: bool, area: Rect, picture: Option<Pixels>) {
        let is_shown = area.w > 0. && area.h > 0.;
        let from_edge = std::mem::take(&mut self.comes_from_edge) && is_down;
        let (from, to) = match how {
            How::Switched if from_edge => (area.h - edge::SHOWN, 0.),
            How::Switched => (throw(area.h), 0.),
            How::Closed => (area.h * CLOSE_THROW, 0.),
            How::Reopened => (0., 0.),
            How::Opened => (area.h * OPEN_THROW, SHORT),
            How::Dropped => (area.h + GAP - SHORT, 0.),
        };
        let moving = Moving { how, is_down, area, picture, since: None, from, to };
        self.moving = (!self.still && is_shown).then_some(moving);
    }

    /// Something was opened in the new tab, which goes the rest of the way.
    pub fn finish(&mut self) {
        let now = self.now;
        if let Some(moving) = self.moving.as_mut().filter(|moving| moving.to != 0.) {
            moving.from = moving.offset(now).abs();
            (moving.to, moving.since) = (0., None);
        }
    }

    /// Whether a new tab is short of its place, or on its way to be.
    pub fn stops_short(&self) -> bool {
        self.moving.as_ref().is_some_and(|moving| moving.to != 0.)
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
        let is_there = |moving: &Moving| moving.to != 0. && moving.time(self.now) >= TIME;
        self.moving.as_ref().is_some_and(|moving| !is_there(moving))
    }

    /// As a frame is drawn.
    pub fn step(&mut self) {
        let now = self.now;
        if let Some(moving) = &mut self.moving {
            let since = *moving.since.get_or_insert(now);
            if self.still || (now - since >= TIME && moving.to == 0.) {
                self.moving = None;
            }
        }
    }

    /// Where the pages are, unless it's just where they belong.
    pub fn frame(&self) -> Option<Frame> {
        self.moving.as_ref().map(|moving| moving.frame(self.now))
    }

    /// How far down what goes over the page is, to stay with it.
    pub fn offset(&self) -> f32 {
        snapped(self.moving.as_ref().map_or(0., |moving| moving.offset(self.now)))
    }
}

/// What's behind the page in front, as far as that isn't over it: the page that closed, dropping
/// back, or the dark over one that comes back from there.
pub fn view(column: &Column) -> Option<El> {
    let (moving, now) = (column.moving.as_ref()?, column.now);
    if let How::Switched | How::Opened = moving.how {
        return None;
    }
    let (area, shown) = (moving.area, moving.uncovered(now));
    let share = moving.share(now, DROP_SPEED);
    let inside =
        |rect: Rect| place(el(), Rect { x: rect.x - shown.x, y: rect.y - shown.y, ..rect });
    let darkness = |alpha: f32| rgba(0x000000ff).alpha(alpha);
    let what = match moving.how {
        How::Closed => {
            let Placed { rect, radius } = far(area, mix(1., FAR, share));
            let picture = moving
                .picture
                .as_ref()
                .map(|pixels| el().size(rect.w, rect.h).pixels_fit(pixels, SurfaceFit::Fill));
            let dark =
                el().absolute(0., 0.).size(rect.w, rect.h).fill(darkness(FAR_DARKNESS * share));
            let page = inside(rect).clip_rounded(radius).fill(rgba(0x2a2a2eff));
            vec![inside(area).fill(rgba(0x141416ff)), page.children(picture).child(dark)]
        }
        // Falling, as empty as it was.
        How::Dropped => {
            let Placed { rect, radius } = away(area, moving.offset(now) + area.h + GAP);
            let mark = rune::icon(&MARK, MARK_SIZE).color(rgba(FAINT));
            vec![inside(rect).radius(radius).fill(rgba(NEW_TAB)).center().child(mark)]
        }
        _ => {
            let Placed { rect, radius } = moving.frame(now).front;
            vec![inside(rect).radius(radius).fill(darkness(FAR_DARKNESS * (1. - share)))]
        }
    };
    // Of the page that covers it.
    let frame = moving.frame(now);
    let Placed { rect, radius } = frame.left.unwrap_or(frame.front);
    let shadow = inside(rect).radius(radius).shadow(0., SHADOW_BLUR, darkness(SHADOW));
    Some(part(shown, what.into_iter().chain([shadow]).collect()))
}

/// Only what's within `shown` of it, moved as the browser moves the pages: at once.
fn part(shown: Rect, what: Vec<El>) -> El {
    place(el(), shown)
        .key("column")
        .transition(Transition::none())
        .instant_changes()
        .motion(Spring::NONE)
        .clip_rounded(0.)
        .children(what.into_iter().map(|el| el.motion(Spring::NONE)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect { x: 0., y: 0., w: 1000., h: 800. };

    fn column(how: How, is_down: bool) -> Column {
        let mut column = Column::default();
        column.go(how, is_down, AREA, None);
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
            assert!(!column.is_away() && column.frame().is_none() && column.offset() == 0.);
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
    fn a_new_tab_waits_short_of_its_place() {
        let mut column = column(How::Opened, true);
        after(&mut column, 0.6);
        assert!(column.stops_short() && !column.is_moving(), "it draws nothing as it waits");
        let Frame { front, left } = after(&mut column, 9.);
        assert_eq!(front.rect.y, SHORT);
        assert_eq!(left.unwrap().rect.bottom(), SHORT - GAP, "the page before it is in sight");
        column.finish();
        column.step();
        assert_eq!(column.offset(), SHORT, "from where it is");
        column.now += 0.2;
        column.step();
        assert!(column.offset() < 10. && !column.stops_short());
        column.now += 1.;
        column.step();
        assert!(!column.is_away());
    }

    #[test]
    fn dropping_one_carries_on_from_there() {
        let mut opened = column(How::Opened, true);
        let left = after(&mut opened, 1.).left.unwrap().rect;
        let mut dropped = column(How::Dropped, false);
        assert_eq!(after(&mut dropped, 0.).front.rect, left);
    }

    #[test]
    fn cuts_for_those_who_would_rather() {
        let mut column = Column { still: true, ..Column::default() };
        column.go(How::Switched, true, AREA, None);
        assert!(!column.is_moving());
    }
}
