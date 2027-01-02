//! Everything Fiber's window shows over the page.

use std::collections::VecDeque;

use rune::{Anim, Cx, El, Key, KeyEvent, Mods, TextEdit, Transition, Tx, el};

use crate::{
    address_bar::{self, AddressBar},
    bubbles::{self, Bubbles},
    column::{
        self, Column, Placed,
        back::Back,
        edge::{self, Edge},
    },
    find::{self, Find},
    menu::{self, Menu},
    notice::{self, Notices},
    omnibar::{self, Omnibar},
    page::{self, Page},
    palette::{self, Palette},
    panel,
    passthrough::{self, Passthrough},
    peek::{self, Peek},
    popup::{self, Popup},
    profiles::{self, Profiles},
    prompt::{self, Prompts},
    rect::Rect,
    stand_in::{self, StandIn},
    style::{has_native_glass, place},
    swipe::{self, Swipe},
    tabs::{self, Tab, Tabs},
};

/// What has the keyboard while the UI does and nothing covers the window.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Keyboard {
    #[default]
    Prompt,
    Find,
}

/// What the browser does to the text field that has the keyboard, as it has the clipboard. In
/// fiber_ui.h's order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

/// What covers the window. In fiber_ui.h's order.
#[derive(Clone, Copy, PartialEq)]
pub enum Front {
    Nothing,
    Omnibar,
    Tabs,
    Profiles,
    Palette,
}

#[derive(Default)]
pub struct Ui {
    pub size: (f32, f32),
    pub address_bar: AddressBar,
    pub page: Page,
    pub peek: Peek,
    pub swipe: Swipe,
    pub column: Column,
    pub back: Back,
    pub edge: Edge,
    pub stand_in: StandIn,
    /// The tab that the active one was opened from, if it's a new tab.
    pub new_tab_from: Option<i32>,
    pub is_on_new_tab_edge: bool,
    /// Where a split's other page is, and what's in place of it.
    pub beside: (Rect, StandIn),
    pub stand_in_events: VecDeque<stand_in::Event>,
    pub find: Find,
    pub notices: Notices,
    pub passthrough: Passthrough,
    pub bubbles: Bubbles,
    pub prompts: Prompts,
    pub omnibar: Omnibar,
    pub palette: Palette,
    pub tabs: Tabs,
    pub profiles: Profiles,
    pub popup: Option<Popup>,
    pub menu: Menu,
    pub edits: VecDeque<Edit>,
    /// Whether a page is in full screen, with nothing of the window's over it but prompts.
    pub is_alone: bool,
    /// Whether the last key was left for the page.
    pub passed: bool,
    keyboard: Keyboard,
    /// Whether the UI has the keyboard.
    focused: bool,
    active_tab: Option<i32>,
    /// The prompt that last took it.
    prompt: Option<i32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Along {
    on_page: Option<(Option<(f32, f32, f32)>, bool, (f32, f32))>,
    beside: Option<Option<(f32, f32, f32)>>,
    falls: Option<(f32, f32)>,
    near: f32,
    is_back: bool,
    /// Where the page's edge is, which the sidebar goes by.
    edge: f32,
}

impl Along {
    pub fn is_on_page(&self) -> bool {
        self.on_page.is_some() || self.beside.is_some() || self.falls.is_some()
    }
}

impl Ui {
    /// For the keys no text field used.
    pub fn key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if self.menu.is_open() {
            return true;
        }
        let used = match self.keyboard {
            _ if self.profiles.open => {
                self.profiles.key(event);
                true
            }
            _ if self.tabs.open => self.tabs.key(event),
            Keyboard::Prompt => self.prompts.key(event),
            Keyboard::Find => false,
        };
        if !used {
            self.passed = true;
            return true;
        }
        self.reveal_tab(tx);
        // Now rather than once Rune has worked out the key, as that would be twice the work.
        self.settle();
        true
    }

    /// Scrolls the list to the tab that's selected, if that's yet to be in sight.
    pub fn reveal_tab(&mut self, tx: &mut Tx) {
        if std::mem::take(&mut self.tabs.reveal)
            && let Some(item) = &self.tabs.selected
        {
            tx.scroll_into_view(tabs::key(item));
        }
    }

    /// Whether the key only goes from one of the tabs to the next.
    pub fn steps(&self, event: &KeyEvent) -> bool {
        let is_step = matches!(event.key, Key::Up | Key::Down) && event.mods == Mods::NONE;
        let is_theirs = self.tabs.open && self.tabs.naming.is_none() && !self.profiles.open;
        is_step && is_theirs && !self.menu.is_open()
    }

