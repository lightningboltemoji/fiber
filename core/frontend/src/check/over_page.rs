//! What's over the page, and in its place.

use fiber_ui::{
    find,
    host::{FORMAT, Host},
    sample,
};
use rune::{Key, Mods, render::Offscreen};

use super::{
    Drawn,
    tabs::{open_tabs, tab_events},
    *,
};

pub fn check_page(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::{
        page::{BAR_KEY, FILL_KEY, STATUS_KEYS},
        rect::Rect,
    };
    let [left, right] = STATUS_KEYS;
    host.update(|ui| ui.omnibar.open = false);
    host.update(|ui| ui.page.set_place(Rect { x: 0., y: 0., w: 1280., h: 800. }, 0.));
    let ends = run(host, target, 3.);
    checks.check("nothing over the page", ends && !host.rt.state.shows_anything(), ());

    host.update_page(|page| page.set_loading(true, 0.1));
    checks.check("a load starting draws nothing", host.frame(target) == Drawn::Same, ());
    run(host, target, 0.2);
    host.update_page(|page| page.set_loading(false, 1.));
    let ends = run(host, target, 1.);
    checks.check("nor does a quick one", ends && host.rect(BAR_KEY).is_none(), ());
    host.update_page(|page| page.set_loading(true, 0.1));
    run(host, target, 0.3);
    host.update_page(|page| page.set_loading(true, 0.4));
    run(host, target, 0.21);
    let filling = host.rect(FILL_KEY).map(|rect| rect[0]);
    checks.check("a slow one's bar fills from the left", filling < Some(0.), filling);
    let ends = run(host, target, 1.);
    let fill = host.rect(FILL_KEY);
    checks.check("as far as it's loaded", fill == Some([0., 0., 512., 3.]), fill);
    checks.check("and stays there, not drawing", ends && host.rt.state.shows_anything(), ends);
    host.update_page(|page| page.set_loading(true, 0.8));
    let ends = run(host, target, 3.);
    let fill = host.rect(FILL_KEY).map(|rect| rect[2]);
    checks.check("further", ends && fill == Some(1024.), fill);

    let long = "https://en.wikipedia.org/w/index.php?title=Optical_fiber&action=history&offset=20260114&limit=500&and=so_on_and_so_on_and_so_on_for_longer_than_half_of_it";
    host.update_page(|page| page.set_status("https://example.com/"));
    checks.check("a link crossed draws nothing", host.frame(target) == Drawn::Same, ());
    run(host, target, 0.8);
    let short = host.rect(left);
    let placed = short.is_some_and(|[x, y, w, h]| (x, y, h) == (10., 762., 28.) && w < 200.);
    checks.check("a link's URL is in the corner", placed && host.glass().len() == 1, short);
    host.update_page(|page| page.set_status(long));
    run(host, target, 0.5);
    let cut = host.rect(left).map(|rect| rect[2]);
    checks.check(
        "a long one gets half the width",
        cut.is_some_and(|w| (636. ..=640.).contains(&w)),
        cut,
    );
    save(host, "25-page");
    run(host, target, 3.);
    let whole = host.rect(left).map(|rect| rect[2]);
    checks.check("and then all it needs", whole > Some(800.), whole);

    host.update_page(|page| page.point((700., 400.)));
    let still = host.frame(target) == Drawn::Same;
    checks.check("the pointer moving elsewhere draws nothing", still, ());
    host.update_page(|page| page.point((200., 790.)));
    run(host, target, 0.5);
    let [x, _, w, _] = host.rect(right).unwrap_or_default();
    let clear = host.rect(left).is_none() && x >= 230. && x + w == 1270.;
    checks.check("it keeps out of the pointer's way", clear, (x, w));
    save(host, "26-status-right");
    host.update_page(|page| page.point((200., 400.)));
    run(host, target, 1.);
    let stays = host.rect(right).map(|rect| rect[2]);
    checks.check("and stays there once it's gone", stays == whole, stays);
    host.update_page(|page| page.set_status(""));
    run(host, target, 0.1);
    checks.check("it stays a moment", host.rect(right).is_some(), ());
    host.update_page(|page| page.set_loading(false, 1.));
    let ends = run(host, target, 2.);
    let gone = ends && !host.rt.state.shows_anything() && host.glass().is_empty();
    checks.check("then both go", gone && host.rect(BAR_KEY).is_none(), ends);
    let pixels = target.read(&host.gpu.device);
    checks.check("leaving nothing", pixels.iter().all(|byte| *byte == 0), ());

    host.update_page(|page| page.point((100., 790.)));
    host.update_page(|page| page.point((640., 400.)));
    host.update_page(|page| page.set_loading(true, 0.4));
    host.update_page(|page| page.set_status("https://example.com/"));
    host.update(|ui| ui.show_find(true));
    run(host, target, 1.);
    let there = host.rt.presented(left);
    checks.check("a corner the pointer has left is free", there.is_some(), there);
    host.update_page(|page| page.set_loading(false, 1.));
    let stays = !until(host, target, |host| host.rt.presented(left) != there);
    checks.check("a load ending doesn't move it", stays, host.rt.presented(left));
    host.update_page(|page| page.set_status(""));
    let bar = host.rt.presented(find::KEY);
    let mut lowest = f32::MAX;
    let goes = until(host, target, |host| host.rt.presented(left) != there);
    while let Some(([_, y, ..], _)) = host.rt.presented(left) {
        lowest = lowest.min(y);
        run(host, target, 0.01);
    }
    checks.check("it goes from where it is", goes && lowest >= 762., lowest);
    let now = host.rt.presented(find::KEY);
    checks.check("and what else is over the page stays", bar.is_some() && now == bar, now);
}

/// As in a popup's window, on the Mac.
pub fn check_address_bar(host: &mut Host, _: &Offscreen, checks: &mut Checks) {
    use fiber_ui::{
        address_bar::{AddressBar, KEY},
        page::BAR_KEY,
        prompt::key,
        rect::Rect,
    };
    let bar = |host: &str, rest: &str, warning: &str| AddressBar {
        height: 32.,
        start: 78.,
        host: host.into(),
        rest: rest.into(),
        warning: warning.into(),
    };
    host.set_size((480., 640.), 2.);
    let small = Offscreen::with_format(&host.gpu.device, 960, 1280, FORMAT);
    host.update(|ui| {
        ui.show(Front::Nothing);
        ui.prompts.set_active_tab(Some(7));
        ui.page.set_place(Rect { x: 0., y: 32., w: 480., h: 608. }, 0.);
        ui.address_bar = bar("portal.example.com", "/login?next=/vpn&and=so_on_and_so_on", "");
    });
    host.update_page(|page| page.set_loading(true, 0.4));
    run(host, &small, 1.);
    let got = host.rect(KEY);
    checks.check("it's over the page", got == Some([0., 0., 480., 32.]), got);
    let got = host.rect(BAR_KEY).map(|rect| rect[1]);
    checks.check("whose load shows on that", got == Some(32.), got);
    save(host, "32-address-bar");
    checks.check("it isn't pressed", !host.pointer_down(200., 16.), ());
    host.update(|ui| {
        let long = "login.company.com.account.sessions.portal.signin.evil.example";
        ui.address_bar = bar(long, "/login", "Not secure");
        ui.prompts.show(1, Some(7), sample::prompt("leave"));
    });
    run(host, &small, 2.);
    save(host, "32-address-bar-long");
    let got = host.rect(&key(1)).unwrap();
    checks.check("a prompt is on the page", got[1] >= 32., got);
    host.update(|ui| ui.set_alone(true));
    run(host, &small, 1.);
    checks.check("a page in full screen has none", host.rect(KEY).is_none(), host.rect(KEY));
    host.update(|ui| ui.set_alone(false));
    host.update(|ui| {
        ui.prompts.close(1);
        ui.address_bar = AddressBar::default();
    });
}

