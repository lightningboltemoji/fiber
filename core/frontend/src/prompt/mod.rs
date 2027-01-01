//! What the browser asks: a bubble of glass over the page, which stays usable around it. This keeps
//! what each one says and when it shows; `view` draws them.

mod layout;
mod view;

use std::collections::VecDeque;

use rune::{Key, KeyEvent, Pixels, TextEdit};

use crate::tabs::downloads::Download;

pub use view::{BUTTON_HEIGHT, RADIUS, button_key, checkbox_key, choice_key, field_key, key, view};

/// How long one is a circle round its icon before it opens, how long after that its confirm
/// buttons can be pressed, and how soon it fades once it folds back into the circle.
const OPEN_DELAY: f64 = 0.6;
const ARM_DELAY: f64 = 0.4;
const FOLD: f64 = 0.18;

/// In fiber_ui.h's order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Topic {
    #[default]
    General,
    Location,
    Camera,
    Microphone,
    Notifications,
    Clipboard,
    Files,
    Downloads,
    OpenApp,
    SignIn,
    Leave,
    Extension,
    LocalNetwork,
    Midi,
    Windows,
    StorageAccess,
    KeyboardLock,
    PointerLock,
    Spatial,
    Restore,
}

impl Topic {
    pub fn from_index(index: i32) -> Self {
        use Topic::*;
        let all = [
            General,
            Location,
            Camera,
            Microphone,
            Notifications,
            Clipboard,
            Files,
            Downloads,
            OpenApp,
            SignIn,
            Leave,
            Extension,
            LocalNetwork,
            Midi,
            Windows,
            StorageAccess,
            KeyboardLock,
            PointerLock,
            Spatial,
            Restore,
        ];
        usize::try_from(index).ok().and_then(|index| all.get(index).copied()).unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    /// Enter presses it.
    Default,
    /// Only a click presses it, once the prompt has been up a moment, so that a page can't have the
    /// user accept by surprise.
    Confirm,
    /// Escape presses it.
    Cancel,
    Other,
}

#[derive(Clone, Debug)]
pub struct Button {
    pub id: i32,
    pub title: String,
    pub role: Role,
}

#[derive(Clone, Debug, Default)]
pub struct Field {
    pub placeholder: String,
    pub text: String,
    pub is_password: bool,
}

/// What it says, from the top. What's empty isn't there.
#[derive(Clone, Default)]
pub struct Content {
    /// In place of its topic's icon.
    pub icon: Option<Pixels>,
    pub topic: Topic,
    pub eyebrow: String,
    pub title: String,
    pub message: String,
    pub list_heading: String,
    /// Each one's text, and any detail under it.
    pub list: Vec<(String, String)>,
    /// Each one's text, and any detail under it. One is always chosen, the first to begin with.
    pub choices: Vec<(String, String)>,
    pub fields: Vec<Field>,
    pub checkbox: String,
    /// Lists downloads (`Prompts::set_downloads`).
    pub lists_downloads: bool,
    pub buttons: Vec<Button>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Hidden,
    /// Round its icon.
    Circle,
    Open,
}

pub struct Prompt {
    id: i32,
    /// The tab whose page it's over, or none for the window's own.
    tab: Option<i32>,
    content: Content,
    fields: Vec<TextEdit>,
    choice: usize,
    /// Whether the keys moved it, for the list to scroll to it.
    reveals_choice: bool,
    is_checked: bool,
    /// The field that has the keyboard while the prompt does.
    field: usize,
    stage: Stage,
    /// When it goes on from being a circle.
    next: f64,
    armed_at: f64,
    /// Whether its confirm buttons can be pressed.
    is_armed: bool,
    ended: bool,
    /// Whether the browser is done with it.
    closed: bool,
}

/// The button pressed on the prompt, or none if it went without an answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ended(pub i32, pub Option<i32>);

#[derive(Default)]
pub struct Prompts {
    pub now: f64,
    pub events: VecDeque<Ended>,
    prompts: Vec<Prompt>,
    /// Those one waits for.
    downloads: Vec<Download>,
    active_tab: Option<i32>,
    /// Whether something else is over the page.
    covered: bool,
    /// Whether the UI has the keyboard.
    focused: bool,
    /// Whether nothing in the window has.
    is_inactive: bool,
    /// For a field's prompt that has gone.
    nowhere: TextEdit,
}

impl Prompts {
    /// Takes the place of any other of the tab's, or the window's.
    pub fn show(&mut self, id: i32, tab: Option<i32>, content: Content) {
        for other in &mut self.prompts {
            if other.tab == tab && !other.ended {
                other.ended = true;
                self.events.push_back(Ended(other.id, None));
            }
        }
        let fields = content.fields.iter().map(|field| {
            let mut edit = TextEdit::new(field.text.as_str());
            edit.set_secure(field.is_password);
            edit.set_selection(0, field.text.len());
            edit
        });
        self.prompts.push(Prompt {
            id,
            tab,
            fields: fields.collect(),
            content,
            choice: 0,
            reveals_choice: false,
            is_checked: false,
            field: 0,
            stage: Stage::Hidden,
            next: 0.,
            armed_at: 0.,
            is_armed: false,
            ended: false,
            closed: false,
        });
        self.count_downloads();
        self.update();
    }

