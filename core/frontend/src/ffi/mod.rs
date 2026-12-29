//! The C interface in `fiber_ui.h`.

mod accessibility;
#[cfg(target_os = "linux")]
mod buffers;
mod events;
#[cfg(target_os = "macos")]
mod layer;
mod omnibar;
mod over_page;
mod palette;
mod profiles;
mod tabs;

use std::{
    cell::Cell,
    collections::HashMap,
    ffi::{CStr, CString, c_char, c_int, c_void},
    hash::{DefaultHasher, Hash, Hasher},
    slice,
    sync::Arc,
};

use rune::{Cursor, GesturePhase, Gpu, Key, Mods, Pixels};

#[cfg(target_os = "linux")]
use crate::buffer::Buffers as Target;
#[cfg(target_os = "macos")]
use crate::layer::Layer as Target;
use crate::{
    host::{Host, Shade},
    ui::{Front, Ui},
    wake::Waker,
};

pub struct FiberUi {
    host: Host,
    scale: f32,
    target: Target,
    event_text: [CString; 2],
    lent_text: CString,
    /// Of the last cards the browser was told of.
    card_keys: Vec<CString>,
    waker: Waker,
    favicons: Favicons,
    told: accessibility::Told,
}

/// What came of asking for a frame.
#[repr(C)]
pub enum FiberUiFrame {
    Same,
    Waits,
    Moved,
    Drew,
}

/// The browser's.
#[derive(Clone, Copy)]
struct Callbacks {
    changed: extern "C" fn(*mut c_void),
    wake: extern "C" fn(*mut c_void),
    data: *mut c_void,
}

impl FiberUi {
    fn new(gpu: Gpu, target: Target, size: (f32, f32), scale: f32, browser: Callbacks) -> Self {
        let Callbacks { changed, wake, data } = browser;
        let mut host = Host::new(gpu, size, scale);
        host.on_change = Box::new(move || changed(data));
        let waker = Waker::new(wake, data);
        let palette_waker = waker.clone();
        host.rt.state.palette.wake = Arc::new(move || palette_waker.wake_in(Some(0.)));
        let (waiting_waker, waits) = (waker.clone(), Cell::new(false));
        host.on_wait = Box::new(move |wait| {
            // Which is mostly never, again.
            if waits.replace(wait.is_some()) || wait.is_some() {
                waiting_waker.wake_in(wait);
            }
        });
        let mut this = Self {
            host,
            scale,
            target,
            event_text: Default::default(),
            lent_text: Default::default(),
            card_keys: vec![],
            waker,
            favicons: Favicons::default(),
            told: Default::default(),
        };
        this.size_target(size);
        this
    }

    fn size_target(&mut self, (width, height): (f32, f32)) {
        let pixels = |length: f32| (length * self.scale).ceil() as u32;
        self.target.set_size((pixels(width), pixels(height)));
    }

    /// As the last updates have it, laid out.
    fn state(&mut self) -> &mut Ui {
        self.host.catch_up();
        &mut self.host.rt.state
    }
}

/// # Safety
/// `text` is a UTF-8 C string.
unsafe fn string(text: *const c_char) -> String {
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}

/// # Safety
/// `items` points to `count` of them, or `count` is 0.
unsafe fn items<'a, T>(items: *const T, count: usize) -> &'a [T] {
    if count == 0 { &[] } else { unsafe { slice::from_raw_parts(items, count) } }
}

/// # Safety
/// `pixels` points to a square of them, `side` wide, or `side` is 0.
unsafe fn favicon(pixels: *const u8, side: u32) -> Option<Pixels> {
    let mut pixels = unsafe { items(pixels, (side * side * 4) as usize) }.to_vec();
    pixels.chunks_exact_mut(4).for_each(|pixel| pixel.swap(0, 2));
    (side > 0).then(|| Pixels::from_rgba(side, side, pixels))
}

/// By what they're of, so that ones sent again aren't uploaded again.
#[derive(Default)]
struct Favicons(HashMap<u64, Pixels>);

impl Favicons {
    /// # Safety
    /// As `favicon`.
    unsafe fn get(&mut self, pixels: *const u8, side: u32) -> Option<Pixels> {
        let mut hasher = DefaultHasher::new();
        unsafe { items(pixels, (side * side * 4) as usize) }.hash(&mut hasher);
        if side == 0 {
            return None;
        }
        let new = || unsafe { favicon(pixels, side) }.expect("it has a size");
        Some(self.0.entry(hasher.finish()).or_insert_with(new).clone())
    }
}

