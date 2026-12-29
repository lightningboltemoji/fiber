//! What the user did, for the browser to do something about.

use std::ffi::{CString, c_char, c_int};

use super::FiberUi;
use crate::{
    bubbles, find, menu,
    omnibar::{Contents, Event, Part},
    palette, peek, profiles,
    prompt::Ended,
    stand_in,
    tabs::{self, downloads::Action},
    ui::Ui,
};

#[repr(C)]
pub struct FiberUiEvent {
    kind: c_int,
    index: c_int,
    tab: i32,
    text: *const c_char,
    shelf: *const c_char,
    selection_start: usize,
    selection_end: usize,
    composing: bool,
}

/// `FIBER_UI_TEXT` on, in `fiber_ui.h`'s order.
#[derive(Clone, Copy, Default)]
enum Kind {
    #[default]
    Text,
    Move,
    Tab,
    Open,
    OpenAt,
    ClearKeyword,
    Close,
    Refuse,
    SelectTab,
    CloseTab,
    MoveTab,
    PinTab,
    OpenPin,
    ResetPin,
    UpdatePin,
    MovePin,
    Unpin,
    AddShelf,
    RenameShelf,
    RemoveShelf,
    KeepTab,
    MovePage,
    SplitTab,
    SplitCopy,
    EndSplit,
    SwapSplit,
    EditAddress,
    OpenDownload,
    ShowDownload,
    PauseDownload,
    ResumeDownload,
    CancelDownload,
    RetryDownload,
    KeepDownload,
    DeleteDownload,
    RemoveDownload,
    ClearDownloads,
    ShowDownloads,
    EndPrompt,
    Find,
    CloseFind,
    Choose,
    CloseMenu,
    ReloadCrashed,
    ExplainCrash,
    LeaveNewTab,
    RunExtension,
    PinExtension,
    ExtensionMenu,
    ManageExtensions,
    ExpandPeek,
    RemoveSuggestion,
    SwitchProfile,
    CreateProfile,
    RevealText,
    RunCommand,
    BringBack,
    EndPassthrough,
    DragDownload,
    ImportProfile,
    OpenExtensionWindow,
    CloseExtensionWindow,
    Swiped,
    Edit,
    ShowPage,
    GoToTab,
}

/// An event before its strings are C's.
#[derive(Default)]
struct Told {
    kind: Kind,
    index: c_int,
    tab: i32,
    text: String,
    shelf: String,
    selection: (usize, usize),
    composing: bool,
}

fn tell_omnibar(event: Event) -> Told {
    let told = |kind, index| Told { kind, index, ..Told::default() };
    match event {
        Event::Text(Contents { text, selection, composing }) => {
            Told { text, selection, composing, ..told(Kind::Text, 0) }
        }
        Event::Move(by) => told(Kind::Move, by),
        Event::Tab(by) => told(Kind::Tab, by),
        Event::Open(held) => {
            let is_command = held.cmd && cfg!(target_os = "macos");
            let held = [held.shift, held.ctrl, held.alt, is_command].map(c_int::from);
            let bits = held.iter().enumerate().map(|(bit, is_held)| is_held << bit);
            told(Kind::Open, bits.sum())
        }
        Event::OpenAt(index, part) => {
            let part = match part {
                Part::Row => 0,
                Part::Keyword => 1,
                Part::Remove => 2,
                Part::Action(action) => 3 + action as i32,
            };
            Told { tab: part, ..told(Kind::OpenAt, index as c_int) }
        }
        Event::Remove(index) => told(Kind::RemoveSuggestion, index as c_int),
        Event::ClearKeyword => told(Kind::ClearKeyword, 0),
        Event::Close => told(Kind::Close, 0),
        Event::Refuse => told(Kind::Refuse, 0),
    }
}

