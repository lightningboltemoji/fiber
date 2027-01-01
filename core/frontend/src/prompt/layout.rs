//! Where a prompt's parts go. The buttons are at the end while the text fits in the bubble's row,
//! under it once it's taller, and beside the fields, one to a field if there are as many, or else in
//! a row by the last.

use rune::tok::{TextStyle, type_::BODY};

use super::Content;
use crate::rect::Rect;

/// The circle it opens from, which its icon stays in the middle of.
pub const DIAMETER: f32 = 56.;
pub const RADIUS: f32 = 36.;
/// From its text and buttons to its end, and from it to the window's sides.
const END_INSET: f32 = 16.;
const MARGIN: f32 = 24.;

pub const BUTTON_HEIGHT: f32 = 28.;
const BUTTON_SPACING: f32 = 8.;
pub const BUTTON_PADDING: f32 = 13.;
pub const HINT_SPACING: f32 = 6.;
const FIELD_HEIGHT: f32 = 28.;
const FIELD_SPACING: f32 = 6.;
/// The text is as wide as it needs to be, up to this, unless the buttons under it are wider.
const TEXT_WIDTH: f32 = 300.;
/// Narrower than this beside the buttons, or taller, it has them under it.
const BESIDE_WIDTH: f32 = 160.;
const BESIDE_HEIGHT: f32 = 54.;
const BESIDE_SPACING: f32 = 18.;
const FIELDS_SPACING: f32 = 10.;
const BELOW_SPACING: f32 = 14.;
/// Over and under the text, while the buttons are beside it.
const INSET: f32 = 12.;
/// A taller bubble's first row, with its icon in the middle, and its last, with its buttons.
const ROW: f32 = 2. * RADIUS;

/// It's in the middle of a window up to this tall, and rises with a taller one.
const CENTERED_HEIGHT: f32 = 500.;
const RAISED_HEIGHT: f32 = 700.;
const RAISED: f32 = 0.25;

pub const SMALL: TextStyle = TextStyle { size: 11., line_height: 15., ..BODY };
const REGULAR: TextStyle = TextStyle { size: 12., line_height: 16., ..BODY };
pub const EYEBROW: TextStyle = TextStyle { weight: 500., ..SMALL };
pub const TITLE: TextStyle = TextStyle { size: 13., line_height: 17., weight: 600., ..BODY };
pub const HEADING: TextStyle = TextStyle { weight: 500., ..REGULAR };
pub const BUTTON: TextStyle = TextStyle { size: 13., line_height: 17., weight: 500., ..BODY };
pub const HINT: TextStyle = TextStyle { weight: 500., ..SMALL };

pub const SECTION_SPACING: f32 = 10.;
pub const CHECKBOX: f32 = 14.;
pub const CHECKBOX_SPACING: f32 = 7.;
pub const DOWNLOAD_HEIGHT: f32 = 46.;
pub const DOWNLOAD_SPACING: f32 = 8.;
const MAX_DOWNLOADS: usize = 4;
pub const CHOICE_HEIGHT: f32 = 44.;
pub const CHOICE_SPACING: f32 = 4.;
/// Half of one more shows that there are others.
const MAX_CHOICES: f32 = 4.5;

pub struct Line<'a> {
    pub text: &'a str,
    pub style: TextStyle,
    /// How white it is, of 255.
    pub ink: u32,
}

pub enum Section<'a> {
    /// With so much between them.
    Lines(f32, Vec<Line<'a>>),
    /// How tall the list is, which scrolls if they need more.
    Choices(f32),
    Checkbox(Line<'a>),
    Downloads(f32),
}

/// The text's parts, from the top.
pub fn sections(content: &Content, downloads: usize) -> Vec<Section<'_>> {
    let line = |text, style, ink| Line { text, style, ink };
    let list = || {
        content.list.iter().flat_map(|(text, detail)| {
            [line(text.as_str(), REGULAR, 0x99), line(detail.as_str(), SMALL, 0x66)]
        })
    };
    let mut head = vec![
        line(&content.eyebrow, EYEBROW, 0x99),
        line(&content.title, TITLE, 0xff),
        line(&content.message, REGULAR, 0x99),
    ];
    let mut listed = vec![];
    if content.list_heading.is_empty() {
        head.extend(list());
    } else {
        listed.push(line(&content.list_heading, HEADING, 0xff));
        listed.extend(list());
    }
    let mut sections = vec![];
    for (spacing, mut lines) in [(1., head), (3., listed)] {
        lines.retain(|line| !line.text.is_empty());
        if !lines.is_empty() {
            sections.push(Section::Lines(spacing, lines));
        }
    }
    if !content.choices.is_empty() {
        let rows = (content.choices.len() as f32).min(MAX_CHOICES);
        let gaps = (rows.ceil() - 1.) * CHOICE_SPACING;
        sections.push(Section::Choices(rows * CHOICE_HEIGHT + gaps));
    }
    if !content.checkbox.is_empty() {
        sections.push(Section::Checkbox(line(&content.checkbox, REGULAR, 0x99)));
    }
    if content.lists_downloads && downloads > 0 {
        let rows = downloads.min(MAX_DOWNLOADS) as f32;
        let height = rows * (DOWNLOAD_HEIGHT + DOWNLOAD_SPACING) - DOWNLOAD_SPACING;
        sections.push(Section::Downloads(height));
    }
    sections
}

