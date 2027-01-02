//! The tab overlay, and what opens from it.

use std::{cell::Cell, rc::Rc};

use fiber_ui::{
    column::back,
    host::{FINGERS, FORMAT, Host},
    page::STATUS_KEYS,
    sample,
};
use rune::{Key, Mods, render::Offscreen};

use super::*;

/// Too narrow for a card that's worth showing.
const NARROW: (f32, f32) = (700., 800.);

pub fn right_click(host: &mut Host, target: &Offscreen, key: &str) {
    let (x, y) = center(host, key);
    host.pointer_move(x, y);
    host.right_button(true, x, y);
    host.right_button(false, x, y);
    run(host, target, 0.3);
}

pub fn tab_events(host: &mut Host) -> Vec<fiber_ui::tabs::Event> {
    host.rt.state.tabs.events.drain(..).collect()
}

pub fn open_tabs(host: &mut Host, target: &Offscreen, count: usize) {
    host.update(|ui| {
        ui.omnibar.open = false;
        ui.show(Front::Nothing);
        sample::tabs(ui, count);
        ui.show(Front::Tabs);
    });
    run(host, target, 1.);
}

pub fn check_menus(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::tabs::Event;
    open_tabs(host, target, 9);
    let labels = |host: &Host| host.rt.state.menu.labels().join("|");
    let glass = host.glass().len();
    right_click(host, target, "tab-14");
    let menu = labels(host);
    checks.check(
        "right-clicking a tab",
        menu == "Show on right|-|Pin tab|Move to|-|Close tab",
        menu,
    );
    checks.check("its menu is glass", host.glass().len() == glass + 1, host.glass().len());
    let on = center(host, "menu-item3");
    host.pointer_move(on.0, on.1);
    run(host, target, 0.6);
    save(host, "14-menu");
    click(host, "menu-item3-sub-item0");
    let got = tab_events(host);
    checks.check("Move to a shelf", got == [Event::KeepTab(14, "read".into())], got);
    run(host, target, 0.5);
    let closed = !host.rt.state.menu.is_open() && host.glass().len() == glass;
    checks.check("which closes the menu", closed, host.glass().len());

    right_click(host, target, "tab-14");
    host.key(Key::Down, Mods::NONE);
    host.key(Key::Enter, Mods::NONE);
    let got = tab_events(host);
    checks.check("a menu by keys", got == [Event::Split(14, 13)], got);
    for close in ["Escape", "a click outside"] {
        right_click(host, target, "tab-14");
        if close == "Escape" {
            host.key(Key::Escape, Mods::NONE);
        } else {
            host.pointer_down(30., 700.);
            host.pointer_up(30., 700.);
        }
        let (got, open) = (tab_events(host), host.rt.state.menu.is_open());
        checks.check(&format!("{close} closes only the menu"), got.is_empty() && !open, got);
        run(host, target, 0.3);
    }
    for (pin, expected) in [
        (
            "pin-a",
            "Back to pinned page|Replace with this page|-|Close tab|Open copy on right|Unpin",
        ),
        ("pin-b", "Open copy on right|Unpin"),
        ("pin-c", "Close tab|Open copy on right|Unpin"),
    ] {
        right_click(host, target, pin);
        let menu = labels(host);
        checks.check(&format!("right-clicking {pin}"), menu == expected, menu);
        host.key(Key::Escape, Mods::NONE);
        run(host, target, 0.3);
    }
    host.key(Key::Down, Mods::NONE);
    let used = host.rt.state.tabs.selected.clone();
    checks.check("the keys are the tabs' again", used.is_some() && !host.rt.state.passed, used);
}

pub fn check_shelves(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::tabs::{Event, Item, Target};
    let page = |id: &str| Some(Item::Page(id.into()));
    let selected = |host: &Host| host.rt.state.tabs.selected.clone();
    let bar = |host: &Host| host.rect("shelf-bar").map(|rect| rect[1]);
    open_tabs(host, target, 9);
    let (from, to) = (center(host, "tab-11"), center(host, "segment-1"));
    drag(host, from, to);
    run(host, target, 0.5);
    let over = host.rt.state.tabs.dragged.clone().map(|dragged| dragged.to);
    checks.check("a shelf takes a tab", over == Some(Target::Shelf(Some("read".into()))), over);
    let (icon, segment) = (host.rect("dragged").unwrap(), host.rect("segment-1").unwrap());
    checks.check("whose name it's clear of", icon[1] + icon[3] < segment[1], (icon, segment));
    save(host, "15-onto-shelf");
    host.pointer_move(200., 770.);
    run(host, target, 0.5);
    save(host, "16-off-the-list");
    host.pointer_up(200., 770.);
    let got = tab_events(host);
    checks.check("dropped nowhere, a tab stays", got.is_empty(), got);
    let is_between =
        |host: &Host| host.rect("dragged").is_some_and(|rect| rect[2] > 242. && rect[2] < 286.);
    checks.check("and goes back to its place", until(host, target, is_between), ());
    run(host, target, 0.6);
    checks.check("in the list", host.rect("dragged").is_none(), ());
    drag(host, from, to);
    host.pointer_up(to.0, to.1);
    let got = tab_events(host);
    checks.check("dropped on it, it's kept", got == [Event::KeepTab(11, "read".into())], got);

    let before = bar(host);
    host.key(Key::Right, Mods::NONE);
    run(host, target, 0.8);
    save(host, "17-shelf");
    checks.check("Right lists the first shelf", selected(host) == page("x"), selected(host));
    let after = bar(host);
    checks.check("and the shelves stay where they are", before == after, (before, after));
    host.key(Key::Enter, Mods::NONE);
    host.key(Key::Down, Mods::NONE);
    host.key(Key::Enter, Mods::NONE);
    let got = tab_events(host);
    let expected = [Event::Select(3), Event::OpenPin("y".into())];
    checks.check("an open page and one that isn't", got == expected, got);
    host.key(Key::Backspace, Mods::NONE);
    let got = tab_events(host);
    checks.check("Backspace removes a page", got == [Event::Unpin("y".into())], got);

    let row = host.rect("page-x").expect("a row");
    let close = (row[0] + row[2] - 17., row[1] + 17.);
    let press = |host: &mut Host| {
        host.pointer_move(close.0, close.1);
        host.pointer_down(close.0, close.1);
        host.pointer_up(close.0, close.1);
        tab_events(host)
    };
    let got = press(host);
    checks.check("an open page's button closes its tab", got == [Event::Close(3)], got);
    host.update(|ui| {
        let mut shelves: Vec<_> = ui.tabs.shelves().cloned().collect();
        shelves[0].pages[0].tab = None;
        let left = ui.tabs.tabs.iter().filter(|tab| tab.id != 3).cloned().collect();
        ui.tabs.set_shelves(shelves);
        ui.tabs.set_tabs(left, Some(13));
    });
    let got = press(host);
    checks.check("a second click on it doesn't remove the page", got.is_empty(), got);
    host.pointer_move(close.0 - 200., close.1);
    let got = press(host);
    checks.check("one after leaving it does", got == [Event::Unpin("x".into())], got);

    right_click(host, target, "page-y");
    let menu = host.rt.state.menu.labels().join("|");
    let expected = "Open copy on right|Move to|-|Remove from “Reading”";
    checks.check("right-clicking a page", menu == expected, menu);
    host.key(Key::Escape, Mods::NONE);
    run(host, target, 0.3);
    let (from, to) = (center(host, "page-y"), center(host, "segment-0"));
    drag(host, from, to);
    host.pointer_up(to.0, to.1);
    let got = tab_events(host);
    checks.check("a page goes Home", got == [Event::MovePage("y".into(), None)], got);

    host.key(Key::Right, Mods::NONE);
    host.key(Key::Right, Mods::NONE);
    run(host, target, 0.8);
    save(host, "18-empty-shelf");
    checks.check("an empty shelf has nothing selected", selected(host).is_none(), selected(host));
    host.key(Key::Left, Mods::NONE);
    host.key(Key::Left, Mods::NONE);
    run(host, target, 0.5);
    let active = Some(Item::Tab(13));
    checks.check("Left goes back to the tabs", selected(host) == active, selected(host));
}

pub fn check_naming(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::tabs::{Event, Shelf};
    let name = |host: &Host| host.rt.state.tabs.name.text.to_string();
    let naming = |host: &Host| host.rt.state.tabs.naming.clone();
    let shelves = |host: &Host| host.rt.state.tabs.shelves().count();
    open_tabs(host, target, 9);

    right_click(host, target, "segment-2");
    let menu = host.rt.state.menu.labels().join("|");
    checks.check("right-clicking a shelf", menu == "Rename…|-|Delete “Work”", menu);
    click(host, "menu-item0");
    run(host, target, 0.5);
    checks.check("Rename starts naming it", naming(host).as_deref() == Some("work"), naming(host));
    checks.check("an input method has a place there", host.rt.ime_area().is_some(), ());
    type_text(host, "To read later, or never");
    run(host, target, 0.5);
    save(host, "19-naming");
    let said = read(host);
    checks.check("or the name's field", said == "Shelf Name", said);
    checks.check("typing replaces its name", name(host) == "To read later, or never", name(host));
    host.key(Key::Command('w'), CONTROL);
    let got = tab_events(host);
    checks.check("Ctrl+W closes no tab meanwhile", got.is_empty(), got);
    host.key(Key::Escape, Mods::NONE);
    let got = tab_events(host);
    checks.check("Escape keeps the old name", got.is_empty() && naming(host).is_none(), got);
    click(host, "segment-2");
    click(host, "segment-2");
    run(host, target, 0.3);
    type_text(host, "Later");
    host.key(Key::Enter, Mods::NONE);
    let got = tab_events(host);
    let renamed = [Event::RenameShelf("work".into(), "Later".into())];
    checks.check("a double click, a name and Enter", got == renamed, got);

    click(host, "shelf-button");
    let got = tab_events(host);
    checks.check("+ adds a shelf", got == [Event::AddShelf("Untitled".into())], got);
    host.update(|ui| {
        let new = Shelf { id: "new".into(), name: "Untitled".into(), pages: vec![] };
        let shelves = ui.tabs.shelves().cloned().chain([new]).collect();
        ui.tabs.set_shelves(shelves);
    });
    let listed = host.rt.state.tabs.listed.clone();
    let is_named = listed.as_deref() == Some("new") && listed == naming(host);
    checks.check("which is listed, to be named", is_named, (listed, naming(host)));
    run(host, target, 0.3);
    let other = center(host, "segment-1");
    host.pointer_down(other.0, other.1);
    host.pointer_up(other.0, other.1);
    checks.check("a click elsewhere ends that", naming(host).is_none(), naming(host));
    tab_events(host);

    let delete = |host: &mut Host| {
        right_click(host, target, "segment-3");
        click(host, "menu-item2");
        run(host, target, 0.5);
    };
    delete(host);
    save(host, "20-deleted");
    let got = tab_events(host);
    checks.check("a deleted shelf only hides", got.is_empty() && shelves(host) == 2, got);
    click(host, "shelf-button");
    checks.check("Undo brings it back", shelves(host) == 3, shelves(host));
    run(host, target, 0.5);
    delete(host);
    host.key(Key::Command('z'), CONTROL);
    checks.check("and so does Ctrl+Z", shelves(host) == 3, shelves(host));
    run(host, target, 0.5);
    delete(host);
    run(host, target, 5.);
    let got = tab_events(host);
    checks.check("in 5 seconds it's gone", got == [Event::RemoveShelf("new".into())], got);
    right_click(host, target, "segment-1");
    click(host, "menu-item2");
    host.update(|ui| ui.show(Front::Nothing));
    let got = tab_events(host);
    let removed = got == [Event::RemoveShelf("read".into())];
    checks.check("or as the tabs close", removed && shelves(host) == 1, got);
}

