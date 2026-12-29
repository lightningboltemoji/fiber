//! The window's extensions: the buttons of the pinned ones, in a capsule by the address, and the menu
//! of them all, which the capsule's puzzle piece opens.

use rune::{
    Color, El, Pixels, ScrollSpec, Spring, SpringPair, SurfaceFit, Transition, el, row, text,
    tok::{TextStyle, type_::BODY},
};

use super::{
    Event, Tabs,
    layout::{CAPSULE, Layout},
    view::{SIDE_TRAVEL, TITLE, TRAVEL, wave},
};
use crate::{
    icons::{GEAR, PUSHPIN, PUZZLE},
    rect::Rect,
    style::{BORDER, OVERLAP_BLUR, OVERLAP_GLASS, accent, glass, ink, place, rgba, solid, weigh},
    ui::Ui,
};

const BUTTON: f32 = 28.;
const BUTTON_STEP: f32 = BUTTON + 2.;
/// From the capsule's ends.
const INSET: f32 = 7.;
const ICON: f32 = 16.;
/// For an extension that can't do anything on the page.
const DISABLED: f32 = 0.45;
const BADGE: TextStyle = TextStyle { size: 9., line_height: 12., weight: 700., ..BODY };
const BADGE_HEIGHT: f32 = 12.;
const BADGE_COLOR: u32 = 0x5c5e66ff;

const MENU_WIDTH: f32 = 300.;
const MENU_INSET: f32 = 8.;
const MENU_ROW: f32 = 32.;
const MENU_HEADING: f32 = 28.;
const MENU_SEPARATOR: f32 = 9.;
/// Between the menu and the window's edges, and it and the capsule.
const MARGIN: f32 = 12.;
const SPACING: f32 = 8.;
pub const MENU_RADIUS: f32 = 18.;

pub const EXTENSIONS_KEY: &str = "extensions";
pub const PUZZLE_KEY: &str = "extensions-button";
pub const EXTENSIONS_MENU_KEY: &str = "extensions-menu";
pub const MANAGE_KEY: &str = "extensions-manage";

pub fn extension_key(id: &str) -> String {
    format!("extension-{id}")
}

pub fn extension_row_key(id: &str) -> String {
    format!("extension-row-{id}")
}

pub fn extension_pin_key(id: &str) -> String {
    format!("extension-pin-{id}")
}

#[derive(Clone, Default)]
pub struct Extension {
    pub id: String,
    pub name: String,
    /// What it says its button does here, or else its name.
    pub tooltip: String,
    /// None while it loads.
    pub icon: Option<Pixels>,
    pub badge: String,
    /// RGBA, or 0 for the defaults.
    pub badge_ink: u32,
    pub badge_fill: u32,
    /// Whether its button does anything on this page.
    pub is_enabled: bool,
    pub is_pinned: bool,
    pub can_pin: bool,
}

pub(super) fn capsule_width(pinned: usize) -> f32 {
    2. * INSET + (pinned + 1) as f32 * BUTTON_STEP - (BUTTON_STEP - BUTTON)
}

impl Tabs {
    pub fn set_extensions(&mut self, extensions: Vec<Extension>, pinned: Vec<String>) {
        self.extensions = Some(extensions);
        self.pinned_extensions = pinned;
    }

    pub fn show_extensions(&mut self, open: bool) {
        self.extensions_open = open && self.extensions.is_some();
    }

    fn pinned(&self) -> impl Iterator<Item = &Extension> {
        let find = |id: &String| self.extensions.iter().flatten().find(|it| it.id == *id);
        self.pinned_extensions.iter().filter_map(find)
    }

    pub(super) fn extensions_width(&self) -> Option<f32> {
        self.extensions.as_ref().map(|_| capsule_width(self.pinned().count()))
    }

    /// The extension's button, or the puzzle piece if it has none.
    pub fn extension_button(&self, id: &str) -> Option<Rect> {
        let capsule = self.layout().extensions?;
        let count = self.pinned().count();
        let index = self.pinned().position(|extension| extension.id == id).unwrap_or(count);
        Some(button_rect(capsule, index))
    }
}

fn button_rect(capsule: Rect, index: usize) -> Rect {
    let inset = (CAPSULE - BUTTON) / 2.;
    let x = capsule.x + INSET + index as f32 * BUTTON_STEP;
    Rect { x, y: capsule.y + inset, w: BUTTON, h: BUTTON }
}

fn icon(extension: &Extension) -> El {
    let icon = match &extension.icon {
        Some(pixels) => el().size(ICON, ICON).pixels_fit(pixels, SurfaceFit::Fit),
        None => rune::icon(&PUZZLE, ICON).color(ink(0x99)),
    };
    icon.opacity(if extension.is_enabled { 1. } else { DISABLED })
}