pub fn check_prompts(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::{
        prompt::{Ended, button_key, checkbox_key, choice_key, field_key, key},
        tabs::{Event, download_button_key, downloads::Action},
    };
    let ended =
        |host: &mut Host| -> Vec<Ended> { host.rt.state.prompts.events.drain(..).collect() };
    let show = |host: &mut Host, id, tab, name| {
        host.update(|ui| ui.prompts.show(id, tab, sample::prompt(name)));
    };
    let shown = |host: &Host| host.rt.state.prompts.shown();
    host.update(|ui| {
        ui.show(Front::Nothing);
        ui.prompts.set_active_tab(Some(7));
        ui.set_focused(true);
    });
    run(host, target, 1.);

    show(host, 1, Some(7), "leave");
    run(host, target, 0.5);
    let circle = host.rect(&key(1)).map(|rect| rect.map(f32::round));
    checks.check("a circle first", circle == Some([612., 172., 56., 56.]), circle);
    let glass = host.glass();
    checks.check("of glass", glass.len() == 1 && glass[0].1.round() == 28., &glass);
    save(host, "33-prompt-circle");
    run(host, target, 0.2);
    save(host, "34-prompt-opening");
    run(host, target, 1.);
    let [x, y, w, h] = host.rect(&key(1)).unwrap();
    let centered = (x + w / 2. - 640.).abs() < 1. && (y + h / 2. - 200.).abs() < 1.;
    checks.check("then it opens", centered && w > 300. && h < 90., (x, y, w, h));
    save(host, "35-prompt-leave");
    checks.check("a click beside it is the page's", !host.pointer_down(640., 600.), ());
    checks.check("one on it isn't", host.pointer_down(x + 20., y + 20.), ());
    host.pointer_up(x + 20., y + 20.);
    let got = ended(host);
    checks.check("and answers nothing", got.is_empty(), got);
    host.key(Key::Enter, Mods::NONE);
    let got = ended(host);
    checks.check("Enter presses the default", got == [Ended(1, Some(1))], got);
    host.key(Key::Enter, Mods::NONE);
    let got = ended(host);
    checks.check("once", got.is_empty() && shown(host).is_none(), got);
    run(host, target, 0.15);
    save(host, "36-prompt-folding");
    host.update(|ui| ui.prompts.close(1));
    let ends = run(host, target, 2.);
    let gone = ends && host.rect(&key(1)).is_none() && !host.rt.state.shows_anything();
    checks.check("it goes", gone && host.glass().is_empty(), ends);

    show(host, 2, Some(7), "location");
    run(host, target, 0.7);
    click(host, &button_key(2, 1));
    let got = ended(host);
    checks.check("no accepting it by surprise", got.is_empty(), got);
    run(host, target, 0.2);
    host.key(Key::Enter, Mods::NONE);
    run(host, target, 1.);
    let got = ended(host);
    checks.check("nor by Enter", got.is_empty(), got);
    save(host, "37-prompt-permission");
    let said = read(host);
    checks.check("a screen reader says what it asks", said == "Know your location", said);
    show(host, 3, None, "extension");
    checks.check("the window's comes first", shown(host) == Some(3), shown(host));
    run(host, target, 2.);
    checks.check("in place of the tab's", host.rect(&key(2)).is_none(), host.glass().len());
    save(host, "38-prompt-extension");
    click(host, &checkbox_key(3));
    checks.check("a checkbox", host.rt.state.prompts.is_checked(3), ());
    run(host, target, 0.3);
    click(host, &button_key(3, 1));
    let got = ended(host);
    checks.check("a click accepts it", got == [Ended(3, Some(1))], got);
    host.update(|ui| ui.prompts.close(3));
    checks.check("then the tab's is back", shown(host) == Some(2), shown(host));
    run(host, target, 0.6);
    host.update(|ui| ui.prompts.set_active_tab(Some(8)));
    run(host, target, 1.);
    checks.check("it goes with its tab", host.rect(&key(2)).is_none(), shown(host));
    host.update(|ui| ui.prompts.set_active_tab(Some(7)));
    run(host, target, 0.1);
    click(host, &key(2));
    host.update(|ui| ui.show(Front::Omnibar));
    checks.check("and under the omnibar", shown(host).is_none(), ());
    host.update(|ui| ui.show(Front::Nothing));
    host.key(Key::Escape, Mods::NONE);
    let got = ended(host);
    checks.check("Escape dismisses one that can't be cancelled", got == [Ended(2, None)], got);
    host.update(|ui| ui.prompts.close(2));

    show(host, 4, Some(7), "sign-in");
    host.key(Key::Text("a".into()), Mods::NONE);
    run(host, target, 2.);
    type_text(host, "da");
    checks.check("typing a name", !host.rt.state.prompts.is_typing_password(), ());
    host.key(Key::Tab, Mods::NONE);
    type_text(host, "hunter2");
    checks.check("then a password", host.rt.state.prompts.is_typing_password(), ());
    host.commit("!");
    run(host, target, 0.3);
    save(host, "39-prompt-sign-in");
    let typed =
        |host: &Host, id, field| host.rt.state.prompts.field_text(id, field).map(String::from);
    let got = (typed(host, 4, 0), typed(host, 4, 1));
    let expected = (Some("ada".into()), Some("hunter2!".into()));
    checks.check("both are kept", got == expected, got);
    click(host, &field_key(4, 0));
    type_text(host, "s");
    host.key(Key::Tab, SHIFT);
    type_text(host, "secret");
    host.key(Key::Enter, Mods::NONE);
    let got = (typed(host, 4, 1), ended(host));
    let expected = (Some("secret".into()), vec![Ended(4, Some(1))]);
    checks.check("Tab goes round them, and Enter is OK", got == expected, got);
    show(host, 5, Some(7), "script");
    show(host, 6, Some(7), "downloads");
    let got = ended(host);
    checks.check("another takes its place", got == [Ended(5, None)], got);
    for id in [4, 5] {
        host.update(|ui| ui.prompts.close(id));
    }
    host.update(|ui| ui.prompts.set_downloads(sample::downloads_going_on()));
    run(host, target, 2.);
    save(host, "40-prompt-downloads");
    let tall = host.rect(&key(6)).unwrap()[3];
    click(host, &download_button_key("going", Action::Cancel));
    let got = tab_events(host);
    let expected = Event::Download("going".into(), Action::Cancel);
    checks.check("a download it waits for", got == [expected], got);
    let mut left = sample::downloads_going_on();
    left.remove(0);
    host.update(|ui| ui.prompts.set_downloads(left));
    run(host, target, 1.);
    let short = host.rect(&key(6)).unwrap()[3];
    checks.check("it shrinks as they finish", (tall - short).round() == 54., (tall, short));
    host.key(Key::Escape, Mods::NONE);
    host.update(|ui| ui.prompts.close(6));

    show(host, 7, Some(7), "long");
    run(host, target, 2.);
    let [_, y, _, h] = host.rect(&key(7)).unwrap();
    checks.check("a long one fits", y == 24. && h == 752., (y, h));
    save(host, "41-prompt-long");
    host.scroll(640., 400., (0., -300.), None);
    run(host, target, 0.6);
    save(host, "42-prompt-long-scrolled");
    host.update(|ui| ui.prompts.close(7));

    ended(host);
    show(host, 9, Some(7), "certificates");
    run(host, target, 2.);
    let chosen = |host: &Host| host.rt.state.prompts.choice(9);
    checks.check("the first is chosen", chosen(host) == Some(0), chosen(host));
    save(host, "42-prompt-choices");
    let [_, top, _, height] = host.rect(&key(9)).unwrap();
    let is_in_sight = |host: &Host, choice| {
        let row = host.rect(&choice_key(9, choice));
        row.is_some_and(|[_, y, _, h]| y >= top && y + h <= top + height - 50.)
    };
    checks.check("more than fit don't show", !is_in_sight(host, 5), host.rect(&choice_key(9, 5)));
    click(host, &choice_key(9, 1));
    checks.check("a click chooses", chosen(host) == Some(1), chosen(host));
    for _ in 0..9 {
        host.key(Key::Down, Mods::NONE);
    }
    run(host, target, 1.);
    checks.check("as the keys do, up to the last", chosen(host) == Some(5), chosen(host));
    checks.check("which scrolls into sight", is_in_sight(host, 5), host.rect(&choice_key(9, 5)));
    save(host, "42-prompt-choices-scrolled");
    host.key(Key::Enter, Mods::NONE);
    let got = ended(host);
    checks.check("Enter doesn't send it", got.is_empty(), got);
    click(host, &button_key(9, 1));
    let got = (ended(host), chosen(host));
    checks.check("a click does", got == (vec![Ended(9, Some(1))], Some(5)), got);
    host.update(|ui| ui.prompts.close(9));
    host.set_size((420., 500.), 2.);
    let narrow = Offscreen::with_format(&host.gpu.device, 840, 1000, FORMAT);
    show(host, 8, Some(7), "sign-in");
    run(host, &narrow, 2.);
    save(host, "43-prompt-narrow");
    let [x, _, w, _] = host.rect(&key(8)).unwrap();
    checks.check("one in a narrow window fits", x >= 24. && x + w <= 396., (x, w));
}

