//! What Linux draws into: buffers that Chromium shows.

use std::ffi::c_void;

use super::{Callbacks, FiberUi, FiberUiFrame, log, open_gpu};
use crate::{
    buffer::{Buffers, FiberUiBuffer},
    host::Drawn,
};

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_new(
    width: f32,
    height: f32,
    scale: f32,
    gpu_vendor: u32,
    gpu_device: u32,
    changed: extern "C" fn(*mut c_void),
    wake: extern "C" fn(*mut c_void),
    data: *mut c_void,
) -> Option<Box<FiberUi>> {
    if gpu_vendor != 0 {
        rune::set_gpu_adapter_selector(move |gpus| {
            gpus.iter().position(|gpu| (gpu.vendor, gpu.device) == (gpu_vendor, gpu_device))
        });
    }
    let gpu = open_gpu()?;
    let buffers = log(Buffers::new(&gpu.device))?;
    let browser = Callbacks { changed, wake, data };
    Some(Box::new(FiberUi::new(gpu, buffers, (width, height), scale, browser)))
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_add_buffer(ui: &mut FiberUi, out: &mut FiberUiBuffer) -> bool {
    let buffer = log(ui.target.add(&ui.host.gpu.device));
    buffer.map(|buffer| *out = buffer).is_some()
}

#[unsafe(no_mangle)]
pub extern "C" fn fiber_ui_frame(ui: &mut FiberUi, buffer: usize, ahead: f64) -> FiberUiFrame {
    let Some(target) = ui.target.get(buffer) else {
        return FiberUiFrame::Waits;
    };
    ui.host.begin_frame(ahead);
    let frame = ui.host.frame(target);
    ui.host.end_frame();
    if frame == Drawn::Drew {
        ui.host.wait();
    }
    ui.waker.wake_in(ui.host.next_wake(frame != Drawn::Same));
    match frame {
        Drawn::Same => FiberUiFrame::Same,
        Drawn::Moved => FiberUiFrame::Moved,
        Drawn::Drew => FiberUiFrame::Drew,
    }
}
