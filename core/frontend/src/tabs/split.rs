//! The split's spot: a circle at the end of the shelves' row, with the tab that shows on the right
//! of the page. A row or a pin dropped on it shows there, and dragging its tab off ends the split.

use rune::{El, Spring, Transition, el, row};

use super::{
    Item, Tabs, Target,
    drag::draggable,
    layout::{CAPSULE, Layout},
    view::{LAYOUT, favicon, selected, title_of},
};
use crate::{
    accessibility::{joined, option},
    icons::SPLIT,
    style::{glass, ink, moved, place, selection_fill, solid},
    ui::Ui,
};

const RIM: f32 = 5.;
/// How far it grows for a row that it takes.
const SWELL: f32 = 3.5;
const OFFER: Spring = Spring::new(0.3, 0.35);
/// How much of its tab there is while that's dragged off it.
const LEFT_BEHIND: f32 = 0.3;

pub const SPOT_KEY: &str = "split-spot";

/// The tabs on either side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Split {
    pub left: i32,
    pub right: i32,
}

impl Split {
    fn has(self, tab: i32) -> bool {
        tab == self.left || tab == self.right
    }
}

impl Tabs {
    /// What was just put on the right is what's selected, which has the card show the two.
    pub fn set_split(&mut self, split: Option<Split>) {
        let right = |split: Option<Split>| split.map(|split| split.right);
        let is_new = split.is_some() && right(split) != right(self.split);
        self.change(|this| this.split = split);
        if is_new && self.open {
            self.selected = Some(Item::Spot);
        }
    }

    /// The tab that `tab`, or for none a new one, would go on the right of: the split's other one,
    /// or without a split the active tab, or else the one used last.
    pub fn left_of(&self, tab: Option<i32>) -> Option<i32> {
        if let Some(Split { left, right }) = self.split {
            return Some(if tab == Some(left) { right } else { left });
        }
        let others = || self.tabs.iter().filter(|other| Some(other.id) != tab);
        others()
            .find(|other| Some(other.id) == self.active)
            .or_else(|| others().max_by(|a, b| a.last_used.total_cmp(&b.last_used)))
            .map(|other| other.id)
    }

    /// Whether the tab is the active one, or beside it on the left.
    pub fn leads(&self, tab: i32) -> bool {
        let beside = |split: Split| split.left == tab && self.active == Some(split.right);
        self.active == Some(tab) || self.split.is_some_and(beside)
    }

    /// Whether picking the tab would change nothing. Picking the active one of the window's own
    /// tabs puts it in the split, if it's not.
    pub(super) fn is_settled_on(&self, tab: i32) -> bool {
        let is_kept = || self.kept().any(|pin| pin.tab == Some(tab));
        self.active == Some(tab) && self.split.is_none_or(|split| split.has(tab) || is_kept())
    }
}

pub fn view(tabs: &Tabs, layout: &Layout) -> El {
    let split = tabs.split;
    let tab = split.and_then(|split| tabs.tabs.iter().find(|tab| tab.id == split.right));
    let dragged = tabs.dragged.as_ref();
    let is_out = dragged.is_some_and(|dragged| dragged.from_spot);
    let is_offered = dragged.is_some() && !is_out;
    let is_taking = is_offered && dragged.is_some_and(|dragged| dragged.to == Target::Split);
    let is_active = tab.is_some_and(|tab| tabs.active == Some(tab.id));
    let is_selected = tabs.selected == Some(Item::Spot) && dragged.is_none();

    let swell = if is_taking { SWELL } else { 0. };
    let rect = layout.spot.inset(-swell, -swell);
    let size = rect.w - 2. * RIM;
    let inner = |el: El| el.absolute(RIM, RIM).size(size, size).radius(size / 2.);
    let fill = if is_taking { selection_fill() } else { ink(if is_selected { 0x38 } else { 0 }) };
    let edge = ink(match () {
        _ if is_taking => 0,
        _ if is_active => 0x80,
        _ if is_offered => 0x40,
        _ => 0,
    });
    let icon =
        match tab.filter(|_| !is_taking) {
            Some(tab) => favicon(tab.favicon.as_ref(), &tab.url.0, tab.loading)
                .opacity(if is_out { LEFT_BEHIND } else { 1. }),
            None => rune::icon(&SPLIT, 16.).color(ink(if is_offered { 0xff } else { 0x99 })),
        };
    let circle = glass(place(row(), rect), rect.w / 2.)
        .key(SPOT_KEY)
        .center()
        .hit()
        .child(inner(el()).fill(fill))
        .child(inner(el()).border(1.5, edge))
        .child(icon.key("split-icon").transition(Transition::opacity()))
        .frame_motion(if dragged.is_some() { OFFER } else { LAYOUT });
    let Some(tab) = tab else {
        return solid(circle).label("Split").help("Drag a tab here to show it on the right");
    };
    let title = title_of(&tab.title);
    let called = joined(&[title, "On the right"]);
    option(draggable(circle, Item::Spot), called, selected(tabs, &Item::Spot))
        .help(title)
        .on_pointer_move_local(|ui: &mut Ui, at, tx| {
            let selects = ui.tabs.hover(&Item::Spot, (at.window_x, at.window_y));
            moved(ui.tabs.near_close(None) | selects, tx);
        })
        .on_secondary_press(|ui: &mut Ui, at, _| {
            ui.menu.show((at.x, at.y), ui.tabs.menu(&Item::Spot));
        })
}

/// Whether a row let go of there drops on it, which is a little beyond its edge.
pub fn takes_drop(layout: &Layout, (x, y): (f32, f32)) -> bool {
    const SLOP: f32 = 16.;
    let (across, down) = (x - layout.spot.x - CAPSULE / 2., y - layout.spot.y - CAPSULE / 2.);
    across.hypot(down) <= CAPSULE / 2. + SLOP
}