pub fn check_find(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::{
        find::{CLOSE_KEY, Event, FIELD_KEY, KEY, NEXT_KEY, PREVIOUS_KEY},
        prompt::{button_key, key},
        ui::Keyboard,
    };
    let told = |host: &mut Host| -> Vec<Event> { host.rt.state.find.events.drain(..).collect() };
    let matches = |host: &mut Host, matches| host.update(|ui| ui.find.matches = matches);
    host.update(|ui| {
        ui.show(Front::Nothing);
        ui.show_find(true);
        ui.take_keyboard(Keyboard::Find);
        ui.set_focused(true);
    });
    let ends = run(host, target, 2.);
    let place = host.rect(KEY);
    let placed = place == Some([944., 16., 320., 40.]) && host.glass().len() == 1;
    checks.check("in the top right corner", ends && placed, place);
    type_text(host, "fib");
    let got = told(host);
    let last = match got.last() {
        Some(Event::Text(contents)) => contents.text.clone(),
        _ => String::new(),
    };
    checks.check("it says what's typed", got.len() == 3 && last == "fib", got);
    for (count, expected) in [
        (None, ""),
        (Some((0, 0)), "No matches"),
        (Some((1, 0)), "1 match"),
        (Some((12, 0)), "12 matches"),
        (Some((1234567, 1024)), "1,024 of 1,234,567"),
    ] {
        matches(host, count);
        let got = host.rt.state.find.count();
        checks.check("the count", got == expected, got);
    }
    run(host, target, 0.4);
    save(host, "44-find");
    host.key(Key::Enter, Mods::NONE);
    host.key(Key::Enter, SHIFT);
    click(host, NEXT_KEY);
    click(host, PREVIOUS_KEY);
    click(host, CLOSE_KEY);
    host.key(Key::Escape, Mods::NONE);
    use Event::{Close, Next, Previous};
    let got = told(host);
    let expected = [Next, Previous, Next, Previous, Close, Close];
    checks.check("Enter, Shift+Enter, its buttons and Escape", got == expected, got);
    matches(host, Some((0, 0)));
    click(host, NEXT_KEY);
    let got = told(host);
    checks.check("nothing to go to without matches", got.is_empty(), got);
    run(host, target, 0.4);
    save(host, "45-find-none");
    host.update(|ui| ui.find.set("other", (0, 5)));
    let got = (told(host), host.rt.state.selected_text().to_string());
    checks.check("text from the browser isn't the user's", got.0.is_empty(), &got.0);
    checks.check("it's there to copy", got.1 == "other", got.1);
    checks.check("a click beside it is the page's", !host.pointer_down(640., 36.), ());

    let finds = |host: &mut Host| {
        host.catch_up();
        host.rt.state.finds()
    };
    host.update(|ui| ui.prompts.show(1, None, sample::prompt("leave")));
    checks.check("a prompt takes the keyboard", !finds(host), ());
    run(host, target, 1.5);
    save(host, "46-find-and-prompt");
    click(host, FIELD_KEY);
    checks.check("a click gives it back", finds(host), ());
    type_text(host, "s");
    let got = told(host);
    checks.check("to type in", !got.is_empty() && host.rt.state.find.field.text.contains('s'), got);
    let [x, y, _, _] = host.rect(&key(1)).unwrap();
    host.pointer_down(x + 20., y + 20.);
    host.pointer_up(x + 20., y + 20.);
    checks.check("one on the prompt takes it", !finds(host), ());
    click(host, &button_key(1, 0));
    host.update(|ui| ui.prompts.close(1));
    checks.check("which it has again after", finds(host), ());
    host.update(|ui| ui.show_find(false));
    let ends = run(host, target, 2.);
    let gone = ends && !host.rt.state.shows_anything() && host.glass().is_empty();
    checks.check("closed, it's gone", gone, ends);
}

