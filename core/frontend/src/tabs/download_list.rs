//! Draws the downloads: a capsule at the right of the row under the panel, which grows into the
//! list of them, over the tabs, and stays as its footer.

use std::f32::consts::{FRAC_PI_2, TAU};

use rune::{
    Color, Drag, El, Icon, LineCap, LoopSpec, Path, ScrollSpec, Shape, Spring, SpringPair,
    SurfaceFit, Transition, Tx, canvas, col, el, row, text,
    tok::{TextStyle, type_::BODY},
};

use super::{
    Event, Tabs,
    downloads::{Action, Download, Indicator, Status, Summary},
    layout::{
        CAPSULE, DOWNLOAD_ROW, DOWNLOAD_STEP, LIST_INSET, Layout, PANEL_RADIUS, downloads_height,
    },
    view::{TITLE, TRAVEL, wave},
};
use crate::{
    accessibility::joined,
    icons::{AGAIN, CHECK, CLOSE, DOWN, FOLDER, PAUSE, PLAY, WARNING},
    menu,
    rect::Rect,
    style::{
        BORDER, OVERLAP_BLUR, OVERLAP_GLASS, accent, glass_border, ink, place, rgba,
        shaded_glass_fill, solid, weigh,
    },
    ui::Ui,
};

const GROW: Spring = Spring::new(0.42, 0.22);
const SHRINK: Spring = Spring::new(0.3, 0.);
const PROGRESS: Spring = Spring::new(0.4, 0.);
const SUBTITLE: TextStyle = TextStyle { size: 11., line_height: 14., ..BODY };
const BADGE: TextStyle = TextStyle { size: 8., line_height: 10., weight: 700., ..BODY };

/// The capsule's, from its ends and between its title and what's after that.
const TITLE_INSET: f32 = 14.;
const INDICATOR: f32 = 22.;
const INDICATOR_INSET: f32 = 9.;
const SPACING: f32 = 8.;
/// Around the summary's highlight.
const RIM: f32 = 3.;
/// Between the left edges of the icons fanned out.
const FAN_STEP: f32 = 11.;
const ICON: f32 = 32.;
const BUTTON: f32 = 24.;
const BAR: f32 = 4.;

const GREEN: u32 = 0x34c759ff;
const ORANGE: u32 = 0xff9f0aff;
const RED: u32 = 0xff453aff;

pub const DOWNLOADS_KEY: &str = "downloads";
pub const SUMMARY_KEY: &str = "downloads-summary";
pub const SHOW_ALL_KEY: &str = "downloads-all";
pub const CLEAR_KEY: &str = "downloads-clear";

pub fn download_key(id: &str) -> String {
    format!("download-{id}")
}

/// One of a row's buttons.
pub fn download_button_key(id: &str, action: Action) -> String {
    format!("download-{id}-{action:?}")
}

pub fn downloads_radius(tabs: &Tabs) -> f32 {
    if tabs.downloads_open { PANEL_RADIUS } else { CAPSULE / 2. }
}

fn indicator_width(indicator: Indicator) -> f32 {
    match indicator {
        Indicator::Files(count) => INDICATOR + count.saturating_sub(1) as f32 * FAN_STEP,
        _ => INDICATOR,
    }
}

pub(super) fn capsule_width(summary: &Summary) -> f32 {
    let title = rune::text::measure(&summary.title, &[], weigh(TITLE, 500.), None).0.ceil() + 1.;
    TITLE_INSET + title + SPACING + indicator_width(summary.indicator) + INDICATOR_INSET
}

