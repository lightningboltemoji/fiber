//! Across the top of a popup's window, over its page rather than on it: the page's address, to read
//! and not to edit.

use rune::{Color, El, row, text, tok::TextStyle};

use crate::{
    rect::Rect,
    style::{ink, place, rgba, weigh},
    tabs::TITLE,
};

pub const KEY: &str = "address-bar";
const SPACING: f32 = 8.;
const END: f32 = 14.;

#[derive(Clone, Default)]
pub struct AddressBar {
    /// 0 for a window without one.
    pub height: f32,
    /// How far in the address starts, after the window's controls.
    pub start: f32,
    pub host: String,
    pub rest: String,
    /// What's wrong with the connection, if anything is.
    pub warning: String,
}

fn measure(text: &str, style: TextStyle) -> f32 {
    rune::text::measure(text, &[], style, None).0.ceil() + 1.
}

/// As much of the end of `host` as fits: a site can put what it likes before its own name, such as
/// another's.
fn end_of_host(host: &str, style: TextStyle, width: f32) -> String {
    let mut end = host;
    let mut shown = host.to_owned();
    while measure(&shown, style) > width {
        let mut chars = end.chars();
        if chars.next().is_none() {
            break;
        }
        end = match end.find('.') {
            Some(dot) if end[dot + 1..].contains('.') => &end[dot + 1..],
            _ => chars.as_str(),
        };
        shown = format!("\u{2026}{end}");
    }
    shown
}

pub fn view(bar: &AddressBar, width: f32) -> El {
    let (strong, regular) = (weigh(TITLE, 500.), weigh(TITLE, 400.));
    let warning = (!bar.warning.is_empty()).then_some(bar.warning.as_str());
    let taken = warning.map_or(0., |warning| measure(warning, strong) + SPACING);
    let host = end_of_host(&bar.host, strong, (width - bar.start - END - taken).max(0.));
    let words = row()
        .grow(1.)
        .min_w(0.)
        .child(text(host).font(strong).color(Color::WHITE).max_lines(1))
        .child(
            text(bar.rest.as_str()).font(regular).color(ink(0x73)).grow(1.).min_w(0.).truncate(),
        );
    place(row(), Rect { x: 0., y: 0., w: width, h: bar.height })
        .key(KEY)
        .role("group")
        .label([bar.warning.as_str(), " ", &bar.host, &bar.rest].concat().trim().to_owned())
        .fill(rgba(0x232326ff))
        .pl(bar.start)
        .pr(END)
        .gap(SPACING)
        .items_center()
        .children(warning.map(|it| text(it).font(strong).color(rgba(0xffb340ff)).max_lines(1)))
        .child(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_host_keeps_its_end() {
        let style = weigh(TITLE, 500.);
        let host = "login.company.com.account.sessions.portal.evil.example";
        assert_eq!(end_of_host(host, style, 1000.), host);
        let room = measure("\u{2026}evil.example", style);
        assert_eq!(end_of_host(host, style, room), "\u{2026}evil.example");
        let short = end_of_host(host, style, 40.);
        assert!(short.starts_with('\u{2026}') && host.ends_with(&short[3..]), "{short}");
        assert_eq!(end_of_host("\u{e9}\u{e9}\u{e9}", style, 0.), "\u{2026}");
    }
}
