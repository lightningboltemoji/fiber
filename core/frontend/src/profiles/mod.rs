//! The profile switcher: the profiles, and a way to make another, on a ring turning slowly around a
//! hub, over the veiled page. This keeps what's on the ring and how it moves; `view` draws it.

mod view;

use std::{collections::VecDeque, f64::consts::TAU};

use rune::{Key, KeyEvent, Pixels, TextEdit};

pub use view::{DIMMING, NAME_KEY, PANEL_KEY, VEIL_KEY, avatar_key, item_key, source_key, view};

/// Seconds for the ring to go around once, and the time constant of its stopping under the pointer
/// and starting again.
const PERIOD: f64 = 160.;
const HOLD: f64 = 0.25;
/// Items come out of the hub one after the other, and go back in together.
const EMERGE: f64 = 0.7;
const STAGGER: f64 = 0.045;
const RETRACT: f64 = 0.2;
const FADE: f64 = 0.25;
/// The time constant of an item growing under the pointer.
const LIFT: f64 = 0.06;
/// The longest step of the ring, when it wasn't drawn for a while.
const MAX_STEP: f64 = 0.05;

pub struct Avatar {
    /// As the browser numbers them.
    pub index: i32,
    pub label: String,
    pub pixels: Option<Pixels>,
}

#[derive(Clone)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub avatar: i32,
    /// The window's.
    pub is_current: bool,
}

