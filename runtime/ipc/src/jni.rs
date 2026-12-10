// SPDX-License-Identifier: MIT
//! JNI for `com.anyconsole.core.InputNative` (core-api). Only primitive types,
//! so neither the JNIEnv table nor the `jni` crate is needed.
//!
//! The handle is a `Box<Channel>` converted to a jlong; 0 = invalid.

use core::ffi::c_void;

use crate::{AXES, Channel, MotionState, PadState, now_ns};

type Env = *mut c_void;
type Class = *mut c_void;
type JBoolean = u8;

fn channel<'a>(handle: i64) -> Option<&'a mut Channel> {
    // SAFETY: Kotlin only passes handles returned by create/open and not yet
    // closed, and each handle is used by one thread at a time.
    unsafe { (handle as *mut Channel).as_mut() }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_core_InputNative_create(_: Env, _: Class) -> i64 {
    Channel::create().map_or(0, |c| Box::into_raw(c) as i64)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_core_InputNative_open(_: Env, _: Class, fd: i32) -> i64 {
    Channel::open(fd).map_or(0, |c| Box::into_raw(c) as i64)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_core_InputNative_fd(_: Env, _: Class, handle: i64) -> i32 {
    channel(handle).map_or(-1, |c| c.fd())
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_anyconsole_core_InputNative_write(
    _: Env,
    _: Class,
    handle: i64,
    port: i32,
    buttons: i32,
    lx: f32,
    ly: f32,
    rx: f32,
    ry: f32,
    l2: f32,
    r2: f32,
    px: f32,
    py: f32,
    pointer_flags: i32,
) -> JBoolean {
    let Some(c) = channel(handle) else { return 0 };
    let state = PadState {
        time_ns: now_ns(),
        buttons: buttons as u32,
        axes: [lx, ly, rx, ry, l2, r2],
        pointer: [px, py],
        pointer_flags: pointer_flags as u32,
    };
    c.write(port as usize, &state) as JBoolean
}

/// Accelerometer in g and gyroscope in rad/s, on the axes the core expects.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_anyconsole_core_InputNative_writeMotion(
    _: Env,
    _: Class,
    handle: i64,
    port: i32,
    ax: f32,
    ay: f32,
    az: f32,
    gx: f32,
    gy: f32,
    gz: f32,
) -> JBoolean {
    let Some(c) = channel(handle) else { return 0 };
    c.write_motion(port as usize, &MotionState { accel: [ax, ay, az], gyro: [gx, gy, gz] }) as JBoolean
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_core_InputNative_poll(_: Env, _: Class, handle: i64, port: i32) -> JBoolean {
    channel(handle).is_some_and(|c| c.poll(port as usize)) as JBoolean
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_core_InputNative_buttons(_: Env, _: Class, handle: i64) -> i32 {
    channel(handle).map_or(0, |c| c.last().buttons as i32)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_core_InputNative_axis(_: Env, _: Class, handle: i64, index: i32) -> f32 {
    match channel(handle) {
        Some(c) if (0..AXES as i32).contains(&index) => c.last().axes[index as usize],
        _ => 0.0,
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_core_InputNative_timeNs(_: Env, _: Class, handle: i64) -> i64 {
    channel(handle).map_or(0, |c| c.last().time_ns as i64)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_core_InputNative_nowNs(_: Env, _: Class) -> i64 {
    now_ns() as i64
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_core_InputNative_close(_: Env, _: Class, handle: i64) {
    if handle != 0 {
        // SAFETY: came from Box::into_raw in create/open; Kotlin zeroes the handle
        // before calling, so there is no second close.
        drop(unsafe { Box::from_raw(handle as *mut Channel) });
    }
}
