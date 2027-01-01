//! The tab overlay: the window's tabs, pins and shelves, while it's back from its page. This keeps
//! what it shows and says what the user does with it; `view` draws it.

mod download_list;
pub mod downloads;
mod drag;
pub mod extensions;
mod held;
pub mod layout;
mod menus;
mod shelf_bar;
mod shelves;
mod split;
mod view;

use std::{cell::Cell, cmp::Ordering, collections::VecDeque};

use rune::{Key, KeyEvent, Pixels, TextEdit};

use crate::column::Way;

pub use download_list::{
    CLEAR_KEY, DOWNLOADS_KEY, SHOW_ALL_KEY, SUMMARY_KEY, download_button_key, download_key,
    downloads_radius, ring, waiting_row,
};
use downloads::{Action, Download};
pub use drag::{Carried, Dragged, Target};
use held::Held;
use layout::{Contents, Hold, Layout};
pub use shelf_bar::{BAR_KEY, BUTTON_KEY, FIELD_KEY, segment_key};
pub use split::{SPOT_KEY, Split};
pub use view::{
    DRAGGED_KEY, TITLE, bead_key, built_in_icon, carried_look, favicon, key, title_of, view,
};

/// How long a typed number waits for another digit, when one could follow it.
const NUMBER_TIMEOUT: f64 = 0.6;

#[derive(Clone, Default)]
pub struct Tab {
    pub id: i32,
    pub title: String,
    /// Its start through the host, and the rest.
    pub url: (String, String),
    pub favicon: Option<Pixels>,
    pub loading: bool,
    /// When it was last active, from any one time.
    pub last_used: f64,
}

impl Tab {
    pub fn full_url(&self) -> String {
        [self.url.0.as_str(), &self.url.1].concat()
    }
}

/// A pin, or a page on a shelf.
#[derive(Clone, Default)]
pub struct Pin {
    pub id: String,
    pub title: String,
    pub url: (String, String),
    pub favicon: Option<Pixels>,
    /// Its tab, if it's open here.
    pub tab: Option<i32>,
    pub loading: bool,
    pub at_pinned_url: bool,
}

#[derive(Clone, Default)]
pub struct Shelf {
    pub id: String,
    pub name: String,
    pub pages: Vec<Pin>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Pin(String),
    Tab(i32),
    /// A shelf's.
    Page(String),
    /// The split's right tab, in its spot.
    Spot,
}

/// One of the list's: a tab, or a shelf's page and its tab if it's open here.
pub struct Row<'a> {
    pub item: Item,
    pub tab: Option<&'a Tab>,
    pub page: Option<&'a Pin>,
}

impl<'a> Row<'a> {
    pub fn title(&self) -> &'a str {
        let page = self.page.map(|page| &page.title);
        self.tab.map(|tab| &tab.title).or(page).map_or("", String::as_str)
    }

    pub fn url(&self) -> Option<&'a (String, String)> {
        self.tab.map(|tab| &tab.url).or(self.page.map(|page| &page.url))
    }

    pub fn favicon(&self) -> Option<&'a Pixels> {
        let page = self.page.and_then(|page| page.favicon.as_ref());
        self.tab.and_then(|tab| tab.favicon.as_ref()).or(page)
    }
}

/// What the user did. Pins, shelves, their pages, downloads and extensions are called by their IDs.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A key had nothing to do.
    Refuse,
    Select(i32),
    /// Likewise, but the tabs stay open.
    GoTo(i32),
    Close(i32),
    /// Before the other tab, or after them all.
    Move(i32, Option<i32>),
    PinTab(i32),
    OpenPin(String),
    /// Takes its tab back to its page.
    ResetPin(String),
    /// Makes its tab's page its own.
    UpdatePin(String),
    /// To a place among the pins, or its shelf's pages.
    MovePin(String, usize),
    Unpin(String),
    AddShelf(String),
    RenameShelf(String, String),
    RemoveShelf(String),
    /// Puts the tab's page on the shelf.
    KeepTab(i32, String),
    /// To another shelf, or for none back to the window's own tabs.
    MovePage(String, Option<String>),
    /// Shows the tab on the right of the other one.
    Split(i32, i32),
    /// Opens a pin's or shelf's page again, on the right of the tab.
    SplitCopy(String, i32),
    EndSplit,
    SwapSplit,
    Download(String, Action),
    /// Takes those that are done with off the list.
    ClearDownloads,
    /// Opens Chrome's page of them.
    ShowDownloads,
    EditAddress,
    Dismiss,
    /// Presses its button, in the menu of them or not.
    RunExtension(String, bool),
    PinExtension(String, bool),
    /// Opens its own menu there.
    ExtensionMenu(String, (f32, f32)),
    ManageExtensions,
}

