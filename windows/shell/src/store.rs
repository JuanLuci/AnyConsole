//! Downloading cores without leaving the app: the DLL from the libretro buildbot
//! (the same one `package.ps1` packages) goes to `%APPDATA%\AnyConsole\cores`,
//! which the scan already reads. Uses Windows' own `curl.exe` and `tar.exe`
//! (10 1803 onwards), no new dependency.
//!
//! The swap is atomic: download and extract into a temporary folder, and only
//! at the end put the DLL in place. With the core open in a game Windows won't
//! allow the swap, and the old version stays there.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::i18n::Strings;

/// Where a core's DLL lives on the buildbot (`file` without `.dll`).
pub fn url(file: &str) -> String {
    format!("https://buildbot.libretro.com/nightly/windows/x86_64/latest/{file}.dll.zip")
}

/// Downloads and installs `file`.dll into `dest`. Blocks: call it off the UI thread.
/// Errors come in `t`'s language.
pub fn install(t: &Strings, file: &str, dest: &Path, work: &Path) -> Result<PathBuf, String> {
    let tmp = work.join(format!("core-{file}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| (t.err_create)(&tmp.display().to_string(), &e.to_string()))?;
    let r = install_in(t, file, dest, &tmp);
    let _ = std::fs::remove_dir_all(&tmp);
    r
}

fn install_in(t: &Strings, file: &str, dest: &Path, tmp: &Path) -> Result<PathBuf, String> {
    let zip = tmp.join(format!("{file}.dll.zip"));
    run(t, Command::new(system_tool("curl.exe")).args(["-L", "-f", "-s", "-S", "--retry", "2", "-o"]).arg(&zip).arg(url(file)))
        .map_err(|e| (t.err_download)(file, &e))?;
    let out = tmp.join("x");
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    run(t, Command::new(system_tool("tar.exe")).arg("-xf").arg(&zip).arg("-C").arg(&out))
        .map_err(|e| (t.err_unzip)(file, &e))?;
    let dll_name = format!("{file}.dll");
    let dll = out.join(&dll_name);
    if !dll.is_file() {
        return Err((t.err_zip_without)(file, &dll_name));
    }
    place(t, &dll, dest, &dll_name)
}

/// Puts the new DLL in place; the old one only goes after the new one is in.
fn place(t: &Strings, dll: &Path, dest: &Path, name: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dest).map_err(|e| (t.err_create)(&dest.display().to_string(), &e.to_string()))?;
    let target = dest.join(name);
    let old = dest.join(format!("{name}.old"));
    let _ = std::fs::remove_file(&old);
    if target.exists() {
        std::fs::rename(&target, &old).map_err(|_| (t.err_dll_in_use)(name))?;
    }
    // copy instead of rename: the temporary folder may be on another volume.
    if let Err(e) = std::fs::copy(dll, &target) {
        let _ = std::fs::rename(&old, &target);
        return Err((t.err_write)(&target.display().to_string(), &e.to_string()));
    }
    let _ = std::fs::remove_file(&old);
    Ok(target)
}

/// Removes a downloaded core (only the ones in the user's folder).
pub fn remove(t: &Strings, file: &str, dest: &Path) -> Result<(), String> {
    let target = dest.join(format!("{file}.dll"));
    std::fs::remove_file(&target).map_err(|_| (t.err_dll_gone)(file))
}

/// `curl.exe`/`tar.exe` from System32, not one on the PATH with the same name.
fn system_tool(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let p = root.join("System32").join(name);
    if p.is_file() { p } else { PathBuf::from(name) }
}

fn run(t: &Strings, cmd: &mut Command) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() { (t.err_exited)(&out.status.to_string()) } else { err })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::PT;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("anyconsole-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn url_points_at_the_buildbot() {
        assert_eq!(
            url("mgba_libretro"),
            "https://buildbot.libretro.com/nightly/windows/x86_64/latest/mgba_libretro.dll.zip"
        );
    }

    #[test]
    fn place_replaces_and_keeps_the_old_one_on_failure() {
        let d = temp("place");
        let dest = d.join("cores");
        let new = d.join("new.dll");
        std::fs::write(&new, b"v1").unwrap();
        let t = place(&PT, &new, &dest, "x_libretro.dll").unwrap();
        assert_eq!(std::fs::read(&t).unwrap(), b"v1");
        std::fs::write(&new, b"v2").unwrap();
        place(&PT, &new, &dest, "x_libretro.dll").unwrap();
        assert_eq!(std::fs::read(&t).unwrap(), b"v2");
        assert!(!dest.join("x_libretro.dll.old").exists());
        // New file that doesn't exist: the copy fails and the old version comes back.
        assert!(place(&PT, &d.join("nada.dll"), &dest, "x_libretro.dll").is_err());
        assert_eq!(std::fs::read(&t).unwrap(), b"v2");
        remove(&PT, "x_libretro", &dest).unwrap();
        assert!(!t.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Real download (network): `cargo test -- --ignored store_downloads`.
    #[test]
    #[ignore]
    fn store_downloads_a_real_core() {
        let d = temp("real");
        let p = install(&PT, "sameboy_libretro", &d.join("cores"), &d).unwrap();
        let bytes = std::fs::read(&p).unwrap();
        assert_eq!(&bytes[..2], b"MZ");
        let _ = std::fs::remove_dir_all(&d);
    }
}