pub(super) fn view(tabs: &Tabs, layout: &Layout) -> Vec<El> {
    let (Some(capsule), Some(summary)) = (layout.downloads, tabs.downloads_summary()) else {
        return vec![];
    };
    let open = tabs.downloads_open;
    let list = layout.downloads_list(capsule, tabs.downloads.len());
    let rect = if open { list } else { capsule };
    let motion = if open { GROW } else { SHRINK };
    let radius = downloads_radius(tabs);

    let behind = open.then(|| {
        el().key("downloads-behind")
            .absolute(0., 0.)
            .size(tabs.size.0, tabs.size.1)
            .fill(rgba(0x00000033))
            .transition(Transition::opacity().springs(SpringPair::new(GROW, SHRINK)))
            .on_press(|ui: &mut Ui| ui.tabs.show_downloads(false))
            .on_secondary_press(|ui: &mut Ui, _, _| ui.tabs.show_downloads(false))
    });
    // It keeps its place in the window as the glass grows to it.
    let rows = open.then(|| {
        let from = Transition::offset(list.x - capsule.x, list.y - capsule.y);
        let come = from.combined(Transition::opacity());
        rows_view(tabs, Rect { x: 0., y: 0., h: list.h - CAPSULE, ..list }).transition(
            Transition::asymmetric(come, Transition::opacity())
                .springs(SpringPair::new(GROW, Spring::new(0.12, 0.))),
        )
    });
    let mut glass = solid(place(el(), rect))
        .key(DOWNLOADS_KEY)
        .motion(motion)
        .radius(radius)
        .continuous_corners()
        .fill(if open { rgba(OVERLAP_GLASS) } else { shaded_glass_fill() })
        .border(1., if open { rgba(BORDER) } else { glass_border() })
        .clip_rounded(radius)
        .children(rows)
        .child(footer(tabs, &summary, rect));
    if open {
        glass = glass.backdrop_blur(OVERLAP_BLUR);
    }
    let glass = wave(glass, layout, layout.delay(capsule), (0., TRAVEL));
    behind.into_iter().chain([shadow(rect, open), glass]).collect()
}

/// Apart from the glass, which clips what's in it.
fn shadow(rect: Rect, open: bool) -> El {
    place(el(), rect)
        .key("downloads-shadow")
        .motion(if open { GROW } else { SHRINK })
        .radius(PANEL_RADIUS)
        .shadow(12., 48., rgba(if open { 0x00000080 } else { 0 }))
}

/// The capsule's summary, and the list's buttons.
fn footer(tabs: &Tabs, summary: &Summary, rect: Rect) -> El {
    let button = |key: &'static str, label: &'static str| {
        row()
            .key(key)
            .h(28.)
            .px(10.)
            .center_y()
            .radius(14.)
            .hover_fill(ink(0x1a))
            .transition(Transition::opacity())
            .child(text(label).font(weigh(TITLE, 500.)).color(ink(0xa6)))
    };
    let can_clear = tabs.downloads.iter().any(|download| !download.is_active());
    let buttons = tabs.downloads_open.then(|| {
        let all = button(SHOW_ALL_KEY, "Show all")
            .on_press(|ui: &mut Ui| ui.tabs.events.push_back(Event::ShowDownloads));
        let clear = can_clear.then(|| {
            button(CLEAR_KEY, "Clear")
                .on_press(|ui: &mut Ui| ui.tabs.events.push_back(Event::ClearDownloads))
        });
        row().key("downloads-buttons").gap(2.).child(all).children(clear)
    });
    let title = text(summary.title.as_str()).font(weigh(TITLE, 500.)).color(Color::WHITE);
    let summary = row()
        .key(SUMMARY_KEY)
        .label(joined(&["Downloads", &summary.title]))
        .h(CAPSULE - 2. * RIM)
        .pl(TITLE_INSET - RIM)
        .pr(INDICATOR_INSET - RIM)
        .gap(SPACING)
        .center_y()
        .radius(CAPSULE / 2. - RIM)
        .hover_fill(ink(0x14))
        .on_press(|ui: &mut Ui| {
            let open = !ui.tabs.downloads_open;
            ui.tabs.show_downloads(open);
        })
        .child(title)
        .child(indicator_view(tabs, summary.indicator));
    row()
        .key("downloads-footer")
        .absolute(0., rect.h - CAPSULE)
        .size(rect.w, CAPSULE)
        .center_y()
        .pl(if tabs.downloads_open { 8. } else { 0. })
        .pr(RIM)
        .children(buttons)
        .child(el().grow(1.))
        .child(summary)
}

