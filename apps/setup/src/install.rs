use std::fs;
use std::io::Result;
use std::path::PathBuf;
use std::process::Command;

use tauri::{AppHandle, Manager};

use crate::installation::Installation;
use crate::run;
use crate::workspace::Workspace;

const INSTALLER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/installer.exe"));
const DESKTOP_ICON: &str = "Depesche.lnk";
const SILENT: &str = "/S";

/// Installs, or updates what is there. A running app is closed.
pub fn install(app: &AppHandle, workspace: &Workspace, with_desktop_icon: bool) -> Result<()> {
    launch(workspace, &[SILENT])?;
    Installation::find()?.use_own_uninstaller()?;
    match desktop_icon(app) {
        // without a window of its own, the inner installer always puts an icon there
        Some(icon) if !with_desktop_icon && icon.exists() => fs::remove_file(icon),
        _ => Ok(()),
    }
}

pub fn install_with_plain_window(workspace: &Workspace) -> Result<()> {
    launch(workspace, &[])
}

pub fn has_desktop_icon(app: &AppHandle) -> bool {
    desktop_icon(app).is_some_and(|icon| icon.exists())
}

fn desktop_icon(app: &AppHandle) -> Option<PathBuf> {
    app.path().desktop_dir().ok().map(|desktop| desktop.join(DESKTOP_ICON))
}

fn launch(workspace: &Workspace, arguments: &[&str]) -> Result<()> {
    let installer = workspace.file("installer.exe");
    fs::write(&installer, INSTALLER)?;
    let result = run(Command::new(&installer).args(arguments));
    let _ = fs::remove_file(&installer);
    result
}