pub fn check_tabs(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::tabs::{Event, Item};
    host.update(|ui| {
        ui.omnibar.open = false;
        sample::tabs(ui, 9);
    });
    let events = |host: &mut Host| host.rt.state.tabs.events.drain(..).collect::<Vec<_>>();
    let selected = |host: &Host| host.rt.state.tabs.selected.clone();
    checks.check("tabs stay closed until asked for", host.rect("tab-panel").is_none(), ());
    host.update(|ui| ui.show(Front::Tabs));
    std::thread::sleep(Duration::from_millis(60));
    save(host, "6-tabs-opening");
    let stopped = run(host, target, 3.);
    checks.check("open, drawing stops but for what's loading", !stopped, ());
    checks.check(
        "the active tab is selected",
        selected(host) == Some(Item::Tab(13)),
        selected(host),
    );
    save(host, "7-tabs");
    let said = read(host);
    checks.check(
        "a screen reader says the selected tab",
        said == "Inbox (12), mail.example.com",
        said,
    );
    let glass = host.glass().len();
    checks.check("the panel, address, pins and shelves are glass", glass == 4 + 5, glass);

    let [left, top, _, height] = host.rect("tab-panel").unwrap();
    for (what, y, expected) in [
        ("the panel's edge", top + height - 4., vec![]),
        ("the window", 790., vec![Event::Dismiss]),
    ] {
        host.pointer_down(left + 60., y);
        host.pointer_up(left + 60., y);
        let got = events(host);
        checks.check(&format!("a click on {what}"), got == expected, got);
    }

    host.key(Key::Down, Mods::NONE);
    host.key(Key::Enter, Mods::NONE);
    let got = events(host);
    checks.check("Down and Enter", got == [Event::Select(14)], got);
    for _ in 0..9 {
        host.key(Key::Up, Mods::NONE);
    }
    let pin = Some(Item::Pin("c".into()));
    checks.check("Up goes on to the pin last used", selected(host) == pin, selected(host));
    host.key(Key::Right, Mods::NONE);
    host.key(Key::Enter, Mods::NONE);
    let got = events(host);
    checks.check("and across them", got == [Event::OpenPin("d".into())], got);
    host.key(Key::Command('w'), CONTROL);
    let got = events(host);
    checks.check("Ctrl+W on a pin with no tab does nothing", got.is_empty(), got);
    let kept: String = ('a'..='z').filter(|c| host.key(Key::Command(*c), CONTROL)).collect();
    checks.check("of Ctrl and a letter, the tabs have four", kept == "lswz", kept);
    events(host);

    host.set_alt(true);
    run(host, target, 0.4);
    save(host, "8-numbers");
    host.key(Key::Text("2".into()), Mods { alt: true, ..Mods::NONE });
    let got = events(host);
    checks.check("Alt+2 switches at once with under 20 tabs", got == [Event::Select(11)], got);
    host.set_alt(false);

    let (from, to) = (center(host, "tab-10"), center(host, "tab-12"));
    let aside = center(host, "tab-11").1;
    drag(host, from, to);
    let held = center(host, "tab-10").1;
    checks.check("a tab dragged is where the pointer has it", held == to.1, held);
    let is_between = |host: &Host| (from.1 + 1.0..aside - 1.).contains(&center(host, "tab-11").1);
    checks.check("the others move out of its way", until(host, target, is_between), ());
    run(host, target, 0.25);
    let left = center(host, "tab-11").1 - from.1;
    checks.check("and soon have", left.abs() < 1., left);
    run(host, target, 0.25);
    save(host, "9-dragging");
    host.pointer_up(to.0, to.1);
    let got = events(host);
    checks.check("dragging a tab down two", got == [Event::Move(10, Some(13))], got);
    run(host, target, 1.);
    let now = center(host, "tab-10");
    checks.check("and it stays there", (now.1 - to.1).abs() < 1., (now.1, to.1));

    let (from, to) = (center(host, "pin-c"), center(host, "pin-a"));
    drag(host, from, to);
    host.pointer_up(to.0, to.1);
    let got = events(host);
    checks.check("dragging a pin first", got == [Event::MovePin("c".into(), 0)], got);
    run(host, target, 1.);

    let on = center(host, "pin-a");
    host.pointer_move(on.0, on.1);
    let bead = host.rt.state.tabs.bead.clone();
    checks.check("a pin's bead waits", bead.as_deref() != Some("a"), bead);
    run(host, target, 0.6);
    let bead = host.rt.state.tabs.bead.clone();
    checks.check("and comes out", bead.as_deref() == Some("a"), bead);
    save(host, "10-bead");
    let said = read(host);
    checks.check("or pin", said == "Pin a, Pinned", said);
    let on = center(host, "bead-a");
    host.pointer_move(on.0, on.1);
    run(host, target, 0.4);
    host.pointer_down(on.0, on.1);
    host.pointer_up(on.0, on.1);
    let got = events(host);
    checks.check("pressed, it takes its tab back", got == [Event::ResetPin("a".into())], got);

    let on = center(host, "pin-a");
    host.pointer_move(on.0, on.1);
    run(host, target, 0.5);
    host.update(|ui| ui.show(Front::Nothing));
    host.forget_pointer();
    run(host, target, 1.);
    host.update(|ui| ui.show(Front::Tabs));
    run(host, target, 1.);
    let bead = host.rt.state.tabs.bead.clone();
    checks.check("reopened under the pointer, a pin's bead waits", bead.is_none(), bead);
    host.pointer_move(on.0 + 1., on.1);
    run(host, target, 0.5);
    let bead = host.rt.state.tabs.bead.clone();
    checks.check("until it moves", bead.as_deref() == Some("a"), bead);

    let row = host.rect("tab-14").expect("a row");
    let close = (row[0] + row[2] - 17., row[1] + 17.);
    host.pointer_move(close.0, close.1);
    run(host, target, 0.4);
    save(host, "11-close");
    host.pointer_down(close.0, close.1);
    host.pointer_up(close.0, close.1);
    let got = events(host);
    checks.check("a row's close button", got == [Event::Close(14)], got);
    let top = host.rect("tab-panel").map(|rect| rect[1]);
    host.update(|ui| {
        let left = ui.tabs.tabs.iter().filter(|tab| tab.id != 14).cloned().collect();
        ui.tabs.set_tabs(left, Some(13));
    });
    run(host, target, 1.);
    let after = host.rect("tab-panel").map(|rect| rect[1]);
    checks.check("closing a tab leaves the panel's top where it was", top == after, (top, after));
    let next = center(host, "tab-15").1;
    checks.check("and the next tab comes under the pointer", (next - close.1).abs() < 1., next);

    host.pointer_down(30., 700.);
    host.pointer_up(30., 700.);
    let got = events(host);
    checks.check("a click outside", got == [Event::Dismiss], got);
    host.update(|ui| ui.show(Front::Nothing));
    let start = Instant::now();
    let stopped = run(host, target, 3.);
    let left = (host.next_wake(false), start.elapsed(), host.glass().len());
    checks.check("closed, drawing stops", stopped && left.2 == 0, left);
}

/// That the browser is only asked for frames, and to come back later, when there's a reason.
pub fn check_quiet(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    // Which draws again to see that nothing did change.
    host.rt.check_live_only(false);
    open_tabs(host, target, 9);
    host.update(|ui| ui.tabs.tabs.iter_mut().for_each(|tab| tab.loading = false));
    let (x, y) = center(host, "tab-11");
    host.pointer_move(x - 1., y);
    host.pointer_move(x, y);
    checks.check("with nothing loading, drawing stops", run(host, target, 3.), ());

    let changes = Rc::new(Cell::new(0));
    let waits = Rc::new(Cell::new(None));
    let (counted, told) = (changes.clone(), waits.clone());
    host.on_change = Box::new(move || counted.set(counted.get() + 1));
    host.on_wait = Box::new(move |wait| told.set(wait));
    host.pointer_move(x + 3., y + 2.);
    let is_quiet = changes.take() == 0 && !host.has_changed();
    checks.check("the pointer moves within a row and nothing's drawn", is_quiet, ());
    host.pointer_move(x, y + 36.);
    checks.check("onto another, it is", changes.take() == 1 && host.has_changed(), ());
    host.update(|ui| ui.tabs.selected = None);
    host.update(|ui| ui.tabs.selected = None);
    checks.check("and it says so once", changes.take() == 0, ());
    let painted = host.rt.paint_count();
    for open in [false, true, false, true] {
        host.update(|ui| ui.tabs.show_downloads(open));
        let _ = host.known().shows_anything();
    }
    let is_once = host.rt.paint_count() == painted;
    checks.check("nor is it laid out for each thing that's asked of it", is_once, ());
    host.update(|ui| ui.tabs.show_downloads(false));
    run(host, target, 3.);

    // As the browser does, by nothing but those.
    let (mut draws, mut due) = (false, None);
    let mut live = |host: &mut Host, seconds: f64| {
        let end = Instant::now() + Duration::from_secs_f64(seconds);
        while Instant::now() < end {
            draws |= changes.take() > 0;
            if draws {
                draws = host.frame(target) == Drawn::Drew;
                due = host
                    .next_wake(false)
                    .map(|wait| Instant::now() + Duration::from_secs_f64(wait));
                host.wait();
            } else if let Some(wait) = waits.take() {
                due = Some(Instant::now() + Duration::from_secs_f64(wait));
            } else if due.take_if(|due| *due <= Instant::now()).is_some() {
                host.tick();
                host.catch_up();
            } else {
                std::thread::sleep(Duration::from_millis(4));
            }
        }
    };
    let bead = |host: &Host| host.rt.state.tabs.bead.clone();
    let (x, y) = center(host, "pin-a");
    host.pointer_move(x, y);
    live(host, 1.);
    checks.check("a pin's bead comes out", bead(host).is_some(), bead(host));
    host.pointer_move(40., 700.);
    live(host, 1.);
    checks.check("and goes", bead(host).is_none(), bead(host));
    host.pointer_move(x, y);
    live(host, 1.);
    checks.check("and comes again", bead(host).is_some(), bead(host));
    host.update(|ui| ui.show(Front::Nothing));
    live(host, 1.);
    host.update_page(|page| page.set_status("example.com"));
    checks.check("a link's URL waits", changes.get() == 0, ());
    let shows = |host: &Host| STATUS_KEYS.iter().any(|key| host.rect(key).is_some());
    live(host, 0.5);
    checks.check("and shows", shows(host), ());
    host.update_page(|page| page.set_status(""));
    live(host, 1.5);
    checks.check("and goes", !shows(host), ());
}