    /// For the one that lists them.
    pub fn set_downloads(&mut self, downloads: Vec<Download>) {
        self.downloads = downloads;
        self.count_downloads();
    }

    fn count_downloads(&mut self) {
        let left = match self.downloads.len() {
            0 => return,
            1 => "1 download left".into(),
            count => format!("{count} downloads left"),
        };
        for prompt in self.prompts.iter_mut().filter(|prompt| prompt.content.lists_downloads) {
            prompt.content.message.clone_from(&left);
        }
    }

    /// The browser is done with it, answered or not.
    pub fn close(&mut self, id: i32) {
        if let Some(prompt) = self.get_mut(id) {
            (prompt.ended, prompt.closed) = (true, true);
            self.update();
        }
    }

    pub fn set_active_tab(&mut self, tab: Option<i32>) {
        self.active_tab = tab;
        self.update();
    }

    pub fn set_covered(&mut self, covered: bool) {
        self.covered = covered;
        self.update();
    }

    /// Returns whether that's a change.
    pub fn set_focused(&mut self, focused: bool) -> bool {
        let changed = std::mem::replace(&mut self.focused, focused) != focused;
        self.update();
        changed
    }

    fn get_mut(&mut self, id: i32) -> Option<&mut Prompt> {
        self.prompts.iter_mut().find(|prompt| prompt.id == id)
    }

    /// The one over the page: the window's, or else the active tab's.
    pub fn shown(&self) -> Option<i32> {
        let waiting = || self.prompts.iter().filter(|prompt| !prompt.ended && !self.covered);
        let windows = waiting().find(|prompt| prompt.tab.is_none());
        let tabs = || waiting().find(|prompt| prompt.tab == self.active_tab);
        windows.or_else(tabs).map(|prompt| prompt.id)
    }

    /// The keys of their panels, those on their way out too.
    pub fn panel_keys(&self) -> impl Iterator<Item = String> {
        self.prompts.iter().map(|prompt| key(prompt.id))
    }

    pub fn field_text(&self, id: i32, field: usize) -> Option<&str> {
        let prompt = self.prompts.iter().find(|prompt| prompt.id == id)?;
        prompt.fields.get(field).map(|edit| edit.text.as_ref())
    }

    pub fn choice(&self, id: i32) -> Option<usize> {
        let prompt = self.prompts.iter().find(|prompt| prompt.id == id)?;
        (!prompt.content.choices.is_empty()).then_some(prompt.choice)
    }

    pub fn is_checked(&self, id: i32) -> bool {
        self.prompts.iter().any(|prompt| prompt.id == id && prompt.is_checked)
    }

    fn focused_field(&self) -> Option<&TextEdit> {
        let shown = self.shown().filter(|_| self.focused)?;
        let prompt = self.prompts.iter().find(|prompt| prompt.id == shown)?;
        prompt.fields.get(prompt.field)
    }

    pub fn is_typing_password(&self) -> bool {
        self.focused_field().is_some_and(TextEdit::is_secure)
    }

    /// The field that has the keyboard, but for a password's.
    pub fn typed_in_mut(&mut self) -> Option<&mut TextEdit> {
        let shown = self.shown()?;
        let prompt = self.get_mut(shown)?;
        prompt.fields.get_mut(prompt.field).filter(|field| !field.is_secure())
    }

    pub fn typed_in(&self) -> Option<&TextEdit> {
        self.focused_field().filter(|field| !field.is_secure())
    }

    pub fn shows_anything(&self) -> bool {
        self.prompts.iter().any(|prompt| prompt.stage != Stage::Hidden)
    }

    fn update(&mut self) {
        let (now, shown, focused) = (self.now, self.shown(), self.focused);
        for prompt in &mut self.prompts {
            let is_shown = shown == Some(prompt.id);
            match prompt.stage {
                Stage::Hidden if is_shown => {
                    prompt.stage = Stage::Circle;
                    prompt.next = now + OPEN_DELAY;
                    prompt.armed_at = prompt.next + ARM_DELAY;
                    prompt.is_armed = false;
                }
                Stage::Open if prompt.ended => {
                    prompt.stage = Stage::Circle;
                    prompt.next = now + FOLD;
                }
                Stage::Circle if prompt.ended => prompt.next = prompt.next.min(now + FOLD),
                Stage::Circle | Stage::Open if !is_shown => prompt.stage = Stage::Hidden,
                _ => {}
            }
            for (index, field) in prompt.fields.iter_mut().enumerate() {
                field.focused = is_shown && focused && index == prompt.field;
            }
        }
        self.prompts.retain(|prompt| !prompt.closed || prompt.stage != Stage::Hidden);
    }

