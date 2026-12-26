//! Dragging a pin to another place, or a row to another place in the list or onto a shelf, either
//! of them onto the split's spot, and its tab off that.

use rune::{Drag, Phase};

use super::{
    Event, Item, Tab, Tabs,
    layout::{self, Hold, Layout},
    split::takes_drop,
};

/// How far a press moves before it's a drag.
pub const THRESHOLD: f32 = 4.;
/// How far into the panel's sides a row is pulled out of the list, and put back in it.
const PULL_OUT: f32 = 28.;
const PULL_IN: f32 = 56.;
/// How far above and below them the list and the shelf bar take a row.
const SLOP: f32 = 12.;
/// How near the list's top or bottom a row scrolls it, and how fast at most, in points a second.
const SCROLL_ZONE: f32 = 36.;
const SCROLL_SPEED: f32 = 600.;
const SCROLL_INTERVAL: f64 = 1. / 60.;

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// A place among the other rows or pins.
    Place(usize),
    /// A shelf, or for none the window's own tabs.
    Shelf(Option<String>),
    Split,
    Nowhere,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dragged {
    pub item: Item,
    /// Its top left corner, in the list for a row that has a place there, and in the window for a
    /// pin. A row off the list has the pointer's place in the window instead.
    pub at: (f32, f32),
    pub to: Target,
    /// Whether it's the split's right tab.
    pub from_spot: bool,
}

impl Dragged {
    pub fn is_off_list(&self) -> bool {
        !matches!((&self.item, &self.to), (Item::Pin(_), _) | (_, Target::Place(_)))
    }
}

/// How far the pointer has dragged, and to where, for when the list scrolls under it.
#[derive(Clone, Copy, Default)]
pub struct Pull {
    by: (f32, f32),
    pointer: (f32, f32),
    /// How far the list was scrolled as the press began.
    scroll: f32,
    scrolled_at: Option<f64>,
}

impl Tabs {
    pub fn drag(&mut self, item: &Item, drag: &Drag) {
        let moved = drag.dx.hypot(drag.dy) >= THRESHOLD;
        match drag.phase {
            Phase::Down => self.pull = Pull { scroll: self.scroll, ..Pull::default() },
            Phase::Move if self.dragged.is_some() || moved => {
                self.pull.by = (drag.dx, drag.dy);
                self.pull.pointer = drag.window.into();
                self.drag_to(item);
            }
            Phase::Move => {}
            Phase::Up => match self.dragged.take() {
                Some(dragged) if !drag.cancelled() => self.drop(dragged),
                Some(_) => {}
                None if !drag.cancelled() => self.pick(item),
                None => {}
            },
        }
    }

    fn drag_to(&mut self, item: &Item) {
        let layout = self.layout();
        let Pull { by: (dx, dy), pointer, scroll, .. } = self.pull;
        self.near_close(None);
        self.bead = None;
        self.dragged = if let Item::Pin(id) = item {
            self.pins.iter().position(|pin| pin.id == *id).map(|from| {
                let at = (layout.pins[from].x + dx, layout.pins[from].y + dy);
                let is_taken = takes_drop(&layout, pointer) && self.left_of(None).is_some();
                let place = Target::Place(layout.pin_at(at.0, at.1));
                let to = if is_taken { Target::Split } else { place };
                Dragged { item: item.clone(), at, to, from_spot: false }
            })
        } else if *item == Item::Spot {
            self.split.map(|split| {
                let count = self.rows().len() + 1;
                let top = pointer.1 - layout.panel.y + self.scroll - layout::ROW / 2.;
                let top = top.clamp(layout::row_top(0), layout::row_top(count - 1));
                self.dragged_row(&layout, Item::Tab(split.right), top, count, true)
            })
        } else {
            let rows = self.rows();
            rows.iter().position(|row| row.item == *item).map(|from| {
                let last = layout::row_top(rows.len() - 1);
                let top = layout::row_top(from) + dy + self.scroll - scroll;
                let top = top.clamp(layout::row_top(0), last);
                self.dragged_row(&layout, item.clone(), top, rows.len(), false)
            })
        };
    }

