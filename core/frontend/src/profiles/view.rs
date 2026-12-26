use rune::{
    Color, El, KeyEvent, Pixels, ScrollSpec, Spring, SpringPair, SurfaceFit, Transition, Tx, col,
    el, row, text, text_input,
    tok::{TextStyle, type_::BODY},
};

use super::{Avatar, Import, Page, Profiles, Source};
use crate::{
    accessibility::{Selected, joined, option},
    icons::{CHECK, DOWN, PLUS, SPINNER},
    style::{BORDER, accent, glass_border, ink, rgba, shade, shaded_glass_fill, solid, weigh},
    ui::Ui,
};

pub const VEIL_KEY: &str = "profiles";
/// The opacity of the black over the page.
pub const DIMMING: f32 = 0.6;
pub const PANEL_KEY: &str = "profiles-new";
pub const NAME_KEY: &str = "profiles-name";

/// Along the ring from one item's center to the next, at least, so that their names don't collide.
const SPACING: f32 = 160.;
const MIN_RADIUS: f32 = 200.;
const HUB: f32 = 136.;
const ITEM: f32 = 95.;
const AVATAR: f32 = 75.;
const BADGE: f32 = 24.;
const LABEL: f32 = 19.;
const LABEL_GAP: f32 = 8.;
/// Between the ring's items, or the panel, and the window's edges.
const MARGIN: f32 = 32.;
/// How much an item grows under the pointer.
const GROWTH: f32 = 0.08;

const PANEL_WIDTH: f32 = 440.;
const PANEL_PADDING: f32 = 28.;
const PREVIEW: f32 = 88.;
const CHOICE: f32 = 40.;
const CHOICE_GAP: f32 = 12.;
const COLUMNS: usize = 6;
const FIELD: f32 = 44.;
const BUTTON: f32 = 36.;

const SOURCE_ROW: f32 = 48.;
const SOURCE_GAP: f32 = 4.;
/// More of them scroll.
const MAX_SOURCES: f32 = 6.;

const HEADING: TextStyle = TextStyle { size: 20., line_height: 26., weight: 600., ..BODY };
const TITLE: TextStyle = TextStyle { size: 24., line_height: 30., weight: 600., ..BODY };
const NAME: TextStyle = TextStyle { size: 14., line_height: LABEL, weight: 500., ..BODY };
const DETAIL_LINE: f32 = 18.;
const ABOUT: TextStyle = TextStyle { size: 14., line_height: DETAIL_LINE, ..BODY };
const DETAIL: TextStyle = TextStyle { size: 12., line_height: 15., ..BODY };
const INPUT: TextStyle = TextStyle { size: 17., line_height: 24., ..BODY };

const COME: Spring = Spring::new(0.5, 0.2);
const GO: Spring = Spring::new(0.15, 0.);

pub fn item_key(index: usize) -> String {
    format!("profiles-{index}")
}

pub fn source_key(index: usize) -> String {
    format!("profiles-source-{index}")
}

pub fn avatar_key(avatar: i32) -> String {
    format!("profiles-avatar-{avatar}")
}

pub fn view(profiles: &Profiles, (width, height): (f32, f32)) -> Option<El> {
    if !profiles.is_shown() {
        return None;
    }
    let page = match profiles.page {
        Page::Ring => ring(profiles, (width, height)),
        Page::New => new_page(profiles, (width, height)),
        Page::Import => import_page(profiles, (width, height)),
    };
    let page = page.transition(Transition::opacity().springs(SpringPair::new(COME, GO)));
    // What's under all of it leaves as it's pressed.
    let veil = el()
        .key(VEIL_KEY)
        .role("dialog")
        .label("Profiles")
        .absolute(0., 0.)
        .size(width, height)
        .fill(shade(DIMMING))
        .opacity(profiles.fade() as f32)
        .on_press(|ui: &mut Ui| ui.profiles.leave())
        .on_secondary_press(|_: &mut Ui, _, _| {});
    Some(veil.child(page))
}

fn circle(x: f32, y: f32, diameter: f32) -> El {
    el().absolute(x - diameter / 2., y - diameter / 2.)
        .size(diameter, diameter)
        .radius(diameter / 2.)
}

fn picture(pixels: Option<&Pixels>, side: f32) -> El {
    let view = el().size(side, side).clip_rounded(side / 2.);
    match pixels {
        Some(pixels) => view.pixels_fit(pixels, SurfaceFit::Fit),
        None => view.radius(side / 2.).fill(ink(0x4d)),
    }
}

