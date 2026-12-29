//! Draws the tab overlay. Each piece comes and goes on its own delay, as a wave from the panel's
//! top left corner, which closing plays back quicker.

use std::{borrow::Cow, hash::Hash, time::Duration};

use rune::{
    Anim, Color, El, Icon, Pixels, ScrollSpec, Spring, SpringPair, SurfaceFit, Transition, Tx, col,
    el, memo, row, text,
    tok::{TextStyle, type_::BODY},
};

use super::{
    Event, Item, Pin, Row, Tab, Tabs,
    dimming::pool_opacity,
    download_list,
    drag::{Shape, draggable},
    extensions,
    layout::{self, Layout},
    shelf_bar, split,
};
use crate::{
    accessibility::{Selected, joined, option},
    column::back::{self, Back},
    icons::{
        BACK, BOOK, CHEVRON, CLOCK, CLOSE, DOWN, FLASK, GEAR, GLOBE, INCOGNITO, INFO, KEY, PUZZLE,
        SPINNER, TRASH, WRENCH,
    },
    mark::COMPACT_MARK,
    rect::Rect,
    style::{
        ACCENT_TEXT, OVERLAP_BLUR, OVERLAP_GLASS, glass, glass_border, ink, moved, place, rgba,
        shade, solid, weigh,
    },
    ui::Ui,
};

pub const TITLE: TextStyle = TextStyle { size: 13., line_height: 18., ..BODY };
const URL: TextStyle = TextStyle { size: 12., line_height: 16., ..BODY };
const HINT: TextStyle = TextStyle { size: 11., line_height: 14., ..BODY };

/// How everything moves to a new layout, all together.
pub(super) const LAYOUT: Spring = Spring::new(0.3, 0.);
const REORDER: Spring = Spring::new(0.25, 0.1);
/// How the others make way for what's dragged: soon out of its place, which has to be plain.
const MAKE_WAY: Spring = Spring::new(0.2, 0.);
const HIGHLIGHT: Spring = Spring::new(0.22, 0.15);
const COME: f32 = 0.3;
const GO: f32 = 0.15;
pub(super) const TRAVEL: f32 = 6.;
pub(super) const SIDE_TRAVEL: f32 = 9.;

const CLOSE_BUTTON: f32 = 24.;
/// How near the pointer comes to a close button for it to show.
const CLOSE_REACH: f32 = 10.;
const PIN_DWELL: Duration = Duration::from_millis(120);
pub const POOL_KEY: &str = "pool";
pub const POOL_BLUR: f32 = 160.;
/// How far past the glass the pool goes, before it's blurred.
const POOL_SPREAD: f32 = 80.;
pub const POOL_RADIUS: f32 = layout::PANEL_RADIUS + POOL_SPREAD;
/// How far inside the pool the page is blurred too, and how wide that edge is.
pub const BLUR_INSET: f32 = POOL_SPREAD - 32.;
pub const BLUR_EDGE: f32 = 64.;
const ADDRESS_INSET: f32 = 16.;
const ADDRESS_GAP: f32 = 6.;
const INCOGNITO_ICON: f32 = 14.;
/// The pool's opacity over a page that isn't known.
const POOL: f32 = 0.41;
/// How far out of sight the list's rows are built, for it to scroll into.
const OVERSCAN: f32 = 6. * layout::ROW_STEP;
/// Long enough to cross from a pin to its bead.
const PIN_LEAVE: Duration = Duration::from_millis(150);
const ROW_RADIUS: f32 = 12.;
const ROW_INSET: f32 = 10.;
const ROW_GAP: f32 = 10.;
/// The opacity of the icon of a page that isn't open.
const CLOSED: f32 = 0.4;
const ICON: f32 = 16.;
const LIFTED: u32 = 0x4a4a50ff;
/// How bright the tabs used last are, most recent first, and all the others.
const RECENT: [u32; 3] = [0xf2, 0xcc, 0xad];
const EARLIER: u32 = 0x8c;
/// Of a row held off the list.
const CARRIED_WIDTH: f32 = 240.;
const CARRIED_INSET: f32 = 14.;
/// How soon a row shows in the list as what was drawn over it goes.
const REAPPEAR: Spring = Spring::new(0.1, 0.);

pub const DRAGGED_KEY: &str = "dragged";

pub fn key(item: &Item) -> String {
    match item {
        Item::Pin(id) => format!("pin-{id}"),
        Item::Tab(id) => format!("tab-{id}"),
        Item::Page(id) => format!("page-{id}"),
        Item::Spot => split::SPOT_KEY.into(),
    }
}

