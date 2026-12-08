// SPDX-License-Identifier: MIT
//! Vulkan hardware rendering on Android (libretro_vulkan.h).
//!
//! The core asks for Vulkan with SET_HW_RENDER and usually sends the
//! negotiation interface along (SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE):
//! the core creates the device, with the extensions and features it wants, and
//! the adapter only adds VK_KHR_swapchain. The instance, the window surface
//! and the swapchain belong to the adapter. Everything lives on the emulation
//! thread, like the EGL context in `hw.rs`.
//!
//! Each frame, the core draws into one of its images, passes it with
//! `set_image` and calls video_refresh with RETRO_HW_FRAME_BUFFER_VALID. After
//! retro_run, the adapter copies the image to the swapchain with
//! vkCmdBlitImage (black bars for the aspect ratio, as in GLES; no shader), on
//! the core's queue, and presents. There is a single queue and the core submits
//! to it too, even from other threads: every vkQueueSubmit/vkQueuePresentKHR
//! goes through the lock the interface hands to the core (`lock_queue`).
//!
//! Synchronization: SYNC frames in flight, each with a fence. The current
//! frame index is the core's `get_sync_index`; `wait_sync_index` waits on its
//! fence, which is the one from the submit SYNC frames back. That is what tells
//! the core when it may reuse the image it passed at that index.

use core::ffi::{CStr, c_char, c_void};
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering::*};
use std::sync::{Condvar, Mutex, OnceLock};

use crate::android::*;
use crate::retro::HwRenderCallback;
use crate::video::Window;
use crate::vk::*;

/// Frames in flight (bits of get_sync_index_mask). Two: the core keeps one
/// image per index, and more frames would only add latency.
const SYNC: usize = 2;

/// Negotiation the core sent in retro_load_game (its static pointer).
static NEGOTIATION: AtomicPtr<RetroNegotiationVulkan> = AtomicPtr::new(core::ptr::null_mut());
/// Interface handed to the core in GET_HW_RENDER_INTERFACE; null with no Vulkan session.
static INTERFACE: AtomicPtr<RetroHwRenderInterfaceVulkan> = AtomicPtr::new(core::ptr::null_mut());
/// Vulkan errors already logged (capped, so the log doesn't drown the core's).
static ERRORS: AtomicU32 = AtomicU32::new(0);

/// Longest wait for a fence or swapchain image. Past that, something is stuck
/// (lost GPU, abandoned window): log and move on instead of freezing.
const TIMEOUT_NS: u64 = 2_000_000_000;