fn avatar(profiles: &Profiles, index: i32) -> Option<&Avatar> {
    let found = profiles.avatars.iter().find(|avatar| avatar.index == index);
    found.or(profiles.avatars.first())
}

fn ring(profiles: &Profiles, (width, height): (f32, f32)) -> El {
    let count = profiles.count();
    let radius = MIN_RADIUS.max(count as f32 * SPACING / std::f32::consts::TAU);
    let reach = radius + ITEM / 2. + LABEL_GAP + LABEL + MARGIN;
    let scale = (width.min(height) / (2. * reach)).min(1.);
    let (x, y) = (width / 2., height / 2.);
    let spread = (0..count).map(|index| profiles.emergence(index)).fold(0., f64::max) as f32;
    let sized = |style: TextStyle| TextStyle {
        size: style.size * scale,
        line_height: style.line_height * scale,
        ..style
    };
    let track = circle(x, y, 2. * radius * scale * spread)
        .key("profiles-track")
        .border(1., ink(0x1a))
        .opacity(spread.clamp(0., 1.));
    let hub = solid(circle(x, y, HUB * scale)).fill(ink(0x24)).border(1., rgba(BORDER)).child(
        row()
            .w_full()
            .h_full()
            .center()
            .child(text("Profiles").font(sized(HEADING)).color(Color::WHITE)),
    );
    let items = (0..count).flat_map(|index| {
        let out = profiles.emergence(index) as f32;
        let angle = profiles.angle(index) as f32;
        let (x, y) =
            (x + angle.cos() * radius * out * scale, y + angle.sin() * radius * out * scale);
        let lift = profiles.lifts.get(index).map_or(0., |lift| *lift as f32);
        let grown = scale * (0.35 + 0.65 * out) * (1. + GROWTH * lift);
        let diameter = ITEM * grown;
        let shown = |from: f32, over: f32| ((out - from) / over).clamp(0., 1.);
        let profile = profiles.profiles.get(index);
        let is_current = profile.is_some_and(|profile| profile.is_current);
        let other = if index == profiles.profiles.len() {
            ("New Profile", &PLUS)
        } else {
            ("Import", &DOWN)
        };
        let name = profile.map_or(other.0, |profile| profile.name.as_str());
        let inside = match profile {
            Some(profile) => {
                let avatar = avatar(profiles, profile.avatar);
                picture(avatar.and_then(|avatar| avatar.pixels.as_ref()), AVATAR * grown)
            }
            None => rune::icon(other.1, 32. * grown).color(Color::WHITE),
        };
        let badge = is_current.then(|| {
            let side = BADGE * grown;
            let check = rune::icon(&CHECK, side * 0.6).color(Color::WHITE);
            row()
                .absolute(diameter - side, diameter - side)
                .size(side, side)
                .center()
                .radius(side / 2.)
                .fill(accent(0xff))
                .child(check)
        });
        let is_selected = profiles.selected == Some(index);
        let selected = if is_selected { Selected::WithKeys } else { Selected::No };
        let current = if is_current { "current profile" } else { "" };
        let bubble = option(circle(x, y, diameter), joined(&[name, current]), selected)
            .key(item_key(index))
            .fill(ink(0x24))
            .border(1., rgba(BORDER))
            .on_press(move |ui: &mut Ui| ui.profiles.pick(index))
            .on_hover_change(move |ui: &mut Ui, on, _| {
                let hovered = &mut ui.profiles.hovered;
                if on {
                    *hovered = Some(index);
                } else if *hovered == Some(index) {
                    *hovered = None;
                }
            })
            .child(
                el().w_full()
                    .h_full()
                    .opacity(shown(0.25, 0.35))
                    .child(row().w_full().h_full().center().child(inside))
                    .children(badge),
            );
        let halo = is_selected.then(|| {
            circle(x, y, diameter + 10. * scale).key("profiles-halo").border(2., Color::WHITE)
        });
        let bright = is_selected || profiles.hovered == Some(index);
        let font = weigh(sized(NAME), if is_current { 600. } else { 500. });
        let label = row()
            .key(format!("{}-name", item_key(index)))
            .absolute(x - SPACING * scale / 2., y + diameter / 2. + LABEL_GAP * scale)
            .size(SPACING * scale, LABEL * scale)
            .center()
            .opacity(shown(0.6, 0.4))
            .child(
                text(name)
                    .font(font)
                    .color(ink(if bright { 0xff } else { 0xd9 }))
                    .max_lines(1)
                    .truncate(),
            );
        halo.into_iter().chain([bubble, label])
    });
    el().key("profiles-ring")
        .absolute(0., 0.)
        .size(width, height)
        .child(track)
        .children(items)
        .child(hub)
}