pub fn check_long_list(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::tabs::Event;
    let events = tab_events;
    open_tabs(host, target, 60);
    save(host, "12-many");
    let panel = host.rect("tab-panel").expect("a panel");
    checks.check(
        "a long list fits the window",
        panel[1] >= 72. && panel[1] + panel[3] <= 776. - 48.,
        panel,
    );
    for _ in 0..40 {
        host.key(Key::Down, Mods::NONE);
    }
    run(host, target, 1.);
    let y = center(host, "tab-53").1;
    checks.check("the list follows the selection", y > panel[1] && y < panel[1] + panel[3], y);
    save(host, "13-scrolled");
    for _ in 0..6 {
        host.scroll(640., 400., (0., 300.), None);
        host.frame(target);
        let list = &host.rt.state.tabs;
        let ids: Vec<i32> = list.rows().iter().filter_map(|row| Some(row.tab?.id)).collect();
        let built = ids.iter().filter_map(|id| host.rect(&format!("tab-{id}")));
        let seen = built
            .filter(|row| row[1] + 34. > panel[1] && row[1] < panel[1] + panel[3] - 36.)
            .count();
        checks.check("a fast wheel leaves no gaps", seen >= 15, (list.scroll, seen));
    }
    run(host, target, 1.);
    host.scroll(640., 400., (0., -600.), None);
    run(host, target, 1.);
    let below = host.rt.state.tabs.scroll;
    let row = center(host, &format!("tab-{}", 10 + (below / 36.) as i32 + 3));
    drag(host, row, (row.0, panel[1] + 8.));
    run(host, target, 0.5);
    let (scroll, held) = (host.rt.state.tabs.scroll, host.rt.state.tabs.dragged.clone());
    checks.check("a tab held near the top scrolls the list", scroll < below - 100., held);
    host.pointer_up(row.0, panel[1] + 8.);
    let got = events(host);
    checks.check("and drops where it got to", matches!(got[..], [Event::Move(..)]), got);
    open_tabs(host, target, 60);
    let more = host.rect("more");
    checks.check("a list that goes on says how much further", more.is_some(), more);
    host.key(Key::Text("6".into()), Mods { alt: true, ..Mods::NONE });
    checks.check("a digit that could go on waits", events(host).is_empty(), ());
    run(host, target, 0.8);
    let got = events(host);
    checks.check("and is taken after a moment", got == [Event::Select(15)], got);
}

pub fn check_split(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::tabs::{BAR_KEY, BUTTON_KEY, Event, Item, SPOT_KEY, Shelf, Split, Target};
    open_tabs(host, target, 9);
    let selected = |host: &Host| host.rt.state.tabs.selected.clone();
    let to = |host: &Host| host.rt.state.tabs.dragged.clone().map(|dragged| dragged.to);
    let on_card = |host: &Host| host.rt.state.tabs.on_card();
    let keys = |host: &Host| -> Vec<String> {
        host.rt.state.tabs.rows().iter().map(|row| fiber_ui::tabs::key(&row.item)).collect()
    };
    let split = |host: &mut Host, split, active| {
        host.update(|ui| {
            ui.tabs.set_split(split);
            let tabs = std::mem::take(&mut ui.tabs.tabs);
            ui.tabs.set_tabs(tabs, Some(active));
        });
        run(host, target, 0.6);
    };
    let pair = Some(Split { left: 13, right: 15 });

    let (panel, spot) = (host.rect("tab-panel").unwrap(), host.rect(SPOT_KEY).unwrap());
    let (bar, add) = (host.rect(BAR_KEY).unwrap(), host.rect(BUTTON_KEY).unwrap());
    let is_at_end = spot[0] + spot[2] == panel[0] + panel[2] && spot[1..] == [bar[1], 40., 40.];
    checks.check("the split's spot is at the end of the shelves' row", is_at_end, (panel, spot));
    let is_within = add[0] > bar[0] && add[0] + add[2] == bar[0] + bar[2] - 5.;
    checks.check("and the button that adds one is in their bar", is_within, (bar, add));
    host.key(Key::Right, Mods::NONE);
    run(host, target, 0.6);
    let is_there = host.rect(SPOT_KEY).is_some();
    checks.check(
        "under a shelf's pages too",
        is_there && !keys(host).contains(&"tab-13".into()),
        (),
    );
    host.key(Key::Left, Mods::NONE);
    run(host, target, 0.6);
    let spot = center(host, SPOT_KEY);
    host.pointer_down(spot.0, spot.1);
    host.pointer_up(spot.0, spot.1);
    let got = tab_events(host);
    checks.check("a click on it does nothing", got.is_empty(), got);

    let held = center(host, "tab-15");
    drag(host, held, (held.0, panel[1] + panel[3] - 8.));
    let place = matches!(to(host), Some(Target::Place(8)));
    checks.check("dragged past the last, a tab goes there", place, to(host));
    run(host, target, 0.3);
    save(host, "20-split-offered");
    host.pointer_up(held.0, held.1);
    tab_events(host);
    run(host, target, 0.5);
    open_tabs(host, target, 9);
    let spot = center(host, SPOT_KEY);
    for (key, beside, expected) in [
        ("tab-15", 13, Event::Split(15, 13)),
        ("tab-13", 18, Event::Split(13, 18)),
        ("pin-b", 13, Event::SplitCopy("b".into(), 13)),
    ] {
        let from = center(host, key);
        drag(host, from, spot);
        checks.check(&format!("it takes {key}"), to(host) == Some(Target::Split), to(host));
        run(host, target, 0.6);
        let shown = on_card(host);
        checks.check("what it goes beside is on the card", shown == Some(Item::Tab(beside)), shown);
        if key == "tab-15" {
            let ([x, y, w, h], row) = (host.rect("dragged").unwrap(), host.rect(SPOT_KEY).unwrap());
            let is_clear = w == 36. && y + h <= row[1] + 6. && (x + w / 2. - spot.0).abs() < 0.5;
            checks.check("the row folds into its icon, clear of that", is_clear, (x, y, w));
            save(host, "21-onto-spot");
        }
        host.pointer_up(spot.0, spot.1);
        let got = tab_events(host);
        checks.check("and shows it on the right", got == [expected], got);
        if key != "pin-b" {
            let there = (selected(host), host.rt.state.tabs.split.map(|split| split.right));
            let is_there = there.0 == Some(Item::Spot) && there.1.is_some();
            checks.check("where it is at once, and selected", is_there, there);
        }
        run(host, target, 0.5);
        split(host, None, 13);
    }
    let from = center(host, "tab-15");
    drag(host, from, (800., 400.));
    run(host, target, 0.3);
    checks.check("the card takes no tab", to(host) == Some(Target::Nowhere), to(host));
    host.pointer_up(800., 400.);
    let got = tab_events(host);
    checks.check("which goes back to the list", got.is_empty(), got);
    run(host, target, 0.5);

    // Rested on before it's dragged, it has its page on its card, though another tab's icon spins.
    let asked = |host: &mut Host| host.rt.state.back.events.drain(..).collect::<Vec<_>>();
    host.update(|ui| ui.tabs.show(&Item::Tab(15)));
    run(host, target, 1.2);
    let got = asked(host);
    checks.check("a tab that's rested on is asked for", got.last() == Some(&15), got);
    host.update(|ui| ui.back.set_drawn(15));
    split(host, pair, 13);
    let own = host.rt.state.back.places().and_then(|[_, own]| own);
    checks.check("put on the right, it has no card of its own", own.is_none(), own);
    split(host, None, 13);
    host.update(|ui| ui.tabs.show(&Item::Tab(15)));
    run(host, target, 1.2);
    let got = asked(host);
    checks.check("and separated, it's asked for again", got.last() == Some(&15), got);

    split(host, pair, 13);
    host.pointer_move(700., 700.);
    host.update(|ui| ui.tabs.show(&Item::Spot));
    run(host, target, 0.5);
    save(host, "22-split");
    checks.check("a split's right tab isn't listed", !keys(host).contains(&"tab-15".into()), ());
    let said = read(host);
    let title = "A very long title that goes on for much longer than the panel has any room for, and then some more";
    checks.check("it's in the spot", said == format!("{title}, On the right"), said);
    checks.check("whose card is the two pages", on_card(host) == Some(Item::Tab(13)), ());
    let its = host.accessibility().iter().any(|it| it.name.starts_with("blog.example.org/"));
    checks.check("and the address its own", its, ());
    host.update(|ui| ui.tabs.press_address());
    let got = tab_events(host);
    let expected = [Event::Select(15), Event::EditAddress];
    checks.check("which is edited there", got == expected, got);
    host.key(Key::Up, Mods::NONE);
    checks.check("Up goes to the last tab", selected(host) == Some(Item::Tab(18)), selected(host));
    host.key(Key::Down, Mods::NONE);
    host.key(Key::Down, Mods::NONE);
    checks.check("and Down back to it", selected(host) == Some(Item::Spot), selected(host));
    click(host, SPOT_KEY);
    let got = tab_events(host);
    checks.check("a click on it goes to it", got == [Event::Select(15)], got);
    host.key(Key::Command('w'), CONTROL);
    let got = tab_events(host);
    checks.check("Ctrl+W there closes it", got == [Event::Close(15)], got);
    right_click(host, target, SPOT_KEY);
    let menu = host.rt.state.menu.labels().join("|");
    checks.check("its menu", menu == "Swap sides|Separate tabs|-|Close tab", menu);
    host.key(Key::Escape, Mods::NONE);
    run(host, target, 0.3);
    split(host, Some(Split { left: 3, right: 15 }), 3);
    right_click(host, target, SPOT_KEY);
    let menu = host.rt.state.menu.labels().join("|");
    checks.check("a shelf's page stays on the left", menu == "Separate tabs|-|Close tab", menu);
    host.key(Key::Escape, Mods::NONE);
    run(host, target, 0.3);

    split(host, pair, 15);
    checks.check("it stays selected", selected(host) == Some(Item::Spot), selected(host));
    click(host, SPOT_KEY);
    let got = tab_events(host);
    checks.check("a click closes the tabs while it's active", got == [Event::Dismiss], got);
    split(host, pair, 12);
    click(host, "tab-12");
    let got = tab_events(host);
    checks.check("the active tab outside it joins it", got == [Event::Select(12)], got);

    split(host, pair, 13);
    let (row, spot) = (center(host, "tab-12"), center(host, SPOT_KEY));
    drag(host, spot, (spot.0 + 9., spot.1));
    run(host, target, 0.5);
    let [x, y, w, h] = host.rect("dragged").unwrap();
    let is_held = (x + w / 2. - spot.0 - 9.).abs() < 0.5 && (y + h / 2. - spot.1).abs() < 0.5;
    checks.check("dragged, it comes off as an icon", is_held && w == 36., (x, y, w));
    host.pointer_up(spot.0 + 9., spot.1);
    run(host, target, 0.5);
    let got = tab_events(host);
    checks.check("where it stays", got.is_empty() && host.rt.state.tabs.split == pair, got);
    drag(host, spot, row);
    run(host, target, 0.5);
    save(host, "23-off-spot");
    let place = host.rect("tab-15").map(|rect| rect[1] + 17.);
    checks.check("held over the list, it has a place there", place == Some(row.1), place);
    host.pointer_up(row.0, row.1);
    let got = tab_events(host);
    let expected = [Event::EndSplit, Event::Move(15, Some(12))];
    checks.check("where it's dropped", got == expected && keys(host)[2] == "tab-15", got);
    run(host, target, 0.5);
    let kept = vec![Event::EndSplit, Event::KeepTab(15, "read".into())];
    for (what, shelf, expected) in
        [("on the card", None, vec![Event::EndSplit]), ("on a shelf", Some("segment-1"), kept)]
    {
        split(host, pair, 13);
        let spot = center(host, SPOT_KEY);
        let at = shelf.map_or((1150., 700.), |shelf| center(host, shelf));
        drag(host, spot, at);
        run(host, target, 0.1);
        host.pointer_up(at.0, at.1);
        let got = tab_events(host);
        checks.check(&format!("dropped {what}"), got == expected, got);
        run(host, target, 0.5);
    }

    split(host, None, 13);
    host.set_reduced_motion(true);
    let (row, spot) = (center(host, "tab-15"), center(host, SPOT_KEY));
    drag(host, row, spot);
    host.frame(target);
    let size = host.rect("dragged").map(|rect| rect[2]);
    checks.check("with less motion, it's an icon at once", size == Some(36.), size);
    host.pointer_up(1150., 700.);
    host.set_reduced_motion(false);
    tab_events(host);

    // More shelves than there's room for.
    host.update(|ui| {
        let shelf = |index: usize| Shelf {
            id: format!("s{index}"),
            name: format!("Shelf {index}"),
            pages: vec![],
        };
        ui.tabs.set_shelves((0..9).map(shelf).collect());
    });
    run(host, target, 0.6);
    let (bar, add, spot) =
        (host.rect(BAR_KEY).unwrap(), host.rect(BUTTON_KEY).unwrap(), host.rect(SPOT_KEY).unwrap());
    let fits = bar[0] + bar[2] == spot[0] - 8. && add[0] + add[2] == bar[0] + bar[2] - 5.;
    checks.check("a full bar ends by the spot, with its button in sight", fits, (bar, add, spot));
    save(host, "24-full-bar");
}

