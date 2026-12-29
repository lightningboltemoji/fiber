//! Going through the tabs used lately, most recent first, while the user holds the key that began it.

use super::{Event, Item, Tabs, layout};

/// How long it's held before the tabs show, where there's no stepping back to see them by.
const APPEARS: f64 = 0.18;

pub struct Held {
    /// The one it began from, and then the others as they were last used.
    recent: Vec<Item>,
    at: usize,
    /// The tab to go back to.
    from: Option<i32>,
    since: f64,
}

impl Tabs {
    /// Starts at the first of `recent`, which the window is on, and goes `by` from there.
    pub fn hold(&mut self, recent: &[i32], by: isize) {
        let mut items: Vec<Item> = vec![];
        for item in recent.iter().filter_map(|tab| self.item_of(*tab)) {
            if !items.contains(&item) {
                items.push(item);
            }
        }
        let from = recent.first().copied();
        self.held = Some(Held { recent: items, at: 0, from, since: self.now });
        self.step_held(by);
    }

    pub fn step_held(&mut self, by: isize) {
        let Some(held) = self.held.as_mut().filter(|held| !held.recent.is_empty()) else {
            return;
        };
        let count = held.recent.len() as isize;
        held.at = (held.at as isize + by).rem_euclid(count) as usize;
        let item = held.recent[held.at].clone();
        match &item {
            Item::Page(id) => {
                let has_it = |shelf: &&super::Shelf| shelf.pages.iter().any(|page| page.id == *id);
                let shelf = self.shelves().find(has_it).map(|shelf| shelf.id.clone());
                self.list(shelf);
            }
            Item::Tab(_) => self.list(None),
            Item::Pin(_) | Item::Spot => {}
        }
        self.show(&item);
    }

    /// Goes to the one it's at.
    pub fn let_go(&mut self) {
        if self.held.take().is_some()
            && let Some(item) = self.selected.clone()
        {
            self.pick(&item);
        }
    }

    /// Goes back to where it began.
    pub(super) fn cancel_held(&mut self) -> bool {
        let Some(held) = self.held.take() else {
            return false;
        };
        let from = held.from.filter(|from| self.active != Some(*from));
        self.picked = from.and_then(|from| self.item_of(from));
        self.events.push_back(from.map_or(Event::Dismiss, Event::Select));
        true
    }

    /// The tabs it goes through, most recent first.
    pub fn held_tabs(&self) -> impl Iterator<Item = i32> {
        let recent = self.held.iter().flat_map(|held| &held.recent);
        recent.filter_map(|item| self.tab_of(item))
    }

    /// Whether it's too soon for the tabs to show, as the key may only have been tapped. `back` is
    /// how far the window has stepped back.
    pub fn waits(&self, back: f32) -> bool {
        const SEEN: f32 = 0.5;
        self.held.as_ref().is_some_and(|held| match layout::card(self.size) {
            Some(_) if !self.still => back < SEEN,
            _ => self.now - held.since < APPEARS,
        })
    }

    /// When they show, if nothing moves until then.
    pub(super) fn held_due(&self) -> Option<f64> {
        let held = self.held.as_ref()?;
        let due = held.since + APPEARS;
        (due > self.now).then_some(due)
    }
}
