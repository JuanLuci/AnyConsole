// SPDX-License-Identifier: MIT
//! Vulkan hardware rendering on the desktop: the core's half is `vkctx.rs`;
//! here there is no window of ours. Each frame the image the core passed with
//! `set_image` is copied into a host-visible buffer (vkCmdCopyImageToBuffer, on
//! the core's queue, after the core's own commands) and handed to the host as
//! BGRA, the same way the OpenGL path reads its FBO back.
//!
//! The copy is waited on right away: the frame leaves in the same
//! video_refresh, like glReadPixels. It costs one GPU round trip per frame,
//! which the emulators that need Vulkan here (Vita3K, Xenia) can afford.

use core::ffi::c_void;
use std::sync::atomic::Ordering::*;

use crate::retro::HwRenderCallback;
use crate::vk::*;
use crate::vkctx::{VkCtx, lock, log_warn, vk_error};

pub use crate::vkctx::{interface, negotiation_support, reset_negotiation, set_negotiation};

const FORMAT_R8G8B8A8_SRGB: u32 = 43;
const FORMAT_B8G8R8A8_SRGB: u32 = 50;
const FORMAT_A8B8G8R8_UNORM_PACK32: u32 = 51;
const FORMAT_A8B8G8R8_SRGB_PACK32: u32 = 57;

/// Host-visible buffer the frame is copied into (mapped for its whole life).
struct Buf {
    buffer: VkBuffer,
    memory: VkDeviceMemory,
    size: u64,
    ptr: *const u8,
}

/// Vulkan session on the desktop. Lives on the emulation thread.
pub struct VkRead {
    ctx: VkCtx,
    rb: ReadbackFns,
    memory: VkPhysicalDeviceMemoryProperties,
    buf: Option<Buf>,
    /// The last frame read, BGRA, top row first.
    out: Vec<u8>,
    /// Read this frame (so `end_frame` doesn't submit the core's work again).
    read: bool,
    warned_format: bool,
}

// The raw pointers (device objects, the mapping) are only touched on the
// emulation thread, under the host's lock.
unsafe impl Send for VkRead {}

impl VkRead {
    /// Creates instance and device (through the core's negotiation, if any),
    /// hands over the interface and calls the core's context_reset.
    pub fn new(cb: HwRenderCallback) -> Result<VkRead, String> {
        let ctx = VkCtx::new(cb)?;
        let (gdpa, device) = (ctx.inst.get_device_proc_addr, ctx.shared.device);
        // SAFETY: device just created.
        let rb = match unsafe { ReadbackFns::load(|name| gdpa(device, name.as_ptr())) } {
            Ok(f) => f,
            Err(e) => {
                ctx.destroy();
                return Err(e);
            }
        };
        let mut memory = VkPhysicalDeviceMemoryProperties::default();
        // SAFETY: gpu of this instance.
        unsafe { (ctx.inst.get_memory_properties)(ctx.gpu, &mut memory) };
        let r = VkRead { ctx, rb, memory, buf: None, out: Vec::new(), read: false, warned_format: false };
        r.ctx.reset();
        Ok(r)
    }

    /// Name of the GPU, for the host's log.
    pub fn description(&self) -> String {
        // SAFETY: gpu of this instance.
        format!("Vulkan {}", unsafe { device_name(&self.ctx.inst, self.ctx.gpu) })
    }