/// The cards of a window with a split, whose right page stays as they go by.
pub fn check_split_cards(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::{
        column::Placed,
        page::GRIP_KEY,
        rect::Rect,
        stand_in::StandIn,
        tabs::{Event, Item, Pin, Split},
    };
    const GAP: Rect = Rect { x: 635., y: 0., w: 10., h: 800. };
    let of_window = |rect: Rect, from: f32, to: f32| Rect {
        x: rect.x + rect.w * from / 1280.,
        w: rect.w * (to - from) / 1280.,
        ..rect
    };
    let is_at = |sheet: Option<Rect>, rect: Rect| {
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        sheet.is_some_and(|it| near(it.x, rect.x) && near(it.w, rect.w) && near(it.y, rect.y))
    };
    let sheet = |host: &Host, key: &str| {
        back::sheets(&host.rt.state.back).into_iter().find(|sheet| sheet.key == key)
    };
    let place = |host: &Host, key: &str| sheet(host, key).map(|sheet| sheet.placed.rect);
    let right = |host: &Host| host.rt.state.back.split_place().map(|placed| placed.rect);
    let active = |host: &Host| host.rt.state.back.places().and_then(|[active, _]| active);
    let grip = |host: &Host| host.rt.presented(GRIP_KEY);
    host.update(|ui| {
        ui.omnibar.open = false;
        ui.show(Front::Nothing);
        sample::tabs(ui, 9);
        ui.tabs.tabs.iter_mut().for_each(|tab| tab.loading = false);
        let pin = |index: usize| Pin { id: format!("p{index}"), ..Pin::default() };
        ui.tabs.set_pins((0..3).map(pin).collect());
        ui.tabs.set_split(Some(Split { left: 13, right: 15 }));
        ui.page.gap = GAP;
    });
    run(host, target, 1.);
    let (at_rest, opacity) = grip(host).unwrap_or_default();
    let in_gap = at_rest[0] > GAP.x && at_rest[0] + at_rest[2] < GAP.right() && opacity == 1.;
    checks.check("the grip is in the gap", in_gap, (at_rest, opacity));

    // Wherever the gap is, for as long as it shows.
    let follows = |host: &mut Host, front: Front| {
        host.update(|ui| ui.show(front));
        let (mut most, mut seen) = (0_f32, 0);
        let start = Instant::now();
        while start.elapsed().as_secs_f64() < 0.8 {
            host.frame(target);
            let Some((grip, _)) = grip(host).filter(|(_, opacity)| *opacity > 0.) else {
                continue;
            };
            let window = right(host).unwrap_or(Rect { x: 0., y: 0., w: 1280., h: 800. });
            let gap = of_window(window, GAP.x, GAP.right());
            most = most.max((grip[0] + grip[2] / 2. - gap.x - gap.w / 2.).abs());
            seen += usize::from(window.w < 1279.);
        }
        (most < 1. && seen > 0, most, seen)
    };
    let how = follows(host, Front::Tabs);
    checks.check("which it stays in as the window steps back", how.0, how);
    let gone = grip(host).is_none_or(|(_, opacity)| opacity == 0.);
    checks.check("until it's gone", gone, grip(host));
    checks.check("back, drawing stops", run(host, target, 3.), ());

    let card = active(host).map(|placed: Placed| placed.rect).unwrap_or_default();
    let (left_side, right_side) = (of_window(card, 0., 635.), of_window(card, 645., 1280.));
    let sides = (place(host, "tab-13"), place(host, "split"));
    let is_so = is_at(sides.0, left_side) && is_at(sides.1, right_side);
    checks.check("the card is of the two sides", is_so, (sides, card));
    let next = place(host, "tab-14");
    let is_left = next.is_some_and(|it| it.x == left_side.x && it.w == left_side.w);
    checks.check("and the next one of only the left", is_left, next);

    let stays = |host: &Host| right(host) == Some(card) && is_at(place(host, "split"), right_side);
    host.key(Key::Down, Mods::NONE);
    run(host, target, 0.1);
    let rolled = active(host).is_some_and(|placed| placed.rect.y < card.y);
    checks.check("going to that, the left rolls up", rolled, active(host));
    checks.check("and the right stays", stays(host), right(host));
    run(host, target, 1.);
    let there = is_at(place(host, "tab-14"), left_side) && stays(host);
    checks.check("for the next to be beside it", there, place(host, "tab-14"));
    let on = (right_side.x + 40., 400.);
    host.pointer_down(on.0, on.1);
    host.pointer_up(on.0, on.1);
    let got = tab_events(host);
    checks.check("a click on the right goes to those two", got == [Event::Select(14)], got);

    // What the UI draws on either page goes with that.
    let on_pages = |host: &Host| {
        let back = &host.rt.state.back;
        [back.page_place(), back.beside_place()].map(|place| place.map(|(rect, _)| rect.y))
    };
    host.update(|ui| {
        ui.beside = (Rect { x: 645., w: 635., ..GAP }, StandIn::NewTab);
        ui.tabs.show(&Item::Tab(13));
    });
    run(host, target, 1.);
    host.key(Key::Down, Mods::NONE);
    run(host, target, 0.1);
    let has_gone = |y: Option<f32>| y.is_some_and(|y| y < card.y);
    let [here, beside] = on_pages(host);
    let is_so = has_gone(here) && beside == Some(card.y);
    checks.check("a new tab on the right stays too", is_so, (here, beside));
    host.update(|ui| {
        let tabs = std::mem::take(&mut ui.tabs.tabs);
        ui.tabs.set_tabs(tabs, Some(15));
    });
    host.catch_up();
    let [here, beside] = on_pages(host);
    let is_so = here == Some(card.y) && has_gone(beside);
    checks.check("as it does when it's active", is_so, (here, beside));
    host.update(|ui| {
        ui.beside = <_>::default();
        let tabs = std::mem::take(&mut ui.tabs.tabs);
        ui.tabs.set_tabs(tabs, Some(13));
    });
    run(host, target, 1.);

    host.update(|ui| ui.tabs.selected = Some(Item::Pin("p1".into())));
    run(host, target, 1.);
    host.key(Key::Right, Mods::NONE);
    run(host, target, 0.12);
    let comes = sheet(host, "pin-p2");
    let is_under = comes.as_ref().is_some_and(|it| it.is_behind && it.picture == 1.);
    let on_way = comes.as_ref().is_some_and(|it| it.placed.rect.right() > right_side.x);
    checks.check("a pin comes from under the right page", is_under && on_way, comes);
    checks.check("which stays", stays(host), right(host));
    run(host, target, 1.);
    let comes = sheet(host, "pin-p2");
    let is_there = comes.as_ref().is_some_and(|it| !it.is_behind);
    checks.check("and is beside it then", is_there && is_at(place(host, "pin-p2"), left_side), ());
    let shown: Vec<_> = back::sheets(&host.rt.state.back)
        .into_iter()
        .filter(|sheet| sheet.opacity > 0. && sheet.key.starts_with("pin-"))
        .map(|sheet| sheet.key)
        .collect();
    checks.check("with no other in sight", shown == ["pin-p2"], shown);

    host.update(|ui| ui.tabs.show(&Item::Tab(13)));
    run(host, target, 1.);
    save(host, "22-split-cards");
    let how = follows(host, Front::Nothing);
    checks.check("landing, the grip comes back in the gap", how.0, how);
    let back_there = grip(host) == Some((at_rest, 1.));
    checks.check("to where it was", back_there, grip(host));
}

