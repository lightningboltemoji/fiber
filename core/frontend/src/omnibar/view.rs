use rune::{
    Color, El, Icon, Span, SurfaceFit, el, rich, row, text,
    tok::{TextStyle, type_::BODY},
};

use super::{Event, Omnibar, Part, PartsPlace, RichText, Suggestion, parts};
use crate::{
    accessibility::{Selected, joined, option},
    icons::{CLOCK, CLOSE, EQUALS, GEAR, GLOBE, INFO, PUZZLE, SEARCH, STAR, TREND},
    panel::{self, HEADING, List, ROW_RADIUS},
    style::{ink, selection_fill, weigh},
    ui::Ui,
};

pub const KEY: &str = "panel";
pub const FIELD_KEY: &str = "field";

const ROW: f32 = 38.;
const HEADER: f32 = 26.;
const PILL: f32 = 24.;
const REMOVE: f32 = 20.;

const CHIP: TextStyle = TextStyle { size: 15., line_height: 20., weight: 500., ..BODY };
const CONTENTS: TextStyle = TextStyle { size: 14., line_height: 20., ..BODY };
const DETAIL: TextStyle = TextStyle { size: 13., line_height: 20., ..BODY };
const SMALL: TextStyle = TextStyle { size: 11., line_height: 15., ..BODY };

pub fn row_key(index: usize) -> String {
    format!("row-{index}")
}

pub fn part_key(index: usize, part: Part) -> String {
    format!("row-{index}-{part:?}")
}

impl RichText {
    fn view(&self, font: TextStyle, color: Color, shows_dim: bool) -> El {
        let spans = self.runs.iter().map(|run| Span {
            color: (run.is_dim && shows_dim).then(|| ink(0x59)),
            weight: run.is_match.then_some(600.),
            ..Span::new(run.range.start, run.range.end)
        });
        rich(self.text.as_str(), spans.collect()).font(font).color(color)
    }
}

fn icon(suggestion: &Suggestion, color: Color) -> El {
    if let Some(favicon) = &suggestion.favicon {
        return el().size(16., 16.).pixels_fit(favicon, SurfaceFit::Fit);
    }
    // `SuggestionKind` in omnibox_ui.h.
    let glyph: &'static Icon = match suggestion.kind {
        1 => &STAR,
        2 => &SEARCH,
        3 => &CLOCK,
        4 => &TREND,
        5 => &EQUALS,
        6 => &PUZZLE,
        7 => &GEAR,
        8 => &INFO,
        _ => &GLOBE,
    };
    rune::icon(glyph, 16.).color(color)
}

/// A button on a row for one of its parts, which fills in as Tab selects it.
fn pill(index: usize, part: Part, title: &str, key: Option<&'static str>, is_selected: bool) -> El {
    row()
        .key(part_key(index, part))
        .label(title)
        .h(PILL)
        .px(10.)
        .gap(6.)
        .center_y()
        .radius(PILL / 2.)
        .border(1., ink(if is_selected { 0 } else { 0x2e }))
        .fill(if is_selected { selection_fill() } else { Color::TRANSPARENT })
        .hover_fill(if is_selected { selection_fill() } else { ink(0x1f) })
        .on_press(move |ui: &mut Ui| ui.omnibar.events.push_back(Event::OpenAt(index, part)))
        .child(text(title).font(weigh(SMALL, 500.)).color(ink(0xd9)))
        .children(key.map(|key| text(key).font(SMALL).color(ink(0x80))))
}

fn suggestion_row(omnibar: &Omnibar, index: usize, suggestion: &Suggestion) -> El {
    const MESSAGE: i32 = 8;
    let part = omnibar.selected.filter(|(at, _)| *at == index).map(|(_, part)| part);
    let is_message = suggestion.kind == MESSAGE;
    let is_selected = part == Some(Part::Row) && !is_message;
    let is_near = part.is_some() || omnibar.hovered == Some(index);
    let color = if is_message { ink(0x99) } else { Color::WHITE };
    let faint = ink(if is_selected { 0xbf } else { 0x99 });

    let contents = suggestion.contents.view(CONTENTS, color, !is_selected);
    let detail = (!suggestion.detail.text.is_empty()).then(|| {
        let dash = (!suggestion.contents.text.is_empty())
            .then(|| text("\u{2014}").font(DETAIL).color(ink(0x4d)));
        let detail = suggestion.detail.view(DETAIL, faint, !is_selected).max_lines(1).truncate();
        row().grow(1.).min_w(0.).clip_x().gap(8.).children(dash).child(detail.min_w(0.))
    });
    let keyword = (!suggestion.keyword.is_empty()).then(|| {
        let is_on = part == Some(Part::Keyword);
        pill(index, Part::Keyword, &suggestion.keyword, Some("\u{21e5}"), is_on)
    });
    let actions = suggestion.actions.iter().enumerate().map(|(action, title)| {
        let action = Part::Action(action);
        pill(index, action, title, None, part == Some(action))
    });
    // Where it's relevant, so that it isn't on every row of the history.
    let remove = (suggestion.is_removable && is_near).then(|| {
        let is_on = part == Some(Part::Remove);
        row()
            .key(part_key(index, Part::Remove))
            .label("Remove suggestion")
            .help("Remove suggestion")
            .size(REMOVE, REMOVE)
            .center()
            .radius(REMOVE / 2.)
            .fill(if is_on { selection_fill() } else { Color::TRANSPARENT })
            .hover_fill(ink(0x24))
            .on_press(move |ui: &mut Ui| ui.omnibar.events.push_back(Event::Remove(index)))
            .child(rune::icon(&CLOSE, 9.).color(faint))
    });
    let view = match part {
        // What Enter does.
        Some(Part::Keyword) => option(row(), &*suggestion.keyword, Selected::WithKeys),
        Some(Part::Action(at)) => option(row(), &*suggestion.actions[at], Selected::WithKeys),
        Some(Part::Remove) => option(row(), "Remove suggestion", Selected::WithKeys),
        _ if is_message => row(),
        _ => {
            let selected = match part {
                None => Selected::No,
                // What's typed selects it.
                Some(_) if index == 0 => Selected::Yes,
                Some(_) => Selected::WithKeys,
            };
            let name = joined(&[&suggestion.contents.text, &suggestion.detail.text]);
            option(row(), name, selected)
        }
    };
    let view = view
        .key(row_key(index))
        .center_y()
        .pl(12.)
        .pr(9.)
        .gap(8.)
        .radius(ROW_RADIUS)
        .continuous_corners()
        .on_hover_change(move |ui: &mut Ui, on, _| {
            if on {
                ui.omnibar.hovered = Some(index);
            } else if ui.omnibar.hovered == Some(index) {
                ui.omnibar.hovered = None;
            }
        })
        .fill(match () {
            _ if is_selected => selection_fill(),
            _ if part.is_some() => ink(0x12),
            _ => Color::TRANSPARENT,
        })
        .child(icon(suggestion, faint))
        .child(el().size(4., 1.))
        .child(contents.max_lines(1).truncate().min_w(0.).max_w_frac(0.7))
        .child(detail.unwrap_or_else(|| el().grow(1.)))
        .children(keyword)
        .children(actions)
        .children(remove);
    if is_message {
        return view;
    }
    let view = if is_selected { view } else { view.hover_fill(ink(0x12)) };
    view.on_press(move |ui: &mut Ui| {
        ui.omnibar.events.push_back(Event::OpenAt(index, Part::Row));
    })
}

