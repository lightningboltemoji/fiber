//! The profile switcher.

use fiber_ui::{
    host::Host,
    profiles::{Event, Import, NAME_KEY, PANEL_KEY, VEIL_KEY, avatar_key, item_key, source_key},
    sample,
};
use rune::{Key, Mods, render::Offscreen};

use super::*;

fn events(host: &mut Host) -> Vec<Event> {
    host.rt.state.profiles.events.drain(..).collect()
}

fn distance(host: &Host, index: usize) -> f32 {
    let ((x, y), (width, height)) = (center(host, &item_key(index)), host.rt.viewport());
    (x - width / 2.).hypot(y - height / 2.)
}

pub fn check_profiles(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    host.update(|ui| {
        ui.omnibar.open = false;
        sample::profiles(ui);
        ui.show(Front::Profiles);
    });
    host.frame(target);
    let inside = distance(host, 0);
    checks.check("items start in the hub", inside < 30., inside);
    run(host, target, 0.25);
    save(host, "profiles-1-coming");
    run(host, target, 1.);
    let out: Vec<_> = (0..3).map(|index| distance(host, index)).collect();
    checks.check("and come out to a ring", out.iter().all(|d| (d - 200.).abs() < 1.), &out);
    save(host, "profiles-2-ring");
    let veil = host.glass().into_iter().find(|(rect, ..)| rect[2] == 1280.);
    checks.check("the page is blurred", veil.is_some_and(|(.., o)| o == 1.), veil);
    let before = center(host, &item_key(0));
    run(host, target, 0.5);
    let after = center(host, &item_key(0));
    checks.check("which turns", after.0 > before.0 + 1., (before, after));

    host.pointer_move(after.0, after.1);
    let stopped = run(host, target, 3.);
    checks.check("until the pointer is on an item, and nothing's drawn", stopped, ());
    save(host, "profiles-3-hovered");
    host.pointer_move(5., 5.);
    checks.check("and turns again", !run(host, target, 0.5), ());
    host.set_reduced_motion(true);
    let stopped = run(host, target, 3.);
    checks.check("unless things aren't to move", stopped, ());
    host.set_reduced_motion(false);
    checks.check("which it hears of", !run(host, target, 0.5), ());

    click(host, &item_key(1));
    let picked = events(host);
    checks.check("a click picks", picked == [Event::Switch("/profiles/Work".into())], picked);
    host.pointer_move(5., 5.);
    host.key(Key::Text("w".into()), Mods::NONE);
    host.key(Key::Enter, Mods::NONE);
    let picked = events(host);
    checks.check("so does its name", picked == [Event::Switch("/profiles/Work".into())], picked);
    host.key(Key::Left, Mods::NONE);
    save(host, "profiles-4-selected");
    let said = read(host);
    checks.check("a screen reader says the one selected", said == "Home, current profile", said);
    host.key(Key::Text(" ".into()), Mods::NONE);
    let picked = events(host);
    checks.check("the window's own only closes it", picked == [Event::Close], picked);
    let kept = host.key(Key::Command('t'), CONTROL);
    checks.check("shortcuts wait", kept && events(host).is_empty(), kept);

    host.key(Key::Left, Mods::NONE);
    host.key(Key::Enter, Mods::NONE);
    run(host, target, 1.);
    checks.check("the last makes a new one", host.rect(PANEL_KEY).is_some(), ());
    host.key(Key::Enter, Mods::NONE);
    checks.check("which has to have a name", events(host).is_empty(), ());
    type_text(host, "Play ");
    host.commit("time ");
    click(host, &avatar_key(33));
    type_text(host, "2");
    run(host, target, 0.3);
    save(host, "profiles-5-new");
    host.key(Key::Enter, Mods::NONE);
    let made = events(host);
    checks.check("made", made == [Event::Create("Play time 2".into(), 33)], made);
    click(host, NAME_KEY);
    checks.check(
        "a click on it stays",
        events(host).is_empty() && host.rect(PANEL_KEY).is_some(),
        (),
    );
    host.set_size((700., 400.), 2.);
    run(host, target, 0.5);
    save(host, "profiles-6-small");
    host.key(Key::Escape, Mods::NONE);
    run(host, target, 1.);
    checks.check("Escape goes back", host.rect(&item_key(0)).is_some(), ());
    save(host, "profiles-7-small");
    host.set_size((1280., 800.), 2.);
    host.update(sample::import_sources);
    run(host, target, 0.5);
    click(host, &item_key(3));
    run(host, target, 0.8);
    host.key(Key::Down, Mods::NONE);
    save(host, "profiles-8-import");
    host.key(Key::Enter, Mods::NONE);
    let chosen = events(host);
    checks.check("one of another browser's is imported", chosen == [Event::Import(1)], chosen);
    host.update(|ui| ui.profiles.set_import(Import::Running("Copying cookies\u{2026}".into())));
    run(host, target, 0.5);
    save(host, "profiles-9-importing");
    host.key(Key::Enter, Mods::NONE);
    checks.check("once", events(host).is_empty(), ());
    let why = "Quit Chromium, then try again.";
    host.update(|ui| ui.profiles.set_import(Import::Failed(why.into())));
    run(host, target, 0.5);
    save(host, "profiles-9b-failed");
    click(host, &source_key(0));
    host.key(Key::Enter, Mods::NONE);
    let chosen = events(host);
    checks.check("until it fails", chosen == [Event::Import(0)], chosen);
    host.key(Key::Escape, Mods::NONE);
    run(host, target, 0.5);
    host.pointer_down(5., 5.);
    host.pointer_up(5., 5.);
    let left = events(host);
    checks.check("and a click beside it leaves", left == [Event::Close], left);

    host.update(|ui| ui.show(Front::Nothing));
    let gone = run(host, target, 2.);
    checks.check("closed, it goes and drawing stops", gone && host.rect(VEIL_KEY).is_none(), gone);
}
