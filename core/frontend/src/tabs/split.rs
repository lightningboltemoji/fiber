//! The split's spot, at the foot of whichever list shows: a row for the tab that's on the right of
//! the page, which says what it's for while there's none. A row or a pin dropped on it shows there,
//! and dragging its tab off ends the split.

use rune::{Color, El, el, row, text};

use super::{
    Dragged, Event, Item, Row, Tabs, Target,
    drag::draggable,
    layout::{LIST_INSET, Layout, SPOT_FOOT},
    view::{
        LAYOUT, ROW_GAP, ROW_INSET, ROW_RADIUS, TITLE, favicon, selected, title_of, title_view,
    },
};
use crate::{
    accessibility::{joined, option},
    icons::SPLIT,
    rect::Rect,
    style::{ink, moved, place, selection_fill},
    ui::Ui,
};

const BUTTON: f32 = 24.;
/// How much of its tab there is while that's dragged off it.
const LEFT_BEHIND: f32 = 0.3;

pub const SPOT_KEY: &str = "split-spot";
pub const SEPARATE_KEY: &str = "split-separate";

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

/// What it takes, for as long as that's held over it, and the tab it would be beside.
fn taken(tabs: &Tabs) -> Option<(&Dragged, &str)> {
    let dragged = tabs.dragged.as_ref().filter(|it| it.to == Target::Split && !it.from_spot)?;
    let left = tabs.left_of(dragged.tab())?;
    let left = tabs.tabs.iter().find(|tab| tab.id == left)?;
    Some((dragged, title_of(&left.title)))
}

/// In the panel.
pub fn view(tabs: &Tabs, layout: &Layout) -> Vec<El> {
    let Some(spot) = layout.spot else {
        return vec![];
    };
    let panel = layout.panel;
    let rect = Rect { x: spot.x - panel.x, y: spot.y - panel.y, ..spot };
    let line = place(el(), Rect { y: panel.h - SPOT_FOOT, h: 1., ..rect })
        .key("split-line")
        .fill(ink(0x14))
        .frame_motion(LAYOUT);
    let view = place(row(), rect)
        .key(SPOT_KEY)
        .px(ROW_INSET)
        .gap(ROW_GAP)
        .items_center()
        .radius(ROW_RADIUS)
        .continuous_corners()
        .frame_motion(LAYOUT);
    let right = tabs.split.and_then(|split| tabs.tabs.iter().find(|tab| tab.id == split.right));
    let view = match (taken(tabs), right) {
        (Some((dragged, left)), _) => {
            let words = match dragged.item {
                Item::Tab(_) => format!("Beside “{left}”"),
                _ => format!("Copy beside “{left}”"),
            };
            view.label(words.as_str())
                .fill(selection_fill())
                .child(rune::icon(&SPLIT, 16.).color(Color::WHITE))
                .child(text(words).font(TITLE).color(Color::WHITE).truncate())
        }
        (None, Some(tab)) => {
            let shown = Row { item: Item::Spot, tab: Some(tab), page: None };
            let is_out = tabs.dragged.as_ref().is_some_and(|dragged| dragged.from_spot);
            let is_selected = tabs.selected == Some(Item::Spot) && tabs.dragged.is_none();
            let called = joined(&[title_of(&tab.title), "On the right"]);
            let view = option(draggable(view, Item::Spot), called, selected(tabs, &Item::Spot));
            view.fill(ink(if is_selected { 0x1a } else { 0 }))
                .opacity(if is_out { LEFT_BEHIND } else { 1. })
                .on_pointer_move_local(|ui: &mut Ui, at, tx| {
                    let selects = ui.tabs.hover(&Item::Spot, (at.window_x, at.window_y));
                    moved(ui.tabs.near_close(None) | selects, tx);
                })
                .on_secondary_press(|ui: &mut Ui, at, _| {
                    ui.menu.show((at.x, at.y), ui.tabs.menu(&Item::Spot));
                })
                .child(favicon(tab.favicon.as_ref(), &tab.url.0, tab.loading))
                .child(title_view(tabs, &shown, 0.))
                .child(el().grow(1.))
                .child(separate_button())
        }
        (None, None) => {
            let words = "Drag a tab here to split";
            // Whatever's dragged could go there.
            let is_offered = tabs.dragged.is_some();
            let color = ink(if is_offered { 0xcc } else { 0x73 });
            view.label(words)
                .fill(ink(if is_offered { 0x12 } else { 0 }))
                .child(rune::icon(&SPLIT, 16.).color(color))
                .child(text(words).font(TITLE).color(color).truncate())
        }
    };
    vec![line, view]
}

fn separate_button() -> El {
    let words = "Separate tabs";
    row()
        .key(SEPARATE_KEY)
        .label(words)
        .help(words)
        .size(BUTTON, BUTTON)
        // As near the row's end as a close button is.
        .mr(LIST_INSET / 2. - ROW_INSET)
        .center()
        .radius(BUTTON / 2.)
        .hover_fill(ink(0x1a))
        .on_press(|ui: &mut Ui| ui.tabs.events.push_back(Event::EndSplit))
        .child(rune::icon(&SPLIT, 14.).color(ink(0x99)))
}

/// Whether a row let go of there drops on it: anywhere on the panel's foot.
pub fn takes_drop(layout: &Layout, at: (f32, f32)) -> bool {
    let panel = layout.panel;
    let foot = Rect { y: panel.bottom() - SPOT_FOOT, h: SPOT_FOOT, ..panel };
    layout.spot.is_some() && foot.contains(at)
}
