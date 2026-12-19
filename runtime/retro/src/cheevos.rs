// SPDX-License-Identifier: MPL-2.0
//! RetroAchievements in the core process. rcheevos' rc_client (through the glue
//! in `csrc/cheevos.c`) runs here, close to the game's memory; the network stays
//! with the shell, because the plugin has no internet permission:
//!
//! - the shell passes user, token, hardcore mode and console through `setOption`
//!   before `loadGame` (see the `OPTION_*` keys);
//! - each rcheevos HTTP request goes into a queue; the shell fetches the queue
//!   and the events (achievement unlocked...) with `pollCheevos`, makes the
//!   requests and hands each response back with `answerCheevos`;
//! - `getCheevos` lists the game's achievements for the menu.
//!
//! Locks: CLIENT holds every call into rc_client (frame, idle, responses,
//! list), so responses arriving on the binder thread don't cross the
//! do_frame. PENDING (queue and events) is taken inside the callbacks.

use core::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::ffi::CString;
use std::fs::File;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::options::json;

/// `setOption` keys (sent by the shell before loadGame).
pub const OPTION_USER: &str = "anyconsole.cheevos_user";
pub const OPTION_TOKEN: &str = "anyconsole.cheevos_token";
pub const OPTION_HARDCORE: &str = "anyconsole.cheevos_hardcore";
pub const OPTION_CONSOLE: &str = "anyconsole.cheevos_console";

struct Config {
    user: String,
    token: String,
    hardcore: bool,
    console: u32,
}

static CONFIG: Mutex<Config> = Mutex::new(Config { user: String::new(), token: String::new(), hardcore: false, console: 0 });

/// HTTP requests waiting for the shell, events for the shell and the rcheevos
/// callbacks of each request (id, callback, data), kept as addresses.
struct Pending {
    requests: Vec<String>,
    events: Vec<String>,
    callbacks: Vec<(u32, usize, usize)>,
}

static PENDING: Mutex<Pending> = Mutex::new(Pending { requests: Vec::new(), events: Vec::new(), callbacks: Vec::new() });
static CLIENT: Mutex<()> = Mutex::new(());
static ACTIVE: AtomicBool = AtomicBool::new(false);
static NEXT_ID: AtomicU32 = AtomicU32::new(1);
/// Collector for `acc_list` (one achievement per `acr_cheevos_item` call).
static ITEMS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

type MemoryData = unsafe extern "C" fn(c_uint) -> *mut c_void;
type MemorySize = unsafe extern "C" fn(c_uint) -> usize;

unsafe extern "C" {
    fn acc_memory_map(map: *const c_void);
    fn acc_start(
        user: *const c_char,
        token: *const c_char,
        hardcore: c_int,
        console: u32,
        path: *const c_char,
        data: *const u8,
        size: usize,
        memory_data: MemoryData,
        memory_size: MemorySize,
    ) -> c_int;
    fn acc_stop();
    fn acc_frame();
    fn acc_idle();
    fn acc_reset();
    fn acc_state_loaded();
    fn acc_hardcore() -> c_int;
    fn acc_list() -> c_int;
    fn acc_deliver(callback: *mut c_void, data: *mut c_void, status: c_int, body: *const c_char, length: usize);
}

/// An achievements option? Stores it and returns true; the others go on to env.
/// The token never goes through the log or the core options.
pub fn set_option(key: &str, value: &str) -> bool {
    let mut c = lock(&CONFIG);
    match key {
        OPTION_USER => c.user = value.to_owned(),
        OPTION_TOKEN => c.token = value.to_owned(),
        OPTION_HARDCORE => c.hardcore = value == "on",
        OPTION_CONSOLE => c.console = value.parse().unwrap_or(0),
        _ => return false,
    }
    true
}

/// The core's SET_MEMORY_MAPS (registered in env): the glue copies the map.
///
/// # Safety
/// `map` is NULL or a `retro_memory_map` valid for the duration of the call.
pub unsafe fn memory_map(map: *const c_void) {
    let _c = lock(&CLIENT);
    // SAFETY: see above; the glue copies everything.
    unsafe { acc_memory_map(map) };
}

/// New game: forgets the previous one's map (before retro_set_environment).
pub fn forget_map() {
    // SAFETY: NULL clears the map.
    unsafe { memory_map(core::ptr::null()) };
}

