//! The layer that the Mac shows the UI in, which has the memory that's drawn into.

use std::{
    ffi::c_void,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::Duration,
};

use rune::{
    Gpu,
    wgpu::{
        CompositeAlphaMode, CurrentSurfaceTexture, PresentMode, Surface, SurfaceColorSpace,
        SurfaceConfiguration, SurfaceTargetUnsafe, SurfaceTexture, TextureUsages, metal,
    },
};

use crate::host::FORMAT;

/// How long to wait for the layer to have memory free, which it nearly always has at once.
const MOMENT: Duration = Duration::from_millis(1);

pub struct Layer {
    surface: Surface<'static>,
    size: (u32, u32),
    width: u32,
    /// Whether it has its memory, at that size.
    is_ready: bool,
    /// Counts the times it was made ready. What it gave before the last of them can't be shown.
    readied: u32,
    asks: Sender<u32>,
    given: Receiver<(u32, CurrentSurfaceTexture)>,
    /// Whether the last ask hasn't been answered.
    is_asked: bool,
}

impl Layer {
    /// # Safety
    /// `layer` points to a CAMetalLayer.
    pub unsafe fn new(layer: *mut c_void) -> Result<Self, String> {
        let target = SurfaceTargetUnsafe::CoreAnimationLayer(layer);
        let surface = unsafe { Gpu::instance().create_surface_unsafe(target) };
        let surface = surface.map_err(|error| error.to_string())?;
        // On a thread of its own, as the layer has whoever asks wait while the GPU is behind. Rune
        // says once that it doesn't look for a covered window from there, where the wait is longer.
        let lease = surface.lease();
        let (asks, asked) = channel();
        let (gives, given) = channel();
        thread::spawn(move || {
            for readied in asked {
                if gives.send((readied, lease.get_current_texture())).is_err() {
                    return;
                }
            }
        });
        Ok(Self {
            surface,
            size: (0, 0),
            width: 0,
            is_ready: false,
            readied: 0,
            asks,
            given,
            is_asked: false,
        })
    }

    /// In pixels.
    pub fn set_size(&mut self, size: (u32, u32)) {
        (self.size, self.width, self.is_ready) = (size, size.0, false);
    }

    /// In pixels, from the window's left, for the layer to cover only that much of it.
    pub fn set_width(&mut self, width: u32) {
        let width = width.min(self.size.0);
        if width != self.width {
            (self.width, self.is_ready) = (width, false);
        }
    }

    pub fn set_gpu(&mut self, _: &Gpu) -> Result<(), String> {
        self.is_ready = false;
        Ok(())
    }

    /// What to draw the next frame into, or none if there's no memory free for it yet, or the
    /// window is covered.
    pub fn next_frame(&mut self, gpu: &Gpu) -> Option<SurfaceTexture> {
        if !self.is_ready {
            // Making it ready would wait for as long as an ask does.
            if self.is_asked {
                self.given.recv_timeout(MOMENT).ok()?;
                self.is_asked = false;
            }
            self.make_ready(gpu);
        }
        loop {
            if !std::mem::replace(&mut self.is_asked, true) {
                self.asks.send(self.readied).ok()?;
            }
            let (readied, given) = self.given.recv_timeout(MOMENT).ok()?;
            self.is_asked = false;
            if readied != self.readied {
                continue;
            }
            return match given {
                CurrentSurfaceTexture::Success(it) | CurrentSurfaceTexture::Suboptimal(it) => {
                    Some(it)
                }
                CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                    self.is_ready = false;
                    None
                }
                _ => None,
            };
        }
    }

    fn make_ready(&mut self, gpu: &Gpu) {
        let (width, height) = (self.width, self.size.1);
        let config = SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            format: FORMAT,
            color_space: SurfaceColorSpace::Srgb,
            width,
            height,
            present_mode: PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: CompositeAlphaMode::PostMultiplied,
            view_formats: vec![],
        };
        self.surface.configure(&gpu.device, &config);
        self.is_ready = true;
        self.readied += 1;
    }

    /// Gives back its memory until the next frame.
    pub fn clear(&mut self) {
        if std::mem::take(&mut self.is_ready) {
            metal::release_surface_drawables(&self.surface);
        }
    }
}
