//! Buffers that the browser can show too, to draw into: dmabufs.

use std::{
    ffi::{c_int, c_void},
    fs::File,
    os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd},
};

use rune::{Gpu, render::Offscreen, wgpu};
use rune_vk_ffi as vk;

use crate::host::FORMAT;

/// `FORMAT` as DRM names it: ARGB8888, which is BGRA in memory.
const FOURCC: u32 = u32::from_le_bytes(*b"AR24");
const RENDERING: u32 = 1 << 2;
const COLOR_ATTACHMENT: vk::FormatFeatureFlags = vk::FormatFeatureFlags::from_raw(0x80);

#[link(name = "gbm")]
unsafe extern "C" {
    fn gbm_create_device(fd: c_int) -> *mut c_void;
    fn gbm_bo_create_with_modifiers2(
        gbm: *mut c_void,
        width: u32,
        height: u32,
        format: u32,
        modifiers: *const u64,
        count: u32,
        flags: u32,
    ) -> *mut c_void;
    fn gbm_bo_destroy(bo: *mut c_void);
    fn gbm_bo_get_fd(bo: *mut c_void) -> c_int;
    fn gbm_bo_get_stride(bo: *mut c_void) -> u32;
    fn gbm_bo_get_offset(bo: *mut c_void, plane: c_int) -> u32;
    fn gbm_bo_get_modifier(bo: *mut c_void) -> u64;
}

#[repr(C)]
pub struct FiberUiBuffer {
    fd: c_int,
    stride: u32,
    offset: u32,
    modifier: u64,
}

struct DmaBuf {
    fd: OwnedFd,
    width: u32,
    height: u32,
    stride: u32,
    offset: u32,
    modifier: u64,
}

struct Allocator {
    gbm: *mut c_void,
    modifiers: Vec<u64>,
    _node: File,
}

pub struct Buffers {
    allocator: Allocator,
    size: (u32, u32),
    targets: Vec<Offscreen>,
}

type Result<T> = std::result::Result<T, String>;

impl Buffers {
    /// On the GPU `device` is.
    pub fn new(device: &wgpu::Device) -> Result<Self> {
        Ok(Self { allocator: Allocator::new(device)?, size: (0, 0), targets: vec![] })
    }

    /// Forgets them, for ones of that size, in pixels.
    pub fn set_size(&mut self, size: (u32, u32)) {
        self.targets.clear();
        self.size = size;
    }

    pub fn set_gpu(&mut self, gpu: &Gpu) -> Result<()> {
        self.targets.clear();
        self.allocator = Allocator::new(&gpu.device)?;
        Ok(())
    }

    pub fn add(&mut self, device: &wgpu::Device) -> Result<FiberUiBuffer> {
        let (width, height) = self.size;
        let (target, shared) = self.allocator.add(device, width, height)?;
        self.targets.push(target);
        Ok(shared)
    }

    pub fn get(&self, index: usize) -> Option<&Offscreen> {
        self.targets.get(index)
    }
}

impl Allocator {
    fn new(device: &wgpu::Device) -> Result<Self> {
        let (instance, physical) = (device.raw_vk_instance(), device.raw_physical_device());
        let mut drm = vk::PhysicalDeviceDrmPropertiesEXT::default();
        let mut list = vk::DrmFormatModifierPropertiesListEXT::default();
        // SAFETY: the instance and physical device are live, and the chained structs outlive the
        // calls.
        let all = unsafe {
            let mut properties = vk::PhysicalDeviceProperties2::default();
            vk::push_next(&mut properties, &mut drm);
            instance.get_physical_device_properties2(physical, &mut properties);

            let format = vk::Format::B8G8R8A8_UNORM;
            let mut properties = vk::FormatProperties2::default();
            vk::push_next(&mut properties, &mut list);
            instance.get_physical_device_format_properties2(physical, format, &mut properties);
            let mut all = vec![
                vk::DrmFormatModifierPropertiesEXT::default();
                list.drm_format_modifier_count as usize
            ];
            list.p_next = std::ptr::null_mut();
            list.p_drm_format_modifier_properties = all.as_mut_ptr();
            let mut properties = vk::FormatProperties2::default();
            vk::push_next(&mut properties, &mut list);
            instance.get_physical_device_format_properties2(physical, format, &mut properties);
            all
        };
        let modifiers: Vec<_> = all
            .into_iter()
            .filter(|m| {
                m.drm_format_modifier_plane_count == 1
                    && m.drm_format_modifier_tiling_features.contains(COLOR_ATTACHMENT)
            })
            .map(|m| m.drm_format_modifier)
            .collect();
        if modifiers.is_empty() {
            return Err("no buffer layouts to share".into());
        }
        let path = format!("/dev/dri/renderD{}", drm.render_minor);
        let node = File::options()
            .read(true)
            .write(true)
            .open(&path)
            .map_err(|error| format!("{path}: {error}"))?;
        // SAFETY: `node` is kept open for as long as the device.
        let gbm = unsafe { gbm_create_device(node.as_raw_fd()) };
        if gbm.is_null() {
            return Err("gbm_create_device failed".into());
        }
        Ok(Self { gbm, modifiers, _node: node })
    }

