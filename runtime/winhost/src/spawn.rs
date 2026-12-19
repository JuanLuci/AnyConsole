// SPDX-License-Identifier: MPL-2.0
//! Starts the core process (`anyconsole-corehost.exe`) the way the shell
//! needs, which `std::process::Command` doesn't do:
//!
//! - **Job Object with `KILL_ON_JOB_CLOSE`**: the core (and whatever it creates)
//!   dies when the shell closes the job, even if the shell crashes. No core is
//!   left orphaned running in the background.
//! - **Inheritance of the requested handles only** (`PROC_THREAD_ATTRIBUTE_HANDLE_LIST`):
//!   `Command` inherits every inheritable handle open in the process at that
//!   moment (from another thread, from another core). Here the child gets only
//!   the input region, the frame region, the event and the three pipes.
//! - No console window (`CREATE_NO_WINDOW`).
//!
//! The process is created suspended, joins the job and only then runs, so there
//! is no window of time in which it is outside the job.

#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::FromRawHandle;
use std::path::Path;

use core::ffi::c_void;
use core::ptr;

use crate::win::HANDLE;

#[repr(C)]
struct SECURITY_ATTRIBUTES {
    nLength: u32,
    lpSecurityDescriptor: *mut c_void,
    bInheritHandle: i32,
}

#[repr(C)]
struct STARTUPINFOW {
    cb: u32,
    lpReserved: *mut u16,
    lpDesktop: *mut u16,
    lpTitle: *mut u16,
    dwX: u32,
    dwY: u32,
    dwXSize: u32,
    dwYSize: u32,
    dwXCountChars: u32,
    dwYCountChars: u32,
    dwFillAttribute: u32,
    dwFlags: u32,
    wShowWindow: u16,
    cbReserved2: u16,
    lpReserved2: *mut u8,
    hStdInput: HANDLE,
    hStdOutput: HANDLE,
    hStdError: HANDLE,
}

#[repr(C)]
struct STARTUPINFOEXW {
    StartupInfo: STARTUPINFOW,
    lpAttributeList: *mut c_void,
}

#[repr(C)]
struct PROCESS_INFORMATION {
    hProcess: HANDLE,
    hThread: HANDLE,
    dwProcessId: u32,
    dwThreadId: u32,
}

#[repr(C)]
#[derive(Default)]
struct JOBOBJECT_BASIC_LIMIT_INFORMATION {
    PerProcessUserTimeLimit: i64,
    PerJobUserTimeLimit: i64,
    LimitFlags: u32,
    MinimumWorkingSetSize: usize,
    MaximumWorkingSetSize: usize,
    ActiveProcessLimit: u32,
    Affinity: usize,
    PriorityClass: u32,
    SchedulingClass: u32,
}

#[repr(C)]
#[derive(Default)]
struct IO_COUNTERS([u64; 6]);

#[repr(C)]
#[derive(Default)]
struct JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
    BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION,
    IoInfo: IO_COUNTERS,
    ProcessMemoryLimit: usize,
    JobMemoryLimit: usize,
    PeakProcessMemoryUsed: usize,
    PeakJobMemoryUsed: usize,
}

const HANDLE_FLAG_INHERIT: u32 = 1;
const STARTF_USESTDHANDLES: u32 = 0x100;
const CREATE_SUSPENDED: u32 = 0x4;
const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x8_0000;
const PROC_THREAD_ATTRIBUTE_HANDLE_LIST: usize = 0x2_0002;
const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;
const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS: i32 = 9;
const STILL_ACTIVE: u32 = 259;
const INFINITE: u32 = u32::MAX;