fn button(title: &'static str, key: &'static str, is_tinted: bool, is_on: bool) -> El {
    let view = row()
        .key(format!("profiles-{title}"))
        .label(title)
        .h(BUTTON)
        .min_w(128.)
        .px(18.)
        .gap(8.)
        .center()
        .radius(BUTTON / 2.)
        .fill(if is_tinted { accent(0xff) } else { ink(0x24) })
        .opacity(if is_on { 1. } else { 0.5 })
        .child(text(title).font(weigh(NAME, 500.)).color(Color::WHITE))
        .child(text(key).font(TextStyle { size: 12., ..NAME }).color(ink(0x8c)));
    if is_on {
        view.hover_fill(if is_tinted { rgba(0x5c9dffff) } else { ink(0x3d) }).press_scale(0.96)
    } else {
        view
    }
}

/// In the middle of the window, and smaller if that's too small for it.
fn panel(panel_height: f32, (width, height): (f32, f32)) -> El {
    let scale = ((height - 2. * MARGIN) / panel_height)
        .min((width - 2. * MARGIN) / PANEL_WIDTH)
        .clamp(0.1, 1.);
    solid(col().absolute((width - PANEL_WIDTH) / 2., (height - panel_height) / 2.))
        .key(PANEL_KEY)
        .size(PANEL_WIDTH, panel_height)
        .scale(scale)
        .padding(PANEL_PADDING)
        .items_center()
        .radius(34.)
        .continuous_corners()
        .fill(shaded_glass_fill())
        .border(1., glass_border())
}

fn space(height: f32) -> El {
    el().size(1., height)
}

fn cancel() -> El {
    button("Cancel", "esc", false, true).on_press(|ui: &mut Ui| ui.profiles.leave())
}

fn source_row(profiles: &Profiles, index: usize, source: &Source) -> El {
    let is_chosen = profiles.source == index;
    let avatar = avatar(profiles, source.avatar).and_then(|avatar| avatar.pixels.as_ref());
    let detail = (!source.detail.is_empty()).then(|| {
        text(source.detail.as_str()).font(DETAIL).color(ink(0xa6)).max_lines(1).truncate()
    });
    let words = col()
        .grow(1.)
        .min_w(0.)
        .child(text(source.name.as_str()).font(NAME).color(Color::WHITE).max_lines(1).truncate())
        .children(detail);
    let check = is_chosen.then(|| rune::icon(&CHECK, 10.).color(Color::WHITE));
    let selected = if is_chosen { Selected::WithKeys } else { Selected::No };
    option(row(), joined(&[&source.name, &source.detail]), selected)
        .key(source_key(index))
        .w_full()
        .h(SOURCE_ROW)
        .px(12.)
        .gap(12.)
        .center_y()
        .radius(14.)
        .continuous_corners()
        .fill(ink(if is_chosen { 0x1f } else { 0x0a }))
        .hover_fill(ink(if is_chosen { 0x1f } else { 0x14 }))
        .on_press(move |ui: &mut Ui| ui.profiles.source = index)
        .child(picture(source.picture.as_ref().or(avatar), 32.))
        .child(words)
        .child(
            row()
                .size(17., 17.)
                .center()
                .radius(8.5)
                .fill(if is_chosen { accent(0xff) } else { Color::TRANSPARENT })
                .border(1., ink(if is_chosen { 0 } else { 0x66 }))
                .children(check),
        )
}

