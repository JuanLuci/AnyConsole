//! Baixar cores sem sair do app: a DLL do buildbot do libretro (a mesma que o
//! `package.ps1` empacota) vai pra `%APPDATA%\AnyConsole\cores`, que o scan já
//! lê. Usa o `curl.exe` e o `tar.exe` do próprio Windows (10 1803 em diante),
//! sem dependência nova.
//!
//! A troca é atômica: baixa e extrai numa pasta temporária, e só no fim põe a
//! DLL no lugar. Com o core aberto num jogo o Windows não deixa trocar, e a
//! versão antiga continua lá.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Onde fica a DLL de um core no buildbot (`file` sem `.dll`).
pub fn url(file: &str) -> String {
    format!("https://buildbot.libretro.com/nightly/windows/x86_64/latest/{file}.dll.zip")
}

/// Baixa e instala `file`.dll em `dest`. Bloqueia: chamar fora da thread da interface.
pub fn install(file: &str, dest: &Path, work: &Path) -> Result<PathBuf, String> {
    let tmp = work.join(format!("core-{file}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| format!("não deu pra criar {}: {e}", tmp.display()))?;
    let r = install_in(file, dest, &tmp);
    let _ = std::fs::remove_dir_all(&tmp);
    r
}

fn install_in(file: &str, dest: &Path, tmp: &Path) -> Result<PathBuf, String> {
    let zip = tmp.join(format!("{file}.dll.zip"));
    run(Command::new(system_tool("curl.exe")).args(["-L", "-f", "-s", "-S", "--retry", "2", "-o"]).arg(&zip).arg(url(file)))
        .map_err(|e| format!("download de {file} falhou: {e}"))?;
    let out = tmp.join("x");
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    run(Command::new(system_tool("tar.exe")).arg("-xf").arg(&zip).arg("-C").arg(&out))
        .map_err(|e| format!("não deu pra abrir o zip de {file}: {e}"))?;
    let dll_name = format!("{file}.dll");
    let dll = out.join(&dll_name);
    if !dll.is_file() {
        return Err(format!("o zip de {file} não tem {dll_name}"));
    }
    place(&dll, dest, &dll_name)
}

/// Põe a DLL nova no lugar; a antiga só sai depois que a nova entrou.
fn place(dll: &Path, dest: &Path, name: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dest).map_err(|e| format!("não deu pra criar {}: {e}", dest.display()))?;
    let target = dest.join(name);
    let old = dest.join(format!("{name}.old"));
    let _ = std::fs::remove_file(&old);
    if target.exists() {
        std::fs::rename(&target, &old).map_err(|_| format!("{name} está em uso: feche o jogo e tente de novo"))?;
    }
    // copy em vez de rename: a pasta temporária pode estar em outro volume.
    if let Err(e) = std::fs::copy(dll, &target) {
        let _ = std::fs::rename(&old, &target);
        return Err(format!("não deu pra gravar {}: {e}", target.display()));
    }
    let _ = std::fs::remove_file(&old);
    Ok(target)
}

/// Remove um core baixado (só os da pasta do usuário).
pub fn remove(file: &str, dest: &Path) -> Result<(), String> {
    let target = dest.join(format!("{file}.dll"));
    std::fs::remove_file(&target).map_err(|_| format!("{file}.dll está em uso ou não existe"))
}

/// `curl.exe`/`tar.exe` do System32, não um do PATH com o mesmo nome.
fn system_tool(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let p = root.join("System32").join(name);
    if p.is_file() { p } else { PathBuf::from(name) }
}

fn run(cmd: &mut Command) -> Result<(), String> {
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
        Err(if err.is_empty() { format!("saiu com {}", out.status) } else { err })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let t = place(&new, &dest, "x_libretro.dll").unwrap();
        assert_eq!(std::fs::read(&t).unwrap(), b"v1");
        std::fs::write(&new, b"v2").unwrap();
        place(&new, &dest, "x_libretro.dll").unwrap();
        assert_eq!(std::fs::read(&t).unwrap(), b"v2");
        assert!(!dest.join("x_libretro.dll.old").exists());
        // Arquivo novo que não existe: a cópia falha e a versão antiga volta.
        assert!(place(&d.join("nada.dll"), &dest, "x_libretro.dll").is_err());
        assert_eq!(std::fs::read(&t).unwrap(), b"v2");
        remove("x_libretro", &dest).unwrap();
        assert!(!t.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Baixa de verdade (rede): `cargo test -- --ignored store_downloads`.
    #[test]
    #[ignore]
    fn store_downloads_a_real_core() {
        let d = temp("real");
        let p = install("sameboy_libretro", &d.join("cores"), &d).unwrap();
        let bytes = std::fs::read(&p).unwrap();
        assert_eq!(&bytes[..2], b"MZ");
        let _ = std::fs::remove_dir_all(&d);
    }
}
