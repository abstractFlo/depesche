use std::fs;
use std::io::Result;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use tauri::{AppHandle, Manager};

use crate::installation::Installation;
use crate::workspace::Workspace;
use crate::{folder, remove, run};

const INSTALLER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/installer.exe"));
const DESKTOP_ICON: &str = "Depesche.lnk";
const SILENT: &str = "/S";

/// Installs into `target`, or updates what is there; an app in another folder moves. A running app is closed.
pub fn install(app: &AppHandle, workspace: &Workspace, target: &Path, with_desktop_icon: bool) -> Result<()> {
    folder::check_writable(target)?;
    // before the new one is there: the old uninstaller takes the registration with it
    if let Ok(previous) = Installation::find()
        && !folder::is_same(previous.folder(), target)
        && previous.uninstaller().exists()
    {
        remove::remove(app, false)?;
    }
    launch(workspace, &[SILENT], Some(target))?;
    Installation::find()?.use_own_uninstaller()?;
    match desktop_icon(app) {
        // without a window of its own, the inner installer always puts an icon there
        Some(icon) if !with_desktop_icon && icon.exists() => fs::remove_file(icon),
        _ => Ok(()),
    }
}

pub fn install_with_plain_window(workspace: &Workspace) -> Result<()> {
    launch(workspace, &[], None)
}

pub fn has_desktop_icon(app: &AppHandle) -> bool {
    desktop_icon(app).is_some_and(|icon| icon.exists())
}

fn desktop_icon(app: &AppHandle) -> Option<PathBuf> {
    app.path().desktop_dir().ok().map(|desktop| desktop.join(DESKTOP_ICON))
}

fn launch(workspace: &Workspace, arguments: &[&str], target: Option<&Path>) -> Result<()> {
    let installer = workspace.file("installer.exe");
    fs::write(&installer, INSTALLER)?;
    let mut command = Command::new(&installer);
    command.args(arguments);
    if let Some(target) = target {
        // NSIS takes all that follows as the folder: unquoted and last
        command.raw_arg(format!("/D={}", target.display()));
    }
    let result = run(&mut command);
    let _ = fs::remove_file(&installer);
    result
}
