//! Over the page's top right corner while its tab has key passthrough: a keyboard over a button that
//! ends it. Holding Escape ends it too, as a ring around the keyboard fills.

use rune::{El, Spring, SpringPair, Transition, el, row};

use crate::{
    find,
    icons::{CLOSE, KEYBOARD},
    rect::Rect,
    style::{glass_border, glass_fill, ink, place, rgba, solid},
    tabs,
    ui::Ui,
};

/// How long Escape is held, and how long a full ring takes to drain once it's let go.
const HOLD: f64 = 1.;
const DRAIN: f64 = 0.25;

const DIAMETER: f32 = 44.;
/// How far the button's end is past the keyboard's.
const BUTTON_Y: f32 = 32.;
/// Of the ring from the glass's edge.
const RIM: f32 = 5.;
pub const RADIUS: f32 = DIAMETER / 2.;
pub const KEY: &str = "passthrough";
pub const CLOSE_KEY: &str = "passthrough-close";

const COME: Spring = Spring::new(0.35, 0.3);
const GO: Spring = Spring::new(0.35, 0.);

#[derive(Default)]
pub struct Passthrough {
    pub now: f64,
    shown: bool,
    /// The user ended it, which the browser hasn't been told.
    pub ended: bool,
    is_held: bool,
    /// How full the ring is, as of `stepped_at`.
    level: f64,
    stepped_at: f64,
}

impl Passthrough {
    pub fn set_shown(&mut self, shown: bool) {
        self.shown = shown;
        (self.is_held, self.level) = (false, 0.);
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn hold(&mut self, is_held: bool) {
        self.step();
        self.is_held = is_held && self.shown;
    }

    /// Whether the ring is filling or draining.
    pub fn is_moving(&self) -> bool {
        self.is_held || self.level > 0.
    }

    pub fn step(&mut self) {
        let passed = self.now - self.stepped_at;
        self.stepped_at = self.now;
        if !self.is_held {
            self.level = (self.level - passed / DRAIN).max(0.);
            return;
        }
        self.level = (self.level + passed / HOLD).min(1.);
        if self.level == 1. {
            self.ended = true;
            self.is_held = false;
        }
    }
}

/// Below where the find bar goes, in a window `width` wide.
pub fn rect(width: f32) -> Rect {
    let y = find::EDGE_INSET + find::HEIGHT + 8.;
    let x = width - find::EDGE_INSET - DIAMETER;
    Rect { x, y, w: DIAMETER, h: DIAMETER + BUTTON_Y }
}

const HELP: &str = if cfg!(target_os = "macos") {
    "\u{2318}S, \u{2318}P and \u{2318}L go to the page. Hold Esc to stop."
} else {
    "Ctrl+S, Ctrl+P and Ctrl+L go to the page. Hold Esc to stop."
};

pub fn view(passthrough: &Passthrough, width: f32) -> Vec<El> {
    if !passthrough.shown {
        return vec![];
    }
    let rect = rect(width);
    let shaped = |el: El| {
        place(el, rect).radius(RADIUS).transition(
            Transition::scale(0.4)
                .combined(Transition::opacity())
                .springs(SpringPair::new(COME, GO)),
        )
    };
    let end = |y: f32| row().absolute(0., y).size(DIAMETER, DIAMETER).center();
    let ring = (passthrough.level > 0.).then(|| {
        let progress = Some(passthrough.level as f32);
        tabs::ring(progress, ink(0x99), DIAMETER - 2. * RIM)
            .absolute(RIM, RIM)
            .key("passthrough-ring")
    });
    let button = row()
        .size(26., 26.)
        .key(CLOSE_KEY)
        .label("Stop key passthrough")
        .help("Stop key passthrough")
        .center()
        .radius(13.)
        .hover_fill(ink(0x24))
        .on_press(|ui: &mut Ui| ui.passthrough.ended = true)
        .child(rune::icon(&CLOSE, 10.).color(ink(0x99)));
    let shadow = shaped(el()).key("passthrough-shadow").shadow(8., 28., rgba(0x0000004d));
    let glass = shaped(solid(el()))
        .key(KEY)
        .role("status")
        .label(format!("Key passthrough. {HELP}"))
        .help(HELP)
        .fill(glass_fill())
        .border(1., glass_border())
        .child(end(0.).child(rune::icon(&KEYBOARD, 18.).color(ink(0x99))))
        .children(ring)
        .child(end(BUTTON_Y).child(button));
    vec![shadow, glass]
}
