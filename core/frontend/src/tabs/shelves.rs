//! The window's shelves: which one is listed, and adding, naming and deleting them.

use rune::{Key, KeyEvent};

use super::{
    Event, Shelf, Tabs,
    layout::CAPSULE,
    shelf_bar::{HOME_WIDTH, MIN_FIELD_WIDTH, SEGMENT_INSET, UNDO_WIDTH, name_width},
};

const NEW_NAME: &str = "Untitled";
/// How long a deleted shelf can be undone.
const UNDO_TIME: f64 = 5.;

impl Tabs {
    /// The shelves, but for one that was just deleted.
    pub fn shelves(&self) -> impl Iterator<Item = &Shelf> {
        let deleted = self.deleted.as_ref().map(|(id, _)| id);
        self.shelves.iter().flatten().filter(move |shelf| Some(&shelf.id) != deleted)
    }

    pub fn has_shelves(&self) -> bool {
        self.shelves.is_some()
    }

    pub fn set_shelves(&mut self, shelves: Vec<Shelf>) {
        let is_new = |shelf: &&Shelf| self.shelves().all(|known| known.id != shelf.id);
        let added = shelves.iter().find(is_new).filter(|_| self.adding).map(|new| new.id.clone());
        self.change(|this| {
            this.shelves = Some(shelves);
            this.forget_gone();
        });
        self.measure();
        if let Some(id) = added {
            self.adding = false;
            self.list(Some(id.clone()));
            self.begin_naming(&id);
        }
    }

    fn forget_gone(&mut self) {
        let is_gone = |id: &String| self.shelves().all(|shelf| shelf.id != *id);
        let (listed, naming) =
            (self.listed.as_ref().is_some_and(is_gone), self.naming.as_ref().is_some_and(is_gone));
        if listed {
            self.listed = None;
        }
        if naming {
            self.end_naming(false);
        }
    }

    pub fn listed_shelf(&self) -> Option<&Shelf> {
        let listed = self.listed.as_ref()?;
        self.shelves().find(|shelf| shelf.id == *listed)
    }

    pub(super) fn listed_shelf_mut(&mut self) -> Option<&mut Shelf> {
        let listed = self.listed.as_ref()?;
        self.shelves.iter_mut().flatten().find(|shelf| shelf.id == *listed)
    }

    pub(super) fn shelf_of_active(&self) -> Option<String> {
        let active = self.active?;
        let has_it = |shelf: &&Shelf| shelf.pages.iter().any(|page| page.tab == Some(active));
        self.shelves().find(has_it).map(|shelf| shelf.id.clone())
    }

    /// The shelf a segment of the shelf bar is, or none for the first, the window's own tabs.
    pub(super) fn shelf_at(&self, segment: usize) -> Option<String> {
        self.shelves().nth(segment.checked_sub(1)?).map(|shelf| shelf.id.clone())
    }

    pub(crate) fn segment_of(&self, shelf: Option<&str>) -> usize {
        let index = |id| self.shelves().position(|shelf| shelf.id == id);
        shelf.and_then(index).map_or(0, |index| index + 1)
    }

    /// Lists the shelf's pages, or for none the window's own tabs.
    pub fn list(&mut self, shelf: Option<String>) {
        if self.listed == shelf {
            return;
        }
        self.hold_bar();
        self.listed = shelf;
        self.disarmed = None;
        self.selected = self.initial_row();
        self.reveal_at_once();
        self.reveal = true;
        self.reveal_segment();
    }

    pub(super) fn step_shelf(&mut self, by: isize) {
        let next = self.segment_of(self.listed.as_deref()).checked_add_signed(by);
        if let Some(next) = next.filter(|next| *next < self.segments.len()) {
            self.list(self.shelf_at(next));
        }
    }

    pub(super) fn reveal_segment(&mut self) {
        let shown = self.naming.as_deref().or(self.listed.as_deref());
        let segment = self.segment_of(shown);
        if let Some(bar) = self.layout().bar {
            self.bar_scroll = bar.scroll_to(segment, self.bar_scroll);
        }
    }

