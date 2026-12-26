//! The glass around an extension's popup. The browser puts the popup's page in it.

use rune::{Anim, El, Spring, SpringPair, Transition, el};

use crate::{
    find::EDGE_INSET,
    rect::Rect,
    style::{BORDER, OVERLAP_BLUR, OVERLAP_GLASS, place, rgba, solid},
    tabs::Tabs,
};

pub const KEY: &str = "popup";
pub const RADIUS: f32 = 22.;
/// Around the page.
pub const RIM: f32 = 6.;
const SPACING: f32 = 8.;
const MARGIN: f32 = 12.;
/// The room for the Mac's traffic lights and what moves the window beside them.
const LIGHTS: (f32, f32) = (180., 72.);

#[derive(Clone, Default, PartialEq)]
pub struct Popup {
    /// The extension's ID.
    pub extension: String,
    /// The page's.
    pub size: (f32, f32),
}

/// Above the extension's button, or below it if there's no room there, in the middle of it. In the
/// window's corner while the tabs are closed.
fn rect(popup: &Popup, tabs: &Tabs, window: (f32, f32)) -> Rect {
    let w = (popup.size.0 + 2. * RIM).min(window.0 - 2. * MARGIN);
    let h = (popup.size.1 + 2. * RIM).min(window.1 - 2. * MARGIN);
    let button = Some(tabs).filter(|tabs| tabs.open);
    let Some(button) = button.and_then(|tabs| tabs.extension_button(&popup.extension)) else {
        return Rect { x: (window.0 - EDGE_INSET - w).max(MARGIN), y: EDGE_INSET, w, h };
    };
    let x = (button.x + (button.w - w) / 2.).clamp(MARGIN, window.0 - MARGIN - w);
    let above = button.y - SPACING - h;
    let below = (button.bottom() + SPACING).min(window.1 - MARGIN - h);
    // Above, it may be under the traffic lights.
    let is_under = |y: f32| cfg!(target_os = "macos") && x < LIGHTS.0 && y < LIGHTS.1;
    let is_above = above >= MARGIN && (!is_under(above) || is_under(below));
    Rect { x, y: if is_above { above } else { below }, w, h }
}

pub fn view(popup: &Popup, tabs: &Tabs, window: (f32, f32)) -> El {
    let rect = rect(popup, tabs, window);
    let rect = Rect { x: rect.x.round(), y: rect.y.round(), ..rect };
    solid(place(el(), rect))
        .key(KEY)
        .radius(RADIUS)
        .continuous_corners()
        .fill(rgba(OVERLAP_GLASS))
        .backdrop_blur(OVERLAP_BLUR)
        .border(1., rgba(BORDER))
        .shadow(10., 40., rgba(0x00000073))
        // Its page is as big as it is, and lays itself out again each time that changes.
        .frame_motion(Anim::INSTANT)
        .transition(
            Transition::opacity()
                .springs(SpringPair::new(Spring::new(0.18, 0.), Spring::new(0.14, 0.))),
        )
}
