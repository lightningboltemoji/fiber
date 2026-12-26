use rune::Icon;

macro_rules! icon {
    ($name:ident, $width:literal, $shapes:literal) => {
        pub static $name: Icon = Icon {
            name: stringify!($name),
            view: 16.,
            body: concat!(
                r#"<g fill="none" stroke="currentColor" stroke-width=""#,
                $width,
                r#"" stroke-linecap="round" stroke-linejoin="round">"#,
                $shapes,
                "</g>"
            ),
        };
    };
}
icon!(
    GLOBE,
    "1.4",
    r#"<circle cx="8" cy="8" r="6"/><ellipse cx="8" cy="8" rx="2.6" ry="6"/><path d="M2 8h12"/>"#
);
icon!(SEARCH, "1.4", r#"<circle cx="7" cy="7" r="4.5"/><path d="M10.5 10.5 14 14"/>"#);
icon!(
    STAR,
    "1.4",
    r#"<path d="M8 2l1.8 3.8 4.2.5-3.1 2.9.8 4.1L8 11.3l-3.7 2 .8-4.1L2 6.3l4.2-.5z"/>"#
);
icon!(CLOSE, "2.6", r#"<path d="M3 3l10 10M13 3L3 13"/>"#);
icon!(BACK, "2.4", r#"<path d="M3 3v4h4"/><path d="M3.5 7A5.5 5.5 0 1 1 3 10"/>"#);
icon!(SPINNER, "1.8", r#"<path d="M8 2.5A5.5 5.5 0 0 1 13.5 8"/>"#);
icon!(HOUSE, "1.8", r#"<path d="M2.5 7.5 8 2.8l5.5 4.7M4 6.5v6.7h8V6.5"/>"#);
icon!(PLUS, "2", r#"<path d="M8 3v10M3 8h10"/>"#);
icon!(
    TRASH,
    "1.6",
    r#"<path d="M2.5 4.5h11M6 4.5V2.8h4v1.7M4 4.5l.6 8.7h6.8l.6-8.7M6.7 7v3.8M9.3 7v3.8"/>"#
);
icon!(
    SPLIT,
    "1.4",
    r#"<rect x="1.8" y="3.2" width="12.4" height="9.6" rx="2"/><path d="M8 3.2v9.6"/>"#
);
icon!(DOWN, "2.4", r#"<path d="M8 3v9.5M4 8.7l4 4 4-4"/>"#);
icon!(CHECK, "2.4", r#"<path d="M3.2 8.6 6.6 12l6.2-7.6"/>"#);
icon!(PAUSE, "2.8", r#"<path d="M5.4 4v8M10.6 4v8"/>"#);
icon!(PLAY, "1.6", r#"<path d="M5.2 3.4 12 8l-6.8 4.6z" fill="currentColor"/>"#);
icon!(AGAIN, "2", r#"<path d="M13 3v4H9"/><path d="M12.5 7A5.2 5.2 0 1 0 13 10"/>"#);
icon!(
    FOLDER,
    "1.6",
    r#"<path d="M2 12V4.3c0-.5.4-.9.9-.9h3.2l1.5 1.7h5.5c.5 0 .9.4.9.9V12c0 .5-.4.9-.9.9H2.9a.9.9 0 0 1-.9-.9z"/>"#
);
icon!(WARNING, "1.6", r#"<path d="M8 2.4 14.4 13.2H1.6zM8 6.6v3M8 11.3v.1"/>"#);
icon!(CHEVRON, "2", r#"<path d="M4 6l4 4 4-4"/>"#);
icon!(
    QUESTION,
    "1.6",
    r#"<circle cx="8" cy="8" r="6"/><path d="M6.2 6.3a1.8 1.8 0 1 1 2.6 1.7c-.5.3-.8.6-.8 1.2M8 11.3v.1"/>"#
);
icon!(
    PIN,
    "1.5",
    r#"<path d="M8 14s4.6-3.9 4.6-7.4a4.6 4.6 0 0 0-9.2 0C3.4 10.1 8 14 8 14z"/><circle cx="8" cy="6.6" r="1.6"/>"#
);
icon!(
    CAMERA,
    "1.5",
    r#"<rect x="1.6" y="4" width="8.8" height="8" rx="2"/><path d="M10.4 7.2 14.4 5v6l-4-2.2"/>"#
);
icon!(
    MICROPHONE,
    "1.5",
    r#"<rect x="5.8" y="1.8" width="4.4" height="7.4" rx="2.2"/><path d="M3.4 7.4a4.6 4.6 0 0 0 9.2 0M8 12v2.2"/>"#
);
icon!(
    BELL,
    "1.5",
    r#"<path d="M3 11.4c1-1 1.2-2 1.2-4.2a3.8 3.8 0 0 1 7.6 0c0 2.2.2 3.2 1.2 4.2zM6.6 13.6a1.6 1.6 0 0 0 2.8 0"/>"#
);
icon!(
    CLIPBOARD,
    "1.5",
    r#"<rect x="3" y="3" width="10" height="11" rx="1.8"/><path d="M6 1.9h4v2.2H6zM5.8 7.6h4.4M5.8 10.4h4.4"/>"#
);
icon!(
    OPEN_APP,
    "1.5",
    r#"<path d="M9.4 2.4h4.2v4.2M13.4 2.6 7.6 8.4M11.8 9v3a1.6 1.6 0 0 1-1.6 1.6H4A1.6 1.6 0 0 1 2.4 12V5.8A1.6 1.6 0 0 1 4 4.2h3"/>"#
);
icon!(
    KEY,
    "1.5",
    r#"<circle cx="5" cy="11" r="2.8"/><path d="M7 9l6-6M11 5l2 2M9.2 6.8l1.2 1.2"/>"#
);
icon!(
    LEAVE,
    "1.5",
    r#"<path d="M6.4 2.4H4A1.6 1.6 0 0 0 2.4 4v8A1.6 1.6 0 0 0 4 13.6h2.4M10.4 5l3 3-3 3M13.2 8H6.2"/>"#
);
icon!(
    PUZZLE,
    "1.5",
    r#"<path d="M2.6 5.2h3a1.7 1.7 0 1 1 2.8 0h2.8v3a1.7 1.7 0 1 1 0 2.8v2.6H2.6z"/>"#
);
icon!(
    NETWORK,
    "1.5",
    r#"<rect x="6" y="1.8" width="4" height="3.4" rx=".8"/><rect x="1.8" y="10.8" width="4" height="3.4" rx=".8"/><rect x="10.2" y="10.8" width="4" height="3.4" rx=".8"/><path d="M8 5.2V8M3.8 10.8V8h8.4v2.8"/>"#
);
icon!(
    PIANO,
    "1.4",
    r#"<rect x="2" y="3" width="12" height="10" rx="1.4"/><path d="M6 8.5V13M10 8.5V13M5 3v5.5h2V3M9 3v5.5h2V3"/>"#
);
icon!(
    WINDOWS,
    "1.5",
    r#"<rect x="1.8" y="2.4" width="9" height="7" rx="1.4"/><path d="M13 6.2c.7.1 1.2.7 1.2 1.4v4.6c0 .8-.6 1.4-1.4 1.4H6.2c-.7 0-1.2-.4-1.4-1.2"/>"#
);
icon!(
    CYLINDER,
    "1.5",
    r#"<ellipse cx="8" cy="3.8" rx="5" ry="2"/><path d="M3 3.8v8.4c0 1.1 2.2 2 5 2s5-.9 5-2V3.8M3 8c0 1.1 2.2 2 5 2s5-.9 5-2"/>"#
);
icon!(
    KEYBOARD,
    "1.4",
    r#"<rect x="1.4" y="4" width="13.2" height="8" rx="1.6"/><path d="M4 6.7h.1M6.7 6.7h.1M9.3 6.7h.1M12 6.7h.1M5 9.4h6"/>"#
);
icon!(POINTER, "1.5", r#"<path d="M4.6 2.4l7.8 6.2-3.5.5 2 4-1.7.8-1.9-4-2.7 2.3z"/>"#);
icon!(
    GLASSES,
    "1.5",
    r#"<path d="M1.8 6.6C1.8 5 3 4.2 4.6 4.2h6.8c1.6 0 2.8.8 2.8 2.4v2.6c0 1.6-1.2 2.6-2.6 2.6-1.8 0-2.3-1.6-3.6-1.6s-1.8 1.6-3.6 1.6c-1.4 0-2.6-1-2.6-2.6z"/>"#
);
icon!(
    CLOCK,
    "1.5",
    r#"<path d="M2.6 2.8v3h3"/><path d="M2.9 5.8A5.6 5.6 0 1 1 2.4 8.6M8 5v3.2l2.2 1.3"/>"#
);
icon!(CHEVRON_UP, "2", r#"<path d="M4 10l4-4 4 4"/>"#);
icon!(
    INCOGNITO,
    "1",
    r#"<path d="M1.6 8.6h12.8M4.4 8.4 5.6 3.4c.1-.6.6-.8 1.1-.6l1.3.5 1.3-.5c.5-.2 1 0 1.1.6l1.2 5"/><circle cx="4.8" cy="11.4" r="1.9"/><circle cx="11.2" cy="11.4" r="1.9"/><path d="M6.7 11.2c.8-.5 1.8-.5 2.6 0"/>"#
);
icon!(PUSHPIN, "1.5", r#"<path d="M5.5 2.2h5M6.2 2.2v4.3L4 9.3h8L9.8 6.5V2.2M8 9.3v4.5"/>"#);
icon!(
    GEAR,
    "1.4",
    r#"<circle cx="8" cy="8" r="2.2"/><path d="M8 1.8v2M8 12.2v2M1.8 8h2M12.2 8h2M3.6 3.6 5 5M11 11l1.4 1.4M12.4 3.6 11 5M5 11l-1.4 1.4"/>"#
);
icon!(EXPAND, "2", r#"<path d="M9.5 2.8h3.7v3.7M13 3 9.2 6.8M6.5 13.2H2.8V9.5M3 13l3.8-3.8"/>"#);
icon!(
    BOOK,
    "1.4",
    r#"<path d="M8 4.2C6.6 3 4.6 2.7 2.2 2.8v9.4c2.4-.1 4.4.2 5.8 1.4 1.4-1.2 3.4-1.5 5.8-1.4V2.8C11.4 2.7 9.4 3 8 4.2zM8 4.2v9.4"/>"#
);
icon!(
    FLASK,
    "1.4",
    r#"<path d="M6 2h4M6.7 2v4.4L3 12.2c-.5.9.1 1.8 1.1 1.8h7.8c1 0 1.6-.9 1.1-1.8L9.3 6.4V2M4.9 10h6.2"/>"#
);
icon!(INFO, "1.4", r#"<circle cx="8" cy="8" r="6"/><path d="M8 7.3v3.7M8 5v.1"/>"#);
icon!(
    WRENCH,
    "1.4",
    r#"<path d="M9.8 5.2a3.2 3.2 0 0 1 3.9-3l-1.9 1.9.4 1.7 1.7.4 1.9-1.9"/><path d="M13.7 6.3a3.2 3.2 0 0 1-3.3.9L4.7 13a1.3 1.3 0 0 1-1.8-1.8l5.7-5.7"/>"#
);
icon!(EQUALS, "1.8", r#"<path d="M3.5 6h9M3.5 10h9"/>"#);
icon!(TREND, "1.5", r#"<path d="M2 11.5 6 7.5l2.5 2.5L14 4.5M10.5 4.3H14v3.5"/>"#);
icon!(PRINTER, "1.4", r#"<path d="M4.5 6V2.5h7V6M4.5 11.5h-2V6h11v5.5h-2M4.5 9.5h7v4h-7z"/>"#);
icon!(WINDOW, "1.5", r#"<path d="M2.5 3.5h11v9h-11zM2.5 6.3h11"/>"#);
icon!(
    PROFILES,
    "1.4",
    r#"<circle cx="8" cy="5.4" r="2.6"/><path d="M2.8 13.6c.5-2.9 2.6-4.4 5.2-4.4s4.7 1.5 5.2 4.4"/>"#
);
