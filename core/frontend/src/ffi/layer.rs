//! What the Mac draws into: a layer of the browser's.

use std::ffi::c_void;

use rune::render::Offscreen;

use super::{Callbacks, FiberUi, FiberUiFrame, log, open_gpu};
use crate::{layer::Layer, style};

/// # Safety
/// `layer` points to a CAMetalLayer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fiber_ui_new(
    width: f32,
    height: f32,
    scale: f32,
    layer: *mut c_void,
    changed: extern "C" fn(*mut c_void),
    wake: extern "C" fn(*mut c_void),
    data: *mut c_void,
) -> Option<Box<FiberUi>> {
    style::use_native_glass();
    let gpu = open_gpu()?;
    let layer = log(unsafe { Layer::new(layer) })?;
    let browser = Callbacks { changed, wake, data };
    Some(Box::new(FiberUi::new(gpu, layer, (width, height), scale, browser)))
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_frame(ui: &mut FiberUi, ahead: f64) -> FiberUiFrame {
    ui.host.begin_frame(ahead);
    let frame = draw(ui);
    ui.host.end_frame();
    frame
}

fn draw(ui: &mut FiberUi) -> FiberUiFrame {
    let moves = ui.host.move_pages();
    if !ui.host.has_changed() {
        ui.waker.wake_in(ui.host.next_wake(moves));
        return if moves { FiberUiFrame::Moved } else { FiberUiFrame::Same };
    }
    ui.host.prepare();
    ui.target.set_width((ui.host.drawn_width() * ui.scale).ceil() as u32);
    let Some(frame) = ui.target.next_frame(&ui.host.gpu) else {
        // The pages don't wait for it.
        return if moves { FiberUiFrame::Moved } else { FiberUiFrame::Waits };
    };
    ui.host.draw(&Offscreen::from_texture(frame.texture.clone()));
    frame.present();
    ui.waker.wake_in(ui.host.next_wake(true));
    FiberUiFrame::Drew
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_moves_apart(ui: &mut FiberUi) -> bool {
    ui.host.moves_apart()
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_clear(ui: &mut FiberUi) {
    ui.target.clear();
}