    /// Whether the window has the keyboard. A page can bring it forward under the pointer, so a
    /// click is no answer until a moment after that.
    pub fn set_active(&mut self, active: bool) {
        self.is_inactive = !active;
        for prompt in &mut self.prompts {
            prompt.is_armed = false;
            prompt.armed_at = prompt.armed_at.max(self.now + ARM_DELAY);
        }
    }

    pub fn tick(&mut self) {
        let now = self.now;
        let is_active = !self.is_inactive;
        for prompt in &mut self.prompts {
            if prompt.stage == Stage::Circle && now >= prompt.next {
                prompt.stage = if prompt.ended { Stage::Hidden } else { Stage::Open };
            }
            prompt.is_armed |= is_active && prompt.stage == Stage::Open && now >= prompt.armed_at;
        }
        self.update();
    }

    pub fn due(&self) -> Option<f64> {
        let due = |prompt: &Prompt| match prompt.stage {
            Stage::Circle => Some(prompt.next),
            Stage::Open if !prompt.is_armed && !self.is_inactive => Some(prompt.armed_at),
            _ => None,
        };
        self.prompts.iter().filter_map(due).min_by(f64::total_cmp)
    }

    fn press(&mut self, id: i32, button: Option<i32>) {
        if let Some(prompt) = self.get_mut(id).filter(|prompt| !prompt.ended) {
            prompt.ended = true;
            self.events.push_back(Ended(id, button));
            self.update();
        }
    }

    /// Of the field that has the keyboard.
    pub fn field_key(&self) -> Option<String> {
        let id = self.shown().filter(|_| self.focused && self.typed_in().is_some())?;
        let prompt = self.prompts.iter().find(|prompt| prompt.id == id)?;
        Some(view::field_key(id, prompt.field))
    }

    fn click(&mut self, id: i32, button: &Button) {
        let armed = self.prompts.iter().any(|prompt| prompt.id == id && prompt.is_armed);
        if armed || button.role != Role::Confirm {
            self.press(id, Some(button.id));
        }
    }

    fn check(&mut self, id: i32) {
        if let Some(prompt) = self.get_mut(id) {
            prompt.is_checked = !prompt.is_checked;
        }
    }

    fn choose(&mut self, id: i32, choice: usize) {
        if let Some(prompt) = self.get_mut(id) {
            (prompt.choice, prompt.reveals_choice) = (choice, false);
        }
    }

    fn edit(&mut self, id: i32, field: usize) -> &mut TextEdit {
        let edit = self.prompts.iter_mut().find(|prompt| prompt.id == id);
        let edit = edit.and_then(|prompt| prompt.fields.get_mut(field));
        edit.unwrap_or(&mut self.nowhere)
    }

    fn focus_field(&mut self, id: i32, field: usize) {
        if let Some(prompt) = self.get_mut(id) {
            prompt.field = field;
            self.update();
        }
    }

    /// Whether the key was the prompt's. One it has no use for doesn't go to the page, which gets
    /// the keyboard back with a click, but a shortcut goes to the browser.
    pub fn key(&mut self, event: &KeyEvent) -> bool {
        let Some(id) = self.shown() else {
            return false;
        };
        let prompt = self.get_mut(id).expect("it's one of them");
        let button = |role| {
            let mut buttons = prompt.content.buttons.iter();
            buttons.find(|button| button.role == role).map(|button| button.id)
        };
        let count = prompt.fields.len();
        match event.key {
            Key::Enter => {
                if let Some(button) = button(Role::Default) {
                    self.press(id, Some(button));
                }
            }
            Key::Escape => {
                let button = button(Role::Cancel);
                self.press(id, button);
            }
            Key::Tab if count > 0 => {
                let step = if event.mods.shift { count - 1 } else { 1 };
                let field = (prompt.field + step) % count;
                let length = prompt.fields[field].text.len();
                prompt.fields[field].set_selection(0, length);
                self.focus_field(id, field);
            }
            Key::Up | Key::Down if !prompt.content.choices.is_empty() => {
                let last = prompt.content.choices.len() - 1;
                prompt.choice = match event.key {
                    Key::Up => prompt.choice.saturating_sub(1),
                    _ => (prompt.choice + 1).min(last),
                };
                prompt.reveals_choice = true;
            }
            Key::Command(_) => return false,
            _ => return !(event.mods.ctrl || event.mods.alt),
        }
        true
    }
}
