//! What the omnibar and the palette look like: a glass panel over the dimmed window, with a field
//! above a list.

use rune::{
    Color, El, KeyEvent, ScrollSpec, Spring, SpringPair, TextEdit, Transition, Tx, col, el, row,
    text, text_input,
    tok::{TextStyle, type_::BODY},
};

use crate::{
    icons::SEARCH,
    style::{glass_border, ink, rgba, shade, shaded_glass_fill, solid, weigh},
    ui::Ui,
};

pub const DIMMING_KEY: &str = "dimming";
/// The opacity of the black over the page.
pub const DIMMING: f32 = 0.45;

const MAX_WIDTH: f32 = 640.;
const SIDE_MARGIN: f32 = 32.;
/// How far down the window its top is, of the window's height, and the least that comes to.
const TOP_SHARE: f32 = 0.2;
const MIN_TOP: f32 = 72.;
const BOTTOM_MARGIN: f32 = 24.;
pub const CORNER_RADIUS: f32 = 26.;
const RIM: f32 = 6.;
const FIELD_ROW: f32 = 56.;
const FOOTER: f32 = 30.;
/// Of the field's icon, and of the footer.
const INSET: f32 = 18.;
/// Of the list's rows, from its sides, and above the first and below the last.
pub const LIST_INSET: f32 = 6.;
pub const ROW_RADIUS: f32 = 12.;
pub const HEADING: TextStyle = TextStyle { size: 11., line_height: 15., weight: 600., ..BODY };

pub const FIELD: TextStyle = TextStyle { size: 20., line_height: 28., ..BODY };
const HINT: TextStyle = TextStyle { size: 11., line_height: 15., ..BODY };

const COME: Spring = Spring::new(0.15, 0.);
const GO: Spring = Spring::new(0.12, 0.);

pub fn fade() -> Transition {
    Transition::opacity().springs(SpringPair::new(COME, GO))
}

/// Under the panel, which a click here closes.
pub fn dimming((width, height): (f32, f32), radius: f32) -> El {
    el().key(DIMMING_KEY)
        .absolute(0., 0.)
        .size(width, height)
        .radius(radius)
        .fill(shade(DIMMING))
        .transition(fade())
        .on_press(Ui::dismiss)
        .on_secondary_press(|ui: &mut Ui, _, _| ui.dismiss())
}

/// `extra` goes between the field and its icon.
pub fn field_row(
    edit: &TextEdit,
    (key, placeholder): (&'static str, &'static str),
    on_edit: impl Fn(&mut Ui) -> &mut TextEdit + 'static,
    on_key: impl Fn(&mut Ui, &KeyEvent, &mut Tx) -> bool + 'static,
    extra: Option<El>,
) -> El {
    let field = text_input(edit, FIELD)
        .key(key)
        .label(placeholder)
        .single_line()
        .grow(1.)
        .min_w(0.)
        .color(Color::WHITE)
        .caret(rgba(0x6ea8ffff), rgba(0x6ea8ff66))
        .caret_blink(false)
        .placeholder(placeholder, ink(0x66))
        .on_edit(on_edit)
        .on_input_key(on_key);
    row()
        .w_full()
        .h(FIELD_ROW)
        .px(INSET)
        .gap(8.)
        .center_y()
        .child(rune::icon(&SEARCH, 18.).color(ink(0x99)))
        .child(el().size(4., 1.))
        .children(extra)
        .child(field)
}

/// How high the list can be in a window, and how wide its rows are.
pub fn list_room((width, height): (f32, f32)) -> (f32, f32) {
    let around = top(height) + BOTTOM_MARGIN + 2. * RIM + FIELD_ROW + 1. + FOOTER;
    (panel_width(width) - 2. * RIM - 2. * LIST_INSET, (height - around).max(0.))
}

fn panel_width(width: f32) -> f32 {
    MAX_WIDTH.min(width - 2. * SIDE_MARGIN).max(0.)
}

fn top(height: f32) -> f32 {
    (height * TOP_SHARE).round().max(MIN_TOP)
}

pub struct List {
    /// Its rows, each where it goes, below the list's own inset.
    pub rows: Vec<El>,
    pub height: f32,
    /// The key of the row to keep in sight.
    pub reveal: Option<String>,
    pub on_scroll: fn(&mut Ui, f32),
}

impl List {
    fn view(self, key: &str, window: (f32, f32)) -> El {
        let height = if self.height > 0. { self.height + 2. * LIST_INSET } else { 0. };
        let (width, room) = list_room(window);
        // Keyed by the row, so that it mounts, which is what scrolls, for each one that's selected.
        let reveal = self.reveal.map(|row| {
            el().key(format!("{row}-reveal")).absolute(0., 0.).size(0., 0.).on_mount(
                move |_: &mut Ui, tx: &mut Tx| {
                    tx.scroll_into_view(row.clone());
                    tx.instant();
                },
            )
        });
        let on_scroll = self.on_scroll;
        let rows = el().absolute(LIST_INSET, LIST_INSET).size(width, self.height);
        let content = el().key("rows").w_full().h(height).child(rows.children(self.rows));
        let content = content.role("listbox").label("Results");
        col()
            .key(format!("{key}-list"))
            .w_full()
            .h(height.min(room))
            .scroll(ScrollSpec { stick_bottom: false })
            .scroll_edge_fade(LIST_INSET)
            .on_scroll_offset_state(move |ui: &mut Ui, at, _| on_scroll(ui, at.offset[1]))
            .child(content)
            .children(reveal)
    }
}

/// `hints` are what the keys do: ("Open", "\u{21a9}").
pub fn view(
    key: &str,
    window: (f32, f32),
    field_row: El,
    list: List,
    hints: &[(&str, &str)],
) -> El {
    let hints = hints.iter().map(|(action, key)| {
        row()
            .gap(6.)
            .child(text(*action).font(HINT).color(ink(0x99)))
            .child(text(*key).font(weigh(HINT, 500.)).color(ink(0x59)))
    });
    let footer = row().w_full().h(FOOTER).px(INSET).gap(18.).center_y().justify_end();
    let w = panel_width(window.0);
    solid(col().absolute(((window.0 - w) / 2.).round(), top(window.1)).w(w))
        .key(key)
        .padding(RIM)
        .radius(CORNER_RADIUS)
        .continuous_corners()
        .fill(shaded_glass_fill())
        .border(1., glass_border())
        .shadow(12., 48., rgba(0x00000066))
        .transition(fade())
        .child(field_row)
        .child(el().w_full().h(1.).fill(ink(0x1f)))
        .child(list.view(key, window))
        .child(footer.children(hints))
}
