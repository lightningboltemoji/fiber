//! The command palette: the profile's tabs, in all its windows, browser commands, and the windows it
//! can bring back, found by name or by what's in the tabs' pages. See .agents/PALETTE.md.

pub mod index;
mod matching;
mod pages;
mod search;
mod view;

use std::{
    collections::{HashSet, VecDeque},
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    time::SystemTime,
};

use rune::{Key, KeyEvent, Pixels, TextEdit};

use index::{Kind, Listed, PagesFound, Restorable, SharedIndex, Wake};
use pages::PageMatch;
use search::{Entry, Found, Id, PageCandidate, Query, Ranges};
pub use view::{FIELD_KEY, KEY, row_key, view};

const PAGE_STEP: isize = 5;

/// In fiber_ui.h's order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    NewTab,
    Print,
    KeyPassthrough,
    // What the Mac has in its menu bar.
    NewWindow,
    NewIncognitoWindow,
    SavePage,
    History,
    Downloads,
    Bookmarks,
    Extensions,
    DeleteData,
    SwitchProfile,
    Settings,
}

impl Command {
    pub const ALL: [Self; 13] = [
        Self::NewTab,
        Self::Print,
        Self::KeyPassthrough,
        Self::NewWindow,
        Self::NewIncognitoWindow,
        Self::SavePage,
        Self::History,
        Self::Downloads,
        Self::Bookmarks,
        Self::Extensions,
        Self::DeleteData,
        Self::SwitchProfile,
        Self::Settings,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::NewTab => "New Tab",
            Self::Print => "Print\u{2026}",
            Self::KeyPassthrough => "Key Passthrough",
            Self::NewWindow => "New Window",
            Self::NewIncognitoWindow => "New Incognito Window",
            Self::SavePage => "Save Page As\u{2026}",
            Self::History => "History",
            Self::Downloads => "Downloads",
            Self::Bookmarks => "Bookmarks",
            Self::Extensions => "Extensions",
            Self::DeleteData => "Delete Browsing Data\u{2026}",
            Self::SwitchProfile => "Switch Profile\u{2026}",
            Self::Settings => "Settings",
        }
    }

    /// Other words for it, which find it too.
    fn aliases(self) -> &'static [&'static str] {
        match self {
            Self::NewTab => &["Open Tab"],
            Self::Print => &["PDF", "Save as PDF"],
            Self::KeyPassthrough => &["Pass Keys to Page", "Keyboard Shortcuts"],
            Self::NewWindow => &["Open Window"],
            Self::NewIncognitoWindow => &["Private Window"],
            Self::SavePage => &["Download Page"],
            Self::Bookmarks => &["Bookmark Manager"],
            Self::Extensions => &["Add-ons", "Manage Extensions"],
            Self::DeleteData => &["Clear History", "Clear Cookies", "Clear Cache"],
            Self::SwitchProfile => &["Profiles", "New Profile"],
            Self::Settings => &["Preferences", "Options"],
            Self::History | Self::Downloads => &[],
        }
    }

    fn shortcut(self) -> &'static str {
        let (mac, other) = match self {
            Self::NewTab => ("\u{2318}T", "Ctrl T"),
            Self::Print => ("\u{2325}\u{2318}P", "Ctrl Alt P"),
            Self::NewWindow => ("\u{2318}N", "Ctrl N"),
            Self::NewIncognitoWindow => ("\u{21e7}\u{2318}N", "Ctrl Shift N"),
            Self::SavePage => ("\u{21e7}\u{2318}S", "Ctrl Shift S"),
            Self::History => ("\u{2318}Y", "Ctrl H"),
            Self::Downloads => ("\u{2325}\u{2318}L", "Ctrl J"),
            Self::Bookmarks => ("\u{2325}\u{2318}B", "Ctrl Shift O"),
            Self::DeleteData => ("\u{21e7}\u{2318}\u{232b}", "Ctrl Shift Del"),
            Self::SwitchProfile => ("\u{21e7}\u{2318}M", "Ctrl Shift M"),
            Self::Settings => ("\u{2318},", "Ctrl ,"),
            Self::KeyPassthrough | Self::Extensions => ("", ""),
        };
        if cfg!(target_os = "macos") { mac } else { other }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    SelectTab(i32),
    /// Goes to the tab and finds the text in its page.
    Reveal(i32, String),
    Run(Command),
    /// By its ID, showing one of a closed window's pages.
    Restore(String, Option<usize>),
    Close,
}

#[derive(Clone, Debug, PartialEq)]
enum ItemKind {
    Tab(i32),
    /// A tab listed for what's in its page.
    PageText(i32),
    Command(Command),
    Restorable(String, Option<usize>),
}