    /// `top` is where it would be in the list, as one of `count` rows.
    fn dragged_row(
        &self,
        layout: &Layout,
        item: Item,
        top: f32,
        count: usize,
        from_spot: bool,
    ) -> Dragged {
        let to = self.target(layout, &item, layout::row_at(top, count), from_spot);
        let in_list = matches!(to, Target::Place(_));
        let at = if in_list { (layout::LIST_INSET, top) } else { self.pull.pointer };
        Dragged { item, at, to, from_spot }
    }

    /// Where a row held at the pointer goes, `place` being its place in the list if it's over that.
    /// The spot's tab is on no shelf, and only the window's own tabs have a place for it.
    fn target(&self, layout: &Layout, item: &Item, place: usize, from_spot: bool) -> Target {
        let pointer = self.pull.pointer;
        let tab = if let Item::Tab(id) = item { Some(*id) } else { None };
        if takes_drop(layout, pointer) && self.left_of(tab).is_some() {
            return Target::Split;
        }
        let bar = layout.bar.as_ref().filter(|bar| bar.rect.inset(0., -SLOP).contains(pointer));
        let segment = bar.and_then(|bar| bar.segment_at(pointer.0, self.bar_scroll));
        if let Some(shelf) = segment.map(|segment| self.shelf_at(segment))
            && (from_spot || shelf != self.listed)
        {
            return Target::Shelf(shelf);
        }
        let is_off = self.dragged.as_ref().is_some_and(Dragged::is_off_list);
        let list = layout.panel.inset(if is_off { PULL_IN } else { PULL_OUT }, -SLOP);
        let has_place = if from_spot { self.listed.is_none() } else { self.rows().len() > 1 };
        if has_place && list.contains(pointer) { Target::Place(place) } else { Target::Nowhere }
    }

    /// The split's right tab while it's held over the list, and its place there.
    pub fn guest(&self) -> Option<(usize, &Tab)> {
        let dragged = self.dragged.as_ref().filter(|dragged| dragged.from_spot)?;
        let tab = self.tabs.iter().find(|tab| Item::Tab(tab.id) == dragged.item)?;
        if let Target::Place(to) = dragged.to { Some((to, tab)) } else { None }
    }

    /// Where `item`, at `index`, shows while another one is dragged over the rest.
    pub fn place(&self, item: &Item, index: usize) -> usize {
        let Some(Dragged { item: dragged, to: Target::Place(to), from_spot, .. }) = &self.dragged
        else {
            return index;
        };
        if *from_spot && !matches!(item, Item::Pin(_)) {
            return if index < *to || item == dragged { index } else { index + 1 };
        }
        let from = match (dragged, item) {
            (Item::Pin(id), Item::Pin(_)) => self.pins.iter().position(|pin| pin.id == *id),
            (Item::Pin(_), _) | (_, Item::Pin(_)) => None,
            _ => self.rows().iter().position(|row| row.item == *dragged),
        };
        match from {
            Some(from) if from == index => *to,
            Some(from) if from < index && index <= *to => index - 1,
            Some(from) if *to <= index && index < from => index + 1,
            _ => index,
        }
    }

