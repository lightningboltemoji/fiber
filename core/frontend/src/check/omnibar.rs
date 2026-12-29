//! The omnibar.

use std::time::Instant;

use fiber_ui::{
    host::Host,
    omnibar::{
        Event, FIELD_KEY, Part, RichText, Suggestion, number_key, part_key, row_key, text_width,
    },
};
use rune::{Key, Mods, render::Offscreen};

use super::*;

pub fn check_omnibar(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    host.update(|ui| ui.show(Front::Omnibar));
    run(host, target, 1.);
    host.update(|_| ());
    checks.check("first frame draws", host.frame(target) == Drawn::Drew, ());
    host.wait();
    checks.check("nothing is drawn while nothing changes", host.frame(target) == Drawn::Same, ());
    let pixels = target.read(&host.gpu.device);
    checks.check("the page is dimmed", pixels[..4] == [0, 0, 0, 0x73], &pixels[..4]);
    let [left, top, width, height] = host.rect("panel").expect("a panel");
    checks.check("panel has a place", (left, width) == (320., 640.), (left, top, width, height));
    save(host, "1-empty");
    let said = read(host);
    checks.check("a screen reader says the field's name", said == "Search or enter address", said);

    host.pointer_down(50., 700.);
    host.pointer_up(50., 700.);
    let events: Vec<_> = host.rt.state.omnibar.events.drain(..).collect();
    checks.check("a click beside it closes it", events == [Event::Close], events);
    type_text(host, "github.com/ghostty");
    let text = |host: &Host| host.rt.state.omnibar.field.text.to_string();
    checks.check("typing", text(host) == "github.com/ghostty", text(host));
    for _ in 0..7 {
        host.key(Key::Left, SHIFT);
    }
    type_text(host, "zed");
    checks.check("replacing a selection", text(host) == "github.com/zed", text(host));
    host.rt.state.omnibar.events.clear();

    for key in [Key::Down, Key::PageUp, Key::Tab, Key::Escape] {
        checks.check("key is used", host.key(key, Mods::NONE), ());
    }
    host.key(Key::Enter, CONTROL);
    let events: Vec<_> = host.rt.state.omnibar.events.drain(..).collect();
    let expected =
        [Event::Move(1), Event::Move(-2), Event::Tab(1), Event::Close, Event::Open(CONTROL)];
    checks.check("keys", events == expected, events);
    let kept: String = ('a'..='z').filter(|c| host.key(Key::Command(*c), CONTROL)).collect();
    let edits = if MAC { "az" } else { "ayz" };
    checks.check("of Ctrl and a letter, only editing is the field's", kept == edits, kept);
    host.update(|ui| ui.omnibar.set("github.com/zed", (0, 0)));
    host.rt.state.omnibar.events.clear();

    host.key(Key::Command('a'), CONTROL);
    host.compose("にほん", (3, 3));
    let composing = host.rt.state.omnibar.field.preedit().map(|(text, _)| text.to_owned());
    checks.check("composing shows in the field", composing.as_deref() == Some("にほん"), composing);
    let caret = host.rt.ime_area();
    checks.check("IME popup has a place", caret.is_some_and(|c| c[0] > left && c[1] > top), caret);
    save(host, "2-composing");
    host.commit("日本 🙂");
    host.key(Key::Backspace, Mods::NONE);
    checks.check("backspace takes a whole emoji", text(host) == "日本 ", text(host));

    let url = "https://en.wikipedia.org/w/index.php?title=Optical_fiber&action=history&offset=20260114&limit=500#mw-content-text";
    let run = |range, style| (range, style);
    host.update(|ui| {
        let omnibar = &mut ui.omnibar;
        omnibar.set(url, (0, url.len()));
        omnibar.suggestions = vec![
            Suggestion {
                kind: 0,
                contents: RichText::new("日本 Wikipedia".into(), [run(3..7, 2)]),
                detail: RichText::new("ja.wikipedia.org".into(), [run(0..16, 1)]),
                header: String::new(),
                keyword: String::new(),
                actions: vec!["Switch to this tab".into()],
                favicon: None,
                is_removable: true,
                hidden: false,
            },
            Suggestion {
                kind: 2,
                contents: RichText::new(url.into(), []),
                detail: RichText::new("Google Search".into(), []),
                header: "Searches".into(),
                keyword: "Search Wikipedia".into(),
                actions: vec![],
                favicon: None,
                is_removable: false,
                hidden: false,
            },
        ];
        omnibar.selected = Some((0, Part::Row));
        omnibar.events.clear();
    });
    checks.check("text the host sets isn't sent back", host.rt.state.omnibar.events.is_empty(), ());
    save(host, "3-long-selected");
    host.key(Key::End, Mods::NONE);
    save(host, "4-long-end");
    let [x, _, w, _] = host.rt.ime_area().expect("a caret");
    checks.check("caret stays in the panel", x > left && x + w < left + width, x);
    host.key(Key::Left, WORD);
    checks.check(
        "a word at a time",
        (url.len() - 6..url.len()).contains(&host.rt.state.omnibar.field.focus),
        url.len() - host.rt.state.omnibar.field.focus,
    );
    host.key(Key::Home, Mods::NONE);
    save(host, "5-long-home");
    let selected = |host: &Host| host.rt.state.selected_text().to_owned();
    host.set_alt(true);
    super::run(host, target, 0.5);
    save(host, "5-numbers");
    checks.check("Alt numbers the parts in sight", host.rect(&number_key(2)).is_some(), ());
    host.key(Key::Text("2".into()), ALT);
    let up_to = "https://en.wikipedia.org/w/index.php";
    checks.check("which select up to them", selected(host) == up_to, selected(host));
    host.key(Key::Text("4".into()), Mods { shift: true, ..ALT });
    let rest = "action=history&offset=20260114&limit=500#mw-content-text";
    checks.check("or from them on", selected(host) == rest, selected(host));
    let seen = |host: &Host, at: usize| {
        let ([x, _, w, _], place) = (host.rect(FIELD_KEY)?, host.rt.state.omnibar.parts?);
        let at = place.text_x + text_width(&url[..at]) - x;
        Some((-1. ..=w + 1.).contains(&at))
    };
    host.key(Key::End, Mods::NONE);
    checks.check("a long URL's start is out of sight at its end", seen(host, 0) == Some(false), ());
    host.key(Key::Text("1".into()), ALT);
    let whole = (seen(host, 0), seen(host, "https://en.wikipedia.org/w".len()));
    checks.check("a part selected is all in sight", whole == (Some(true), Some(true)), whole);
    host.key(Key::End, Mods::NONE);
    host.key(Key::Text("1".into()), Mods { shift: true, ..ALT });
    let from = seen(host, "https://en.wikipedia.org/".len());
    checks.check("as is the start of it and the rest", from == Some(true), selected(host));
    host.key(Key::Home, Mods::NONE);
    let (x, y) = center(host, &number_key(1));
    host.pointer_down(x, y - 18.);
    host.pointer_up(x, y - 18.);
    let up_to = "https://en.wikipedia.org/w";
    checks.check("as does a click", selected(host) == up_to, selected(host));
    host.set_alt(false);
    super::run(host, target, 0.5);
    checks.check("until it's let go", host.rect(&number_key(2)).is_none(), ());
    host.key(Key::Home, Mods::NONE);
    host.rt.state.omnibar.events.clear();
    for key in [
        row_key(1),
        part_key(1, Part::Keyword),
        part_key(0, Part::Action(0)),
        part_key(0, Part::Remove),
    ] {
        click(host, &key);
    }
    host.key(Key::Delete, SHIFT);
    let events: Vec<_> = host.rt.state.omnibar.events.drain(..).collect();
    let expected = [
        Event::OpenAt(1, Part::Row),
        Event::OpenAt(1, Part::Keyword),
        Event::OpenAt(0, Part::Action(0)),
        Event::Remove(0),
        Event::Remove(0),
    ];
    checks.check("clicking a suggestion and its parts", events == expected, events);
    host.update(|ui| ui.omnibar.selected = Some((1, Part::Keyword)));
    save(host, "5-parts");
    let said = read(host);
    checks.check("or what Enter does on a suggestion", said == "Search Wikipedia", said);

    host.update(|ui| ui.omnibar.open = false);
    let start = Instant::now();
    while host.frame(target) == Drawn::Drew && start.elapsed().as_secs() < 3 {
        host.wait();
    }
    let gone = host.rect("panel").is_none();
    checks.check("closed, its panel goes and drawing stops", gone, start.elapsed());
}