#[allow(non_snake_case)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreatePipe(read: *mut HANDLE, write: *mut HANDLE, attrs: *const SECURITY_ATTRIBUTES, size: u32) -> i32;
    fn SetHandleInformation(handle: HANDLE, mask: u32, flags: u32) -> i32;
    fn InitializeProcThreadAttributeList(list: *mut c_void, count: u32, flags: u32, size: *mut usize) -> i32;
    fn UpdateProcThreadAttribute(
        list: *mut c_void,
        flags: u32,
        attribute: usize,
        value: *const c_void,
        size: usize,
        previous: *mut c_void,
        return_size: *mut usize,
    ) -> i32;
    fn DeleteProcThreadAttributeList(list: *mut c_void);
    fn CreateProcessW(
        app: *const u16,
        cmdline: *mut u16,
        process_attrs: *const SECURITY_ATTRIBUTES,
        thread_attrs: *const SECURITY_ATTRIBUTES,
        inherit: i32,
        flags: u32,
        env: *const c_void,
        cwd: *const u16,
        startup: *const STARTUPINFOEXW,
        info: *mut PROCESS_INFORMATION,
    ) -> i32;
    fn CreateJobObjectW(attrs: *const SECURITY_ATTRIBUTES, name: *const u16) -> HANDLE;
    fn SetInformationJobObject(job: HANDLE, class: i32, info: *const c_void, size: u32) -> i32;
    fn AssignProcessToJobObject(job: HANDLE, process: HANDLE) -> i32;
    fn ResumeThread(thread: HANDLE) -> u32;
    fn TerminateProcess(process: HANDLE, code: u32) -> i32;
    fn GetExitCodeProcess(process: HANDLE, code: *mut u32) -> i32;
    fn WaitForSingleObject(handle: HANDLE, ms: u32) -> u32;
    fn CloseHandle(handle: HANDLE) -> i32;
}

/// A handle that closes itself (so it doesn't leak on error paths).
struct Owned(HANDLE);

impl Owned {
    fn take(mut self) -> HANDLE {
        core::mem::replace(&mut self.0, 0)
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: our handle, still open.
            unsafe { CloseHandle(self.0) };
        }
    }
}

fn last_error<T>() -> io::Result<T> {
    Err(io::Error::last_os_error())
}

/// Pipe with the child's end inheritable and ours not. `child_reads`: the child
/// reads (stdin) or writes (stdout/stderr).
fn pipe(child_reads: bool) -> io::Result<(Owned, Owned)> {
    let attrs = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: ptr::null_mut(),
        bInheritHandle: 1,
    };
    let (mut r, mut w) = (0, 0);
    // SAFETY: valid pointers; the handles become Owned right away.
    if unsafe { CreatePipe(&mut r, &mut w, &attrs, 0) } == 0 {
        return last_error();
    }
    let (r, w) = (Owned(r), Owned(w));
    let (child, ours) = if child_reads { (r, w) } else { (w, r) };
    // SAFETY: our handle.
    if unsafe { SetHandleInformation(ours.0, HANDLE_FLAG_INHERIT, 0) } == 0 {
        return last_error();
    }
    Ok((child, ours))
}

/// Puts an argument on the command line the way the CRT (and
/// `CommandLineToArgvW`) splits it back.
pub fn quote_arg(arg: &OsStr, out: &mut Vec<u16>) {
    let wide: Vec<u16> = arg.encode_wide().collect();
    let needs = wide.is_empty() || wide.iter().any(|&c| c == b' ' as u16 || c == b'\t' as u16 || c == b'"' as u16);
    if !needs {
        out.extend_from_slice(&wide);
        return;
    }
    out.push(b'"' as u16);
    let mut backslashes = 0usize;
    for &c in &wide {
        if c == b'\\' as u16 {
            backslashes += 1;
            continue;
        }
        if c == b'"' as u16 {
            // Backslashes before quotes are doubled, and the quote gets a backslash.
            out.extend(std::iter::repeat_n(b'\\' as u16, backslashes * 2 + 1));
        } else {
            out.extend(std::iter::repeat_n(b'\\' as u16, backslashes));
        }
        backslashes = 0;
        out.push(c);
    }
    // Backslashes at the end, before the closing quote, are doubled too.
    out.extend(std::iter::repeat_n(b'\\' as u16, backslashes * 2));
    out.push(b'"' as u16);
}

/// The core process. Closing it (Drop) closes the job, which kills the core if it
/// is still alive: whoever wants a clean exit sends `quit` and calls [`wait`](Self::wait) first.
pub struct CoreProcess {
    process: HANDLE,
    job: HANDLE,
    pub pid: u32,
    /// Our end of the core's stdin (commands).
    pub stdin: Option<File>,
    /// Our end of the core's stdout (replies). Read it on a thread.
    pub stdout: Option<File>,
    /// Our end of the core's stderr (log). It has to be read (or the core
    /// blocks when the pipe fills up).
    pub stderr: Option<File>,
}