/// Which windows have a card.
pub fn check_sizes(_: &mut Host, _: &Offscreen, checks: &mut Checks) {
    use fiber_ui::tabs::layout::card;
    for (size, expected) in [
        ((944., 1371.), true),
        ((756., 900.), true),
        ((720., 900.), true),
        ((719., 900.), false),
        ((1280., 590.), true),
        ((1280., 364.), true),
        ((1280., 350.), false),
        ((480., 320.), false),
    ] {
        let card = card(size);
        checks.check(&format!("{size:?} has one: {expected}"), card.is_some() == expected, card);
        let fits = card.is_none_or(|it| it.x > 340. && it.right() <= size.0 - 40. && it.y > 0.);
        checks.check("beside the list, if so", fits, card);
    }
}

/// A window with no room for a card, which goes to what's behind that instead.
pub fn check_no_card(host: &mut Host, _: &Offscreen, checks: &mut Checks) {
    use fiber_ui::tabs::{Event, Item, SPOT_KEY, Target};
    let selected = |host: &Host| host.rt.state.tabs.selected.clone();
    let places = |host: &Host| host.rt.state.back.places();
    let page = |host: &Host| host.rt.state.back.page_opacity();
    let backdrop = |host: &Host| host.rt.state.back.backdrop();
    let list = |host: &Host| host.rt.presented("tab-panel").map_or(0., |(_, opacity)| opacity);
    host.set_size(NARROW, 2.);
    let target = &Offscreen::with_format(&host.gpu.device, 1400, 1600, FORMAT);
    let start = |host: &mut Host| {
        host.update(|ui| {
            ui.omnibar.open = false;
            ui.show(Front::Nothing);
            sample::tabs(ui, 9);
            ui.tabs.tabs.iter_mut().for_each(|tab| tab.loading = false);
        });
        run(host, target, 1.);
        host.update(|ui| ui.show(Front::Tabs));
    };
    start(host);
    let is_between = |host: &Host| page(host) > 0.1 && page(host) < 0.9;
    checks.check("the page goes as the tabs come", until(host, target, is_between), page(host));
    let both = page(host) + list(host);
    checks.check("by as much as there is of them", (both - 1.).abs() < 0.05, both);
    save(host, "72-no-card-coming");
    checks.check("then drawing stops", run(host, target, 3.), ());
    let is_gone = places(host) == Some([None, None]) && list(host) == 1.;
    checks.check("with nothing left of it", is_gone, places(host));
    let sheets = back::sheets(&host.rt.state.back).len();
    checks.check("or of other cards", sheets == 0, sheets);
    checks.check("only what's behind it", backdrop(host) == Some(Some(13)), backdrop(host));
    let [x, _, w, _] = host.rect("tab-panel").unwrap();
    let is_in_middle = (x + w / 2. - NARROW.0 / 2.).abs() <= 1. && w == 440.;
    checks.check("the list is in the middle", is_in_middle, (x, w));
    save(host, "73-no-card");

    host.key(Key::Down, Mods::NONE);
    host.key(Key::Down, Mods::NONE);
    run(host, target, 1.);
    checks.check("which goes by the row", backdrop(host) == Some(Some(15)), backdrop(host));
    let its = host.accessibility().into_iter().any(|it| it.name.starts_with("blog.example.org/"));
    checks.check("as the address does", its, ());
    let asked = host.rt.state.back.events.len();
    checks.check("no page is asked for, as none would be seen", asked == 0, asked);
    let mut pins: Vec<_> = host.rt.state.tabs.pins.iter().filter(|pin| pin.tab.is_none()).collect();
    let closed = Item::Pin(pins.remove(0).id.clone());
    host.update(|ui| ui.tabs.show(&closed));
    run(host, target, 1.);
    checks.check("a pin that isn't open has none", backdrop(host) == Some(None), backdrop(host));
    host.update(|ui| ui.tabs.show(&Item::Tab(15)));
    host.scroll(20., 400., (0., -53.), None);
    checks.check("a wheel beside the list does nothing", selected(host) == Some(Item::Tab(15)), ());
    host.key(Key::Command('s'), CONTROL);
    let got = tab_events(host);
    checks.check("Ctrl+S again goes to it", got == [Event::Select(15)], got);
    host.pointer_down(20., 400.);
    host.pointer_up(20., 400.);
    let got = tab_events(host);
    checks.check("a click beside the list goes back", got == [Event::Dismiss], got);

    let seen = |host: &Host| -> Vec<String> {
        back::sheets(&host.rt.state.back).into_iter().map(|sheet| sheet.key).collect()
    };
    start(host);
    run(host, target, 1.);
    host.key(Key::Down, Mods::NONE);
    host.key(Key::Down, Mods::NONE);
    run(host, target, 1.);
    host.update(|ui| ui.show(Front::Nothing));
    let mut passed = vec![];
    until(host, target, |host| page(host) > 0.);
    while page(host) < 1. {
        passed.extend(seen(host).into_iter().filter(|key| key != "tab-13"));
        run(host, target, 0.01);
    }
    checks.check("without the one it was on being seen", passed.is_empty(), passed);
    run(host, target, 1.);
    host.update(|ui| ui.show(Front::Tabs));
    run(host, target, 1.);

    let (from, spot) = (center(host, "tab-16"), center(host, SPOT_KEY));
    drag(host, from, spot);
    run(host, target, 0.5);
    let to = host.rt.state.tabs.dragged.clone().map(|dragged| dragged.to);
    checks.check("a tab goes on the split's spot", to == Some(Target::Split), to);
    save(host, "74-no-card-split");
    host.pointer_up(spot.0, spot.1);
    let got = tab_events(host);
    checks.check("to show on the right", got == [Event::Split(16, 13)], got);
    host.update(|ui| ui.show(Front::Nothing));
    let ends = run(host, target, 3.);
    checks.check("landing, the page is all there", ends && page(host) == 1., page(host));
    checks.check("and the list isn't", host.rect("tab-panel").is_none(), ());

    host.set_size((480., 320.), 2.);
    let least = &Offscreen::with_format(&host.gpu.device, 960, 640, FORMAT);
    host.update(|ui| ui.tabs.set_split(None));
    host.update(|ui| ui.show(Front::Tabs));
    run(host, least, 1.);
    let panel = host.rect("tab-panel").unwrap();
    let spot = host.rect(SPOT_KEY).unwrap();
    let is_list = panel[3] >= 34. && spot[1] + spot[3] <= 320.;
    checks.check("the smallest window has some of the list", is_list, (panel, spot));
    save(host, "75-smallest");
    host.update(|ui| ui.show(Front::Nothing));
    run(host, least, 1.);
}

pub fn check_downloads(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::tabs::{
        DOWNLOADS_KEY, Event, SUMMARY_KEY, download_button_key, download_key,
        downloads::{Action, Download, Status},
    };
    let set = |host: &mut Host, downloads: Vec<Download>| {
        host.update(|ui| ui.tabs.set_downloads(downloads));
    };
    let title = |host: &Host| host.rt.state.tabs.downloads_summary().map(|summary| summary.title);
    let all = sample::downloads();
    let only = |ids: &[&str]| -> Vec<Download> {
        all.iter().filter(|download| ids.contains(&&*download.id)).cloned().collect()
    };
    let subtitles: Vec<String> = all.iter().map(Download::subtitle).collect();
    let expected = [
        "311 MB of 1.24 GB · 2 min left",
        "4.3 MB",
        "May be harmful",
        "2.3 MB · example.com",
        "Failed - Network error",
        "Canceled",
        "Deleted",
        "31.4 MB · example.com",
    ];
    checks.check("what each says of itself", subtitles == expected, &subtitles);

    open_tabs(host, target, 9);
    checks.check("no capsule without downloads", host.rect(DOWNLOADS_KEY).is_none(), ());
    let glass = host.glass().len();
    for (ids, expected) in [
        (&["song"][..], "1 download"),
        (&["done", "song", "failed", "gone"], "4 downloads"),
        (&["going", "done"], "1 in progress"),
        (&["going", "sizeless", "review"], "Review download"),
    ] {
        set(host, only(ids));
        run(host, target, 0.6);
        checks.check("the capsule says", title(host).as_deref() == Some(expected), title(host));
        save(host, &format!("27-downloads-{}", ids.len()));
    }
    let (panel, capsule) = (host.rect("tab-panel").unwrap(), host.rect(DOWNLOADS_KEY).unwrap());
    let below = capsule[0] == panel[0] && capsule[1] == panel[1] + panel[3] + 56.;
    checks.check("it's under the panel and the shelves", below && capsule[3] == 40., capsule);
    checks.check("and is glass", host.glass().len() == glass + 1, host.glass().len());

    set(host, all.clone());
    run(host, target, 0.6);
    click(host, SUMMARY_KEY);
    run(host, target, 0.09);
    save(host, "28-downloads-opening");
    run(host, target, 1.5);
    let list = host.rect(DOWNLOADS_KEY).unwrap();
    let grown = list[2] == 360. && list[0] == panel[0] - 14.;
    checks.check("a click opens the list", grown && list[3] > 300., list);
    save(host, "29-downloads");

    let mut press = |host: &mut Host, id: &str, action, expected: Option<Action>| {
        let on = center(host, &download_key(id));
        host.pointer_move(on.0, on.1);
        run(host, target, 0.3);
        match action {
            Some(action) => click(host, &download_button_key(id, action)),
            None => {
                host.pointer_down(on.0, on.1);
                host.pointer_up(on.0, on.1);
            }
        }
        let got = tab_events(host);
        let expected: Vec<Event> =
            expected.into_iter().map(|action| Event::Download(id.into(), action)).collect();
        checks.check(&format!("{action:?} on {id}"), got == expected, got);
    };
    press(host, "going", Some(Action::Pause), Some(Action::Pause));
    press(host, "going", Some(Action::Cancel), Some(Action::Cancel));
    press(host, "going", None, None);
    press(host, "review", Some(Action::Keep), Some(Action::Keep));
    press(host, "review", Some(Action::Delete), Some(Action::Delete));
    press(host, "done", Some(Action::ShowInFolder), Some(Action::ShowInFolder));
    press(host, "done", None, Some(Action::Open));
    press(host, "failed", Some(Action::Resume), Some(Action::Resume));
    press(host, "cancelled", Some(Action::Retry), Some(Action::Retry));
    press(host, "cancelled", Some(Action::Remove), Some(Action::Remove));
    save(host, "30-downloads-hovered");

    right_click(host, target, &download_key("done"));
    let menu = host.rt.state.menu.labels().join("|");
    let shows = if cfg!(target_os = "macos") { "Show in Finder" } else { "Show in folder" };
    checks.check("a menu", menu == format!("Open|{shows}|Remove from list"), menu);
    host.key(Key::Escape, Mods::NONE);
    run(host, target, 0.3);
    for (key, expected) in
        [("downloads-all", Event::ShowDownloads), ("downloads-clear", Event::ClearDownloads)]
    {
        click(host, key);
        let got = tab_events(host);
        checks.check(key, got == [expected], got);
    }
    let (x, y) = center(host, &download_key("done"));
    host.scroll(x, y, (0., -400.), None);
    run(host, target, 0.6);
    let last = host.rect(&download_key("song")).unwrap_or_default();
    let in_sight = last[3] > 0. && last[1] + last[3] <= list[1] + list[3] - 40.;
    checks.check("it scrolls", in_sight, last);

    host.key(Key::Escape, Mods::NONE);
    run(host, target, 0.6);
    let (height, got) = (host.rect(DOWNLOADS_KEY).unwrap()[3], tab_events(host));
    let shut = (height - 40.).abs() < 0.5 && host.rt.state.tabs.open && got.is_empty();
    checks.check("Escape closes the list, not the tabs", shut, (height, got));
    click(host, SUMMARY_KEY);
    run(host, target, 0.6);
    let row = center(host, "tab-10");
    host.pointer_down(row.0, row.1);
    host.pointer_up(row.0, row.1);
    let got = tab_events(host);
    checks.check("so does a click off it, and nothing else", got.is_empty(), got);
    run(host, target, 0.5);
    checks.check("and it's shut", !host.rt.state.tabs.downloads_open, ());

    set(host, only(&["going"]));
    let mut finished = only(&["going"]);
    finished[0].status = Status::Complete;
    set(host, finished);
    run(host, target, 0.5);
    let indicator = |host: &Host| host.rt.state.tabs.downloads_summary().unwrap().indicator;
    let done = format!("{:?}", indicator(host));
    checks.check("a check as the last one finishes", done == "Finished", &done);
    save(host, "31-downloads-finished");
    run(host, target, 2.);
    let files = format!("{:?}", indicator(host));
    checks.check("for a moment", files == "Files(1)", files);

    host.set_size((700., 800.), 2.);
    set(host, all.clone());
    let narrow = Offscreen::with_format(&host.gpu.device, 1400, 1600, FORMAT);
    run(host, &narrow, 1.);
    let (capsule, panel) = (host.rect(DOWNLOADS_KEY).unwrap(), host.rect("tab-panel").unwrap());
    let below = capsule[0] == panel[0] && capsule[1] == panel[1] + panel[3] + 56.;
    checks.check("in a narrow window it's there too", below, capsule);
    click(host, SUMMARY_KEY);
    run(host, &narrow, 1.);
    let list = host.rect(DOWNLOADS_KEY).unwrap();
    checks.check("and so is the list", list[0] > 0. && list[0] + list[2] < 700., list);
    save(host, "32-downloads-narrow");
    set(host, vec![]);
    run(host, &narrow, 1.);
    let gone = host.rect(DOWNLOADS_KEY).is_none() && !host.rt.state.tabs.downloads_open;
    checks.check("with none left it goes", gone, ());
}