#[derive(Default)]
pub struct Tabs {
    pub open: bool,
    pub tabs: Vec<Tab>,
    pub pins: Vec<Pin>,
    pub active: Option<i32>,
    pub split: Option<Split>,
    pub incognito: bool,
    pub selected: Option<Item>,
    /// The one that was picked, as the overlay is about to close for it.
    pub picked: Option<Item>,
    /// How far right and down the cards have been scrolled toward the next.
    card_scroll: (f32, f32),
    /// While the user holds the key that goes through the recent ones.
    pub held: Option<Held>,
    /// The row whose close button the pointer is near, and whether it's on it.
    pub near_close: Option<(Item, bool)>,
    /// The page whose tab its row's button just closed. Another press would remove the page, so the
    /// button does nothing until the pointer has left it.
    disarmed: Option<String>,
    /// The pin whose bead is out.
    pub bead: Option<String>,
    /// Whether that's for Alt, which brings out the selected one's.
    has_bead_for_alt: bool,
    /// Whether the pointer is on that pin, and on its bead.
    rests: (bool, bool),
    pub numbered: bool,
    pub dragged: Option<Dragged>,
    /// What's drawn of a dragged row that isn't in the list.
    pub carried: Option<Carried>,
    /// Whether that's changing shape.
    pub reshapes: bool,
    /// Whether it does so at once, for a user who would rather that things didn't move.
    pub still: bool,
    /// Whether the download the pointer is down on is on its way out of the window.
    is_dragging_out: bool,
    pull: drag::Pull,
    pub scroll: f32,
    /// A row to scroll to, once it's laid out.
    pub reveal: bool,
    pub size: (f32, f32),
    pub now: f64,
    pub events: VecDeque<Event>,
    /// The digits typed so far, and when they're taken as they are.
    typed: Option<(usize, f64)>,
    hold: Cell<Option<Hold>>,
    /// Where the pointer has been since the overlay opened, or since a key was last pressed. Until
    /// it moves, it isn't pointing at what comes under it, though the browser says that it moves as
    /// the pages under it do.
    resting: Option<Resting>,
    /// The pin that the user was last on, here or in the window, and the one that they last used.
    last_pin: Option<String>,
    used_pin: Option<String>,
    /// How often it has opened, as each time it starts anew, though the last may still be going.
    openings: u32,
    pub pointer: (f32, f32),
    /// None in a window that has no pins or shelves.
    shelves: Option<Vec<Shelf>>,
    /// The shelf whose pages are listed, or none for the window's own tabs.
    pub listed: Option<String>,
    /// How wide the shelf bar's segments are: the window's own tabs' and each shelf's.
    segments: Vec<f32>,
    pub bar_scroll: f32,
    hovered_segment: Option<usize>,
    /// The shelf being named, in `name`.
    pub naming: Option<String>,
    pub name: TextEdit,
    /// Whether the next new shelf is one the user just added.
    adding: bool,
    /// A shelf the user deleted, and when that can no longer be undone.
    deleted: Option<(String, f64)>,
    /// Those in progress or to review first, and then the newest.
    pub downloads: Vec<Download>,
    peeks: Vec<(i32, i32)>,
    /// Whether the capsule is open, into the list of them.
    pub downloads_open: bool,
    hovered_download: Option<String>,
    /// None, with no puzzle piece, until the browser sends them. Empty if none are installed.
    extensions: Option<Vec<extensions::Extension>>,
    pinned_extensions: Vec<String>,
    /// Whether the menu of them is open.
    pub extensions_open: bool,
    /// Until when the capsule shows that the last one finished.
    finished_until: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Resting {
    /// It isn't known where until the browser first says.
    Somewhere,
    At((f32, f32)),
}

impl Tabs {
    pub fn set_open(&mut self, open: bool) {
        if self.open == open {
            return;
        }
        if !open {
            self.end_naming(true);
            self.commit_deletion();
        }
        self.open = open;
        self.held = None;
        self.resting = Some(Resting::Somewhere);
        self.openings += u32::from(open);
        // As it goes it's still seen, as it was.
        if open {
            self.hold.set(None);
            self.finished_until = None;
            self.listed = self.shelf_of_active();
            self.reveal_segment();
            self.selected = self.initial_selection();
            self.reveal_at_once();
            let used = self.pin_last_used();
            if used.is_some() && self.used_pin != used {
                (self.last_pin, self.used_pin) = (used.clone(), used);
            }
        }
        self.reveal = open;
        (self.near_close, self.bead, self.dragged, self.typed) = (None, None, None, None);
        self.carried = None;
        (self.disarmed, self.hovered_segment) = (None, None);
        self.numbered = false;
        self.show_downloads(false);
        self.show_extensions(false);
    }