#[derive(Clone)]
struct Item {
    kind: ItemKind,
    title: (String, Ranges),
    subtitle: (String, Ranges),
    /// For page text: the words around the match, and what finds it in the page.
    snippet: (String, Ranges),
    find: String,
    favicon: Option<Pixels>,
    /// A tab's URL's start, for what it shows without a favicon.
    origin: String,
    /// On its right, like "Current tab", or a command's shortcut.
    accessory: String,
}

impl Item {
    fn new(kind: ItemKind, title: (String, Ranges)) -> Self {
        let none = || (String::new(), vec![]);
        Self {
            kind,
            title,
            subtitle: none(),
            snippet: none(),
            find: String::new(),
            favicon: None,
            origin: String::new(),
            accessory: String::new(),
        }
    }
}

pub struct Palette {
    pub open: bool,
    pub field: TextEdit,
    pub events: VecDeque<Event>,
    pub index: Option<SharedIndex>,
    /// Those that can run.
    pub commands: Vec<Command>,
    pub wake: Wake,
    /// The window's tabs, and the one it shows.
    window_tabs: HashSet<i32>,
    active_tab: Option<i32>,
    /// What's typed, as it was last searched for.
    text: String,
    query: Query,
    names: Vec<Item>,
    candidates: Vec<PageCandidate>,
    matches: Vec<PageMatch>,
    /// Pages are searched for one text at a time; a newer one waits.
    is_searching: bool,
    searches_again: bool,
    found: (Sender<PagesFound>, Receiver<PagesFound>),
    /// The names, and then what's in pages.
    items: Vec<Item>,
    selected: usize,
    /// Until the user moves it, the selection follows the top result as those in pages come in.
    has_moved: bool,
    scroll: f32,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            open: false,
            field: TextEdit::new(""),
            events: VecDeque::new(),
            index: None,
            commands: vec![],
            wake: Arc::new(|| ()),
            window_tabs: HashSet::new(),
            active_tab: None,
            text: String::new(),
            query: Query::default(),
            names: vec![],
            candidates: vec![],
            matches: vec![],
            is_searching: false,
            searches_again: false,
            found: channel(),
            items: vec![],
            selected: 0,
            has_moved: false,
            scroll: 0.,
        }
    }
}

impl Palette {
    pub fn set_open(&mut self, open: bool) {
        if open == self.open {
            return;
        }
        self.open = open;
        if open {
            self.field = TextEdit::new("");
            self.text.clear();
            self.query = Query::default();
            self.matches.clear();
            self.has_moved = false;
            self.refresh(false, false);
        }
    }

    pub fn set_window_tabs(&mut self, tabs: impl Iterator<Item = i32>, active: Option<i32>) {
        (self.window_tabs, self.active_tab) = (tabs.collect(), active);
        self.index_changed(false);
    }

    /// What's in the index changed, or only a page's text did.
    pub fn index_changed(&mut self, is_text: bool) {
        if self.open {
            self.refresh(true, is_text);
        }
    }

    /// Searches for what's typed, if that has changed. Returns whether it had.
    pub fn search(&mut self) -> bool {
        if !self.open || self.field.text.as_ref() as &str == self.text {
            return false;
        }
        self.text = self.field.text.to_string();
        self.query = Query::new(&self.text);
        // The last text's results stay until this one's come in, so the list doesn't empty for a
        // moment at each key.
        if !self.query.searches_pages() {
            self.matches.clear();
        }
        self.has_moved = false;
        self.refresh(false, true);
        true
    }

    /// What was found in pages since. Returns whether anything was.
    pub fn receive(&mut self) -> bool {
        let Ok((text, mut matches)) = self.found.1.try_recv() else {
            return false;
        };
        self.is_searching = false;
        if std::mem::take(&mut self.searches_again) {
            self.search_pages();
        }
        // Unless a newer search is on its way.
        if !self.is_searching && text == self.text {
            matches.retain(|found| self.candidate(found.tab).is_some());
            self.matches = matches;
        }
        if self.open {
            self.list(self.has_moved);
        }
        true
    }

    fn candidate(&self, tab: i32) -> Option<&PageCandidate> {
        self.candidates.iter().find(|candidate| candidate.tab == tab)
    }

