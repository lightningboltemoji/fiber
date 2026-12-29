//! The split's spot: a circle beside the panel with the tab that shows on the right of the page.
//! A row or pin dropped on it shows there, and dragging its tab off ends the split.

use rune::{El, Spring, Transition, el, row};

use super::{
    Item, Tabs, Target,
    drag::draggable,
    layout::{Layout, SPOT},
    view::{SIDE_TRAVEL, TRAVEL, favicon, title_of, wave},
};
use crate::{
    icons::SPLIT,
    style::{glass, ink, moved, place},
    ui::Ui,
};

const RIM: f32 = 5.;
/// How far it grows for a row that it takes.
const SWELL: f32 = 3.5;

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
    pub fn set_split(&mut self, split: Option<Split>) {
        self.change(|this| this.split = split);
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

pub fn view(tabs: &Tabs, layout: &Layout) -> Option<El> {
    let split = tabs.split;
    if split.is_none() && layout.card.is_some() {
        return None;
    }
    let tab = split.and_then(|split| tabs.tabs.iter().find(|tab| tab.id == split.right));
    let is_taking = tabs.dragged.as_ref().is_some_and(|dragged| dragged.to == Target::Split);
    let is_dragged = tabs.dragged.as_ref().is_some_and(|dragged| dragged.from_spot);
    let is_active = tab.is_some_and(|tab| tabs.active == Some(tab.id));
    let is_shown = split.zip(tabs.active).is_some_and(|(split, active)| split.has(active));
    let is_selected = tabs.selected == Some(Item::Spot) && tabs.dragged.is_none();

    let swell = if is_taking { SWELL } else { 0. };
    let rect = layout.spot.inset(-swell, -swell);
    let size = rect.w - 2. * RIM;
    let inner = |el: El| el.absolute(RIM, RIM).size(size, size).radius(size / 2.);
    let icon = match tab {
        Some(tab) => favicon(tab.favicon.as_ref(), &tab.url.0, tab.loading).opacity(match () {
            _ if is_dragged => 0.3,
            _ if is_shown => 1.,
            _ => 0.5,
        }),
        None => rune::icon(&SPLIT, 16.).color(ink(if is_taking { 0xff } else { 0x59 })),
    };
    let away = if layout.spot_beside { (SIDE_TRAVEL, 0.) } else { (0., TRAVEL) };
    let circle = glass(place(row(), rect), rect.w / 2.)
        .key(SPOT_KEY)
        .center()
        .hit()
        .child(inner(el()).fill(ink(if is_selected || is_taking { 0x38 } else { 0 })))
        .child(inner(el()).border(1.5, ink(if is_active || is_taking { 0x80 } else { 0 })))
        .child(icon.key("split-icon").transition(Transition::opacity()))
        .frame_motion(Spring::new(0.3, if tabs.dragged.is_some() { 0.35 } else { 0. }));
    let circle = wave(circle, layout, layout.delay(layout.spot), away);
    let Some(tab) = tab else {
        return Some(circle.label("Split").help("Drag a tab here to show it on the right"));
    };
    let title = title_of(&tab.title);
    let circle = draggable(circle, Item::Spot)
        .label(title)
        .help(title)
        .on_pointer_move_local(|ui: &mut Ui, at, tx| {
            moved(ui.tabs.hover(&Item::Spot, (at.window_x, at.window_y)), tx);
        })
        .on_secondary_press(|ui: &mut Ui, at, _| {
            ui.menu.show((at.x, at.y), ui.tabs.menu(&Item::Spot));
        });
    Some(circle)
}

/// Whether a row let go of there drops on it, which is a little beyond its edge, or on the card,
/// where there's one.
pub fn takes_drop(layout: &Layout, (x, y): (f32, f32)) -> bool {
    const SLOP: f32 = 16.;
    if let Some(card) = layout.card {
        return card.contains((x, y));
    }
    let (across, down) = (x - layout.spot.x - SPOT / 2., y - layout.spot.y - SPOT / 2.);
    across.hypot(down) <= SPOT / 2. + SLOP
}
