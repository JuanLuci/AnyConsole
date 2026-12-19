// SPDX-License-Identifier: MPL-2.0
//! Vulkan hardware rendering on Android: the window's half. The core's half
//! (negotiation, device, sync indices, queue lock) is `vkctx.rs`; the window
//! surface and the swapchain belong to the adapter. Everything lives on the
//! emulation thread, like the EGL context in `hw.rs`.
//!
//! After retro_run, the adapter copies the core's image to the swapchain with
//! vkCmdBlitImage (black bars for the aspect ratio, as in GLES; no shader), on
//! the core's queue, and presents, inside the same queue lock as the submit.

use std::sync::atomic::Ordering::*;

use crate::android::*;
use crate::retro::HwRenderCallback;
use crate::video::Window;
use crate::vk::*;
use crate::vkctx::{SYNC, TIMEOUT_NS, VkCtx, lock, log_error, vk_error};

pub use crate::vkctx::{interface, negotiation_support, reset_negotiation, set_negotiation};
/// Surface and swapchain of the current window.
struct Swap {
    native: *mut ANativeWindow,
    surface: VkSurfaceKHR,
    swapchain: VkSwapchainKHR,
    images: Vec<VkImage>,
    /// One "ready to present" semaphore per swapchain image.
    done: Vec<VkSemaphore>,
    extent: VkExtent2D,
    /// The requested size (of the window or the frame), before the surface's limits.
    wanted: VkExtent2D,
    capture: bool,
    /// The swapchain is no longer usable (OUT_OF_DATE): recreate. SUBOPTIMAL
    /// doesn't count: on Android it comes every frame when the screen is rotated
    /// and the image isn't (pre_transform IDENTITY), and the compositor rotates.
    stale: bool,
}


/// Vulkan session. Lives on the emulation thread.
pub struct VkHw {
    ctx: VkCtx,
    surf: SurfaceFns,
    swfns: SwapchainFns,
    /// "Swapchain image acquired" semaphore per sync index.
    acquired: [VkSemaphore; SYNC],
    swap: Option<Swap>,
}

impl VkHw {
    /// Creates instance and device (through the core's negotiation, if any),
    /// hands over the interface and calls the core's context_reset.
    pub fn new(cb: HwRenderCallback) -> Result<VkHw, String> {
        let ctx = VkCtx::new(cb)?;
        let (gipa, instance) = (ctx.gipa, ctx.instance);
        let (gdpa, device) = (ctx.inst.get_device_proc_addr, ctx.shared.device);
        // SAFETY: instance and device just created, with our extensions.
        let fns = unsafe {
            SurfaceFns::load(|name| gipa(instance, name.as_ptr()))
                .and_then(|surf| SwapchainFns::load(|name| gdpa(device, name.as_ptr())).map(|sw| (surf, sw)))
        };
        let (surf, swfns) = match fns {
            Ok(f) => f,
            Err(e) => {
                ctx.destroy();
                return Err(e);
            }
        };
        let simple = VkSimpleCreateInfo { s_type: STYPE_SEMAPHORE_CREATE_INFO, p_next: core::ptr::null(), flags: 0 };
        let mut acquired = [NULL_HANDLE; SYNC];
        for a in &mut acquired {
            // SAFETY: device alive.
            unsafe { (ctx.shared.dev.create_semaphore)(device, &simple, core::ptr::null(), a) };
        }
        let hw = VkHw { ctx, surf, swfns, acquired, swap: None };
        hw.ctx.reset();
        Ok(hw)
    }
    /// Drops the swapchain and the surface (Surface went away or changed).
    pub fn drop_window(&mut self) {
        let Some(sw) = self.swap.take() else { return };
        self.ctx.shared.idle();
        // SAFETY: objects created in `ensure_swapchain`, not in use on the GPU (idle).
        unsafe {
            let (dev, device) = (&self.ctx.shared.dev, self.ctx.shared.device);
            for &s in &sw.done {
                (dev.destroy_semaphore)(device, s, core::ptr::null());
            }
            (self.swfns.destroy_swapchain)(device, sw.swapchain, core::ptr::null());
            (self.surf.destroy_surface)(self.ctx.instance, sw.surface, core::ptr::null());
        }
    }

