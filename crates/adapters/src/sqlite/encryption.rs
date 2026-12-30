//! SQLCipher encrypts the file, page by page. The key lies in the credential store of Windows.

use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use depesche_application::{Error, Result};
use rusqlite::{Connection, ErrorCode};

use super::failed;

pub type Key = [u8; 32];

/// How a file starts that anyone can read.
const PLAIN: [u8; 16] = *b"SQLite format 3\0";

pub fn open(path: &Path, key: &Key) -> Result<Connection> {
    let connection = Connection::open(path).map_err(failed)?;
    connection.pragma_update(None, "key", literal(key)).map_err(failed)?;
    Ok(connection)
}

/// Whether there is a database that only its key opens.
pub fn is_encrypted(path: &Path) -> Result<bool> {
    Ok(start_of(path)?.is_some_and(|start| start != PLAIN))
}

/// Whether the key opens the database. A file that is damaged at its start looks the same as one with another key.
pub fn fits(path: &Path, key: &Key) -> Result<bool> {
    match open(path, key)?.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(())) {
        Ok(()) => Ok(true),
        Err(error) if error.sqlite_error_code() == Some(ErrorCode::NotADatabase) => Ok(false),
        Err(error) => Err(failed(error)),
    }
}

/// Encrypts a database from before there was a key. Cut off at any point, it leaves the old file or the new one, complete.
pub fn encrypt_plain(path: &Path, key: &Key) -> Result<()> {
    if start_of(path)?.is_none_or(|start| start != PLAIN) {
        return Ok(());
    }
    let encrypted = path.with_extension("encrypting");
    match fs::remove_file(&encrypted) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(unusable(error)),
        _ => {}
    }
    let connection = Connection::open(path).map_err(failed)?;
    // brings in what still lies beside the file in the write-ahead log, and removes that
    connection.pragma_update_and_check(None, "journal_mode", "DELETE", |_| Ok(())).map_err(failed)?;
    let version: u32 = connection.query_row("PRAGMA user_version", [], |row| row.get(0)).map_err(failed)?;
    let target = encrypted.to_str().ok_or_else(|| Error::Storage("the folder's name cannot be read".to_owned()))?;
    connection.execute("ATTACH DATABASE ? AS encrypted KEY ?", (target, literal(key))).map_err(failed)?;
    connection.query_row("SELECT sqlcipher_export('encrypted')", [], |_| Ok(())).map_err(failed)?;
    connection.pragma_update(Some("encrypted"), "user_version", version).map_err(failed)?;
    connection.execute_batch("DETACH encrypted").map_err(failed)?;
    connection.close().map_err(|(_, error)| failed(error))?;
    fs::rename(&encrypted, path).map_err(unusable)
}

/// Makes room for a new database where no key opens this one. The old files stay, under another name.
pub fn set_aside(path: &Path) -> Result<()> {
    let name = |path: &Path, ending: &str| PathBuf::from(format!("{}{ending}", path.display()));
    let aside = path.with_extension(format!("{}.unreadable", jiff::Timestamp::now().as_second()));
    // the write-ahead log goes along, or its pages would end up in the new database
    for ending in ["-wal", "-shm", ""] {
        match fs::rename(name(path, ending), name(&aside, ending)) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(unusable(error)),
            _ => {}
        }
    }
    Ok(())
}

/// SQLCipher takes 32 bytes written like this as the key itself and derives none from them.
fn literal(key: &Key) -> String {
    format!("x'{}'", key.iter().map(|byte| format!("{byte:02x}")).collect::<String>())
}

/// `None` when there is no file, or nothing in it yet.
fn start_of(path: &Path) -> Result<Option<[u8; 16]>> {
    let mut start = [0; 16];
    match File::open(path).and_then(|mut file| file.read_exact(&mut start)) {
        Ok(()) => Ok(Some(start)),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::UnexpectedEof) => Ok(None),
        Err(error) => Err(unusable(error)),
    }
}

fn unusable(error: std::io::Error) -> Error {
    Error::Storage(error.to_string())
}