pub fn check_extensions(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::{
        popup::{self, Popup},
        tabs::{
            Event,
            extensions::{
                EXTENSIONS_KEY, EXTENSIONS_MENU_KEY, MANAGE_KEY, PUZZLE_KEY, extension_key,
                extension_pin_key, extension_row_key,
            },
        },
    };
    open_tabs(host, target, 9);
    checks.check("no capsule before there's a browser", host.rect(EXTENSIONS_KEY).is_none(), ());
    let glass = host.glass().len();
    let pinned = vec!["vault".into(), "blocker".into()];
    host.update(|ui| ui.tabs.set_extensions(sample::extensions(), pinned));
    run(host, target, 1.);
    let capsule = host.rect(EXTENSIONS_KEY).unwrap();
    let address = host.rect("address").unwrap();
    let ends = capsule[0] + capsule[2];
    let placed = ends == 340. && capsule[1] == address[1] && address[0] == 32.;
    checks.check("beside the address, over the list", placed, (address, capsule));
    checks.check("of glass", host.glass().len() == glass + 1, host.glass().len());
    save(host, "55-extensions");
    let order = [extension_key("vault"), extension_key("blocker"), PUZZLE_KEY.into()];
    let order = order.map(|key| host.rect(&key).unwrap()[0]);
    checks.check("in the order they're pinned", order.is_sorted(), order);
    click(host, &extension_key("blocker"));
    right_click(host, target, &extension_key("vault"));
    let got = tab_events(host);
    let ran = got.first() == Some(&Event::RunExtension("blocker".into(), false));
    let menu = matches!(got.get(1), Some(Event::ExtensionMenu(id, _)) if id == "vault");
    checks.check("a click runs one, a right one is its menu", ran && menu, got);

    click(host, PUZZLE_KEY);
    run(host, target, 0.6);
    save(host, "56-extensions-menu");
    let menu = host.rect(EXTENSIONS_MENU_KEY).unwrap();
    checks.check("the menu is under the capsule", menu[1] == capsule[1] + 48., menu);
    click(host, &extension_pin_key("reader"));
    click(host, &extension_pin_key("vault"));
    let got = tab_events(host);
    let expected =
        [Event::PinExtension("reader".into(), true), Event::PinExtension("vault".into(), false)];
    checks.check("its pins", got == expected, got);
    click(host, MANAGE_KEY);
    click(host, &extension_row_key("reader"));
    let got = tab_events(host);
    let expected = [Event::ManageExtensions, Event::RunExtension("reader".into(), true)];
    checks.check("and what it runs, which closes it", got == expected, got);
    run(host, target, 0.5);
    checks.check("closed", host.rect(EXTENSIONS_MENU_KEY).is_none(), ());
    click(host, PUZZLE_KEY);
    host.key(Key::Escape, Mods::NONE);
    let got = tab_events(host);
    checks.check(
        "Escape closes only it",
        !host.rt.state.tabs.extensions_open && got.is_empty(),
        got,
    );

    let popup = |host: &mut Host, id: &str, size| {
        host.update(|ui| ui.popup = Some(Popup { extension: id.into(), size }));
    };
    popup(host, "blocker", (320., 150.));
    run(host, target, 0.6);
    save(host, "57-popup");
    let button = host.rect(&extension_key("blocker")).unwrap();
    let middle = |rect: [f32; 4]| rect[0] + rect[2] / 2.;
    let (page, opacity) = host.popup_page().unwrap();
    let below = page[1] > button[1] + button[3];
    let fits = page[2] == 320. && page[3] == 150. && opacity == 1.;
    // Or as near that as the window's edge lets it.
    let is_near = middle(page) <= middle(button) && page[0] + page[2] > button[0];
    checks.check("a popup below its button", below && fits && is_near, (page, button));
    popup(host, "reader", (400., 500.));
    run(host, target, 0.3);
    let (page, puzzle) = (host.popup_page().unwrap().0, host.rect(PUZZLE_KEY).unwrap());
    let fits = page[1] > 0. && page[1] + page[3] < 800. && page[0] > 0.;
    checks.check("one without a button", fits, (page, puzzle));
    host.update(|ui| ui.show(Front::Nothing));
    run(host, target, 0.6);
    let rect = host.rect(popup::KEY).unwrap();
    checks.check("in the corner without the tabs", rect == [852., 16., 412., 512.], rect);
    host.update(|ui| ui.popup = None);
    let ends = run(host, target, 1.);
    checks.check("closed, it's gone", ends && host.popup_page().is_none(), ends);

    host.set_size((700., 800.), 2.);
    host.update(|ui| ui.show(Front::Tabs));
    let narrow = Offscreen::with_format(&host.gpu.device, 1400, 1600, FORMAT);
    run(host, &narrow, 1.);
    click(host, PUZZLE_KEY);
    run(host, &narrow, 0.6);
    save(host, "58-extensions-narrow");
    let (panel, capsule) = (host.rect("tab-panel").unwrap(), host.rect(EXTENSIONS_KEY).unwrap());
    let placed = capsule[0] + capsule[2] == panel[0] + panel[2] && capsule[1] < panel[1];
    checks.check("in a narrow window too", placed, capsule);
}