    /// A buffer of at least `size` bytes, mapped.
    fn ensure_buffer(&mut self, size: u64) -> Result<(), String> {
        if self.buf.as_ref().is_some_and(|b| b.size >= size) {
            return Ok(());
        }
        let device = self.ctx.shared.device;
        if let Some(old) = self.buf.take() {
            self.ctx.shared.idle();
            // SAFETY: not in use (idle); created below.
            unsafe {
                (self.rb.unmap_memory)(device, old.memory);
                (self.rb.destroy_buffer)(device, old.buffer, core::ptr::null());
                (self.rb.free_memory)(device, old.memory, core::ptr::null());
            }
        }
        // SAFETY: creation in spec order; every failure frees what was made.
        unsafe {
            let info = VkBufferCreateInfo {
                s_type: STYPE_BUFFER_CREATE_INFO,
                p_next: core::ptr::null(),
                flags: 0,
                size,
                usage: BUFFER_USAGE_TRANSFER_DST,
                sharing_mode: SHARING_MODE_EXCLUSIVE,
                queue_family_index_count: 0,
                queue_family_indices: core::ptr::null(),
            };
            let mut buffer = NULL_HANDLE;
            let r = (self.rb.create_buffer)(device, &info, core::ptr::null(), &mut buffer);
            if r != VK_SUCCESS {
                return Err(format!("vkCreateBuffer {r}"));
            }
            let mut req = VkMemoryRequirements::default();
            (self.rb.get_buffer_memory_requirements)(device, buffer, &mut req);
            let want = MEMORY_PROPERTY_HOST_VISIBLE | MEMORY_PROPERTY_HOST_COHERENT;
            let types = &self.memory.memory_types[..self.memory.memory_type_count.min(32) as usize];
            let fits = |i: usize, flags: VkFlags| req.memory_type_bits & (1 << i) != 0 && types[i].property_flags & flags == flags;
            // Cached memory reads much faster from the CPU; coherent is a must.
            let Some(kind) = (0..types.len())
                .find(|&i| fits(i, want | MEMORY_PROPERTY_HOST_CACHED))
                .or_else(|| (0..types.len()).find(|&i| fits(i, want)))
            else {
                (self.rb.destroy_buffer)(device, buffer, core::ptr::null());
                return Err("nenhuma memória visível pela CPU pra ler o frame".into());
            };
            let alloc = VkMemoryAllocateInfo {
                s_type: STYPE_MEMORY_ALLOCATE_INFO,
                p_next: core::ptr::null(),
                allocation_size: req.size,
                memory_type_index: kind as u32,
            };
            let mut memory = NULL_HANDLE;
            let r = (self.rb.allocate_memory)(device, &alloc, core::ptr::null(), &mut memory);
            if r != VK_SUCCESS {
                (self.rb.destroy_buffer)(device, buffer, core::ptr::null());
                return Err(format!("vkAllocateMemory {r}"));
            }
            let mut ptr: *mut c_void = core::ptr::null_mut();
            let r = (self.rb.bind_buffer_memory)(device, buffer, memory, 0);
            let r = if r == VK_SUCCESS { (self.rb.map_memory)(device, memory, 0, WHOLE_SIZE, 0, &mut ptr) } else { r };
            if r != VK_SUCCESS || ptr.is_null() {
                (self.rb.destroy_buffer)(device, buffer, core::ptr::null());
                (self.rb.free_memory)(device, memory, core::ptr::null());
                return Err(format!("buffer de leitura do frame: {r}"));
            }
            self.buf = Some(Buf { buffer, memory, size, ptr: ptr as *const u8 });
        }
        Ok(())
    }

