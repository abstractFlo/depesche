//! The window that installs Depesche. The work is done by the installer Tauri's bundler makes, which this program carries
//! inside and runs without a window of its own: it copies the files, makes the shortcuts and registers the uninstaller.
#![windows_subsystem = "windows"]

mod installer;

use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

/// While it installs, the window stays.
#[derive(Default)]
struct Busy(AtomicBool);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    version: &'static str,
    installed_version: Option<String>,
    has_desktop_icon: bool,
}

#[tauri::command]
fn status(app: AppHandle) -> Status {
    let installed_version = installer::installed_version();
    let has_desktop_icon = installed_version.is_none() || installer::desktop_icon(&app).is_some_and(|icon| icon.exists());
    Status { version: env!("CARGO_PKG_VERSION"), installed_version, has_desktop_icon }
}

#[tauri::command(async)]
fn install(app: AppHandle, busy: State<'_, Busy>, desktop_icon: bool) -> Result<(), String> {
    busy.0.store(true, Ordering::Release);
    let result = installer::run().and_then(|()| if desktop_icon { Ok(()) } else { installer::remove_desktop_icon(&app) });
    busy.0.store(false, Ordering::Release);
    result.map_err(|error| error.to_string())
}

#[tauri::command]
fn open_app(app: AppHandle) -> Result<(), String> {
    installer::open_app().map_err(|error| error.to_string())?;
    app.exit(0);
    Ok(())
}

fn main() {
    if tauri::webview_version().is_err() {
        // an older Windows without WebView2 cannot show this window: the inner installer has a plain one, and fetches WebView2
        installer::run_with_its_own_window().expect("the installer did not start");
        return;
    }
    tauri::Builder::default()
        .manage(Busy::default())
        .invoke_handler(tauri::generate_handler![status, install, open_app])
        .setup(|app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Depesche installieren")
                .inner_size(780.0, 480.0)
                .resizable(false)
                .maximizable(false)
                .center()
                .decorations(false)
                .shadow(true)
                .visible(false)
                // nothing of the setup stays in the user's app data
                .data_directory(std::env::temp_dir().join("depesche-setup"))
                .build()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.state::<Busy>().0.load(Ordering::Acquire)
            {
                api.prevent_close();
            }
        })
        .run(tauri::generate_context!())
        .expect("the setup failed to start");
}