    fn add(
        &self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
    ) -> Result<(Offscreen, FiberUiBuffer)> {
        let buffer = self.allocate(width, height)?;
        let fd = buffer.fd.try_clone().map_err(|error| error.to_string())?;
        let shared = FiberUiBuffer {
            stride: buffer.stride,
            offset: buffer.offset,
            modifier: buffer.modifier,
            fd: fd.into_raw_fd(),
        };
        Ok((import(device, buffer)?, shared))
    }

    fn allocate(&self, width: u32, height: u32) -> Result<DmaBuf> {
        // SAFETY: `gbm` is live, and the file descriptor keeps the memory alive without `bo`.
        unsafe {
            let bo = gbm_bo_create_with_modifiers2(
                self.gbm,
                width,
                height,
                FOURCC,
                self.modifiers.as_ptr(),
                self.modifiers.len() as u32,
                RENDERING,
            );
            if bo.is_null() {
                return Err(format!("GBM can't allocate {width}x{height}"));
            }
            let fd = gbm_bo_get_fd(bo);
            let (stride, offset) = (gbm_bo_get_stride(bo), gbm_bo_get_offset(bo, 0));
            let modifier = gbm_bo_get_modifier(bo);
            gbm_bo_destroy(bo);
            if fd < 0 {
                return Err("the buffer has no fd".into());
            }
            let fd = OwnedFd::from_raw_fd(fd);
            // Drawing into a buffer whose layout is a guess can hang the GPU.
            if !self.modifiers.contains(&modifier) {
                return Err(format!("GBM chose an unknown layout, {modifier:#x}"));
            }
            Ok(DmaBuf { fd, width, height, stride, offset, modifier })
        }
    }
}

fn import(device: &wgpu::Device, buffer: DmaBuf) -> Result<Offscreen> {
    let raw = device.raw_vk_device().clone();
    let layout = vk::SubresourceLayout {
        offset: buffer.offset.into(),
        row_pitch: buffer.stride.into(),
        ..Default::default()
    };
    let mut external = vk::ExternalMemoryImageCreateInfo {
        handle_types: vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT,
        ..Default::default()
    };
    let mut modifier = vk::ImageDrmFormatModifierExplicitCreateInfoEXT {
        drm_format_modifier: buffer.modifier,
        drm_format_modifier_plane_count: 1,
        p_plane_layouts: &layout,
        ..Default::default()
    };
    let mut create = vk::ImageCreateInfo {
        image_type: vk::ImageType::TYPE_2D,
        format: vk::Format::B8G8R8A8_UNORM,
        extent: vk::Extent3D { width: buffer.width, height: buffer.height, depth: 1 },
        mip_levels: 1,
        array_layers: 1,
        samples: vk::SampleCountFlags::TYPE_1,
        tiling: vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT,
        usage: vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
        sharing_mode: vk::SharingMode::EXCLUSIVE,
        initial_layout: vk::ImageLayout::UNDEFINED,
        ..Default::default()
    };
    // SAFETY: the buffer has the layout it was allocated with, everything chained outlives the
    // calls, and the image and its memory last until the texture is dropped.
    let texture = unsafe {
        vk::push_next(&mut create, &mut external);
        vk::push_next(&mut create, &mut modifier);
        let image = raw.create_image(&create).map_err(|e| format!("making the image: {e}"))?;
        let needs = raw.get_image_memory_requirements(image);
        let dma_buf = vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT;
        let mut allows = vk::MemoryFdPropertiesKHR::default();
        raw.get_memory_fd_properties(dma_buf, buffer.fd.as_raw_fd(), &mut allows)
            .map_err(|e| format!("reading the buffer's memory: {e}"))?;
        let types = needs.memory_type_bits & allows.memory_type_bits;
        if types == 0 {
            return Err("no memory type fits the buffer".into());
        }
        // Vulkan owns the fd once this succeeds.
        let mut import = vk::ImportMemoryFdInfoKHR {
            handle_type: dma_buf,
            fd: buffer.fd.into_raw_fd(),
            ..Default::default()
        };
        let mut dedicated = vk::MemoryDedicatedAllocateInfo { image, ..Default::default() };
        let mut allocate = vk::MemoryAllocateInfo {
            allocation_size: needs.size,
            memory_type_index: types.trailing_zeros(),
            ..Default::default()
        };
        vk::push_next(&mut allocate, &mut import);
        vk::push_next(&mut allocate, &mut dedicated);
        let memory = raw.allocate_memory(&allocate).map_err(|e| format!("importing: {e}"))?;
        raw.bind_image_memory(image, memory, 0).map_err(|e| format!("binding: {e}"))?;
        device.texture_from_vk_image_with_components(
            image,
            &wgpu::TextureDescriptor {
                label: Some("shared ui"),
                size: wgpu::Extent3d {
                    width: buffer.width,
                    height: buffer.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            },
            Some(Box::new(move || {
                raw.destroy_image(image);
                raw.free_memory(memory);
            })),
            vk::ComponentMapping::default(),
            vk::ImageLayout::UNDEFINED,
        )
    };
    Ok(Offscreen::from_texture(texture))
}
