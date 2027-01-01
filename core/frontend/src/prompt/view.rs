use rune::{
    Color, El, Icon, KeyEvent, ScrollSpec, Spring, SpringPair, SurfaceFit, Transition, Tx, col, el,
    row, text, text_input,
};

pub use super::layout::{BUTTON_HEIGHT, RADIUS};
use super::{
    Button, Prompt, Prompts, Role, Stage, Topic,
    layout::{
        BUTTON, CHECKBOX, CHECKBOX_SPACING, CHOICE_HEIGHT, CHOICE_SPACING, DOWNLOAD_HEIGHT,
        DOWNLOAD_SPACING, HEADING, HINT, HINT_SPACING, Layout, Line, SECTION_SPACING, SMALL,
        Section, TITLE, hint, sections,
    },
};
use crate::{
    accessibility::{Selected, joined, option},
    icons::{
        BELL, CAMERA, CHECK, CLIPBOARD, CLOCK, CYLINDER, DOWN, FOLDER, GLASSES, KEY, KEYBOARD,
        LEAVE, MICROPHONE, NETWORK, OPEN_APP, PIANO, PIN, POINTER, PUZZLE, QUESTION, WINDOWS,
    },
    rect::Rect,
    style::{accent, glass_border, glass_fill, ink, place, rgba, solid, weigh},
    tabs::waiting_row,
    ui::{Keyboard, Ui},
};

/// Coming as a circle, opening, folding back into the circle, and going.
const COME: Spring = Spring::new(0.35, 0.4);
const OPEN: Spring = Spring::new(0.55, 0.2);
const FOLD: Spring = Spring::new(0.3, 0.);
const GO: Spring = Spring::new(0.15, 0.);

const ICON: f32 = 24.;

pub fn key(id: i32) -> String {
    format!("prompt-{id}")
}

pub fn button_key(id: i32, button: i32) -> String {
    format!("prompt-{id}-button-{button}")
}

pub fn field_key(id: i32, field: usize) -> String {
    format!("prompt-{id}-field-{field}")
}

pub fn choice_key(id: i32, choice: usize) -> String {
    format!("prompt-{id}-choice-{choice}")
}

pub fn checkbox_key(id: i32) -> String {
    format!("prompt-{id}-checkbox")
}

pub fn view(prompts: &Prompts, window: (f32, f32)) -> Vec<El> {
    let shown = prompts.prompts.iter().filter(|prompt| prompt.stage != Stage::Hidden);
    shown.flat_map(|prompt| bubble(prompts, prompt, window)).collect()
}

fn bubble(prompts: &Prompts, prompt: &Prompt, window: (f32, f32)) -> [El; 2] {
    let is_open = prompt.stage == Stage::Open;
    let hints = prompts.focused || prompt.ended;
    let layout = Layout::new(&prompt.content, prompts.downloads.len(), hints, window);
    let rect = if is_open { layout.open } else { layout.circle };
    let shaped = |el: El, key: String| {
        place(el, rect)
            .key(key)
            .motion(match prompt.stage {
                Stage::Open => OPEN,
                _ if prompt.ended => FOLD,
                _ => COME,
            })
            .radius(RADIUS)
            .continuous_corners()
            .transition(
                Transition::scale(0.4)
                    .combined(Transition::opacity())
                    .springs(SpringPair::new(COME, GO)),
            )
    };
    // Apart from the glass, which clips what's in it.
    let shadow = shaped(el(), format!("{}-shadow", key(prompt.id)));
    let shadow = shadow.shadow(10., 40., rgba(0x00000073));

    // Laid out whole, for the glass to uncover, with the icon where the circle is.
    let content = el()
        .absolute(0., if is_open { 0. } else { -layout.icon.y })
        .size(layout.open.w, layout.open.h)
        .child(place(row().center(), layout.icon).child(icon(prompt)))
        .child(
            el().absolute(0., 0.)
                .size(layout.open.w, layout.open.h)
                .opacity(if is_open { 1. } else { 0.3 })
                .child(words(prompts, prompt, &layout))
                .children(layout.fields.iter().enumerate().map(|(i, rect)| field(prompt, i, *rect)))
                .children(
                    prompt
                        .content
                        .buttons
                        .iter()
                        .zip(&layout.buttons)
                        .map(|(button, rect)| button_view(prompt, button, *rect, hints)),
                ),
        );
    let glass = shaped(solid(el()), key(prompt.id))
        .role("dialog")
        .label(prompt.content.title.as_str())
        .fill(glass_fill())
        .border(1., glass_border())
        .clip_rounded(RADIUS)
        .on_press(|ui: &mut Ui| ui.take_keyboard(Keyboard::Prompt))
        .child(content);
    [shadow, glass]
}