pub fn bead_key(id: &str) -> String {
    format!("bead-{id}")
}

/// Comes in from `(x, y)` away, `delay` after the overlay starts to open.
pub(super) fn wave(el: El, layout: &Layout, delay: f32, (x, y): (f32, f32)) -> El {
    el.transition(
        Transition::offset(x, y)
            .combined(Transition::opacity())
            .springs(SpringPair::new(Spring::new(COME, 0.), Spring::new(GO, 0.))),
    )
    .enter_delay(delay)
    .exit_delay((layout.last_delay() - delay).max(0.) / 2.)
}

/// For a page without a favicon at that origin.
fn page_icon(origin: &str) -> &'static Icon {
    origin.strip_prefix("fiber://").map_or(&GLOBE, |host| built_in_icon(host.trim_end_matches('/')))
}

/// One of its own for each of Chrome's pages, by its host.
pub fn built_in_icon(host: &str) -> &'static Icon {
    match host {
        "newtab" => &COMPACT_MARK,
        "settings" => &GEAR,
        "history" => &CLOCK,
        "downloads" => &DOWN,
        "extensions" => &PUZZLE,
        "bookmarks" => &BOOK,
        "password-manager" => &KEY,
        "flags" => &FLASK,
        "version" => &INFO,
        _ => &WRENCH,
    }
}

pub fn favicon(pixels: Option<&Pixels>, origin: &str, loading: bool) -> El {
    let icon = |icon: &'static Icon| rune::icon(icon, 16.).color(ink(0x99));
    match pixels {
        _ if loading => icon(&SPINNER).looping(rune::LoopSpec::rotation(0.9)),
        // Theirs are for a light page too.
        Some(pixels) if !origin.starts_with("fiber://") => {
            el().size(16., 16.).pixels_fit(pixels, SurfaceFit::Fit)
        }
        _ => icon(page_icon(origin)),
    }
}

/// `back` is the window as it steps back, with its cards.
pub fn view(tabs: &Tabs, back: &Back) -> El {
    let root = el().key("tabs").absolute(0., 0.).size(tabs.size.0, tabs.size.1);
    let shows = if tabs.is_sidebar() { back.is_shown() } else { tabs.open && !tabs.waits() };
    if !shows {
        return root;
    }
    let layout = tabs.layout();
    let root = root.children(tabs.open.then(|| outside(tabs))).children(back::targets(back));
    let root = match layout.card {
        Some(card) => root.child(sidebar(tabs, &layout, card, back)),
        None => root.child(pool(tabs, &layout)).children(parts(tabs, &layout)),
    };
    root.children(carried_view(tabs))
}

fn outside(tabs: &Tabs) -> El {
    el().key("outside")
        .absolute(0., 0.)
        .size(tabs.size.0, tabs.size.1)
        .on_pointer_move_local(|ui: &mut Ui, at, tx| {
            moved(ui.tabs.pointed((at.window_x, at.window_y)), tx);
        })
        .on_press(|ui: &mut Ui| ui.tabs.events.push_back(Event::Dismiss))
}

/// All of it in one, as far from the page's edge the whole way in and out.
fn sidebar(tabs: &Tabs, layout: &Layout, card: Rect, back: &Back) -> El {
    el().key(format!("sidebar-{}", tabs.openings))
        .absolute(back.edge() - card.x, 0.)
        .size(tabs.size.0, tabs.size.1)
        .frame_motion(Anim::INSTANT)
        .transition(Transition::none())
        .mount_whole()
        .children(parts(tabs, layout))
}

fn parts(tabs: &Tabs, layout: &Layout) -> Vec<El> {
    let pins = tabs.pins.iter().enumerate().map(|(index, pin)| pin_view(tabs, layout, index, pin));
    [address(tabs, layout), panel(tabs, layout)]
        .into_iter()
        .chain(pins)
        .chain(bead(tabs, layout))
        .chain(shelf_bar::view(tabs, layout))
        .chain(split::view(tabs, layout))
        .chain(download_list::view(tabs, layout))
        .chain(extensions::view(tabs, layout))
        .collect()
}

impl Tabs {
    pub fn pool_opacity(&self) -> f32 {
        self.lightness.map_or(POOL, pool_opacity)
    }
}

