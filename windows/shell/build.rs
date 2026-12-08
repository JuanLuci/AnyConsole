//! Icon of `anyconsole.exe` (what Explorer and the shortcut show).

fn main() {
    println!("cargo:rerun-if-changed=assets/anyconsole.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/anyconsole.ico");
        res.set("FileDescription", "AnyConsole");
        res.set("ProductName", "AnyConsole");
        if let Err(e) = res.compile() {
            // Without the Windows SDK's rc.exe the exe comes out without an icon, but it builds.
            println!("cargo:warning=ícone não embutido: {e}");
        }
    }
}
