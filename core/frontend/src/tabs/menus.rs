//! What right-clicking on the tab overlay offers.

use super::{Event, Item, Tabs};
use crate::menu::{Entry, item};

fn send(label: impl Into<String>, event: Event) -> Entry {
    item(label, move |ui| ui.tabs.events.push_back(event.clone()))
}

impl Tabs {
    pub fn menu(&self, item: &Item) -> Vec<Entry> {
        match item {
            Item::Tab(id) => self.tab_menu(*id),
            Item::Pin(id) => {
                let mut menu = self.open_pin_menu(id, "pinned");
                menu.extend(self.copy_entry(id));
                menu.push(send("Unpin", Event::Unpin(id.clone())));
                menu
            }
            Item::Page(id) => self.page_menu(id),
            Item::Spot => self.split_menu(),
        }
    }

    fn tab_menu(&self, id: i32) -> Vec<Entry> {
        let mut menu = vec![];
        if let Some(left) = self.left_of(Some(id)) {
            menu.push(send("Show on right", Event::Split(id, left)));
            menu.push(Entry::Separator);
        }
        if self.has_shelves() {
            menu.push(send("Pin tab", Event::PinTab(id)));
            let to = |shelf: &super::Shelf| {
                send(shelf.name.as_str(), Event::KeepTab(id, shelf.id.clone()))
            };
            let shelves: Vec<Entry> = self.shelves().map(to).collect();
            if !shelves.is_empty() {
                menu.push(Entry::Items("Move to".into(), shelves));
            }
            menu.push(Entry::Separator);
        }
        menu.push(send("Close tab", Event::Close(id)));
        menu
    }

    /// A pin's or a shelf page's tab stays on the left.
    fn split_menu(&self) -> Vec<Entry> {
        let Some(split) = self.split else {
            return vec![];
        };
        let mut menu = vec![];
        if !self.kept().any(|pin| pin.tab == Some(split.left)) {
            menu.push(send("Swap sides", Event::SwapSplit));
        }
        menu.push(send("Separate tabs", Event::EndSplit));
        menu.push(Entry::Separator);
        menu.push(send("Close tab", Event::Close(split.right)));
        menu
    }

    fn copy_entry(&self, id: &str) -> Option<Entry> {
        let left = self.left_of(None)?;
        Some(send("Open copy on right", Event::SplitCopy(id.into(), left)))
    }

    /// For a pin or a shelf's page while its tab is open.
    fn open_pin_menu(&self, id: &str, kind: &str) -> Vec<Entry> {
        let mut menu = vec![];
        let Some((pin, tab)) =
            self.kept().find(|pin| pin.id == id).and_then(|pin| Some((pin, pin.tab?)))
        else {
            return menu;
        };
        if !pin.at_pinned_url {
            menu.push(send(format!("Back to {kind} page"), Event::ResetPin(id.into())));
            menu.push(send("Replace with this page", Event::UpdatePin(id.into())));
            menu.push(Entry::Separator);
        }
        menu.push(send("Close tab", Event::Close(tab)));
        menu
    }

    fn page_menu(&self, id: &str) -> Vec<Entry> {
        let mut menu = self.open_pin_menu(id, "saved");
        let Some(on) = self.shelves().find(|shelf| shelf.pages.iter().any(|page| page.id == id))
        else {
            return menu;
        };
        menu.extend(self.copy_entry(id));
        let others = self.shelves().filter(|shelf| shelf.id != on.id);
        let places = others.map(|shelf| (shelf.name.as_str(), Some(shelf.id.clone())));
        let to = |(name, shelf)| send(name, Event::MovePage(id.into(), shelf));
        let places = std::iter::once(("Home", None)).chain(places).map(to).collect();
        menu.push(Entry::Items("Move to".into(), places));
        menu.push(Entry::Separator);
        menu.push(send(format!("Remove from “{}”", on.name), Event::Unpin(id.into())));
        menu
    }

    /// For a shelf's segment of the shelf bar.
    pub fn shelf_menu(&self, segment: usize) -> Vec<Entry> {
        let Some(shelf) = segment.checked_sub(1).and_then(|index| self.shelves().nth(index)) else {
            return vec![];
        };
        let (named, deleted) = (shelf.id.clone(), shelf.id.clone());
        vec![
            item("Rename…", move |ui| ui.tabs.begin_naming(&named)),
            Entry::Separator,
            item(format!("Delete “{}”", shelf.name), move |ui| ui.tabs.delete_shelf(&deleted)),
        ]
    }
}