    /// Has the list start out scrolled to the selection.
    fn reveal_at_once(&mut self) {
        let row = self.rows().iter().position(|row| self.is_selected(&row.item));
        self.scroll = row.map_or(0., |row| self.layout().scroll_to(row));
    }

    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
        self.hold.set(None);
    }

    pub fn set_tabs(&mut self, tabs: Vec<Tab>, active: Option<i32>) {
        self.change(|this| (this.tabs, this.active) = (tabs, active.map(|id| this.under(id))));
    }

    /// Each peek and the tab it's over, which is first and stands for both.
    pub fn set_peeks(&mut self, peeks: Vec<(i32, i32)>) {
        self.change(|this| {
            this.peeks = peeks;
            this.active = this.active.map(|id| this.under(id));
        });
    }

    /// The tab that a peek is over, or any other itself.
    fn under(&self, tab: i32) -> i32 {
        self.peeks.iter().find(|(_, peek)| *peek == tab).map_or(tab, |(lower, _)| *lower)
    }

    /// The tab of the peek that's over it.
    fn peek_over(&self, tab: i32) -> Option<&Tab> {
        let (_, peek) = self.peeks.iter().find(|(lower, _)| *lower == tab)?;
        self.tabs.iter().find(|tab| tab.id == *peek)
    }

    pub fn set_pins(&mut self, pins: Vec<Pin>) {
        self.change(|this| this.pins = pins);
        let out = |id: &String| self.pins.iter().any(|pin| pin.id == *id && pin.tab.is_some());
        self.bead = self.bead.take().filter(out);
    }

    /// Selects what takes the place of the selection, if `change` takes that away.
    fn change(&mut self, change: impl FnOnce(&mut Self)) {
        let before = self.rows().iter().position(|row| self.is_selected(&row.item));
        change(self);
        let there = match &self.selected {
            Some(Item::Pin(id)) => self.pins.iter().any(|pin| pin.id == *id),
            Some(Item::Spot) => self.split.is_some(),
            Some(item) => self.rows().iter().any(|row| row.item == *item),
            None => false,
        };
        if !there {
            let rows = self.rows();
            let next = before.and_then(|index| rows.get(index.min(rows.len().saturating_sub(1))));
            self.selected = next.map(|row| row.item.clone()).or_else(|| self.initial_selection());
        }
    }

    /// From one pin to another: along their row, or to one over or under it, wherever in that.
    pub fn way_between_pins(&self, from: usize, to: usize) -> Way {
        let columns = self.layout().columns.max(1);
        match (to / columns).cmp(&(from / columns)) {
            Ordering::Greater => Way::Up,
            Ordering::Less => Way::Down,
            Ordering::Equal if to > from => Way::Right,
            Ordering::Equal => Way::Left,
        }
    }

    fn pin_last_used(&self) -> Option<String> {
        let used = |id: i32| self.tabs.iter().find(|tab| tab.id == id).map(|tab| tab.last_used);
        let open = self.pins.iter().filter_map(|pin| Some((used(pin.tab?)?, &pin.id)));
        open.max_by(|(a, _), (b, _)| a.total_cmp(b)).map(|(_, id)| id.clone())
    }

    pub fn remember_pin(&mut self) {
        if let Some(Item::Pin(id)) = &self.selected
            && self.last_pin.as_ref() != Some(id)
        {
            self.last_pin = Some(id.clone());
        }
    }

    /// The pin that Up goes to from the list: of the row right over that, the one in line with the
    /// pin the user was last on.
    pub fn pin_over_list(&self) -> Option<usize> {
        let last = self.pins.iter().position(|pin| Some(&pin.id) == self.last_pin.as_ref());
        (!self.pins.is_empty()).then(|| last.unwrap_or(0) % self.layout().columns.max(1))
    }

