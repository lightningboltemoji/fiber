//! The tab overlay: tabs, pins, shelves, downloads and extensions.

use std::ffi::{c_char, c_int};

use super::{Favicons, FiberUi, items, log, string};
use crate::tabs::{
    Pin, Shelf, Split, Tab, built_in_icon,
    downloads::{Download, Status},
    extensions::Extension,
    lightness,
};

#[repr(C)]
pub struct FiberUiTab {
    id: i32,
    title: *const c_char,
    origin: *const c_char,
    path: *const c_char,
    favicon: *const u8,
    favicon_size: u32,
    loading: bool,
    last_used: f64,
}

/// # Safety
/// `tabs` points to `count` of them, with everything `fiber_ui.h` says they have.
pub unsafe fn to_tabs(tabs: *const FiberUiTab, count: usize, favicons: &mut Favicons) -> Vec<Tab> {
    let tabs = unsafe { items(tabs, count) }.iter();
    tabs.map(|tab| unsafe {
        Tab {
            id: tab.id,
            title: string(tab.title),
            url: (string(tab.origin), string(tab.path)),
            favicon: favicons.get(tab.favicon, tab.favicon_size),
            loading: tab.loading,
            last_used: tab.last_used,
        }
    })
    .collect()
}

/// # Safety
/// `tabs` points to `count` of them, with everything `fiber_ui.h` says they have.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_tabs(
    ui: &mut FiberUi,
    tabs: *const FiberUiTab,
    count: usize,
    active: i32,
) {
    let tabs = unsafe { to_tabs(tabs, count, &mut ui.favicons) };
    ui.host.update(|ui| ui.set_tabs(tabs, (active != 0).then_some(active)));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_split(ui: &mut FiberUi, left: i32, right: i32) {
    let split = (right != 0).then_some(Split { left, right });
    ui.host.update(|ui| ui.tabs.set_split(split));
}

#[repr(C)]
pub struct FiberUiPin {
    id: *const c_char,
    title: *const c_char,
    url: *const c_char,
    favicon: *const u8,
    favicon_size: u32,
    tab: i32,
    loading: bool,
    at_pinned_url: bool,
}

/// A URL as it's shown, split after its host.
fn split_url(url: String) -> (String, String) {
    let host = url.find("://").map_or(0, |scheme| scheme + 3);
    let end = url[host..].find('/').map_or(url.len(), |path| host + path);
    (url[..end].into(), url[end..].into())
}

impl FiberUi {
    /// # Safety
    /// `pins` points to `count` of them, with everything `fiber_ui.h` says they have.
    unsafe fn pins(&mut self, pins: *const FiberUiPin, count: usize) -> Vec<Pin> {
        let pin = |pin: &FiberUiPin| unsafe {
            Pin {
                id: string(pin.id),
                title: string(pin.title),
                url: split_url(string(pin.url)),
                favicon: self.favicons.get(pin.favicon, pin.favicon_size),
                tab: (pin.tab != 0).then_some(pin.tab),
                loading: pin.loading,
                at_pinned_url: pin.at_pinned_url,
            }
        };
        unsafe { items(pins, count) }.iter().map(pin).collect()
    }
}

/// # Safety
/// `pins` points to `count` of them, with everything `fiber_ui.h` says they have.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_pins(
    ui: &mut FiberUi,
    pins: *const FiberUiPin,
    count: usize,
) {
    let pins = unsafe { ui.pins(pins, count) };
    ui.host.update(|ui| ui.tabs.set_pins(pins));
}

#[repr(C)]
pub struct FiberUiShelf {
    id: *const c_char,
    name: *const c_char,
    pages: *const FiberUiPin,
    page_count: usize,
}

/// # Safety
/// `shelves` points to `count` of them, with everything `fiber_ui.h` says they have.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_shelves(
    ui: &mut FiberUi,
    shelves: *const FiberUiShelf,
    count: usize,
) {
    let shelves = unsafe { items(shelves, count) }
        .iter()
        .map(|shelf| unsafe {
            Shelf {
                id: string(shelf.id),
                name: string(shelf.name),
                pages: ui.pins(shelf.pages, shelf.page_count),
            }
        })
        .collect();
    ui.host.update(|ui| ui.tabs.set_shelves(shelves));
}

/// # Safety
/// `address` is a UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_address(
    ui: &mut FiberUi,
    address: *const c_char,
    incognito: bool,
) {
    let address = unsafe { string(address) };
    ui.host.update(|ui| (ui.tabs.address, ui.tabs.incognito) = (address, incognito));
}

#[repr(C)]
pub struct FiberUiDownload {
    id: *const c_char,
    name: *const c_char,
    status_text: *const c_char,
    warning: *const c_char,
    origin: *const c_char,
    status: c_int,
    received: u64,
    total: u64,
    seconds_left: f64,
    paused: bool,
    can_resume: bool,
    can_retry: bool,
    can_keep: bool,
    missing: bool,
    icon: *const u8,
    icon_size: u32,
}

/// # Safety
/// `downloads` points to `count` of them, with everything `fiber_ui.h` says they have.
unsafe fn to_downloads(
    ui: &mut FiberUi,
    downloads: *const FiberUiDownload,
    count: usize,
) -> Vec<Download> {
    let status = |status| match status {
        0 => Status::InProgress,
        1 => Status::NeedsReview,
        2 => Status::Complete,
        3 => Status::Failed,
        _ => Status::Cancelled,
    };
    unsafe { items(downloads, count) }
        .iter()
        .map(|download| unsafe {
            Download {
                id: string(download.id),
                name: string(download.name),
                status: status(download.status),
                status_text: string(download.status_text),
                warning: string(download.warning),
                origin: string(download.origin),
                received: download.received,
                total: (download.total > 0).then_some(download.total),
                seconds_left: (download.seconds_left >= 0.).then_some(download.seconds_left),
                paused: download.paused,
                can_resume: download.can_resume,
                can_retry: download.can_retry,
                can_keep: download.can_keep,
                missing: download.missing,
                icon: ui.favicons.get(download.icon, download.icon_size),
            }
        })
        .collect()
}