pub fn check_page_menu(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::menu::{Choice, Entry, Event};
    let choice = |id, title: &str, enabled| {
        Entry::Choice(Choice { id, title: title.into(), enabled, ..Choice::default() })
    };
    let show = |host: &mut Host, at| {
        let more = Entry::Items("Video frame".into(), vec![choice(5, "Copy video frame", true)]);
        let checked = Choice {
            id: 3,
            title: "Loop".into(),
            enabled: true,
            checked: true,
            ..Choice::default()
        };
        let entries = vec![
            choice(1, "Open link in new tab", true),
            choice(2, "Paste", false),
            Entry::Separator,
            Entry::Choice(checked),
            more,
            choice(6, "Inspect", true),
        ];
        // The last one is gone.
        run(host, target, 0.5);
        host.show_menu(at, entries);
        run(host, target, 0.5);
    };
    let told = |host: &mut Host| -> Vec<Event> {
        host.catch_up();
        host.rt.state.menu.events.drain(..).collect()
    };
    host.update(|ui| ui.show(Front::Nothing));
    show(host, (300., 200.));
    save(host, "47-page-menu");
    checks.check("a menu is glass", host.glass().len() == 1, host.glass().len());
    checks.check("the pointer is the menu's", host.pointer_move(900., 600.), ());
    click(host, "menu-item1");
    let got = told(host);
    checks.check("an item that's off does nothing", got.is_empty(), got);
    click(host, "menu-item0");
    let got = told(host);
    checks.check("one that isn't is chosen", got == [Event::Chosen(1), Event::Closed], got);
    run(host, target, 0.5);
    let ends = run(host, target, 1.);
    checks.check("and it goes", ends && !host.rt.state.shows_anything(), ends);

    show(host, (300., 200.));
    host.update(|ui| {
        let title = "Copy frame".into();
        ui.menu.update(Choice { id: 5, title, enabled: true, ..Choice::default() });
    });
    let on = center(host, "menu-item4");
    host.pointer_move(on.0, on.1);
    run(host, target, 0.6);
    save(host, "48-page-submenu");
    click(host, "menu-item4-sub-item0");
    let got = told(host);
    checks.check("one in a submenu", got == [Event::Chosen(5), Event::Closed], got);

    host.pointer_move(900., 600.);
    let within = Entry::Items("Within".into(), vec![choice(8, "Innermost", true)]);
    let outer = Entry::Items("Extension".into(), vec![choice(7, "First", true), within]);
    host.show_menu((300., 200.), vec![choice(1, "Hides", true), choice(2, "Stays", true), outer]);
    host.update(|ui| {
        ui.menu.update(Choice { id: 1, hidden: true, ..Choice::default() });
    });
    run(host, target, 0.5);
    for key in ["menu-item1", "menu-item1-sub-item1"] {
        let on = center(host, key);
        host.pointer_move(on.0, on.1);
        run(host, target, 0.6);
    }
    save(host, "49-page-submenus");
    checks.check("submenus are glass too", host.glass().len() == 3, host.glass().len());
    let on = center(host, "menu-item1-sub-item1-sub-item0");
    checks.check("a right-click on one is the menu's", host.right_button(true, on.0, on.1), ());
    host.right_button(false, on.0, on.1);
    checks.check("and it stays", host.rt.state.menu.is_open(), ());
    click(host, "menu-item1-sub-item1-sub-item0");
    let got = told(host);
    checks.check("one in a submenu's submenu", got == [Event::Chosen(8), Event::Closed], got);

    host.pointer_move(900., 600.);
    show(host, (300., 200.));
    host.key(Key::Down, Mods::NONE);
    host.key(Key::Enter, Mods::NONE);
    let got = told(host);
    // Rune starts at one that's checked.
    checks.check("one by keys", got == [Event::Chosen(3), Event::Closed], got);
    show(host, (300., 200.));
    host.key(Key::Escape, Mods::NONE);
    let got = told(host);
    checks.check("Escape closes it", got == [Event::Closed], got);
    show(host, (300., 200.));
    let used = host.pointer_down(900., 600.);
    host.pointer_up(900., 600.);
    let got = told(host);
    checks.check("so does a click off it", used && got == [Event::Closed], got);
    show(host, (300., 200.));
    let used = host.right_button(true, 900., 600.);
    let got = told(host);
    checks.check("a right one there is the page's", !used && got == [Event::Closed], got);
    show(host, (1270., 790.));
    let [x, y, w, h] = host.rect("menu-menu").unwrap();
    let fits = x >= 0. && y >= 0. && x + w <= 1280. && y + h <= 800.;
    checks.check("by the window's corner it fits", fits, (x, y, w, h));
}

pub fn check_notices(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::notice::{AGAIN_KEY, Again};
    host.update(|ui| {
        ui.show(Front::Nothing);
        sample::tabs(ui, 9);
        ui.set_active_tab(Some(13));
    });
    run(host, target, 1.);
    host.update(|ui| ui.notices.say_again(Again::CloseWindow));
    run(host, target, 0.5);
    let place = host.rect(AGAIN_KEY).map(|rect| rect.map(f32::round));
    checks.check("in the top right corner", place == Some([1000., 16., 264., 54.]), place);
    save(host, "49-press-again");
    checks.check("clicks go through it", !host.pointer_down(1100., 40.), ());
    run(host, target, 1.);
    host.update(|ui| ui.notices.say_again(Again::CloseWindow));
    run(host, target, 1.8);
    let says = host.rt.state.notices.says_again(Again::CloseWindow);
    checks.check("said again, it stays longer", says, ());
    let ends = run(host, target, 3.);
    let gone = ends && !host.rt.state.shows_anything() && host.glass().is_empty();
    checks.check("then it goes", gone, ends);
}

/// Tabs opened behind the page, whose edges show under it.
pub fn check_edge(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::{
        column::edge::{close_key, edge_key},
        tabs::Event,
    };
    let shows = |host: &Host| host.rt.state.edge.is_shown();
    let open = |host: &mut Host, tab: i32| {
        host.update(|ui| {
            ui.edge.pointer = (300., 300.);
            ui.edge.show(tab, 13);
        });
    };
    host.update(|ui| {
        ui.show(Front::Nothing);
        sample::tabs(ui, 9);
        ui.tabs.tabs.iter_mut().for_each(|tab| tab.loading = false);
        ui.set_active_tab(Some(13));
    });
    run(host, target, 1.);
    open(host, 14);
    run(host, target, 0.1);
    save(host, "50-opened-falling");
    let y = host.rect("falling-14").map_or(0., |rect| rect[1]);
    checks.check("it falls from the pointer", y > 270. && y < 860., y);
    run(host, target, 1.);
    let top = host.rect(&edge_key(14)).map(|rect| rect[1].round());
    checks.check("and its edge shows at the bottom", top == Some(746.), top);
    checks.check("which clicks elsewhere go through", !host.pointer_down(640., 400.), ());
    host.pointer_up(640., 400.);
    save(host, "51-opened-behind");
    open(host, 15);
    run(host, target, 1.);
    let tops = [14, 15].map(|tab| host.rect(&edge_key(tab)).map(|rect| rect[1].round()));
    checks.check("another goes in front of it", tops == [Some(735.), Some(746.)], tops);
    save(host, "52-opened-two");
    let on = (640., 775.);
    host.pointer_move(on.0, on.1);
    run(host, target, 4.);
    checks.check("it stays for the pointer", shows(host), ());
    click(host, &close_key(15));
    let got = tab_events(host);
    checks.check("its close button", got == [Event::Close(15)], got);
    host.pointer_move(on.0, on.1);
    host.pointer_down(on.0, on.1);
    host.pointer_up(on.0, on.1);
    let got = tab_events(host);
    checks.check("a click goes to it", got == [Event::Select(15)], got);
    let area = fiber_ui::rect::Rect { x: 0., y: 0., w: 1280., h: 800. };
    host.update(|ui| {
        ui.column.go(fiber_ui::column::How::Switched, fiber_ui::column::Way::Down, area, None)
    });
    let from = host.rt.state.column.offset();
    checks.check("from where its edge is", from == (0., 746.), from);
    run(host, target, 1.);
    host.pointer_move(400., 400.);
    let ends = run(host, target, 4.);
    checks.check("it goes once the pointer does", ends && !shows(host), ends);

    open(host, 14);
    run(host, target, 1.);
    drag(host, on, (on.0, on.1 + 12.));
    host.pointer_up(on.0, on.1 + 12.);
    checks.check("a little pull springs back", shows(host) && tab_events(host).is_empty(), ());
    drag(host, on, (on.0, on.1 + 24.));
    host.pointer_up(on.0, on.1 + 24.);
    checks.check("a longer one sinks it", !shows(host) && tab_events(host).is_empty(), ());
    host.pointer_move(400., 400.);
    open(host, 14);
    host.update(|ui| ui.set_active_tab(Some(14)));
    checks.check("and so does going to another tab", !shows(host), ());
}