    pub fn shows_anything(&self) -> bool {
        self.omnibar.open
            || self.palette.open
            || self.tabs.open
            || self.profiles.is_shown()
            || self.stand_in != StandIn::None
            || self.find.open
            || self.peek.shows_anything()
            || self.swipe.is_shown()
            || self.column.is_away()
            || self.back.is_shown()
            || self.notices.shows_anything()
            || self.edge.is_shown()
            || self.passthrough.is_shown()
            || self.has_address_bar()
            || self.bubbles.shows_anything()
            || self.page.shows_anything()
            || self.prompts.shows_anything()
            || self.menu.is_open()
            || self.popup.is_some()
    }

    fn has_address_bar(&self) -> bool {
        self.address_bar.height > 0. && !self.is_alone
    }

    /// What of it is drawn by where the pages are, so that it's only drawn again if that changes,
    /// and not whenever they move.
    pub fn along(&self) -> Along {
        let has_on_page =
            self.peek.shows_anything() || self.omnibar.is_seen() || self.stand_in != StandIn::None;
        let has_beside = self.beside.1 != StandIn::None;
        let at = |place: Option<(Rect, f32)>| place.map(|(rect, scale)| (rect.x, rect.y, scale));
        let place = at(self.back.page_place());
        Along {
            on_page: has_on_page.then(|| (place, self.back.is_shown(), self.column.offset())),
            beside: has_beside.then(|| at(self.back.beside_place())),
            falls: self.column.draws().then(|| self.column.offset()),
            near: self.near(),
            is_back: self.back.is_shown(),
            edge: self.back.edge(),
        }
    }

    /// The tab whose edge the active one has at its top, as it's a new tab.
    fn new_tab_edge(&self) -> Option<i32> {
        let is_new_tab = matches!(self.stand_in, StandIn::NewTab | StandIn::Incognito);
        self.new_tab_from.filter(|_| is_new_tab)
    }

    /// Whether there are tabs in sight with none of the lists of them open.
    pub fn shows_edges(&self) -> bool {
        let new_tab = self.new_tab_edge().is_some() || self.column.leaving_new_tab().is_some();
        self.edge.is_shown() || new_tab
    }

    fn whole(&self) -> Placed {
        Placed { rect: Rect { x: 0., y: 0., w: self.size.0, h: self.size.1 }, radius: 0. }
    }

    /// Where the page that the omnibar is on is, as it goes with that, and the omnibar's opacity:
    /// less the further the window steps back, as the list has the address then.
    pub fn omnibar_place(&self) -> (Placed, f32) {
        let there = self.whole();
        if !self.omnibar.is_seen() {
            return (there, 1.);
        }
        let is_left = self.omnibar.tab != self.active_tab;
        if let Some([active, asked]) = self.back.places() {
            let placed = if is_left { asked } else { active };
            let share = 1. - self.back.share();
            return placed.map_or((there, 0.), |it| (it, share * self.back.opacity(it.rect)));
        }
        // The falling tab is drawn over the browser's glass, and would leave only the words on it.
        let is_hidden = is_left && self.column.drops() && has_native_glass();
        let placed = self.column.place(is_left, self.size).unwrap_or(there);
        (placed, if is_hidden { 0. } else { 1. })
    }

    /// How much there is of what's over the page, which goes as it's stepped back from.
    fn near(&self) -> f32 {
        (1. - 4. * self.back.share()).clamp(0., 1.)
    }

    /// Where what goes over the page is: all of the window, or a split's side or a peek's card.
    pub fn over_page(&self) -> Rect {
        let page = self.page.place().0;
        let (w, h) = self.size;
        if page.w > 0. && page.h > 0. { page } else { Rect { x: 0., y: 0., w, h } }
    }

    fn is_covered(&self) -> bool {
        self.omnibar.open || self.palette.open || self.tabs.open || self.profiles.open
    }

    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    pub fn take_keyboard(&mut self, keyboard: Keyboard) {
        self.keyboard = keyboard;
        self.settle();
    }

    pub fn finds(&self) -> bool {
        self.focused && self.find.open && self.keyboard == Keyboard::Find && !self.is_covered()
    }