fn import_page(profiles: &Profiles, window: (f32, f32)) -> El {
    let centered = |string: &str, font: TextStyle, color: Color| {
        text(string).font(font).color(color).wrap().align(rune::Align::Center)
    };
    let title = format!("Import from {}", profiles.import_from);
    let about = "A new profile, with its bookmarks, history, passwords and cookies.";
    // A long list scrolls.
    let count = profiles.sources.len();
    let list_height = count as f32 * (SOURCE_ROW + SOURCE_GAP) - SOURCE_GAP;
    let shown_height = list_height.min(MAX_SOURCES * (SOURCE_ROW + SOURCE_GAP) - SOURCE_GAP);
    let heading = 2. * PANEL_PADDING + 30. + 6. + 2. * DETAIL_LINE + 20.;
    if let Import::Running(step) = &profiles.import {
        let spinner = rune::icon(&SPINNER, 16.).color(ink(0xd9));
        return panel(heading + 44., window)
            .child(text(title).font(TITLE).color(Color::WHITE))
            .child(space(6.))
            .child(centered(about, ABOUT, ink(0xbf)).h(2. * DETAIL_LINE))
            .child(space(20.))
            .child(
                row()
                    .h(44.)
                    .center()
                    .gap(10.)
                    .child(spinner.looping(rune::LoopSpec::rotation(0.9)))
                    .child(text(step.as_str()).font(ABOUT).color(ink(0xd9))),
            );
    }
    let failure = match &profiles.import {
        Import::Failed(why) => Some(centered(why, ABOUT, rgba(0xff6961ff)).h(DETAIL_LINE)),
        _ => None,
    };
    let failure_height = if failure.is_some() { DETAIL_LINE + 16. } else { 0. };
    let rows = profiles
        .sources
        .iter()
        .enumerate()
        .map(|(index, source)| source_row(profiles, index, source));
    let rows = col().w_full().h(list_height).gap(SOURCE_GAP).children(rows);
    let list = col().key("profiles-sources").w_full().h(shown_height);
    let list = if shown_height < list_height {
        list.scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(8.).child(rows)
    } else {
        list.child(rows)
    };
    panel(heading + shown_height + 24. + failure_height + BUTTON, window)
        .child(text(title).font(TITLE).color(Color::WHITE))
        .child(space(6.))
        .child(centered(about, ABOUT, ink(0xbf)).h(2. * DETAIL_LINE))
        .child(space(20.))
        .child(list)
        .child(space(24.))
        .children(failure.map(|failure| col().h(failure_height).child(failure)))
        .child(
            row().gap(12.).child(cancel()).child(
                button("Import", "\u{21a9}", true, true)
                    .on_press(|ui: &mut Ui| ui.profiles.start_import()),
            ),
        )
}

fn new_page(profiles: &Profiles, window: (f32, f32)) -> El {
    let chosen = avatar(profiles, profiles.avatar);
    let pixels = chosen.and_then(|avatar| avatar.pixels.as_ref());
    let input = text_input(&profiles.name, INPUT)
        .key(NAME_KEY)
        .label("Name")
        .single_line()
        .grow(1.)
        .min_w(0.)
        .color(Color::WHITE)
        .caret(rgba(0x6ea8ffff), rgba(0x6ea8ff66))
        .caret_blink(false)
        .placeholder("Name", ink(0x66))
        .on_edit(|ui: &mut Ui| &mut ui.profiles.name)
        .on_input_key(|ui: &mut Ui, event: &KeyEvent, _: &mut Tx| {
            let is_ours = matches!(event.key, rune::Key::Enter | rune::Key::Escape);
            if is_ours {
                ui.profiles.key(event);
            }
            is_ours
        });
    let choice = |avatar: &Avatar| {
        let index = avatar.index;
        let is_chosen = chosen.is_some_and(|chosen| chosen.index == index);
        let halo = is_chosen.then(|| {
            el().absolute(-4., -4.)
                .size(CHOICE + 8., CHOICE + 8.)
                .radius(CHOICE / 2. + 4.)
                .border(2., Color::WHITE)
        });
        let selected = if is_chosen { Selected::Yes } else { Selected::No };
        option(el(), avatar.label.as_str(), selected)
            .key(avatar_key(index))
            .size(CHOICE, CHOICE)
            .on_press(move |ui: &mut Ui| ui.profiles.avatar = index)
            .child(picture(avatar.pixels.as_ref(), CHOICE))
            .children(halo)
    };
    let rows = profiles.avatars.chunks(COLUMNS);
    let grid = rows.map(|avatars| row().gap(CHOICE_GAP).children(avatars.iter().map(choice)));
    let count = profiles.avatars.len().div_ceil(COLUMNS) as f32;
    let grid_height = (count * (CHOICE + CHOICE_GAP) - CHOICE_GAP).max(0.);
    let can_create = !profiles.name.text.trim().is_empty();
    let buttons = row().gap(12.).child(cancel()).child(
        button("Create", "\u{21a9}", true, can_create).on_press(|ui: &mut Ui| ui.profiles.create()),
    );
    let height =
        2. * PANEL_PADDING + PREVIEW + 16. + 30. + 18. + FIELD + 20. + grid_height + 24. + BUTTON;
    panel(height, window)
        .child(picture(pixels, PREVIEW))
        .child(space(16.))
        .child(text("New Profile").font(TITLE).color(Color::WHITE))
        .child(space(18.))
        .child(
            row()
                .w_full()
                .h(FIELD)
                .px(16.)
                .center_y()
                .radius(FIELD / 2.)
                .fill(ink(0x14))
                .child(input),
        )
        .child(space(20.))
        .child(col().gap(CHOICE_GAP).children(grid))
        .child(space(24.))
        .child(buttons)
}
