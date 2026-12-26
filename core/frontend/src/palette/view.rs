use std::ops::Range;

use rune::{
    Color, El, Icon, Span, el, rich, row, text,
    tok::{TextStyle, type_::BODY},
};

use super::{Command, Item, ItemKind, Palette, index::Kind};
use crate::{
    accessibility::{Selected, joined, option},
    icons::{
        BOOK, CLOCK, DOWN, GEAR, INCOGNITO, KEYBOARD, PLUS, PRINTER, PROFILES, PUZZLE, SEARCH,
        TRASH, WINDOW,
    },
    panel::{self, HEADING, LIST_INSET, List, ROW_RADIUS},
    style::{accent, ink, selection_fill, weigh},
    tabs,
    ui::Ui,
};

pub const FIELD_KEY: &str = "palette-field";
pub const KEY: &str = "palette";

const TAB_ROW: f32 = 50.;
const PAGE_ROW: f32 = 72.;
const COMMAND_ROW: f32 = 40.;
const HEADING_ROW: f32 = 28.;
const MESSAGE_ROW: f32 = 40.;
const ICON: f32 = 20.;
const BADGE: f32 = 12.;
/// Of a row's text, after its icon.
const TEXT_X: f32 = 12. + ICON + 12.;
const TITLE_HEIGHT: f32 = 18.;

const TITLE: TextStyle = TextStyle { size: 14., line_height: TITLE_HEIGHT, ..BODY };
const DETAIL: TextStyle = TextStyle { size: 12., line_height: 16., ..BODY };
const SNIPPET: TextStyle = TextStyle { size: 13., line_height: 18., ..BODY };

pub fn row_key(index: usize) -> String {
    format!("palette-row-{index}")
}

pub fn view(palette: &Palette, window: (f32, f32)) -> Option<El> {
    if !palette.open {
        return None;
    }
    let field_row = panel::field_row(
        &palette.field,
        (FIELD_KEY, "Search tabs and commands"),
        |ui: &mut Ui| &mut ui.palette.field,
        |ui: &mut Ui, event, _| ui.palette.key(event),
        None,
    );
    let action = palette.action();
    let hints: Vec<_> = action
        .iter()
        .map(|action| (action.as_str(), "\u{21a9}"))
        .chain([("Close", "esc")])
        .collect();
    Some(panel::view(KEY, window, field_row, list(palette, window), &hints))
}

fn height(kind: &ItemKind) -> f32 {
    match kind {
        ItemKind::Tab(_) | ItemKind::Restorable(..) => TAB_ROW,
        ItemKind::PageText(_) => PAGE_ROW,
        ItemKind::Command(_) => COMMAND_ROW,
    }
}

fn list(palette: &Palette, window: (f32, f32)) -> List {
    let (width, room) = panel::list_room(window);
    // Rows out of sight aren't built, but for the selected one, which the list scrolls to.
    let in_sight = palette.scroll - room / 2.0..palette.scroll + room * 1.5;
    let mut rows = vec![];
    let mut top = 0.;
    for (index, item) in palette.items.iter().enumerate() {
        if index == palette.names.len() {
            let words = text("Found in pages").font(HEADING).color(ink(0x99));
            let heading = row().absolute(12., top).h(HEADING_ROW).center_y();
            rows.push(heading.key("palette-heading").child(words));
            top += HEADING_ROW;
        }
        let height = height(&item.kind);
        if index == palette.selected || (top < in_sight.end && top + height > in_sight.start) {
            rows.push(item_row(palette, index, item, (width, height)).absolute(0., top));
        }
        top += height;
    }
    if palette.finds_nothing() {
        let words = text("No tabs or commands match").font(SNIPPET).color(ink(0x99));
        rows.push(row().absolute(12., 0.).h(MESSAGE_ROW).center_y().child(words));
        top = MESSAGE_ROW;
    }
    List {
        rows,
        height: top,
        reveal: (!palette.items.is_empty()).then(|| row_key(palette.selected)),
        on_scroll: |ui, offset| ui.palette.scroll = offset - LIST_INSET,
    }
}

/// With what matched heavier, and in `matched`.
fn styled(
    (words, ranges): &(String, Vec<Range<usize>>),
    font: TextStyle,
    color: Color,
    matched: Color,
) -> El {
    let spans = ranges.iter().map(|range| Span {
        color: Some(matched),
        weight: Some(600.),
        ..Span::new(range.start, range.end)
    });
    rich(words.as_str(), spans.collect()).font(font).color(color)
}

