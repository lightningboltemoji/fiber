//! Where everything on the tab overlay goes, in points from the window's top left. A window with
//! room for it steps back from its page, which is then a card with the list beside it
//! (.agents/COLUMN.md). In a smaller one the list is over the page.

use crate::rect::Rect;

pub const MAX_WIDTH: f32 = 640.;
const SIDE_MARGIN: f32 = 32.;
const MIN_TOP: f32 = 72.;
const BOTTOM_MARGIN: f32 = 24.;
/// How much of the height left free goes above, a little less than below.
const TOP_SHARE: f32 = 0.45;
pub const PANEL_RADIUS: f32 = 26.;
const RIM: f32 = 6.;
pub const FOOTER: f32 = 30. + RIM;

pub const ROW: f32 = 34.;
pub const ROW_STEP: f32 = ROW + 2.;
/// From the panel's edge to its rows.
pub const LIST_INSET: f32 = 10.;

pub const PIN: f32 = 36.;
const SPACING: f32 = 8.;
pub const PIN_STEP: f32 = PIN + SPACING;
pub const BEAD: f32 = 18.;
/// From a pin's center to its bead's, across and up: the pocket where four pins meet.
pub const BEAD_OFFSET: f32 = PIN_STEP / 2. - 2.;

pub const CAPSULE: f32 = 40.;
/// The split's spot.
pub const SPOT: f32 = CAPSULE;
pub const MAX_ADDRESS_WIDTH: f32 = 260.;
const BESIDE_SPACING: f32 = 12.;
const BESIDE_MARGIN: f32 = 16.;

/// How far the shelf bar and its button stay from the downloads.
const DOWNLOADS_CLEARANCE: f32 = 24.;
pub const DOWNLOADS_WIDTH: f32 = 360.;
/// How far their list reaches past the panel's right and the capsule's bottom, to stand off them.
const DOWNLOADS_OVERHANG: (f32, f32) = (14., 8.);
/// How near their list comes to the window's top and left.
const DOWNLOADS_MARGIN: f32 = 16.;
pub const DOWNLOAD_ROW: f32 = 52.;
pub const DOWNLOAD_STEP: f32 = DOWNLOAD_ROW + 2.;
/// Past which their list scrolls.
const MAX_DOWNLOADS: usize = 6;

/// From where the window steps back.
const MIN_STEPPED: (f32, f32) = (960., 600.);
/// The list's width beside a card, and how far it is from the window's edge and the card.
const LIST_WIDTH: f32 = 308.;
const LIST_MARGIN: f32 = 32.;
const LIST_GAP: f32 = 40.;
/// What takes in the list beside a card, and its shadow.
pub const NARROW: f32 = LIST_MARGIN + LIST_WIDTH + 100.;
/// Between two cards.
pub const CARD_GAP: f32 = 24.;
/// The least that shows of the cards above and below, but for the gap.
const PEEKING: f32 = 48.;

const BAR_RIM: f32 = 5.;
/// How far each segment reaches under the next, so that their names sit closer together than their
/// capsules would side by side.
const SEGMENT_OVERLAP: f32 = 8.;
/// How far in from an edge that it's scrolled past the shelf bar fades.
pub const BAR_FADE: f32 = 18.;

/// What there is to place.
#[derive(Clone, Copy, Debug, Default)]
pub struct Contents<'a> {
    pub rows: usize,
    pub pins: usize,
    /// Whether a list without rows says what to do with it.
    pub explains_empty: bool,
    /// How wide the shelf bar's segments and its button are, if the window has shelves.
    pub bar: Option<(&'a [f32], f32)>,
    /// How wide their capsule is, if there are any.
    pub downloads: Option<f32>,
    /// How wide the extensions' is.
    pub extensions: Option<f32>,
    /// How wide the address is, unless it's cut short.
    pub address: f32,
    /// Whether the split's spot shows beside a card, which takes what's dropped itself.
    pub has_spot: bool,
}