    /// Swapchain for window `win`, at its size (or the frame's, when capturing).
    fn ensure_swapchain(&mut self, win: &Window, w: u32, h: u32) -> bool {
        let native = win.native();
        let capture = win.capture();
        if let Some(sw) = &self.swap {
            // Size the swapchain should have now: the frame's when capturing,
            // the window's on screen.
            let want = if capture {
                VkExtent2D { width: w, height: h }
            } else {
                // SAFETY: live window (the caller holds its lock).
                unsafe {
                    VkExtent2D {
                        width: ANativeWindow_getWidth(native).max(1) as u32,
                        height: ANativeWindow_getHeight(native).max(1) as u32,
                    }
                }
            };
            if sw.native == native && sw.capture == capture && sw.wanted == want && !sw.stale {
                return true;
            }
            if sw.native != native {
                self.drop_window();
            }
        }
        match self.create_swapchain(native, capture, w, h) {
            Ok(()) => true,
            Err(e) => {
                log_error(&format!("swapchain Vulkan: {e}"));
                false
            }
        }
    }

    fn create_swapchain(&mut self, native: *mut ANativeWindow, capture: bool, w: u32, h: u32) -> Result<(), String> {
        let (inst, dev, device) = (&self.surf, &self.ctx.shared.dev, self.ctx.shared.device);
        // SAFETY: live window (the caller holds its lock); objects of our device.
        unsafe {
            let surface = match &self.swap {
                Some(sw) => sw.surface,
                None => {
                    let info = VkAndroidSurfaceCreateInfoKHR {
                        s_type: STYPE_ANDROID_SURFACE_CREATE_INFO_KHR,
                        p_next: core::ptr::null(),
                        flags: 0,
                        window: native,
                    };
                    let mut surface = NULL_HANDLE;
                    let r = (inst.create_android_surface)(self.ctx.instance, &info, core::ptr::null(), &mut surface);
                    if r != VK_SUCCESS {
                        return Err(format!("vkCreateAndroidSurfaceKHR {r}"));
                    }
                    surface
                }
            };
            let mut supported = 0;
            (inst.get_surface_support)(self.ctx.gpu, self.ctx.family, surface, &mut supported);
            if supported == 0 {
                log(LOG_WARN, "Vulkan: the core's queue does not say it presents to this surface; trying anyway");
            }
            let mut caps = VkSurfaceCapabilitiesKHR::default();
            (inst.get_surface_capabilities)(self.ctx.gpu, surface, &mut caps);
            let mut n = 0u32;
            (inst.get_surface_formats)(self.ctx.gpu, surface, &mut n, core::ptr::null_mut());
            let mut formats = vec![VkSurfaceFormatKHR::default(); n as usize];
            (inst.get_surface_formats)(self.ctx.gpu, surface, &mut n, formats.as_mut_ptr());
            formats.truncate(n as usize);
            let format = [FORMAT_R8G8B8A8_UNORM, FORMAT_B8G8R8A8_UNORM]
                .iter()
                .find_map(|&f| formats.iter().find(|s| s.format == f))
                .or(formats.first())
                .copied()
                .ok_or("surface without formats")?;
            let mut n = 0u32;
            (inst.get_surface_present_modes)(self.ctx.gpu, surface, &mut n, core::ptr::null_mut());
            let mut modes = vec![0u32; n as usize];
            (inst.get_surface_present_modes)(self.ctx.gpu, surface, &mut n, modes.as_mut_ptr());
            modes.truncate(n as usize);
            // On screen, MAILBOX: presenting doesn't wait for the display (like
            // EGL's interval 0); the audio sets the pace. When capturing, FIFO:
            // the ImageReader counts one image per frame.
            let present_mode =
                if !capture && modes.contains(&PRESENT_MODE_MAILBOX) { PRESENT_MODE_MAILBOX } else { PRESENT_MODE_FIFO };

            // Window size in the current orientation, like the EGL surface; the
            // compositor rotates if needed (pre_transform IDENTITY).
            let extent = if capture {
                VkExtent2D { width: w, height: h }
            } else {
                VkExtent2D {
                    width: ANativeWindow_getWidth(native).max(1) as u32,
                    height: ANativeWindow_getHeight(native).max(1) as u32,
                }
            };
            let wanted = extent;
            let extent = VkExtent2D {
                width: extent.width.clamp(caps.min_image_extent.width.max(1), caps.max_image_extent.width.max(1)),
                height: extent.height.clamp(caps.min_image_extent.height.max(1), caps.max_image_extent.height.max(1)),
            };
            let mut images = caps.min_image_count.max(3);
            if caps.max_image_count > 0 {
                images = images.min(caps.max_image_count);
            }
            if caps.supported_usage_flags & IMAGE_USAGE_TRANSFER_DST == 0 {
                return Err("the swapchain does not accept copies (TRANSFER_DST)".into());
            }
            let composite = [COMPOSITE_ALPHA_OPAQUE, COMPOSITE_ALPHA_INHERIT]
                .into_iter()
                .find(|&c| caps.supported_composite_alpha & c != 0)
                .unwrap_or(caps.supported_composite_alpha & caps.supported_composite_alpha.wrapping_neg());
            let transform = if caps.supported_transforms & SURFACE_TRANSFORM_IDENTITY != 0 {
                SURFACE_TRANSFORM_IDENTITY
            } else {
                caps.current_transform
            };
            let old = self.swap.as_ref().map_or(NULL_HANDLE, |sw| sw.swapchain);
            let info = VkSwapchainCreateInfoKHR {
                s_type: STYPE_SWAPCHAIN_CREATE_INFO_KHR,
                p_next: core::ptr::null(),
                flags: 0,
                surface,
                min_image_count: images,
                image_format: format.format,
                image_color_space: format.color_space,
                image_extent: extent,
                image_array_layers: 1,
                image_usage: IMAGE_USAGE_TRANSFER_DST,
                image_sharing_mode: SHARING_MODE_EXCLUSIVE,
                queue_family_index_count: 0,
                queue_family_indices: core::ptr::null(),
                pre_transform: transform,
                composite_alpha: composite,
                present_mode,
                clipped: 1,
                old_swapchain: old,
            };
            let mut swapchain = NULL_HANDLE;
            let r = (self.swfns.create_swapchain)(device, &info, core::ptr::null(), &mut swapchain);
            // The old one (if any) goes away either way.
            if let Some(sw) = self.swap.take() {
                self.ctx.shared.idle();
                for &s in &sw.done {
                    (dev.destroy_semaphore)(device, s, core::ptr::null());
                }
                (self.swfns.destroy_swapchain)(device, sw.swapchain, core::ptr::null());
            }
            if r != VK_SUCCESS {
                (inst.destroy_surface)(self.ctx.instance, surface, core::ptr::null());
                return Err(format!("vkCreateSwapchainKHR {r}"));
            }
            let mut n = 0u32;
            (self.swfns.get_swapchain_images)(device, swapchain, &mut n, core::ptr::null_mut());
            let mut list = vec![NULL_HANDLE; n as usize];
            (self.swfns.get_swapchain_images)(device, swapchain, &mut n, list.as_mut_ptr());
            list.truncate(n as usize);
            let simple = VkSimpleCreateInfo { s_type: STYPE_SEMAPHORE_CREATE_INFO, p_next: core::ptr::null(), flags: 0 };
            let done = list
                .iter()
                .map(|_| {
                    let mut s = NULL_HANDLE;
                    (dev.create_semaphore)(device, &simple, core::ptr::null(), &mut s);
                    s
                })
                .collect();
            log(
                LOG_INFO,
                &format!(
                    "Vulkan: swapchain {}x{} format {} mode {} with {} images{}",
                    extent.width,
                    extent.height,
                    format.format,
                    if present_mode == PRESENT_MODE_MAILBOX { "mailbox" } else { "fifo" },
                    list.len(),
                    if capture { " (capture)" } else { "" }
                ),
            );
            self.swap = Some(Swap { native, surface, swapchain, images: list, done, extent, wanted, capture, stale: false });
        }
        Ok(())
    }