/// Logs a bad Vulkan result, up to 30 times per process.
fn vk_error(what: &str, r: VkResult) {
    if ERRORS.fetch_add(1, Relaxed) < 30 {
        log(LOG_ERROR, &format!("Vulkan: {what} devolveu {r}"));
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE: keeps the core's, if it is a Vulkan one.
///
/// # Safety
/// `data` is NULL or a negotiation interface that lives until the end of the session.
pub unsafe fn set_negotiation(data: *const c_void) -> bool {
    let neg = data as *mut RetroNegotiationVulkan;
    // SAFETY: see above; the first two fields exist in every negotiation type.
    if neg.is_null() || unsafe { (*neg).interface_type } != NEGOTIATION_INTERFACE_VULKAN {
        return false;
    }
    NEGOTIATION.store(neg, Release);
    true
}

/// Forgets the negotiation (start of another load).
pub fn reset_negotiation() {
    NEGOTIATION.store(core::ptr::null_mut(), Release);
}

/// GET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE_SUPPORT.
///
/// # Safety
/// `data` points to a `retro_hw_render_context_negotiation_interface`.
pub unsafe fn negotiation_support(data: *mut c_void) -> bool {
    let probe = data as *mut RetroNegotiationProbe;
    // SAFETY: see above.
    unsafe {
        (*probe).interface_version =
            if (*probe).interface_type == NEGOTIATION_INTERFACE_VULKAN { NEGOTIATION_INTERFACE_VULKAN_VERSION } else { 0 };
    }
    true
}

/// GET_HW_RENDER_INTERFACE: the Vulkan session's interface, if there is one.
pub fn interface() -> *const c_void {
    INTERFACE.load(Acquire) as *const c_void
}

/// vkGetInstanceProcAddr from libvulkan.so (opened once per process).
fn loader() -> Result<PFN_vkGetInstanceProcAddr, String> {
    static GIPA: OnceLock<usize> = OnceLock::new();
    let p = *GIPA.get_or_init(|| {
        // SAFETY: zero-terminated names; the library stays open forever.
        unsafe {
            let lib = dlopen(c"libvulkan.so".as_ptr(), RTLD_NOW);
            if lib.is_null() { 0 } else { dlsym(lib, c"vkGetInstanceProcAddr".as_ptr()) as usize }
        }
    });
    if p == 0 {
        return Err("libvulkan.so sem vkGetInstanceProcAddr".into());
    }
    // SAFETY: symbol from the Vulkan loader, with this signature.
    Ok(unsafe { core::mem::transmute::<usize, PFN_vkGetInstanceProcAddr>(p) })
}

/// The adapter's instance extensions: Android surface.
const INSTANCE_EXTENSIONS: [&CStr; 2] = [c"VK_KHR_surface", c"VK_KHR_android_surface"];
const DEVICE_EXTENSIONS: [&CStr; 1] = [c"VK_KHR_swapchain"];

/// The requested extensions plus ours, without duplicates.
///
/// # Safety
/// `list` with `count` zero-terminated strings (or NULL with 0).
unsafe fn merge_names(list: *const *const c_char, count: u32, ours: &[&'static CStr]) -> Vec<*const c_char> {
    let mut out: Vec<*const c_char> = Vec::new();
    // SAFETY: see above.
    unsafe {
        if !list.is_null() {
            out.extend((0..count as usize).map(|i| *list.add(i)));
        }
        for name in ours {
            if !out.iter().any(|&p| CStr::from_ptr(p) == *name) {
                out.push(name.as_ptr());
            }
        }
    }
    out
}

/// The vkCreateInstance the core calls through the negotiation's create_instance.
unsafe extern "C" fn create_instance_wrapper(_opaque: *mut c_void, info: *const VkInstanceCreateInfo) -> VkInstance {
    let Ok(gipa) = loader() else { return core::ptr::null_mut() };
    // SAFETY: `info` valid during the call (from the core); the function is the loader's.
    unsafe {
        let Some(create) = gipa(core::ptr::null_mut(), c"vkCreateInstance".as_ptr()) else {
            return core::ptr::null_mut();
        };
        let create: unsafe extern "system" fn(*const VkInstanceCreateInfo, *const c_void, *mut VkInstance) -> VkResult =
            core::mem::transmute(create);
        let names = merge_names((*info).extensions, (*info).extension_count, &INSTANCE_EXTENSIONS);
        let mut copy = core::ptr::read(info);
        copy.extension_count = names.len() as u32;
        copy.extensions = names.as_ptr();
        let mut instance = core::ptr::null_mut();
        if create(&copy, core::ptr::null(), &mut instance) != VK_SUCCESS {
            return core::ptr::null_mut();
        }
        instance
    }
}

/// The vkCreateDevice the core calls through create_device2: adds the swapchain.
/// `opaque` is the instance function table.
unsafe extern "C" fn create_device_wrapper(
    gpu: VkPhysicalDevice,
    opaque: *mut c_void,
    info: *const VkDeviceCreateInfo,
) -> VkDevice {
    // SAFETY: `opaque` is the &InstanceFns passed to create_device2; `info` from the core.
    unsafe {
        let f = &*(opaque as *const InstanceFns);
        let names = merge_names((*info).extensions, (*info).extension_count, &DEVICE_EXTENSIONS);
        let mut copy = *info;
        copy.extension_count = names.len() as u32;
        copy.extensions = names.as_ptr();
        let mut device = core::ptr::null_mut();
        if (f.create_device)(gpu, &copy, core::ptr::null(), &mut device) != VK_SUCCESS {
            return core::ptr::null_mut();
        }
        device
    }
}

/// Image the core passed in set_image (copied: its pointer is only valid
/// until video_refresh).
#[derive(Clone, Copy)]
struct Image {
    image: VkImage,
    layout: u32,
    range: VkImageSubresourceRange,
    src_family: u32,
}

/// What the core left for the next submit.
#[derive(Default)]
struct Pending {
    /// The last image from set_image (NULL = black screen). Kept for repeated frames.
    image: Option<Image>,
    /// Semaphores from set_image, waited on only once.
    semaphores: Vec<VkSemaphore>,
    /// set_command_buffers: submitted before ours, only once.
    commands: Vec<VkCommandBuffer>,
    /// set_signal_semaphore: signaled on the next submit.
    signal: Option<VkSemaphore>,
}

/// What the interface callbacks use (the `handle` points here).
struct Shared {
    dev: DeviceFns,
    device: VkDevice,
    queue: VkQueue,
    fences: [VkFence; SYNC],
    index: AtomicU32,
    /// Holds a fence's reset until the submit that will signal it: whoever
    /// waits (the core's wait_sync_index, from any thread) never gets the
    /// fence reset with no submit, which would never signal.
    fence_guard: Mutex<()>,
    /// Queue lock: true = someone is using it.
    queue_busy: Mutex<bool>,
    queue_free: Condvar,
    pending: Mutex<Pending>,
}

impl Shared {
    fn lock_queue(&self) {
        let mut busy = lock(&self.queue_busy);
        while *busy {
            busy = self.queue_free.wait(busy).unwrap_or_else(|e| e.into_inner());
        }
        *busy = true;
    }

    fn unlock_queue(&self) {
        *lock(&self.queue_busy) = false;
        self.queue_free.notify_one();
    }

    /// Waits for the GPU to finish the submit at index `i` (at most [TIMEOUT_NS]).
    fn wait_index(&self, i: usize) {
        let _guard = lock(&self.fence_guard);
        // SAFETY: fence of this device.
        let r = unsafe { (self.dev.wait_for_fences)(self.device, 1, &self.fences[i], 1, TIMEOUT_NS) };
        if r != VK_SUCCESS {
            vk_error(&format!("espera da fence {i}"), r);
        }
    }

    /// Queue and device idle (with the queue locked).
    fn idle(&self) {
        self.lock_queue();
        // SAFETY: device alive; the lock keeps submits out in between.
        unsafe { (self.dev.device_wait_idle)(self.device) };
        self.unlock_queue();
    }
}

/// # Safety
/// `h` is the interface's `handle`: a live `Shared`.
unsafe fn shared<'a>(h: *mut c_void) -> &'a Shared {
    // SAFETY: see above.
    unsafe { &*(h as *const Shared) }
}

unsafe extern "C" fn cb_set_image(
    h: *mut c_void,
    image: *const RetroVulkanImage,
    num_semaphores: u32,
    semaphores: *const VkSemaphore,
    src_queue_family: u32,
) {
    // SAFETY: our handle; the core's pointers valid during the call.
    unsafe {
        let s = shared(h);
        let mut p = lock(&s.pending);
        p.image = image.as_ref().map(|img| Image {
            image: img.create_info.image,
            layout: img.image_layout,
            range: img.create_info.subresource_range,
            src_family: src_queue_family,
        });
        p.semaphores.clear();
        if !semaphores.is_null() {
            p.semaphores.extend_from_slice(std::slice::from_raw_parts(semaphores, num_semaphores as usize));
        }
    }
}

unsafe extern "C" fn cb_get_sync_index(h: *mut c_void) -> u32 {
    // SAFETY: our handle.
    unsafe { shared(h) }.index.load(Acquire)
}

unsafe extern "C" fn cb_get_sync_index_mask(_h: *mut c_void) -> u32 {
    (1 << SYNC) - 1
}

unsafe extern "C" fn cb_set_command_buffers(h: *mut c_void, num: u32, cmd: *const VkCommandBuffer) {
    // SAFETY: our handle; `cmd` with `num` items.
    unsafe {
        if !cmd.is_null() {
            lock(&shared(h).pending).commands.extend_from_slice(std::slice::from_raw_parts(cmd, num as usize));
        }
    }
}

unsafe extern "C" fn cb_wait_sync_index(h: *mut c_void) {
    // SAFETY: our handle.
    let s = unsafe { shared(h) };
    s.wait_index(s.index.load(Acquire) as usize);
}

unsafe extern "C" fn cb_lock_queue(h: *mut c_void) {
    // SAFETY: our handle.
    unsafe { shared(h) }.lock_queue();
}

unsafe extern "C" fn cb_unlock_queue(h: *mut c_void) {
    // SAFETY: our handle.
    unsafe { shared(h) }.unlock_queue();
}

unsafe extern "C" fn cb_set_signal_semaphore(h: *mut c_void, semaphore: VkSemaphore) {
    // SAFETY: our handle.
    lock(&unsafe { shared(h) }.pending).signal = (semaphore != NULL_HANDLE).then_some(semaphore);
}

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
    cb: HwRenderCallback,
    negotiation: *const RetroNegotiationVulkan,
    inst: Box<InstanceFns>,
    instance: VkInstance,
    gpu: VkPhysicalDevice,
    family: u32,
    shared: Box<Shared>,
    iface: Box<RetroHwRenderInterfaceVulkan>,
    pool: VkCommandPool,
    cmds: [VkCommandBuffer; SYNC],
    acquired: [VkSemaphore; SYNC],
    swap: Option<Swap>,
}

impl VkHw {
    /// Creates instance and device (through the core's negotiation, if any),
    /// hands over the interface and calls the core's context_reset.
    pub fn new(cb: HwRenderCallback) -> Result<VkHw, String> {
        let gipa = loader()?;
        let negotiation = NEGOTIATION.load(Acquire) as *const RetroNegotiationVulkan;
        // SAFETY: the core's negotiation interface (its static) or NULL;
        // calls in libretro_vulkan.h order.
        unsafe {
            let neg = negotiation.as_ref();
            let version = neg.map_or(0, |n| n.interface_version);
            let default_app = VkApplicationInfo {
                s_type: STYPE_APPLICATION_INFO,
                p_next: core::ptr::null(),
                application_name: c"AnyConsole".as_ptr(),
                application_version: 1,
                engine_name: c"AnyConsole".as_ptr(),
                engine_version: 1,
                api_version: API_VERSION_1_1,
            };
            let app = neg
                .and_then(|n| n.get_application_info)
                .map(|f| f())
                .filter(|p| !p.is_null())
                .unwrap_or(&default_app as *const VkApplicationInfo);

            let instance = match neg.filter(|_| version >= 2).and_then(|n| n.create_instance) {
                Some(create) => create(gipa, app, create_instance_wrapper, core::ptr::null_mut()),
                None => {
                    let info = VkInstanceCreateInfo {
                        s_type: STYPE_INSTANCE_CREATE_INFO,
                        p_next: core::ptr::null(),
                        flags: 0,
                        application_info: app,
                        layer_count: 0,
                        layers: core::ptr::null(),
                        extension_count: 0,
                        extensions: core::ptr::null(),
                    };
                    create_instance_wrapper(core::ptr::null_mut(), &info)
                }
            };
            if instance.is_null() {
                return Err("vkCreateInstance falhou".into());
            }
            let inst = match InstanceFns::load(|name| gipa(instance, name.as_ptr())) {
                Ok(f) => Box::new(f),
                Err(e) => {
                    destroy_instance_raw(gipa, instance);
                    return Err(e);
                }
            };
            let fail = |e: String| {
                (inst.destroy_instance)(instance, core::ptr::null());
                e
            };

            let mut count = 1u32;
            let mut gpu: VkPhysicalDevice = core::ptr::null_mut();
            let r = (inst.enumerate_physical_devices)(instance, &mut count, &mut gpu);
            if (r != VK_SUCCESS && r != VK_INCOMPLETE) || gpu.is_null() {
                return Err(fail(format!("nenhuma GPU Vulkan ({r})")));
            }

            let mut ctx = RetroVulkanContext::default();
            let opaque = &*inst as *const InstanceFns as *mut c_void;
            let negotiated = match neg {
                Some(n) if version >= 2 && n.create_device2.is_some() => {
                    let create = n.create_device2.unwrap_unchecked();
                    if !create(&mut ctx, instance, gpu, NULL_HANDLE, gipa, create_device_wrapper, opaque) {
                        return Err(fail("o core recusou criar o device Vulkan (create_device2)".into()));
                    }
                    true
                }
                Some(n) if n.create_device.is_some() => {
                    let create = n.create_device.unwrap_unchecked();
                    let ext: Vec<*const c_char> = DEVICE_EXTENSIONS.iter().map(|e| e.as_ptr()).collect();
                    if !create(
                        &mut ctx,
                        instance,
                        gpu,
                        NULL_HANDLE,
                        gipa,
                        ext.as_ptr(),
                        ext.len() as u32,
                        core::ptr::null(),
                        0,
                        core::ptr::null(),
                    ) {
                        return Err(fail("o core recusou criar o device Vulkan (create_device)".into()));
                    }
                    true
                }
                _ => false,
            };
            if !negotiated {
                ctx = create_plain_device(&inst, gpu).map_err(fail)?;
            }
            if ctx.gpu.is_null() {
                ctx.gpu = gpu;
            }
            let device = ctx.device;
            let dev = match DeviceFns::load(|name| (inst.get_device_proc_addr)(device, name.as_ptr())) {
                Ok(d) => d,
                Err(e) => {
                    // Without the functions the device can't be destroyed: only the instance.
                    return Err(fail(e));
                }
            };
            if ctx.queue.is_null() {
                (dev.get_device_queue)(device, ctx.queue_family_index, 0, &mut ctx.queue);
            }

            let simple = |s_type, flags| VkSimpleCreateInfo { s_type, p_next: core::ptr::null(), flags };
            let mut fences = [NULL_HANDLE; SYNC];
            let mut acquired = [NULL_HANDLE; SYNC];
            for i in 0..SYNC {
                (dev.create_fence)(device, &simple(STYPE_FENCE_CREATE_INFO, FENCE_CREATE_SIGNALED), core::ptr::null(), &mut fences[i]);
                (dev.create_semaphore)(device, &simple(STYPE_SEMAPHORE_CREATE_INFO, 0), core::ptr::null(), &mut acquired[i]);
            }
            let pool_info = VkCommandPoolCreateInfo {
                s_type: STYPE_COMMAND_POOL_CREATE_INFO,
                p_next: core::ptr::null(),
                flags: COMMAND_POOL_RESET_COMMAND_BUFFER,
                queue_family_index: ctx.queue_family_index,
            };
            let mut pool = NULL_HANDLE;
            (dev.create_command_pool)(device, &pool_info, core::ptr::null(), &mut pool);
            let alloc = VkCommandBufferAllocateInfo {
                s_type: STYPE_COMMAND_BUFFER_ALLOCATE_INFO,
                p_next: core::ptr::null(),
                command_pool: pool,
                level: COMMAND_BUFFER_LEVEL_PRIMARY,
                command_buffer_count: SYNC as u32,
            };
            let mut cmds = [core::ptr::null_mut(); SYNC];
            (dev.allocate_command_buffers)(device, &alloc, cmds.as_mut_ptr());

            log(
                LOG_INFO,
                &format!(
                    "Vulkan: {} | negociação v{version}{} | fila {}",
                    device_name(&inst, ctx.gpu),
                    if negotiated { "" } else { " (device nosso)" },
                    ctx.queue_family_index
                ),
            );

            let shared = Box::new(Shared {
                dev,
                device,
                queue: ctx.queue,
                fences,
                index: AtomicU32::new(0),
                fence_guard: Mutex::new(()),
                queue_busy: Mutex::new(false),
                queue_free: Condvar::new(),
                pending: Mutex::new(Pending::default()),
            });
            let iface = Box::new(RetroHwRenderInterfaceVulkan {
                interface_type: HW_RENDER_INTERFACE_VULKAN,
                interface_version: HW_RENDER_INTERFACE_VULKAN_VERSION,
                handle: &*shared as *const Shared as *mut c_void,
                instance,
                gpu: ctx.gpu,
                device,
                get_device_proc_addr: inst.get_device_proc_addr,
                get_instance_proc_addr: gipa,
                queue: ctx.queue,
                queue_index: ctx.queue_family_index,
                set_image: cb_set_image,
                get_sync_index: cb_get_sync_index,
                get_sync_index_mask: cb_get_sync_index_mask,
                set_command_buffers: cb_set_command_buffers,
                wait_sync_index: cb_wait_sync_index,
                lock_queue: cb_lock_queue,
                unlock_queue: cb_unlock_queue,
                set_signal_semaphore: cb_set_signal_semaphore,
            });
            INTERFACE.store(&*iface as *const _ as *mut _, Release);
            let hw = VkHw {
                cb,
                negotiation,
                inst,
                instance,
                gpu: ctx.gpu,
                family: ctx.queue_family_index,
                shared,
                iface,
                pool,
                cmds,
                acquired,
                swap: None,
            };
            if let Some(reset) = cb.context_reset {
                reset();
            }
            Ok(hw)
        }
    }

    /// Drops the swapchain and the surface (Surface went away or changed).
    pub fn drop_window(&mut self) {
        let Some(sw) = self.swap.take() else { return };
        self.shared.idle();
        // SAFETY: objects created in `ensure_swapchain`, not in use on the GPU (idle).
        unsafe {
            let (dev, device) = (&self.shared.dev, self.shared.device);
            for &s in &sw.done {
                (dev.destroy_semaphore)(device, s, core::ptr::null());
            }
            (dev.destroy_swapchain)(device, sw.swapchain, core::ptr::null());
            (self.inst.destroy_surface)(self.instance, sw.surface, core::ptr::null());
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
                if ERRORS.fetch_add(1, Relaxed) < 30 {
                    log(LOG_ERROR, &format!("swapchain Vulkan: {e}"));
                }
                false
            }
        }
    }

    fn create_swapchain(&mut self, native: *mut ANativeWindow, capture: bool, w: u32, h: u32) -> Result<(), String> {
        let (inst, dev, device) = (&self.inst, &self.shared.dev, self.shared.device);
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
                    let r = (inst.create_android_surface)(self.instance, &info, core::ptr::null(), &mut surface);
                    if r != VK_SUCCESS {
                        return Err(format!("vkCreateAndroidSurfaceKHR {r}"));
                    }
                    surface
                }
            };
            let mut supported = 0;
            (inst.get_surface_support)(self.gpu, self.family, surface, &mut supported);
            if supported == 0 {
                log(LOG_WARN, "Vulkan: a fila do core não diz que apresenta nesta superfície; tentando assim mesmo");
            }
            let mut caps = VkSurfaceCapabilitiesKHR::default();
            (inst.get_surface_capabilities)(self.gpu, surface, &mut caps);
            let mut n = 0u32;
            (inst.get_surface_formats)(self.gpu, surface, &mut n, core::ptr::null_mut());
            let mut formats = vec![VkSurfaceFormatKHR::default(); n as usize];
            (inst.get_surface_formats)(self.gpu, surface, &mut n, formats.as_mut_ptr());
            formats.truncate(n as usize);
            let format = [FORMAT_R8G8B8A8_UNORM, FORMAT_B8G8R8A8_UNORM]
                .iter()
                .find_map(|&f| formats.iter().find(|s| s.format == f))
                .or(formats.first())
                .copied()
                .ok_or("superfície sem formatos")?;
            let mut n = 0u32;
            (inst.get_surface_present_modes)(self.gpu, surface, &mut n, core::ptr::null_mut());
            let mut modes = vec![0u32; n as usize];
            (inst.get_surface_present_modes)(self.gpu, surface, &mut n, modes.as_mut_ptr());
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
                return Err("a swapchain não aceita cópia (TRANSFER_DST)".into());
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
            let r = (dev.create_swapchain)(device, &info, core::ptr::null(), &mut swapchain);
            // The old one (if any) goes away either way.
            if let Some(sw) = self.swap.take() {
                self.shared.idle();
                for &s in &sw.done {
                    (dev.destroy_semaphore)(device, s, core::ptr::null());
                }
                (dev.destroy_swapchain)(device, sw.swapchain, core::ptr::null());
            }
            if r != VK_SUCCESS {
                (inst.destroy_surface)(self.instance, surface, core::ptr::null());
                return Err(format!("vkCreateSwapchainKHR {r}"));
            }
            let mut n = 0u32;
            (dev.get_swapchain_images)(device, swapchain, &mut n, core::ptr::null_mut());
            let mut list = vec![NULL_HANDLE; n as usize];
            (dev.get_swapchain_images)(device, swapchain, &mut n, list.as_mut_ptr());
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
                    "Vulkan: swapchain {}x{} formato {} modo {} com {} imagens{}",
                    extent.width,
                    extent.height,
                    format.format,
                    if present_mode == PRESENT_MODE_MAILBOX { "mailbox" } else { "fifo" },
                    list.len(),
                    if capture { " (captura)" } else { "" }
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
        let s = &*self.shared;
        let (dev, device) = (&s.dev, s.device);
        let i = s.index.load(Acquire) as usize;
        let Some(sw) = self.swap.as_mut() else { return false };
        // SAFETY: objects of our device; the queue is only used with the lock.
        unsafe {
            s.wait_index(i);
            let mut img = 0u32;
            let r = (dev.acquire_next_image)(device, sw.swapchain, TIMEOUT_NS, self.acquired[i], NULL_HANDLE, &mut img);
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
            let cmd = self.cmds[i];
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
                let foreign = src.src_family != QUEUE_FAMILY_IGNORED && src.src_family != self.family;
                let mut range = src.range;
                range.level_count = 1;
                range.layer_count = 1;
                let mut take = barrier(src.image, src.layout, src_layout, ACCESS_MEMORY_WRITE, ACCESS_TRANSFER_READ);
                take.subresource_range = range;
                if foreign {
                    take.src_queue_family_index = src.src_family;
                    take.dst_queue_family_index = self.family;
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
                    give.src_queue_family_index = self.family;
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
            let shown = (dev.queue_present)(s.queue, &present);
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

    /// No screen: submits only the commands and semaphores the core left, with
    /// the index's fence, and advances the index as in a normal frame.
    fn submit_core_only(&mut self) {
        let s = &*self.shared;
        let mut p = lock(&s.pending);
        if p.commands.is_empty() && p.signal.is_none() {
            p.semaphores.clear();
            return;
        }
        let i = s.index.load(Acquire) as usize;
        let cmds = std::mem::take(&mut p.commands);
        let signals: Vec<VkSemaphore> = p.signal.take().into_iter().collect();
        p.semaphores.clear();
        drop(p);
        // SAFETY: objects of our device; queue locked for the submit.
        unsafe {
            s.wait_index(i);
            let _guard = lock(&s.fence_guard);
            (s.dev.reset_fences)(s.device, 1, &s.fences[i]);
            let submit = VkSubmitInfo {
                s_type: STYPE_SUBMIT_INFO,
                p_next: core::ptr::null(),
                wait_semaphore_count: 0,
                wait_semaphores: core::ptr::null(),
                wait_dst_stage_mask: core::ptr::null(),
                command_buffer_count: cmds.len() as u32,
                command_buffers: cmds.as_ptr(),
                signal_semaphore_count: signals.len() as u32,
                signal_semaphores: signals.as_ptr(),
            };
            s.lock_queue();
            let r = (s.dev.queue_submit)(s.queue, 1, &submit, s.fences[i]);
            s.unlock_queue();
            if r != VK_SUCCESS {
                vk_error("vkQueueSubmit (só do core)", r);
            }
        }
        s.index.store(((i + 1) % SYNC) as u32, Release);
    }

    /// Calls the core's context_destroy. Before retro_unload_game.
    pub fn context_destroy(&self) {
        if let Some(destroy) = self.cb.context_destroy {
            // SAFETY: the core's callback, with the device alive.
            unsafe { destroy() };
        }
    }

    /// End of the session: destroys everything, including the device the core created.
    pub fn destroy(mut self) {
        self.drop_window();
        self.shared.idle();
        INTERFACE.store(core::ptr::null_mut(), Release);
        let (dev, device) = (&self.shared.dev, self.shared.device);
        // SAFETY: GPU idle; objects created in `new`.
        unsafe {
            (dev.destroy_command_pool)(device, self.pool, core::ptr::null());
            for i in 0..SYNC {
                (dev.destroy_fence)(device, self.shared.fences[i], core::ptr::null());
                (dev.destroy_semaphore)(device, self.acquired[i], core::ptr::null());
            }
            if let Some(destroy) = self.negotiation.as_ref().and_then(|n| n.destroy_device) {
                destroy();
            }
            (dev.destroy_device)(device, core::ptr::null());
            (self.inst.destroy_instance)(self.instance, core::ptr::null());
        }
        let _ = &self.iface;
    }
}

/// Device without negotiation: the first family with graphics, one queue, the swapchain.
///
/// # Safety
/// `gpu` from the instance of `inst`.
unsafe fn create_plain_device(inst: &InstanceFns, gpu: VkPhysicalDevice) -> Result<RetroVulkanContext, String> {
    // SAFETY: queries and creation in spec order.
    unsafe {
        let mut n = 0u32;
        (inst.get_queue_family_properties)(gpu, &mut n, core::ptr::null_mut());
        let mut families = vec![VkQueueFamilyProperties::default(); n as usize];
        (inst.get_queue_family_properties)(gpu, &mut n, families.as_mut_ptr());
        let family = families
            .iter()
            .position(|f| f.queue_flags & QUEUE_GRAPHICS != 0)
            .ok_or("GPU sem fila de gráficos")? as u32;
        let priority = 1.0f32;
        let queue = VkDeviceQueueCreateInfo {
            s_type: STYPE_DEVICE_QUEUE_CREATE_INFO,
            p_next: core::ptr::null(),
            flags: 0,
            queue_family_index: family,
            queue_count: 1,
            priorities: &priority,
        };
        let ext: Vec<*const c_char> = DEVICE_EXTENSIONS.iter().map(|e| e.as_ptr()).collect();
        let info = VkDeviceCreateInfo {
            s_type: STYPE_DEVICE_CREATE_INFO,
            p_next: core::ptr::null(),
            flags: 0,
            queue_create_info_count: 1,
            queue_create_infos: &queue,
            layer_count: 0,
            layers: core::ptr::null(),
            extension_count: ext.len() as u32,
            extensions: ext.as_ptr(),
            enabled_features: core::ptr::null(),
        };
        let mut device = core::ptr::null_mut();
        let r = (inst.create_device)(gpu, &info, core::ptr::null(), &mut device);
        if r != VK_SUCCESS {
            return Err(format!("vkCreateDevice {r}"));
        }
        Ok(RetroVulkanContext { gpu, device, queue_family_index: family, ..Default::default() })
    }
}

/// vkDestroyInstance without the table (when it didn't load).
///
/// # Safety
/// `instance` created by this loader.
unsafe fn destroy_instance_raw(gipa: PFN_vkGetInstanceProcAddr, instance: VkInstance) {
    // SAFETY: see above.
    unsafe {
        if let Some(f) = gipa(instance, c"vkDestroyInstance".as_ptr()) {
            let f: unsafe extern "system" fn(VkInstance, *const c_void) = core::mem::transmute(f);
            f(instance, core::ptr::null());
        }
    }
}