fn badge(extension: &Extension) -> Option<El> {
    if extension.badge.is_empty() {
        return None;
    }
    let or = |color, default| if color & 0xff == 0 { default } else { color };
    let fill = or(extension.badge_fill, BADGE_COLOR);
    let [r, g, b, _] = fill.to_be_bytes().map(|c| f32::from(c) / 255.);
    let is_light = 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.55;
    let color = or(extension.badge_ink, if is_light { 0x000000ff } else { 0xffffffff });
    Some(
        row()
            .absolute(0., BUTTON - BADGE_HEIGHT - 2.)
            .size(BUTTON - 1., BADGE_HEIGHT)
            .justify_end()
            .child(
                row()
                    .h(BADGE_HEIGHT)
                    .min_w(BADGE_HEIGHT)
                    .px(3.)
                    .center()
                    .radius(BADGE_HEIGHT / 2.)
                    .fill(rgba(fill))
                    .child(text(extension.badge.as_str()).font(BADGE).color(rgba(color))),
            ),
    )
}

fn button(extension: &Extension, capsule: Rect, index: usize) -> El {
    let (run, menu) = (extension.id.clone(), extension.id.clone());
    let slot = button_rect(capsule, index);
    let rect = Rect { x: slot.x - capsule.x, y: slot.y - capsule.y, ..slot };
    place(row(), rect)
        .key(extension_key(&extension.id))
        .label(extension.name.as_str())
        .help(extension.tooltip.as_str())
        .center()
        .radius(BUTTON / 2.)
        .hover_fill(ink(0x24))
        .press_scale(0.92)
        .transition(Transition::scale(0.6).combined(Transition::opacity()))
        .on_press(move |ui: &mut Ui| {
            ui.tabs.events.push_back(Event::RunExtension(run.clone(), false));
        })
        .on_secondary_press(move |ui: &mut Ui, at, _| {
            ui.tabs.events.push_back(Event::ExtensionMenu(menu.clone(), (at.x, at.y)));
        })
        .child(icon(extension))
        .children(badge(extension))
}

fn menu_row(extension: &Extension) -> El {
    let id = &extension.id;
    let (run, menu, pinned, pins) = (id.clone(), id.clone(), id.clone(), !extension.is_pinned);
    let shows_pin = extension.can_pin || extension.is_pinned;
    let pin = shows_pin.then(|| {
        let color = if extension.is_pinned { accent(0xff) } else { ink(0x59) };
        let pin = row()
            .key(extension_pin_key(id))
            .label(if pins { "Pin to toolbar" } else { "Unpin from toolbar" })
            .size(24., 24.)
            .center()
            .radius(12.)
            .child(rune::icon(&PUSHPIN, 13.).color(color));
        if extension.can_pin {
            pin.hover_fill(ink(0x24)).on_press(move |ui: &mut Ui| {
                ui.tabs.events.push_back(Event::PinExtension(pinned.clone(), pins));
            })
        } else {
            pin
        }
    });
    let name = text(extension.name.as_str()).font(TITLE).color(Color::WHITE).truncate();
    row()
        .key(extension_row_key(id))
        .label(extension.name.as_str())
        .help(extension.tooltip.as_str())
        .w_full()
        .h(MENU_ROW)
        .px(MENU_INSET)
        .gap(10.)
        .items_center()
        .radius(10.)
        .hover_fill(ink(0x1a))
        .on_press(move |ui: &mut Ui| {
            ui.tabs.show_extensions(false);
            ui.tabs.events.push_back(Event::RunExtension(run.clone(), true));
        })
        .on_secondary_press(move |ui: &mut Ui, at, _| {
            ui.tabs.events.push_back(Event::ExtensionMenu(menu.clone(), (at.x, at.y)));
        })
        .child(icon(extension))
        .child(name.grow(1.).min_w(0.))
        .children(pin)
}

/// Under the capsule if there's room, in the middle of its puzzle piece.
fn menu_rect(tabs: &Tabs, capsule: Rect, rows: usize) -> Rect {
    let rows = rows.max(1) as f32 * MENU_ROW;
    let fixed = 2. * MENU_INSET + MENU_HEADING + MENU_SEPARATOR + MENU_ROW;
    let height = (fixed + rows).min(tabs.size.1 - 2. * MARGIN);
    let button = button_rect(capsule, tabs.pinned().count());
    let x = button.x + (BUTTON - MENU_WIDTH) / 2.;
    Rect {
        x: x.clamp(MARGIN, (tabs.size.0 - MARGIN - MENU_WIDTH).max(MARGIN)),
        y: (capsule.bottom() + SPACING).min(tabs.size.1 - MARGIN - height),
        w: MENU_WIDTH,
        h: height,
    }
}