/// Starts achievements for the game just loaded, if the shell sent the account.
/// `path` is the game's path (or just its name, when `data` is given): the hash
/// comes from the bytes in `data` or from the file, read by [`acr_file_open`].
pub fn start(path: &CStr, data: &[u8], memory_data: MemoryData, memory_size: MemorySize) {
    let (user, token, hardcore, console) = {
        let c = lock(&CONFIG);
        (c.user.clone(), c.token.clone(), c.hardcore, c.console)
    };
    if user.is_empty() || token.is_empty() {
        return;
    }
    let (Ok(user), Ok(token)) = (CString::new(user), CString::new(token)) else { return };
    {
        let mut p = lock(&PENDING);
        p.requests.clear();
        p.events.clear();
        p.callbacks.clear();
    }
    let _c = lock(&CLIENT);
    // SAFETY: strings and buffer alive during the call (rcheevos computes the
    // hash in it and copies what it keeps); functions of the loaded core.
    let ok = unsafe {
        acc_start(
            user.as_ptr(),
            token.as_ptr(),
            c_int::from(hardcore),
            console,
            path.as_ptr(),
            if data.is_empty() { core::ptr::null() } else { data.as_ptr() },
            data.len(),
            memory_data,
            memory_size,
        )
    };
    ACTIVE.store(ok != 0, Release);
}

/// End of the game. Responses that still arrive are dropped.
pub fn stop() {
    if !ACTIVE.swap(false, AcqRel) {
        return;
    }
    let _c = lock(&CLIENT);
    lock(&PENDING).callbacks.clear();
    // SAFETY: no calls in progress (lock).
    unsafe { acc_stop() };
}

pub fn active() -> bool {
    ACTIVE.load(Acquire)
}

/// Hardcore mode on for this game: no loading states, cheats, rewind or
/// slow motion (RetroAchievements' rules).
pub fn hardcore() -> bool {
    active() && lock(&CONFIG).hardcore
}

/// After each real frame (not while rewinding).
pub fn frame() {
    if active() {
        let _c = lock(&CLIENT);
        // SAFETY: between frames, on the emulation thread.
        unsafe { acc_frame() };
    }
}

/// Game stopped (pause, menu, rewinding): keeps the session alive.
pub fn idle() {
    if active() {
        let _c = lock(&CLIENT);
        // SAFETY: same as above.
        unsafe { acc_idle() };
    }
}

/// The game was reset.
pub fn reset() {
    if active() {
        let _c = lock(&CLIENT);
        // SAFETY: same as above.
        unsafe { acc_reset() };
    }
}

/// A state was loaded: achievements start counting again.
pub fn state_loaded() {
    if active() {
        let _c = lock(&CLIENT);
        // SAFETY: same as above.
        unsafe { acc_state_loaded() };
    }
}