    /// Ranks the tabs and commands by name, and looks in the pages of the tabs whose names don't
    /// match all of it.
    fn refresh(&mut self, keeps_selection: bool, searches_pages: bool) {
        let Some(shared) = self.index.clone() else {
            return;
        };
        let index = shared.borrow();
        let commands: Vec<_> = self
            .commands
            .iter()
            .map(|command| {
                (*command, search::Candidate::command(command.title(), command.aliases()))
            })
            .collect();
        let mut entries: Vec<Entry> = index
            .tabs
            .iter()
            .map(|tab| Entry {
                id: Id::Tab(tab.it.id),
                candidate: tab.name(),
                last_active: Some(tab.it.last_used),
                is_current: self.active_tab == Some(tab.it.id),
            })
            .collect();
        if !self.query.is_empty() {
            entries.extend(commands.iter().map(|(command, candidate)| Entry {
                id: Id::Command(*command),
                candidate,
                last_active: None,
                is_current: false,
            }));
            // By each of their pages but those open now, since the open tab is the one wanted, and
            // by what they are.
            let is_open: HashSet<String> = index.tabs.iter().map(|tab| tab.it.full_url()).collect();
            for listed in &index.restorables {
                let pages = 0..listed.it.pages.len();
                let closed = pages.filter(|page| !is_open.contains(&listed.it.pages[*page].1));
                entries.extend(closed.map(Some).chain([None]).map(|page| Entry {
                    id: Id::Restorable(listed.it.id.clone(), page),
                    candidate: listed.name(page),
                    last_active: Some(listed.it.date),
                    is_current: false,
                }));
            }
        }
        let now = now();
        let (found, candidates) = search::rank(&self.query, &entries, now);
        // Each restorable once, by its best match, and each page once, in the most recent that has
        // it, which ranks first.
        let mut listed = (HashSet::new(), HashSet::new());
        self.names = found
            .into_iter()
            .filter_map(|found| match &found.id {
                Id::Tab(id) => {
                    let tab = index.tabs.iter().find(|tab| tab.it.id == *id)?;
                    let ranges = (found.title, found.subtitle);
                    Some(self.tab_item(ItemKind::Tab(*id), tab, ranges))
                }
                Id::Command(command) => Some(Item {
                    accessory: command.shortcut().into(),
                    ..Item::new(ItemKind::Command(*command), (command.title().into(), found.title))
                }),
                Id::Restorable(id, page) => {
                    let it = &index.restorables.iter().find(|listed| listed.it.id == *id)?.it;
                    restorable_item(it, *page, &found, &mut listed, now)
                }
            })
            .collect();
        drop(index);
        self.candidates = candidates;
        // Tabs that match by name now, or are gone, aren't listed for their text.
        let mut matches = std::mem::take(&mut self.matches);
        matches.retain(|found| self.candidate(found.tab).is_some());
        self.matches = matches;
        if searches_pages {
            self.search_pages();
        }
        self.list(keeps_selection);
    }

    fn search_pages(&mut self) {
        let Some(index) = &self.index else {
            return;
        };
        if !self.query.searches_pages() || self.candidates.is_empty() {
            return;
        }
        if self.is_searching {
            self.searches_again = true;
            return;
        }
        self.is_searching = true;
        let (text, candidates) = (self.text.clone(), self.candidates.clone());
        index.borrow().search_pages(text, candidates, self.found.0.clone(), self.wake.clone());
    }

    fn tab_item(
        &self,
        kind: ItemKind,
        tab: &Listed<crate::tabs::Tab>,
        (title, subtitle): (Ranges, Ranges),
    ) -> Item {
        let is_untitled = tab.it.title.is_empty();
        let title =
            if is_untitled { ("Untitled".into(), vec![]) } else { (tab.it.title.clone(), title) };
        let accessory = match tab.it.id {
            id if self.active_tab == Some(id) => "Current tab",
            id if self.window_tabs.contains(&id) => "",
            _ => "Other window",
        };
        Item {
            subtitle: (tab.it.full_url(), subtitle),
            favicon: tab.it.favicon.clone(),
            origin: tab.it.url.0.clone(),
            accessory: accessory.into(),
            ..Item::new(kind, title)
        }
    }

    fn list(&mut self, keeps_selection: bool) {
        let before = self.items.get(self.selected).map(|item| item.kind.clone());
        let in_pages = self.index.iter().flat_map(|index| {
            let index = index.borrow();
            let item = |found: &PageMatch| {
                let tab = index.tabs.iter().find(|tab| tab.it.id == found.tab)?;
                let names = self.candidate(found.tab)?;
                let ranges = (names.title.clone(), names.subtitle.clone());
                Some(Item {
                    snippet: (found.snippet.clone(), found.ranges.clone()),
                    find: found.find.clone(),
                    ..self.tab_item(ItemKind::PageText(found.tab), tab, ranges)
                })
            };
            self.matches.iter().filter_map(item).collect::<Vec<_>>()
        });
        self.items = self.names.iter().cloned().chain(in_pages).collect();
        let kept = before
            .filter(|_| keeps_selection)
            .and_then(|kind| self.items.iter().position(|item| item.kind == kind));
        // With nothing typed, Enter goes back to the tab used before this one.
        let is_on_first = self.active_tab.is_some_and(|tab| {
            self.items.first().is_some_and(|item| item.kind == ItemKind::Tab(tab))
        });
        let goes_back = self.query.is_empty() && self.items.len() > 1 && is_on_first;
        self.selected = kept.unwrap_or(usize::from(goes_back));
    }

