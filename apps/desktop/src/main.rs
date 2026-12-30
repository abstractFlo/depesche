// No console window beside the released app; a development build keeps it for its log.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod events;
mod services;
mod tray;
mod windows;

use tauri::{Manager, RunEvent, WindowEvent};
use tracing_subscriber::EnvFilter;

use crate::services::Services;

/// The HTML parser remarks on markup that is only untidy, which mail often is.
const LOGGED: &str = "warn,depesche=info,html5ever=error";

/// How the setup (apps/setup) starts the app when it removes everything.
const FORGET_PASSWORDS: &str = "--forget-passwords";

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
        .setup(|app| {
            let services = Services::connect(app.handle())?;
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