/// What stays in place as what's shown changes, until the overlay closes or the window resizes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// The panel's top, while it fits, so that closing a tab brings the next one under the pointer.
    Top(f32),
    /// The shelf bar's, so that the list grows and shrinks above it.
    Bar(f32),
}

/// The shelves, under the panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub rect: Rect,
    pub button: Rect,
    /// From the bar's top left, before it scrolls.
    pub segments: Vec<Rect>,
    /// The most it scrolls.
    pub end: f32,
}

impl Bar {
    /// Under the panel, up to `end`.
    fn new(panel: Rect, end: f32, widths: &[f32], button: f32) -> Self {
        let mut x = BAR_RIM;
        let segment = |width: &f32| {
            let rect = Rect { x, y: BAR_RIM, w: *width, h: CAPSULE - 2. * BAR_RIM };
            x += width - SEGMENT_OVERLAP;
            rect
        };
        let segments: Vec<Rect> = widths.iter().map(segment).collect();
        let content = segments.last().map_or(0., |last| last.right()) + BAR_RIM;
        let y = panel.bottom() + SPACING;
        let w = content.min(end - panel.x - button - SPACING).max(CAPSULE);
        let rect = Rect { x: panel.x, y, w, h: CAPSULE };
        let button = Rect { x: rect.right() + SPACING, w: button, ..rect };
        Self { rect, button, segments, end: (content - w).max(0.) }
    }

    /// The segment at `x`. Two that overlap divide halfway between their names.
    pub fn segment_at(&self, x: f32, scroll: f32) -> Option<usize> {
        let x = x - self.rect.x + scroll;
        let ends = self.segments.iter().map(|segment| segment.right() - SEGMENT_OVERLAP / 2.);
        let within = (0. ..self.rect.w + scroll).contains(&x);
        let last = self.segments.len().checked_sub(1)?;
        within.then(|| ends.into_iter().position(|end| x < end).unwrap_or(last))
    }

