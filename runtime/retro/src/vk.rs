// SPDX-License-Identifier: MPL-2.0
//! The slice of Vulkan (and of libretro_vulkan.h) that Vulkan hardware
//! rendering uses (`vkctx.rs`, plus `hwvk.rs` on Android and `vkread.rs` on
//! the desktop).
//!
//! Nothing is linked: the loader (libvulkan.so, vulkan-1.dll) is opened at run
//! time and the functions come from vkGetInstanceProcAddr / vkGetDeviceProcAddr,
//! as in the cores. The tables are split by what must exist: the surface and
//! swapchain ones only where the adapter presents (Android).

#![allow(non_camel_case_types, non_snake_case, dead_code, clippy::upper_case_acronyms)]

use core::ffi::{CStr, c_char, c_void};

#[cfg(target_os = "android")]
use crate::android::ANativeWindow;

// ---- Handles ----

/// Dispatchable handles (opaque pointers).
pub type VkInstance = *mut c_void;
pub type VkPhysicalDevice = *mut c_void;
pub type VkDevice = *mut c_void;
pub type VkQueue = *mut c_void;
pub type VkCommandBuffer = *mut c_void;
/// Non-dispatchable handles: 64 bits on every platform.
pub type VkSurfaceKHR = u64;
pub type VkSwapchainKHR = u64;
pub type VkImage = u64;
pub type VkImageView = u64;
pub type VkSemaphore = u64;
pub type VkFence = u64;
pub type VkCommandPool = u64;
pub type VkBuffer = u64;
pub type VkDeviceMemory = u64;
pub const NULL_HANDLE: u64 = 0;

pub type VkResult = i32;
pub type VkFlags = u32;
pub type VkBool32 = u32;

pub type PFN_vkVoidFunction = Option<unsafe extern "system" fn()>;
pub type PFN_vkGetInstanceProcAddr = unsafe extern "system" fn(VkInstance, *const c_char) -> PFN_vkVoidFunction;
pub type PFN_vkGetDeviceProcAddr = unsafe extern "system" fn(VkDevice, *const c_char) -> PFN_vkVoidFunction;

// ---- Constants ----

pub const VK_SUCCESS: VkResult = 0;
pub const VK_NOT_READY: VkResult = 1;
pub const VK_TIMEOUT: VkResult = 2;
pub const VK_INCOMPLETE: VkResult = 5;
pub const VK_SUBOPTIMAL_KHR: VkResult = 1000001003;
pub const VK_ERROR_OUT_OF_DATE_KHR: VkResult = -1000001004;

pub const API_VERSION_1_1: u32 = (1 << 22) | (1 << 12);

pub const STYPE_APPLICATION_INFO: u32 = 0;
pub const STYPE_INSTANCE_CREATE_INFO: u32 = 1;
pub const STYPE_DEVICE_QUEUE_CREATE_INFO: u32 = 2;
pub const STYPE_DEVICE_CREATE_INFO: u32 = 3;
pub const STYPE_SUBMIT_INFO: u32 = 4;
pub const STYPE_FENCE_CREATE_INFO: u32 = 8;
pub const STYPE_SEMAPHORE_CREATE_INFO: u32 = 9;
pub const STYPE_COMMAND_POOL_CREATE_INFO: u32 = 39;
pub const STYPE_COMMAND_BUFFER_ALLOCATE_INFO: u32 = 40;
pub const STYPE_COMMAND_BUFFER_BEGIN_INFO: u32 = 42;
pub const STYPE_IMAGE_MEMORY_BARRIER: u32 = 45;
pub const STYPE_MEMORY_BARRIER: u32 = 46;
pub const STYPE_BUFFER_CREATE_INFO: u32 = 12;
pub const STYPE_MEMORY_ALLOCATE_INFO: u32 = 5;

pub const BUFFER_USAGE_TRANSFER_DST: VkFlags = 0x2;
pub const MEMORY_PROPERTY_HOST_VISIBLE: VkFlags = 0x2;
pub const MEMORY_PROPERTY_HOST_COHERENT: VkFlags = 0x4;
pub const MEMORY_PROPERTY_HOST_CACHED: VkFlags = 0x8;
pub const ACCESS_HOST_READ: VkFlags = 0x2000;
pub const STAGE_HOST: VkFlags = 0x4000;
pub const WHOLE_SIZE: u64 = !0;
pub const STYPE_SWAPCHAIN_CREATE_INFO_KHR: u32 = 1000001000;
pub const STYPE_PRESENT_INFO_KHR: u32 = 1000001001;
pub const STYPE_ANDROID_SURFACE_CREATE_INFO_KHR: u32 = 1000008000;