/// Stepping back from the page, and the cards that shows.
pub fn check_back(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::{
        notice::{AGAIN_KEY, Again},
        tabs::{Event, Item},
    };
    let places = |host: &Host| host.rt.state.back.places();
    let active = |host: &Host| places(host).and_then(|[active, _]| active).map(|it| it.rect);
    let asked = |host: &mut Host| host.rt.state.back.events.drain(..).collect::<Vec<_>>();
    let selected = |host: &Host| host.rt.state.tabs.selected.clone();
    host.update(|ui| {
        ui.omnibar.open = false;
        sample::tabs(ui, 9);
        ui.tabs.tabs.iter_mut().for_each(|tab| tab.loading = false);
        ui.show(Front::Tabs);
    });
    let first = active(host).unwrap();
    checks.check("it starts from the page as it is", (first.w - 1280.).abs() < 20., first);
    let near = |host: &Host| host.rt.state.back.near(&host.rt.state.tabs, 64).0;
    checks.check(
        "wanting pictures of those near it",
        near(host)[..5] == [13, 14, 12, 15, 11],
        near(host),
    );
    checks.check("back, drawing stops", run(host, target, 3.), ());
    checks.check("which only takes the list's part of the window", host.drawn_width() < 500., ());
    let card = active(host).unwrap();
    let in_middle = (card.y + card.h / 2. - 400.).abs() <= 1.;
    let list = host.rect("tab-panel").unwrap();
    checks.check(
        "the page is a card beside the list",
        in_middle && card.x > list[0] + list[2],
        card,
    );
    let is_whole = (card.w / card.h - 1.6).abs() < 0.01;
    checks.check("as wide as it was high", is_whole && card.w > 800., card);
    save(host, "63-back");

    host.update(|ui| ui.notices.say_again(Again::CloseWindow));
    run(host, target, 1.);
    let notice = host.rt.presented(AGAIN_KEY).map(|(_, opacity)| opacity);
    checks.check("and what's said shows there too", notice == Some(1.), notice);
    save(host, "63-back-press-again");
    host.update(|ui| ui.notices.dismiss());
    run(host, target, 1.);

    host.key(Key::Down, Mods::NONE);
    // The row's highlight goes to the next, and then it's only the pages that move.
    run(host, target, 0.1);
    let rolling = active(host).unwrap();
    checks.check("Down rolls it up", rolling.y < card.y && rolling.y > card.y - 600., rolling);
    save(host, "64-back-rolling");
    checks.check("a page that's passed isn't asked for", asked(host).is_empty(), ());
    run(host, target, 1.);
    checks.check("one that's rested on is", asked(host) == [14], ());
    let shown = places(host).and_then(|[_, shown]| shown).map(|it| it.rect);
    checks.check("and goes on the card", shown == Some(card), shown);
    let address = host.accessibility().into_iter().any(|node| node.name.starts_with("ja.wiki"));
    checks.check("whose address that is", address, ());
    host.update(|ui| ui.back.set_drawn(14));
    save(host, "65-back-other");

    host.key(Key::Command('s'), CONTROL);
    let got = tab_events(host);
    checks.check("Ctrl+S again goes to it", got == [Event::Select(14)], got);
    host.key(Key::Escape, Mods::NONE);
    checks.check("Escape asks to go", tab_events(host) == [Event::Dismiss], ());
    host.update(|ui| ui.show(Front::Nothing));
    run(host, target, 0.12);
    save(host, "66-back-leaving");
    let landing = active(host).unwrap();
    checks.check("which goes back to the page it was on", landing.w > card.w, landing);
    checks.check("until it's there, and that's all", run(host, target, 2.), ());
    checks.check("and nothing's left of the cards", places(host).is_none(), places(host));

    host.update(|ui| ui.show(Front::Tabs));
    run(host, target, 1.);
    let before = selected(host);
    let (x, y) = center(host, "tab-18");
    host.pointer_move(x - 1., y);
    checks.check("what comes under the pointer isn't pointed at", selected(host) == before, ());
    host.pointer_move(x, y);
    run(host, target, 0.05);
    let sheets = |host: &Host| back::sheets(&host.rt.state.back);
    let has = |host: &Host, key: &str| sheets(host).iter().any(|sheet| sheet.key == key);
    let left = has(host, "tab-13") && has(host, "tab-18");
    checks.check("far down the list, what it left is seen going", left, ());
    run(host, target, 1.);
    checks.check("and then those near that", near(host)[..4] == [18, 17, 16, 15], near(host));
    // The pointer may be what has the UI work out where they end up.
    host.key(Key::Up, Mods::NONE);
    host.frame(target);
    while host.rt.state.back.is_moving() {
        std::thread::sleep(Duration::from_millis(5));
        host.pointer_move(x, y);
    }
    let last = host.frame(target);
    checks.check("the browser hears of where they stop", last != Drawn::Same, last);
    host.key(Key::Down, Mods::NONE);
    run(host, target, 1.);
    host.scroll(800., 400., (53., 0.), None);
    checks.check("a wheel turned sideways doesn't", selected(host) == Some(Item::Tab(18)), ());
    host.scroll(800., 400., (0., 53.), None);
    checks.check("a wheel over the cards rolls them", selected(host) == Some(Item::Tab(17)), ());
    host.scroll(800., 400., (0., -53.), None);
    host.scroll(800., 400., (0., -53.), None);
    checks.check("as far as they go", selected(host) == Some(Item::Tab(18)), selected(host));
    run(host, target, 1.);
    click(host, "target-tab-17");
    let got = tab_events(host);
    checks.check("a click on a card goes to it", got == [Event::Select(17)], got);
    host.update(|ui| ui.show(Front::Nothing));
    run(host, target, 0.1);
    let picture = |host: &Host| sheets(host).iter().map(|sheet| sheet.picture).fold(0., f32::max);
    let covered = has(host, "tab-17") && picture(host) == 1.;
    checks.check("as its picture, until the page has drawn", covered, ());
    host.update(|ui| ui.back.set_drawn(17));
    checks.check("and then it's there", run(host, target, 2.) && places(host).is_none(), ());

    host.update(|ui| ui.show(Front::Tabs));
    run(host, target, 1.);
    host.set_reduced_motion(true);
    host.key(Key::Down, Mods::NONE);
    checks.check("with less motion, it's there at once", !host.rt.state.back.is_moving(), ());
    host.set_reduced_motion(false);
    host.update(|ui| ui.show(Front::Nothing));
    run(host, target, 1.);
    for (what, split, peeks) in [
        ("a split's right tab", Some(fiber_ui::tabs::Split { left: 12, right: 13 }), vec![]),
        ("a peek", None, vec![(12, 13)]),
    ] {
        host.update(|ui| {
            ui.tabs.set_split(split);
            ui.tabs.set_peeks(peeks);
            ui.show(Front::Tabs);
        });
        run(host, target, 1.);
        let (card, wanted) = (places(host).and_then(|[card, _]| card), host.rt.state.back.due());
        checks.check(&format!("{what} is on the card there"), card.is_some(), (card, wanted));
        let its =
            host.accessibility().into_iter().any(|it| it.name.starts_with("mail.example.com/"));
        checks.check("whose own address that is", its, ());
        host.update(|ui| ui.show(Front::Nothing));
        run(host, target, 1.);
    }
    host.update(|ui| ui.tabs.set_peeks(vec![]));
}

/// The tabs beside the page's card, which come and go with it.
pub fn check_sidebar(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::tabs::Item;
    let selected = |host: &Host| host.rt.state.tabs.selected.clone();
    open_tabs(host, target, 40);
    host.update(|ui| ui.tabs.tabs.iter_mut().for_each(|tab| tab.loading = false));
    run(host, target, 1.);
    let gap = |host: &Host| {
        let [active, _] = host.rt.state.back.places()?;
        let [x, _, w, _] = host.rect("tab-panel")?;
        Some(active?.rect.x - (x + w))
    };
    let rest = gap(host);
    checks.check("the list is beside the card", rest.is_some_and(|gap| gap > 0.), rest);

    // Each frame of the way, and whether anything of it is ever see-through.
    let go = |host: &mut Host, front: Front, seconds: f64| {
        host.update(|ui| ui.show(front));
        let (mut apart, mut opacity, mut frames) = (0f32, 1f32, 0);
        let start = Instant::now();
        while start.elapsed().as_secs_f64() < seconds && host.frame(target) != Drawn::Same {
            if let (Some(gap), Some(rest)) = (gap(host), rest) {
                apart = apart.max((gap - rest).abs());
                let glass = host.glass().into_iter().map(|(_, _, opacity)| opacity);
                opacity = glass.fold(opacity, f32::min);
                frames += 1;
            }
            host.wait();
        }
        (apart < 0.1 && opacity == 1. && frames > 2, (apart, opacity, frames))
    };
    host.key(Key::Down, Mods::NONE);
    run(host, target, 1.);
    let passed = selected(host);
    let (is_one, how) = go(host, Front::Nothing, 0.12);
    checks.check("it goes with the card, as one", is_one, how);
    save(host, "68-sidebar-going");
    checks.check("as it was", selected(host) == passed, selected(host));
    // Midway back in, it starts anew.
    let (is_one, how) = go(host, Front::Tabs, 0.05);
    checks.check("and turns around midway", is_one, how);
    let is_first = selected(host) == Some(Item::Tab(13)) && host.rect("tab-13").is_some();
    checks.check("for the page that the window is on", is_first, selected(host));
    run(host, target, 1.);
    checks.check("back where it was", gap(host) == rest, gap(host));
    let (is_one, how) = go(host, Front::Nothing, 3.);
    checks.check("it goes all the way", is_one, how);
    let left = (host.rect("tab-panel"), host.glass().len());
    checks.check("and nothing's left of it", left == (None, 0), left);
    let (is_one, how) = go(host, Front::Tabs, 0.12);
    checks.check("it comes with the card, as one", is_one, how);
    save(host, "69-sidebar-coming");
    host.update(|ui| ui.show(Front::Nothing));
    run(host, target, 1.);
}

