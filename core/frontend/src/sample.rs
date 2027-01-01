//! Made up contents, for `check` and `preview`.

use std::{cell::RefCell, rc::Rc, time::SystemTime};

use rune::Pixels;

use crate::{
    palette::{
        Command,
        index::{Index, Kind, Restorable},
    },
    profiles::{Avatar, Profile, Source},
    prompt::{Button, Content, Field, Role, Topic},
    tabs::{
        Pin, Shelf, Tab,
        downloads::{Download, Status},
        extensions::Extension,
    },
    ui::Ui,
};

const PAGES: [(&str, &str, &str); 9] = [
    ("Hacker News", "news.ycombinator.com", ""),
    (
        "Optical fiber: Revision history - Wikipedia",
        "en.wikipedia.org",
        "/w/index.php?title=Optical_fiber&action=history&offset=20260114",
    ),
    ("", "example.com", ""),
    ("Inbox (12)", "mail.example.com", "/u/0/#inbox"),
    (
        "\u{65e5}\u{672c}\u{8a9e} - \u{30a6}\u{30a3}\u{30ad}\u{30da}\u{30c7}\u{30a3}\u{30a2}",
        "ja.wikipedia.org",
        "/wiki/\u{65e5}\u{672c}\u{8a9e}",
    ),
    (
        "A very long title that goes on for much longer than the panel has any room for, and then some more",
        "blog.example.org",
        "/2026/12/a-very-long-title",
    ),
    ("New Tab", "fiber://newtab", ""),
    ("rust-lang/rust: Empowering everyone", "github.com", "/rust-lang/rust"),
    ("Hyprland Wiki", "wiki.hypr.land", "/Configuring/Binds"),
];

fn favicon(hue: usize) -> Pixels {
    let color =
        [[255, 102, 0], [90, 160, 255], [80, 200, 120], [220, 80, 120], [160, 110, 240]][hue % 5];
    let inside = |i: usize| {
        let (x, y) = ((i % 32) as f32 - 15.5, (i / 32) as f32 - 15.5);
        if x.hypot(y) < 15. { 255 } else { 0 }
    };
    let pixels = (0..32 * 32).flat_map(|i| [color[0], color[1], color[2], inside(i)]).collect();
    Pixels::from_rgba(32, 32, pixels)
}

/// Tabs and their pages, of which the window has the first three, and what it can bring back.
pub fn index(ui: &mut Ui) {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs_f64();
    let pages = [
        ("Inbox (3) - Gmail", "mail.google.com", "/mail/u/0", ""),
        ("GitHub", "github.com", "", "Pull requests\nIssues"),
        (
            "Weeknight shoyu ramen",
            "recipes.example",
            "/ramen",
            "Ingredients\nChicken stock, soy sauce, mirin, fresh ramen noodles.\nMethod\nCook the noodles for 90 seconds, then assemble in warm bowls.",
        ),
        (
            "References and Borrowing - The Rust Programming Language",
            "doc.rust-lang.org",
            "/book/ch04-02-references-and-borrowing.html",
            "References and Borrowing\nMutable references have one big restriction: if you have a mutable reference to a value, you can have no other references to that value.\nThe borrow checker rejects this code because s is still mutably borrowed when the second reference is made.",
        ),
        ("", "example.com", "", "Example Domain"),
    ];
    let tabs = (1..).zip(pages).map(|(id, (title, origin, path, _))| Tab {
        id,
        title: title.into(),
        url: (origin.into(), path.into()),
        favicon: (id % 2 == 1).then(|| favicon(id as usize)),
        loading: false,
        last_used: now - 600. * f64::from(id),
    });
    let mut index = Index::default();
    index.set_tabs(tabs.clone().collect());
    for (id, (.., text)) in (1..).zip(pages) {
        index.set_page_text(id, text.into());
    }
    let page = |title: &str, url: &str| (title.into(), url.into());
    index.set_restorables(vec![
        Restorable {
            id: "window:1".into(),
            kind: Kind::ClosedWindow,
            date: now - 7500.,
            when: "Yesterday at 6:40 PM".into(),
            window_count: 1,
            pages: vec![
                page("GitHub", "github.com"),
                page("FIB-12 Restore sessions", "linear.app/fiber/issue/FIB-12"),
            ],
        },
        Restorable {
            id: "session:a".into(),
            kind: Kind::EarlierSession,
            date: now - 100_000.,
            when: "Yesterday at 6:40 PM".into(),
            window_count: 2,
            pages: vec![
                page("Hyprland Wiki", "wiki.hypr.land"),
                page("Fedora Asahi", "example.org"),
                page("Lobsters", "lobste.rs"),
                page("Fiber optics", "example.net/fiber"),
            ],
        },
    ]);
    ui.palette.index = Some(Rc::new(RefCell::new(index)));
    ui.palette.commands = Command::ALL.into();
    ui.set_tabs(tabs.take(3).collect(), Some(1));
}