/// Black pooled under the glass, so that it sits on a dark backdrop and the page fades back in
/// toward the window's edges.
fn pool(tabs: &Tabs, layout: &Layout) -> El {
    let top = layout.pins.last().map_or(layout.panel.y, |pin| pin.y);
    let rect = Rect {
        x: layout.panel.x - POOL_SPREAD,
        y: top - POOL_SPREAD,
        w: layout.panel.w + 2. * POOL_SPREAD,
        h: layout.panel.bottom() - top + 2. * POOL_SPREAD,
    };
    place(el().key(POOL_KEY), rect)
        .radius(POOL_RADIUS)
        .shadow(0., POOL_BLUR, shade(tabs.pool_opacity()))
        .frame_motion(LAYOUT)
        .transition(Transition::opacity())
}

/// Of the page that's shown, which may be another than the active tab's.
impl Tabs {
    /// Has the fonts that its titles need loaded, which the first time would hold up its opening.
    pub fn get_ready(&self) {
        for weight in [400., 600.] {
            for row in self.rows() {
                rune::text::measure(title_of(row.title()), &[], weigh(TITLE, weight), None);
            }
        }
    }
}

/// The page's address, its host apart from the rest of it, or what to do where there's none.
struct Address<'a> {
    host: Cow<'a, str>,
    path: &'a str,
    is_hint: bool,
}

impl Address<'_> {
    fn whole(&self) -> String {
        [&*self.host, self.path].concat()
    }
}

fn address_of(tabs: &Tabs) -> Address<'_> {
    let hint = || Address { host: "Search or enter address".into(), path: "", is_hint: true };
    if layout::card(tabs.size).is_none() {
        return match tabs.address.as_str() {
            "" => hint(),
            address => Address { host: address.into(), path: "", is_hint: false },
        };
    }
    // Beside a card it's the card's, as each is passed. A pin or a shelf's page that isn't open has
    // the one it opens at.
    let url = match (tabs.addressed_elsewhere(), &tabs.selected) {
        (Some(_), Some(item)) => tabs.row_of(item).and_then(|row| row.url()),
        // The one that's in use: a split's right tab too, or the peek over it.
        _ => tabs.active.and_then(|active| {
            let own = || tabs.tabs.iter().find(|tab| tab.id == active);
            tabs.peek_over(active).or_else(own).map(|tab| &tab.url)
        }),
    };
    match url.filter(|(origin, _)| !origin.starts_with("fiber://newtab")) {
        Some((origin, path)) => {
            Address { host: origin.into(), path: path.trim_end_matches('/'), is_hint: false }
        }
        None => hint(),
    }
}

/// Unless it's cut short.
pub fn address_width(tabs: &Tabs) -> f32 {
    let icon = if tabs.incognito { INCOGNITO_ICON + ADDRESS_GAP } else { 0. };
    let whole = address_of(tabs).whole();
    2. * ADDRESS_INSET + icon + rune::text::measure(&whole, &[], TITLE, None).0
}

fn address(tabs: &Tabs, layout: &Layout) -> El {
    let address = address_of(tabs);
    let color = if address.is_hint { ink(0x66) } else { Color::WHITE };
    let words = row()
        .grow(1.)
        .min_w(0.)
        .child(text(&*address.host).font(TITLE).color(color).max_w_full().truncate_middle())
        .child(text(address.path).font(TITLE).color(ink(0x73)).grow(1.).min_w(0.).truncate());
    let capsule = glass(row(), layout::CAPSULE / 2.)
        .key("address")
        .label(address.whole())
        .h(layout::CAPSULE)
        .max_w_full()
        .px(ADDRESS_INSET)
        .items_center()
        .hover_fill(rgba(0x3c3c42a6))
        .on_press(|ui: &mut Ui| ui.tabs.press_address())
        .gap(ADDRESS_GAP)
        .children(tabs.incognito.then(|| rune::icon(&INCOGNITO, INCOGNITO_ICON).color(color)))
        .child(words);
    // Beside a card it keeps its width, whatever's in it.
    let capsule = if layout.card.is_some() { capsule.w_full() } else { capsule };
    let away = if layout.beside { (-SIDE_TRAVEL, 0.) } else { (0., -TRAVEL) };
    let slot = place(row().key("address-slot"), layout.address).frame_motion(LAYOUT);
    let slot = if layout.beside { slot.justify_end() } else { slot };
    wave(slot, layout, layout.delay(layout.address), away).child(capsule)
}

