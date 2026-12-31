//! Where the app goes.

use std::fs::{self, File};
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::process::id;

/// The product name in apps/desktop/tauri.conf.json.
pub const NAME: &str = "Depesche";

/// The app gets a folder of its own: removing it deletes files by name, which must not hit anyone else's.
pub fn own_folder(picked: PathBuf) -> PathBuf {
    if picked.file_name().is_some_and(|name| name.eq_ignore_ascii_case(NAME)) { picked } else { picked.join(NAME) }
}

/// The inner installer reports success even where it may not write, so this is tried first. Leaves things as they were.
pub fn check_writable(folder: &Path) -> Result<()> {
    let missing: Vec<&Path> = folder.ancestors().take_while(|part| !part.exists()).collect();
    let probe = folder.join(format!("depesche-probe-{}", id()));
    let written = fs::create_dir_all(folder).and_then(|()| File::create_new(&probe).map(drop)).and_then(|()| fs::remove_file(&probe));
    for part in missing {
        let _ = fs::remove_dir(part);
    }
    written.map_err(|_| Error::other("kein Schreibzugriff auf diesen Ordner"))
}

pub fn is_same(one: &Path, other: &Path) -> bool {
    let lower = |path: &Path| path.to_string_lossy().to_lowercase();
    lower(one) == lower(other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_gets_a_folder_of_its_own() {
        assert_eq!(own_folder(r"D:\Programme".into()), Path::new(r"D:\Programme\Depesche"));
        assert_eq!(own_folder(r"D:\depesche".into()), Path::new(r"D:\depesche"));
    }
}
