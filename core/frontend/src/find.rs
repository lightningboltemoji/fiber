//! The find bar, in the window's top right corner. The browser finds, and says how many there are.

use std::collections::VecDeque;

use rune::{
    Color, El, Icon, Key, KeyEvent, Spring, SpringPair, TextEdit, Transition, Tx, el, row, text,
    text_input,
    tok::{TextStyle, type_::BODY},
};

use crate::{
    icons::{CHEVRON, CHEVRON_UP, CLOSE},
    omnibar::Contents,
    rect::Rect,
    style::{glass_border, glass_fill, ink, place, rgba, solid},
    ui::{Keyboard, Ui},
};

const WIDTH: f32 = 320.;
pub const HEIGHT: f32 = 40.;
pub const RADIUS: f32 = HEIGHT / 2.;
pub const EDGE_INSET: f32 = 16.;
const BUTTON: f32 = 28.;
const TEXT: TextStyle = TextStyle { size: 13., line_height: 18., ..BODY };
const COUNT: TextStyle = TextStyle { size: 12., line_height: 16., ..BODY };
const NO_MATCHES: u32 = 0x5c1f22b8;

pub const KEY: &str = "find";
pub const FIELD_KEY: &str = "find-field";
pub const NEXT_KEY: &str = "find-next";
pub const PREVIOUS_KEY: &str = "find-previous";
pub const CLOSE_KEY: &str = "find-close";

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Text(Contents),
    Next,
    Previous,
    Close,
}

#[derive(Default)]
pub struct Find {
    pub open: bool,
    pub field: TextEdit,
    /// How many there are, and which one it's at, from 1. None until they're counted.
    pub matches: Option<(u32, u32)>,
    pub events: VecDeque<Event>,
    /// What both sides last knew the field to have in it.
    known: Contents,
}

impl Find {
    /// What an input method is composing stays until it's done.
    pub fn set(&mut self, text: &str, selection: (usize, usize)) {
        if self.field.preedit().is_none() {
            Contents::set(&mut self.field, text, selection);
            self.known = Contents::of(&self.field);
        }
    }

    pub fn select_all(&mut self) {
        self.field.set_selection(0, self.field.text.len());
    }

    /// Says what the user did to the text, if anything.
    pub fn tell_text(&mut self) {
        let contents = Contents::of(&self.field);
        if contents != self.known {
            self.known = contents.clone();
            self.events.push_back(Event::Text(contents));
        }
    }

    pub fn key(&mut self, event: &KeyEvent) -> bool {
        self.events.push_back(match event.key {
            Key::Enter if event.mods.shift => Event::Previous,
            Key::Enter => Event::Next,
            Key::Escape => Event::Close,
            _ => return false,
        });
        true
    }

    /// "3 of 12", or before the user goes to one, "12 matches".
    pub fn count(&self) -> String {
        match self.matches {
            None => String::new(),
            Some((0, _)) => "No matches".into(),
            Some((1, 0)) => "1 match".into(),
            Some((count, 0)) => format!("{} matches", grouped(count)),
            Some((count, at)) => format!("{} of {}", grouped(at), grouped(count)),
        }
    }
}

/// With a comma at each thousand.
fn grouped(number: u32) -> String {
    let digits = number.to_string();
    let comma = |(i, digit)| [(i > 0 && (digits.len() - i) % 3 == 0).then_some(','), Some(digit)];
    digits.chars().enumerate().flat_map(comma).flatten().collect()
}

fn button(key: &'static str, label: &'static str, icon: &'static Icon, event: Event) -> El {
    row()
        .key(key)
        .label(label)
        .help(label)
        .size(BUTTON, BUTTON)
        .center()
        .radius(BUTTON / 2.)
        .hover_fill(ink(0x24))
        .press_scale(0.92)
        .on_press(move |ui: &mut Ui| ui.find.events.push_back(event.clone()))
        .child(rune::icon(icon, 11.).color(ink(0xcc)))
}

/// In a window `width` wide.
pub fn rect(width: f32) -> Rect {
    let w = WIDTH.min(width - 2. * EDGE_INSET);
    Rect { x: width - EDGE_INSET - w, y: EDGE_INSET, w, h: HEIGHT }
}

pub fn view(find: &Find, (window, _): (f32, f32)) -> Option<El> {
    if !find.open {
        return None;
    }
    let nowhere = find.matches.is_some_and(|(count, _)| count == 0);
    let can_find = !find.field.text.is_empty() && !nowhere;
    let field = text_input(&find.field, TEXT)
        .key(FIELD_KEY)
        .label("Find in page")
        .single_line()
        .grow(1.)
        .min_w(0.)
        .color(Color::WHITE)
        .caret(rgba(0x6ea8ffff), rgba(0x6ea8ff66))
        .caret_blink(false)
        .placeholder("Find in page", ink(0x66))
        .on_edit(|ui: &mut Ui| &mut ui.find.field)
        .on_focus_change(|ui: &mut Ui, on, _| {
            if on {
                ui.take_keyboard(Keyboard::Find);
            }
        })
        .on_input_key(|ui: &mut Ui, event: &KeyEvent, _: &mut Tx| ui.find.key(event));
    let count = text(find.count()).font(COUNT).color(ink(0x99)).role("status").label(find.count());
    let step = |key, label, icon, event| {
        let button = button(key, label, icon, event);
        if can_find { button } else { button.opacity(0.35).disabled(true) }
    };
    let bar = place(row(), rect(window))
        .key(KEY)
        .items_center()
        .pl(16.)
        .pr(6.)
        .radius(RADIUS)
        .fill(if nowhere { rgba(NO_MATCHES) } else { glass_fill() })
        .border(1., glass_border())
        .motion(Spring::new(0.2, 0.))
        .transition(
            Transition::opacity()
                .springs(SpringPair::new(Spring::new(0.15, 0.), Spring::new(0.12, 0.))),
        );
    // A press beside the field is the field's.
    let bar = solid(bar).on_press(|ui: &mut Ui| ui.take_keyboard(Keyboard::Find));
    Some(
        bar.child(field)
            .child(el().size(6., 1.))
            .child(count)
            .child(el().size(4., 1.))
            .child(step(PREVIOUS_KEY, "Previous", &CHEVRON_UP, Event::Previous))
            .child(step(NEXT_KEY, "Next", &CHEVRON, Event::Next))
            .child(button(CLOSE_KEY, "Close", &CLOSE, Event::Close)),
    )
}