    /// Shows it in its new place at once, as the browser will.
    fn drop(&mut self, dragged: Dragged) {
        if dragged.from_spot {
            let is_there = self.split.is_some_and(|split| dragged.item == Item::Tab(split.right));
            if !is_there || dragged.to == Target::Split {
                return;
            }
            self.events.push_back(Event::EndSplit);
            self.set_split(None);
        }
        match (dragged.item, dragged.to) {
            (Item::Tab(id), Target::Place(to)) => self.move_tab(id, to),
            (Item::Pin(id), Target::Place(to)) => {
                if move_pin(&mut self.pins, &id, to) {
                    self.events.push_back(Event::MovePin(id, to));
                }
            }
            (Item::Page(id), Target::Place(to)) => {
                if self.listed_shelf_mut().is_some_and(|shelf| move_pin(&mut shelf.pages, &id, to))
                {
                    self.events.push_back(Event::MovePin(id, to));
                }
            }
            (Item::Page(id), Target::Shelf(shelf)) => {
                self.hold_bar();
                self.events.push_back(Event::MovePage(id, shelf));
            }
            (Item::Tab(id), Target::Shelf(Some(shelf))) => {
                self.hold_bar();
                self.events.push_back(Event::KeepTab(id, shelf));
            }
            (Item::Tab(id), Target::Split) => {
                self.events.extend(self.left_of(Some(id)).map(|left| Event::Split(id, left)));
            }
            (Item::Pin(id) | Item::Page(id), Target::Split) => {
                self.events.extend(self.left_of(None).map(|left| Event::SplitCopy(id, left)));
            }
            _ => {}
        }
    }

    fn move_tab(&mut self, id: i32, to: usize) {
        let rows: Vec<i32> = self.rows().iter().filter_map(|row| Some(row.tab?.id)).collect();
        if rows.iter().position(|row| *row == id) == Some(to) {
            return;
        }
        let before = rows.into_iter().filter(|row| *row != id).nth(to);
        let from = self.tabs.iter().position(|tab| tab.id == id);
        if let Some(tab) = from.map(|from| self.tabs.remove(from)) {
            let at = self.tabs.iter().position(|tab| Some(tab.id) == before);
            self.tabs.insert(at.unwrap_or(self.tabs.len()), tab);
            self.events.push_back(Event::Move(id, before));
        }
    }

    /// How fast the list scrolls for the row held near its top or bottom.
    fn scroll_speed(&self) -> f32 {
        let in_list = |dragged: &&Dragged| {
            !matches!(dragged.item, Item::Pin(_)) && matches!(dragged.to, Target::Place(_))
        };
        if self.dragged.as_ref().filter(in_list).is_none() {
            return 0.;
        }
        let (layout, y) = (self.layout(), self.pull.pointer.1);
        let into_top = layout.panel.y + SCROLL_ZONE - y;
        let into_bottom = y - (layout.panel.y + layout.list_height - SCROLL_ZONE);
        if into_top > 0. && self.scroll > 0. {
            -SCROLL_SPEED * (into_top / SCROLL_ZONE).min(1.)
        } else if into_bottom > 0. && self.scroll < layout.list_end() {
            SCROLL_SPEED * (into_bottom / SCROLL_ZONE).min(1.)
        } else {
            0.
        }
    }

    /// How far the list scrolls now for the row held near its top or bottom, and where to.
    pub fn scroll_for_drag(&mut self) -> Option<((f32, f32), f32)> {
        let speed = self.scroll_speed();
        if speed == 0. {
            self.pull.scrolled_at = None;
            return None;
        }
        let last = self.pull.scrolled_at.replace(self.now).unwrap_or(self.now - SCROLL_INTERVAL);
        Some((self.pull.pointer, speed * (self.now - last).min(0.1) as f32))
    }

    pub fn scroll_due(&self) -> Option<f64> {
        let due = self.pull.scrolled_at.map_or(self.now, |at| at + SCROLL_INTERVAL);
        (self.scroll_speed() != 0.).then_some(due)
    }

    /// The list scrolled under what's held.
    pub fn drag_again(&mut self) {
        if let Some(dragged) = &self.dragged {
            let item = if dragged.from_spot { Item::Spot } else { dragged.item.clone() };
            self.drag_to(&item);
        }
    }

    pub(super) fn hold_bar(&self) {
        if let Some(bar) = self.layout().bar {
            self.hold.set(Some(Hold::Bar(bar.rect.y)));
        }
    }
}

/// Whether that changed its place.
fn move_pin(pins: &mut Vec<super::Pin>, id: &str, to: usize) -> bool {
    let from = pins.iter().position(|pin| pin.id == id).filter(|from| *from != to);
    if let Some(from) = from {
        let pin = pins.remove(from);
        pins.insert(to, pin);
    }
    from.is_some()
}
