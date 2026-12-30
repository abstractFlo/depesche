//! What is installed, as the inner installer registers it for Windows' list of apps.

use std::io::Result;
use std::path::PathBuf;
use std::process::Command;
use std::{env, fs};

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};

use crate::UNINSTALL;

const REGISTRATION: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Depesche";
const APP: &str = "Depesche.exe";
/// apps/desktop/installer-hooks.nsh deletes it with the app.
const SETUP: &str = "setup.exe";
const UNINSTALLER: &str = "uninstall.exe";

pub struct Installation {
    folder: PathBuf,
    pub version: String,
}

impl Installation {
    pub fn find() -> Result<Self> {
        let registration = RegKey::predef(HKEY_CURRENT_USER).open_subkey(REGISTRATION)?;
        let folder: String = registration.get_value("InstallLocation")?;
        Ok(Self { folder: folder.trim_matches('"').into(), version: registration.get_value("DisplayVersion")? })
    }

    pub fn folder(&self) -> &PathBuf {
        &self.folder
    }

    pub fn app(&self) -> Command {
        Command::new(self.folder.join(APP))
    }

    pub fn uninstaller(&self) -> PathBuf {
        self.folder.join(UNINSTALLER)
    }

    /// Makes Windows open this program's window to remove the app. Without a window, the inner uninstaller still does it.
    pub fn use_own_uninstaller(&self) -> Result<()> {
        let setup = self.folder.join(SETUP);
        fs::copy(env::current_exe()?, &setup)?;
        let registration = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(REGISTRATION, KEY_SET_VALUE)?;
        registration.set_value("QuietUninstallString", &format!(r#""{}" /S"#, self.uninstaller().display()))?;
        registration.set_value("UninstallString", &format!(r#""{}" {UNINSTALL}"#, setup.display()))
    }
}