    pub fn pin_at(&self, item: &Item) -> Option<usize> {
        self.pins.iter().position(|pin| Item::Pin(pin.id.clone()) == *item)
    }

    /// The pins over and under that one, and itself, from the top.
    pub fn pins_in_column(&self, pin: usize) -> Vec<Item> {
        let columns = self.layout().columns.max(1);
        let all = (pin % columns..self.pins.len()).step_by(columns).rev();
        all.map(|index| Item::Pin(self.pins[index].id.clone())).collect()
    }

    /// What the list has: a shelf's pages, or the tabs that aren't a pin's, a shelf's or in the
    /// split's spot.
    pub fn rows(&self) -> Vec<Row<'_>> {
        let tab = |id| self.tabs.iter().find(|tab| tab.id == id);
        if let Some(shelf) = self.listed_shelf() {
            let rows = shelf.pages.iter().map(|page| Row {
                item: Item::Page(page.id.clone()),
                tab: page.tab.and_then(tab),
                page: Some(page),
            });
            return rows.collect();
        }
        let kept = |id| {
            self.split.is_some_and(|split| split.right == id)
                || self.under(id) != id
                || self.kept().any(|pin| pin.tab == Some(id))
        };
        let tabs = self.tabs.iter().filter(|tab| !kept(tab.id));
        tabs.map(|tab| Row { item: Item::Tab(tab.id), tab: Some(tab), page: None }).collect()
    }

    /// The pins and the shelves' pages.
    fn kept(&self) -> impl Iterator<Item = &Pin> {
        self.pins.iter().chain(self.shelves().flat_map(|shelf| &shelf.pages))
    }

    pub fn tab_of(&self, item: &Item) -> Option<i32> {
        match item {
            Item::Tab(id) => self.tabs.iter().any(|tab| tab.id == *id).then_some(*id),
            Item::Pin(id) | Item::Page(id) => self.kept().find(|pin| pin.id == *id)?.tab,
            Item::Spot => self.split.map(|split| split.right),
        }
    }

    pub fn layout(&self) -> Layout {
        let contents = Contents {
            rows: self.rows().len() + usize::from(self.guest().is_some()),
            pins: self.pins.len(),
            explains_empty: self.listed.is_some(),
            bar: self.shelves.is_some().then(|| (&*self.segments, self.bar_button_width())),
            downloads: self
                .downloads_summary()
                .map(|summary| download_list::capsule_width(&summary)),
            extensions: self.extensions_width(),
        };
        let layout = Layout::new(self.size, contents, self.hold.get().filter(|_| self.open));
        if self.open {
            self.hold.set(Some(layout.hold));
        }
        layout
    }

    /// Closing from the list keeps the rows where they are, even once a switch of shelves has the
    /// shelf bar stay instead.
    fn hold_panel(&self) {
        self.hold.set(Some(Hold::Top(self.layout().panel.y)));
    }

    fn is_selected(&self, item: &Item) -> bool {
        self.selected.as_ref() == Some(item)
    }

    fn initial_selection(&self) -> Option<Item> {
        let active = |pin: &&Pin| pin.tab.is_some() && pin.tab == self.active;
        let pin = |pin: &Pin| Item::Pin(pin.id.clone());
        let spot = self.split.filter(|split| Some(split.right) == self.active);
        (self.pins.iter().find(active).map(pin))
            .or(spot.map(|_| Item::Spot))
            .or_else(|| self.initial_row())
            .or_else(|| self.pins.first().map(pin))
    }

    fn initial_row(&self) -> Option<Item> {
        let rows = self.rows();
        let active = rows.iter().find(|row| row.tab.is_some_and(|tab| self.leads(tab.id)));
        active.or(rows.first()).map(|row| row.item.clone())
    }

    fn select(&mut self, item: Option<Item>) {
        if item.is_some() {
            self.selected = item;
            self.reveal = true;
            self.bring_out_bead();
        }
    }

    /// While Alt is held, the selected pin's, if it's open.
    fn bring_out_bead(&mut self) {
        let selected = match &self.selected {
            Some(Item::Pin(id)) if self.numbered => Some(id),
            _ => None,
        };
        let is_open = |id: &&String| self.pins.iter().any(|it| it.id == **id && it.tab.is_some());
        if let Some(id) = selected.filter(is_open).cloned() {
            (self.bead, self.has_bead_for_alt) = (Some(id), true);
        } else if std::mem::take(&mut self.has_bead_for_alt) {
            self.bead = None;
        }
    }

    /// What stands for the tab in the overlay: for the split's right one, its left.
    pub fn item_of(&self, tab: i32) -> Option<Item> {
        let tab = self.split.filter(|split| split.right == tab).map_or(tab, |split| split.left);
        let tab = self.under(tab);
        let of = |pin: &&Pin| pin.tab == Some(tab);
        let page = |shelf: &Shelf| shelf.pages.iter().find(of).map(|it| Item::Page(it.id.clone()));
        let pin = self.pins.iter().find(of).map(|pin| Item::Pin(pin.id.clone()));
        let is_there = self.tabs.iter().any(|it| it.id == tab);
        pin.or_else(|| self.shelves().find_map(page)).or(is_there.then_some(Item::Tab(tab)))
    }

    /// As a row would have it, listed or not.
    pub fn row_of(&self, item: &Item) -> Option<Row<'_>> {
        let id = self.tab_of(item);
        let tab = id.and_then(|id| self.tabs.iter().find(|tab| tab.id == id));
        let page = match item {
            Item::Pin(id) | Item::Page(id) => self.kept().find(|pin| pin.id == *id),
            _ => None,
        };
        (tab.is_some() || page.is_some()).then(|| Row { item: item.clone(), tab, page })
    }

    /// Extensions do what they do to the active tab's page, which is to be the one that's shown.
    pub fn use_extension(&mut self, event: Event) {
        match self.shown_elsewhere().map(|tab| tab.map(|tab| tab.id)) {
            Some(Some(tab)) => self.events.push_back(Event::GoTo(tab)),
            // A pin or a shelf's page opens for it.
            Some(None) => self.selected.clone().iter().for_each(|item| self.pick(item)),
            None => {}
        }
        self.events.push_back(event);
    }

    /// What the card is of, or would be: what's selected, or as something's held over the split's
    /// spot, the page that it goes beside. A split's right tab is on its left's, and a peek on that
    /// of the tab it's over.
    pub fn on_card(&self) -> Option<Item> {
        let held = self.dragged.as_ref().filter(|dragged| dragged.to == Target::Split);
        let of_active = || self.active.and_then(|active| self.item_of(active));
        match (held, &self.selected) {
            (Some(held), _) => self.left_of(held.tab()).and_then(|left| self.item_of(left)),
            (None, Some(Item::Spot) | None) => of_active(),
            (None, selected) => selected.clone(),
        }
    }

    /// What the address and the extensions are for: the one that's on the card, or of a split's
    /// two, the one that's selected.
    pub(super) fn addressed(&self) -> Option<Item> {
        let is_right = self.selected == Some(Item::Spot) && self.dragged.is_none();
        if is_right { Some(Item::Spot) } else { self.on_card() }
    }

    /// The tab of what's `addressed()`, or `Some(None)` for a page that isn't open. None if it's
    /// the active one.
    pub fn shown_elsewhere(&self) -> Option<Option<&Tab>> {
        self.addressed_elsewhere().filter(|_| self.open)
    }

    /// The same, but also as the overlay closes, while the sidebar is still seen.
    fn addressed_elsewhere(&self) -> Option<Option<&Tab>> {
        let tab = self.tab_of(&self.addressed()?);
        let is_active = tab.is_some_and(|tab| self.leads(tab));
        (!is_active).then(|| self.tabs.iter().find(|it| Some(it.id) == tab))
    }

    /// Edits the address, going to the page it's of first.
    pub fn press_address(&mut self) {
        if let Some(item) = self.selected.clone().filter(|_| self.shown_elsewhere().is_some()) {
            self.pick(&item);
        }
        self.events.push_back(Event::EditAddress);
    }

    /// How many tabs but the active one were used after it.
    pub fn recency(&self, tab: i32) -> Option<usize> {
        let of = |id| self.tabs.iter().find(|tab| tab.id == id).map(|tab| tab.last_used);
        let used = of(tab)?;
        let later = |other: &&Tab| other.last_used > used && !self.leads(other.id);
        Some(self.tabs.iter().filter(later).count())
    }

    /// Goes to other cards by scrolling over them: a notch of a wheel is a card, and so is as far
    /// as `CARD_SCROLL` for fingers. Returns whether it got to another.
    pub fn scroll_cards(&mut self, (right, down): (f32, f32), is_wheel: bool) -> bool {
        const CARD_SCROLL: f32 = 70.;
        // How far a notch scrolls. On Linux a wheel that turns more finely sends parts of one.
        // AppKit speeds wheels up, so on the Mac however little it says is a whole one.
        const NOTCH: f32 = if cfg!(target_os = "macos") { 0.01 } else { 53. };
        let turned = |by: f32| (by / NOTCH).clamp(-1., 1.) * CARD_SCROLL;
        let (right, down) = match is_wheel {
            true if right.abs() > down.abs() => (turned(right), 0.),
            true => (0., turned(down)),
            false => (right, down),
        };
        let (x, y) = self.card_scroll;
        let turns_back = is_wheel && (right * x < 0. || down * y < 0.);
        self.card_scroll = if turns_back { (right, down) } else { (x + right, y + down) };
        let before = self.selected.clone();
        loop {
            let (x, y) = self.card_scroll;
            let is_across = x.abs() > y.abs();
            let scrolled = if is_across { x } else { y };
            if scrolled.abs() < CARD_SCROLL {
                break;
            }
            let by = scrolled.signum();
            let rest = scrolled - by * CARD_SCROLL;
            // Fingers don't go quite straight, and how far they strayed isn't the start of another.
            self.card_scroll = if is_across { (rest, 0.) } else { (0., rest) };
            let by = if is_across { (by as isize, 0) } else { (0, -by as isize) };
            let next = self.on_card().and_then(|card| self.card_beside(&card, by));
            self.select(next);
        }
        self.selected != before
    }

    pub fn stop_cards(&mut self) {
        self.card_scroll = (0., 0.);
    }

    /// Where scrolling goes from a card: as the arrows do, but not sideways from the end of a row
    /// of pins on to the next row, which would roll the cards up or down.
    fn card_beside(&self, card: &Item, by: (isize, isize)) -> Option<Item> {
        let next = self.beside(card, by)?;
        let leaves_row = by.0 != 0
            && !self.way_between_pins(self.pin_at(card)?, self.pin_at(&next)?).is_sideways();
        (!leaves_row).then_some(next)
    }

    pub fn show(&mut self, item: &Item) {
        self.select(Some(item.clone()));
    }

    /// Switches to its tab, or opens it.
    pub fn pick(&mut self, item: &Item) {
        self.picked = Some(item.clone());
        let tab = self.tab_of(item);
        self.events.push_back(match (tab, item) {
            (Some(tab), _) if self.is_settled_on(tab) => Event::Dismiss,
            (None, Item::Spot) => Event::Dismiss,
            (_, Item::Pin(id)) | (None, Item::Page(id)) => Event::OpenPin(id.clone()),
            (Some(tab), _) => Event::Select(tab),
            (None, Item::Tab(tab)) => Event::Select(*tab),
        });
    }

    /// Goes to what's selected, as Return does. While the user goes through the recent ones it only
    /// closes.
    pub fn finish(&mut self) {
        match self.selected.clone().filter(|_| self.held.is_none()) {
            Some(item) => self.pick(&item),
            None => self.events.push_back(Event::Dismiss),
        }
    }

    fn close_selected(&mut self) {
        self.hold_panel();
        let tab = self.selected.as_ref().and_then(|item| self.tab_of(item));
        self.events.extend(tab.map(Event::Close));
    }

    fn remove_selected(&mut self) {
        if let Some(Item::Page(id)) = &self.selected {
            self.events.push_back(Event::Unpin(id.clone()));
            self.hold_panel();
        } else {
            self.events.push_back(Event::Refuse);
        }
    }

    /// A row's close button: a tab closes, a shelf's page keeping its row, and a page without a
    /// tab is removed.
    pub fn press_close(&mut self, item: &Item) {
        self.hold_panel();
        match (self.tab_of(item), item) {
            (Some(tab), _) => {
                if let Item::Page(id) = item {
                    self.disarmed = Some(id.clone());
                }
                self.events.push_back(Event::Close(tab));
            }
            (None, Item::Page(id)) if self.disarmed.as_ref() != Some(id) => {
                self.events.push_back(Event::Unpin(id.clone()));
            }
            _ => {}
        }
    }

    /// The bead takes the pin's tab back to the pinned page, and once it's there, closes it.
    pub fn press_bead(&mut self, id: &str) {
        let pin = self.pins.iter().find(|pin| pin.id == id);
        self.events.extend(pin.and_then(|pin| match pin.tab {
            Some(tab) if pin.at_pinned_url => Some(Event::Close(tab)),
            Some(_) => Some(Event::ResetPin(pin.id.clone())),
            None => None,
        }));
    }

    /// An open pin the pointer rests on brings out its bead, which goes as the pointer leaves both.
    pub fn rest_on_pin(&mut self, id: &str, resting: bool) {
        if resting {
            let open = self.pins.iter().any(|pin| pin.id == id && pin.tab.is_some());
            self.bead = (open && self.dragged.is_none()).then(|| id.into());
            self.has_bead_for_alt = false;
            self.rests = (true, false);
        } else if self.bead.as_deref() == Some(id) {
            self.rests.0 = false;
            self.leave_bead();
        }
    }

    pub fn rest_on_bead(&mut self, id: &str, resting: bool) {
        if self.bead.as_deref() == Some(id) {
            self.rests.1 = resting;
            self.leave_bead();
        }
    }

    fn leave_bead(&mut self) {
        if self.rests == (false, false) && !self.has_bead_for_alt {
            self.bead = None;
        }
    }

    pub fn hover(&mut self, item: &Item, pointer: (f32, f32)) -> bool {
        let rests = self.rests_at(pointer);
        if rests || self.dragged.is_some() || self.held.is_some() {
            return false;
        }
        let changes = !self.is_selected(item);
        if changes {
            self.selected = Some(item.clone());
        }
        changes
    }

    /// The pointer is near a row's close button, or on it, or for none not near any.
    pub fn near_close(&mut self, near: Option<(Item, bool)>) -> bool {
        let near = near.filter(|_| self.dragged.is_none());
        let changes = self.near_close != near;
        self.near_close = near;
        let on = |id: &String| self.near_close == Some((Item::Page(id.clone()), true));
        self.disarmed = self.disarmed.take().filter(on);
        changes
    }

    /// The pointer moved with nothing of the overlay's under it.
    pub fn pointed(&mut self, pointer: (f32, f32)) -> bool {
        self.rests_at(pointer);
        self.near_close(None)
    }

    /// Whether the pointer, which the browser says is there, hasn't moved.
    fn rests_at(&mut self, pointer: (f32, f32)) -> bool {
        self.pointer = pointer;
        self.resting = match self.resting.take() {
            Some(Resting::Somewhere) => Some(Resting::At(pointer)),
            resting => resting.filter(|resting| *resting == Resting::At(pointer)),
        };
        self.resting.is_some()
    }

    /// Whether the key was the tabs'.
    pub fn key(&mut self, event: &KeyEvent) -> bool {
        self.resting = Some(Resting::At(self.pointer));
        match &event.key {
            Key::Text(text) if event.mods.alt => {
                if let Some(digit) = text.chars().next().and_then(|c| c.to_digit(10)) {
                    self.type_digit(digit as usize);
                }
                return true;
            }
            Key::Up => self.step((0, 1)),
            Key::Down => self.step((0, -1)),
            Key::Left if self.selects_in_list() => self.step_shelf(-1),
            Key::Right if self.selects_in_list() => self.step_shelf(1),
            Key::Left => self.step((-1, 0)),
            Key::Right => self.step((1, 0)),
            Key::Tab => self.step_through(if event.mods.shift { -1 } else { 1 }),
            Key::Enter if event.mods.alt && self.has_bead_for_alt => {
                if let Some(id) = self.bead.clone() {
                    self.press_bead(&id);
                }
            }
            Key::Enter => match self.selected.clone() {
                Some(item) => self.pick(&item),
                None => self.events.push_back(Event::Dismiss),
            },
            Key::Escape if self.cancel_held() => {}
            Key::Escape if self.downloads_open => self.show_downloads(false),
            Key::Escape if self.extensions_open => self.show_extensions(false),
            Key::Escape => self.events.push_back(Event::Dismiss),
            Key::Command('s') => self.finish(),
            Key::Command('l') if self.held.is_none() => self.press_address(),
            Key::Command('w') if !event.mods.shift => self.close_selected(),
            Key::Command('z') if !event.mods.shift => self.undo_deletion(),
            Key::Backspace | Key::Delete => self.remove_selected(),
            _ => return false,
        }
        self.typed = None;
        true
    }

    fn selects_in_list(&self) -> bool {
        !matches!(self.selected, Some(Item::Pin(_)))
    }

    /// Alt shows the rows' numbers. Letting go of it takes the one typed so far.
    pub fn set_alt(&mut self, held: bool) {
        self.numbered = self.open && held;
        self.bring_out_bead();
        if !held {
            self.pick_typed();
        }
    }

    fn type_digit(&mut self, digit: usize) {
        let rows = self.rows();
        let count = rows.len();
        let number = self.typed.map_or(0, |(number, _)| number) * 10 + digit;
        let item = number.checked_sub(1).and_then(|index| rows.get(index));
        let Some(item) = item.map(|row| row.item.clone()) else {
            self.typed = None;
            self.events.push_back(Event::Refuse);
            return;
        };
        self.select(Some(item));
        self.typed = Some((number, self.now + NUMBER_TIMEOUT));
        if number * 10 > count {
            self.pick_typed();
        }
    }

    fn pick_typed(&mut self) {
        let typed = self.typed.take();
        let item =
            typed.and_then(|(number, _)| self.rows().get(number - 1).map(|row| row.item.clone()));
        if let Some(item) = item {
            self.pick(&item);
        }
    }

    pub fn tick(&mut self) {
        if self.typed.is_some_and(|(_, due)| self.now >= due) {
            self.pick_typed();
        }
        if self.deleted.as_ref().is_some_and(|(_, due)| self.now >= *due) {
            self.commit_deletion();
        }
        self.finished_until = self.finished_until.filter(|until| self.now < *until);
    }

    /// When `tick` next has something to do.
    pub fn due(&self) -> Option<f64> {
        let typed = self.typed.map(|(_, due)| due);
        let deleted = self.deleted.as_ref().map(|(_, due)| *due);
        [typed, deleted, self.finished_until].into_iter().flatten().min_by(f64::total_cmp)
    }

    /// Through the pins and the list, and then the split's spot, which is under it.
    fn step(&mut self, by: (isize, isize)) {
        let last_row = || self.rows().last().map(|row| row.item.clone());
        let spot = || self.split.filter(|_| by == (0, -1)).map(|_| Item::Spot);
        let next = match &self.selected {
            Some(Item::Spot) if by == (0, 1) => last_row().or_else(|| self.beside(&Item::Spot, by)),
            Some(Item::Spot) => None,
            Some(item) => self.beside(item, by).or_else(spot),
            None => self.initial_selection(),
        };
        self.select(next);
    }

    /// What's that far across and up from an item, in the pins as a grid whose rows rise from the
    /// list, and the list as a column. One that's in neither is right over the list.
    fn beside(&self, item: &Item, (across, up): (isize, isize)) -> Option<Item> {
        let rows = self.rows();
        let columns = self.layout().columns as isize;
        let row = |index: isize| {
            let index = usize::try_from(index).ok()?;
            rows.get(index).map(|row| row.item.clone())
        };
        let pin = |index: isize| {
            let index = usize::try_from(index).ok()?;
            self.pins.get(index).map(|pin| Item::Pin(pin.id.clone()))
        };
        let last = self.pins.len() as isize - 1;
        if let Some(index) = self.pin_at(item) {
            let index = index as isize;
            return match (across, up) {
                (0, 1) if index / columns == last / columns => None,
                (0, 1) => pin((index + columns).min(last)),
                (0, _) if index < columns => row(0),
                (0, _) => pin(index - columns),
                _ => pin(index + across),
            };
        }
        let index =
            rows.iter().position(|row| row.item == *item).map_or(-1, |index| index as isize);
        match up {
            0 => None,
            1 if index <= 0 => pin(self.pin_over_list()? as isize),
            _ => row(index - up),
        }
    }

    fn step_through(&mut self, by: isize) {
        let pins = self.pins.iter().map(|pin| Item::Pin(pin.id.clone()));
        let spot = self.split.map(|_| Item::Spot);
        let items: Vec<Item> =
            pins.chain(self.rows().into_iter().map(|row| row.item)).chain(spot).collect();
        let next = match items.iter().position(|item| self.is_selected(item)) {
            Some(index) => index.checked_add_signed(by).and_then(|next| items.get(next).cloned()),
            None => self.initial_selection(),
        };
        self.select(next);
    }
}
