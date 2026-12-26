//! The profile switcher.

use std::ffi::{c_char, c_int};

use super::{FiberUi, favicon, items, string};
use crate::profiles::{Avatar, Import, Profile, Source};

#[repr(C)]
pub struct FiberUiAvatar {
    index: c_int,
    label: *const c_char,
    pixels: *const u8,
    size: u32,
}

#[repr(C)]
pub struct FiberUiProfile {
    id: *const c_char,
    name: *const c_char,
    avatar: c_int,
    current: bool,
}

/// # Safety
/// `avatars` points to `count` of them, with everything `fiber_ui.h` says they have.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_avatars(
    ui: &mut FiberUi,
    avatars: *const FiberUiAvatar,
    count: usize,
    chosen: c_int,
    making_one: bool,
) {
    let avatars = unsafe { items(avatars, count) }
        .iter()
        .map(|avatar| Avatar {
            index: avatar.index,
            label: unsafe { string(avatar.label) },
            pixels: unsafe { favicon(avatar.pixels, avatar.size) },
        })
        .collect();
    ui.host.update(|ui| ui.profiles.set_avatars(avatars, chosen, making_one));
}

/// # Safety
/// `profiles` points to `count` of them, with everything `fiber_ui.h` says they have.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_profiles(
    ui: &mut FiberUi,
    profiles: *const FiberUiProfile,
    count: usize,
) {
    let profiles = unsafe { items(profiles, count) }
        .iter()
        .map(|profile| Profile {
            id: unsafe { string(profile.id) },
            name: unsafe { string(profile.name) },
            avatar: profile.avatar,
            is_current: profile.current,
        })
        .collect();
    ui.host.update(|ui| ui.profiles.set_profiles(profiles));
}

#[repr(C)]
pub struct FiberUiImportSource {
    name: *const c_char,
    detail: *const c_char,
    avatar: c_int,
    picture: *const u8,
    picture_size: u32,
}

/// # Safety
/// `from` is a UTF-8 C string, and `sources` points to `count` of them, with everything
/// `fiber_ui.h` says they have.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_import_sources(
    ui: &mut FiberUi,
    from: *const c_char,
    sources: *const FiberUiImportSource,
    count: usize,
) {
    let from = unsafe { string(from) };
    let sources = unsafe { items(sources, count) }
        .iter()
        .map(|source| Source {
            name: unsafe { string(source.name) },
            detail: unsafe { string(source.detail) },
            avatar: source.avatar,
            picture: unsafe { favicon(source.picture, source.picture_size) },
        })
        .collect();
    ui.host.update(|ui| ui.profiles.set_sources(from, sources));
}

/// # Safety
/// `text` is a UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_import_state(
    ui: &mut FiberUi,
    text: *const c_char,
    failed: bool,
) {
    let text = unsafe { string(text) };
    let import = if failed { Import::Failed(text) } else { Import::Running(text) };
    ui.host.update(|ui| ui.profiles.set_import(import));
}
