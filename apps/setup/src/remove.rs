use std::fs;
use std::io::{ErrorKind, Result};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use tauri::{AppHandle, Error, Manager};

use crate::installation::Installation;
use crate::run;

/// The identifier in apps/desktop/tauri.conf.json, which names the folder of the app's data.
const APP_DATA: &str = "dev.abstractflo.depesche";
/// Understood by apps/desktop/src/main.rs.
const FORGET_PASSWORDS: &str = "--forget-passwords";
const ATTEMPTS: u32 = 20;
const PAUSE: Duration = Duration::from_millis(250);

/// Removes the app, and with `with_data` also accounts, passwords and messages. A running app is closed.
pub fn remove(app: &AppHandle, with_data: bool) -> Result<()> {
    let installation = Installation::find()?;
    let folder = installation.folder();
    if with_data {
        run(installation.app().arg(FORGET_PASSWORDS))?;
    }
    let mut uninstaller = Command::new(installation.uninstaller());
    uninstaller.arg("/S");
    if with_data {
        uninstaller.arg("/DELETEAPPDATA");
    }
    // Told its folder this way, unquoted and last, it works where it is and can be waited for; then it cannot delete itself.
    run(uninstaller.raw_arg(format!("_?={}", folder.display())))?;
    until_gone(|| fs::remove_file(installation.uninstaller()))?;
    // only if empty: whatever else someone put there is not ours
    let _ = fs::remove_dir(folder);
    if with_data {
        let data = app.path().local_data_dir().map_err(from_tauri)?.join(APP_DATA);
        until_gone(|| fs::remove_dir_all(&data))?;
    }
    Ok(())
}

pub fn remove_with_plain_window() -> Result<()> {
    run(&mut Command::new(Installation::find()?.uninstaller()))
}

/// Programs that have just ended may hold their files a little longer.
fn until_gone(delete: impl Fn() -> Result<()>) -> Result<()> {
    for _ in 1..ATTEMPTS {
        match delete() {
            Err(error) if error.kind() != ErrorKind::NotFound => sleep(PAUSE),
            _ => return Ok(()),
        }
    }
    delete()
}

fn from_tauri(error: Error) -> std::io::Error {
    std::io::Error::other(error)
}
