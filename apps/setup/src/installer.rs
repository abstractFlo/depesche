use std::io::{Error, Result};
use std::path::PathBuf;
use std::process::{Command, id};
use std::{env, fs};

use tauri::{AppHandle, Manager};
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

const INSTALLER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/installer.exe"));
/// Written by the installer, for Windows' list of apps.
const REGISTRATION: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Depesche";
const EXECUTABLE: &str = "Depesche.exe";
const DESKTOP_ICON: &str = "Depesche.lnk";
const SILENT: &str = "/S";

pub fn installed_version() -> Option<String> {
    registered("DisplayVersion").ok()
}

/// Installs, or updates what is there. A running app is closed.
pub fn run() -> Result<()> {
    launch(&[SILENT])
}

pub fn run_with_its_own_window() -> Result<()> {
    launch(&[])
}

pub fn open_app() -> Result<()> {
    let folder = registered("InstallLocation")?;
    Command::new(PathBuf::from(folder.trim_matches('"')).join(EXECUTABLE)).spawn().map(drop)
}

pub fn desktop_icon(app: &AppHandle) -> Option<PathBuf> {
    app.path().desktop_dir().ok().map(|desktop| desktop.join(DESKTOP_ICON))
}

/// Without a window of its own, the installer always puts an icon there.
pub fn remove_desktop_icon(app: &AppHandle) -> Result<()> {
    match desktop_icon(app) {
        Some(icon) if icon.exists() => fs::remove_file(icon),
        _ => Ok(()),
    }
}

fn registered(name: &str) -> Result<String> {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(REGISTRATION)?.get_value(name)
}

fn launch(arguments: &[&str]) -> Result<()> {
    let folder = env::temp_dir().join(format!("depesche-installer-{}", id()));
    // fails if it exists: nobody else may have put anything there
    fs::create_dir(&folder)?;
    let result = launch_in(&folder.join("installer.exe"), arguments);
    let _ = fs::remove_dir_all(&folder);
    result
}

fn launch_in(program: &PathBuf, arguments: &[&str]) -> Result<()> {
    fs::write(program, INSTALLER)?;
    let status = Command::new(program).args(arguments).status()?;
    if status.success() { Ok(()) } else { Err(Error::other(format!("Rückgabewert {}", status.code().unwrap_or(-1)))) }
}