pub fn check_stand_ins(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::{
        rect::Rect,
        stand_in::{BUTTON_KEY, Crash, Event, HELP_KEY, StandIn},
    };
    let told =
        |host: &mut Host| -> Vec<Event> { host.rt.state.stand_in_events.drain(..).collect() };
    let page = Rect { x: 0., y: 0., w: 1280., h: 800. };
    host.update(|ui| {
        ui.show(Front::Nothing);
        ui.page.set_place(page, 0.);
        ui.stand_in = StandIn::NewTab;
    });
    let ends = run(host, target, 1.);
    checks.check("a mark on a new tab", ends && host.glass().is_empty(), ends);
    save(host, "52-new-tab");
    host.pointer_down(200., 200.);
    host.pointer_up(200., 200.);
    let got = told(host);
    checks.check("a click there opens the omnibar", got == [Event::OpenOmnibar], got);
    host.update(|ui| ui.stand_in = StandIn::Incognito);
    run(host, target, 1.);
    save(host, "53-incognito");
    host.update(|ui| {
        ui.stand_in = StandIn::Crash(Crash {
            title: "Aw, Snap!".into(),
            message: "Something went wrong while displaying this webpage.".into(),
            suggestions: vec!["Close other tabs".into(), "Restart Fiber".into()],
            code: "Error code: SIGSEGV".into(),
            button: "Reload".into(),
            help: "Learn more".into(),
        });
    });
    run(host, target, 1.);
    save(host, "54-crashed");
    click(host, BUTTON_KEY);
    click(host, HELP_KEY);
    host.pointer_down(200., 200.);
    host.pointer_up(200., 200.);
    let got = told(host);
    checks.check("a crash's buttons", got == [Event::Button, Event::Help], got);
    host.update(|ui| ui.stand_in = StandIn::None);
    let ends = run(host, target, 1.);
    checks.check("a page is itself again", ends && !host.rt.state.shows_anything(), ends);
}

pub fn check_peek(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::{
        peek::{CARD_KEY, CLOSE_KEY, EXPAND_KEY, Event, How},
        rect::Rect,
    };
    let page = Rect { x: 0., y: 0., w: 1280., h: 800. };
    let card = page.inset(39., 39.);
    let told = |host: &mut Host| -> Vec<Event> { host.rt.state.peek.events.drain(..).collect() };
    let set = |host: &mut Host, tab, how| host.update(|ui| ui.peek.set(tab, how, page, card));
    let place = |host: &Host| host.peek_frame().and_then(|frame| frame.card).map(|card| card.0);
    let cover = |host: &Host| host.peek_frame().map(|frame| frame.cover);
    let at_card = Some([39., 39., 1202., 722.]);
    host.update(|ui| {
        ui.show(Front::Nothing);
        ui.peek.pointer = (300., 500.);
    });
    run(host, target, 1.);
    set(host, Some(21), How::Opened);
    run(host, target, 0.06);
    let [x, y, w, _] = place(host).unwrap();
    checks.check("it grows from the pointer", x > 39. && w < 1000. && y > 39., (x, y, w));
    checks.check("as the page behind blurs", cover(host).is_some_and(|c| c < 0.9), cover(host));
    run(host, target, 0.1);
    save(host, "59-peek-opening");
    let ends = run(host, target, 3.);
    let done = ends && place(host) == at_card && cover(host) == Some(1.);
    checks.check("to its card", done, (place(host), cover(host)));
    save(host, "60-peek");
    checks.check("the card's page has its clicks", !host.pointer_down(600., 400.), ());
    host.pointer_down(600., 20.);
    host.pointer_up(600., 20.);
    click(host, CLOSE_KEY);
    click(host, EXPAND_KEY);
    let got = told(host);
    let expected = [Event::Close(21), Event::Close(21), Event::Expand(21)];
    checks.check("a click beside it, and its buttons", got == expected, got);

    set(host, None, How::AtOnce);
    host.frame(target);
    checks.check("it goes at once with its tab", place(host).is_none(), place(host));
    let left = [CLOSE_KEY, EXPAND_KEY, CARD_KEY].map(|key| host.rect(key));
    checks.check("and leaves nothing over the next one's page", left == [None; 3], left);
    run(host, target, 1.);
    set(host, Some(21), How::AtOnce);
    host.frame(target);
    let whole =
        |host: &Host| host.peek_frame().map(|it| (it.card.map(|(_, opacity)| opacity), it.cover));
    let is_whole = whole(host) == Some((Some(1.), 1.));
    checks.check("and is back at once", place(host) == at_card && is_whole, whole(host));
    set(host, None, How::Closed);
    run(host, target, 0.05);
    let cover = whole(host).map_or(0., |(_, cover)| cover);
    checks.check("closed after that, it still goes slowly", cover > 0. && cover < 1., cover);
    run(host, target, 1.);
    set(host, Some(21), How::AtOnce);
    run(host, target, 0.05);
    set(host, None, How::Expanded);
    run(host, target, 0.1);
    let growing = place(host).unwrap();
    let grows = growing[2] > 1202. && growing[2] < 1280.;
    checks.check("expanded, it grows", grows, growing);
    let ends = run(host, target, 2.);
    let gone = ends && host.peek_frame().is_none() && !host.rt.state.shows_anything();
    checks.check("to a page like any other", gone, ends);
    set(host, Some(22), How::Opened);
    run(host, target, 1.5);
    set(host, None, How::Closed);
    run(host, target, 0.1);
    save(host, "61-peek-closing");
    let ends = run(host, target, 2.);
    let gone = ends && host.peek_frame().is_none() && host.glass().is_empty();
    checks.check("closed, it's gone", gone, ends);

    open_tabs(host, target, 9);
    let count = host.rt.state.tabs.rows().len();
    let last = host.rt.state.tabs.rows().last().and_then(|row| row.tab).unwrap().id;
    host.update(|ui| ui.tabs.set_peeks(vec![(12, last)]));
    run(host, target, 0.6);
    save(host, "62-peek-in-tabs");
    let rows = host.rt.state.tabs.rows().len();
    checks.check("a peek has no row of its own", rows == count - 1, (count, rows));
    let mut tabs = host.rt.state.tabs.tabs.clone();
    tabs.reverse();
    host.update(|ui| ui.tabs.set_tabs(tabs, Some(last)));
    checks.check("the tab it's over stands for it", host.rt.state.tabs.leads(12), ());
}