fn item_row(palette: &Palette, index: usize, item: &Item, (width, height): (f32, f32)) -> El {
    let is_selected = palette.selected == index;
    let faint = ink(if is_selected { 0xbf } else { 0x99 });
    let is_command = matches!(item.kind, ItemKind::Command(_));
    let is_page_text = matches!(item.kind, ItemKind::PageText(_));

    // A command's one line is centered; the rest start from the top.
    let title_y = if is_command { ((height - TITLE_HEIGHT) / 2.).round() } else { 8. };
    let title = styled(&item.title, TITLE, Color::WHITE, Color::WHITE);
    // Its URL beside its title, to leave room for the snippet.
    let url = is_page_text.then(|| {
        let dot = text("\u{b7}").font(DETAIL).color(ink(0x4d));
        let url = styled(&item.subtitle, DETAIL, faint, faint).max_lines(1).truncate().min_w(0.);
        row().min_w(0.).grow(1.).center_y().gap(8.).child(dot).child(url)
    });
    let accessory = (!item.accessory.is_empty()).then(|| {
        let font = weigh(DETAIL, if is_command { 500. } else { 400. });
        let color = if is_selected { faint } else { ink(0x59) };
        text(item.accessory.as_str()).font(font).color(color)
    });
    let first_line = row()
        .absolute(TEXT_X, title_y)
        .size(width - TEXT_X - 12., TITLE_HEIGHT)
        .center_y()
        .gap(8.)
        .child(title.max_lines(1).truncate().min_w(0.))
        .child(url.unwrap_or_else(|| el().grow(1.)))
        .children(accessory);
    let below = |y: f32, height: f32| {
        el().absolute(TEXT_X, title_y + TITLE_HEIGHT + y).size(width - TEXT_X - 12., height)
    };
    let second = if is_page_text {
        let words = styled(&item.snippet, SNIPPET, faint, Color::WHITE);
        Some(below(2., 36.).child(words.wrap().max_lines(2)))
    } else {
        let words = styled(&item.subtitle, DETAIL, faint, faint);
        (!item.subtitle.0.is_empty()).then(|| below(1., 16.).child(words.max_lines(1).truncate()))
    };

    let icon_y = match item.kind {
        ItemKind::Tab(_) | ItemKind::Restorable(..) => ((height - ICON) / 2.).round(),
        _ => title_y + ((TITLE_HEIGHT - ICON) / 2.).round(),
    };
    let selected = match (is_selected, palette.has_moved) {
        (false, _) => Selected::No,
        (true, false) => Selected::Yes,
        (true, true) => Selected::WithKeys,
    };
    let name = joined(&[&item.title.0, &item.subtitle.0, &item.accessory]);
    let view = option(el(), name, selected)
        .key(row_key(index))
        .size(width, height)
        .radius(ROW_RADIUS)
        .continuous_corners()
        .fill(if is_selected { selection_fill() } else { Color::TRANSPARENT })
        .on_press(move |ui: &mut Ui| ui.palette.open_item(index))
        .child(icon(palette, item, is_selected).absolute(12., icon_y))
        .child(first_line)
        .children(second);
    if is_selected { view } else { view.hover_fill(ink(0x12)) }
}

/// A tab's favicon, with a magnifying glass if it was found by its page's text, or a symbol on a
/// tile.
fn icon(palette: &Palette, item: &Item, is_selected: bool) -> El {
    let faint = if is_selected { Color::WHITE } else { ink(0x99) };
    let tile = |icon: &'static Icon| {
        row()
            .size(ICON, ICON)
            .center()
            .radius(6.)
            .fill(ink(if is_selected { 0x33 } else { 0x14 }))
            .child(rune::icon(icon, 13.).color(faint))
    };
    let favicon = || tabs::favicon(item.favicon.as_ref(), &item.origin, false);
    match &item.kind {
        ItemKind::Tab(_) => row().size(ICON, ICON).center().child(favicon()),
        ItemKind::PageText(_) => {
            // Up and left of the center, out of the badge's way.
            let badge = row()
                .absolute(ICON - BADGE + 2., ICON - BADGE + 2.)
                .size(BADGE, BADGE)
                .center()
                .radius(BADGE / 2.)
                .fill(if is_selected { Color::WHITE } else { accent(0xff) })
                .child(rune::icon(&SEARCH, 8.).color(if is_selected {
                    accent(0xff)
                } else {
                    Color::WHITE
                }));
            el().size(ICON, ICON).child(el().absolute(0., 0.).child(favicon())).child(badge)
        }
        ItemKind::Command(command) => tile(match command {
            Command::NewTab => &PLUS,
            Command::Print => &PRINTER,
            Command::KeyPassthrough => &KEYBOARD,
            Command::NewWindow => &WINDOW,
            Command::NewIncognitoWindow => &INCOGNITO,
            Command::SavePage | Command::Downloads => &DOWN,
            Command::History => &CLOCK,
            Command::Bookmarks => &BOOK,
            Command::Extensions => &PUZZLE,
            Command::DeleteData => &TRASH,
            Command::SwitchProfile => &PROFILES,
            Command::Settings => &GEAR,
        }),
        ItemKind::Restorable(id, _) => {
            let is_window = palette.index.as_ref().is_some_and(|index| {
                let index = index.borrow();
                let kind = |listed: &super::Listed<super::Restorable>| {
                    listed.it.id == *id && listed.it.kind == Kind::ClosedWindow
                };
                index.restorables.iter().any(kind)
            });
            tile(if is_window { &WINDOW } else { &CLOCK })
        }
    }
}
