//! Fiber's UI, drawn with Rune. Chromium hosts it through `fiber_ui.h`.

pub mod accessibility;
pub mod address_bar;
pub mod bubbles;
#[cfg(target_os = "linux")]
mod buffer;
pub mod column;
pub mod ffi;
pub mod find;
pub mod host;
mod icons;
#[cfg(target_os = "macos")]
mod layer;
pub mod mark;
pub mod menu;
pub mod notice;
pub mod omnibar;
pub mod page;
pub mod palette;
pub mod panel;
pub mod passthrough;
pub mod peek;
pub mod popup;
pub mod profiles;
pub mod prompt;
pub mod rect;
pub mod sample;
pub mod stand_in;
mod style;
pub mod swipe;
pub mod tabs;
mod track;
pub mod ui;
mod wake;
