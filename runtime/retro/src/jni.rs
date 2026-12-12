// SPDX-License-Identifier: MPL-2.0
//! JNI for `com.anyconsole.retro.RetroNative` (module libretro-host).

use core::ffi::CStr;
use std::ffi::CString;

use jni_sys::{JNIEnv, jboolean, jbyteArray, jclass, jint, jobject, jstring};

use crate::android::{LOG_ERROR, log};
use crate::host;
use crate::video::Window;

unsafe fn to_cstring(env: *mut JNIEnv, s: jstring) -> Option<CString> {
    if s.is_null() {
        return None;
    }
    // SAFETY: env valid during the JNI call; string released right after.
    unsafe {
        let get = (**env).GetStringUTFChars?;
        let release = (**env).ReleaseStringUTFChars?;
        let chars = get(env, s, core::ptr::null_mut());
        if chars.is_null() {
            return None;
        }
        let owned = CStr::from_ptr(chars).to_owned();
        release(env, s, chars);
        Some(owned)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_load(
    env: *mut JNIEnv,
    _: jclass,
    lib_name: jstring,
    system_dir: jstring,
    save_dir: jstring,
    cache_dir: jstring,
    rom_fd: jint,
) -> jboolean {
    // SAFETY: arguments of the JNI call.
    let args = unsafe {
        (to_cstring(env, lib_name), to_cstring(env, system_dir), to_cstring(env, save_dir), to_cstring(env, cache_dir))
    };
    let (Some(lib), Some(system), Some(save), Some(cache)) = args else { return 0 };
    let mut vm: *mut jni_sys::JavaVM = core::ptr::null_mut();
    // SAFETY: env valid during the JNI call.
    unsafe {
        if let Some(get_vm) = (**env).GetJavaVM {
            get_vm(env, &mut vm);
        }
    }
    match host::load(&lib, &system, &save, &cache, rom_fd, vm.cast()) {
        Ok(()) => {
            LAST_ERROR.lock().unwrap_or_else(|e| e.into_inner()).clear();
            1
        }
        Err(e) => {
            log(LOG_ERROR, &format!("falha ao carregar: {e}"));
            *LAST_ERROR.lock().unwrap_or_else(|e| e.into_inner()) = e;
            0
        }
    }
}

/// Reason for the last `load` that failed, for the shell to show.
static LAST_ERROR: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_lastError(env: *mut JNIEnv, _: jclass) -> jstring {
    let text: Vec<u16> = LAST_ERROR.lock().unwrap_or_else(|e| e.into_inner()).encode_utf16().collect();
    if text.is_empty() {
        return core::ptr::null_mut();
    }
    // SAFETY: env valid during the call; the buffer lives until it ends.
    unsafe {
        let Some(new) = (**env).NewString else { return core::ptr::null_mut() };
        new(env, text.as_ptr(), text.len() as i32)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_addFile(
    env: *mut JNIEnv,
    _: jclass,
    name: jstring,
    fd: jint,
) -> jboolean {
    // SAFETY: argument of the JNI call.
    let Some(name) = (unsafe { to_cstring(env, name) }) else { return 0 };
    match host::add_file(&name.to_string_lossy(), fd) {
        Ok(()) => 1,
        Err(e) => {
            log(LOG_ERROR, &format!("arquivo extra recusado: {e}"));
            0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_setSurface(
    env: *mut JNIEnv,
    _: jclass,
    surface: jobject,
) {
    // SAFETY: surface is an android.view.Surface (or null) coming from Kotlin.
    let window = if surface.is_null() { None } else { unsafe { Window::from_surface(env, surface, host::capture()) } };
    host::set_window(window);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_retro_RetroNative_setInputChannel(
    _: *mut JNIEnv,
    _: jclass,
    fd: jint,
) -> jboolean {
    let channel = anyconsole_ipc::Channel::open(fd);
    let ok = channel.is_some();
    host::set_input(channel);
    ok as jboolean
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_retro_RetroNative_saveStateTo(_: *mut JNIEnv, _: jclass, fd: jint) -> jboolean {
    host::save_state_to(fd) as jboolean
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_retro_RetroNative_loadStateFrom(_: *mut JNIEnv, _: jclass, fd: jint) -> jboolean {
    host::load_state_from(fd) as jboolean
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_setOption(
    env: *mut JNIEnv,
    _: jclass,
    key: jstring,
    value: jstring,
) {
    // SAFETY: arguments of the JNI call.
    let (Some(key), Some(value)) = (unsafe { to_cstring(env, key) }, unsafe { to_cstring(env, value) }) else {
        return;
    };
    host::set_option(&key.to_string_lossy(), &value.to_string_lossy());
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_retro_RetroNative_reset(_: *mut JNIEnv, _: jclass) -> jboolean {
    host::reset() as jboolean
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_getOptions(env: *mut JNIEnv, _: jclass) -> jstring {
    // UTF-16 (NewString) and not NewStringUTF: JNI's "modified UTF-8" mangles
    // characters outside the BMP that some core may put in a description.
    let text: Vec<u16> = host::options_json().encode_utf16().collect();
    // SAFETY: env valid during the call; the buffer lives until it ends.
    unsafe {
        let Some(new) = (**env).NewString else { return core::ptr::null_mut() };
        new(env, text.as_ptr(), text.len() as i32)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_getStats(env: *mut JNIEnv, _: jclass) -> jstring {
    let text: Vec<u16> = host::stats_json().encode_utf16().collect();
    // SAFETY: env valid during the call; the buffer lives until it ends.
    unsafe {
        let Some(new) = (**env).NewString else { return core::ptr::null_mut() };
        new(env, text.as_ptr(), text.len() as i32)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_getDiscs(env: *mut JNIEnv, _: jclass) -> jstring {
    let text: Vec<u16> = host::discs_json().encode_utf16().collect();
    // SAFETY: env valid during the call; the buffer lives until it ends.
    unsafe {
        let Some(new) = (**env).NewString else { return core::ptr::null_mut() };
        new(env, text.as_ptr(), text.len() as i32)
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_retro_RetroNative_setDisc(_: *mut JNIEnv, _: jclass, index: jint) -> jboolean {
    (index >= 0 && host::set_disc(index as u32)) as jboolean
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_setCheats(
    env: *mut JNIEnv,
    _: jclass,
    codes: jstring,
) -> jboolean {
    // SAFETY: argument of the JNI call.
    let Some(codes) = (unsafe { to_cstring(env, codes) }) else { return 0 };
    host::set_cheats(&codes.to_string_lossy()) as jboolean
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_retro_RetroNative_getRumble(_: *mut JNIEnv, _: jclass, port: jint) -> jint {
    if port < 0 { -1 } else { host::rumble(port as usize) }
}

/// Rust string -> Java (UTF-16, see getOptions).
unsafe fn to_jstring(env: *mut JNIEnv, s: &str) -> jstring {
    let text: Vec<u16> = s.encode_utf16().collect();
    // SAFETY: env valid during the call; the buffer lives until it ends.
    unsafe {
        let Some(new) = (**env).NewString else { return core::ptr::null_mut() };
        new(env, text.as_ptr(), text.len() as i32)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_pollCheevos(env: *mut JNIEnv, _: jclass) -> jstring {
    // SAFETY: env of the JNI call.
    unsafe { to_jstring(env, &crate::cheevos::poll_json()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_getCheevos(env: *mut JNIEnv, _: jclass) -> jstring {
    // SAFETY: env of the JNI call.
    unsafe { to_jstring(env, &crate::cheevos::list_json()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_answerCheevos(
    env: *mut JNIEnv,
    _: jclass,
    id: jint,
    status: jint,
    body: jbyteArray,
) {
    // SAFETY: env valid; copy of the Java array (the response body, UTF-8).
    let bytes = unsafe {
        if body.is_null() {
            Vec::new()
        } else {
            let (Some(len), Some(get)) = ((**env).GetArrayLength, (**env).GetByteArrayRegion) else { return };
            let n = len(env, body);
            let mut buf = vec![0u8; n.max(0) as usize];
            get(env, body, 0, n, buf.as_mut_ptr().cast());
            buf
        }
    };
    crate::cheevos::answer(id as u32, status, &bytes);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_retro_RetroNative_netplayStart(
    _: *mut JNIEnv,
    _: jclass,
    players: jint,
    local: jint,
    input_delay: jint,
    window: jint,
    fd: jint,
    send_state: jboolean,
) -> jboolean {
    if players < 0 || local < 0 || input_delay < 0 || window < 0 {
        return 0;
    }
    host::net_start(players as usize, local as usize, input_delay as u32, window as u32, fd, send_state != 0) as jboolean
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_retro_RetroNative_netplayStop(_: *mut JNIEnv, _: jclass) {
    host::net_stop();
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_netplayPush(env: *mut JNIEnv, _: jclass, lines: jstring) {
    // SAFETY: argument of the JNI call.
    let Some(lines) = (unsafe { to_cstring(env, lines) }) else { return };
    host::net_push(&lines.to_string_lossy());
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_netplayPull(env: *mut JNIEnv, _: jclass) -> jstring {
    // SAFETY: env of the JNI call.
    unsafe { to_jstring(env, &host::net_pull()) }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_retro_RetroNative_streamAudioStart(_: *mut JNIEnv, _: jclass) -> jint {
    host::stream_audio_start()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_retro_RetroNative_streamAudioStop(_: *mut JNIEnv, _: jclass) {
    host::stream_audio_stop();
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_anyconsole_retro_RetroNative_streamAudioPull(env: *mut JNIEnv, _: jclass) -> jbyteArray {
    let bytes = host::stream_audio_pull();
    // SAFETY: env valid during the call; the array is copied from `bytes`, which lives until it ends.
    unsafe {
        let (Some(new), Some(set)) = ((**env).NewByteArray, (**env).SetByteArrayRegion) else { return core::ptr::null_mut() };
        let array = new(env, bytes.len() as jint);
        if !array.is_null() && !bytes.is_empty() {
            set(env, array, 0, bytes.len() as jint, bytes.as_ptr().cast());
        }
        array
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_anyconsole_retro_RetroNative_unload(_: *mut JNIEnv, _: jclass) {
    host::unload();
}