pub fn check_passthrough(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::passthrough::{CLOSE_KEY, KEY};
    let ended = |host: &mut Host| std::mem::take(&mut host.rt.state.passthrough.ended);
    host.update(|ui| {
        ui.show(Front::Nothing);
        ui.passthrough.set_shown(true);
    });
    run(host, target, 1.);
    let rect = host.rect(KEY);
    checks.check("in the corner", rect == Some([1220., 64., 44., 76.]), rect);
    host.update(|ui| ui.passthrough.hold(true));
    run(host, target, 0.5);
    save(host, "passthrough-1-held");
    host.update(|ui| ui.passthrough.hold(false));
    let stops = run(host, target, 2.);
    checks.check("Escape let go does nothing", stops && !ended(host), stops);
    host.update(|ui| ui.passthrough.hold(true));
    run(host, target, 1.2);
    checks.check("held, it ends it", ended(host), ());
    click(host, CLOSE_KEY);
    checks.check("so does the button", ended(host), ());
    host.update(|ui| ui.passthrough.set_shown(false));
    checks.check("and it goes", run(host, target, 2.) && host.rect(KEY).is_none(), ());
}

pub fn check_bubbles(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::bubbles::{Event, Window, close_key, key, panel_key};
    let events = |host: &mut Host| host.rt.state.bubbles.events.drain(..).collect::<Vec<_>>();
    let window = |title: &str, site: &str| Window {
        title: title.into(),
        site: site.into(),
        icon: None,
        size: (300., 240.),
    };
    host.update(|ui| {
        ui.show(Front::Nothing);
        ui.bubbles.set_window(1, window("Vault", ""));
        ui.bubbles.show(1, true);
    });
    run(host, target, 1.);
    let rects = (host.rect(&key(1)), host.rect(&panel_key(1)));
    let expected = (Some([1220., 64., 44., 76.]), Some([900., 64., 312., 252.]));
    checks.check("a bubble, with its panel beside it", rects == expected, rects);
    let page = host.extension_page(1);
    let is_there = page.is_some_and(|(page, opacity)| (page.x, page.y, opacity) == (906., 70., 1.));
    checks.check("the page goes in that", is_there, page);
    save(host, "bubbles-1-open");

    host.update(|ui| {
        ui.bubbles.set_window(2, window("Notes", "notes.example.com"));
        ui.bubbles.show(2, true);
    });
    run(host, target, 1.);
    let got = events(host);
    checks.check("another's closes it", got == [Event::Open(1, false)], got);
    save(host, "bubbles-2-two");
    let on = center(host, &key(2));
    let to = (on.0 - 60., on.1 + 40.);
    drag(host, on, to);
    host.frame(target);
    let left = |host: &Host| {
        (host.rect(&panel_key(2)).map(|it| it[0]), host.extension_page(2).map(|(page, _)| page.x))
    };
    let (glass, page) = left(host);
    let is_under = glass.zip(page).is_some_and(|(glass, page)| page - glass == 6.);
    checks.check("dragged while open, its glass keeps up with its page", is_under, (glass, page));
    host.pointer_up(to.0, to.1);
    drag(host, to, on);
    host.pointer_up(on.0, on.1);
    let on = center(host, &key(1));
    drag(host, on, (120., 700.));
    host.pointer_up(120., 700.);
    run(host, target, 1.);
    let moved = host.rect(&key(1));
    checks.check("a drag moves it", moved == Some([98., 678., 44., 44.]), moved);
    checks.check("and no more", events(host).is_empty(), ());
    click(host, &key(1));
    run(host, target, 1.);
    let got = events(host);
    let swapped = [Event::Open(1, true), Event::Open(2, false)];
    checks.check("a click opens it", got == swapped, got);
    save(host, "bubbles-3-moved");
    click(host, &close_key(1));
    let got = events(host);
    checks.check("its button closes the window", got == [Event::Close(1)], got);

    host.update(|ui| ui.show_find(true));
    run(host, target, 1.);
    let clear = host.rect(&key(2));
    checks.check("they keep clear of the find bar", clear.is_some_and(|it| it[1] >= 66.), clear);
    host.update(|ui| ui.show(Front::Omnibar));
    run(host, target, 0.5);
    let page = host.extension_page(1);
    checks.check("the omnibar covers their pages", page.is_some_and(|(_, o)| o == 0.), page);
    host.update(|ui| {
        ui.show(Front::Nothing);
        ui.show_find(false);
        ui.bubbles.remove(1);
        ui.bubbles.remove(2);
    });
    checks.check("removed, they go", run(host, target, 2.) && host.rect(&key(1)).is_none(), ());
}

/// Going from one page to another, whose pages the browser moves to where this says.
pub fn check_column(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::column::{CLOSED, How, Way};
    let area = fiber_ui::rect::Rect { x: 0., y: 0., w: 1280., h: 800. };
    let go = |host: &mut Host, how: How, down: bool| {
        host.update(|ui| ui.column.go(how, Way::vertical(down), area, None));
        run(host, target, 0.05);
        host.rt.state.column.frame()
    };
    let at_rest = |host: &mut Host| !host.rt.state.column.is_away() && host.glass().is_empty();
    host.update(|ui| {
        ui.show(Front::Nothing);
        sample::tabs(ui, 9);
        ui.set_active_tab(Some(13));
    });
    run(host, target, 1.);

    let front = go(host, How::Switched, true).map_or(0., |frame| frame.front.rect.y);
    checks.check("a page further down comes from below", front > 0. && front < 200., front);
    let ends = run(host, target, 2.);
    checks.check("and gets there", ends && at_rest(host), ends);
    let front = go(host, How::Switched, false).map_or(0., |frame| frame.front.rect.y);
    checks.check("one further up from above", front < 0. && front > -200., front);
    let front = go(host, How::Closed, true).map(|frame| (frame.front.rect.y, frame.left.is_none()));
    let sheets = |host: &Host| fiber_ui::column::sheets(&host.rt.state.column);
    let closed = sheets(host).iter().any(|it| it.key == CLOSED && it.picture == 1. && it.is_behind);
    let is_so = closed && front.is_some_and(|it| it.0 > 0. && it.1);
    checks.check("one that closed is a picture under it", is_so, front);
    let ends = run(host, target, 2.);
    checks.check("which goes", ends && at_rest(host), ends);

    go(host, How::Opened, true);
    let ends = run(host, target, 2.);
    checks.check("a new tab goes all the way", ends && at_rest(host), ends);
    check_new_tab_edge(host, target, checks, area);
    host.update(|ui| {
        ui.stand_in = fiber_ui::stand_in::StandIn::None;
        ui.column.still = true;
        ui.column.go(How::Switched, Way::Down, area, None);
    });
    checks.check("with less motion, it's there at once", at_rest(host), ());
    host.update(|ui| ui.column.still = false);
}

