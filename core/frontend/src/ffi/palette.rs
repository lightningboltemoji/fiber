//! The command palette, and what it searches.

use std::{
    cell::RefCell,
    ffi::{c_char, c_int},
    rc::Rc,
};

use super::{
    Favicons, FiberUi, items, string,
    tabs::{FiberUiTab, to_tabs},
};
use crate::palette::{
    Command,
    index::{Index, Kind, Restorable, SharedIndex},
};

/// Shared by the windows of a profile.
pub struct FiberIndex {
    index: SharedIndex,
    favicons: Favicons,
}

#[repr(C)]
pub struct FiberUiPage {
    title: *const c_char,
    url: *const c_char,
}

#[repr(C)]
pub struct FiberUiRestorable {
    id: *const c_char,
    session: bool,
    date: f64,
    when: *const c_char,
    window_count: usize,
    pages: *const FiberUiPage,
    page_count: usize,
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_index_new() -> Box<FiberIndex> {
    let index = Rc::new(RefCell::new(Index::default()));
    Box::new(FiberIndex { index, favicons: Favicons::default() })
}

/// # Safety
/// `index` is from `fiber_index_new`, and isn't used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_index_free(index: *mut FiberIndex) {
    drop(unsafe { Box::from_raw(index) });
}

/// # Safety
/// `tabs` points to `count` of them, with everything `fiber_ui.h` says they have.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_index_set_tabs(
    index: &mut FiberIndex,
    tabs: *const FiberUiTab,
    count: usize,
) {
    let tabs = unsafe { to_tabs(tabs, count, &mut index.favicons) };
    index.index.borrow_mut().set_tabs(tabs);
}

/// # Safety
/// `text` is a UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_index_set_page_text(
    index: &mut FiberIndex,
    tab: i32,
    text: *const c_char,
) {
    index.index.borrow().set_page_text(tab, unsafe { string(text) });
}

/// # Safety
/// `restorables` points to `count` of them, with everything `fiber_ui.h` says they have.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_index_set_restorables(
    index: &mut FiberIndex,
    restorables: *const FiberUiRestorable,
    count: usize,
) {
    let restorables = unsafe { items(restorables, count) }.iter().map(|it| Restorable {
        id: unsafe { string(it.id) },
        kind: if it.session { Kind::EarlierSession } else { Kind::ClosedWindow },
        date: it.date,
        when: unsafe { string(it.when) },
        window_count: it.window_count,
        pages: unsafe { items(it.pages, it.page_count) }
            .iter()
            .map(|page| unsafe { (string(page.title), string(page.url)) })
            .collect(),
    });
    index.index.borrow_mut().set_restorables(restorables.collect());
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_index(ui: &mut FiberUi, index: &mut FiberIndex) {
    ui.host.rt.state.palette.index = Some(index.index.clone());
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_index_changed(ui: &mut FiberUi, is_text: bool) {
    ui.host.update(|ui| ui.palette.index_changed(is_text));
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_commands(ui: &mut FiberUi, commands: c_int) {
    let can_run = |command: &Command| commands & 1 << *command as c_int != 0;
    ui.host.rt.state.palette.commands = Command::ALL.into_iter().filter(can_run).collect();
}