/// Two profiles, the first of them the window's, and 30 avatars.
pub fn profiles(ui: &mut Ui) {
    let avatar = |index: i32| Avatar {
        index,
        label: format!("Avatar {index}"),
        pixels: Some(favicon(index as usize)),
    };
    let profile = |name: &str, avatar, is_current| Profile {
        id: format!("/profiles/{name}"),
        name: name.into(),
        avatar,
        is_current,
    };
    ui.profiles.set_avatars((26..56).map(avatar).collect(), 28, false);
    ui.profiles.set_profiles(vec![profile("Home", 27, true), profile("Work", 31, false)]);
}

/// Some of another browser's to import.
pub fn import_sources(ui: &mut Ui) {
    let source = |name: &str, detail: &str, avatar| Source {
        name: name.into(),
        detail: detail.into(),
        avatar,
        picture: None,
    };
    let sources = vec![
        source("Ada", "Chrome \u{b7} ada@example.com", 30),
        source("Person 1", "Chromium", 26),
    ];
    ui.profiles.set_sources("Chrome and Chromium".into(), sources);
}

/// Tabs from 10 on, the fourth of them active, and five pins, the first and third of them open. Of
/// the two shelves, the first has a page that's open and two that aren't, and the second none.
pub fn tabs(ui: &mut Ui, count: usize) {
    let page = |i: usize| {
        let (title, origin, path) = PAGES[i % PAGES.len()];
        Tab {
            id: 10 + i as i32,
            title: title.into(),
            url: (origin.into(), path.into()),
            favicon: (i % 4 != 2).then(|| favicon(i)),
            loading: i == 4,
            last_used: 0.,
        }
    };
    let pin_tab = |id| Tab { id, title: "Pinned".into(), ..Tab::default() };
    let page_tab = Tab { title: "Open on a shelf".into(), ..page(0) };
    let tabs = [pin_tab(1), pin_tab(2), Tab { id: 3, ..page_tab }]
        .into_iter()
        .chain((0..count).map(page))
        .collect();
    let pin = |(i, id): (usize, &str)| Pin {
        id: id.into(),
        title: format!("Pin {id}"),
        url: Default::default(),
        favicon: Some(favicon(i)),
        tab: [Some(1), None, Some(2), None, None][i],
        loading: false,
        at_pinned_url: i == 2,
    };
    let kept = |(i, id): (usize, &str)| {
        let Tab { title, url, favicon, .. } = page(i);
        let tab = (id == "x").then_some(3);
        Pin { id: id.into(), title, url, favicon, tab, ..Pin::default() }
    };
    let pages = ["x", "y", "z"].into_iter().enumerate().map(kept).collect();
    let shelves = vec![
        Shelf { id: "read".into(), name: "Reading".into(), pages },
        Shelf { id: "work".into(), name: "Work".into(), pages: vec![] },
    ];
    ui.tabs.set_pins(["a", "b", "c", "d", "e"].into_iter().enumerate().map(pin).collect());
    ui.tabs.set_shelves(shelves);
    ui.tabs.set_tabs(tabs, Some(13));
}

/// What a prompt waits for.
pub fn downloads_going_on() -> Vec<Download> {
    downloads().into_iter().filter(|it| it.status == Status::InProgress).collect()
}

/// One of each kind: "going" is a quarter done, and how far "sizeless" is isn't known.
pub fn downloads() -> Vec<Download> {
    let of = |id: &str, name: &str, status, total| Download {
        id: id.into(),
        name: name.into(),
        status,
        origin: "example.com".into(),
        received: total,
        total: Some(total),
        ..Download::default()
    };
    let long_name = "Quarterly report with a name that goes on for a while.pdf";
    vec![
        Download {
            received: 311_000_000,
            seconds_left: Some(95.),
            ..of("going", "archlinux-2026.12.01-x86_64.iso", Status::InProgress, 1_244_000_000)
        },
        Download { total: None, ..of("sizeless", "export.csv", Status::InProgress, 4_260_000) },
        Download {
            warning: "This file isn't commonly downloaded and may be dangerous.".into(),
            can_keep: true,
            ..of("review", "installer.run", Status::NeedsReview, 88_100_000)
        },
        of("done", long_name, Status::Complete, 2_345_678),
        Download {
            status_text: "Failed - Network error".into(),
            can_resume: true,
            ..of("failed", "holiday.mp4", Status::Failed, 734_000_000)
        },
        Download {
            status_text: "Canceled".into(),
            can_retry: true,
            ..of("cancelled", "wallpapers.zip", Status::Cancelled, 51_000_000)
        },
        Download { missing: true, ..of("gone", "notes.txt", Status::Complete, 1_200) },
        of("song", "song.flac", Status::Complete, 31_400_000),
    ]
}