/// The edge of the page that a new tab was opened from, which is as much on it as its mark is.
fn check_new_tab_edge(
    host: &mut Host,
    target: &Offscreen,
    checks: &mut Checks,
    area: fiber_ui::rect::Rect,
) {
    use fiber_ui::{
        column::{How, Way, edge},
        stand_in::{Event, StandIn},
    };
    let shown = |host: &Host| host.rect(&edge::edge_key(12));
    // Where that is from the page's top, for each frame until it's there.
    let steps = |host: &mut Host, seconds: f64| {
        let start = Instant::now();
        let mut off = vec![];
        while start.elapsed().as_secs_f64() < seconds {
            let drew = host.frame(target) != Drawn::Same;
            let ui = &host.rt.state;
            let (top, scale) = match ui.back.page_place() {
                Some((rect, scale)) => (rect.y, scale),
                None => (ui.column.offset().1, 1.),
            };
            if drew && let Some([_, y, _, h]) = shown(host) {
                off.push(((y - top) / scale + edge::OVER).abs().max((h / scale - 72.).abs()));
            }
            host.wait();
        }
        (off.len() > 3 && off.iter().all(|off| *off < 0.6), off)
    };
    host.update(|ui| {
        ui.page.set_place(area, 0.);
        ui.stand_in = StandIn::NewTab;
        ui.new_tab_from = Some(12);
        ui.column.go(How::Opened, Way::Down, area, None);
        ui.show(Front::Omnibar);
    });
    run(host, target, 0.05);
    // The browser says that it's a new tab before it says where it's from.
    host.update(|ui| ui.new_tab_from = Some(13));
    run(host, target, 0.02);
    host.update(|ui| ui.new_tab_from = Some(12));
    run(host, target, 0.01);
    let other = host.rect(&edge::edge_key(13));
    checks.check("it's never seen as from another", other.is_none(), other);
    let top = shown(host).map_or(0., |[_, y, ..]| y);
    let at = (((top + edge::OVER / 2.) * 2.) as u32 * target.width + 200) as usize * 4;
    let alpha = target.read(&host.gpu.device)[at + 3];
    checks.check("on its way, its top is in sight", top > 0. && alpha == 255, (top, alpha));
    save(host, "52-new-tab-from-moving");
    let (is_on_it, off) = steps(host, 0.7);
    checks.check("a new tab comes with the edge of the page it's from", is_on_it, off);
    let edge = [32., -edge::OVER, 1216., 72.];
    checks.check("at its top", shown(host) == Some(edge), shown(host));
    run(host, target, 0.5);
    save(host, "53-new-tab-from");
    host.pointer_move(640., 20.);
    host.pointer_move(641., 20.);
    run(host, target, 0.5);
    save(host, "54-new-tab-from-hovered");
    click(host, &edge::close_key(12));
    let got = tab_events(host);
    checks.check("its close button", got == [fiber_ui::tabs::Event::Close(12)], got);
    host.rt.state.stand_in_events.clear();
    host.pointer_down(500., 30.);
    host.pointer_up(500., 30.);
    let got: Vec<_> = host.rt.state.stand_in_events.drain(..).collect();
    checks.check("a click goes back to it", got == [Event::GoBack], got);

    host.update(|ui| ui.show(Front::Tabs));
    let (is_on_it, off) = steps(host, 0.7);
    checks.check("stepping back, it stays on the page", is_on_it, off);
    let opacity = |host: &Host, key: &str| host.rt.presented(key).map(|(_, opacity)| opacity);
    let outline = |host: &Host| opacity(host, "new-tab-edge-outline");
    run(host, target, 0.6);
    let looks = (opacity(host, &edge::edge_key(12)), outline(host));
    checks.check("as an outline", looks == (Some(0.), Some(1.)), looks);
    save(host, "55-new-tab-from-back");
    host.update(|ui| ui.show(Front::Nothing));
    let (is_on_it, off) = steps(host, 0.7);
    checks.check("and as that comes back", is_on_it, off);
    checks.check("where it was", shown(host) == Some(edge), shown(host));
    run(host, target, 0.6);
    let looks = (opacity(host, &edge::edge_key(12)), outline(host));
    checks.check("and as it was", looks == (Some(1.), None), looks);

    host.update(|ui| {
        ui.stand_in = StandIn::None;
        ui.column.go(How::Switched, Way::Up, area, Some(12));
    });
    run(host, target, 0.05);
    let left = host.rt.state.column.leaving_new_tab().map(|(_, rect)| rect.y - edge::OVER);
    let is_with_it = shown(host).zip(left).is_some_and(|(edge, y)| (edge[1] - y).abs() < 0.6);
    checks.check("it goes with the new tab", is_with_it, (shown(host), left));
    let ends = run(host, target, 2.);
    checks.check("and nothing's left of it", ends && shown(host).is_none(), shown(host));
}