fn list(omnibar: &Omnibar, window: (f32, f32)) -> List {
    let (width, _) = panel::list_room(window);
    let mut rows = vec![];
    let mut top = 0.;
    let shown = omnibar.suggestions.iter().enumerate().filter(|(_, it)| !it.hidden);
    for (index, suggestion) in shown {
        if !suggestion.header.is_empty() {
            let words = text(suggestion.header.as_str()).font(HEADING).color(ink(0x99));
            rows.push(row().absolute(12., top).h(HEADER).center_y().child(words));
            top += HEADER;
        }
        rows.push(suggestion_row(omnibar, index, suggestion).absolute(0., top).size(width, ROW));
        top += ROW;
    }
    List {
        rows,
        height: top,
        reveal: omnibar.selected.map(|(index, _)| row_key(index)),
        on_scroll: |_, _| (),
    }
}

pub fn number_key(number: usize) -> String {
    format!("part-{number}")
}

pub fn text_width(text: &str) -> f32 {
    rune::text::measure(text, &[], panel::FIELD, None).0
}

/// The numbers of the URL's parts, each under its part between lines that span it.
pub fn numbers(omnibar: &Omnibar) -> Vec<El> {
    /// Between a number and its lines, which would be specks if they were any shorter.
    const GAP: f32 = 3.;
    const SHORTEST: f32 = 3.;
    const HEIGHT: f32 = 14.;
    let Some(PartsPlace { text_x, field: [x, y, w, h] }) = omnibar.parts.filter(|_| omnibar.open)
    else {
        return vec![];
    };
    let text = &omnibar.field.text;
    let number = |(index, part): (usize, std::ops::Range<usize>)| {
        let from = (text_x + text_width(&text[..part.start])).max(x);
        let to = (text_x + text_width(&text[..part.end])).min(x + w);
        let digit = (index + 1).to_string();
        let digit_width = rune::text::measure(&digit, &[], HEADING, None).0;
        let side = (to - from - digit_width) / 2. - GAP;
        let line = || el().size(side.max(0.), 1.).fill(ink(0x1a));
        let lines = side >= SHORTEST;
        let view = row()
            .key(number_key(index + 1))
            .absolute((from + to) / 2. - (digit_width / 2. + GAP + side.max(0.)), y + h - 1.)
            .h(HEIGHT)
            .center_y()
            .gap(GAP)
            .transition(panel::fade())
            .children(lines.then(line))
            .child(rune::text(digit).font(HEADING).color(ink(0x99)))
            .children(lines.then(line));
        (from < to).then_some(view)
    };
    parts::numbered(text).into_iter().enumerate().filter_map(number).collect()
}

pub fn view(omnibar: &Omnibar, window: (f32, f32)) -> Option<El> {
    if !omnibar.open {
        return None;
    }
    let chip = (!omnibar.keyword.is_empty()).then(|| {
        let words = text(omnibar.keyword.as_str()).font(CHIP).color(Color::WHITE);
        row().h(28.).px(9.).center_y().radius(8.).fill(selection_fill()).child(words)
    });
    let field_row = panel::field_row(
        &omnibar.field,
        (FIELD_KEY, "Search or enter address"),
        |ui: &mut Ui| &mut ui.omnibar.field,
        |ui: &mut Ui, event, tx| ui.omnibar.key(event, tx),
        chip,
    );
    let new_tab = if cfg!(target_os = "macos") { "\u{2325}\u{21a9}" } else { "Alt \u{21a9}" };
    let hints = [("Open", "\u{21a9}"), ("New Tab", new_tab), ("Close", "esc")];
    Some(panel::view(KEY, window, field_row, list(omnibar, window), &hints))
}