// SAFETY: process and job handles can be used from any thread.
unsafe impl Send for CoreProcess {}
unsafe impl Sync for CoreProcess {}

impl CoreProcess {
    /// Starts `exe args...`. `inherit` are the handles the child should inherit
    /// (already inheritable, e.g. `SharedFrames::share(true)`); the caller closes
    /// its copies afterwards.
    pub fn spawn(exe: &Path, args: &[&OsStr], inherit: &[HANDLE]) -> io::Result<CoreProcess> {
        let (stdin_child, stdin_ours) = pipe(true)?;
        let (stdout_child, stdout_ours) = pipe(false)?;
        let (stderr_child, stderr_ours) = pipe(false)?;

        let mut handles: Vec<HANDLE> = inherit.to_vec();
        handles.extend([stdin_child.0, stdout_child.0, stderr_child.0]);

        // SAFETY: documented InitializeProcThreadAttributeList sequence
        // (query the size, allocate, initialize); `handles` lives until
        // CreateProcessW, and the list is deleted at the end.
        unsafe {
            let mut size = 0usize;
            InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &mut size);
            let mut list = vec![0u64; size.div_ceil(8)];
            let list_ptr = list.as_mut_ptr().cast::<c_void>();
            if InitializeProcThreadAttributeList(list_ptr, 1, 0, &mut size) == 0 {
                return last_error();
            }
            struct ListGuard(*mut c_void);
            impl Drop for ListGuard {
                fn drop(&mut self) {
                    // SAFETY: list initialized above.
                    unsafe { DeleteProcThreadAttributeList(self.0) };
                }
            }
            let _guard = ListGuard(list_ptr);
            if UpdateProcThreadAttribute(
                list_ptr,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
                handles.as_ptr().cast(),
                handles.len() * size_of::<HANDLE>(),
                ptr::null_mut(),
                ptr::null_mut(),
            ) == 0
            {
                return last_error();
            }

            let mut cmdline = Vec::new();
            quote_arg(exe.as_os_str(), &mut cmdline);
            for arg in args {
                cmdline.push(b' ' as u16);
                quote_arg(arg, &mut cmdline);
            }
            cmdline.push(0);
            let exe_w: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();

            let mut startup: STARTUPINFOEXW = core::mem::zeroed();
            startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
            startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
            startup.StartupInfo.hStdInput = stdin_child.0;
            startup.StartupInfo.hStdOutput = stdout_child.0;
            startup.StartupInfo.hStdError = stderr_child.0;
            startup.lpAttributeList = list_ptr;

            let job = Owned(CreateJobObjectW(ptr::null(), ptr::null()));
            if job.0 == 0 {
                return last_error();
            }
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                job.0,
                JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS,
                (&raw const limits).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            ) == 0
            {
                return last_error();
            }

            let mut info: PROCESS_INFORMATION = core::mem::zeroed();
            if CreateProcessW(
                exe_w.as_ptr(),
                cmdline.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                1, // inherit, but only the list above
                CREATE_SUSPENDED | EXTENDED_STARTUPINFO_PRESENT | crate::win::CREATE_NO_WINDOW,
                ptr::null(),
                ptr::null(),
                &startup,
                &mut info,
            ) == 0
            {
                return last_error();
            }
            let process = Owned(info.hProcess);
            let thread = Owned(info.hThread);
            if AssignProcessToJobObject(job.0, process.0) == 0 {
                let err = io::Error::last_os_error();
                TerminateProcess(process.0, 1);
                return Err(err);
            }
            ResumeThread(thread.0);
            drop(thread);
            // The child's ends close here (Drop): only the child has them now,
            // and EOF arrives when it exits.
            drop((stdin_child, stdout_child, stderr_child));

