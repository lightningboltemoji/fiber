//! What's over the page, and in its place.

use std::ffi::{CString, c_char, c_int};

use rune::Pixels;

use super::{FiberUi, FiberUiPanel, FiberUiRect, favicon, items, string};
use crate::{
    address_bar::AddressBar,
    bubbles::{PAGE_RADIUS, Window},
    column::{self, Placed, Way, back},
    menu::{Choice, Entry},
    notice::Again,
    peek::{CARD_RADIUS, How},
    popup::{self, Popup},
    prompt::{Button, Content, Field, Role, Topic},
    rect::Rect,
    stand_in::{Crash, StandIn},
    swipe::Look,
    ui::{Keyboard, Ui},
};

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_page(
    ui: &mut FiberUi,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
) {
    let place = Rect { x, y, w: width, h: height };
    if ui.host.rt.state.page.place() != (place, radius) {
        ui.host.update(|ui| ui.page.set_place(place, radius));
    }
}

/// # Safety
/// The strings are UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_address_bar(
    ui: &mut FiberUi,
    height: f32,
    start: f32,
    host: *const c_char,
    rest: *const c_char,
    warning: *const c_char,
) {
    let (host, rest, warning) = unsafe { (string(host), string(rest), string(warning)) };
    ui.host.update(|ui| ui.address_bar = AddressBar { height, start, host, rest, warning });
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_split_sides(
    ui: &mut FiberUi,
    gap: FiberUiRect,
    other: FiberUiRect,
    stand_in: c_int,
) {
    let stand_in = match stand_in {
        1 => StandIn::NewTab,
        2 => StandIn::Incognito,
        _ => StandIn::None,
    };
    let (gap, beside) = (gap.into(), (other.into(), stand_in));
    let state = &ui.host.rt.state;
    if state.page.gap != gap || state.beside != beside {
        ui.host.update(|ui| (ui.page.gap, ui.beside) = (gap, beside));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_alone(ui: &mut FiberUi, alone: bool) {
    ui.host.update(|ui| ui.set_alone(alone));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_loading(ui: &mut FiberUi, loading: bool, progress: f32) {
    ui.host.update_page(|page| page.set_loading(loading, progress));
}

/// # Safety
/// `text` is a UTF-8 C string, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_status(ui: &mut FiberUi, text: *const c_char) {
    let text = (!text.is_null()).then(|| unsafe { string(text) });
    ui.host.update_page(|page| match text {
        Some(text) => page.set_status(&text),
        None => page.hide_status(),
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_point_at_page(ui: &mut FiberUi, x: f32, y: f32) {
    ui.host.rt.state.peek.pointer = (x, y);
    ui.host.rt.state.tabs.pointer = (x, y);
    ui.host.rt.state.edge.pointer = (x, y);
    ui.host.update_page(|page| page.point((x, y)));
}

#[repr(C)]
pub struct FiberUiListItem {
    text: *const c_char,
    detail: *const c_char,
}

#[repr(C)]
pub struct FiberUiField {
    placeholder: *const c_char,
    text: *const c_char,
    password: bool,
}

#[repr(C)]
pub struct FiberUiButton {
    id: c_int,
    title: *const c_char,
    role: c_int,
}

#[repr(C)]
pub struct FiberUiPrompt {
    topic: c_int,
    icon: *const u8,
    icon_size: u32,
    eyebrow: *const c_char,
    title: *const c_char,
    message: *const c_char,
    list_heading: *const c_char,
    items: *const FiberUiListItem,
    item_count: usize,
    choices: *const FiberUiListItem,
    choice_count: usize,
    fields: *const FiberUiField,
    field_count: usize,
    checkbox: *const c_char,
    lists_downloads: bool,
    buttons: *const FiberUiButton,
    button_count: usize,
}

/// # Safety
/// `prompt` has everything `fiber_ui.h` says it has.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_show_prompt(
    ui: &mut FiberUi,
    id: i32,
    tab: i32,
    prompt: &FiberUiPrompt,
) {
    let role = |role| match role {
        0 => Role::Default,
        1 => Role::Confirm,
        2 => Role::Cancel,
        _ => Role::Other,
    };
    let content = unsafe {
        let list = items(prompt.items, prompt.item_count).iter();
        let choices = items(prompt.choices, prompt.choice_count).iter();
        let fields = items(prompt.fields, prompt.field_count).iter();
        let buttons = items(prompt.buttons, prompt.button_count).iter();
        Content {
            icon: favicon(prompt.icon, prompt.icon_size),
            topic: Topic::from_index(prompt.topic),
            eyebrow: string(prompt.eyebrow),
            title: string(prompt.title),
            message: string(prompt.message),
            list_heading: string(prompt.list_heading),
            list: list.map(|item| (string(item.text), string(item.detail))).collect(),
            choices: choices.map(|item| (string(item.text), string(item.detail))).collect(),
            fields: fields
                .map(|field| Field {
                    placeholder: string(field.placeholder),
                    text: string(field.text),
                    is_password: field.password,
                })
                .collect(),
            checkbox: string(prompt.checkbox),
            lists_downloads: prompt.lists_downloads,
            buttons: buttons
                .map(|button| Button {
                    id: button.id,
                    title: string(button.title),
                    role: role(button.role),
                })
                .collect(),
        }
    };
    ui.host.update(|ui| ui.prompts.show(id, (tab != 0).then_some(tab), content));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_close_prompt(ui: &mut FiberUi, id: i32) {
    ui.host.update(|ui| ui.prompts.close(id));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_shown_prompt(ui: &mut FiberUi) -> i32 {
    ui.host.known().prompts.shown().unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_prompt_field(ui: &mut FiberUi, id: i32, field: usize) -> *const c_char {
    let text = ui.state().prompts.field_text(id, field).unwrap_or_default();
    ui.lent_text = CString::new(text).unwrap_or_default();
    ui.lent_text.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_prompt_choice(ui: &mut FiberUi, id: i32) -> c_int {
    let choice = ui.host.known().prompts.choice(id);
    choice.and_then(|choice| choice.try_into().ok()).unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_prompt_checked(ui: &mut FiberUi, id: i32) -> bool {
    ui.host.known().prompts.is_checked(id)
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_show_passthrough(ui: &mut FiberUi, shown: bool) {
    ui.host.update(|ui| ui.passthrough.set_shown(shown));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_hold_escape(ui: &mut FiberUi, held: bool) {
    ui.host.update(|ui| ui.passthrough.hold(held));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_show_find(ui: &mut FiberUi, open: bool) {
    ui.host.update(|ui| ui.show_find(open));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_focus_find(ui: &mut FiberUi, select_all: bool) {
    ui.host.update(|ui| {
        if select_all {
            ui.find.select_all();
        }
        ui.take_keyboard(Keyboard::Find);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_finds(ui: &mut FiberUi) -> bool {
    ui.host.known().finds()
}

/// # Safety
/// `text` is a UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_find_text(
    ui: &mut FiberUi,
    text: *const c_char,
    selection_start: usize,
    selection_end: usize,
) {
    let text = unsafe { string(text) };
    ui.host.update(|ui| ui.find.set(&text, (selection_start, selection_end)));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_matches(ui: &mut FiberUi, count: c_int, active: c_int) {
    let matches = u32::try_from(count).ok().map(|count| (count, active.max(0) as u32));
    ui.host.update(|ui| ui.find.matches = matches);
}

#[repr(C)]
pub struct FiberUiMenuItem {
    id: c_int,
    title: *const c_char,
    enabled: bool,
    checked: bool,
    items: *const FiberUiMenuItem,
    item_count: usize,
}

/// # Safety
/// `menu` has everything `fiber_ui.h` says it has.
unsafe fn entries(menu: &[FiberUiMenuItem]) -> Vec<Entry> {
    let entry = |item: &FiberUiMenuItem| unsafe {
        match (item.id, item.item_count) {
            (..0, _) => Entry::Separator,
            (id, 0) => Entry::Choice(Choice {
                id,
                title: string(item.title),
                enabled: item.enabled,
                checked: item.checked,
                hidden: false,
            }),
            (_, count) => Entry::Items(string(item.title), entries(items(item.items, count))),
        }
    };
    menu.iter().map(entry).collect()
}

/// # Safety
/// `menu` points to `count` of them, with everything `fiber_ui.h` says they have.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_show_menu(
    ui: &mut FiberUi,
    x: f32,
    y: f32,
    menu: *const FiberUiMenuItem,
    count: usize,
) {
    let entries = unsafe { entries(items(menu, count)) };
    ui.host.show_menu((x, y), entries);
}

/// # Safety
/// `title` is a UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_update_menu_item(
    ui: &mut FiberUi,
    id: c_int,
    title: *const c_char,
    enabled: bool,
    hidden: bool,
) {
    let title = unsafe { string(title) };
    ui.host.update(|ui| {
        ui.menu.update(Choice { id, title, enabled, hidden, checked: false });
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_close_menu(ui: &mut FiberUi) {
    ui.host.update(|ui| ui.menu.close());
}

fn again(action: c_int) -> Again {
    if action == 0 { Again::CloseWindow } else { Again::ClosePeek }
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_say_again(ui: &mut FiberUi, action: c_int) {
    ui.host.update(|ui| ui.notices.say_again(again(action)));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_says_again(ui: &mut FiberUi, action: c_int) -> bool {
    ui.host.known().notices.says_again(again(action))
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_show_opened_tab(ui: &mut FiberUi, tab: i32, from: i32) {
    // Unless it opened in front, as its page then shows where it is by coming in.
    ui.host.update(|ui| {
        if ui.is_on(from) {
            ui.edge.show(tab, from);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_has_panel(ui: &mut FiberUi) -> bool {
    ui.host.known().has_panel()
}

#[repr(C)]
pub struct FiberUiCrash {
    title: *const c_char,
    message: *const c_char,
    suggestions: *const *const c_char,
    suggestion_count: usize,
    code: *const c_char,
    button: *const c_char,
    help: *const c_char,
}

/// # Safety
/// `crash` has everything `fiber_ui.h` says it has, or is null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_stand_in(
    ui: &mut FiberUi,
    kind: c_int,
    crash: *const FiberUiCrash,
) {
    let words = |crash: &FiberUiCrash| unsafe {
        let suggestions = items(crash.suggestions, crash.suggestion_count).iter();
        Crash {
            title: string(crash.title),
            message: string(crash.message),
            suggestions: suggestions.map(|line| string(*line)).collect(),
            code: string(crash.code),
            button: string(crash.button),
            help: string(crash.help),
        }
    };
    let stand_in = match (kind, unsafe { crash.as_ref() }) {
        (1, _) => StandIn::NewTab,
        (2, _) => StandIn::Incognito,
        (3, Some(crash)) => StandIn::Crash(words(crash)),
        _ => StandIn::None,
    };
    if ui.host.rt.state.stand_in != stand_in {
        ui.host.update(|ui| ui.stand_in = stand_in);
    }
}

/// # Safety
/// `extension` is a UTF-8 C string, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_popup(
    ui: &mut FiberUi,
    extension: *const c_char,
    width: f32,
    height: f32,
) {
    let popup = (!extension.is_null())
        .then(|| Popup { extension: unsafe { string(extension) }, size: (width, height) });
    ui.host.update(|ui| ui.popup = popup);
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_popup(ui: &mut FiberUi, page: &mut FiberUiPanel) -> bool {
    let place = ui.host.popup_page();
    if let Some((rect, opacity)) = place {
        *page = FiberUiPanel::new(rect, popup::RADIUS - popup::RIM, opacity);
    }
    place.is_some()
}

impl From<FiberUiRect> for Rect {
    fn from(FiberUiRect { x, y, width, height }: FiberUiRect) -> Self {
        Self { x, y, w: width, h: height }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_peek(
    ui: &mut FiberUi,
    tab: i32,
    how: c_int,
    page: FiberUiRect,
    card: FiberUiRect,
) {
    let how = match how {
        1 => How::Opened,
        2 => How::Expanded,
        3 => How::Closed,
        _ => How::AtOnce,
    };
    let tab = (tab != 0).then_some(tab);
    ui.host.update(|ui| ui.peek.set(tab, how, page.into(), card.into()));
}

/// # Safety
/// `pixels` points to `width` by `height` of them, or either is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_peek_snapshot(
    ui: &mut FiberUi,
    pixels: *const u8,
    width: u32,
    height: u32,
) {
    ui.host.rt.state.peek.set_snapshot(unsafe { picture(pixels, width, height) });
}

/// # Safety
/// `pixels` points to `width` times `height` of them, or either is 0.
unsafe fn picture(pixels: *const u8, width: u32, height: u32) -> Option<Pixels> {
    let mut pixels = unsafe { items(pixels, (width * height * 4) as usize) }.to_vec();
    pixels.chunks_exact_mut(4).for_each(|pixel| pixel.swap(0, 2));
    (!pixels.is_empty()).then(|| Pixels::from_rgba(width, height, pixels))
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_begin_swipe(ui: &mut FiberUi, back: bool) -> bool {
    let mut held = false;
    ui.host.update(|ui| held = ui.swipe.begin(back));
    held
}

#[repr(C)]
pub struct FiberUiBytes {
    data: *const u8,
    size: usize,
}

#[repr(C)]
pub struct FiberUiSwipePage {
    strips: *const FiberUiBytes,
    strip_count: usize,
    strip_height: u32,
    pixel_height: u32,
    blur: *const u8,
    blur_width: u32,
    blur_height: u32,
    width: f32,
    height: f32,
}

/// # Safety
/// `before` and `after` are null or have everything `fiber_ui.h` says they have.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_swipe_pages(
    ui: &mut FiberUi,
    before: *const FiberUiSwipePage,
    after: *const FiberUiSwipePage,
) {
    let look = |page: *const FiberUiSwipePage| {
        let page = unsafe { page.as_ref() }?;
        let strips = unsafe { items(page.strips, page.strip_count) }.iter();
        Some(Look {
            strips: strips.map(|strip| unsafe { items(strip.data, strip.size) }).collect(),
            strip_height: page.strip_height,
            pixel_height: page.pixel_height,
            blur: unsafe { picture(page.blur, page.blur_width, page.blur_height) },
            size: (page.width, page.height),
        })
    };
    let (before, after) = (look(before), look(after));
    let swipe = &mut ui.host.rt.state.swipe;
    swipe.set_pages(before, after);
    if swipe.is_shown() {
        ui.host.update(|_| ());
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_fingers_moved(ui: &mut FiberUi, x: f32) {
    ui.host.fingers_moved(x);
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_fingers_lifted(ui: &mut FiberUi) {
    ui.host.fingers_lifted();
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_end_swipe(ui: &mut FiberUi) {
    ui.host.update(|ui| ui.swipe.end());
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_swipe(ui: &mut FiberUi, offset: &mut f32) -> bool {
    let Ui { swipe, page, .. } = ui.host.known();
    *offset = crate::swipe::snapped(swipe.offset() * page.place().0.w);
    swipe.is_shown()
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_peek(
    ui: &mut FiberUi,
    card: &mut FiberUiPanel,
    cover: &mut f32,
) -> bool {
    let frame = ui.host.peek_frame();
    if let Some(frame) = &frame {
        *cover = frame.cover;
        *card = frame.card.map_or(FiberUiPanel::new([0.; 4], 0., 0.), |(rect, opacity)| {
            FiberUiPanel::new(rect, CARD_RADIUS, opacity)
        });
    }
    frame.is_some()
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_move_column(
    ui: &mut FiberUi,
    how: c_int,
    down: bool,
    area: FiberUiRect,
    left_from: i32,
    pin: c_int,
    left_pin: c_int,
) {
    let how = match how {
        0 => column::How::Switched,
        1 => column::How::Closed,
        2 => column::How::Reopened,
        3 => column::How::Opened,
        _ => column::How::Dropped,
    };
    let left_from = (left_from != 0).then_some(left_from);
    let pins = usize::try_from(left_pin).ok().zip(usize::try_from(pin).ok());
    ui.host.update(|ui| {
        let way = pins.map(|(from, to)| ui.tabs.way_between_pins(from, to));
        ui.column.go(how, way.unwrap_or(Way::vertical(down)), area.into(), left_from);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_stop_column(ui: &mut FiberUi) {
    ui.host.update(|ui| ui.column.stop());
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_new_tab_from(ui: &mut FiberUi, tab: i32) {
    let from = (tab != 0).then_some(tab);
    if ui.host.rt.state.new_tab_from != from {
        ui.host.update(|ui| ui.new_tab_from = from);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_column(
    ui: &mut FiberUi,
    front: &mut FiberUiPanel,
    left: &mut FiberUiPanel,
) -> bool {
    let panel =
        |Placed { rect: Rect { x, y, w, h }, radius }| FiberUiPanel::new([x, y, w, h], radius, 1.);
    let frame = ui.host.known().column.frame();
    if let Some(frame) = &frame {
        *front = panel(frame.front);
        *left = frame.left.map_or(FiberUiPanel::new([0.; 4], 0., 0.), panel);
    }
    frame.is_some()
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_back(
    ui: &mut FiberUi,
    active: &mut FiberUiPanel,
    shown: &mut FiberUiPanel,
    split: &mut FiberUiPanel,
) -> bool {
    let back = &ui.host.known().back;
    let places = back.places();
    let panel = |placed: Option<Placed>| match placed {
        Some(Placed { rect, radius }) => {
            let Rect { x, y, w, h } = rect;
            FiberUiPanel::new([x, y, w, h], radius, back.opacity(rect))
        }
        None => FiberUiPanel::new([0.; 4], 0., 0.),
    };
    if let Some([first, second]) = places {
        (*active, *shown, *split) = (panel(first), panel(second), panel(back.split_place()));
    }
    places.is_some()
}

#[repr(C)]
pub struct FiberUiCard {
    key: *const c_char,
    tab: i32,
    place: FiberUiPanel,
    picture: f32,
    dimming: f32,
    edge: f32,
    shadow: f32,
    behind: bool,
}

/// # Safety
/// `cards` has room for `capacity` of them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_cards(
    ui: &mut FiberUi,
    cards: *mut FiberUiCard,
    capacity: usize,
) -> usize {
    let state = ui.host.known();
    let sheets = [column::sheets(&state.column), back::sheets(&state.back)].concat();
    ui.card_keys =
        sheets.iter().map(|sheet| CString::new(sheet.key.as_str()).unwrap_or_default()).collect();
    let all = sheets.iter().zip(&ui.card_keys).take(capacity);
    let count = sheets.len().min(capacity);
    for (index, (sheet, key)) in all.enumerate() {
        let Placed { rect: Rect { x, y, w, h }, radius } = sheet.placed;
        let card = FiberUiCard {
            key: key.as_ptr(),
            tab: sheet.tab.unwrap_or_default(),
            place: FiberUiPanel::new([x, y, w, h], radius, sheet.opacity),
            picture: sheet.picture,
            dimming: sheet.dimming,
            edge: sheet.edge,
            shadow: sheet.shadow,
            behind: sheet.is_behind,
        };
        unsafe { cards.add(index).write(card) };
    }
    count
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_backdrop(ui: &mut FiberUi) -> i32 {
    ui.host.known().back.backdrop().map_or(0, |tab| tab.unwrap_or(-1))
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_card_share(ui: &mut FiberUi) -> f32 {
    ui.host.known().back.card_share()
}

/// # Safety
/// `tabs` has room for `capacity` of them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_near_tabs(
    ui: &mut FiberUi,
    tabs: *mut i32,
    capacity: usize,
    in_sight: &mut usize,
) -> usize {
    let state = ui.host.known();
    let (near, seen) = state.back.near(&state.tabs, capacity);
    *in_sight = seen;
    unsafe { std::ptr::copy_nonoverlapping(near.as_ptr(), tabs, near.len()) };
    near.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_keep_page(ui: &mut FiberUi, tab: i32) {
    ui.host.update(|ui| ui.back.keep_page(tab));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_page_drawn(ui: &mut FiberUi, tab: i32) {
    ui.host.update(|ui| ui.back.set_drawn(tab));
}

#[repr(C)]
pub struct FiberUiExtensionWindow {
    title: *const c_char,
    site: *const c_char,
    icon: *const u8,
    icon_size: u32,
    width: f32,
    height: f32,
}

/// # Safety
/// `window` has everything `fiber_ui.h` says it has, or is null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_extension_window(
    ui: &mut FiberUi,
    id: i32,
    window: *const FiberUiExtensionWindow,
) {
    let window = unsafe { window.as_ref() }.map(|window| unsafe {
        Window {
            title: string(window.title),
            site: string(window.site),
            icon: favicon(window.icon, window.icon_size),
            size: (window.width, window.height),
        }
    });
    ui.host.update(|ui| match window {
        Some(window) => ui.bubbles.set_window(id, window),
        None => ui.bubbles.remove(id),
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_show_extension_window(ui: &mut FiberUi, id: i32, open: bool) {
    ui.host.update(|ui| ui.bubbles.show(id, open));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_extension_window(
    ui: &mut FiberUi,
    id: i32,
    page: &mut FiberUiPanel,
) -> bool {
    let place = ui.host.extension_page(id);
    if let Some((Rect { x, y, w, h }, opacity)) = place {
        *page = FiberUiPanel::new([x, y, w, h], PAGE_RADIUS, opacity);
    }
    place.is_some()
}