fn indicator_view(tabs: &Tabs, indicator: Indicator) -> El {
    let (progress, icon, color, tint) = match indicator {
        Indicator::Review => return rune::icon(&WARNING, INDICATOR - 4.).color(rgba(ORANGE)),
        Indicator::Files(count) => return fan(&tabs.downloads[..count]),
        Indicator::Progress(progress) => (progress, &DOWN, accent(0xff), ink(0xa6)),
        Indicator::Paused(progress) => (progress.or(Some(0.)), &PAUSE, ink(0x99), ink(0xa6)),
        Indicator::Finished => (Some(1.), &CHECK, rgba(GREEN), rgba(GREEN)),
    };
    row()
        .size(INDICATOR, INDICATOR)
        .center()
        .child(ring(progress, color, INDICATOR).absolute(0., 0.))
        .child(rune::icon(icon, 10.).color(tint))
}

/// How far along it is, or a part of a ring going round.
pub fn ring(progress: Option<f32>, color: Color, side: f32) -> El {
    const WIDTH: f32 = 2.5;
    let arc = |shape: Shape, share: f32, color| {
        let center = [side / 2., side / 2.];
        let path = Path::arc(center, (side - WIDTH) / 2., -FRAC_PI_2, share * TAU - FRAC_PI_2);
        path.subpaths.into_iter().fold(shape, |shape, part| shape.stroke(part.points, WIDTH, color))
    };
    let track = arc(Shape::new(), 1., ink(0x24));
    let ring = |share| canvas(arc(track, share, color)).size(side, side);
    match progress {
        Some(progress) => ring(progress.max(0.03)),
        None => ring(0.28).looping(LoopSpec::rotation(1.1).essential(true)),
    }
}

/// The newest files' icons like a hand of cards, the newest in front.
fn fan(downloads: &[Download]) -> El {
    let count = downloads.len();
    let card = |(index, download): (usize, &Download)| {
        file_icon(download, INDICATOR)
            .key(format!("fanned-{}", download.id))
            .absolute((count - 1 - index) as f32 * FAN_STEP, 0.)
            .rotate(-(index as f32) * 0.12)
    };
    el().size(indicator_width(Indicator::Files(count)), INDICATOR)
        .children(downloads.iter().enumerate().rev().map(card))
}

/// The file's own, or a page with its corner folded, in its kind's color, with the file's extension
/// on it if there's room.
fn file_icon(download: &Download, size: f32) -> El {
    if let Some(icon) = &download.icon {
        return el().size(size, size).pixels_fit(icon, SurfaceFit::Fit);
    }
    let extension = download.name.rsplit_once('.').map_or("", |(_, extension)| extension);
    let extension = extension.to_lowercase();
    let is_badged = badge_color(download).is_some();
    let color = match extension.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" | "svg" | "heic" => 0x3fb27fff,
        "mp4" | "mkv" | "webm" | "mov" | "avi" => 0x8e6ce8ff,
        "mp3" | "flac" | "wav" | "ogg" | "opus" | "m4a" => 0xe0609bff,
        "zip" | "gz" | "xz" | "zst" | "bz2" | "7z" | "rar" | "tar" => 0xd9983aff,
        "pdf" => 0xdb5148ff,
        "doc" | "docx" | "odt" | "txt" | "md" | "csv" | "xls" | "xlsx" => 0x4a86dbff,
        _ => 0x7c828dff,
    };
    let at = |x: f32, y: f32| [x * size, y * size];
    let (left, top, right, bottom, fold) = (0.16, 0.05, 0.84, 0.95, 0.24);
    let edge = [at(left, top), at(right - fold, top), at(right, top + fold), at(right, bottom)];
    let edge = edge.into_iter().chain([at(left, bottom)]).collect::<Vec<_>>();
    let page = Shape::new()
        .fill(edge.clone(), rgba(color))
        .fill(
            vec![at(right - fold, top), at(right, top + fold), at(right - fold, top + fold)],
            rgba(0xffffff66),
        )
        .stroke_with(edge, true, 1., LineCap::Round, rgba(0x00000059));
    let label = (size >= ICON && !is_badged && (1..=4).contains(&extension.len())).then(|| {
        row()
            .absolute(0., size * 0.58)
            .size(size, 10.)
            .center()
            .child(text(extension.to_uppercase()).font(BADGE).color(Color::WHITE))
    });
    canvas(page).size(size, size).children(label)
}

