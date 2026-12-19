// SPDX-License-Identifier: MPL-2.0
//! The platform-neutral half of Vulkan hardware rendering (libretro_vulkan.h).
//!
//! The core asks for Vulkan with SET_HW_RENDER and usually sends the
//! negotiation interface along (SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE):
//! the core creates the instance and the device, with the extensions and
//! features it wants, through our wrappers, which add what the platform needs
//! (the surface and the swapchain on Android, nothing on the desktop).
//!
//! Each frame, the core draws into one of its images, passes it with
//! `set_image` and calls video_refresh with RETRO_HW_FRAME_BUFFER_VALID. What
//! happens to the image is the platform's: `hwvk.rs` blits it to the window's
//! swapchain (Android), `vkread.rs` copies it into memory (desktop). There is
//! a single queue and the core submits to it too, even from other threads:
//! every vkQueueSubmit goes through the lock the interface hands to the core
//! (`lock_queue`).
//!
//! Synchronization: SYNC frames in flight, each with a fence. The current
//! frame index is the core's `get_sync_index`; `wait_sync_index` waits on its
//! fence, which is the one from the submit SYNC frames back. That is what tells
//! the core when it may reuse the image it passed at that index.

use core::ffi::{CStr, c_char, c_void};
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering::*};
use std::sync::{Condvar, Mutex, OnceLock};

use crate::retro::HwRenderCallback;
use crate::vk::*;

/// Frames in flight (bits of get_sync_index_mask). Two: the core keeps one
/// image per index, and more frames would only add latency.
pub(crate) const SYNC: usize = 2;

/// Negotiation the core sent in retro_load_game (its static pointer).
static NEGOTIATION: AtomicPtr<RetroNegotiationVulkan> = AtomicPtr::new(core::ptr::null_mut());
/// Interface handed to the core in GET_HW_RENDER_INTERFACE; null with no Vulkan session.
static INTERFACE: AtomicPtr<RetroHwRenderInterfaceVulkan> = AtomicPtr::new(core::ptr::null_mut());
/// Vulkan errors already logged (capped, so the log doesn't drown the core's).
static ERRORS: AtomicU32 = AtomicU32::new(0);

/// Longest wait for a fence or swapchain image. Past that, something is stuck
/// (lost GPU, abandoned window): log and move on instead of freezing.
pub(crate) const TIMEOUT_NS: u64 = 2_000_000_000;

/// What the adapter adds to the core's instance and device.
#[cfg(target_os = "android")]
const INSTANCE_EXTENSIONS: &[&CStr] = &[c"VK_KHR_surface", c"VK_KHR_android_surface"];
#[cfg(target_os = "android")]
const DEVICE_EXTENSIONS: &[&CStr] = &[c"VK_KHR_swapchain"];
/// The desktop reads the image back: no window, no extensions of ours.
#[cfg(not(target_os = "android"))]
const INSTANCE_EXTENSIONS: &[&CStr] = &[];
#[cfg(not(target_os = "android"))]
const DEVICE_EXTENSIONS: &[&CStr] = &[];

pub(crate) fn log_info(msg: &str) {
    #[cfg(target_os = "android")]
    crate::android::log(crate::android::LOG_INFO, msg);
    #[cfg(not(target_os = "android"))]
    crate::env::log(crate::env::Level::Info, msg);
}

pub(crate) fn log_warn(msg: &str) {
    #[cfg(target_os = "android")]
    crate::android::log(crate::android::LOG_WARN, msg);
    #[cfg(not(target_os = "android"))]
    crate::env::log(crate::env::Level::Warn, msg);
}

/// Logs an error, up to 30 times per process.
pub(crate) fn log_error(msg: &str) {
    if ERRORS.fetch_add(1, Relaxed) < 30 {
        #[cfg(target_os = "android")]
        crate::android::log(crate::android::LOG_ERROR, msg);
        #[cfg(not(target_os = "android"))]
        crate::env::log(crate::env::Level::Error, msg);
    }
}

