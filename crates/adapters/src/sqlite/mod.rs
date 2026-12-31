//! The local store: one encrypted SQLite database for everything but passwords.

mod accounts;
mod drafts;
mod encryption;
mod messages;
mod preferences;
#[cfg(test)]
mod tests;

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use depesche_application::{Error, Result};
use rusqlite::{Connection, OptionalExtension, Params, Row, Transaction};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// One entry per version of the schema: a database is brought up to date by those it has not seen yet.
const MIGRATIONS: &[&str] = &[include_str!("schema.sql"), include_str!("folder_delimiter.sql"), include_str!("ids.sql"), include_str!("hidden_folders.sql")];

pub use encryption::{Key, fits, is_encrypted, set_aside};

pub struct Database {
    connection: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path, key: &Key) -> Result<Self> {
        encryption::encrypt_plain(path, key)?;
        Self::prepare(encryption::open(path, key)?)
    }

    fn prepare(mut connection: Connection) -> Result<Self> {
        connection.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;").map_err(failed)?;
        let version: u32 = connection.query_row("PRAGMA user_version", [], |row| row.get(0)).map_err(failed)?;
        for (number, migration) in (1_u32..).zip(MIGRATIONS).skip(version as usize) {
            let transaction = connection.transaction().map_err(failed)?;
            transaction.execute_batch(migration).map_err(failed)?;
            transaction.pragma_update(None, "user_version", number).map_err(failed)?;
            transaction.commit().map_err(failed)?;
        }
        Ok(Self { connection: Mutex::new(connection) })
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `work` completely or not at all.
    fn transaction<T>(&self, work: impl FnOnce(&Transaction<'_>) -> Result<T>) -> Result<T> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(failed)?;
        let result = work(&transaction)?;
        transaction.commit().map_err(failed)?;
        Ok(result)
    }

    fn execute(&self, sql: &str, params: impl Params) -> Result<usize> {
        execute(&self.connection(), sql, params)
    }

    /// Runs an INSERT and returns the new row's id.
    fn insert(&self, sql: &str, params: impl Params) -> Result<i64> {
        let connection = self.connection();
        execute(&connection, sql, params)?;
        Ok(connection.last_insert_rowid())
    }

    fn all<T>(&self, sql: &str, params: impl Params, read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>) -> Result<Vec<T>> {
        all(&self.connection(), sql, params, read)
    }

    fn one<T>(&self, what: &str, sql: &str, params: impl Params, read: impl FnOnce(&Row<'_>) -> rusqlite::Result<T>) -> Result<T> {
        optional(&self.connection(), sql, params, read)?.ok_or_else(|| Error::NotFound(what.to_owned()))
    }
}

fn execute(connection: &Connection, sql: &str, params: impl Params) -> Result<usize> {
    connection.prepare_cached(sql).and_then(|mut statement| statement.execute(params)).map_err(failed)
}

fn all<T>(connection: &Connection, sql: &str, params: impl Params, read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>) -> Result<Vec<T>> {
    let mut statement = connection.prepare_cached(sql).map_err(failed)?;
    statement.query_map(params, read).and_then(Iterator::collect).map_err(failed)
}

fn optional<T>(connection: &Connection, sql: &str, params: impl Params, read: impl FnOnce(&Row<'_>) -> rusqlite::Result<T>) -> Result<Option<T>> {
    connection.prepare_cached(sql).and_then(|mut statement| statement.query_row(params, read).optional()).map_err(failed)
}

fn new_id(connection: &Connection) -> Result<i64> {
    execute(connection, "INSERT INTO ids DEFAULT VALUES", [])?;
    let id = connection.last_insert_rowid();
    // SQLite remembers the highest one by itself
    execute(connection, "DELETE FROM ids", [])?;
    Ok(id)
}

fn to_json(value: &impl Serialize) -> Result<String> {
    serde_json::to_string(value).map_err(|error| Error::Storage(error.to_string()))
}

/// Reads a JSON column.
fn json<T: DeserializeOwned>(row: &Row<'_>, column: &str) -> rusqlite::Result<T> {
    let text: String = row.get(column)?;
    serde_json::from_str(&text).map_err(|error| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(error)))
}

fn failed(error: rusqlite::Error) -> Error {
    Error::Storage(error.to_string())
}