fn measure(text: &str, style: TextStyle, width: Option<f32>) -> (f32, f32) {
    let (width, height) = rune::text::measure(text, &[], style, width);
    (width.ceil() + 1., height.ceil())
}

fn text_size(sections: &[Section], width: f32) -> (f32, f32) {
    let sizes = sections.iter().map(|section| match section {
        Section::Lines(spacing, lines) => {
            let sizes = lines.iter().map(|line| measure(line.text, line.style, Some(width)));
            let (widest, height) =
                sizes.fold((0_f32, 0.), |(widest, sum), (w, h)| (widest.max(w), sum + h));
            (widest, height + spacing * (lines.len() - 1) as f32)
        }
        Section::Checkbox(line) => {
            let beside = CHECKBOX + CHECKBOX_SPACING;
            let (w, h) = measure(line.text, line.style, Some(width - beside));
            (w + beside, h.max(CHECKBOX))
        }
        Section::Choices(height) | Section::Downloads(height) => (width, *height),
    });
    let (widest, height) =
        sizes.fold((0_f32, 0.), |(widest, sum), (w, h)| (widest.max(w), sum + h));
    let spacing = SECTION_SPACING * sections.len().saturating_sub(1) as f32;
    (widest.min(width), height + spacing)
}

/// The key that presses a button, once the prompt has the keyboard.
pub fn hint(role: super::Role) -> Option<&'static str> {
    match role {
        super::Role::Default => Some("↵"),
        super::Role::Cancel => Some("esc"),
        _ => None,
    }
}

#[derive(Default)]
pub struct Layout {
    /// In the window.
    pub circle: Rect,
    pub open: Rect,
    /// In the bubble, as is the rest.
    pub icon: Rect,
    pub text: Rect,
    /// How tall the text is, which scrolls if it's more than there's room for.
    pub text_height: f32,
    pub fields: Vec<Rect>,
    pub buttons: Vec<Rect>,
}

impl Layout {
    pub fn new(content: &Content, downloads: usize, hints: bool, window: (f32, f32)) -> Self {
        let sections = sections(content, downloads);
        let widths = content.buttons.iter().map(|button| {
            let hint = hint(button.role).filter(|_| hints);
            let hint = hint.map_or(0., |hint| HINT_SPACING + measure(hint, HINT, None).0);
            measure(&button.title, BUTTON, None).0 + hint + 2. * BUTTON_PADDING
        });
        let widths = widths.collect::<Vec<_>>();
        let room = ((window.0 - 2. * MARGIN).max(DIAMETER) - DIAMETER - END_INSET).max(0.);
        let tallest = (window.1 - 2. * MARGIN).max(DIAMETER);
        let mut this = Self::default();
        let (width, height) = if content.fields.is_empty() {
            this.arrange(&sections, &widths, room, tallest)
        } else {
            this.arrange_fields(&sections, &widths, content.fields.len(), room, tallest)
        };
        for rect in std::iter::once(&mut this.text).chain(&mut this.fields).chain(&mut this.buttons)
        {
            rect.x += DIAMETER;
        }
        let row = height.clamp(DIAMETER, ROW);
        this.icon = Rect { x: 0., y: (row - DIAMETER) / 2., w: DIAMETER, h: DIAMETER };

        let (width, height) = (DIAMETER + width + END_INSET, height.max(DIAMETER));
        let rise = (window.1 - CENTERED_HEIGHT) / (RAISED_HEIGHT - CENTERED_HEIGHT);
        let position = 0.5 + (RAISED - 0.5) * rise.clamp(0., 1.);
        let lowest = window.1 - MARGIN - height / 2.;
        let middle = (window.1 * position).min(lowest).max(MARGIN + height / 2.);
        let centered = |w: f32, h: f32| Rect {
            x: ((window.0 - w) / 2.).round(),
            y: (middle - h / 2.).round(),
            w,
            h,
        };
        this.open = centered(width, height);
        this.circle = centered(DIAMETER, DIAMETER);
        this
    }

