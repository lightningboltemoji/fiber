//! The menu a right-click opens, the UI's own or the browser's. This has what's on it, and Rune's
//! kit draws it.

use std::{collections::VecDeque, rc::Rc};

use rune::El;
use rune_kit::{Kit, Menu as KitMenu, MenuEntry, MenuItem, MenuState};

use crate::{
    style::{BORDER, OVERLAP_BLUR, OVERLAP_GLASS, rgba},
    ui::Ui,
};

const KEY: &str = "menu";
pub const RADIUS: f32 = 10.;

#[derive(Clone)]
pub enum Entry {
    Item(String, Rc<dyn Fn(&mut Ui)>),
    /// A submenu.
    Items(String, Vec<Entry>),
    /// One of the browser's.
    Choice(Choice),
    Separator,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub id: i32,
    pub title: String,
    pub enabled: bool,
    pub checked: bool,
    pub hidden: bool,
}

/// What became of a menu of the browser's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Chosen(i32),
    /// Which also comes after `Chosen`.
    Closed,
}

pub fn item(label: impl Into<String>, action: impl Fn(&mut Ui) + 'static) -> Entry {
    Entry::Item(label.into(), Rc::new(action))
}

#[derive(Default)]
pub struct Menu {
    at: (f32, f32),
    entries: Vec<Entry>,
    state: MenuState,
    pub events: VecDeque<Event>,
    /// Whether it's the browser's, which hasn't heard yet that it closed.
    is_browsers: bool,
}

impl Menu {
    pub fn show(&mut self, at: (f32, f32), entries: Vec<Entry>) {
        (self.at, self.entries) = (at, entries);
        if !self.entries.is_empty() {
            self.state.open();
        }
    }

    pub fn show_browsers(&mut self, at: (f32, f32), entries: Vec<Entry>) {
        self.show(at, entries);
        self.is_browsers = self.is_open();
    }

    pub fn update(&mut self, choice: Choice) {
        fn find(entries: &mut [Entry], id: i32) -> Option<&mut Choice> {
            entries.iter_mut().find_map(|entry| match entry {
                Entry::Choice(choice) if choice.id == id => Some(choice),
                Entry::Items(_, entries) => find(entries, id),
                _ => None,
            })
        }
        if let Some(entry) = find(&mut self.entries, choice.id) {
            *entry = Choice { checked: entry.checked, ..choice };
        }
    }

    pub fn close(&mut self) {
        self.state.close();
    }

    pub fn tell_closed(&mut self) {
        if self.is_browsers && !self.is_open() {
            self.is_browsers = false;
            self.events.push_back(Event::Closed);
        }
    }

    pub fn is_open(&self) -> bool {
        self.state.is_open()
    }

    /// The keys Rune's kit gives the menu's panel and its submenus.
    pub fn panel_keys(&self) -> impl Iterator<Item = String> {
        fn collect(key: &str, entries: &[Entry], keys: &mut Vec<String>) {
            keys.push(format!("{key}-menu"));
            for (index, entry) in shown(entries).enumerate() {
                if let Entry::Items(_, entries) = entry {
                    collect(&format!("{key}-item{index}-sub"), entries, keys);
                }
            }
        }
        let mut keys = vec![];
        collect(KEY, &self.entries, &mut keys);
        keys.into_iter()
    }

    pub fn labels(&self) -> Vec<&str> {
        let label = |entry| match entry {
            &Entry::Item(ref label, _) | &Entry::Items(ref label, _) => label.as_str(),
            Entry::Choice(choice) => choice.title.as_str(),
            Entry::Separator => "-",
        };
        self.entries.iter().map(label).collect()
    }
}

fn kit() -> Kit {
    let mut kit = Kit::neutral(true);
    kit.radius.md = RADIUS;
    kit.c.text_base = rgba(0xffffffe6);
    kit.c.icon_base = rgba(0xffffff99);
    kit.c.hover = rgba(0xffffff24);
    kit
}

fn shown(entries: &[Entry]) -> impl Iterator<Item = &Entry> {
    let is_hidden = |entry: &&Entry| matches!(entry, Entry::Choice(Choice { hidden: true, .. }));
    entries.iter().filter(move |entry| !is_hidden(entry))
}

fn kit_items(entries: &[Entry]) -> impl Iterator<Item = MenuEntry> {
    shown(entries).map(kit_item)
}

fn kit_item(entry: &Entry) -> MenuEntry {
    MenuEntry::item(match entry {
        Entry::Separator => return MenuEntry::Separator,
        Entry::Item(label, action) => {
            let action = action.clone();
            MenuItem::new(label).on_select(move |ui: &mut Ui| action(ui))
        }
        Entry::Items(label, entries) => {
            MenuItem::new(label).submenu_entries(kit_items(entries).collect())
        }
        Entry::Choice(Choice { id, title, enabled, checked, .. }) => {
            let id = *id;
            let choose = move |ui: &mut Ui| ui.menu.events.push_back(Event::Chosen(id));
            let item = MenuItem::new(title).disabled(!enabled).on_select(choose);
            if *checked { item.checked(true) } else { item }
        }
    })
}

pub fn view(menu: &Menu) -> Vec<El> {
    let mut layer = vec![];
    let mut view = KitMenu::new(KEY)
        .at(menu.at.0, menu.at.1)
        .min_width(180.)
        .padding(5.)
        .backdrop_blur(OVERLAP_BLUR)
        .surface_fill(rgba(OVERLAP_GLASS))
        .inner_border(1.)
        .border_color(rgba(BORDER))
        .modal_secondary_repost(true)
        .open_state(&menu.state, |ui: &mut Ui| &mut ui.menu.state);
    for entry in kit_items(&menu.entries) {
        view = match entry {
            MenuEntry::Item(item) => view.item(*item),
            _ => view.separator(),
        };
    }
    view.build_overlay(&kit(), &mut layer);
    layer
}
