//! The omnibox.

use std::ffi::{c_char, c_int};

use super::{FiberUi, favicon, items, string};
use crate::omnibar::{Part, RichText, Suggestion};

/// # Safety
/// `text` is a UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_text(
    ui: &mut FiberUi,
    text: *const c_char,
    selection_start: usize,
    selection_end: usize,
) {
    let text = unsafe { string(text) };
    ui.host.update(|ui| ui.omnibar.set(&text, (selection_start, selection_end)));
}

/// # Safety
/// `label` is a UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_keyword(ui: &mut FiberUi, label: *const c_char) {
    let label = unsafe { string(label) };
    ui.host.update(|ui| ui.omnibar.keyword = label);
}

#[repr(C)]
pub struct FiberUiTextRun {
    start: u32,
    end: u32,
    style: u32,
}

#[repr(C)]
pub struct FiberUiSuggestion {
    kind: c_int,
    contents: *const c_char,
    detail: *const c_char,
    header: *const c_char,
    keyword: *const c_char,
    contents_runs: *const FiberUiTextRun,
    contents_run_count: usize,
    detail_runs: *const FiberUiTextRun,
    detail_run_count: usize,
    actions: *const *const c_char,
    action_count: usize,
    favicon: *const u8,
    favicon_size: u32,
    removable: bool,
    hidden: bool,
}

/// # Safety
/// `suggestions` points to `count` of them, with everything `fiber_ui.h` says they have.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_set_suggestions(
    ui: &mut FiberUi,
    suggestions: *const FiberUiSuggestion,
    count: usize,
) {
    let styled = |text, runs, count| unsafe {
        let runs: &[FiberUiTextRun] = items(runs, count);
        let runs = runs.iter().map(|run| (run.start as usize..run.end as usize, run.style));
        RichText::new(string(text), runs)
    };
    let suggestions = unsafe { items(suggestions, count) }
        .iter()
        .map(|suggestion| Suggestion {
            kind: suggestion.kind,
            contents: styled(
                suggestion.contents,
                suggestion.contents_runs,
                suggestion.contents_run_count,
            ),
            detail: styled(suggestion.detail, suggestion.detail_runs, suggestion.detail_run_count),
            header: unsafe { string(suggestion.header) },
            keyword: unsafe { string(suggestion.keyword) },
            favicon: unsafe { favicon(suggestion.favicon, suggestion.favicon_size) },
            actions: unsafe { items(suggestion.actions, suggestion.action_count) }
                .iter()
                .map(|title| unsafe { string(*title) })
                .collect(),
            is_removable: suggestion.removable,
            hidden: suggestion.hidden,
        })
        .collect();
    ui.host.update(|ui| ui.omnibar.suggestions = suggestions);
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_set_selected(ui: &mut FiberUi, index: c_int, part: c_int) {
    let part = match part {
        0 => Part::Row,
        1 => Part::Keyword,
        2 => Part::Remove,
        action => Part::Action((action - 3).max(0) as usize),
    };
    let selected = usize::try_from(index).ok().map(|index| (index, part));
    ui.host.update(|ui| ui.omnibar.selected = selected);
}
