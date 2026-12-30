fn main() {
    // lld-link misses the debug info of Microsoft's own runtime, which nobody needs here (LNK4099)
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc") {
        println!("cargo:rustc-link-arg-bins=/ignore:4099");
    }
    tauri_build::build();
}
