// No console window beside the released app; a development build keeps it for its log.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod events;
mod services;
mod tray;
mod updates;
mod windows;

use tauri::{Manager, RunEvent, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tracing_subscriber::EnvFilter;

use crate::services::Services;
use crate::updates::Updates;

/// The HTML parser remarks on markup that is only untidy, which mail often is.
const LOGGED: &str = "warn,depesche=info,html5ever=error";

/// How the setup (apps/setup) starts the app when it removes everything.
const FORGET_PASSWORDS: &str = "--forget-passwords";

const LOST_DATA: &str = "Der Schlüssel zu den gespeicherten Nachrichten fehlt oder passt nicht, deshalb lassen sie sich nicht öffnen.\n\n\
    Richte deine Konten neu ein, dann lädt Depesche die Nachrichten wieder vom Server. Nur Entwürfe sind verloren.";

fn main() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(LOGGED));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    if std::env::args().nth(1).as_deref() == Some(FORGET_PASSWORDS) {
        return services::forget_passwords().expect("the passwords stayed");
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _arguments, _folder| windows::show_main(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Updates::default())
        .setup(|app| {
            let services = match Services::connect(app.handle()) {
                Ok(services) => services,
                Err(error) => {
                    // without its data the app can do nothing, and would just not appear
                    let handle = app.handle().clone();
                    let dialog = app.dialog().message(format!("Die gespeicherten Daten lassen sich nicht öffnen.\n\n{error}"));
                    dialog.title("Depesche startet nicht").kind(MessageDialogKind::Error).show(move |_| handle.exit(1));
                    return Ok(());
                }
            };
            if services.has_lost_data {
                app.dialog().message(LOST_DATA).title("Depesche fängt neu an").kind(MessageDialogKind::Warning).show(|_| {});
            }
            tauri::async_runtime::block_on(async { services.sync.start_all() })?;
            app.manage(services);
            tray::show(app.handle())?;
            windows::open_main(app.handle())?;
            Ok(())
        })
        .invoke_handler(commands::all())
        .build(tauri::generate_context!())
        .expect("the desktop app failed to start")
        .run(|app, event| {
            let RunEvent::WindowEvent { label, event, .. } = event else { return };
            match event {
                WindowEvent::CloseRequested { api, .. } => windows::before_close(app, &label, &api),
                // messages being written close with the main window
                WindowEvent::Destroyed => windows::after_close(app, &label),
                _ => {}
            }
        });
}