fn line_view(line: &Line) -> El {
    text(line.text).font(line.style).color(ink(line.ink)).wrap()
}

fn words(prompts: &Prompts, prompt: &Prompt, layout: &Layout) -> El {
    let id = prompt.id;
    let section = |section: Section| match section {
        Section::Lines(spacing, lines) => {
            col().w_full().gap(spacing).children(lines.iter().map(line_view))
        }
        Section::Choices(height) => choices(prompt).size(layout.text.w, height),
        Section::Checkbox(line) => row()
            .key(checkbox_key(id))
            .role("checkbox")
            .checked(prompt.is_checked)
            .label(line.text)
            .gap(CHECKBOX_SPACING)
            .items_center()
            .on_press(move |ui: &mut Ui| ui.prompts.check(id))
            .child(checkbox(prompt.is_checked))
            .child(line_view(&line).grow(1.).min_w(0.)),
        Section::Downloads(height) => {
            let rows = prompts
                .downloads
                .iter()
                .map(|download| waiting_row(download).w_full().h(DOWNLOAD_HEIGHT));
            col()
                .key("prompt-downloads")
                .size(layout.text.w, height)
                .scroll(ScrollSpec { stick_bottom: false })
                .gap(DOWNLOAD_SPACING)
                .children(rows)
        }
    };
    let words = place(col(), layout.text).gap(SECTION_SPACING);
    let sections = sections(&prompt.content, prompts.downloads.len()).into_iter().map(section);
    if layout.text_height > layout.text.h {
        let all = col().w_full().h(layout.text_height).gap(SECTION_SPACING).children(sections);
        words
            .key(format!("{}-words", key(id)))
            .scroll(ScrollSpec { stick_bottom: false })
            .scroll_edge_fade(16.)
            .child(all)
    } else {
        words.children(sections)
    }
}

fn choices(prompt: &Prompt) -> El {
    let id = prompt.id;
    let rows = prompt.content.choices.iter().enumerate().map(|(index, (name, detail))| {
        let is_chosen = prompt.choice == index;
        let line = |line: &str, style, color| {
            let is_there = !line.is_empty();
            is_there.then(|| text(line).font(style).color(color).max_lines(1).truncate())
        };
        let words = col()
            .grow(1.)
            .min_w(0.)
            .children(line(name, HEADING, Color::WHITE))
            .children(line(detail, SMALL, ink(0x99)));
        let check = is_chosen.then(|| rune::icon(&CHECK, 11.).color(Color::WHITE));
        let selected = if is_chosen { Selected::WithKeys } else { Selected::No };
        option(row(), joined(&[name, detail]), selected)
            .key(choice_key(id, index))
            .w_full()
            .h(CHOICE_HEIGHT)
            .px(12.)
            .gap(10.)
            .items_center()
            .radius(12.)
            .continuous_corners()
            .fill(ink(if is_chosen { 0x24 } else { 0x0a }))
            .hover_fill(ink(if is_chosen { 0x24 } else { 0x14 }))
            .on_press(move |ui: &mut Ui| {
                ui.take_keyboard(Keyboard::Prompt);
                ui.prompts.choose(id, index);
            })
            .child(words)
            .children(check)
    });
    // Keyed by the row, so that it mounts, which is what scrolls, for each one the keys go to.
    let reveal = prompt.reveals_choice.then(|| {
        let row = choice_key(id, prompt.choice);
        el().key(format!("{row}-reveal"))
            .absolute(0., 0.)
            .size(0., 0.)
            .on_mount(move |_: &mut Ui, tx: &mut Tx| tx.scroll_into_view(row.clone()))
    });
    col()
        .key(format!("{}-choices", key(id)))
        .role("listbox")
        .label(prompt.content.title.as_str())
        .scroll(ScrollSpec { stick_bottom: false })
        .gap(CHOICE_SPACING)
        .children(rows)
        .children(reveal)
}

fn checkbox(is_checked: bool) -> El {
    let check = is_checked.then(|| rune::icon(&CHECK, 10.).color(Color::WHITE));
    row()
        .size(CHECKBOX, CHECKBOX)
        .center()
        .radius(4.)
        .fill(if is_checked { accent(0xff) } else { ink(0x1f) })
        .border(1., ink(if is_checked { 0 } else { 0x47 }))
        .children(check)
}