fn panel(tabs: &Tabs, layout: &Layout) -> El {
    let rows = tabs.rows();
    let guest = tabs
        .guest()
        .map(|(to, tab)| (to, Row { item: Item::Tab(tab.id), tab: Some(tab), page: None }));
    let width = layout.panel.w;
    let row_width = width - 2. * layout::LIST_INSET;
    let selected = rows.iter().enumerate().find(|(_, row)| tabs.is_selected(&row.item));
    let is_dragging = tabs.dragged.is_some();
    let highlight = selected.map(|(index, _)| {
        el().key("highlight")
            .absolute(layout::LIST_INSET, layout::row_top(index))
            .size(row_width, layout::ROW)
            .radius(12.)
            .continuous_corners()
            .fill(ink(0x1a))
            .opacity(if is_dragging { 0. } else { 1. })
            .opacity_motion(if is_dragging { Anim::INSTANT } else { HIGHLIGHT.into() })
            .frame_motion(HIGHLIGHT)
    });
    // Rows out of sight aren't built, but for the ones that the list scrolls to or that move.
    let in_sight = tabs.scroll - OVERSCAN..tabs.scroll + layout.list_height + OVERSCAN;
    let is_built = |(index, row): &(usize, &Row)| {
        in_sight.contains(&layout::row_top(*index))
            || tabs.is_selected(&row.item)
            || tabs.dragged.as_ref().is_some_and(|dragged| dragged.item == row.item)
    };
    let reveal = selected.map(|(_, row)| key(&row.item));
    let empty = tabs.listed_shelf().filter(|_| rows.is_empty()).map(|shelf| {
        let hint = format!("Drag tabs onto “{}” to keep them here", shelf.name);
        row().w_full().h_full().center().child(text(hint).font(TITLE).color(ink(0x59)))
    });
    let list = col()
        .key(list_key(tabs))
        .w(width)
        .h(layout.list_height)
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_edge_fade(layout::LIST_INSET)
        .on_scroll_offset_state(|ui: &mut Ui, at, _| ui.tabs.scroll = at.offset[1])
        .on_mount(move |_: &mut Ui, tx: &mut Tx| {
            if let Some(key) = &reveal {
                tx.scroll_into_view(key.clone());
                tx.instant();
            }
        })
        .frame_motion(LAYOUT)
        .child(
            el().key("rows")
                .role("listbox")
                .label("Tabs")
                .size(width, layout.content_height)
                .children(highlight)
                .children(
                    rows.iter()
                        .enumerate()
                        .filter(is_built)
                        .chain(guest.iter().map(|(to, row)| (*to, row)))
                        .map(|(index, row)| {
                            let url = match layout.card {
                                Some(_) if !has_twin(&rows, row) => Beside::Nothing,
                                Some(_) => Beside::Host,
                                None => Beside::Url,
                            };
                            let build = || row_view(tabs, index, row, row_width, url);
                            // It goes by where it's held, frame by frame.
                            if tabs.dragged.is_some() || tabs.carried.is_some() {
                                return build();
                            }
                            // Going from one to the next changes two of them.
                            let looks = row_looks(tabs, index, row, row_width, url);
                            memo(key(&row.item), looks, build)
                        }),
                ),
        )
        .children(empty);
    let below = layout.rows_below(rows.len(), tabs.scroll);
    let panel_foot = (layout.footer > 0.).then(|| footer(tabs, below, layout.card.is_some()));
    let panel = solid(place(glass(col(), layout::PANEL_RADIUS), layout.panel))
        .key("tab-panel")
        .continuous_corners()
        .frame_motion(LAYOUT)
        .child(list)
        .children(panel_foot);
    wave(panel, layout, 0., (0., 0.))
}

/// Each shelf's list is its own, with its own place that it's scrolled to.
pub fn list_key(tabs: &Tabs) -> String {
    format!("list-{}", tabs.listed.as_deref().unwrap_or_default())
}

/// How many rows go on past the panel, and the keys, if there's room.
fn footer(tabs: &Tabs, below: usize, is_narrow: bool) -> El {
    let close_tab = ("Close Tab", if cfg!(target_os = "macos") { "⌘W" } else { "Ctrl W" });
    let close = ("Close", "esc");
    let hints = match tabs.listed_shelf() {
        None => vec![("Switch to Tab", "↩"), close_tab, close],
        Some(shelf) if shelf.pages.is_empty() => vec![close],
        Some(_) => vec![("Open", "↩"), close_tab, ("Remove", "⌫"), close],
    };
    let more = (below > 0).then(|| {
        row()
            .key("more")
            .gap(4.)
            .center_y()
            .transition(Transition::opacity())
            .child(text(format!("{below} more")).font(HINT).color(ink(0x99)))
            .child(rune::icon(&CHEVRON, 10.).color(ink(0x59)))
    });
    let hints = hints.into_iter().filter(|_| !is_narrow);
    row().w_full().h(30.).px(24.).gap(18.).center_y().children(more).child(el().grow(1.)).children(
        hints.map(|(action, key)| {
            row()
                .gap(6.)
                .child(text(action).font(HINT).color(ink(0x99)))
                .child(text(key).font(weigh(HINT, 500.)).color(ink(0x59)))
        }),
    )
}

