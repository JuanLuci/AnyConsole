//! Ícone do `anyconsole.exe` (o que o Explorer e o atalho mostram).

fn main() {
    println!("cargo:rerun-if-changed=assets/anyconsole.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/anyconsole.ico");
        res.set("FileDescription", "AnyConsole");
        res.set("ProductName", "AnyConsole");
        if let Err(e) = res.compile() {
            // Sem o rc.exe do Windows SDK o exe sai sem ícone, mas sai.
            println!("cargo:warning=ícone não embutido: {e}");
        }
    }
}