pub const FORMAT_R8G8B8A8_UNORM: u32 = 37;
pub const FORMAT_B8G8R8A8_UNORM: u32 = 44;
pub const COLOR_SPACE_SRGB_NONLINEAR_KHR: u32 = 0;

pub const IMAGE_USAGE_TRANSFER_DST: VkFlags = 0x2;
pub const IMAGE_USAGE_COLOR_ATTACHMENT: VkFlags = 0x10;
pub const SHARING_MODE_EXCLUSIVE: u32 = 0;
pub const COMPOSITE_ALPHA_OPAQUE: VkFlags = 0x1;
pub const COMPOSITE_ALPHA_INHERIT: VkFlags = 0x8;
pub const SURFACE_TRANSFORM_IDENTITY: VkFlags = 0x1;
pub const PRESENT_MODE_IMMEDIATE: u32 = 0;
pub const PRESENT_MODE_MAILBOX: u32 = 1;
pub const PRESENT_MODE_FIFO: u32 = 2;

pub const IMAGE_LAYOUT_UNDEFINED: u32 = 0;
pub const IMAGE_LAYOUT_GENERAL: u32 = 1;
pub const IMAGE_LAYOUT_SHADER_READ_ONLY: u32 = 5;
pub const IMAGE_LAYOUT_TRANSFER_SRC: u32 = 6;
pub const IMAGE_LAYOUT_TRANSFER_DST: u32 = 7;
pub const IMAGE_LAYOUT_PRESENT_SRC_KHR: u32 = 1000001002;

pub const ACCESS_TRANSFER_READ: VkFlags = 0x800;
pub const ACCESS_TRANSFER_WRITE: VkFlags = 0x1000;
pub const ACCESS_MEMORY_READ: VkFlags = 0x8000;
pub const ACCESS_MEMORY_WRITE: VkFlags = 0x10000;

pub const STAGE_TOP_OF_PIPE: VkFlags = 0x1;
pub const STAGE_TRANSFER: VkFlags = 0x1000;
pub const STAGE_BOTTOM_OF_PIPE: VkFlags = 0x2000;
pub const STAGE_ALL_COMMANDS: VkFlags = 0x10000;

pub const ASPECT_COLOR: VkFlags = 0x1;
pub const FILTER_NEAREST: u32 = 0;
pub const FILTER_LINEAR: u32 = 1;
pub const QUEUE_GRAPHICS: VkFlags = 0x1;
pub const QUEUE_FAMILY_IGNORED: u32 = !0;
pub const COMMAND_POOL_RESET_COMMAND_BUFFER: VkFlags = 0x2;
pub const COMMAND_BUFFER_LEVEL_PRIMARY: u32 = 0;
pub const COMMAND_BUFFER_ONE_TIME_SUBMIT: VkFlags = 0x1;
pub const FENCE_CREATE_SIGNALED: VkFlags = 0x1;

// ---- Structures ----

#[repr(C)]
pub struct VkApplicationInfo {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub application_name: *const c_char,
    pub application_version: u32,
    pub engine_name: *const c_char,
    pub engine_version: u32,
    pub api_version: u32,
}

#[repr(C)]
pub struct VkInstanceCreateInfo {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub flags: VkFlags,
    pub application_info: *const VkApplicationInfo,
    pub layer_count: u32,
    pub layers: *const *const c_char,
    pub extension_count: u32,
    pub extensions: *const *const c_char,
}