fn selected(tabs: &Tabs, item: &Item) -> Selected {
    match tabs.is_selected(item) {
        false => Selected::No,
        // Its keys are the name's.
        true if tabs.naming.is_some() => Selected::Yes,
        true => Selected::WithKeys,
    }
}

/// `lift` is how far it has come out of the list.
fn title_view(tabs: &Tabs, shown: &Row, lift: f32) -> El {
    let is_active = shown.tab.is_some_and(|tab| tabs.leads(tab.id));
    let recency = || shown.tab.and_then(|tab| recent_place(tabs, tab.id));
    let color = match () {
        _ if is_active => Color::WHITE,
        _ if shown.tab.is_none() => ink(0x66),
        _ => ink(recency().map_or(EARLIER, |place| RECENT[place])),
    };
    text(title_of(shown.title()))
        .font(weigh(TITLE, if is_active { 600. } else { 400. }))
        .color(color.mix(Color::WHITE, lift))
        .truncate()
}

/// What of its address a row has: beside a card, which there's room for it with, only what tells it
/// from others of the same name.
#[derive(Clone, Copy, Hash, PartialEq)]
enum Beside {
    Nothing,
    Host,
    Url,
}

fn has_twin(rows: &[Row], shown: &Row) -> bool {
    rows.iter().any(|row| row.item != shown.item && row.title() == shown.title())
}

/// All that `row_view` goes by, for it to be built again once any of that changes.
fn row_looks(tabs: &Tabs, index: usize, shown: &Row, width: f32, url: Beside) -> impl Hash {
    let (item, tab) = (&shown.item, shown.tab.map(|tab| tab.id));
    let icon = |pixels: Option<&Pixels>| pixels.map(Pixels::id);
    let peek = tab.and_then(|tab| tabs.peek_over(tab));
    let near_close = tabs.near_close.as_ref().filter(|(near, _)| near == item).map(|(_, on)| *on);
    (
        (index, tabs.place(item, index), width.to_bits(), url, tab),
        (shown.title().to_owned(), shown.url().cloned(), icon(shown.favicon())),
        (shown.tab.is_some_and(|tab| tab.loading), tabs.numbered, near_close),
        (tab.is_some_and(|tab| tabs.leads(tab)), tab.and_then(|tab| recent_place(tabs, tab))),
        (tabs.is_selected(item), tabs.naming.is_some()),
        peek.map(|peek| (icon(peek.favicon.as_ref()), peek.url.0.clone())),
    )
}

/// Among those used last, which are brighter.
fn recent_place(tabs: &Tabs, tab: i32) -> Option<usize> {
    tabs.recency(tab).filter(|place| *place < RECENT.len())
}

fn host_view(shown: &Row) -> Option<El> {
    let (origin, _) = shown.url()?;
    let color = ink(if shown.tab.is_none() { 0x40 } else { 0x66 });
    Some(text(origin.as_str()).font(URL).color(color).max_w_frac(0.5).truncate_middle())
}

fn url_view(shown: &Row) -> Option<El> {
    let color = ink(if shown.tab.is_none() { 0x40 } else { 0x66 });
    let part = |part: &str| text(part).font(URL).color(color);
    shown.url().map(|(origin, path)| {
        row()
            .max_w_frac(0.6)
            .min_w(0.)
            .child(part(origin))
            .child(part(path).min_w(0.).truncate_middle())
    })
}