    /// Reads the image the core passed with set_image: `w` x `h` pixels as BGRA,
    /// top row first. None if there is no image (or the copy failed).
    /// Called from video_refresh with RETRO_HW_FRAME_BUFFER_VALID.
    pub fn read(&mut self, w: u32, h: u32) -> Option<&[u8]> {
        let size = w as u64 * h as u64 * 4;
        if size == 0 {
            return None;
        }
        let image = lock(&self.ctx.shared.pending).image?;
        if let Err(e) = self.ensure_buffer(size) {
            crate::vkctx::log_error(&format!("Vulkan: {e}"));
            return None;
        }
        let swap_rb = match image.format {
            FORMAT_B8G8R8A8_UNORM | FORMAT_B8G8R8A8_SRGB => false,
            FORMAT_R8G8B8A8_UNORM | FORMAT_R8G8B8A8_SRGB | FORMAT_A8B8G8R8_UNORM_PACK32 | FORMAT_A8B8G8R8_SRGB_PACK32 => true,
            other => {
                if !self.warned_format {
                    self.warned_format = true;
                    log_warn(&format!("Vulkan: imagem do core no formato {other}; lendo como RGBA8"));
                }
                true
            }
        };
        let buffer = self.buf.as_ref()?.buffer;
        let s = &*self.ctx.shared;
        let (dev, device) = (&s.dev, s.device);
        let i = s.index.load(Acquire) as usize;
        let cmd = self.ctx.cmds[i];
        let family = self.ctx.family;
        // SAFETY: objects of our device; the queue is only used with the lock.
        unsafe {
            s.wait_index(i);
            (dev.reset_command_buffer)(cmd, 0);
            let begin = VkCommandBufferBeginInfo {
                s_type: STYPE_COMMAND_BUFFER_BEGIN_INFO,
                p_next: core::ptr::null(),
                flags: COMMAND_BUFFER_ONE_TIME_SUBMIT,
                inheritance_info: core::ptr::null(),
            };
            (dev.begin_command_buffer)(cmd, &begin);

            // The core's image leaves its layout for the copy and goes back after.
            // GENERAL works for the copy as is (and the core may be reading it).
            let general = image.layout == IMAGE_LAYOUT_GENERAL;
            let src_layout = if general { IMAGE_LAYOUT_GENERAL } else { IMAGE_LAYOUT_TRANSFER_SRC };
            let foreign = image.src_family != QUEUE_FAMILY_IGNORED && image.src_family != family;
            let mut range = image.range;
            range.level_count = 1;
            range.layer_count = 1;
            let barrier = |old, new, src, dst| VkImageMemoryBarrier {
                s_type: STYPE_IMAGE_MEMORY_BARRIER,
                p_next: core::ptr::null(),
                src_access_mask: src,
                dst_access_mask: dst,
                old_layout: old,
                new_layout: new,
                src_queue_family_index: QUEUE_FAMILY_IGNORED,
                dst_queue_family_index: QUEUE_FAMILY_IGNORED,
                image: image.image,
                subresource_range: range,
            };
            let mut take = barrier(image.layout, src_layout, ACCESS_MEMORY_WRITE, ACCESS_TRANSFER_READ);
            if foreign {
                take.src_queue_family_index = image.src_family;
                take.dst_queue_family_index = family;
            }
            (dev.cmd_pipeline_barrier)(cmd, STAGE_ALL_COMMANDS, STAGE_TRANSFER, 0, 0, core::ptr::null(), 0, core::ptr::null(), 1, &take);

            let region = VkBufferImageCopy {
                buffer_offset: 0,
                buffer_row_length: 0,
                buffer_image_height: 0,
                image_subresource: VkImageSubresourceLayers {
                    aspect_mask: ASPECT_COLOR,
                    mip_level: range.base_mip_level,
                    base_array_layer: range.base_array_layer,
                    layer_count: 1,
                },
                image_offset: VkOffset3D::default(),
                image_extent: VkExtent3D { width: w, height: h, depth: 1 },
            };
            (self.rb.cmd_copy_image_to_buffer)(cmd, image.image, src_layout, buffer, 1, &region);

            let mut give = barrier(src_layout, image.layout, ACCESS_TRANSFER_READ, ACCESS_MEMORY_READ | ACCESS_MEMORY_WRITE);
            if foreign {
                give.src_queue_family_index = family;
                give.dst_queue_family_index = image.src_family;
            }
            // The copy's writes made visible to the CPU (with the fence wait below).
            let host = VkMemoryBarrier {
                s_type: STYPE_MEMORY_BARRIER,
                p_next: core::ptr::null(),
                src_access_mask: ACCESS_TRANSFER_WRITE,
                dst_access_mask: ACCESS_HOST_READ,
            };
            (dev.cmd_pipeline_barrier)(
                cmd,
                STAGE_TRANSFER,
                STAGE_ALL_COMMANDS | STAGE_HOST,
                0,
                1,
                &host as *const VkMemoryBarrier as *const c_void,
                0,
                core::ptr::null(),
                1,
                &give,
            );
            (dev.end_command_buffer)(cmd);

            // Submit: the core's commands first (set_command_buffers), then ours.
            let mut p = lock(&s.pending);
            let waits = if p.commands.is_empty() { std::mem::take(&mut p.semaphores) } else { Vec::new() };
            p.semaphores.clear();
            let stages = vec![STAGE_TRANSFER; waits.len()];
            let mut cmds = std::mem::take(&mut p.commands);
            cmds.push(cmd);
            let signals: Vec<VkSemaphore> = p.signal.take().into_iter().collect();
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
            let r = s.submit(i, &submit, || {});
            s.advance(i);
            self.read = true;
            if r != VK_SUCCESS {
                vk_error("vkQueueSubmit (leitura do frame)", r);
                return None;
            }
            // The frame leaves now, as glReadPixels: wait for the copy.
            s.wait_index(i);

            let src = std::slice::from_raw_parts(self.buf.as_ref()?.ptr, size as usize);
            self.out.clear();
            self.out.extend_from_slice(src);
        }
        if swap_rb {
            for px in self.out.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
        }
        Some(&self.out)
    }

    /// After retro_run: if no frame was read, submits what the core left anyway
    /// (its sync index moves on as in a normal frame).
    pub fn end_frame(&mut self) {
        if !std::mem::take(&mut self.read) {
            self.ctx.submit_core_only();
        }
    }

    /// Calls the core's context_destroy. Before retro_unload_game.
    pub fn context_destroy(&self) {
        self.ctx.context_destroy();
    }

    /// End of the session: destroys everything, including the device the core created.
    pub fn destroy(mut self) {
        self.ctx.shared.idle();
        if let Some(b) = self.buf.take() {
            let device = self.ctx.shared.device;
            // SAFETY: GPU idle; created in `ensure_buffer`.
            unsafe {
                (self.rb.unmap_memory)(device, b.memory);
                (self.rb.destroy_buffer)(device, b.buffer, core::ptr::null());
                (self.rb.free_memory)(device, b.memory, core::ptr::null());
            }
        }
        self.ctx.destroy();
    }
}