#[repr(C)]
pub struct VkDeviceQueueCreateInfo {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub flags: VkFlags,
    pub queue_family_index: u32,
    pub queue_count: u32,
    pub priorities: *const f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct VkDeviceCreateInfo {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub flags: VkFlags,
    pub queue_create_info_count: u32,
    pub queue_create_infos: *const VkDeviceQueueCreateInfo,
    pub layer_count: u32,
    pub layers: *const *const c_char,
    pub extension_count: u32,
    pub extensions: *const *const c_char,
    pub enabled_features: *const c_void,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VkQueueFamilyProperties {
    pub queue_flags: VkFlags,
    pub queue_count: u32,
    pub timestamp_valid_bits: u32,
    pub min_image_transfer_granularity: [u32; 3],
}

#[cfg(target_os = "android")]
#[repr(C)]
pub struct VkAndroidSurfaceCreateInfoKHR {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub flags: VkFlags,
    pub window: *mut ANativeWindow,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct VkExtent2D {
    pub width: u32,
    pub height: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct VkSurfaceCapabilitiesKHR {
    pub min_image_count: u32,
    pub max_image_count: u32,
    pub current_extent: VkExtent2D,
    pub min_image_extent: VkExtent2D,
    pub max_image_extent: VkExtent2D,
    pub max_image_array_layers: u32,
    pub supported_transforms: VkFlags,
    pub current_transform: VkFlags,
    pub supported_composite_alpha: VkFlags,
    pub supported_usage_flags: VkFlags,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct VkSurfaceFormatKHR {
    pub format: u32,
    pub color_space: u32,
}

#[repr(C)]
pub struct VkSwapchainCreateInfoKHR {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub flags: VkFlags,
    pub surface: VkSurfaceKHR,
    pub min_image_count: u32,
    pub image_format: u32,
    pub image_color_space: u32,
    pub image_extent: VkExtent2D,
    pub image_array_layers: u32,
    pub image_usage: VkFlags,
    pub image_sharing_mode: u32,
    pub queue_family_index_count: u32,
    pub queue_family_indices: *const u32,
    pub pre_transform: VkFlags,
    pub composite_alpha: VkFlags,
    pub present_mode: u32,
    pub clipped: VkBool32,
    pub old_swapchain: VkSwapchainKHR,
}

#[repr(C)]
pub struct VkCommandPoolCreateInfo {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub flags: VkFlags,
    pub queue_family_index: u32,
}

#[repr(C)]
pub struct VkCommandBufferAllocateInfo {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub command_pool: VkCommandPool,
    pub level: u32,
    pub command_buffer_count: u32,
}

#[repr(C)]
pub struct VkCommandBufferBeginInfo {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub flags: VkFlags,
    pub inheritance_info: *const c_void,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct VkImageSubresourceRange {
    pub aspect_mask: VkFlags,
    pub base_mip_level: u32,
    pub level_count: u32,
    pub base_array_layer: u32,
    pub layer_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct VkImageMemoryBarrier {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub src_access_mask: VkFlags,
    pub dst_access_mask: VkFlags,
    pub old_layout: u32,
    pub new_layout: u32,
    pub src_queue_family_index: u32,
    pub dst_queue_family_index: u32,
    pub image: VkImage,
    pub subresource_range: VkImageSubresourceRange,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VkImageSubresourceLayers {
    pub aspect_mask: VkFlags,
    pub mip_level: u32,
    pub base_array_layer: u32,
    pub layer_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VkOffset3D {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VkImageBlit {
    pub src_subresource: VkImageSubresourceLayers,
    pub src_offsets: [VkOffset3D; 2],
    pub dst_subresource: VkImageSubresourceLayers,
    pub dst_offsets: [VkOffset3D; 2],
}

/// VkClearColorValue (16-byte union), in its float form.
#[repr(C)]
pub struct VkClearColorValue {
    pub float32: [f32; 4],
}

#[repr(C)]
pub struct VkSubmitInfo {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub wait_semaphore_count: u32,
    pub wait_semaphores: *const VkSemaphore,
    pub wait_dst_stage_mask: *const VkFlags,
    pub command_buffer_count: u32,
    pub command_buffers: *const VkCommandBuffer,
    pub signal_semaphore_count: u32,
    pub signal_semaphores: *const VkSemaphore,
}

#[repr(C)]
pub struct VkPresentInfoKHR {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub wait_semaphore_count: u32,
    pub wait_semaphores: *const VkSemaphore,
    pub swapchain_count: u32,
    pub swapchains: *const VkSwapchainKHR,
    pub image_indices: *const u32,
    pub results: *mut VkResult,
}

/// VkFenceCreateInfo and VkSemaphoreCreateInfo have the same layout.
#[repr(C)]
pub struct VkSimpleCreateInfo {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub flags: VkFlags,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct VkComponentMapping {
    pub r: u32,
    pub g: u32,
    pub b: u32,
    pub a: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VkImageViewCreateInfo {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub flags: VkFlags,
    pub image: VkImage,
    pub view_type: u32,
    pub format: u32,
    pub components: VkComponentMapping,
    pub subresource_range: VkImageSubresourceRange,
}

#[repr(C)]
pub struct VkMemoryBarrier {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub src_access_mask: VkFlags,
    pub dst_access_mask: VkFlags,
}

#[repr(C)]
pub struct VkBufferCreateInfo {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub flags: VkFlags,
    pub size: u64,
    pub usage: VkFlags,
    pub sharing_mode: u32,
    pub queue_family_index_count: u32,
    pub queue_family_indices: *const u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct VkMemoryRequirements {
    pub size: u64,
    pub alignment: u64,
    pub memory_type_bits: u32,
}

#[repr(C)]
pub struct VkMemoryAllocateInfo {
    pub s_type: u32,
    pub p_next: *const c_void,
    pub allocation_size: u64,
    pub memory_type_index: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct VkMemoryType {
    pub property_flags: VkFlags,
    pub heap_index: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct VkMemoryHeap {
    pub size: u64,
    pub flags: VkFlags,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VkPhysicalDeviceMemoryProperties {
    pub memory_type_count: u32,
    pub memory_types: [VkMemoryType; 32],
    pub memory_heap_count: u32,
    pub memory_heaps: [VkMemoryHeap; 16],
}

impl Default for VkPhysicalDeviceMemoryProperties {
    fn default() -> Self {
        VkPhysicalDeviceMemoryProperties {
            memory_type_count: 0,
            memory_types: [VkMemoryType::default(); 32],
            memory_heap_count: 0,
            memory_heaps: [VkMemoryHeap::default(); 16],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct VkExtent3D {
    pub width: u32,
    pub height: u32,
    pub depth: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VkBufferImageCopy {
    pub buffer_offset: u64,
    pub buffer_row_length: u32,
    pub buffer_image_height: u32,
    pub image_subresource: VkImageSubresourceLayers,
    pub image_offset: VkOffset3D,
    pub image_extent: VkExtent3D,
}

// ---- libretro_vulkan.h ----

pub const HW_RENDER_INTERFACE_VULKAN: u32 = 0;
pub const HW_RENDER_INTERFACE_VULKAN_VERSION: u32 = 5;
pub const NEGOTIATION_INTERFACE_VULKAN: u32 = 0;
/// Negotiation version the adapter supports (create_instance and create_device2).
pub const NEGOTIATION_INTERFACE_VULKAN_VERSION: u32 = 2;

/// struct retro_vulkan_image.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RetroVulkanImage {
    pub image_view: VkImageView,
    pub image_layout: u32,
    pub create_info: VkImageViewCreateInfo,
}

/// struct retro_vulkan_context: the core fills it in during negotiation.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RetroVulkanContext {
    pub gpu: VkPhysicalDevice,
    pub device: VkDevice,
    pub queue: VkQueue,
    pub queue_family_index: u32,
    pub presentation_queue: VkQueue,
    pub presentation_queue_family_index: u32,
}

impl Default for RetroVulkanContext {
    fn default() -> Self {
        RetroVulkanContext {
            gpu: core::ptr::null_mut(),
            device: core::ptr::null_mut(),
            queue: core::ptr::null_mut(),
            queue_family_index: 0,
            presentation_queue: core::ptr::null_mut(),
            presentation_queue_family_index: 0,
        }
    }
}

pub type CreateDeviceWrapperFn =
    unsafe extern "C" fn(gpu: VkPhysicalDevice, opaque: *mut c_void, info: *const VkDeviceCreateInfo) -> VkDevice;
pub type CreateInstanceWrapperFn = unsafe extern "C" fn(opaque: *mut c_void, info: *const VkInstanceCreateInfo) -> VkInstance;

/// struct retro_hw_render_context_negotiation_interface_vulkan. The last two
/// fields only exist from version 2 on.
#[repr(C)]
pub struct RetroNegotiationVulkan {
    pub interface_type: u32,
    pub interface_version: u32,
    pub get_application_info: Option<unsafe extern "C" fn() -> *const VkApplicationInfo>,
    pub create_device: Option<
        unsafe extern "C" fn(
            context: *mut RetroVulkanContext,
            instance: VkInstance,
            gpu: VkPhysicalDevice,
            surface: VkSurfaceKHR,
            get_instance_proc_addr: PFN_vkGetInstanceProcAddr,
            required_device_extensions: *const *const c_char,
            num_required_device_extensions: u32,
            required_device_layers: *const *const c_char,
            num_required_device_layers: u32,
            required_features: *const c_void,
        ) -> bool,
    >,
    pub destroy_device: Option<unsafe extern "C" fn()>,
    pub create_instance: Option<
        unsafe extern "C" fn(
            get_instance_proc_addr: PFN_vkGetInstanceProcAddr,
            app: *const VkApplicationInfo,
            wrapper: CreateInstanceWrapperFn,
            opaque: *mut c_void,
        ) -> VkInstance,
    >,
    pub create_device2: Option<
        unsafe extern "C" fn(
            context: *mut RetroVulkanContext,
            instance: VkInstance,
            gpu: VkPhysicalDevice,
            surface: VkSurfaceKHR,
            get_instance_proc_addr: PFN_vkGetInstanceProcAddr,
            wrapper: CreateDeviceWrapperFn,
            opaque: *mut c_void,
        ) -> bool,
    >,
}

/// struct retro_hw_render_context_negotiation_interface (the version query).
#[repr(C)]
pub struct RetroNegotiationProbe {
    pub interface_type: u32,
    pub interface_version: u32,
}

/// struct retro_hw_render_interface_vulkan: what the frontend hands to the core.
#[repr(C)]
pub struct RetroHwRenderInterfaceVulkan {
    pub interface_type: u32,
    pub interface_version: u32,
    pub handle: *mut c_void,
    pub instance: VkInstance,
    pub gpu: VkPhysicalDevice,
    pub device: VkDevice,
    pub get_device_proc_addr: PFN_vkGetDeviceProcAddr,
    pub get_instance_proc_addr: PFN_vkGetInstanceProcAddr,
    pub queue: VkQueue,
    pub queue_index: u32,
    pub set_image: unsafe extern "C" fn(
        handle: *mut c_void,
        image: *const RetroVulkanImage,
        num_semaphores: u32,
        semaphores: *const VkSemaphore,
        src_queue_family: u32,
    ),
    pub get_sync_index: unsafe extern "C" fn(handle: *mut c_void) -> u32,
    pub get_sync_index_mask: unsafe extern "C" fn(handle: *mut c_void) -> u32,
    pub set_command_buffers: unsafe extern "C" fn(handle: *mut c_void, num: u32, cmd: *const VkCommandBuffer),
    pub wait_sync_index: unsafe extern "C" fn(handle: *mut c_void),
    pub lock_queue: unsafe extern "C" fn(handle: *mut c_void),
    pub unlock_queue: unsafe extern "C" fn(handle: *mut c_void),
    pub set_signal_semaphore: unsafe extern "C" fn(handle: *mut c_void, semaphore: VkSemaphore),
}

// ---- Functions ----

macro_rules! vk_table {
    ($(#[$doc:meta])* $table:ident { $($field:ident = $name:literal: fn($($arg:ty),*) $(-> $ret:ty)?;)* }) => {
        $(#[$doc])*
        pub struct $table {
            $(pub $field: unsafe extern "system" fn($($arg),*) $(-> $ret)?,)*
        }

        impl $table {
            /// Loads every function with `f`. Fails on the first missing one.
            pub fn load(mut f: impl FnMut(&CStr) -> PFN_vkVoidFunction) -> Result<$table, String> {
                Ok($table {
                    $($field: {
                        let Some(p) = f($name) else {
                            return Err(format!("missing Vulkan function: {}", $name.to_string_lossy()));
                        };
                        // SAFETY: the symbol has the signature from the Vulkan spec.
                        unsafe { core::mem::transmute::<unsafe extern "system" fn(), unsafe extern "system" fn($($arg),*) $(-> $ret)?>(p) }
                    },)*
                })
            }
        }
    };
}

vk_table! {
    /// Instance functions (and vkCreateDevice), through vkGetInstanceProcAddr.
    InstanceFns {
        destroy_instance = c"vkDestroyInstance": fn(VkInstance, *const c_void);
        enumerate_physical_devices = c"vkEnumeratePhysicalDevices": fn(VkInstance, *mut u32, *mut VkPhysicalDevice) -> VkResult;
        get_physical_device_properties = c"vkGetPhysicalDeviceProperties": fn(VkPhysicalDevice, *mut u8);
        get_queue_family_properties = c"vkGetPhysicalDeviceQueueFamilyProperties": fn(VkPhysicalDevice, *mut u32, *mut VkQueueFamilyProperties);
        create_device = c"vkCreateDevice": fn(VkPhysicalDevice, *const VkDeviceCreateInfo, *const c_void, *mut VkDevice) -> VkResult;
        get_device_proc_addr = c"vkGetDeviceProcAddr": fn(VkDevice, *const c_char) -> PFN_vkVoidFunction;
        get_memory_properties = c"vkGetPhysicalDeviceMemoryProperties": fn(VkPhysicalDevice, *mut VkPhysicalDeviceMemoryProperties);
    }
}

#[cfg(target_os = "android")]
vk_table! {
    /// Window surface functions (VK_KHR_surface, VK_KHR_android_surface).
    SurfaceFns {
        create_android_surface = c"vkCreateAndroidSurfaceKHR": fn(VkInstance, *const VkAndroidSurfaceCreateInfoKHR, *const c_void, *mut VkSurfaceKHR) -> VkResult;
        destroy_surface = c"vkDestroySurfaceKHR": fn(VkInstance, VkSurfaceKHR, *const c_void);
        get_surface_support = c"vkGetPhysicalDeviceSurfaceSupportKHR": fn(VkPhysicalDevice, u32, VkSurfaceKHR, *mut VkBool32) -> VkResult;
        get_surface_capabilities = c"vkGetPhysicalDeviceSurfaceCapabilitiesKHR": fn(VkPhysicalDevice, VkSurfaceKHR, *mut VkSurfaceCapabilitiesKHR) -> VkResult;
        get_surface_formats = c"vkGetPhysicalDeviceSurfaceFormatsKHR": fn(VkPhysicalDevice, VkSurfaceKHR, *mut u32, *mut VkSurfaceFormatKHR) -> VkResult;
        get_surface_present_modes = c"vkGetPhysicalDeviceSurfacePresentModesKHR": fn(VkPhysicalDevice, VkSurfaceKHR, *mut u32, *mut u32) -> VkResult;
    }
}

vk_table! {
    /// Device functions, through vkGetDeviceProcAddr.
    DeviceFns {
        destroy_device = c"vkDestroyDevice": fn(VkDevice, *const c_void);
        get_device_queue = c"vkGetDeviceQueue": fn(VkDevice, u32, u32, *mut VkQueue);
        device_wait_idle = c"vkDeviceWaitIdle": fn(VkDevice) -> VkResult;
        queue_submit = c"vkQueueSubmit": fn(VkQueue, u32, *const VkSubmitInfo, VkFence) -> VkResult;
        create_command_pool = c"vkCreateCommandPool": fn(VkDevice, *const VkCommandPoolCreateInfo, *const c_void, *mut VkCommandPool) -> VkResult;
        destroy_command_pool = c"vkDestroyCommandPool": fn(VkDevice, VkCommandPool, *const c_void);
        allocate_command_buffers = c"vkAllocateCommandBuffers": fn(VkDevice, *const VkCommandBufferAllocateInfo, *mut VkCommandBuffer) -> VkResult;
        begin_command_buffer = c"vkBeginCommandBuffer": fn(VkCommandBuffer, *const VkCommandBufferBeginInfo) -> VkResult;
        end_command_buffer = c"vkEndCommandBuffer": fn(VkCommandBuffer) -> VkResult;
        reset_command_buffer = c"vkResetCommandBuffer": fn(VkCommandBuffer, VkFlags) -> VkResult;
        cmd_pipeline_barrier = c"vkCmdPipelineBarrier": fn(VkCommandBuffer, VkFlags, VkFlags, VkFlags, u32, *const c_void, u32, *const c_void, u32, *const VkImageMemoryBarrier);
        cmd_clear_color_image = c"vkCmdClearColorImage": fn(VkCommandBuffer, VkImage, u32, *const VkClearColorValue, u32, *const VkImageSubresourceRange);
        cmd_blit_image = c"vkCmdBlitImage": fn(VkCommandBuffer, VkImage, u32, VkImage, u32, u32, *const VkImageBlit, u32);
        create_fence = c"vkCreateFence": fn(VkDevice, *const VkSimpleCreateInfo, *const c_void, *mut VkFence) -> VkResult;
        destroy_fence = c"vkDestroyFence": fn(VkDevice, VkFence, *const c_void);
        wait_for_fences = c"vkWaitForFences": fn(VkDevice, u32, *const VkFence, VkBool32, u64) -> VkResult;
        reset_fences = c"vkResetFences": fn(VkDevice, u32, *const VkFence) -> VkResult;
        create_semaphore = c"vkCreateSemaphore": fn(VkDevice, *const VkSimpleCreateInfo, *const c_void, *mut VkSemaphore) -> VkResult;
        destroy_semaphore = c"vkDestroySemaphore": fn(VkDevice, VkSemaphore, *const c_void);
    }
}

#[cfg(target_os = "android")]
vk_table! {
    /// Swapchain functions (VK_KHR_swapchain), where the adapter presents.
    SwapchainFns {
        create_swapchain = c"vkCreateSwapchainKHR": fn(VkDevice, *const VkSwapchainCreateInfoKHR, *const c_void, *mut VkSwapchainKHR) -> VkResult;
        destroy_swapchain = c"vkDestroySwapchainKHR": fn(VkDevice, VkSwapchainKHR, *const c_void);
        get_swapchain_images = c"vkGetSwapchainImagesKHR": fn(VkDevice, VkSwapchainKHR, *mut u32, *mut VkImage) -> VkResult;
        acquire_next_image = c"vkAcquireNextImageKHR": fn(VkDevice, VkSwapchainKHR, u64, VkSemaphore, VkFence, *mut u32) -> VkResult;
        queue_present = c"vkQueuePresentKHR": fn(VkQueue, *const VkPresentInfoKHR) -> VkResult;
    }
}

vk_table! {
    /// Reading the frame back into memory (the desktop, with no window of ours).
    ReadbackFns {
        create_buffer = c"vkCreateBuffer": fn(VkDevice, *const VkBufferCreateInfo, *const c_void, *mut VkBuffer) -> VkResult;
        destroy_buffer = c"vkDestroyBuffer": fn(VkDevice, VkBuffer, *const c_void);
        get_buffer_memory_requirements = c"vkGetBufferMemoryRequirements": fn(VkDevice, VkBuffer, *mut VkMemoryRequirements);
        allocate_memory = c"vkAllocateMemory": fn(VkDevice, *const VkMemoryAllocateInfo, *const c_void, *mut VkDeviceMemory) -> VkResult;
        free_memory = c"vkFreeMemory": fn(VkDevice, VkDeviceMemory, *const c_void);
        bind_buffer_memory = c"vkBindBufferMemory": fn(VkDevice, VkBuffer, VkDeviceMemory, u64) -> VkResult;
        map_memory = c"vkMapMemory": fn(VkDevice, VkDeviceMemory, u64, u64, VkFlags, *mut *mut c_void) -> VkResult;
        unmap_memory = c"vkUnmapMemory": fn(VkDevice, VkDeviceMemory);
        cmd_copy_image_to_buffer = c"vkCmdCopyImageToBuffer": fn(VkCommandBuffer, VkImage, u32, VkBuffer, u32, *const VkBufferImageCopy);
    }
}

/// Device name in VkPhysicalDeviceProperties (deviceName, after five
/// u32s).
///
/// # Safety
/// `gpu` valid and `f` from its instance.
pub unsafe fn device_name(f: &InstanceFns, gpu: VkPhysicalDevice) -> String {
    // VkPhysicalDeviceProperties is ~800 bytes (limits is large): plenty of room.
    let mut props = vec![0u8; 4096];
    // SAFETY: buffer larger than the struct.
    unsafe { (f.get_physical_device_properties)(gpu, props.as_mut_ptr()) };
    let name = &props[20..20 + 256];
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    String::from_utf8_lossy(&name[..end]).into_owned()
}