fn row_view(tabs: &Tabs, index: usize, shown: &Row, width: f32, url: Beside) -> El {
    let item = &shown.item;
    let url = match url {
        Beside::Nothing => None,
        Beside::Host => host_view(shown),
        Beside::Url => url_view(shown),
    };
    let dragged = tabs.dragged.as_ref().filter(|dragged| dragged.item == *item);
    let lifted = dragged.filter(|dragged| !dragged.is_off_list());
    let top = lifted.map_or(layout::row_top(tabs.place(item, index)), |lifted| lifted.at.1);
    let is_carried = tabs.carried.as_ref().is_some_and(|carried| carried.item == *item);
    let is_closed = shown.tab.is_none();
    let near_close = tabs.near_close.as_ref().filter(|(near, _)| near == item).map(|(_, on)| *on);
    let fade = |shown: bool| if shown { 1. } else { 0. };

    let number = text((index + 1).to_string()).font(weigh(URL, 600.)).color(ink(0x99));
    let icon = el()
        .size(16., 16.)
        .child(
            favicon(
                shown.favicon(),
                shown.url().map_or("", |url| &url.0),
                shown.tab.is_some_and(|tab| tab.loading),
            )
            .absolute(0., 0.)
            .opacity(fade(!tabs.numbered) * if is_closed { CLOSED } else { 1. }),
        )
        .children(peek_badge(tabs, shown.tab.map(|tab| tab.id)).filter(|_| !tabs.numbered))
        .child(
            row()
                .absolute(-8., 0.)
                .size(32., 16.)
                .center()
                .opacity(fade(tabs.numbered))
                .child(number),
        );
    let title = title_view(tabs, shown, 0.);
    let url = url.map(|url| url.opacity(fade(near_close.is_none())));

    let (hovered, clicked) = (item.clone(), item.clone());
    let mut view = row()
        .key(key(item))
        .absolute(layout::LIST_INSET, top)
        .size(width, layout::ROW)
        .px(ROW_INSET)
        .gap(ROW_GAP)
        .items_center()
        .radius(ROW_RADIUS)
        .continuous_corners()
        .opacity(fade(!is_carried))
        .opacity_motion(if tabs.dragged.is_some() { Anim::INSTANT } else { REAPPEAR.into() })
        // Rows also come as the list scrolls, which mustn't show.
        .transition(
            Transition::opacity()
                .springs(SpringPair::new(Spring::new(0.001, 0.), Spring::new(GO, 0.))),
        )
        .on_pointer_move_local(move |ui: &mut Ui, at, tx| {
            let selects = ui.tabs.hover(&hovered, (at.window_x, at.window_y));
            let left = at.w - (layout::ROW + CLOSE_BUTTON) / 2.;
            let on = at.x >= left && at.x < left + CLOSE_BUTTON;
            let near = (at.x >= left - CLOSE_REACH).then(|| (hovered.clone(), on));
            moved(ui.tabs.near_close(near) | selects, tx);
        })
        .on_secondary_press(move |ui: &mut Ui, at, _| {
            ui.menu.show((at.x, at.y), ui.tabs.menu(&clicked));
        })
        .child(icon)
        .child(title)
        .child(el().grow(1.))
        .children(url);
    let origin = shown.url().map_or("", |(origin, _)| origin);
    view = draggable(view, item.clone());
    view = option(view, joined(&[title_of(shown.title()), origin]), selected(tabs, item));
    view = if lifted.is_some() {
        view.motion(Spring::NONE)
            .fill(rgba(LIFTED))
            .shadow(4., 20., rgba(0x00000040))
            .paint_order(1)
            .frame_motion(Anim::INSTANT)
    } else {
        view.frame_motion(if tabs.dragged.is_some() { MAKE_WAY } else { REORDER })
    };
    view.children(near_close.map(|on| {
        let inset = (layout::ROW - CLOSE_BUTTON) / 2.;
        let item = item.clone();
        let (icon, size, label) =
            if is_closed { (&TRASH, 13., "Remove") } else { (&CLOSE, 10., "Close Tab") };
        row()
            .key("close")
            .absolute(width - inset - CLOSE_BUTTON, inset)
            .size(CLOSE_BUTTON, CLOSE_BUTTON)
            .center()
            .radius(CLOSE_BUTTON / 2.)
            .fill(ink(if on { 0x1a } else { 0 }))
            .transition(Transition::opacity())
            .label(label)
            .on_press(move |ui: &mut Ui| ui.tabs.press_close(&item))
            .child(rune::icon(icon, size).color(if on { Color::WHITE } else { ink(0x99) }))
    }))
}

/// A peek's icon, tucked into the corner of that of the tab it's over.
fn peek_badge(tabs: &Tabs, tab: Option<i32>) -> Option<El> {
    let peek = tabs.peek_over(tab?)?;
    let icon = match &peek.favicon {
        Some(pixels) => el().size(10., 10.).pixels_fit(pixels, SurfaceFit::Fit),
        None => rune::icon(page_icon(&peek.url.0), 10.).color(ink(0xcc)),
    };
    Some(
        row()
            .key("peek")
            .absolute(8., 8.)
            .size(13., 13.)
            .center()
            .radius(4.)
            .fill(rgba(0x3a3a40ff))
            .transition(pop())
            .child(icon),
    )
}