fn tell_tabs(event: tabs::Event) -> Told {
    use tabs::Event::*;
    let of_tab = |kind, tab| Told { kind, tab, ..Told::default() };
    let of_id = |kind, text| Told { kind, text, ..Told::default() };
    let of_shelf = |kind, shelf| Told { kind, shelf, ..Told::default() };
    match event {
        Refuse => of_tab(Kind::Refuse, 0),
        Select(tab) => of_tab(Kind::SelectTab, tab),
        GoTo(tab) => of_tab(Kind::GoToTab, tab),
        Close(tab) => of_tab(Kind::CloseTab, tab),
        Move(tab, before) => Told { index: before.unwrap_or(0), ..of_tab(Kind::MoveTab, tab) },
        PinTab(tab) => of_tab(Kind::PinTab, tab),
        OpenPin(id) => of_id(Kind::OpenPin, id),
        ResetPin(id) => of_id(Kind::ResetPin, id),
        UpdatePin(id) => of_id(Kind::UpdatePin, id),
        MovePin(id, to) => Told { index: to as c_int, ..of_id(Kind::MovePin, id) },
        Unpin(id) => of_id(Kind::Unpin, id),
        AddShelf(name) => Told { text: name, ..of_shelf(Kind::AddShelf, String::new()) },
        RenameShelf(shelf, name) => Told { text: name, ..of_shelf(Kind::RenameShelf, shelf) },
        RemoveShelf(shelf) => of_shelf(Kind::RemoveShelf, shelf),
        KeepTab(tab, shelf) => Told { tab, ..of_shelf(Kind::KeepTab, shelf) },
        MovePage(id, shelf) => {
            Told { text: id, ..of_shelf(Kind::MovePage, shelf.unwrap_or_default()) }
        }
        Split(tab, left) => Told { index: left, ..of_tab(Kind::SplitTab, tab) },
        SplitCopy(id, left) => Told { index: left, ..of_id(Kind::SplitCopy, id) },
        EndSplit => of_tab(Kind::EndSplit, 0),
        SwapSplit => of_tab(Kind::SwapSplit, 0),
        EditAddress => of_tab(Kind::EditAddress, 0),
        Dismiss => of_tab(Kind::Close, 0),
        Download(id, action) => {
            let kind = match action {
                Action::Open => Kind::OpenDownload,
                Action::DragOut => Kind::DragDownload,
                Action::ShowInFolder => Kind::ShowDownload,
                Action::Pause => Kind::PauseDownload,
                Action::Resume => Kind::ResumeDownload,
                Action::Cancel => Kind::CancelDownload,
                Action::Retry => Kind::RetryDownload,
                Action::Keep => Kind::KeepDownload,
                Action::Delete => Kind::DeleteDownload,
                Action::Remove => Kind::RemoveDownload,
            };
            of_id(kind, id)
        }
        ClearDownloads => of_tab(Kind::ClearDownloads, 0),
        ShowDownloads => of_tab(Kind::ShowDownloads, 0),
        RunExtension(id, in_menu) => {
            Told { index: in_menu.into(), ..of_id(Kind::RunExtension, id) }
        }
        PinExtension(id, pinned) => Told { index: pinned.into(), ..of_id(Kind::PinExtension, id) },
        ExtensionMenu(id, (x, y)) => Told {
            index: x.round() as c_int,
            tab: y.round() as i32,
            ..of_id(Kind::ExtensionMenu, id)
        },
        ManageExtensions => of_tab(Kind::ManageExtensions, 0),
    }
}

fn tell_peek(event: peek::Event) -> Told {
    let (kind, tab) = match event {
        peek::Event::Close(tab) => (Kind::CloseTab, tab),
        peek::Event::Expand(tab) => (Kind::ExpandPeek, tab),
    };
    Told { kind, tab, ..Told::default() }
}

fn tell_palette(event: palette::Event) -> Told {
    let told = |kind, text| Told { kind, text, ..Told::default() };
    match event {
        palette::Event::SelectTab(tab) => Told { tab, ..told(Kind::SelectTab, String::new()) },
        palette::Event::Reveal(tab, text) => Told { tab, ..told(Kind::RevealText, text) },
        palette::Event::Run(command) => {
            Told { index: command as c_int, ..told(Kind::RunCommand, String::new()) }
        }
        palette::Event::Restore(id, page) => {
            Told { index: page.map_or(-1, |page| page as c_int), ..told(Kind::BringBack, id) }
        }
        palette::Event::Close => told(Kind::Close, String::new()),
    }
}

fn tell_profiles(event: profiles::Event) -> Told {
    let told = |kind, text| Told { kind, text, ..Told::default() };
    match event {
        profiles::Event::Switch(id) => told(Kind::SwitchProfile, id),
        profiles::Event::Create(name, avatar) => {
            Told { index: avatar, ..told(Kind::CreateProfile, name) }
        }
        profiles::Event::Import(source) => {
            Told { index: source as c_int, ..told(Kind::ImportProfile, String::new()) }
        }
        profiles::Event::Close => told(Kind::Close, String::new()),
    }
}