/// Logs a bad Vulkan result (capped as [`log_error`]).
pub(crate) fn vk_error(what: &str, r: VkResult) {
    log_error(&format!("Vulkan: {what} returned {r}"));
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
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

/// vkGetInstanceProcAddr from the system's loader (opened once per process).
fn loader() -> Result<PFN_vkGetInstanceProcAddr, String> {
    static GIPA: OnceLock<usize> = OnceLock::new();
    let p = *GIPA.get_or_init(open_loader);
    if p == 0 {
        return Err(format!("{LOADER} without vkGetInstanceProcAddr (no Vulkan driver?)"));
    }
    // SAFETY: symbol from the Vulkan loader, with this signature.
    Ok(unsafe { core::mem::transmute::<usize, PFN_vkGetInstanceProcAddr>(p) })
}

#[cfg(target_os = "android")]
const LOADER: &str = "libvulkan.so";
#[cfg(windows)]
const LOADER: &str = "vulkan-1.dll";
#[cfg(not(any(target_os = "android", windows)))]
const LOADER: &str = "libvulkan.so.1";

#[cfg(target_os = "android")]
fn open_loader() -> usize {
    use crate::android::{RTLD_NOW, dlopen, dlsym};
    // SAFETY: zero-terminated names; the library stays open forever.
    unsafe {
        let lib = dlopen(c"libvulkan.so".as_ptr(), RTLD_NOW);
        if lib.is_null() { 0 } else { dlsym(lib, c"vkGetInstanceProcAddr".as_ptr()) as usize }
    }
}

#[cfg(windows)]
fn open_loader() -> usize {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryA(name: *const c_char) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    // SAFETY: zero-terminated names; the DLL stays loaded forever.
    unsafe {
        let lib = LoadLibraryA(c"vulkan-1.dll".as_ptr());
        if lib.is_null() { 0 } else { GetProcAddress(lib, c"vkGetInstanceProcAddr".as_ptr()) as usize }
    }
}

#[cfg(not(any(target_os = "android", windows)))]
fn open_loader() -> usize {
    0
}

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
        let names = merge_names((*info).extensions, (*info).extension_count, INSTANCE_EXTENSIONS);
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

/// The vkCreateDevice the core calls through create_device2: adds ours.
/// `opaque` is the instance function table.
unsafe extern "C" fn create_device_wrapper(
    gpu: VkPhysicalDevice,
    opaque: *mut c_void,
    info: *const VkDeviceCreateInfo,
) -> VkDevice {
    // SAFETY: `opaque` is the &InstanceFns passed to create_device2; `info` from the core.
    unsafe {
        let f = &*(opaque as *const InstanceFns);
        let names = merge_names((*info).extensions, (*info).extension_count, DEVICE_EXTENSIONS);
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
pub(crate) struct Image {
    pub image: VkImage,
    pub layout: u32,
    pub format: u32,
    pub range: VkImageSubresourceRange,
    pub src_family: u32,
}

/// What the core left for the next submit.
#[derive(Default)]
pub(crate) struct Pending {
    /// The last image from set_image (NULL = black screen). Kept for repeated frames.
    pub image: Option<Image>,
    /// Semaphores from set_image, waited on only once.
    pub semaphores: Vec<VkSemaphore>,
    /// set_command_buffers: submitted before ours, only once.
    pub commands: Vec<VkCommandBuffer>,
    /// set_signal_semaphore: signaled on the next submit.
    pub signal: Option<VkSemaphore>,
}

/// What the interface callbacks use (the `handle` points here).
pub(crate) struct Shared {
    pub dev: DeviceFns,
    pub device: VkDevice,
    pub queue: VkQueue,
    pub fences: [VkFence; SYNC],
    pub index: AtomicU32,
    /// Holds a fence's reset until the submit that will signal it: whoever
    /// waits (the core's wait_sync_index, from any thread) never gets the
    /// fence reset with no submit, which would never signal.
    pub fence_guard: Mutex<()>,
    /// Queue lock: true = someone is using it.
    queue_busy: Mutex<bool>,
    queue_free: Condvar,
    pub pending: Mutex<Pending>,
}

impl Shared {
    pub fn lock_queue(&self) {
        let mut busy = lock(&self.queue_busy);
        while *busy {
            busy = self.queue_free.wait(busy).unwrap_or_else(|e| e.into_inner());
        }
        *busy = true;
    }

    pub fn unlock_queue(&self) {
        *lock(&self.queue_busy) = false;
        self.queue_free.notify_one();
    }

    /// Waits for the GPU to finish the submit at index `i` (at most [TIMEOUT_NS]).
    pub fn wait_index(&self, i: usize) {
        let _guard = lock(&self.fence_guard);
        // SAFETY: fence of this device.
        let r = unsafe { (self.dev.wait_for_fences)(self.device, 1, &self.fences[i], 1, TIMEOUT_NS) };
        if r != VK_SUCCESS {
            vk_error(&format!("wait for fence {i}"), r);
        }
    }

    /// Queue and device idle (with the queue locked).
    pub fn idle(&self) {
        self.lock_queue();
        // SAFETY: device alive; the lock keeps submits out in between.
        unsafe { (self.dev.device_wait_idle)(self.device) };
        self.unlock_queue();
    }

    /// Resets fence `i` and submits `submit` with it, with the queue locked.
    /// `after` runs while the queue is still locked (Android presents there).
    ///
    /// # Safety
    /// `submit` points to live arrays of this device's objects.
    pub unsafe fn submit(&self, i: usize, submit: &VkSubmitInfo, after: impl FnOnce()) -> VkResult {
        let guard = lock(&self.fence_guard);
        // SAFETY: see above.
        unsafe {
            (self.dev.reset_fences)(self.device, 1, &self.fences[i]);
            self.lock_queue();
            let r = (self.dev.queue_submit)(self.queue, 1, submit, self.fences[i]);
            drop(guard);
            after();
            self.unlock_queue();
            r
        }
    }

    /// Moves on to the next sync index.
    pub fn advance(&self, i: usize) {
        self.index.store(((i + 1) % SYNC) as u32, Release);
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
            format: img.create_info.format,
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

/// Instance, device, queue and the interface handed to the core. Lives on the
/// emulation thread.
pub(crate) struct VkCtx {
    pub cb: HwRenderCallback,
    negotiation: *const RetroNegotiationVulkan,
    /// The loader's vkGetInstanceProcAddr (Android loads its surface functions with it).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub gipa: PFN_vkGetInstanceProcAddr,
    pub inst: Box<InstanceFns>,
    pub instance: VkInstance,
    pub gpu: VkPhysicalDevice,
    pub family: u32,
    pub shared: Box<Shared>,
    iface: Box<RetroHwRenderInterfaceVulkan>,
    pub pool: VkCommandPool,
    /// One command buffer of ours per sync index.
    pub cmds: [VkCommandBuffer; SYNC],
}

impl VkCtx {
    /// Creates instance and device (through the core's negotiation, if any)
    /// and publishes the interface. The core's context_reset comes after,
    /// with [`VkCtx::reset`], once the platform's part is ready too.
    pub fn new(cb: HwRenderCallback) -> Result<VkCtx, String> {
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
                return Err("vkCreateInstance failed".into());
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
                return Err(fail(format!("no Vulkan GPU ({r})")));
            }

            // Before the core's create_device: if it crashes in there, the log says how far it got.
            log_info(&format!(
                "Vulkan: negotiation v{version} (create_instance {}, create_device2 {}, create_device {})",
                neg.is_some_and(|n| version >= 2 && n.create_instance.is_some()),
                neg.is_some_and(|n| version >= 2 && n.create_device2.is_some()),
                neg.is_some_and(|n| n.create_device.is_some())
            ));
            let mut ctx = RetroVulkanContext::default();
            let opaque = &*inst as *const InstanceFns as *mut c_void;
            let negotiated = match neg {
                Some(n) if version >= 2 && n.create_device2.is_some() => {
                    let create = n.create_device2.unwrap_unchecked();
                    if !create(&mut ctx, instance, gpu, NULL_HANDLE, gipa, create_device_wrapper, opaque) {
                        return Err(fail("the core refused to create the Vulkan device (create_device2)".into()));
                    }
                    true
                }
                Some(n) if n.create_device.is_some() => {
                    let create = n.create_device.unwrap_unchecked();
                    let ext: Vec<*const c_char> = DEVICE_EXTENSIONS.iter().map(|e| e.as_ptr()).collect();
                    // RetroArch always passes a VkPhysicalDeviceFeatures (55 VkBool32,
                    // all off), and cores read it without checking for NULL
                    // (paraLLEl-RDP's Granite copies it straight away).
                    let features = [0u32; 64];
                    if !create(
                        &mut ctx,
                        instance,
                        gpu,
                        NULL_HANDLE,
                        gipa,
                        if ext.is_empty() { core::ptr::null() } else { ext.as_ptr() },
                        ext.len() as u32,
                        core::ptr::null(),
                        0,
                        features.as_ptr().cast(),
                    ) {
                        return Err(fail("the core refused to create the Vulkan device (create_device)".into()));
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
            // Without the functions the device can't be destroyed: only the instance.
            let dev = DeviceFns::load(|name| (inst.get_device_proc_addr)(device, name.as_ptr())).map_err(fail)?;
            if ctx.queue.is_null() {
                (dev.get_device_queue)(device, ctx.queue_family_index, 0, &mut ctx.queue);
            }

            let simple = |s_type, flags| VkSimpleCreateInfo { s_type, p_next: core::ptr::null(), flags };
            let mut fences = [NULL_HANDLE; SYNC];
            for fence in &mut fences {
                (dev.create_fence)(device, &simple(STYPE_FENCE_CREATE_INFO, FENCE_CREATE_SIGNALED), core::ptr::null(), fence);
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

            log_info(&format!(
                "Vulkan: {} | negotiation v{version}{} | queue {}",
                device_name(&inst, ctx.gpu),
                if negotiated { "" } else { " (our device)" },
                ctx.queue_family_index
            ));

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
            Ok(VkCtx {
                cb,
                negotiation,
                gipa,
                inst,
                instance,
                gpu: ctx.gpu,
                family: ctx.queue_family_index,
                shared,
                iface,
                pool,
                cmds,
            })
        }
    }

    /// Calls the core's context_reset (the interface is already published).
    pub fn reset(&self) {
        if let Some(reset) = self.cb.context_reset {
            // SAFETY: the core's callback, with the device alive.
            unsafe { reset() };
        }
    }

    /// No frame of ours to submit: submits only the commands and semaphores the
    /// core left, with the index's fence, and advances the index as in a normal frame.
    pub fn submit_core_only(&self) {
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
        s.wait_index(i);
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
        // SAFETY: arrays alive during the call; objects of our device.
        let r = unsafe { s.submit(i, &submit, || {}) };
        if r != VK_SUCCESS {
            vk_error("vkQueueSubmit (core only)", r);
        }
        s.advance(i);
    }

    /// Calls the core's context_destroy. Before retro_unload_game.
    pub fn context_destroy(&self) {
        if let Some(destroy) = self.cb.context_destroy {
            // SAFETY: the core's callback, with the device alive.
            unsafe { destroy() };
        }
    }

    /// End of the session: destroys everything, including the device the core
    /// created. The platform's objects must be gone already (GPU idle).
    pub fn destroy(self) {
        self.shared.idle();
        INTERFACE.store(core::ptr::null_mut(), Release);
        let (dev, device) = (&self.shared.dev, self.shared.device);
        // SAFETY: GPU idle; objects created in `new`.
        unsafe {
            (dev.destroy_command_pool)(device, self.pool, core::ptr::null());
            for &fence in &self.shared.fences {
                (dev.destroy_fence)(device, fence, core::ptr::null());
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

/// Device without negotiation: the first family with graphics, one queue, our extensions.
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
            .ok_or("GPU without a graphics queue")? as u32;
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
            extensions: if ext.is_empty() { core::ptr::null() } else { ext.as_ptr() },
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
