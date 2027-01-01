//! Newer versions of the app, which GitHub's releases page offers. Tauri's updater finds and downloads them and checks their
//! signature. What it starts then is Depesche's own setup (apps/setup), which puts the new version in place and opens it.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use depesche_application::view::Release;
use depesche_application::{Error, Result};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error as UpdaterError, Update, UpdaterExt};

use crate::{tray, windows};

const SEARCH_LIMIT: Duration = Duration::from_secs(30);
/// For a download that no longer moves. A slow one may take as long as it needs.
const SILENCE_LIMIT: Duration = Duration::from_secs(30);

/// The newer version that was found last.
#[derive(Default)]
pub struct Updates(Mutex<Option<Update>>);

impl Updates {
    fn replace(&self, update: Option<Update>) -> Option<Update> {
        std::mem::replace(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner), update)
    }
}

pub async fn find(app: &AppHandle) -> Result<Option<Release>> {
    // a development build would install over the real app
    if cfg!(debug_assertions) {
        return Ok(None);
    }
    let updater = app.updater_builder().timeout(SEARCH_LIMIT).configure_client(|client| client.read_timeout(SILENCE_LIMIT)).build().map_err(failed)?;
    let update = updater.check().await.map_err(failed)?;
    let release = update.as_ref().map(|update| Release { version: update.version.clone(), notes: update.body.clone().unwrap_or_default() });
    app.state::<Updates>().replace(update);
    Ok(release)
}

/// Downloads and installs what was found. Ends the app, unless something goes wrong.
pub async fn install(app: &AppHandle) -> Result<()> {
    let updates = app.state::<Updates>();
    // taken, so that it runs only once at a time
    let update = updates.replace(None).ok_or_else(|| Error::NotFound("the update".to_owned()))?;
    let result = download_and_start(app, &update).await;
    updates.replace(Some(update));
    result
}

async fn download_and_start(app: &AppHandle, update: &Update) -> Result<()> {
    let (mut received, mut told) = (0, 0);
    let on_part = |size: usize, total: Option<u64>| {
        received += size as u64;
        let percent = total.filter(|total| *total > 0).map_or(0, |total| received * 100 / total);
        if percent != told {
            told = percent;
            let _ = app.emit("update-progress", percent);
        }
    };
    let setup = update.download(on_part, || {}).await.map_err(failed)?;
    windows::close_composers(app).await?;
    update.install(setup).map_err(|error| {
        // the updater has already put windows and tray icon away
        if let Err(error) = tray::show(app) {
            tracing::error!(%error, "the tray icon did not come back");
        }
        windows::show_main(app);
        failed(error)
    })
}

fn failed(error: UpdaterError) -> Error {
    match error {
        UpdaterError::Minisign(_)
        | UpdaterError::Base64(_)
        | UpdaterError::SignatureUtf8(_)
        | UpdaterError::SignedVersionMismatch { .. }
        | UpdaterError::MissingSignedVersion => Error::UpdateUntrusted(error.to_string()),
        _ => Error::UpdateFailed(error.to_string()),
    }
}