/// Which way the pins' cards go, from one to another and in and out of them.
pub fn check_pins(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::tabs::{Item, Pin};
    open_tabs(host, target, 9);
    let pin = |index: usize| Pin {
        id: format!("p{index}"),
        title: format!("Pin {index}"),
        ..Pin::default()
    };
    host.update(|ui| {
        ui.tabs.tabs.iter_mut().for_each(|tab| tab.loading = false);
        // Two rows, and the second isn't full.
        ui.tabs.set_pins((0..10).map(pin).collect());
        ui.tabs.selected = Some(Item::Pin("p2".into()));
    });
    run(host, target, 1.);
    let sheets = |host: &Host| back::sheets(&host.rt.state.back);
    let place = |host: &Host, key: &str| {
        let sheet = sheets(host).into_iter().find(|sheet| sheet.key == key)?;
        Some((sheet.placed.rect.x.round(), sheet.placed.rect.y.round()))
    };
    let (shown, list) = (place(host, "pin-p2"), place(host, "tab-1"));
    let there = shown.unwrap_or_default();
    checks.check("a pin's card is over the list's", list.is_some_and(|it| it.1 > there.1), list);
    let over = place(host, "pin-p9");
    checks.check("and under the pin that's over it", over.is_some_and(|it| it.1 < there.1), over);
    save(host, "70-pins");

    // Where the one it comes from and the one it goes to are midway, from where they rest.
    let go = |host: &mut Host, key: Key, from: &str, to: &str| {
        host.key(key, Mods::NONE);
        run(host, target, 0.09);
        let off = |key| place(host, key).map(|it| (it.0 - there.0, it.1 - there.1));
        let (from, to) = (off(from), off(to));
        let list = place(host, "tab-1");
        (from.unwrap_or_default(), to.unwrap_or_default(), list)
    };
    let (from, to, under) = go(host, Key::Right, "pin-p2", "pin-p3");
    save(host, "71-pins-right");
    let goes = from.0 < 0. && to.0 > 0. && from.1 == 0. && to.1 == 0.;
    checks.check("the next comes from the right", goes, (from, to));
    checks.check("over a list that stays", under == list, (under, list));
    let beside = (to.0 - from.0 - 860. - 24.).abs() <= 1.;
    checks.check("right beside it", beside, to.0 - from.0);
    let left = sheets(host).into_iter().find(|sheet| sheet.key == "pin-p2");
    let opacity = left.map(|sheet| sheet.opacity);
    checks.check(
        "and gone before it's all under the list",
        opacity.is_some_and(|it| it < 0.6),
        opacity,
    );
    run(host, target, 1.);
    checks.check("and gets there", place(host, "pin-p3") == shown, place(host, "pin-p3"));
    checks.check("with only it left", place(host, "pin-p2").is_none(), place(host, "pin-p2"));
    let (from, to, _) = go(host, Key::Left, "pin-p3", "pin-p2");
    checks.check("back, it's from the left", from.0 > 0. && to.0 < 0. && to.1 == 0., (from, to));
    let (back_from, back_to, _) = go(host, Key::Right, "pin-p2", "pin-p3");
    checks.check(
        "which turns around midway",
        back_from.0 < 0. && back_to.0 > 0.,
        (back_from, back_to),
    );
    run(host, target, 1.);

    let (from, to, _) = go(host, Key::Up, "pin-p3", "pin-p9");
    let goes = from.1 > 0. && to.1 < 0. && from.0 == 0. && to.0 == 0.;
    checks.check("the row over it is up, wherever in it", goes, (from, to));
    run(host, target, 1.);
    let (from, to, _) = go(host, Key::Down, "pin-p9", "pin-p2");
    checks.check("and back is down", from.1 < 0. && to.1 > 0. && to.0 == 0., (from, to));
    run(host, target, 1.);
    let (from, to, _) = go(host, Key::Down, "pin-p2", "tab-1");
    checks.check("out of them is down too", from.1 < 0. && to.1 > 0. && to.0 == 0., (from, to));
    run(host, target, 1.);
    let over = place(host, "pin-p2");
    checks.check("which it's still over then", over.is_some_and(|it| it.1 < there.1), over);
    let (from, to, _) = go(host, Key::Up, "tab-1", "pin-p2");
    checks.check(
        "and in is up, to where it was",
        from.1 > 0. && to.1 < 0. && to.0 == 0.,
        (from, to),
    );
    run(host, target, 1.);
    host.update(|ui| ui.tabs.selected = Some(Item::Pin("p9".into())));
    run(host, target, 0.05);
    host.update(|ui| ui.tabs.selected = Some(Item::Tab(1)));
    run(host, target, 1.);
    let over = place(host, "pin-p2").filter(|_| place(host, "pin-p9").is_none());
    checks.check("from a higher row, to the lowest", over.is_some_and(|it| it.1 < there.1), over);
    host.update(|ui| ui.show(Front::Nothing));
    run(host, target, 1.);
    host.update(|ui| ui.show(Front::Tabs));
    run(host, target, 1.);
    host.update(|ui| ui.tabs.selected = Some(Item::Tab(1)));
    run(host, target, 1.);
    let over = place(host, "pin-p2");
    checks.check("and the next time too", over.is_some_and(|it| it.1 < there.1), over);
    host.update(|ui| ui.tabs.selected = Some(Item::Pin("p0".into())));
    run(host, target, 1.);
    host.update(|ui| ui.tabs.selected = Some(Item::Pin("p6".into())));
    run(host, target, 0.09);
    let seen: Vec<_> = sheets(host).into_iter().map(|sheet| sheet.key).collect();
    let is_so = seen.contains(&"pin-p6".into()) && !seen.contains(&"pin-p3".into());
    checks.check("far along, nothing between them is seen", is_so, seen);
    run(host, target, 1.);
    host.update(|ui| ui.show(Front::Nothing));
    run(host, target, 1.);
    check_scrolling(host, target, checks);
}

/// Scrolling over the cards, by fingers and by a wheel, through the list and the pins over it.
fn check_scrolling(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::tabs::{Item, Pin, Split};
    use rune::GesturePhase;
    const AT: (f32, f32) = (800., 400.);
    open_tabs(host, target, 40);
    let pin = |index: usize| Pin { id: format!("p{index}"), ..Pin::default() };
    host.update(|ui| {
        ui.tabs.tabs.iter_mut().for_each(|tab| tab.loading = false);
        // Two rows, and the second isn't full.
        ui.tabs.set_pins((0..10).map(pin).collect());
        ui.tabs.selected = Some(Item::Pin("p1".into()));
    });
    run(host, target, 1.);
    host.update(|ui| ui.tabs.selected = Some(Item::Tab(1)));
    run(host, target, 1.);
    let selected = |host: &Host| host.rt.state.tabs.selected.clone();
    let is_on = |host: &Host, index: usize| selected(host) == Some(Item::Pin(format!("p{index}")));
    // That many cards right and down, as far as fingers have to go for them on each platform, in
    // steps that are too short to be one.
    let swipe = |host: &mut Host, right: f32, down: f32| {
        let step = |cards: f32| -cards * 71. / FINGERS / 4.;
        host.scroll(AT.0, AT.1, (0., 0.), Some(GesturePhase::Began));
        for _ in 0..4 {
            host.scroll(AT.0, AT.1, (step(right), step(down)), Some(GesturePhase::Moved));
        }
        host.scroll(AT.0, AT.1, (0., 0.), Some(GesturePhase::Ended));
    };
    swipe(host, 0., -1.);
    checks.check("fingers go up to the pin they left", is_on(host, 1), selected(host));
    swipe(host, 1., 0.);
    checks.check("along its row", is_on(host, 2), selected(host));
    swipe(host, 0.4, -1.);
    checks.check("up to the one over it, if not quite straight", is_on(host, 9), selected(host));
    swipe(host, 1., 0.);
    checks.check("no further than the row goes", is_on(host, 9), selected(host));
    swipe(host, 0., -1.);
    checks.check("nor the rows", is_on(host, 9), selected(host));
    swipe(host, 0., 1.);
    swipe(host, 9., 0.);
    checks.check("nor on to the row over it", is_on(host, 6), selected(host));
    run(host, target, 1.);
    save(host, "76-pins-scrolled");
    swipe(host, -9., 0.);
    checks.check("nor out of them sideways", is_on(host, 0), selected(host));
    swipe(host, 0., 1.);
    checks.check("down is back to the list", selected(host) == Some(Item::Tab(1)), selected(host));
    swipe(host, 1., 0.3);
    checks.check("where there's no sideways", selected(host) == Some(Item::Tab(1)), selected(host));

    host.scroll(AT.0, AT.1, (0., 53.), None);
    checks.check("a wheel goes into the pins too", is_on(host, 0), selected(host));
    host.scroll(AT.0, AT.1, (-53., 1.), None);
    checks.check("and along them", is_on(host, 1), selected(host));

    let is_in_sight = |host: &Host, tab: i32| {
        let [_, top, _, height] = host.rect("tab-panel").unwrap();
        let row = host.rect(&format!("tab-{tab}"));
        row.is_some_and(|[_, y, _, h]| y >= top && y + h <= top + height)
    };
    let last = host.rt.state.tabs.rows().last().and_then(|row| row.tab).unwrap().id;
    swipe(host, 0., 50.);
    run(host, target, 1.);
    checks.check("down to the last tab", selected(host) == Some(Item::Tab(last)), selected(host));
    checks.check("which the list scrolls to", is_in_sight(host, last), host.rect("tab-panel"));
    save(host, "77-list-scrolled");
    swipe(host, 0., -50.);
    run(host, target, 1.);
    checks.check("and up to the last pins", is_on(host, 8), selected(host));
    swipe(host, 0., 2.);
    run(host, target, 1.);
    checks.check("with the list back at its top", is_in_sight(host, 1), host.rect("tab-1"));

    // The split's spot isn't a card, but one's there as it's selected.
    host.update(|ui| {
        ui.tabs.set_split(Some(Split { left: 12, right: 13 }));
        ui.tabs.active = Some(13);
        ui.tabs.selected = Some(Item::Spot);
    });
    swipe(host, 0., -1.);
    checks.check(
        "from the split's spot, to those by its left",
        selected(host) == Some(Item::Tab(11)),
        selected(host),
    );
    swipe(host, 0., 50.);
    checks.check("and never to it", selected(host) != Some(Item::Spot), selected(host));
    host.update(|ui| {
        ui.tabs.set_split(None);
        ui.show(Front::Nothing);
    });
    run(host, target, 1.);
}

/// Going through the tabs used last, for as long as a key is held.
pub fn check_held(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::tabs::{Event, Item};
    let selected = |host: &Host| host.rt.state.tabs.selected.clone();
    let hold = |host: &mut Host| {
        host.update(|ui| ui.show(Front::Tabs));
        host.catch_up();
        host.update(|ui| ui.tabs.hold(&[13, 16, 2, 11], 1));
    };
    host.update(|ui| {
        ui.omnibar.open = false;
        sample::tabs(ui, 9);
        ui.tabs.tabs.iter_mut().for_each(|tab| tab.loading = false);
    });
    // The first time, there's a lot to get ready.
    hold(host);
    run(host, target, 1.);
    host.update(|ui| ui.show(Front::Nothing));
    run(host, target, 1.);
    hold(host);
    let start = Instant::now();
    run(host, target, 0.1);
    let (tapped, share) = (start.elapsed().as_secs_f64() < 0.13, host.rt.state.back.share());
    let is_unseen = host.rect("tab-panel").is_none_or(|[x, _, w, _]| x + w <= 0.);
    checks.check(
        "a tap shows no tabs, and hardly steps back",
        !tapped || (is_unseen && share < 0.4),
        share,
    );
    host.update(|ui| ui.tabs.let_go());
    let got = tab_events(host);
    checks.check("let go, it goes to the one before", got == [Event::Select(16)], got);
    host.update(|ui| ui.show(Front::Nothing));
    run(host, target, 1.5);

    hold(host);
    run(host, target, 1.);
    checks.check("held, the tabs show", host.rect("tab-panel").is_some(), ());
    save(host, "68-held");
    host.update(|ui| ui.tabs.step_held(1));
    checks.check(
        "a pin is one of them",
        selected(host) == Some(Item::Pin("c".into())),
        selected(host),
    );
    host.update(|ui| ui.tabs.step_held(1));
    let (x, y) = center(host, "tab-14");
    host.pointer_move(x, y);
    host.pointer_move(x + 2., y);
    checks.check(
        "the pointer doesn't take it from there",
        selected(host) == Some(Item::Tab(11)),
        (),
    );
    host.update(|ui| ui.tabs.step_held(1));
    checks.check("past the last is the first", selected(host) == Some(Item::Tab(13)), ());
    host.update(|ui| ui.tabs.step_held(-1));
    host.key(Key::Escape, Mods::NONE);
    let got = tab_events(host);
    checks.check("Escape goes back to where it began", got == [Event::Dismiss], got);
    host.update(|ui| ui.show(Front::Nothing));
    run(host, target, 1.);
    host.set_size(NARROW, 2.);
    hold(host);
    let start = Instant::now();
    run(host, target, 0.1);
    let is_tap = start.elapsed().as_secs_f64() < 0.13;
    let there = host.rt.state.back.page_opacity();
    checks.check("with no card, a tap doesn't dim the page", !is_tap || there == 1., there);
    run(host, target, 1.);
    let there = host.rt.state.back.page_opacity();
    checks.check("which goes once it's held", there == 0., there);
    checks.check("for the tabs", host.rect("tab-panel").is_some(), ());
}