    /// After anything that may change what has the keyboard, which a prompt takes as it comes.
    /// Returns whether that changed.
    pub fn settle(&mut self) -> bool {
        // The browser doesn't blur glass under glass, so prompts wait while these are up.
        self.prompts.set_covered(self.is_covered());
        let steps = self.back.follow(&mut self.tabs, self.page.gap);
        let prompt = self.prompts.shown();
        if std::mem::replace(&mut self.prompt, prompt) != prompt || !self.find.open {
            self.keyboard =
                if prompt.is_some() || !self.find.open { Keyboard::Prompt } else { Keyboard::Find };
        }
        let (prompts, finds) = (self.focused && self.keyboard == Keyboard::Prompt, self.finds());
        // Rune takes it from a field as something else is pressed.
        let types = self.omnibar.open;
        if self.omnibar.open {
            (self.omnibar.tab, self.omnibar.trip) = (self.active_tab, self.column.trips);
        }
        let changed = self.prompts.set_focused(prompts)
            | (self.find.field.focused != finds)
            | (self.omnibar.field.focused != types)
            | (self.palette.field.focused != self.palette.open)
            | (self.profiles.name.focused != self.profiles.is_naming());
        (self.find.field.focused, self.omnibar.field.focused) = (finds, types);
        self.palette.field.focused = self.palette.open;
        let Rect { w, h, .. } = self.over_page();
        let find = self.find.open.then(|| find::rect(w));
        let passthrough = self.passthrough.is_shown().then(|| passthrough::rect(w));
        let obstacles = find.into_iter().chain(passthrough).collect();
        let changed = changed | self.bubbles.set_room((w, h), obstacles, self.is_covered());
        self.profiles.name.focused = self.profiles.is_naming();
        changed | steps
    }

    /// The text field that has the keyboard, unless it's a password.
    pub fn typed_in(&self) -> Option<&TextEdit> {
        match self.keyboard {
            _ if self.omnibar.open => Some(&self.omnibar.field),
            _ if self.palette.open => Some(&self.palette.field),
            _ if self.profiles.open => Some(&self.profiles.name),
            _ if self.tabs.open => self.tabs.naming.as_ref().map(|_| &self.tabs.name),
            Keyboard::Prompt => self.prompts.typed_in(),
            Keyboard::Find => Some(&self.find.field),
        }
    }

    pub fn typed_in_mut(&mut self) -> Option<&mut TextEdit> {
        match self.keyboard {
            _ if self.omnibar.open => Some(&mut self.omnibar.field),
            _ if self.palette.open => Some(&mut self.palette.field),
            _ if self.profiles.open => Some(&mut self.profiles.name),
            _ if self.tabs.open => self.tabs.naming.is_some().then_some(&mut self.tabs.name),
            Keyboard::Prompt => self.prompts.typed_in_mut(),
            Keyboard::Find => Some(&mut self.find.field),
        }
    }

    pub fn show_field_menu(&mut self, at: (f32, f32)) {
        let edit = |label, edit| menu::item(label, move |ui: &mut Self| ui.edits.push_back(edit));
        let has_selection = !self.selected_text().is_empty();
        let mut entries = vec![];
        if has_selection {
            entries.extend([edit("Cut", Edit::Cut), edit("Copy", Edit::Copy)]);
        }
        entries.extend([edit("Paste", Edit::Paste), edit("Select All", Edit::SelectAll)]);
        self.menu.show(at, entries);
    }

    pub fn selected_text(&self) -> &str {
        self.typed_in().map_or("", |field| {
            &field.text[field.anchor.min(field.focus)..field.anchor.max(field.focus)]
        })
    }

    pub fn set_active_tab(&mut self, tab: Option<i32>) {
        self.prompts.set_active_tab(tab);
        self.notices.set_active_tab(tab);
        self.edge.set_active_tab(tab);
        self.active_tab = tab;
        self.settle();
    }

    /// Whether something the pointer can be on is over the page, while neither the omnibar nor the
    /// tabs are.
    pub fn has_panel(&self) -> bool {
        self.prompts.shown().is_some()
            || self.find.open
            || self.peek.shows_anything()
            || self.menu.is_open()
            || self.popup.is_some()
            || self.edge.is_shown()
            || self.passthrough.is_shown()
            || self.bubbles.shows_anything()
            || self.stand_in != StandIn::None
    }

    pub fn show_find(&mut self, open: bool) {
        self.find.open = open;
        self.settle();
    }