fn tell_stand_in(event: stand_in::Event) -> Told {
    let kind = match event {
        stand_in::Event::OpenOmnibar => Kind::EditAddress,
        stand_in::Event::GoBack => Kind::LeaveNewTab,
        stand_in::Event::Button => Kind::ReloadCrashed,
        stand_in::Event::Help => Kind::ExplainCrash,
    };
    Told { kind, ..Told::default() }
}

fn tell_menu(event: menu::Event) -> Told {
    match event {
        menu::Event::Chosen(index) => Told { kind: Kind::Choose, index, ..Told::default() },
        menu::Event::Closed => Told { kind: Kind::CloseMenu, ..Told::default() },
    }
}

fn tell_find(event: find::Event) -> Told {
    let told = |kind, index| Told { kind, index, ..Told::default() };
    match event {
        find::Event::Text(Contents { text, selection, composing }) => {
            Told { text, selection, composing, ..told(Kind::Find, 0) }
        }
        find::Event::Next => told(Kind::Find, 1),
        find::Event::Previous => told(Kind::Find, -1),
        find::Event::Close => told(Kind::CloseFind, 0),
    }
}

fn tell_prompt(Ended(id, button): Ended) -> Told {
    Told { kind: Kind::EndPrompt, tab: id, index: button.unwrap_or(-1), ..Told::default() }
}

fn next(state: &mut Ui) -> Option<Told> {
    let omnibar = state.omnibar.events.pop_front().map(tell_omnibar);
    let tabs = || state.tabs.events.pop_front().map(tell_tabs);
    let prompt = || state.prompts.events.pop_front().map(tell_prompt);
    let find = || state.find.events.pop_front().map(tell_find);
    let menu = || state.menu.events.pop_front().map(tell_menu);
    let stand_in = || state.stand_in_events.pop_front().map(tell_stand_in);
    let peek = || state.peek.events.pop_front().map(tell_peek);
    let profiles = || state.profiles.events.pop_front().map(tell_profiles);
    let palette = || state.palette.events.pop_front().map(tell_palette);
    let passthrough = || {
        let ended = std::mem::take(&mut state.passthrough.ended);
        ended.then(|| Told { kind: Kind::EndPassthrough, ..Told::default() })
    };
    let bubbles = || {
        state.bubbles.events.pop_front().map(|event| match event {
            bubbles::Event::Open(id, open) => Told {
                kind: Kind::OpenExtensionWindow,
                tab: id,
                index: open.into(),
                ..Told::default()
            },
            bubbles::Event::Close(id) => {
                Told { kind: Kind::CloseExtensionWindow, tab: id, ..Told::default() }
            }
        })
    };
    let swipe = || {
        let lands = state.swipe.events.pop_front()?;
        Some(Told { kind: Kind::Swiped, index: lands.into(), ..Told::default() })
    };
    let edit = || {
        let edit = state.edits.pop_front()?;
        Some(Told { kind: Kind::Edit, index: edit as c_int, ..Told::default() })
    };
    let shown = || {
        let tab = state.back.events.pop_front()?;
        Some(Told { kind: Kind::ShowPage, tab, ..Told::default() })
    };
    omnibar
        .or_else(tabs)
        .or_else(prompt)
        .or_else(find)
        .or_else(menu)
        .or_else(stand_in)
        .or_else(peek)
        .or_else(profiles)
        .or_else(palette)
        .or_else(passthrough)
        .or_else(bubbles)
        .or_else(swipe)
        .or_else(edit)
        .or_else(shown)
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_take_event(ui: &mut FiberUi, out: &mut FiberUiEvent) -> bool {
    // Laying it out can lead to more, but only once the browser has done what those before say.
    let mut told = next(ui.host.known());
    if told.is_none() {
        told = next(ui.host.events());
    }
    let Some(told) = told else {
        return false;
    };
    ui.event_text = [told.text, told.shelf].map(|text| CString::new(text).unwrap_or_default());
    let [text, shelf] = &ui.event_text;
    *out = FiberUiEvent {
        kind: told.kind as c_int,
        index: told.index,
        tab: told.tab,
        text: text.as_ptr(),
        shelf: shelf.as_ptr(),
        selection_start: told.selection.0,
        selection_end: told.selection.1,
        composing: told.composing,
    };
    true
}