    /// A row of buttons that ends at `right`.
    fn place_row(&mut self, widths: &[f32], right: f32, y: f32) {
        let mut x = right - row_width(widths);
        for width in widths {
            self.buttons.push(Rect { x, y, w: *width, h: BUTTON_HEIGHT });
            x += width + BUTTON_SPACING;
        }
    }

    /// The buttons under what ends at `y`, at the end.
    fn place_below(&mut self, widths: &[f32], width: f32, y: f32) -> (f32, f32) {
        let width = width.max(row_width(widths));
        self.place_row(widths, width, y + BELOW_SPACING);
        (width, y + BELOW_SPACING + BUTTON_HEIGHT + last_inset(BUTTON_HEIGHT))
    }

    fn arrange(
        &mut self,
        sections: &[Section],
        widths: &[f32],
        room: f32,
        tallest: f32,
    ) -> (f32, f32) {
        let row = row_width(widths);
        let spacing = if widths.is_empty() { 0. } else { BESIDE_SPACING };
        let beside = TEXT_WIDTH.min(room - row - spacing);
        if beside >= BESIDE_WIDTH {
            let (w, h) = text_size(sections, beside);
            if h <= BESIDE_HEIGHT {
                let height = (h + 2. * INSET).max(DIAMETER);
                (self.text, self.text_height) = (Rect { x: 0., y: (height - h) / 2., w, h }, h);
                let width = w + spacing + row;
                self.place_row(widths, width, (height - BUTTON_HEIGHT) / 2.);
                return (width, height);
            }
        }
        // Under buttons wider than the text, it can be as wide.
        let (w, h) = text_size(sections, TEXT_WIDTH.max(row).min(room));
        let top = last_inset(BUTTON_HEIGHT);
        let below = BELOW_SPACING + BUTTON_HEIGHT + last_inset(BUTTON_HEIGHT);
        self.text_height = h;
        self.text = Rect { x: 0., y: top, w, h: h.min((tallest - top - below).max(0.)) };
        self.place_below(widths, w, self.text.bottom())
    }

    fn arrange_fields(
        &mut self,
        sections: &[Section],
        widths: &[f32],
        count: usize,
        room: f32,
        tallest: f32,
    ) -> (f32, f32) {
        let stacks = count > 1 && widths.len() == count;
        let widest = widths.iter().copied().fold(0., f32::max);
        let buttons = if stacks { widest } else { row_width(widths) };
        let beside = TEXT_WIDTH.min(room - buttons - BESIDE_SPACING);
        let is_beside = beside >= BESIDE_WIDTH;
        let width = if is_beside { beside } else { TEXT_WIDTH.min(room) };

        let (_, h) = text_size(sections, width);
        let top = last_inset(if is_beside { FIELD_HEIGHT } else { BUTTON_HEIGHT });
        let step = FIELD_HEIGHT + FIELD_SPACING;
        let fields = count as f32 * step - FIELD_SPACING;
        let below = if is_beside { 0. } else { BELOW_SPACING + BUTTON_HEIGHT };
        let rest = top + FIELDS_SPACING + fields + below + last_inset(FIELD_HEIGHT);
        self.text_height = h;
        self.text = Rect { x: 0., y: top, w: width, h: h.min((tallest - rest).max(0.)) };
        let y = self.text.bottom() + FIELDS_SPACING;
        let field = |row| Rect { x: 0., y: y + row as f32 * step, w: width, h: FIELD_HEIGHT };
        self.fields = (0..count).map(field).collect();
        if !is_beside {
            return self.place_below(widths, width, y + fields);
        }
        let x = width + BESIDE_SPACING;
        if stacks {
            let place = |row| Rect { x, w: widest, h: BUTTON_HEIGHT, ..field(row) };
            self.buttons = (0..count).map(place).collect();
        } else {
            self.place_row(widths, x + buttons, field(count - 1).y);
        }
        (x + buttons, y + fields + last_inset(FIELD_HEIGHT))
    }
}

fn row_width(widths: &[f32]) -> f32 {
    let spacing = BUTTON_SPACING * widths.len().saturating_sub(1) as f32;
    widths.iter().sum::<f32>() + spacing
}

/// Under a last row this tall, which is in the middle of the bubble's.
fn last_inset(height: f32) -> f32 {
    (ROW - height) / 2.
}