fn button(id: i32, title: &str, role: Role) -> Button {
    Button { id, title: title.into(), role }
}

/// By name. In each, button 0 turns it down and button 1 accepts.
pub fn prompt(name: &str) -> Content {
    let of = |topic, title: &str, message: &str, accept: &str| Content {
        topic,
        title: title.into(),
        message: message.into(),
        buttons: vec![button(0, "Cancel", Role::Cancel), button(1, accept, Role::Default)],
        ..Content::default()
    };
    let field = |placeholder: &str, is_password| Field {
        placeholder: placeholder.into(),
        is_password,
        ..Field::default()
    };
    match name {
        "leave" => Content {
            eyebrow: "docs.example.com".into(),
            ..of(Topic::Leave, "Leave site?", "Changes you made may not be saved.", "Leave")
        },
        "location" => Content {
            eyebrow: "maps.example.com wants to".into(),
            buttons: vec![
                button(0, "Never allow", Role::Other),
                button(2, "Allow this time", Role::Confirm),
                button(1, "Allow while visiting the site", Role::Confirm),
            ],
            ..of(Topic::Location, "Know your location", "", "")
        },
        "sign-in" => Content {
            eyebrow: "router.example.com".into(),
            fields: vec![field("Username", false), field("Password", true)],
            ..of(Topic::SignIn, "Sign in", "Your connection to this site is not private", "Sign in")
        },
        "script" => Content {
            fields: vec![Field { text: "Untitled".into(), ..Field::default() }],
            ..of(Topic::General, "example.com says", "What should it be called?", "OK")
        },
        "extension" => Content {
            icon: Some(favicon(1)),
            list_heading: "It can:".into(),
            list: vec![
                ("Read and change all your data on all websites".into(), String::new()),
                ("Manage your downloads".into(), "Pausing and removing them too".into()),
            ],
            checkbox: "Always do this for example.com".into(),
            buttons: vec![
                button(0, "Cancel", Role::Cancel),
                button(1, "Add extension", Role::Confirm),
            ],
            ..of(Topic::Extension, "Add \u{201c}Tab Counter\u{201d}?", "", "")
        },
        "certificates" => Content {
            eyebrow: "portal.example.com:443".into(),
            choices: ["Ada Lovelace", "ada@example.com", "MacBook of Ada", "VPN", "Old laptop", ""]
                .map(|name| (name.into(), "Issued by Example Corp Device Authority".into()))
                .into(),
            buttons: vec![button(0, "Cancel", Role::Cancel), button(1, "OK", Role::Confirm)],
            ..of(Topic::SignIn, "Select a certificate", "To identify yourself", "")
        },
        "long" => of(Topic::General, "example.com says", &"All of it. ".repeat(900), "OK"),
        "downloads" => Content {
            lists_downloads: true,
            buttons: vec![
                button(0, "Continue Browsing", Role::Cancel),
                button(1, "Close Now", Role::Other),
            ],
            ..of(Topic::Downloads, "Closing when downloads finish", "", "")
        },
        _ => panic!("no {name}"),
    }
}

/// "blocker" and "vault" are for pinning; "blocker" has a badge, and "asleep" does nothing here.
pub fn extensions() -> Vec<Extension> {
    let of = |id: &str, name: &str, icon| Extension {
        id: id.into(),
        name: name.into(),
        tooltip: name.into(),
        icon: Some(favicon(icon)),
        is_enabled: true,
        is_pinned: matches!(id, "blocker" | "vault"),
        can_pin: true,
        ..Extension::default()
    };
    vec![
        Extension { is_enabled: false, ..of("asleep", "Asleep on this page", 0) },
        Extension { badge: "42".into(), ..of("blocker", "Content Blocker", 1) },
        Extension {
            icon: None,
            ..of("reader", "Reader with a name too long for its row in the menu", 2)
        },
        of("vault", "Password Vault", 3),
    ]
}