fn badge_color(download: &Download) -> Option<u32> {
    match download.status {
        Status::NeedsReview => Some(ORANGE),
        Status::Failed => Some(RED),
        _ => None,
    }
}

fn rows_view(tabs: &Tabs, rect: Rect) -> El {
    let count = tabs.downloads.len();
    let width = rect.w - 2. * LIST_INSET;
    let is_hovered = |download: &Download| tabs.hovered_download.as_deref() == Some(&*download.id);
    let highlight = tabs.downloads.iter().position(is_hovered).map(|index| {
        el().key("download-highlight")
            .absolute(LIST_INSET, LIST_INSET + index as f32 * DOWNLOAD_STEP)
            .size(width, DOWNLOAD_ROW)
            .radius(12.)
            .continuous_corners()
            .fill(ink(0x14))
            .frame_motion(Spring::new(0.22, 0.15))
            .transition(Transition::opacity())
    });
    let rows = tabs.downloads.iter().enumerate().map(|(index, download)| {
        let top = LIST_INSET + index as f32 * DOWNLOAD_STEP;
        row_view(
            download,
            is_hovered(download),
            Rect { x: LIST_INSET, y: top, w: width, h: DOWNLOAD_ROW },
        )
    });
    col()
        .key("downloads-list")
        .absolute(rect.x, rect.y)
        .size(rect.w, rect.h)
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_edge_fade(LIST_INSET)
        .child(
            el().key("downloads-rows")
                .size(rect.w, downloads_height(count))
                .children(highlight)
                .children(rows),
        )
}

/// Its name, how far along it is, and what there is to say of it.
fn words(download: &Download) -> El {
    let name = text(download.name.as_str())
        .font(weigh(TITLE, 500.))
        .color(if download.is_dim() { ink(0x99) } else { Color::WHITE })
        .truncate_middle();
    let subtitle = text(download.subtitle())
        .font(SUBTITLE)
        .color(match download.status {
            Status::NeedsReview => rgba(ORANGE),
            _ => ink(0x99),
        })
        .truncate();
    let bar = (download.status == Status::InProgress).then(|| progress_bar(download));
    col()
        .grow(1.)
        .min_w(0.)
        .gap(if bar.is_some() { 5. } else { 3. })
        .child(name)
        .children(bar)
        .child(subtitle)
}

/// For a prompt that waits for it.
pub fn waiting_row(download: &Download) -> El {
    row()
        .key(format!("waiting-{}", download.id))
        .gap(10.)
        .items_center()
        .transition(Transition::opacity())
        .child(words(download))
        .child(buttons(download))
}