    /// The least scroll away from `scroll` that shows the segment whole.
    pub fn scroll_to(&self, segment: usize, scroll: f32) -> f32 {
        let (rect, edge) = (self.segments[segment], BAR_RIM + BAR_FADE);
        let least = rect.right() + edge - self.rect.w;
        scroll.max(least).min(rect.x - edge).clamp(0., self.end)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub panel: Rect,
    pub list_height: f32,
    /// How tall what's under the rows is.
    pub footer: f32,
    /// What the window's page becomes as it steps back, if it does.
    pub card: Option<Rect>,
    /// How tall the rows are, which scroll if it's more than `list_height`.
    pub content_height: f32,
    pub columns: usize,
    pub pins: Vec<Rect>,
    /// The most room the address takes. It hugs the panel's side of it.
    pub address: Rect,
    /// Whether the address is beside the panel, rather than above it and its pins.
    pub beside: bool,
    pub bar: Option<Bar>,
    /// The extensions' capsule, under the address, or at the end of its row.
    pub extensions: Option<Rect>,
    /// Beside the panel, or at the end of the row under it.
    pub spot: Rect,
    pub spot_beside: bool,
    /// The downloads' capsule, at the right of the row under the panel.
    pub downloads: Option<Rect>,
    pub hold: Hold,
}

/// How tall the rows of that many downloads are.
pub fn downloads_height(downloads: usize) -> f32 {
    2. * LIST_INSET + downloads as f32 * DOWNLOAD_STEP - (DOWNLOAD_STEP - DOWNLOAD_ROW)
}

pub fn row_top(index: usize) -> f32 {
    LIST_INSET + index as f32 * ROW_STEP
}

/// The place among `count` rows nearest to a row whose top is at `top`.
pub fn row_at(top: f32, count: usize) -> usize {
    let index = ((top - LIST_INSET) / ROW_STEP).round().max(0.) as usize;
    index.min(count.saturating_sub(1))
}

/// Where a window that size has its page once it has stepped back from it, if it does.
pub fn card(size: (f32, f32)) -> Option<Rect> {
    if size.0 < MIN_STEPPED.0 || size.1 < MIN_STEPPED.1 {
        return None;
    }
    let left = LIST_MARGIN + LIST_WIDTH + LIST_GAP;
    let room = (size.0 - left - LIST_GAP, size.1 - 2. * (CARD_GAP + PEEKING));
    let scale = (room.0 / size.0).min(room.1 / size.1);
    let (w, h) = ((size.0 * scale).round(), (size.1 * scale).round());
    let x = left + ((room.0 - w) / 2.).round();
    Some(Rect { x, y: ((size.1 - h) / 2.).round(), w, h })
}

/// How tall that many rows are.
fn rows_height(rows: usize) -> f32 {
    match rows {
        0 => RIM,
        rows => 2. * LIST_INSET + rows as f32 * ROW_STEP - (ROW_STEP - ROW),
    }
}

impl Layout {
    pub fn new(size: (f32, f32), contents: Contents, hold: Option<Hold>) -> Self {
        if let Some(card) = card(size) {
            return Self::beside(card, size, contents, hold);
        }
        let Contents { rows, pins, explains_empty, bar, downloads, extensions, address, .. } =
            contents;
        let width = MAX_WIDTH.min(size.0 - 2. * SIDE_MARGIN).max(0.);
        let x = ((size.0 - width) / 2.).round();
        let columns = (((width + SPACING) / PIN_STEP) as usize).max(1);
        let widest = address.min(MAX_ADDRESS_WIDTH).max(extensions.unwrap_or(0.));
        let beside = x - BESIDE_SPACING - widest >= BESIDE_MARGIN;
        let spot_x = x + width + BESIDE_SPACING;
        let spot_beside = beside && size.0 - spot_x - SPOT >= BESIDE_MARGIN;

        let pins_height = pins.div_ceil(columns) as f32 * PIN_STEP;
        let above = pins_height + if beside { 0. } else { CAPSULE + BESIDE_SPACING };
        let has_row_below = bar.is_some() || downloads.is_some() || !spot_beside;
        let below = FOOTER + if has_row_below { SPACING + CAPSULE } else { 0. };
        let highest = MIN_TOP + above;
        let content_height = rows_height(rows.max(explains_empty.into()));
        let room = (size.1 - BOTTOM_MARGIN - below - highest).max(0.);
        let list_height = content_height.min(room);
        let lowest = (size.1 - BOTTOM_MARGIN - below - list_height).max(highest);
        let placed = ((size.1 - above - below - list_height) * TOP_SHARE).round() + above;
        let (top, list_height, hold) = match hold {
            Some(Hold::Bar(bar)) if bar - SPACING - FOOTER >= highest => {
                let bottom = bar - SPACING - FOOTER;
                let list_height = list_height.min(bottom - highest);
                (bottom - list_height, list_height, Hold::Bar(bar))
            }
            Some(Hold::Top(top)) => {
                let top = top.clamp(highest, lowest);
                (top, list_height, Hold::Top(top))
            }
            _ => {
                let top = placed.clamp(highest, lowest);
                (top, list_height, Hold::Top(top))
            }
        };

        let address = if beside {
            Rect {
                x: x - BESIDE_SPACING - MAX_ADDRESS_WIDTH,
                y: top,
                w: MAX_ADDRESS_WIDTH,
                h: CAPSULE,
            }
        } else {
            let room = width - extensions.map_or(0., |width| width + SPACING);
            Rect { x, y: top - above, w: MAX_ADDRESS_WIDTH.min(room), h: CAPSULE }
        };
        let extensions = extensions.map(|w| {
            let (right, y) = if beside {
                (x - BESIDE_SPACING, address.bottom() + SPACING)
            } else {
                (x + width, address.y)
            };
            Rect { x: right - w, y, w, h: CAPSULE }
        });
        let pin = |index: usize| Rect {
            x: x + (index % columns) as f32 * PIN_STEP,
            y: top - (index / columns + 1) as f32 * PIN_STEP,
            w: PIN,
            h: PIN,
        };
        let panel = Rect { x, y: top, w: width, h: list_height + FOOTER };
        let spot = if spot_beside {
            Rect { x: spot_x, y: top, w: SPOT, h: SPOT }
        } else {
            Rect { x: panel.right() - SPOT, y: panel.bottom() + SPACING, w: SPOT, h: SPOT }
        };
        let row_end = if spot_beside { panel.right() } else { spot.x - SPACING };
        let downloads = downloads.map(|width| {
            let w = width.min(row_end - x);
            Rect { x: row_end - w, y: panel.bottom() + SPACING, w, h: CAPSULE }
        });
        let bar_end = downloads.map_or(row_end, |capsule| capsule.x - DOWNLOADS_CLEARANCE);
        Self {
            panel,
            list_height,
            footer: FOOTER,
            card: None,
            content_height,
            columns,
            pins: (0..pins).map(pin).collect(),
            address,
            extensions,
            beside,
            bar: bar.map(|(widths, button)| Bar::new(panel, bar_end, widths, button)),
            spot,
            spot_beside,
            downloads,
            hold,
        }
    }