fn log<T>(result: Result<T, String>) -> Option<T> {
    result.inspect_err(|error| eprintln!("fiber_ui: {error}")).ok()
}

fn open_gpu() -> Option<Gpu> {
    let gpu = log(Gpu::try_new(Gpu::instance(), None))?;
    eprintln!("fiber_ui: drawing with {} (Rune)", gpu.adapter.get_info().name);
    Some(gpu)
}

/// # Safety
/// `ui` is from `fiber_ui_new`, and isn't used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_free(ui: *mut FiberUi) {
    drop(unsafe { Box::from_raw(ui) });
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_run_tasks(ui: &mut FiberUi) {
    ui.host.tick();
    ui.host.catch_up();
    ui.waker.wake_in(ui.host.next_wake(false));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_has_lost_gpu(ui: &mut FiberUi) -> bool {
    ui.host.has_lost_gpu()
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_size(ui: &mut FiberUi, width: f32, height: f32, scale: f32) {
    if ui.host.has_lost_gpu()
        && let Some(gpu) = open_gpu()
    {
        log(ui.target.set_gpu(&gpu));
        ui.host.set_gpu(gpu);
    }
    ui.scale = scale;
    ui.size_target((width, height));
    ui.host.set_size((width, height), scale);
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_reduced_motion(ui: &mut FiberUi, reduced: bool) {
    ui.host.set_reduced_motion(reduced);
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_accent(ui: &mut FiberUi, rgb: u32) {
    ui.host.set_accent(rgb);
}

#[repr(C)]
pub struct FiberUiPanel {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
    opacity: f32,
}

impl FiberUiPanel {
    fn new([x, y, width, height]: [f32; 4], radius: f32, opacity: f32) -> Self {
        Self { x, y, width, height, radius, opacity }
    }
}

/// # Safety
/// `panels` has room for `capacity` of them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_panels(
    ui: &mut FiberUi,
    panels: *mut FiberUiPanel,
    capacity: usize,
) -> usize {
    let glass = ui.host.glass();
    let count = glass.len().min(capacity);
    for (i, (rect, radius, opacity)) in glass.into_iter().take(count).enumerate() {
        unsafe { panels.add(i).write(FiberUiPanel::new(rect, radius, opacity)) };
    }
    count
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FiberUiRect {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

#[repr(C)]
pub struct FiberUiShade {
    rect: FiberUiRect,
    radius: f32,
    blur: f32,
    opacity: f32,
}

impl From<Shade> for FiberUiShade {
    fn from(Shade { rect: [x, y, width, height], radius, blur, opacity }: Shade) -> Self {
        Self { rect: FiberUiRect { x, y, width, height }, radius, blur, opacity }
    }
}

/// # Safety
/// `shades` has room for `capacity` of them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_shades(
    ui: &mut FiberUi,
    shades: *mut FiberUiShade,
    capacity: usize,
) -> usize {
    let all = ui.host.shades();
    let count = all.len().min(capacity);
    for (i, shade) in all.into_iter().take(count).enumerate() {
        unsafe { shades.add(i).write(shade.into()) };
    }
    count
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_blur_pool(ui: &mut FiberUi, pool: &mut FiberUiShade) -> bool {
    let placed = ui.host.blur_pool();
    let is_placed = placed.is_some();
    if let Some(placed) = placed {
        *pool = placed.into();
    }
    is_placed
}

/// # Safety
/// `text` is a UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_compose(
    ui: &mut FiberUi,
    text: *const c_char,
    selection_start: usize,
    selection_end: usize,
) {
    ui.host.compose(&unsafe { string(text) }, (selection_start, selection_end));
}

/// The text around the caret, for an input method.
#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_typed_text(
    ui: &mut FiberUi,
    start: &mut usize,
    end: &mut usize,
) -> *const c_char {
    let state = ui.state();
    let (anchor, focus) = state.text_selection().unwrap_or_default();
    (*start, *end) = (anchor.min(focus), anchor.max(focus));
    let text = state.typed_in().map(|field| field.text.to_string()).unwrap_or_default();
    ui.lent_text = CString::new(text).unwrap_or_default();
    ui.lent_text.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_select(ui: &mut FiberUi, start: usize, end: usize) {
    ui.host.update(|ui| ui.select_text(start, end));
}

/// # Safety
/// `text` is a UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_commit(ui: &mut FiberUi, text: *const c_char) {
    ui.host.commit(&unsafe { string(text) });
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_caret(ui: &mut FiberUi, caret: &mut FiberUiPanel) -> bool {
    ui.host.catch_up();
    let area = ui.host.rt.ime_area();
    if let Some(area) = area {
        *caret = FiberUiPanel::new(area, 0., 1.);
    }
    area.is_some()
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_mouse(
    ui: &mut FiberUi,
    kind: c_int,
    x: f32,
    y: f32,
    shift: bool,
) -> bool {
    ui.host.rt.state.peek.pointer = (x, y);
    ui.host.rt.state.edge.pointer = (x, y);
    match kind {
        0 => ui.host.pointer_move(x, y),
        1 => ui.host.press(x, y, shift),
        2 => ui.host.pointer_up(x, y),
        _ => ui.host.right_button(kind == 3, x, y),
    }
}

/// `phase` is 0 for a wheel's notch, 1 for fingers starting, 2 moving and 3 lifting.
#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_scroll(
    ui: &mut FiberUi,
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    phase: c_int,
) {
    let phase = match phase {
        0 => None,
        1 => Some(GesturePhase::Began),
        2 => Some(GesturePhase::Moved),
        _ => Some(GesturePhase::Ended),
    };
    ui.host.scroll(x, y, (dx, dy), phase);
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_alt(ui: &mut FiberUi, held: bool) {
    ui.host.set_alt(held);
}

/// # Safety
/// `key` and `text` are UTF-8 C strings, or `text` is null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_key(
    ui: &mut FiberUi,
    key: *const c_char,
    text: *const c_char,
    command: bool,
    shift: bool,
    alt: bool,
) -> bool {
    let name = unsafe { string(key) };
    let text = (!text.is_null()).then(|| unsafe { string(text) });
    // Rune has the shortcuts' modifier as `cmd` everywhere.
    let mods =
        Mods { shift, alt, ctrl: command && !cfg!(target_os = "macos"), cmd: command, logo: false };
    let mut chars = name.chars();
    let key = match (name.as_str(), chars.next(), chars.next()) {
        ("enter", ..) => Key::Enter,
        ("backspace", ..) => Key::Backspace,
        ("delete", ..) => Key::Delete,
        ("left", ..) => Key::Left,
        ("right", ..) => Key::Right,
        ("up", ..) => Key::Up,
        ("down", ..) => Key::Down,
        ("home", ..) => Key::Home,
        ("end", ..) => Key::End,
        ("pageup", ..) => Key::PageUp,
        ("pagedown", ..) => Key::PageDown,
        ("escape", ..) => Key::Escape,
        ("tab", ..) => Key::Tab,
        (_, Some(c), None) if command => Key::Command(c),
        (_, Some(_), None) if alt => Key::Text(name),
        _ => match text {
            Some(text) => Key::Text(text),
            None => return false,
        },
    };
    ui.host.key(key, mods)
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_show(ui: &mut FiberUi, front: c_int) {
    let front = match front {
        1 => Front::Omnibar,
        2 => Front::Tabs,
        3 => Front::Profiles,
        4 => Front::Palette,
        _ => Front::Nothing,
    };
    ui.host.update(|ui| ui.show(front));
    if front == Front::Nothing {
        ui.host.forget_pointer();
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_shows_anything(ui: &mut FiberUi) -> bool {
    ui.host.known().shows_anything()
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_active_tab(ui: &mut FiberUi, tab: i32) {
    ui.host.update(|ui| ui.set_active_tab((tab != 0).then_some(tab)));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_focused(ui: &mut FiberUi, focused: bool) {
    ui.host.update(|ui| ui.set_focused(focused));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_active(ui: &mut FiberUi, active: bool) {
    ui.host.update(|ui| ui.prompts.set_active(active));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_types_password(ui: &mut FiberUi) -> bool {
    ui.host.known().prompts.is_typing_password()
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_selected_text(ui: &mut FiberUi) -> *const c_char {
    ui.lent_text = CString::new(ui.state().selected_text()).unwrap_or_default();
    ui.lent_text.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_cursor(ui: &mut FiberUi) -> c_int {
    ui.host.catch_up();
    match ui.host.rt.cursor() {
        Cursor::Pointer => 1,
        Cursor::Text => 2,
        _ => 0,
    }
}