            Ok(CoreProcess {
                process: process.take(),
                job: job.take(),
                pid: info.dwProcessId,
                stdin: Some(File::from_raw_handle(stdin_ours.take() as _)),
                stdout: Some(File::from_raw_handle(stdout_ours.take() as _)),
                stderr: Some(File::from_raw_handle(stderr_ours.take() as _)),
            })
        }
    }

    /// Exit code, if it has already exited.
    pub fn try_wait(&self) -> io::Result<Option<u32>> {
        let mut code = 0u32;
        // SAFETY: our handle.
        if unsafe { GetExitCodeProcess(self.process, &mut code) } == 0 {
            return last_error();
        }
        // STILL_ACTIVE can also be a real exit code: check the handle.
        // SAFETY: same as above.
        if code == STILL_ACTIVE && unsafe { WaitForSingleObject(self.process, 0) } != 0 {
            return Ok(None);
        }
        Ok(Some(code))
    }

    /// Waits for it to exit and returns the exit code.
    pub fn wait(&self) -> io::Result<u32> {
        // SAFETY: our handle.
        unsafe { WaitForSingleObject(self.process, INFINITE) };
        self.try_wait().map(|c| c.unwrap_or(STILL_ACTIVE))
    }

    pub fn kill(&self) {
        // SAFETY: our handle; killing a process that already exited just fails.
        unsafe { TerminateProcess(self.process, 1) };
    }

    pub fn process_handle(&self) -> HANDLE {
        self.process
    }
}

impl Drop for CoreProcess {
    fn drop(&mut self) {
        // SAFETY: our handles. Closing the job kills whatever is still alive in it.
        unsafe {
            CloseHandle(self.job);
            CloseHandle(self.process);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn quoted(arg: &str) -> String {
        let mut v = Vec::new();
        quote_arg(OsStr::new(arg), &mut v);
        String::from_utf16(&v).unwrap()
    }

    #[test]
    fn quoting_follows_the_crt_rules() {
        assert_eq!(quoted("simples"), "simples");
        assert_eq!(quoted(""), "\"\"");
        assert_eq!(quoted(r"C:\Program Files\x.dll"), r#""C:\Program Files\x.dll""#);
        assert_eq!(quoted(r#"a"b"#), r#""a\"b""#);
        assert_eq!(quoted(r"C:\pasta com espaço\"), r#""C:\pasta com espaço\\""#);
        assert_eq!(quoted(r#"x\"y z"#), r#""x\\\"y z""#);
    }

    fn cmd() -> std::path::PathBuf {
        std::path::PathBuf::from(std::env::var_os("ComSpec").unwrap_or_else(|| r"C:\Windows\System32\cmd.exe".into()))
    }

    #[test]
    fn runs_with_pipes_and_exit_code() {
        let mut p = CoreProcess::spawn(&cmd(), &[OsStr::new("/c"), OsStr::new("echo oi& exit 7")], &[]).unwrap();
        drop(p.stdin.take());
        let mut out = String::new();
        p.stdout.take().unwrap().read_to_string(&mut out).unwrap();
        assert_eq!(out.trim(), "oi");
        assert_eq!(p.wait().unwrap(), 7);
    }

    #[test]
    fn closing_the_job_kills_the_core() {
        // `more` keeps waiting on stdin, which never closes.
        let mut p = CoreProcess::spawn(&cmd(), &[OsStr::new("/c"), OsStr::new("more")], &[]).unwrap();
        p.stdin.as_mut().unwrap().write_all(b"x\r\n").unwrap();
        assert_eq!(p.try_wait().unwrap(), None, "still alive");
        // Copy of the process handle to watch it die after the Drop.
        let me = unsafe { anyconsole_ipc_current_process() };
        let mut dup: HANDLE = 0;
        // SAFETY: duplicating one of our handles.
        assert_ne!(unsafe { DuplicateHandle(me, p.process_handle(), me, &mut dup, 0, 0, 2) }, 0);
        drop(p);
        // SAFETY: `dup` is ours.
        assert_eq!(unsafe { WaitForSingleObject(dup, 5000) }, 0, "closing the job killed the core");
        unsafe { CloseHandle(dup) };
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        #[link_name = "GetCurrentProcess"]
        fn anyconsole_ipc_current_process() -> HANDLE;
        fn DuplicateHandle(sp: HANDLE, s: HANDLE, tp: HANDLE, t: *mut HANDLE, access: u32, inherit: i32, opts: u32) -> i32;
    }
}
