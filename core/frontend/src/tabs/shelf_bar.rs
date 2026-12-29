//! Draws the shelf bar: a capsule with a segment for the window's own tabs and one for each shelf,
//! which scroll across when they don't all fit, and a button at its end.

use rune::{
    Align, Color, El, KeyEvent, Spring, Transition, Tx, el, row, text, text_input,
    tok::{TextStyle, type_::BODY},
};

use super::{
    Tabs, Target,
    layout::{BAR_FADE, CAPSULE, Layout},
    view::{LAYOUT, TRAVEL, arriving},
};
use crate::{
    accessibility::{Selected, option},
    icons::{BACK, HOUSE, PLUS},
    rect::Rect,
    style::{glass, ink, place, rgba, selection_fill},
    ui::Ui,
};

const NAME: TextStyle = TextStyle { size: 13., line_height: 18., weight: 500., ..BODY };
pub const SEGMENT_INSET: f32 = 13.;
pub const HOME_WIDTH: f32 = 40.;
/// The least a segment's field has to type in.
pub const MIN_FIELD_WIDTH: f32 = 60.;
const FIELD_INSET: f32 = 8.;
/// Of the button at the end, with the rim after it.
pub const ADD_WIDTH: f32 = 35.;
pub const UNDO_WIDTH: f32 = 82.;
const GLIDE: Spring = Spring::new(0.3, 0.15);

pub const BAR_KEY: &str = "shelf-bar";
pub const BUTTON_KEY: &str = "shelf-button";
pub const FIELD_KEY: &str = "shelf-name";

pub fn segment_key(segment: usize) -> String {
    format!("segment-{segment}")
}

pub fn name_width(name: &str) -> f32 {
    rune::text::measure(name, &[], NAME, None).0.ceil()
}

pub fn view(tabs: &Tabs, layout: &Layout) -> Option<El> {
    let bar = layout.bar.as_ref()?;
    let fade = |is_past: bool| if is_past { BAR_FADE } else { 0. };
    let capsule = |segment: usize| {
        let rect = bar.segments[segment];
        place(el(), rect).radius(rect.h / 2.)
    };

    let shown = tabs.segment_of(tabs.listed.as_deref());
    let target = match tabs.dragged.as_ref().map(|dragged| &dragged.to) {
        Some(Target::Shelf(shelf)) => Some(tabs.segment_of(shelf.as_deref())),
        _ => None,
    };
    let highlight = capsule(target.unwrap_or(shown))
        .key("segment-highlight")
        .fill(if target.is_some() { selection_fill() } else { ink(0x21) })
        .frame_motion(GLIDE);
    let field = tabs.naming.as_deref().map(|id| {
        let segment = tabs.segment_of(Some(id));
        capsule(segment)
            .key("segment-outline")
            .border(2., selection_fill())
            .child(name_field(tabs, bar.segments[segment].w))
    });
    let names = std::iter::once(None).chain(tabs.shelves().map(Some)).enumerate();
    let segments = names.map(|(segment, shelf)| {
        let is_bright = segment == target.unwrap_or(shown) || tabs.hovered_segment == Some(segment);
        let color = if is_bright { Color::WHITE } else { ink(0xa6) };
        let label = match shelf {
            None => rune::icon(&HOUSE, 14.).color(color),
            Some(shelf) => text(shelf.name.as_str()).font(NAME).color(color),
        };
        let is_named = shelf.is_some_and(|shelf| tabs.naming.as_ref() == Some(&shelf.id));
        let id = shelf.map(|shelf| shelf.id.clone());
        let named = id.clone();
        let is_shown = if segment == shown { Selected::Yes } else { Selected::No };
        let name = shelf.map_or("Home", |shelf| &shelf.name);
        option(place(row(), bar.segments[segment]), name, is_shown)
            .key(segment_key(segment))
            .center()
            .frame_motion(LAYOUT)
            .on_hover_change(move |ui: &mut Ui, on, _| ui.tabs.hover_segment(segment, on))
            .on_press(move |ui: &mut Ui| ui.tabs.list(id.clone()))
            .on_double_press(move |ui: &mut Ui| {
                if let Some(id) = &named {
                    ui.tabs.begin_naming(id);
                }
            })
            .on_secondary_press(move |ui: &mut Ui, at, _| {
                ui.menu.show((at.x, at.y), ui.tabs.shelf_menu(segment));
            })
            .child(label.opacity(if is_named { 0. } else { 1. }))
    });
    let strip = el()
        .key("segments")
        .absolute(-tabs.bar_scroll, 0.)
        .size(bar.strip + bar.end, CAPSULE)
        .frame_motion(LAYOUT)
        .child(highlight)
        .children(segments)
        .children(field);
    let window = el()
        .absolute(0., 0.)
        .size(bar.strip, bar.rect.h)
        .clip_rounded(CAPSULE / 2.)
        .mask_fade_x(fade(tabs.bar_scroll > 0.), fade(tabs.bar_scroll < bar.end))
        .child(strip);
    let words = if tabs.can_undo() { "Undo" } else { "New Shelf" };
    let at = Rect { x: bar.button.x - bar.rect.x, y: bar.button.y - bar.rect.y, ..bar.button };
    let button = place(row(), at)
        .key(BUTTON_KEY)
        .center()
        .gap(6.)
        .radius(at.h / 2.)
        .label(words)
        .help(words)
        .hover_fill(ink(0x24))
        .frame_motion(LAYOUT)
        .on_press(|ui: &mut Ui| ui.tabs.press_bar_button());
    let button = if tabs.can_undo() {
        let label = text("Undo").font(NAME).color(Color::WHITE);
        button
            .child(rune::icon(&BACK, 12.).color(Color::WHITE))
            .child(label.key("undo").transition(Transition::opacity()))
    } else {
        button.child(rune::icon(&PLUS, 12.).color(ink(0x73)))
    };
    let bar = glass(place(el(), bar.rect), CAPSULE / 2.)
        .key(BAR_KEY)
        .frame_motion(LAYOUT)
        .child(window)
        .child(button);
    Some(arriving(bar, (0., TRAVEL)))
}

fn name_field(tabs: &Tabs, width: f32) -> El {
    text_input(&tabs.name, NAME)
        .key(FIELD_KEY)
        .label("Shelf Name")
        .single_line()
        .absolute(FIELD_INSET, 6.)
        .size(width - 2. * FIELD_INSET, 18.)
        .align(Align::Center)
        .color(Color::WHITE)
        .caret(rgba(0x6ea8ffff), rgba(0x6ea8ff66))
        .caret_blink(false)
        .on_edit(|ui: &mut Ui| &mut ui.tabs.name)
        .on_input_key(|ui: &mut Ui, event: &KeyEvent, _: &mut Tx| ui.tabs.name_key(event))
}