    /// Whether what's typed was looked for everywhere, and is nowhere.
    fn finds_nothing(&self) -> bool {
        self.items.is_empty() && !self.query.is_empty() && !self.is_searching
    }

    fn select(&mut self, by: isize) {
        self.has_moved = true;
        let last = self.items.len().saturating_sub(1);
        self.selected = self.selected.saturating_add_signed(by).min(last);
    }

    fn open_item(&mut self, index: usize) {
        let Some(item) = self.items.get(index) else {
            return;
        };
        self.events.push_back(match &item.kind {
            ItemKind::Tab(tab) => Event::SelectTab(*tab),
            ItemKind::PageText(tab) => Event::Reveal(*tab, item.find.clone()),
            ItemKind::Command(command) => Event::Run(*command),
            ItemKind::Restorable(id, page) => Event::Restore(id.clone(), *page),
        });
    }

    /// Whether the field leaves the key to it.
    fn key(&mut self, event: &KeyEvent) -> bool {
        match event.key {
            Key::Up => self.select(-1),
            Key::Down => self.select(1),
            Key::Tab => self.select(if event.mods.shift { -1 } else { 1 }),
            Key::PageUp => self.select(-PAGE_STEP),
            Key::PageDown => self.select(PAGE_STEP),
            Key::Enter => self.open_item(self.selected),
            Key::Escape => self.events.push_back(Event::Close),
            _ => return false,
        }
        true
    }

    /// What Enter does.
    fn action(&self) -> Option<String> {
        Some(match &self.items.get(self.selected)?.kind {
            ItemKind::Tab(_) => "Switch to Tab".into(),
            ItemKind::PageText(_) => "Show in Page".into(),
            ItemKind::Command(_) => "Run".into(),
            ItemKind::Restorable(id, _) => {
                let index = self.index.as_ref()?.borrow();
                let listed = index.restorables.iter().find(|listed| listed.it.id == *id)?;
                match listed.it.window_count {
                    1 => "Reopen Window".into(),
                    count => format!("Reopen {count} Windows"),
                }
            }
        })
    }
}

fn now() -> f64 {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    since.map_or(0., |since| since.as_secs_f64())
}

/// One of its pages, if that's what matched; otherwise all of it, named by its pages. None if
/// either is listed already.
fn restorable_item(
    it: &Restorable,
    page: Option<usize>,
    found: &Found,
    (listed, listed_pages): &mut (HashSet<String>, HashSet<String>),
    now: f64,
) -> Option<Item> {
    if listed.contains(&it.id) {
        return None;
    }
    let what = match it.kind {
        Kind::ClosedWindow => "Closed window",
        Kind::EarlierSession => "Earlier session",
    };
    let kind = |page| ItemKind::Restorable(it.id.clone(), page);
    if let Some(index) = page
        && !(found.title.is_empty() && found.subtitle.is_empty())
    {
        let (title, url) = &it.pages[index];
        if !listed_pages.insert(url.clone()) {
            return None;
        }
        listed.insert(it.id.clone());
        return Some(Item {
            subtitle: (url.clone(), found.subtitle.clone()),
            accessory: what.into(),
            ..Item::new(kind(page), (title.clone(), found.title.clone()))
        });
    }
    listed.insert(it.id.clone());
    let titles: Vec<&str> = it.pages.iter().map(|(title, _)| title.as_str()).collect();
    let mut named = titles[..titles.len().min(3)].join(", ");
    if titles.len() > 3 {
        named += &format!(" and {} more", titles.len() - 3);
    }
    let tabs = count(titles.len(), "tab");
    let subtitle = match it.kind {
        Kind::ClosedWindow => format!("{what} \u{b7} {tabs}"),
        Kind::EarlierSession => {
            format!("{what} \u{b7} {} \u{b7} {tabs}", count(it.window_count, "window"))
        }
    };
    Some(Item {
        subtitle: (subtitle, vec![]),
        accessory: match it.kind {
            Kind::ClosedWindow => ago(now - it.date),
            Kind::EarlierSession => it.when.clone(),
        },
        ..Item::new(kind(None), (named, vec![]))
    })
}

fn count(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}

fn ago(seconds: f64) -> String {
    let minutes = (seconds / 60.) as usize;
    match minutes {
        0 => "Just now".into(),
        1..60 => count(minutes, "minute") + " ago",
        60..1440 => count(minutes / 60, "hour") + " ago",
        1440..2880 => "Yesterday".into(),
        _ => count(minutes / 1440, "day") + " ago",
    }
}