    /// After retro_run, with a new `w` x `h` frame: copies the core's image to
    /// the window and presents. With no window, only submits what the core left.
    pub fn present(&mut self, frame: (u32, u32), window: Option<&Window>, view: crate::options::View) {
        let (w, h) = frame;
        let shown = match window {
            Some(win) if w > 0 && h > 0 && self.ensure_swapchain(win, w, h) => self.draw(w, h, win.capture(), view),
            _ => false,
        };
        if !shown {
            self.submit_core_only();
        }
    }

    /// Records, submits and presents. false if it didn't present (nothing was submitted).
    fn draw(&mut self, w: u32, h: u32, capture: bool, view: crate::options::View) -> bool {
        let s = &*self.ctx.shared;
        let (dev, device) = (&s.dev, s.device);
        let i = s.index.load(Acquire) as usize;
        let Some(sw) = self.swap.as_mut() else { return false };
        // SAFETY: objects of our device; the queue is only used with the lock.
        unsafe {
            s.wait_index(i);
            let mut img = 0u32;
            let r = (self.swfns.acquire_next_image)(device, sw.swapchain, TIMEOUT_NS, self.acquired[i], NULL_HANDLE, &mut img);
            if r != VK_SUCCESS && r != VK_SUBOPTIMAL_KHR {
                if r == VK_ERROR_OUT_OF_DATE_KHR {
                    sw.stale = true;
                } else {
                    vk_error("vkAcquireNextImageKHR", r);
                }
                return false;
            }
            let target = sw.images[img as usize];
            let (sw_w, sw_h) = (sw.extent.width, sw.extent.height);
            let (cx, cy, cw, ch) = if capture { (0, 0, w, h) } else { crate::video::crop(w, h, view.zoom) };
            let (x, y, vw, vh) =
                if capture { (0, 0, sw_w as i32, sw_h as i32) } else { crate::video::place(cw, ch, sw_w, sw_h, view) };
            if !capture {
                crate::video::note_viewport((x, y, vw, vh), (sw_w, sw_h), (w, h), (cx, cy, cw, ch));
            }

            let mut p = lock(&s.pending);
            let cmd = self.ctx.cmds[i];
            (dev.reset_command_buffer)(cmd, 0);
            let begin = VkCommandBufferBeginInfo {
                s_type: STYPE_COMMAND_BUFFER_BEGIN_INFO,
                p_next: core::ptr::null(),
                flags: COMMAND_BUFFER_ONE_TIME_SUBMIT,
                inheritance_info: core::ptr::null(),
            };
            (dev.begin_command_buffer)(cmd, &begin);
            let color = VkImageSubresourceRange { aspect_mask: ASPECT_COLOR, level_count: 1, layer_count: 1, ..Default::default() };
            let barrier = |image, old, new, src, dst| VkImageMemoryBarrier {
                s_type: STYPE_IMAGE_MEMORY_BARRIER,
                p_next: core::ptr::null(),
                src_access_mask: src,
                dst_access_mask: dst,
                old_layout: old,
                new_layout: new,
                src_queue_family_index: QUEUE_FAMILY_IGNORED,
                dst_queue_family_index: QUEUE_FAMILY_IGNORED,
                image,
                subresource_range: color,
            };
            let pipeline = |src_stage, dst_stage, barriers: &[VkImageMemoryBarrier]| {
                (dev.cmd_pipeline_barrier)(
                    cmd,
                    src_stage,
                    dst_stage,
                    0,
                    0,
                    core::ptr::null(),
                    0,
                    core::ptr::null(),
                    barriers.len() as u32,
                    barriers.as_ptr(),
                )
            };

            // Black background (the bars) on the swapchain image.
            pipeline(
                STAGE_TRANSFER,
                STAGE_TRANSFER,
                &[barrier(target, IMAGE_LAYOUT_UNDEFINED, IMAGE_LAYOUT_TRANSFER_DST, 0, ACCESS_TRANSFER_WRITE)],
            );
            let black = VkClearColorValue { float32: [0.0, 0.0, 0.0, 1.0] };
            (dev.cmd_clear_color_image)(cmd, target, IMAGE_LAYOUT_TRANSFER_DST, &black, 1, &color);

            if let Some(src) = p.image {
                // The core's image leaves its layout for the copy and goes back after.
                // GENERAL works for the copy as is (and the core may be reading it).
                let general = src.layout == IMAGE_LAYOUT_GENERAL;
                let src_layout = if general { IMAGE_LAYOUT_GENERAL } else { IMAGE_LAYOUT_TRANSFER_SRC };
                let foreign = src.src_family != QUEUE_FAMILY_IGNORED && src.src_family != self.ctx.family;
                let mut range = src.range;
                range.level_count = 1;
                range.layer_count = 1;
                let mut take = barrier(src.image, src.layout, src_layout, ACCESS_MEMORY_WRITE, ACCESS_TRANSFER_READ);
                take.subresource_range = range;
                if foreign {
                    take.src_queue_family_index = src.src_family;
                    take.dst_queue_family_index = self.ctx.family;
                }
                let order = barrier(
                    target,
                    IMAGE_LAYOUT_TRANSFER_DST,
                    IMAGE_LAYOUT_TRANSFER_DST,
                    ACCESS_TRANSFER_WRITE,
                    ACCESS_TRANSFER_WRITE,
                );
                pipeline(STAGE_ALL_COMMANDS, STAGE_TRANSFER, &[take, order]);

                let layers = VkImageSubresourceLayers {
                    aspect_mask: ASPECT_COLOR,
                    mip_level: range.base_mip_level,
                    base_array_layer: range.base_array_layer,
                    layer_count: 1,
                };
                let blit = VkImageBlit {
                    src_subresource: layers,
                    src_offsets: [
                        VkOffset3D { x: cx as i32, y: cy as i32, z: 0 },
                        VkOffset3D { x: (cx + cw) as i32, y: (cy + ch) as i32, z: 1 },
                    ],
                    dst_subresource: VkImageSubresourceLayers { aspect_mask: ASPECT_COLOR, layer_count: 1, ..Default::default() },
                    dst_offsets: [VkOffset3D { x, y, z: 0 }, VkOffset3D { x: x + vw, y: y + vh, z: 1 }],
                };
                let filter = if view.sharp { FILTER_NEAREST } else { FILTER_LINEAR };
                (dev.cmd_blit_image)(cmd, src.image, src_layout, target, IMAGE_LAYOUT_TRANSFER_DST, 1, &blit, filter);

                let mut give = barrier(
                    src.image,
                    src_layout,
                    src.layout,
                    ACCESS_TRANSFER_READ,
                    ACCESS_MEMORY_READ | ACCESS_MEMORY_WRITE,
                );
                give.subresource_range = range;
                if foreign {
                    give.src_queue_family_index = self.ctx.family;
                    give.dst_queue_family_index = src.src_family;
                }
                pipeline(STAGE_TRANSFER, STAGE_ALL_COMMANDS, &[give]);
            }
            pipeline(
                STAGE_TRANSFER,
                STAGE_BOTTOM_OF_PIPE,
                &[barrier(target, IMAGE_LAYOUT_TRANSFER_DST, IMAGE_LAYOUT_PRESENT_SRC_KHR, ACCESS_TRANSFER_WRITE, 0)],
            );
            (dev.end_command_buffer)(cmd);

            // Submit: the core's commands first (set_command_buffers), then ours.
            let mut waits = vec![self.acquired[i]];
            if p.commands.is_empty() {
                waits.append(&mut p.semaphores);
            } else {
                p.semaphores.clear();
            }
            let stages = vec![STAGE_TRANSFER; waits.len()];
            let mut cmds = std::mem::take(&mut p.commands);
            cmds.push(cmd);
            let mut signals = vec![sw.done[img as usize]];
            signals.extend(p.signal.take());
            drop(p);
            let submit = VkSubmitInfo {
                s_type: STYPE_SUBMIT_INFO,
                p_next: core::ptr::null(),
                wait_semaphore_count: waits.len() as u32,
                wait_semaphores: waits.as_ptr(),
                wait_dst_stage_mask: stages.as_ptr(),
                command_buffer_count: cmds.len() as u32,
                command_buffers: cmds.as_ptr(),
                signal_semaphore_count: signals.len() as u32,
                signal_semaphores: signals.as_ptr(),
            };
            let present = VkPresentInfoKHR {
                s_type: STYPE_PRESENT_INFO_KHR,
                p_next: core::ptr::null(),
                wait_semaphore_count: 1,
                wait_semaphores: &sw.done[img as usize],
                swapchain_count: 1,
                swapchains: &sw.swapchain,
                image_indices: &img,
                results: core::ptr::null_mut(),
            };
            let guard = lock(&s.fence_guard);
            (dev.reset_fences)(device, 1, &s.fences[i]);
            s.lock_queue();
            let r = (dev.queue_submit)(s.queue, 1, &submit, s.fences[i]);
            drop(guard);
            let shown = (self.swfns.queue_present)(s.queue, &present);
            s.unlock_queue();
            if r != VK_SUCCESS {
                vk_error("vkQueueSubmit", r);
            }
            if shown == VK_ERROR_OUT_OF_DATE_KHR {
                sw.stale = true;
            } else if shown != VK_SUCCESS && shown != VK_SUBOPTIMAL_KHR {
                vk_error("vkQueuePresentKHR", shown);
            }
            s.index.store(((i + 1) % SYNC) as u32, Release);
        }
        true
    }

    /// No screen: submits only what the core left (see `VkCtx::submit_core_only`).
    fn submit_core_only(&mut self) {
        self.ctx.submit_core_only();
    }

    /// Calls the core's context_destroy. Before retro_unload_game.
    pub fn context_destroy(&self) {
        self.ctx.context_destroy();
    }

    /// End of the session: destroys everything, including the device the core created.
    pub fn destroy(mut self) {
        self.drop_window();
        self.ctx.shared.idle();
        let (dev, device) = (&self.ctx.shared.dev, self.ctx.shared.device);
        // SAFETY: GPU idle; semaphores created in `new`.
        unsafe {
            for &s in &self.acquired {
                (dev.destroy_semaphore)(device, s, core::ptr::null());
            }
        }
        self.ctx.destroy();
    }
}