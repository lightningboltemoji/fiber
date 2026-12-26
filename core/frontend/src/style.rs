//! What the panels share.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use rune::{Color, El, Tx, tok::TextStyle};

use crate::{rect::Rect, ui::Ui};

/// Over what the browser has blurred.
const GLASS: u32 = 0x1c1c20a6;
/// Over native glass, which a white page would have too bright for white words.
const NATIVE_GLASS: u32 = 0x1c1c2080;
/// For what goes over other panels, which the browser's glass is all under.
pub const OVERLAP_GLASS: u32 = 0x26262bd9;
pub const OVERLAP_BLUR: f32 = 24.;
pub const BORDER: u32 = 0xffffff2e;
pub const ACCENT_TEXT: u32 = 0xffffffe6;

/// Whether the browser has glass of its own under the panels, with its own shade and edges, rather
/// than only a blur.
static HAS_NATIVE_GLASS: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "macos")]
pub fn use_native_glass() {
    HAS_NATIVE_GLASS.store(true, Ordering::Relaxed);
}

pub fn has_native_glass() -> bool {
    HAS_NATIVE_GLASS.load(Ordering::Relaxed)
}

/// Blue, unless the desktop has one.
static ACCENT: AtomicU32 = AtomicU32::new(0x3d8bff);

/// Whether it's another one than before.
pub fn set_accent(rgb: u32) -> bool {
    ACCENT.swap(rgb, Ordering::Relaxed) != rgb
}

pub fn accent(alpha: u32) -> Color {
    rgba(ACCENT.load(Ordering::Relaxed) << 8 | alpha)
}

/// Under what's selected in a list.
pub fn selection_fill() -> Color {
    accent(0xb3)
}

fn unless_native(hex: u32) -> Color {
    if has_native_glass() { Color::TRANSPARENT } else { rgba(hex) }
}

/// Of black over the page, which has to be under native glass, and so is the browser's to draw then
/// (`Host::shades()`).
pub fn shade(opacity: f32) -> Color {
    let a = if has_native_glass() { 0. } else { opacity };
    Color { a, ..Color::BLACK }
}

pub fn glass_fill() -> Color {
    rgba(if has_native_glass() { NATIVE_GLASS } else { GLASS })
}

/// For what's over a page that's darkened already.
pub fn shaded_glass_fill() -> Color {
    unless_native(GLASS)
}

pub fn glass_border() -> Color {
    unless_native(BORDER)
}

/// Rune's colors are linear.
pub fn rgba(hex: u32) -> Color {
    let [r, g, b, a] = hex.to_be_bytes().map(|c| f32::from(c) / 255.);
    let linear = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    Color { r: linear(r), g: linear(g), b: linear(b), a }
}

pub fn place(el: El, rect: Rect) -> El {
    el.absolute(rect.x, rect.y).size(rect.w, rect.h)
}

pub fn weigh(style: TextStyle, weight: f32) -> TextStyle {
    TextStyle { weight, ..style }
}

pub fn ink(alpha: u32) -> Color {
    rgba(0xffffff00 | alpha)
}

pub fn glass(el: El, radius: f32) -> El {
    el.radius(radius).fill(shaded_glass_fill()).border(1., glass_border())
}

/// For what follows the pointer: nothing is drawn again for a move that `changes` nothing.
pub fn moved(changes: bool, tx: &mut Tx) {
    if !changes {
        tx.live_only();
    }
}

/// Keeps presses between what's on it from what's behind it.
pub fn solid(el: El) -> El {
    el.on_press(|_: &mut Ui| {}).on_secondary_press(|_: &mut Ui, _, _| {})
}