    pub fn scroll_bar(&mut self, by: f32) {
        let end = self.layout().bar.map_or(0., |bar| bar.end);
        self.bar_scroll = (self.bar_scroll + by).clamp(0., end);
    }

    pub fn hover_segment(&mut self, segment: usize, on: bool) {
        if on {
            self.hovered_segment = Some(segment);
        } else if self.hovered_segment == Some(segment) {
            self.hovered_segment = None;
        }
    }

    /// Fits the shelf bar's segments to their names.
    pub fn measure(&mut self) {
        let width = |shelf: &Shelf| {
            let is_named = self.naming.as_ref() == Some(&shelf.id);
            let (name, least) = match is_named {
                true => (self.name.text.as_str(), MIN_FIELD_WIDTH),
                false => (shelf.name.as_str(), 0.),
            };
            (name_width(name) + 2. * SEGMENT_INSET).max(least)
        };
        let widths = [HOME_WIDTH].into_iter().chain(self.shelves().map(width)).collect();
        if self.shelves.is_some() && widths != self.segments {
            self.segments = widths;
            self.scroll_bar(0.);
        }
    }

    /// The button after the bar adds a shelf, or for a while undoes deleting one.
    pub fn press_bar_button(&mut self) {
        if self.can_undo() {
            self.undo_deletion();
        } else {
            self.adding = true;
            self.events.push_back(Event::AddShelf(NEW_NAME.into()));
        }
    }

    pub(super) fn bar_button_width(&self) -> f32 {
        if self.can_undo() { UNDO_WIDTH } else { CAPSULE }
    }

    pub fn can_undo(&self) -> bool {
        self.deleted.is_some()
    }

    pub fn begin_naming(&mut self, id: &str) {
        self.end_naming(true);
        let Some(name) = self.shelves().find(|shelf| shelf.id == id).map(|it| it.name.clone())
        else {
            return;
        };
        self.name.replace_text(&name);
        self.name.set_selection(0, name.len());
        self.name.focused = true;
        self.naming = Some(id.into());
        self.measure();
        self.reveal_segment();
    }

    pub fn end_naming(&mut self, keep: bool) {
        let Some(id) = self.naming.take() else {
            return;
        };
        self.name.focused = false;
        let name = self.name.text.trim().to_owned();
        let shelf = self.shelves.iter_mut().flatten().find(|shelf| shelf.id == id);
        if let Some(shelf) = shelf.filter(|it| keep && !name.is_empty() && it.name != name) {
            shelf.name.clone_from(&name);
            self.events.push_back(Event::RenameShelf(id, name));
        }
        self.measure();
    }

    pub fn name_key(&mut self, event: &KeyEvent) -> bool {
        match event.key {
            Key::Enter => self.end_naming(true),
            Key::Escape => self.end_naming(false),
            Key::Tab | Key::Up | Key::Down => {}
            _ => return false,
        }
        true
    }

    /// Hides the shelf. The browser hears of it once it can no longer be undone.
    pub fn delete_shelf(&mut self, id: &str) {
        self.commit_deletion();
        self.hold_bar();
        let due = self.now + UNDO_TIME;
        self.change(|this| {
            this.deleted = Some((id.into(), due));
            this.forget_gone();
        });
        self.measure();
    }

    pub(super) fn commit_deletion(&mut self) {
        if let Some((id, _)) = self.deleted.take() {
            self.shelves.iter_mut().for_each(|shelves| shelves.retain(|shelf| shelf.id != id));
            self.events.push_back(Event::RemoveShelf(id));
            self.scroll_bar(0.);
        }
    }

    pub(super) fn undo_deletion(&mut self) {
        if self.deleted.is_some() {
            self.hold_bar();
            self.change(|this| this.deleted = None);
            self.measure();
        }
    }
}
