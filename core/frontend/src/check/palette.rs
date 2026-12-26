//! The command palette.

use fiber_ui::{
    host::Host,
    palette::{Command, Event, KEY, row_key},
    sample,
};
use rune::{Key, Mods, render::Offscreen};

use super::*;

fn events(host: &mut Host) -> Vec<Event> {
    host.rt.state.palette.events.drain(..).collect()
}

fn clear(host: &mut Host) {
    host.key(Key::Command('a'), CONTROL);
    host.key(Key::Backspace, Mods::NONE);
}

pub fn check_palette(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    host.update(|ui| {
        sample::index(ui);
        ui.show(Front::Palette);
    });
    run(host, target, 1.);
    save(host, "palette-1-tabs");
    let said = read(host);
    checks.check(
        "a screen reader is on the field until the selection moves",
        said == "Search tabs and commands",
        said,
    );
    let [x, y, w, h] = host.rect(KEY).expect("a panel");
    checks.check("a panel with every tab", (x, y, w) == (320., 160., 640.), (x, y, w, h));
    host.key(Key::Enter, Mods::NONE);
    let picked = events(host);
    checks.check("Enter goes back to the last tab", picked == [Event::SelectTab(2)], picked);

    type_text(host, "print");
    host.key(Key::Enter, Mods::NONE);
    let picked = events(host);
    checks.check("commands by name", picked == [Event::Run(Command::Print)], picked);
    save(host, "palette-2-command");

    clear(host);
    type_text(host, "borrow checker");
    let found = until(host, target, |host| host.rect(&row_key(0)).is_some());
    checks.check("pages by their text", found, ());
    run(host, target, 0.5);
    save(host, "palette-3-page-text");
    host.key(Key::Enter, Mods::NONE);
    let picked = events(host);
    let expected = [Event::Reveal(4, "borrow checker".into())];
    checks.check("which it's then shown at", picked == expected, picked);

    clear(host);
    type_text(host, "restore");
    run(host, target, 0.5);
    save(host, "palette-4-restore");
    host.key(Key::Enter, Mods::NONE);
    let picked = events(host);
    let expected = [Event::Restore("window:1".into(), Some(1))];
    checks.check("closed windows by a page", picked == expected, picked);
    clear(host);
    type_text(host, "previous session");
    run(host, target, 0.3);
    save(host, "palette-5-session");
    click(host, &row_key(0));
    let picked = events(host);
    let expected = [Event::Restore("session:a".into(), None)];
    checks.check("sessions by what they are, and a click", picked == expected, picked);

    clear(host);
    type_text(host, "zzzz");
    run(host, target, 0.5);
    save(host, "palette-6-nothing");
    host.key(Key::Enter, Mods::NONE);
    checks.check("nothing to open when nothing's found", events(host).is_empty(), ());
    host.key(Key::Escape, Mods::NONE);
    let left = events(host);
    checks.check("Escape leaves", left == [Event::Close], left);

    clear(host);
    host.update(|ui| {
        sample::tabs(ui, 300);
        let tabs = ui.tabs.tabs.clone();
        ui.palette.index.as_ref().unwrap().borrow_mut().set_tabs(tabs.clone());
        ui.set_tabs(tabs, Some(10));
    });
    for _ in 0..12 {
        host.key(Key::PageDown, Mods::NONE);
    }
    run(host, target, 0.5);
    save(host, "palette-7-many");
    let [_, top, _, height] = host.rect(KEY).expect("a panel");
    let selected = host
        .rect(&row_key(61))
        .is_some_and(|[_, y, _, h]| y > top && y + h < top + height && top + height <= 800. - 23.);
    checks.check("a long list keeps the selection in sight", selected, host.rect(&row_key(61)));
    type_text(host, "hyprland");
    run(host, target, 0.5);
    let top = host.rect(&row_key(0)).is_some_and(|[_, y, ..]| y < 260.);
    checks.check("and starts over as that changes", top, host.rect(&row_key(0)));

    host.update(|ui| ui.show(Front::Omnibar));
    host.frame(target);
    let pixels = target.read(&host.gpu.device);
    checks.check("the page stays dimmed from one to the other", pixels[3] == 0x73, pixels[3]);
    run(host, target, 0.5);
    let gone = host.rect(KEY).is_none();
    checks.check("which takes its place", gone && host.rect("panel").is_some(), ());
    host.update(|ui| ui.show(Front::Nothing));
    checks.check("closed, drawing stops", run(host, target, 2.), ());
}