fn menu(tabs: &Tabs, extensions: &[Extension], capsule: Rect) -> [El; 2] {
    let rect = menu_rect(tabs, capsule, extensions.len());
    let words = |words: &'static str, weight, alpha| {
        text(words).font(weigh(TITLE, weight)).color(ink(alpha))
    };
    let none = extensions.is_empty().then(|| {
        row().h(MENU_ROW).px(MENU_INSET).items_center().child(words(
            "No extensions are installed",
            400.,
            0x59,
        ))
    });
    let list_height = rect.h - 2. * MENU_INSET - MENU_HEADING - MENU_SEPARATOR - MENU_ROW;
    let list = rune::col()
        .key("extensions-list")
        .w_full()
        .h(list_height)
        .scroll(ScrollSpec { stick_bottom: false })
        .children(none)
        .children(extensions.iter().map(menu_row));
    let manage = row()
        .key(MANAGE_KEY)
        .label("Manage extensions")
        .w_full()
        .h(MENU_ROW)
        .px(MENU_INSET)
        .gap(10.)
        .items_center()
        .radius(10.)
        .hover_fill(ink(0x1a))
        .on_press(|ui: &mut Ui| ui.tabs.events.push_back(Event::ManageExtensions))
        .child(rune::icon(&GEAR, ICON).color(ink(0x99)))
        .child(words("Manage extensions", 400., 0xff));
    let close = |ui: &mut Ui| ui.tabs.show_extensions(false);
    let behind = el()
        .key("extensions-behind")
        .absolute(0., 0.)
        .size(tabs.size.0, tabs.size.1)
        .on_press(close)
        .on_secondary_press(move |ui: &mut Ui, _, _| close(ui));
    let panel = solid(place(rune::col(), rect))
        .key(EXTENSIONS_MENU_KEY)
        .padding(MENU_INSET)
        .radius(MENU_RADIUS)
        .continuous_corners()
        .fill(rgba(OVERLAP_GLASS))
        .backdrop_blur(OVERLAP_BLUR)
        .border(1., rgba(BORDER))
        .shadow(10., 40., rgba(0x00000066))
        .transition(
            Transition::offset(0., -TRAVEL)
                .combined(Transition::opacity())
                .springs(SpringPair::new(Spring::new(0.2, 0.), Spring::new(0.14, 0.))),
        )
        .child(row().h(MENU_HEADING).px(MENU_INSET).pb(4.).items_center().child(words(
            "Extensions",
            600.,
            0x99,
        )))
        .child(list)
        .child(
            row()
                .w_full()
                .h(MENU_SEPARATOR)
                .px(MENU_INSET)
                .items_center()
                .child(el().grow(1.).h(1.).fill(ink(0x1f))),
        )
        .child(manage);
    [behind, panel]
}

/// `shown` is how much of the capsule shows, from 0 to 1.
pub(super) fn view(tabs: &Tabs, layout: &Layout, shown: f32) -> Vec<El> {
    let (Some(extensions), Some(capsule)) = (&tabs.extensions, layout.extensions) else {
        return vec![];
    };
    let count = tabs.pinned().count();
    let slot = button_rect(capsule, count);
    let puzzle = place(row(), Rect { x: slot.x - capsule.x, y: slot.y - capsule.y, ..slot })
        .key(PUZZLE_KEY)
        .label("Extensions")
        .help("Extensions")
        .center()
        .radius(BUTTON / 2.)
        .fill(ink(if tabs.extensions_open { 0x24 } else { 0 }))
        .hover_fill(ink(0x24))
        .press_scale(0.92)
        .frame_motion(super::view::LAYOUT)
        .on_press(|ui: &mut Ui| {
            let open = !ui.tabs.extensions_open;
            ui.tabs.show_extensions(open);
        })
        .child(rune::icon(&PUZZLE, ICON).color(ink(0xcc)));
    let buttons = tabs.pinned().enumerate().map(|(index, it)| button(it, capsule, index));
    let away = if layout.beside { (-SIDE_TRAVEL, 0.) } else { (0., -TRAVEL) };
    let bar = solid(place(glass(el(), CAPSULE / 2.), capsule))
        .key(EXTENSIONS_KEY)
        .frame_motion(super::view::LAYOUT)
        .children(buttons)
        .child(puzzle);
    let bar = wave(bar, layout, layout.delay(capsule), away).opacity(shown);
    let menu = tabs.extensions_open.then(|| menu(tabs, extensions, capsule));
    std::iter::once(bar).chain(menu.into_iter().flatten()).collect()
}