/// Where a carried row is, and its corner radius. The pointer has it by its icon, and still does as
/// the rest folds into that.
pub fn carried_look(tabs: &Tabs) -> Option<(Rect, f32)> {
    let carried = tabs.carried.as_ref()?;
    let Shape { top, lift, fold, rise } = carried.shape(tabs.now);
    let (layout, (x, y)) = (tabs.layout(), carried.pointer);
    let around = |w: f32, h: f32, grip: f32| Rect { x: x - grip, y: y - h / 2., w, h };
    let row = Rect {
        x: layout.panel.x + layout::LIST_INSET,
        y: layout.panel.y + top - tabs.scroll,
        w: layout.panel.w - 2. * layout::LIST_INSET,
        h: layout::ROW,
    };
    let capsule = around(CARRIED_WIDTH, layout::CAPSULE, CARRIED_INSET + ICON / 2.);
    let icon = around(layout::PIN, layout::PIN, layout::PIN / 2.);
    let icon = Rect { y: icon.y - layout::PIN * rise, ..icon };
    let rect = row.mix(capsule, lift).mix(icon, fold);
    Some((rect, ROW_RADIUS + (rect.h / 2. - ROW_RADIUS) * lift.max(fold).min(1.)))
}

/// A row held off the list, over everything: a capsule, or over a shelf or the split's spot only its
/// icon. It grows out of its row and back into it.
fn carried_view(tabs: &Tabs) -> Option<El> {
    let carried = tabs.carried.as_ref()?;
    let (rect, radius) = carried_look(tabs)?;
    let Shape { lift, fold, .. } = carried.shape(tabs.now);
    let rows = tabs.rows();
    let spot = |tab: &&Tab| carried.item == Item::Tab(tab.id);
    let shown = rows.into_iter().find(|row| row.item == carried.item).or_else(|| {
        let tab = tabs.tabs.iter().find(spot)?;
        Some(Row { item: carried.item.clone(), tab: Some(tab), page: None })
    })?;
    let mix = |row: f32, capsule: f32, icon: f32| {
        let unfolded = row + (capsule - row) * lift;
        unfolded + (icon - unfolded) * fold
    };
    let fade = |share: f32| (1. - share).clamp(0., 1.);
    let icon = favicon(
        shown.favicon(),
        shown.url().map_or("", |url| &url.0),
        shown.tab.is_some_and(|tab| tab.loading),
    )
    .opacity(if shown.tab.is_some() { 1. } else { mix(CLOSED, 1., 1.) });
    let title = title_view(tabs, &shown, lift).min_w(0.).opacity(fade(1.5 * fold));
    let url = url_view(&shown)
        .filter(|_| lift < 0.5 && tabs.layout().card.is_none())
        .map(|url| url.opacity(fade(2. * lift)));
    let shadow = rgba(0x00000040).mix(rgba(0x0000004d), lift);
    // It's gone at once where the list draws it again, still held.
    let goes = match &tabs.dragged {
        Some(dragged) if !dragged.is_off_list() => Transition::none(),
        Some(_) => Transition::scale(0.9).combined(Transition::opacity()),
        None => Transition::opacity(),
    };
    Some(
        place(row(), rect)
            .key(DRAGGED_KEY)
            .instant_changes()
            .motion(Spring::NONE)
            .radius(radius)
            .clip_rounded(radius)
            .backdrop_blur(OVERLAP_BLUR)
            .fill(rgba(LIFTED).mix(rgba(OVERLAP_GLASS), lift))
            .border(1., Color::TRANSPARENT.mix(glass_border(), lift))
            .shadow(mix(4., 6., 6.), mix(20., 28., 28.), shadow)
            .px(mix(ROW_INSET, CARRIED_INSET, (layout::PIN - ICON) / 2.))
            .gap(mix(ROW_GAP, 8., 8.))
            .items_center()
            .paint_order(2)
            .transition(Transition::asymmetric(Transition::none(), goes))
            .child(icon)
            .child(title)
            .child(el().grow(1.))
            .children(url),
    )
}

pub fn title_of(title: &str) -> &str {
    if title.is_empty() { "Untitled" } else { title }
}

/// A pin that comes while the overlay is open pops in.
fn pop() -> Transition {
    Transition::scale(0.5)
        .allow_small_scale()
        .springs(SpringPair::new(Spring::new(0.5, 0.5), Spring::new(0.2, 0.)))
}

