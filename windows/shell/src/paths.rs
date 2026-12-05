//! Onde ficam as coisas: dados do usuário em `%APPDATA%\AnyConsole`, o
//! corehost e os cores ao lado do `anyconsole.exe`. Em desenvolvimento (rodando
//! de `windows/shell/target/...`), também acha o corehost do `runtime` e os
//! cores do repositório e do `AnyConsole-deps`.

use std::path::{Path, PathBuf};

pub fn data_dir() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("AnyConsole")
}

pub fn library_file() -> PathBuf {
    data_dir().join("library.json")
}

pub fn theme_file() -> PathBuf {
    data_dir().join("theme.json")
}

pub fn save_dir() -> PathBuf {
    data_dir().join("saves")
}

pub fn system_dir() -> PathBuf {
    data_dir().join("system")
}

pub fn states_dir() -> PathBuf {
    data_dir().join("states")
}

/// Pasta de cores do usuário (sempre gravável, ao contrário da do exe
/// quando ele fica em Arquivos de Programas).
pub fn user_cores_dir() -> PathBuf {
    data_dir().join("cores")
}

fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from("."))
}

/// Raiz do repositório quando o exe roda de `windows/shell/target/<perfil>/`.
fn repo_root() -> Option<PathBuf> {
    let dir = exe_dir();
    let root = dir.ancestors().nth(4)?.to_path_buf();
    root.join("runtime").is_dir().then_some(root)
}

pub fn corehost() -> Option<PathBuf> {
    let name = "anyconsole-corehost.exe";
    let mut candidates = vec![exe_dir().join(name)];
    if let Some(p) = std::env::var_os("ANYCONSOLE_COREHOST") {
        candidates.insert(0, PathBuf::from(p));
    }
    if let Some(root) = repo_root() {
        candidates.push(root.join("runtime").join("target").join("release").join(name));
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// Pastas onde procurar emuladores externos (Cemu, RPCS3...), cada um na
/// própria subpasta ou solto, na ordem de preferência.
pub fn emulator_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(list) = std::env::var_os("ANYCONSOLE_EMULATORS") {
        dirs.extend(std::env::split_paths(&list));
    }
    dirs.push(exe_dir().join("emulators"));
    dirs.push(data_dir().join("emulators"));
    if let Some(parent) = repo_root().as_deref().and_then(Path::parent) {
        dirs.push(parent.join("AnyConsole-deps").join("emulators"));
    }
    dirs
}

/// Pastas onde procurar DLLs de core, na ordem de preferência.
pub fn core_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(list) = std::env::var_os("ANYCONSOLE_CORES") {
        dirs.extend(std::env::split_paths(&list));
    }
    dirs.push(exe_dir().join("cores"));
    dirs.push(data_dir().join("cores"));
    if let Some(root) = repo_root() {
        dirs.push(root.join("windows").join("cores").join("mgba").join("bin"));
        if let Some(parent) = root.parent() {
            dirs.push(parent.join("AnyConsole-deps").join("downloads").join("buildbot-win64"));
        }
    }
    dirs
}