/// A profile of another browser's.
pub struct Source {
    pub name: String,
    /// Under it, like its account.
    pub detail: String,
    pub avatar: i32,
    /// Its account's, in place of the avatar.
    pub picture: Option<Pixels>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Import {
    #[default]
    Choosing,
    /// What it's doing.
    Running(String),
    /// Why.
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Switch(String),
    /// By its name and avatar.
    Create(String, i32),
    /// By its index.
    Import(usize),
    Close,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Page {
    #[default]
    Ring,
    New,
    Import,
}

/// On the ring are the profiles, then what makes another, and what imports one if there's any to.
#[derive(Default)]
pub struct Profiles {
    pub now: f64,
    /// Whether the ring is to stay as it is, as the user would rather that things did.
    pub still: bool,
    pub events: VecDeque<Event>,
    pub open: bool,
    page: Page,
    first_page: Page,
    profiles: Vec<Profile>,
    avatars: Vec<Avatar>,
    /// The new one's.
    pub name: TextEdit,
    avatar: i32,
    /// The browsers they're from, and those profiles.
    import_from: String,
    sources: Vec<Source>,
    source: usize,
    import: Import,
    opened_at: f64,
    /// Until it's gone.
    closed_at: Option<f64>,
    /// In radians, clockwise.
    turn: f64,
    speed: f64,
    stepped_at: f64,
    hovered: Option<usize>,
    /// With the keyboard.
    selected: Option<usize>,
    /// How far each item has grown under the pointer, up to 1.
    lifts: Vec<f64>,
}

impl Profiles {
    /// What a new one can have, and starts with. `starts_there` has it open where one is made.
    pub fn set_avatars(&mut self, avatars: Vec<Avatar>, chosen: i32, starts_there: bool) {
        (self.avatars, self.avatar) = (avatars, chosen);
        self.first_page = if starts_there { Page::New } else { Page::Ring };
    }

    pub fn set_profiles(&mut self, profiles: Vec<Profile>) {
        self.profiles = profiles;
        self.lifts.resize(self.count(), 0.);
        self.selected = self.selected.filter(|index| *index < self.count());
        self.hovered = None;
    }

    pub fn set_sources(&mut self, from: String, sources: Vec<Source>) {
        (self.import_from, self.sources) = (from, sources);
        (self.source, self.import) = (0, Import::Choosing);
        self.lifts.resize(self.count(), 0.);
    }

    pub fn set_import(&mut self, import: Import) {
        self.import = import;
    }

    pub fn set_open(&mut self, open: bool) {
        if open == self.open {
            return;
        }
        self.open = open;
        if !open {
            self.closed_at = Some(self.now);
            return;
        }
        (self.opened_at, self.stepped_at, self.closed_at) = (self.now, self.now, None);
        (self.hovered, self.selected) = (None, None);
        self.turn = 0.;
        self.speed = if self.still { 0. } else { TAU / PERIOD };
        self.lifts.fill(0.);
        self.name = TextEdit::default();
        self.show_page(self.first_page);
    }

    /// Whether it's drawn, open or on its way out.
    pub fn is_shown(&self) -> bool {
        self.open || self.closed_at.is_some()
    }

    pub fn is_naming(&self) -> bool {
        self.open && self.page == Page::New
    }

    fn show_page(&mut self, page: Page) {
        (self.page, self.hovered) = (page, None);
    }

    fn count(&self) -> usize {
        self.profiles.len() + 1 + usize::from(!self.sources.is_empty())
    }

    fn is_held(&self) -> bool {
        self.still || self.hovered.is_some() || self.selected.is_some()
    }

    /// Whether the next frame differs from the last one with nothing happening in between.
    pub fn is_moving(&self) -> bool {
        let comes = self.now < self.opened_at + EMERGE + STAGGER * self.count() as f64;
        let lifts = (0..self.count()).any(|index| {
            let wanted = f64::from(self.hovered == Some(index));
            self.lifts.get(index).is_some_and(|lift| (lift - wanted).abs() > 0.001)
        });
        let turns = self.page == Page::Ring && (!self.is_held() || self.speed > 0.0001);
        self.is_shown() && (!self.open || comes || turns || lifts)
    }

    /// Moves everything up to now.
    pub fn step(&mut self) {
        if self.closed_at.is_some_and(|at| self.now >= at + FADE) {
            self.closed_at = None;
        }
        let passed = (self.now - self.stepped_at).clamp(0., MAX_STEP);
        self.stepped_at = self.now;
        let wanted = if self.is_held() { 0. } else { TAU / PERIOD };
        self.speed += (wanted - self.speed) * (1. - (-passed / HOLD).exp());
        self.turn = (self.turn + self.speed * passed) % TAU;
        for (index, lift) in self.lifts.iter_mut().enumerate() {
            let wanted = f64::from(self.hovered == Some(index));
            *lift += (wanted - *lift) * (1. - (-passed / LIFT).exp());
        }
    }

    /// How much of it there is as it comes and goes.
    fn fade(&self) -> f64 {
        let out = |t: f64| 1. - (1. - t.clamp(0., 1.)).powi(3);
        let left = self.closed_at.map_or(1., |at| 1. - out((self.now - at) / FADE));
        out((self.now - self.opened_at) / FADE) * left
    }

    /// How far an item has come out of the hub, from 0 to a little past 1 before it settles.
    fn emergence(&self, index: usize) -> f64 {
        const OVERSHOOT: f64 = 1.4;
        let start = self.opened_at + index as f64 * STAGGER;
        let t = ((self.now - start) / EMERGE).clamp(0., 1.) - 1.;
        let out = 1. + (OVERSHOOT + 1.) * t.powi(3) + OVERSHOOT * t.powi(2);
        let back = self.closed_at.map_or(0., |at| ((self.now - at) / RETRACT).clamp(0., 1.));
        out * (1. - back * back)
    }

    /// Where on the ring an item is.
    fn angle(&self, index: usize) -> f64 {
        self.turn + TAU * index as f64 / self.count() as f64 - TAU / 4.
    }

    fn pick(&mut self, index: usize) {
        match self.profiles.get(index) {
            Some(profile) if profile.is_current => self.events.push_back(Event::Close),
            Some(profile) => self.events.push_back(Event::Switch(profile.id.clone())),
            None if index == self.profiles.len() => self.show_page(Page::New),
            None => self.show_page(Page::Import),
        }
    }

    fn create(&mut self) {
        let name = self.name.text.trim();
        if !name.is_empty() {
            self.events.push_back(Event::Create(name.to_owned(), self.avatar));
        }
    }

    fn start_import(&mut self) {
        if !matches!(self.import, Import::Running(_)) && self.source < self.sources.len() {
            self.import = Import::Running("Importing\u{2026}".into());
            self.events.push_back(Event::Import(self.source));
        }
    }

    fn choose_source(&mut self, by: isize) {
        let count = self.sources.len() as isize;
        self.source = (self.source as isize + by).rem_euclid(count) as usize;
    }

    fn leave(&mut self) {
        match self.page {
            Page::Ring => self.events.push_back(Event::Close),
            Page::New | Page::Import => self.show_page(Page::Ring),
        }
    }

    /// Clockwise, from the item nearest the top.
    fn select(&mut self, by: isize) {
        let count = self.count() as isize;
        let next = match self.selected {
            Some(selected) => selected as isize + by,
            None => (-self.turn / TAU * count as f64).round() as isize,
        };
        self.selected = Some(next.rem_euclid(count) as usize);
    }

    fn select_named(&mut self, start: &str) {
        let start = start.to_lowercase();
        let named = |profile: &Profile| profile.name.to_lowercase().starts_with(&start);
        self.selected = self.profiles.iter().position(named).or(self.selected);
    }

    /// It has every key while it's up, but for those that edit the name.
    pub fn key(&mut self, event: &KeyEvent) {
        match (self.page, &event.key) {
            (_, Key::Escape) => self.leave(),
            (Page::New, Key::Enter) => self.create(),
            (Page::Import, Key::Enter) => self.start_import(),
            (Page::Import, Key::Down) => self.choose_source(1),
            (Page::Import, Key::Up) => self.choose_source(-1),
            (Page::Ring, Key::Enter) => self.pick_selected(),
            (Page::Ring, Key::Text(text)) if text.as_ref() as &str == " " => self.pick_selected(),
            (Page::Ring, Key::Right | Key::Down) => self.select(1),
            (Page::Ring, Key::Left | Key::Up) => self.select(-1),
            (Page::Ring, Key::Tab) => self.select(if event.mods.shift { -1 } else { 1 }),
            (Page::Ring, Key::Text(text)) => self.select_named(&text.clone()),
            _ => {}
        }
    }

    fn pick_selected(&mut self) {
        if let Some(selected) = self.selected {
            self.pick(selected);
        }
    }
}
