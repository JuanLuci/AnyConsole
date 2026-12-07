// SPDX-License-Identifier: MIT
fn main() {
    println!("cargo::rerun-if-changed=csrc/log.c");
    // O shim de log entra em todos os alvos: o env.rs serve ao host do
    // Android e ao corehost do Windows (no MSVC, o cc acha o cl.exe sozinho).
    cc::Build::new().file("csrc/log.c").opt_level(2).compile("anyconsole_retro_log");

    // RetroAchievements (rcheevos, em rcheevos/) só no host do Android.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo::rerun-if-changed=csrc/cheevos.c");
        println!("cargo::rerun-if-changed=rcheevos");
        let mut b = cc::Build::new();
        b.file("csrc/cheevos.c")
            .include("csrc/include")
            .include("rcheevos/include")
            .include("rcheevos/src")
            .define("RC_CLIENT_SUPPORTS_HASH", None)
            .opt_level(2)
            .warnings(false);
        for dir in ["rcheevos/src", "rcheevos/src/rapi", "rcheevos/src/rcheevos", "rcheevos/src/rhash"] {
            for entry in std::fs::read_dir(dir).expect("rcheevos") {
                let path = entry.expect("rcheevos").path();
                if path.extension().is_some_and(|e| e == "c") {
                    b.file(path);
                }
            }
        }
        b.compile("anyconsole_rcheevos");
    }
}