/// # Safety
/// As `to_downloads`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_downloads(
    ui: &mut FiberUi,
    downloads: *const FiberUiDownload,
    count: usize,
) {
    let downloads = unsafe { to_downloads(ui, downloads, count) };
    ui.host.update(|ui| ui.tabs.set_downloads(downloads));
}

/// # Safety
/// As `to_downloads`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_prompt_downloads(
    ui: &mut FiberUi,
    downloads: *const FiberUiDownload,
    count: usize,
) {
    let downloads = unsafe { to_downloads(ui, downloads, count) };
    ui.host.update(|ui| ui.prompts.set_downloads(downloads));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_get_tabs_ready(ui: &mut FiberUi) {
    ui.host.rt.state.tabs.get_ready();
}

/// # Safety
/// `recent` points to `count` of them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_hold_tabs(
    ui: &mut FiberUi,
    recent: *const i32,
    count: usize,
    by: c_int,
) {
    let recent = unsafe { items(recent, count) };
    // It goes from the tab that's active, which it has to be on first.
    ui.host.catch_up();
    ui.host.update(|ui| ui.tabs.hold(recent, by as isize));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_step_held_tabs(ui: &mut FiberUi, by: c_int) {
    ui.host.update(|ui| ui.tabs.step_held(by as isize));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_let_go_of_tabs(ui: &mut FiberUi) {
    ui.host.update(|ui| ui.tabs.let_go());
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_finish_tabs(ui: &mut FiberUi) {
    ui.host.update(|ui| ui.tabs.finish());
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_show_downloads(ui: &mut FiberUi) {
    ui.host.update(|ui| ui.tabs.show_downloads(true));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_lists_tabs(ui: &mut FiberUi) -> bool {
    let state = ui.host.known();
    state.tabs.open || state.palette.open || state.shows_edges()
}

#[repr(C)]
pub struct FiberUiExtension {
    id: *const c_char,
    name: *const c_char,
    tooltip: *const c_char,
    icon: *const u8,
    icon_size: u32,
    badge: *const c_char,
    badge_ink: u32,
    badge_fill: u32,
    enabled: bool,
    pinned: bool,
    can_pin: bool,
}

/// # Safety
/// `extensions` points to `count` of them, with everything `fiber_ui.h` says they have, and
/// `pinned` to `pinned_count` UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_extensions(
    ui: &mut FiberUi,
    extensions: *const FiberUiExtension,
    count: usize,
    pinned: *const *const c_char,
    pinned_count: usize,
) {
    let extensions: Vec<Extension> = unsafe { items(extensions, count) }
        .iter()
        .map(|extension| unsafe {
            Extension {
                id: string(extension.id),
                name: string(extension.name),
                tooltip: string(extension.tooltip),
                icon: ui.favicons.get(extension.icon, extension.icon_size),
                badge: string(extension.badge),
                badge_ink: extension.badge_ink,
                badge_fill: extension.badge_fill,
                is_enabled: extension.enabled,
                is_pinned: extension.pinned,
                can_pin: extension.can_pin,
            }
        })
        .collect();
    let pinned = unsafe { items(pinned, pinned_count) };
    let pinned = pinned.iter().map(|id| unsafe { string(*id) }).collect();
    ui.host.update(|ui| ui.tabs.set_extensions(extensions, pinned));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_show_extensions(ui: &mut FiberUi, open: bool) {
    ui.host.update(|ui| ui.tabs.show_extensions(open));
}

#[repr(C)]
pub struct FiberUiPeek {
    lower: i32,
    peek: i32,
}

/// # Safety
/// `peeks` points to `count` of them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_peeks(
    ui: &mut FiberUi,
    peeks: *const FiberUiPeek,
    count: usize,
) {
    let peeks = unsafe { items(peeks, count) }.iter().map(|pair| (pair.lower, pair.peek));
    let peeks = peeks.collect();
    ui.host.update(|ui| ui.tabs.set_peeks(peeks));
}

/// # Safety
/// `host` is a UTF-8 C string, and `rgba` has room for a square of pixels, `side` wide.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_draw_page_icon(
    host: *const c_char,
    side: u32,
    rgba: *mut u8,
) -> bool {
    const GRAY: [u8; 4] = [0x80, 0x80, 0x80, 0xff];
    let icon = built_in_icon(&unsafe { string(host) });
    let view = [0., 0., icon.view, icon.view];
    let drawn = rune_svg::render_icon_rgba(icon.body, view, side, GRAY, 1.);
    let Some(pixels) = log(drawn.map_err(|error| error.to_string())) else {
        return false;
    };
    unsafe { rgba.copy_from_nonoverlapping(pixels.as_ptr(), pixels.len()) };
    true
}

/// # Safety
/// `bgra` points to `width` * `height` pixels.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_page_thumbnail(
    ui: &mut FiberUi,
    bgra: *const u8,
    width: usize,
    height: usize,
) {
    let lightness = lightness(unsafe { items(bgra, 4 * width * height) }, width);
    ui.host.update(|ui| ui.tabs.lightness = lightness);
}