/// Requests and events since the last time, as JSON (ICore.pollCheevos):
/// `{"requests":[{"id","url","post","type"}],"events":[{"kind",...}]}`.
pub fn poll_json() -> String {
    let mut p = lock(&PENDING);
    let requests = std::mem::take(&mut p.requests).join(",");
    let events = std::mem::take(&mut p.events).join(",");
    format!(r#"{{"active":{},"requests":[{requests}],"events":[{events}]}}"#, active())
}

/// The shell's response to request `id`: HTTP `status` (0 or less: no network).
pub fn answer(id: u32, status: i32, body: &[u8]) {
    let entry = {
        let mut p = lock(&PENDING);
        let i = p.callbacks.iter().position(|c| c.0 == id);
        i.map(|i| p.callbacks.swap_remove(i))
    };
    let Some((_, callback, data)) = entry else { return };
    // rcheevos reads body_length bytes; the trailing zero is just to be safe.
    let mut buf = Vec::with_capacity(body.len() + 1);
    buf.extend_from_slice(body);
    buf.push(0);
    let _c = lock(&CLIENT);
    if !active() {
        return;
    }
    // SAFETY: callback and data came from rcheevos for this request and are
    // still valid (stop clears the list before destroying the client).
    unsafe { acc_deliver(callback as *mut c_void, data as *mut c_void, status, buf.as_ptr().cast(), body.len()) };
}

/// The game's achievements as JSON (ICore.getCheevos):
/// `{"hardcore":false,"items":[{"id","title","description","points","unlocked","badge","progress","bucket"}]}`,
/// or "{}" with no achievements.
pub fn list_json() -> String {
    if !active() {
        return "{}".into();
    }
    let _c = lock(&CLIENT);
    lock(&ITEMS).clear();
    // SAFETY: with the client lock held.
    let (ok, hardcore) = unsafe { (acc_list(), acc_hardcore()) };
    if ok == 0 {
        return "{}".into();
    }
    let items = std::mem::take(&mut *lock(&ITEMS)).join(",");
    format!(r#"{{"hardcore":{},"items":[{items}]}}"#, hardcore != 0)
}

/// # Safety
/// `p` is NULL or a C string.
unsafe fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: see above.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

// ---- Called by the C glue ----

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_cheevos_request(
    url: *const c_char,
    post: *const c_char,
    content_type: *const c_char,
    callback: *mut c_void,
    data: *mut c_void,
) {
    let id = NEXT_ID.fetch_add(1, Relaxed);
    // SAFETY: rcheevos strings, valid during the call.
    let (url, post, kind) = unsafe { (text(url), text(post), text(content_type)) };
    let request = format!(r#"{{"id":{id},"url":{},"post":{},"type":{}}}"#, json(&url), json(&post), json(&kind));
    let mut p = lock(&PENDING);
    p.callbacks.push((id, callback as usize, data as usize));
    p.requests.push(request);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_cheevos_event(
    kind: c_int,
    id: u32,
    title: *const c_char,
    description: *const c_char,
    points: u32,
    badge: *const c_char,
    extra: *const c_char,
) {
    // SAFETY: rcheevos strings (or NULL), valid during the call.
    let (title, description, badge, extra) = unsafe { (text(title), text(description), text(badge), text(extra)) };
    let event = format!(
        r#"{{"kind":{kind},"id":{id},"title":{},"description":{},"points":{points},"badge":{},"extra":{}}}"#,
        json(&title),
        json(&description),
        json(&badge),
        json(&extra)
    );
    let mut p = lock(&PENDING);
    // A shell that doesn't fetch (no screen): don't let the queue grow forever.
    if p.events.len() < 256 {
        p.events.push(event);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_cheevos_item(
    id: u32,
    title: *const c_char,
    description: *const c_char,
    points: u32,
    unlocked: c_int,
    badge: *const c_char,
    progress: *const c_char,
    bucket: c_int,
) {
    // SAFETY: rcheevos strings, valid during the call.
    let (title, description, badge, progress) = unsafe { (text(title), text(description), text(badge), text(progress)) };
    lock(&ITEMS).push(format!(
        r#"{{"id":{id},"title":{},"description":{},"points":{points},"unlocked":{},"badge":{},"progress":{},"bucket":{bucket}}}"#,
        json(&title),
        json(&description),
        unlocked != 0,
        json(&badge),
        json(&progress)
    ));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_cheevos_log(message: *const c_char) {
    // SAFETY: rcheevos string.
    let message = unsafe { text(message) };
    crate::android::log(crate::android::LOG_INFO, &format!("achievements: {message}"));
}

// ---- Reading the game for the hash (rcheevos filereader) ----

struct Reader {
    file: Arc<File>,
    size: u64,
    pos: u64,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_file_open(path: *const c_char) -> *mut c_void {
    if path.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: rcheevos string.
    let path = unsafe { CStr::from_ptr(path) };
    // The virtual ROM (VFS) first; otherwise, a real file (copy).
    let found = crate::vfs::virtual_file(path).or_else(|| {
        use std::os::unix::ffi::OsStrExt;
        let f = File::open(std::ffi::OsStr::from_bytes(path.to_bytes())).ok()?;
        let size = f.metadata().ok()?.len();
        Some((Arc::new(f), size))
    });
    match found {
        Some((file, size)) => Box::into_raw(Box::new(Reader { file, size, pos: 0 })).cast(),
        None => core::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_file_seek(file: *mut c_void, offset: i64, origin: c_int) {
    // SAFETY: handle created in acr_file_open.
    let r = unsafe { &mut *file.cast::<Reader>() };
    let base = match origin {
        1 => r.pos as i64,
        2 => r.size as i64,
        _ => 0,
    };
    r.pos = base.saturating_add(offset).max(0) as u64;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_file_tell(file: *mut c_void) -> i64 {
    // SAFETY: handle created in acr_file_open.
    unsafe { (*file.cast::<Reader>()).pos as i64 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_file_read(file: *mut c_void, buffer: *mut c_void, bytes: usize) -> usize {
    use std::os::unix::fs::FileExt;
    // SAFETY: handle created in acr_file_open; buffer holds `bytes` bytes.
    let (r, buf) = unsafe { (&mut *file.cast::<Reader>(), core::slice::from_raw_parts_mut(buffer.cast::<u8>(), bytes)) };
    let mut done = 0;
    while done < buf.len() {
        match r.file.read_at(&mut buf[done..], r.pos + done as u64) {
            Ok(0) | Err(_) => break,
            Ok(n) => done += n,
        }
    }
    r.pos += done as u64;
    done
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_file_close(file: *mut c_void) {
    if !file.is_null() {
        // SAFETY: handle created in acr_file_open, closed once.
        drop(unsafe { Box::from_raw(file.cast::<Reader>()) });
    }
}