    pub fn set_alone(&mut self, alone: bool) {
        self.is_alone = alone;
        self.bubbles.is_hidden = alone;
        if alone {
            self.notices.dismiss();
            self.edge.dismiss();
        }
        self.settle();
    }

    pub fn is_on(&self, tab: i32) -> bool {
        self.active_tab == Some(tab)
    }

    /// To the tab whose page's edge is at the bottom of the window, from there.
    pub fn go_to_edge(&mut self, tab: i32) {
        self.column.comes_from_edge = true;
        self.tabs.events.push_back(tabs::Event::Select(tab));
    }

    /// In place of what else covers the window.
    pub fn show(&mut self, front: Front) {
        self.menu.close();
        self.page.hide_status();
        self.notices.dismiss();
        self.edge.dismiss();
        self.omnibar.set_open(front == Front::Omnibar);
        self.tabs.set_open(front == Front::Tabs);
        self.profiles.set_open(front == Front::Profiles);
        self.palette.set_open(front == Front::Palette);
        self.settle();
    }

    /// Asks the browser to close the omnibar or the palette.
    pub fn dismiss(&mut self) {
        if self.palette.open {
            self.palette.events.push_back(palette::Event::Close);
        } else {
            self.omnibar.events.push_back(omnibar::Event::Close);
        }
    }

    pub fn set_tabs(&mut self, tabs: Vec<Tab>, active: Option<i32>) {
        self.edge.set_tabs(&tabs);
        self.palette.set_window_tabs(tabs.iter().map(|tab| tab.id), active);
        self.tabs.set_tabs(tabs, active);
    }
}

/// As large as the window, for what's on a page that's at `(x, y)`, `scale` of its size.
fn on_page(ui: &Ui, key: impl Into<String>, (x, y): (f32, f32), scale: f32) -> El {
    el().key(key.into())
        .absolute(x, y)
        .size(ui.size.0, ui.size.1)
        .frame_motion(Anim::INSTANT)
        .origin(0., 0.)
        .scale(scale)
        .scale_motion(Anim::INSTANT)
        .opacity_motion(Anim::INSTANT)
        .transition(Transition::none())
}

/// What's in place of the split's other page, which goes where that does.
fn beside(ui: &Ui) -> El {
    let (rect, scale) = ui.back.beside_place().unwrap_or((ui.whole().rect, 1.));
    on_page(ui, "beside", (rect.x, rect.y), scale).opacity(ui.back.beside_opacity()).children(
        (!ui.profiles.open).then(|| stand_in::beside(&ui.beside.1, ui.beside.0)).flatten(),
    )
}

/// The grip in a split's gap. It goes with that as the window steps back, and is soon gone, as the
/// gap can't be dragged from there.
fn grip(ui: &Ui) -> El {
    let rect = ui.back.split_place().unwrap_or(ui.whole()).rect;
    let is_covered = ui.omnibar.open || ui.palette.open || ui.profiles.open;
    on_page(ui, "on-gap", (rect.x, rect.y), rect.w / ui.size.0.max(1.))
        .opacity(ui.near())
        .children(page::grip(&ui.page).filter(|_| !is_covered))
}

/// What dims the page under the omnibar or the palette, and the omnibar. The palette is of all the
/// tabs, so that stays as the pages go.
fn omnibar(ui: &Ui) -> (El, El) {
    let on = |key: &str, (Placed { rect, radius }, opacity): (Placed, f32)| {
        let scale = rect.w / ui.size.0.max(1.);
        // Anew with each page, or it would come from the one before.
        let key = format!("{key}-{}", ui.omnibar.trip);
        let on = on_page(ui, key, (rect.x, rect.y), scale).opacity(opacity);
        let on = if ui.column.sets_out() { on.instant_entrances() } else { on };
        (on, radius / scale.max(0.01))
    };
    let place = ui.omnibar_place();
    // One for both, so that going from one to the other doesn't brighten the page.
    let (dimming, radius) = on("dims", if ui.palette.open { (ui.whole(), 1.) } else { place });
    let dims = ui.omnibar.open || ui.palette.open;
    let dimming = dimming.children(dims.then(|| panel::dimming(ui.size, radius)));
    (dimming, on("omnibar", place).0.children(omnibar::view(&ui.omnibar, ui.size)))
}