fn field(prompt: &Prompt, index: usize, rect: Rect) -> El {
    let id = prompt.id;
    let content = &prompt.content.fields[index];
    let input = text_input(&prompt.fields[index], weigh(TITLE, 400.))
        .key(field_key(id, index))
        .label(content.placeholder.as_str())
        .single_line()
        .grow(1.)
        .min_w(0.)
        .color(Color::WHITE)
        .caret(rgba(0x6ea8ffff), rgba(0x6ea8ff66))
        .caret_blink(false)
        .placeholder(content.placeholder.as_str(), ink(0x66))
        .on_edit(move |ui: &mut Ui| ui.prompts.edit(id, index))
        .on_focus_change(move |ui: &mut Ui, on, _| {
            if on {
                ui.take_keyboard(Keyboard::Prompt);
                ui.prompts.focus_field(id, index);
            }
        })
        .on_input_key(|ui: &mut Ui, event: &KeyEvent, _: &mut Tx| {
            let is_ours =
                matches!(event.key, rune::Key::Enter | rune::Key::Escape | rune::Key::Tab);
            is_ours && ui.prompts.key(event)
        });
    let input = if content.is_password { input.secure() } else { input };
    place(row(), rect).px(10.).items_center().radius(rect.h / 2.).fill(ink(0x14)).child(input)
}

fn button_view(prompt: &Prompt, button: &Button, rect: Rect, hints: bool) -> El {
    let accepts = |button: &&Button| matches!(button.role, Role::Default | Role::Confirm);
    let tinted = prompt.content.buttons.iter().rev().find(accepts);
    let is_tinted = tinted.is_some_and(|tinted| tinted.id == button.id);
    let waits = button.role == Role::Confirm && !prompt.is_armed;
    let hint = hint(button.role)
        .filter(|_| hints)
        .map(|hint| text(hint).font(HINT).color(ink(0x8c)).transition(Transition::opacity()));
    let (id, pressed) = (prompt.id, button.clone());
    let view = place(row(), rect)
        .key(button_key(id, button.id))
        .label(button.title.as_str())
        .center()
        .gap(HINT_SPACING)
        .radius(rect.h / 2.)
        .fill(if is_tinted { accent(0xff) } else { ink(0x24) })
        .opacity(if waits { 0.5 } else { 1. })
        .on_press(move |ui: &mut Ui| ui.prompts.click(id, &pressed))
        .child(text(button.title.as_str()).font(BUTTON).color(Color::WHITE))
        .children(hint);
    if waits {
        view
    } else {
        view.hover_fill(if is_tinted { rgba(0x5c9dffff) } else { ink(0x3d) }).press_scale(0.96)
    }
}

fn icon(prompt: &Prompt) -> El {
    if let Some(pixels) = &prompt.content.icon {
        return el().size(ICON, ICON).pixels_fit(pixels, SurfaceFit::Fit);
    }
    let (icon, color): (&'static Icon, u32) = match prompt.content.topic {
        Topic::General => (&QUESTION, 0x98989dff),
        Topic::Location => (&PIN, 0x3d9bffff),
        Topic::Camera => (&CAMERA, 0x30d158ff),
        Topic::Microphone => (&MICROPHONE, 0xff9f0aff),
        Topic::Notifications => (&BELL, 0xff453aff),
        Topic::Clipboard => (&CLIPBOARD, 0xc7a17aff),
        Topic::Files => (&FOLDER, 0x64d2ffff),
        Topic::Downloads => (&DOWN, 0x3d9bffff),
        Topic::OpenApp => (&OPEN_APP, 0x7d7affff),
        Topic::SignIn => (&KEY, 0xffd60aff),
        Topic::Leave => (&LEAVE, 0xff9f0aff),
        Topic::Extension => (&PUZZLE, 0xb0b0b5ff),
        Topic::LocalNetwork => (&NETWORK, 0x40c8e0ff),
        Topic::Midi => (&PIANO, 0xbf5af2ff),
        Topic::Windows => (&WINDOWS, 0x3d9bffff),
        Topic::StorageAccess => (&CYLINDER, 0x7d7affff),
        Topic::KeyboardLock => (&KEYBOARD, 0xb0b0b5ff),
        Topic::PointerLock => (&POINTER, 0xb0b0b5ff),
        Topic::Spatial => (&GLASSES, 0xbf5af2ff),
        Topic::Restore => (&CLOCK, 0x3d9bffff),
    };
    rune::icon(icon, ICON).color(rgba(color))
}