/// The omnibar is on the page it's for, and goes where that does.
pub fn check_omnibar_on_page(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    use fiber_ui::{
        column::{How, Way},
        omnibar::KEY,
        panel::{CORNER_RADIUS, DIMMING_KEY},
        rect::Rect,
        stand_in::StandIn,
        tabs::{Event, Item},
    };
    const AREA: Rect = Rect { x: 0., y: 0., w: 1280., h: 800. };
    const REST: [f32; 4] = [320., 160., 640., 99.];
    type Seen = Option<([f32; 4], f32)>;
    let seen = |host: &Host, key: &str| -> Seen { host.rt.presented(key) };
    // As slow as the browser may be from one to the next, which has each laid out.
    let say = |host: &mut Host, update: &dyn Fn(&mut fiber_ui::ui::Ui)| {
        host.update(update);
        std::thread::sleep(Duration::from_millis(6));
    };
    // In the browser's order: what was open closes, a new tab's own opens, and the pages go.
    let go = |host: &mut Host, how: How, is_down: bool, to: i32| {
        let is_new_tab = to == 18;
        say(host, &|ui| ui.show(Front::Nothing));
        if is_new_tab {
            say(host, &|ui| ui.show(Front::Omnibar));
        }
        say(host, &|ui| {
            ui.tabs.active = Some(to);
            ui.set_active_tab(Some(to));
        });
        say(host, &|ui| {
            ui.stand_in = if is_new_tab { StandIn::NewTab } else { StandIn::None };
            ui.column.go(how, Way::vertical(is_down), AREA, None);
        });
    };
    // For each frame, where the omnibar is, how much of it there is, and what's dimmed.
    let frames = |host: &mut Host, seconds: f64| {
        let (start, mut all) = (Instant::now(), vec![]);
        loop {
            if host.frame(target) == Drawn::Drew {
                all.push((seen(host, KEY), seen(host, DIMMING_KEY), host.rt.state.omnibar_place()));
            }
            host.wait();
            if start.elapsed().as_secs_f64() >= seconds {
                return all;
            }
        }
    };
    let is_near = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.);
    // Whether each is on the page, wherever that is by then.
    let is_on = |(panel, dims, (page, _)): &(Seen, Seen, (fiber_ui::column::Placed, f32))| {
        let (rect, scale) = (page.rect, page.rect.w / 1280.);
        let [x, y, w, h] = REST.map(|it| it * scale);
        let is_there = |seen: &Seen, at| seen.is_none_or(|(rect, _)| is_near(rect, at));
        is_there(panel, [rect.x + x, rect.y + y, w, h])
            && is_there(dims, [rect.x, rect.y, rect.w, rect.h])
    };
    host.update(|ui| {
        ui.show(Front::Nothing);
        sample::tabs(ui, 9);
        ui.tabs.tabs.iter_mut().for_each(|tab| tab.loading = false);
        ui.page.set_place(AREA, 0.);
        ui.set_active_tab(Some(13));
    });
    run(host, target, 1.);

    host.update(|ui| ui.show(Front::Omnibar));
    let all = frames(host, 0.4);
    let stays = all.iter().all(|it| it.2.0.rect == AREA && is_on(it));
    let fades = all.first().and_then(|it| it.0).is_some_and(|(_, opacity)| opacity < 0.9);
    checks.check("over a page that stays, it only fades in", stays && fades, all.first());
    checks.check("in its place", seen(host, KEY) == Some((REST, 1.)), seen(host, KEY));
    go(host, How::Switched, true, 14);
    let all = frames(host, 0.5);
    let is_away = |seen: &Seen| seen.is_none_or(|([_, y, _, h], _)| y + h <= 0. || y >= 800.);
    let goes = all.iter().all(|it| is_on(it) && is_away(&it.0));
    checks.check("going to another tab, it leaves with its page", goes, all.first());

    go(host, How::Opened, true, 18);
    let mut all = frames(host, 0.03);
    let mark = seen(host, fiber_ui::stand_in::KEY).map(|(_, opacity)| opacity);
    checks.check("a new tab's mark is on it from the start", mark == Some(1.), mark);
    all.extend(frames(host, 0.07));
    save(host, "57-omnibar-coming");
    all.extend(frames(host, 0.6));
    let comes = all.iter().all(|it| is_on(it) && it.0.is_some_and(|(_, opacity)| opacity == 1.));
    let far = all.first().and_then(|it| it.0).map_or(0., |(rect, _)| rect[1]);
    checks.check("a new tab comes with it", comes && far > 300., (far, all.first()));
    checks.check("to its place", seen(host, KEY) == Some((REST, 1.)), seen(host, KEY));

    host.update(|ui| ui.show(Front::Tabs));
    let mut all = frames(host, 0.);
    while all.len() < 60 && all.last().is_none_or(|it| it.2.0.rect.w > 1270.) {
        all.extend(frames(host, 0.));
    }
    let glass = host.glass().into_iter().find(|(rect, ..)| Some(*rect) == host.rect(KEY));
    let is_round = glass.is_some_and(|([_, _, w, _], radius, _)| {
        w < 640. && (radius - CORNER_RADIUS * w / 640.).abs() < 0.1
    });
    checks.check("stepping back, its glass is as round as it's drawn", is_round, glass);
    save(host, "58-omnibar-stepping-back");
    all.extend(frames(host, 0.3));
    let shrinks = all.iter().any(|it| it.0.is_some() && it.2.0.rect.w < 1279.);
    checks.check("as it shrinks with the page", shrinks && all.iter().all(is_on), all.first());
    run(host, target, 1.);
    checks.check("and is gone from the card", seen(host, KEY).is_none(), seen(host, KEY));
    say(host, &|ui| ui.show(Front::Nothing));
    say(host, &|ui| ui.show(Front::Omnibar));
    type_text(host, "a");
    let typed = host.rt.state.omnibar.field.text.to_string();
    checks.check("landing, it's typed in from the start", typed == "a", typed);
    let all = frames(host, 0.6);
    let grows = all.first().is_some_and(|it| it.2.0.rect.w < 1279.) && all.iter().all(is_on);
    checks.check("and grows with the page", grows, all.first());
    run(host, target, 1.);
    checks.check("to where it was", seen(host, KEY) == Some((REST, 1.)), seen(host, KEY));

    go(host, How::Dropped, false, 14);
    let all = frames(host, 0.6);
    let fell = all.iter().filter_map(|it| it.0).all(|(rect, _)| rect[1] > 500.);
    checks.check("closed, the new tab falls with it", fell && all.iter().all(is_on), all.first());
    checks.check("and that's all", seen(host, KEY).is_none() && host.glass().is_empty(), ());

    tab_events(host);
    host.update(|ui| ui.show(Front::Tabs));
    run(host, target, 0.6);
    host.key(Key::Command('l'), CONTROL);
    let got = tab_events(host);
    checks.check("Ctrl+L edits the card's address", got == [Event::EditAddress], got);
    host.update(|ui| ui.tabs.show(&Item::Tab(12)));
    host.key(Key::Command('l'), CONTROL);
    let got = tab_events(host);
    let expected = [Event::Select(12), Event::EditAddress];
    checks.check("going to its page first", got == expected, got);
    host.update(|ui| ui.show(Front::Nothing));
    run(host, target, 1.);

    // One that opens from there is already in the list as that closes.
    host.update(|ui| ui.show(Front::Tabs));
    run(host, target, 0.6);
    let card = host.rt.state.back.page_place().map(|(rect, _)| rect);
    say(host, &|ui| {
        let mut tabs = std::mem::take(&mut ui.tabs.tabs);
        tabs.retain(|tab| tab.id != 18);
        ui.set_tabs(tabs, Some(14));
    });
    run(host, target, 0.6);
    say(host, &|ui| {
        let mut all = fiber_ui::ui::Ui::default();
        sample::tabs(&mut all, 9);
        ui.set_tabs(std::mem::take(&mut all.tabs.tabs), Some(18));
        ui.set_active_tab(Some(18));
        ui.stand_in = StandIn::NewTab;
    });
    say(host, &|ui| ui.show(Front::Nothing));
    say(host, &|ui| ui.show(Front::Omnibar));
    let all = frames(host, 0.08);
    save(host, "60-omnibar-from-back");
    let first = all.first().map(|it| it.2.0.rect);
    let is_under = first.zip(card).is_some_and(|(first, card)| first.y > card.y + 100.);
    checks.check("a new tab from there rolls in with it", is_under && all.iter().all(is_on), first);
    run(host, target, 1.);
    checks.check("to its place too", seen(host, KEY) == Some((REST, 1.)), seen(host, KEY));

    host.update(|ui| ui.show(Front::Omnibar));
    run(host, target, 0.5);
    let left = Rect { w: 635., ..AREA };
    host.update(|ui| ui.column.go(How::Switched, Way::Down, left, None));
    let all = frames(host, 0.3);
    let stays = all.iter().all(|it| it.0.is_some_and(|(rect, _)| rect == REST));
    checks.check("over both sides of a split, it stays as one goes", stays, all.first());
}