fn pin_view(tabs: &Tabs, layout: &Layout, index: usize, pin: &Pin) -> El {
    let item = Item::Pin(pin.id.clone());
    let lifted = tabs.dragged.as_ref().filter(|dragged| dragged.item == item);
    let slot = layout.pins[tabs.place(&item, index)];
    let rect = lifted.map_or(slot, |lifted| Rect { x: lifted.at.0, y: lifted.at.1, ..slot });
    let is_active = pin.tab.is_some() && pin.tab == tabs.active;
    let is_selected = tabs.is_selected(&item) && tabs.dragged.is_none();
    let inner = |el: El| el.absolute(5., 5.).size(layout::PIN - 10., layout::PIN - 10.).radius(13.);
    let dot = if pin.tab.is_some() { 1. } else { 0. };

    let circle = glass(place(el(), rect), layout::PIN / 2.)
        .key(key(&item))
        .help(title_of(&pin.title))
        .child(inner(el()).fill(ink(if is_selected { 0x38 } else { 0 })))
        .child(inner(el()).border(1.5, ink(if is_active { 0x80 } else { 0 })))
        .child(
            favicon(pin.favicon.as_ref(), &pin.url.0, pin.loading)
                .absolute(10., 10.)
                .children(peek_badge(tabs, pin.tab)),
        )
        .child(el().absolute(16.25, 27.25).size(3.5, 3.5).radius(1.75).fill(ink(0xbf)).opacity(dot))
        .frame_motion(match lifted {
            Some(_) => Anim::INSTANT,
            None if tabs.dragged.is_some() => MAKE_WAY.into(),
            None => LAYOUT.into(),
        })
        .paint_order(lifted.is_some().into());
    let called = joined(&[title_of(&pin.title), "Pinned"]);
    let circle = option(circle, called, selected(tabs, &item));
    let circle = if tabs.settled {
        circle.transition(pop())
    } else {
        wave(circle, layout, layout.delay(slot), (0., -TRAVEL))
    };
    let (hovered, clicked, id) = (item.clone(), item.clone(), pin.id.clone());
    draggable(circle, item)
        .on_pointer_move_local(move |ui: &mut Ui, at, tx| {
            moved(ui.tabs.hover(&hovered, (at.window_x, at.window_y)), tx);
        })
        .hover_delays(PIN_DWELL, PIN_LEAVE)
        .on_hover_change(move |ui: &mut Ui, on, _| ui.tabs.rest_on_pin(&id, on))
        .on_secondary_press(move |ui: &mut Ui, at, _| {
            ui.menu.show((at.x, at.y), ui.tabs.menu(&clicked));
        })
}

/// Buds off its pin into the pocket at the pin's top right.
fn bead(tabs: &Tabs, layout: &Layout) -> Option<El> {
    let id = tabs.bead.clone()?;
    let index = tabs.pins.iter().position(|pin| pin.id == id)?;
    let (pin, rect) = (&tabs.pins[index], layout.pins[index]);
    let reach = (layout::PIN - layout::BEAD) / 2.;
    let (icon, label) =
        if pin.at_pinned_url { (&CLOSE, "Close Tab") } else { (&BACK, "Back to Pinned Page") };
    let (hovered, item) = (id.clone(), Item::Pin(id.clone()));
    let spot = Rect {
        x: rect.x + reach + layout::BEAD_OFFSET,
        y: rect.y + reach - layout::BEAD_OFFSET,
        w: layout::BEAD,
        h: layout::BEAD,
    };
    let bud = Transition::offset(-layout::BEAD_OFFSET, layout::BEAD_OFFSET)
        .combined(pop())
        .springs(SpringPair::new(Spring::new(0.5, 0.35), Spring::new(0.3, 0.)));
    Some(
        glass(place(row(), spot), layout::BEAD / 2.)
            .key(bead_key(&id))
            .center()
            .paint_order(1)
            .label(label)
            .help(label)
            .hover_fill(rgba(0x55555ca6))
            .transition(bud)
            .on_pointer_move_local(move |ui: &mut Ui, at, tx| {
                moved(ui.tabs.hover(&item, (at.window_x, at.window_y)), tx);
            })
            .hover_delays(Duration::ZERO, PIN_LEAVE)
            .on_hover_change(move |ui: &mut Ui, on, _| ui.tabs.rest_on_bead(&hovered, on))
            .on_press(move |ui: &mut Ui| ui.tabs.press_bead(&id))
            .child(rune::icon(icon, 9.).color(rgba(ACCENT_TEXT))),
    )
}