    /// From the top down: the address with the split's spot and the extensions beside it, the pins,
    /// the list, the shelves and the downloads.
    fn beside(card: Rect, size: (f32, f32), contents: Contents, hold: Option<Hold>) -> Self {
        let Contents { rows, pins, explains_empty, bar, downloads, extensions, has_spot, .. } =
            contents;
        let (x, width) = (LIST_MARGIN, LIST_WIDTH);
        let columns = ((width + SPACING) / PIN_STEP) as usize;
        let above = CAPSULE + SPACING + pins.div_ceil(columns) as f32 * PIN_STEP;
        let highest = MIN_TOP + above;
        let row_below = |is_there: bool| if is_there { SPACING + CAPSULE } else { 0. };
        let below = row_below(bar.is_some()) + row_below(downloads.is_some());
        let content_height = rows_height(rows.max(explains_empty.into()));
        let room = (size.1 - BOTTOM_MARGIN - below - highest).max(0.);
        // Which says how many rows there are past it.
        let footer = if content_height > room { FOOTER } else { 0. };
        let list_height = content_height.min(room - footer);
        let lowest = (size.1 - BOTTOM_MARGIN - below - footer - list_height).max(highest);
        // As if there were downloads, or the first would move it all.
        let rows_below = row_below(bar.is_some()) + row_below(true);
        let free = size.1 - highest - rows_below - footer - list_height;
        let placed = highest + (free.max(0.) / 2.).round();
        let (top, list_height, hold) = match hold {
            Some(Hold::Bar(bar)) if bar - SPACING - footer >= highest => {
                let bottom = bar - SPACING - footer;
                let list_height = list_height.min(bottom - highest);
                (bottom - list_height, list_height, Hold::Bar(bar))
            }
            hold => {
                let held = if let Some(Hold::Top(top)) = hold { top } else { placed };
                let top = held.clamp(highest, lowest);
                (top, list_height, Hold::Top(top))
            }
        };
        let panel = Rect { x, y: top, w: width, h: list_height + footer };
        let pin = |index: usize| Rect {
            x: x + (index % columns) as f32 * PIN_STEP,
            y: top - (index / columns + 1) as f32 * PIN_STEP,
            w: PIN,
            h: PIN,
        };
        // Always as wide, however long the address is, as it changes with each row that's passed.
        let y = top - above;
        let extensions = extensions.map(|w| Rect { x: panel.right() - w, y, w, h: CAPSULE });
        let end = extensions.map_or(panel.right(), |extensions| extensions.x - SPACING);
        let spot = Rect { x: end - SPOT, y, w: SPOT, h: SPOT };
        let end = if has_spot { spot.x - SPACING } else { end };
        let address = Rect { x, y, w: (end - x).max(0.), h: CAPSULE };
        let bar_rect = bar.map(|(widths, button)| Bar::new(panel, panel.right(), widths, button));
        let downloads_top = panel.bottom() + row_below(bar.is_some()) + SPACING;
        let downloads =
            downloads.map(|w| Rect { x, y: downloads_top, w: w.min(width), h: CAPSULE });
        Self {
            panel,
            list_height,
            footer,
            card: Some(card),
            content_height,
            columns,
            pins: (0..pins).map(pin).collect(),
            address,
            beside: false,
            bar: bar_rect,
            extensions,
            spot,
            spot_beside: false,
            downloads,
            hold,
        }
    }