fn row_view(download: &Download, is_hovered: bool, rect: Rect) -> El {
    let is_done = !download.is_active();
    let badge = badge_color(download).map(|color| {
        row()
            .absolute(ICON - 12., ICON - 12.)
            .size(15., 15.)
            .center()
            .radius(7.5)
            .fill(rgba(color))
            .child(text("!").font(weigh(SUBTITLE, 800.)).color(Color::WHITE))
    });
    let icon = el()
        .size(ICON, ICON)
        .child(file_icon(download, ICON).opacity(if download.is_dim() { 0.55 } else { 1. }))
        .children(badge);

    let (hovered, opened, clicked) = (download.id.clone(), download.id.clone(), download.clone());
    let view = place(row(), rect)
        .key(download_key(&download.id))
        .label(joined(&[&download.name, &download.subtitle()]))
        .help(if download.warning.is_empty() { &download.name } else { &download.warning })
        .px(10.)
        .gap(10.)
        .items_center()
        .frame_motion(Spring::new(0.3, 0.))
        .transition(Transition::opacity())
        .on_hover_change(move |ui: &mut Ui, on, _| ui.tabs.hover_download(&hovered, on))
        .on_secondary_press(move |ui: &mut Ui, at, _| {
            let id = &clicked.id;
            let entry = |(label, action)| {
                let id = id.clone();
                menu::item(label, move |ui: &mut Ui| ui.tabs.act_on_download(&id, action))
            };
            ui.menu.show((at.x, at.y), clicked.actions().into_iter().map(entry).collect());
        })
        .child(icon)
        .child(words(download))
        .children((is_hovered || !is_done).then(|| buttons(download)));
    if download.can_open() {
        view.on_drag(move |ui: &mut Ui, drag: &mut Drag, _: &mut Tx| {
            ui.tabs.pull_download(&opened, drag)
        })
    } else {
        view
    }
}

fn buttons(download: &Download) -> El {
    let id = &download.id;
    let press = |action| {
        let id = id.clone();
        move |ui: &mut Ui| ui.tabs.act_on_download(&id, action)
    };
    let round = |(label, action): (&'static str, Action)| {
        let icon: &'static Icon = match action {
            Action::Pause => &PAUSE,
            Action::Resume if download.status == Status::InProgress => &PLAY,
            Action::Resume | Action::Retry => &AGAIN,
            Action::ShowInFolder => &FOLDER,
            _ => &CLOSE,
        };
        row()
            .key(download_button_key(id, action))
            .size(BUTTON, BUTTON)
            .center()
            .radius(BUTTON / 2.)
            .fill(ink(0x14))
            .hover_fill(ink(0x2e))
            .press_scale(0.94)
            .label(label)
            .help(label)
            .on_press(press(action))
            .child(rune::icon(icon, 11.).color(ink(0xcc)))
    };
    let named = |(label, action): (&'static str, Action)| {
        let is_delete = action == Action::Delete;
        row()
            .key(download_button_key(id, action))
            .h(BUTTON)
            .px(10.)
            .center()
            .radius(BUTTON / 2.)
            .fill(if is_delete { rgba(RED) } else { ink(0x24) })
            .hover_fill(if is_delete { rgba(0xff6961ff) } else { ink(0x3d) })
            .press_scale(0.94)
            .label(label)
            .on_press(press(action))
            .child(text(label).font(weigh(SUBTITLE, 600.)).color(Color::WHITE))
    };
    let actions = download.actions().into_iter();
    // The menu has the rest.
    let shown = actions.filter(|(_, action)| match action {
        Action::Open => false,
        Action::Remove => !download.can_open(),
        _ => true,
    });
    let row = row().gap(4.).transition(Transition::opacity());
    match download.status {
        Status::NeedsReview => row.children(shown.map(named)),
        _ => row.children(shown.map(round)),
    }
}

/// How far along it is, or a part of a bar going across.
fn progress_bar(download: &Download) -> El {
    const SHARE: f32 = 0.3;
    let fill = |share| {
        el().key("download-fill")
            .h(BAR)
            .w_frac(share)
            .radius(BAR / 2.)
            .fill(if download.paused { ink(0x59) } else { accent(0xff) })
            .frame_motion(PROGRESS)
    };
    let fill = match download.progress() {
        Some(progress) => fill(progress.max(0.015)),
        None if download.paused => fill(SHARE),
        None => {
            let across = LoopSpec::slide(1.4, [-1., 0.], [1. / SHARE, 0.]);
            fill(SHARE).looping(across.essential(true))
        }
    };
    row().w_full().h(BAR).clip_rounded(BAR / 2.).fill(ink(0x1f)).child(fill)
}
