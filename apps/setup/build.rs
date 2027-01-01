use std::path::PathBuf;
use std::{env, fs};

/// The installer that Tauri's bundler made; scripts/installer.mjs gives its path.
const INSTALLER: &str = "DEPESCHE_INSTALLER";

fn main() {
    println!("cargo:rerun-if-env-changed={INSTALLER}");
    let embedded = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets it")).join("installer.exe");
    match env::var_os(INSTALLER) {
        Some(installer) => {
            println!("cargo:rerun-if-changed={}", installer.display());
            fs::copy(&installer, embedded).expect("the installer cannot be read");
        }
        // enough to compile and to look at the window; installing fails
        None => fs::write(embedded, []).expect("the build folder is writable"),
    }
    // as in apps/desktop/build.rs
    if env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc") {
        println!("cargo:rustc-link-arg-bins=/ignore:4099");
        // The setup starts in the downloads folder, where a website can have put a DLL beside it. This is
        // LOAD_LIBRARY_SEARCH_SYSTEM32: Windows takes its DLLs from its own folder only.
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    tauri_build::build();
}