/// The edge at a new tab's top, of the page it was opened from, and that of a new tab that's going.
fn new_tab_edges(ui: &Ui) -> Vec<El> {
    if ui.profiles.open {
        return vec![];
    }
    let find = |id: i32| ui.tabs.tabs.iter().find(|tab| tab.id == id);
    let here = ui.new_tab_edge().and_then(find).and_then(|tab| {
        let (at, scale) = match ui.back.page_place() {
            Some((rect, scale)) => ((rect.x, rect.y), scale),
            None if ui.back.is_shown() => return None,
            None => (ui.column.offset(), 1.),
        };
        let back = ui.back.share();
        let edge = edge::over_new_tab(tab, ui.over_page(), ui.is_on_new_tab_edge, back);
        let opacity = ui.back.page_opacity() * (1. - ui.back.page_dimming());
        // Keyed by the tab it's from, which the browser says a moment after the new tab is there.
        let key = format!("on-new-tab-{}", tab.id);
        Some(on_page(ui, key, at, scale).opacity(opacity).child(edge))
    });
    let leaving = ui.column.leaving_new_tab().and_then(|(from, rect)| {
        let page = Rect { x: 0., y: 0., ..rect };
        let edge = edge::over_new_tab(find(from)?, page, false, 0.);
        Some(on_page(ui, "on-left-new-tab", (rect.x, rect.y), 1.).child(edge))
    });
    here.into_iter().chain(leaving).collect()
}

pub fn view(ui: &Ui, _: &mut Cx<Ui>) -> El {
    let page = ui.over_page();
    let size = (page.w, page.h);
    let new_tab = new_tab_edges(ui);
    let (dimming, omnibar) = omnibar(ui);
    // Under what else is over the page, but otherwise over what dims that, as it can be clicked.
    let is_under = ui.prompts.shown().is_some() || ui.find.open || ui.notices.shows_anything();
    let (under, over) = if is_under { (new_tab, vec![]) } else { (vec![], new_tab) };
    // What's in the page's place, or right on it, moves with it.
    let (on_page_at, scale) = match ui.back.page_place() {
        Some((rect, scale)) => ((rect.x, rect.y), scale),
        None => (ui.column.offset(), 1.),
    };
    let in_place = place(el(), ui.whole().rect).key(format!("in-place-{}", ui.column.trips));
    let in_place = if ui.column.sets_out() { in_place.instant_entrances() } else { in_place };
    let on_page = on_page(ui, "on-page", on_page_at, scale)
        .opacity(ui.back.page_opacity())
        .child(peek::view(&ui.peek, ui.size))
        // What the UI draws isn't blurred under the profiles.
        .child(
            in_place.children(
                (!ui.profiles.open)
                    .then(|| stand_in::view(&ui.stand_in, ui.page.place().0, ui.page.place().1))
                    .flatten(),
            ),
        );
    // Rune knows what has no key by its place among the others, and what's here comes and goes.
    let over_page = place(el(), page)
        .key("over-page")
        .children(find::view(&ui.find, size))
        .children(passthrough::view(&ui.passthrough, size.0))
        .children(bubbles::view(&ui.bubbles))
        .children(prompt::view(&ui.prompts, size));
    // Apart from what's near, as ⌘W closes the window with the page stepped back from too.
    let notice = notice::view(&ui.notices, size.0, ui.find.open);
    let notices = place(el(), page).key("notices").children(notice);
    el().w_full()
        .h_full()
        .children(swipe::view(&ui.swipe, ui.page.place()))
        .children(column::view(&ui.column))
        .child(beside(ui))
        .child(on_page)
        .children(under)
        .child(grip(ui))
        .child(notices)
        .child(
            el().key("near")
                .absolute(0., 0.)
                .size(ui.size.0, ui.size.1)
                .opacity(ui.near())
                .opacity_motion(Anim::INSTANT)
                .children(edge::view(&ui.edge, &ui.tabs.tabs, ui.size))
                .children(page::view(&ui.page))
                .child(over_page),
        )
        .children(ui.has_address_bar().then(|| address_bar::view(&ui.address_bar, ui.size.0)))
        .child(dimming)
        .children(over)
        .child(omnibar)
        .children(omnibar::numbers(&ui.omnibar))
        .children(palette::view(&ui.palette, ui.size))
        .child(tabs::view(&ui.tabs, &ui.back))
        .children(ui.popup.as_ref().map(|popup| popup::view(popup, &ui.tabs, ui.size)))
        .children(profiles::view(&ui.profiles, ui.size))
        .children(menu::view(&ui.menu))
}