    /// What the downloads' capsule opens into: up over the tabs, and to the left, or beside a card,
    /// to the right.
    pub fn downloads_list(&self, capsule: Rect, downloads: usize) -> Rect {
        let (across, down) = DOWNLOADS_OVERHANG;
        if self.card.is_some() {
            let height = CAPSULE + downloads_height(downloads.min(MAX_DOWNLOADS));
            let bottom = capsule.bottom() + down;
            let height = height.min(bottom - DOWNLOADS_MARGIN);
            let x = capsule.x - across;
            return Rect { x, y: bottom - height, w: DOWNLOADS_WIDTH, h: height };
        }
        let (right, bottom) = (self.panel.right() + across, capsule.bottom() + down);
        let width = DOWNLOADS_WIDTH.min(right - DOWNLOADS_MARGIN);
        let list = downloads_height(downloads.min(MAX_DOWNLOADS));
        let height = (CAPSULE + list).min(bottom - DOWNLOADS_MARGIN);
        Rect { x: right - width, y: bottom - height, w: width, h: height }
    }

    /// The most the list scrolls.
    pub fn list_end(&self) -> f32 {
        (self.content_height - self.list_height).max(0.)
    }

    /// Where a list at its top scrolls to, to bring a row into view.
    pub fn scroll_to(&self, row: usize) -> f32 {
        (row_top(row) + ROW + LIST_INSET - self.list_height).clamp(0., self.list_end())
    }

    /// How many of the rows aren't wholly in sight below the list's bottom edge.
    pub fn rows_below(&self, rows: usize, scroll: f32) -> usize {
        let bottom = scroll + self.list_height + 0.5;
        (0..rows).filter(|row| row_top(*row) + ROW > bottom).count()
    }

    /// The pins' place nearest to a pin whose top left is at `(x, y)`.
    pub fn pin_at(&self, x: f32, y: f32) -> usize {
        let near = |rect: &Rect| (rect.x - x).hypot(rect.y - y);
        (0..self.pins.len())
            .min_by(|a, b| near(&self.pins[*a]).total_cmp(&near(&self.pins[*b])))
            .unwrap_or(0)
    }

    /// How long after the overlay starts to open something at `rect` does: a wave from the
    /// panel's top left corner that crosses the pins slower than the panel.
    pub fn delay(&self, rect: Rect) -> f32 {
        const BESIDE_SPEED: f32 = 700.;
        const PANEL_SPEED: f32 = 4200.;
        let distance = |rect: &Rect| rect.distance(self.panel.x, self.panel.y);
        if self.beside && (rect == self.address || Some(rect) == self.extensions) {
            return distance(&rect) / BESIDE_SPEED;
        }
        let distances = || self.pins.iter().map(distance);
        let (nearest, farthest) =
            (distances().fold(f32::MAX, f32::min), distances().fold(0., f32::max));
        if self.pins.is_empty() || rect == self.spot || rect.y >= self.panel.bottom() {
            return distance(&rect) / PANEL_SPEED;
        }
        let reach = farthest - nearest;
        if reach <= 0. {
            return 0.;
        }
        let share = ((distance(&rect) - nearest) / reach).clamp(0., 1.);
        share * (0.15 + 0.0145 * reach / PIN_STEP)
    }

    /// The delay of the last thing to come.
    pub fn last_delay(&self) -> f32 {
        let last = self.pins.iter().map(|pin| self.delay(*pin)).fold(0., f32::max);
        let button = self.bar.as_ref().map_or(0., |bar| self.delay(bar.button));
        let downloads = self.downloads.map_or(0., |capsule| self.delay(capsule));
        let below = button.max(downloads);
        let extensions = self.extensions.map_or(0., |capsule| self.delay(capsule));
        let beside = self.delay(self.address).max(extensions);
        last.max(beside).max(below).max(self.delay(self.spot))
    }
}
