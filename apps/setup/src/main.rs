//! The window that installs and removes Depesche. The work is done by the installer Tauri's bundler makes, which this
//! program carries inside and runs without a window of its own: it copies the files, makes the shortcuts and registers the
//! app. A copy of this program stays beside the app, for removing it.
#![windows_subsystem = "windows"]

mod folder;
mod install;
mod installation;
mod remove;
mod workspace;

use std::env;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Manager, RunEvent, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::DialogExt;

use crate::installation::Installation;
use crate::workspace::Workspace;

/// How Windows starts the program to remove the app.
const UNINSTALL: &str = "--uninstall";
/// The same, for the copy that can delete the app's folder.
const UNINSTALL_FROM_COPY: &str = "--uninstall-from-copy";
/// How the app starts the program it has downloaded as its update (apps/desktop/src/updates.rs).
const UPDATE: &str = "/UPDATE";
/// Installing goes on in a copy too, if started beside the app: the new copy cannot be written over a running one.
const INSTALL_FROM_COPY: &str = "--install-from-copy";

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Task {
    Install,
    /// The user has agreed in the app, so nothing is asked, and the app opens again by itself.
    Update,
    Remove,
}

/// While it works, the window stays.
#[derive(Default)]
struct Busy(AtomicBool);

impl Busy {
    fn during(&self, work: impl FnOnce() -> Result<()>) -> std::result::Result<(), String> {
        self.0.store(true, Ordering::Release);
        let result = work();
        self.0.store(false, Ordering::Release);
        result.map_err(|error| error.to_string())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    task: Task,
    version: &'static str,
    installed_version: Option<String>,
    has_desktop_icon: bool,
    folder: PathBuf,
}

#[tauri::command]
fn status(app: AppHandle, task: State<'_, Task>) -> Status {
    let installation = Installation::find().ok();
    let folder = match &installation {
        Some(installation) => installation.folder().clone(),
        None => app.path().local_data_dir().expect("Windows names it").join(folder::NAME),
    };
    let installed_version = installation.map(|installation| installation.version);
    let has_desktop_icon = installed_version.is_none() || install::has_desktop_icon(&app);
    Status { task: *task, version: env!("CARGO_PKG_VERSION"), installed_version, has_desktop_icon, folder }
}

/// The folder the app goes to for what the user picks, or nothing if the user picks nothing.
#[tauri::command(async)]
fn choose_folder(window: WebviewWindow, current: PathBuf) -> std::result::Result<Option<PathBuf>, String> {
    let mut dialog = window.dialog().file().set_parent(&window).set_title("Wohin soll Depesche?");
    // one up, so that confirming at once keeps the folder
    if let Some(parent) = current.parent() {
        dialog = dialog.set_directory(parent);
    }
    let Some(picked) = dialog.blocking_pick_folder() else {
        return Ok(None);
    };
    let target = folder::own_folder(picked.into_path().map_err(|error| error.to_string())?);
    folder::check_writable(&target).map_err(|error| error.to_string())?;
    Ok(Some(target))
}

#[tauri::command(async)]
fn install(app: AppHandle, busy: State<'_, Busy>, workspace: State<'_, Workspace>, folder: PathBuf, desktop_icon: bool) -> std::result::Result<(), String> {
    busy.during(|| install::install(&app, &workspace, &folder, desktop_icon))
}

#[tauri::command(async)]
fn remove(app: AppHandle, busy: State<'_, Busy>, with_data: bool) -> std::result::Result<(), String> {
    busy.during(|| remove::remove(&app, with_data))
}

#[tauri::command]
fn open_app(app: AppHandle) -> std::result::Result<(), String> {
    Installation::find().and_then(|installation| installation.app().spawn()).map_err(|error| error.to_string())?;
    app.exit(0);
    Ok(())
}

fn is_beside_the_app() -> bool {
    let program = env::current_exe().ok();
    let folder = program.as_deref().and_then(Path::parent);
    Installation::find().is_ok_and(|installation| folder.is_some_and(|folder| folder::is_same(folder, installation.folder())))
}

fn main() {
    let argument = env::args().nth(1);
    // an older Windows without WebView2 cannot show this window: the inner installer has a plain one, and fetches WebView2
    let has_webview = tauri::webview_version().is_ok();
    match argument.as_deref() {
        Some(UNINSTALL) if has_webview => Workspace::create().and_then(|workspace| workspace.start_copy(UNINSTALL_FROM_COPY)),
        Some(UNINSTALL) => remove::remove_with_plain_window(),
        Some(UPDATE) if has_webview => Workspace::create().map(|workspace| show(Task::Update, workspace)),
        Some(UNINSTALL_FROM_COPY) => Workspace::of_copy().map(|workspace| show(Task::Remove, workspace)),
        Some(INSTALL_FROM_COPY) => Workspace::of_copy().map(|workspace| show(Task::Install, workspace)),
        _ if has_webview && is_beside_the_app() => Workspace::create().and_then(|workspace| workspace.start_copy(INSTALL_FROM_COPY)),
        _ if has_webview => Workspace::create().map(|workspace| show(Task::Install, workspace)),
        _ => Workspace::create().and_then(|workspace| {
            install::install_with_plain_window(&workspace)?;
            workspace.delete_after_exit(false)
        }),
    }
    .expect("the setup did not start");
}

fn show(task: Task, workspace: Workspace) {
    let title = match task {
        Task::Install => "Depesche installieren",
        Task::Update => "Depesche aktualisieren",
        Task::Remove => "Depesche entfernen",
    };
    let webview_data = workspace.webview_data();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Busy::default())
        .manage(task)
        .manage(workspace)
        .invoke_handler(tauri::generate_handler![status, choose_folder, install, remove, open_app])
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title(title)
                .inner_size(780.0, 540.0)
                .resizable(false)
                .maximizable(false)
                .center()
                .decorations(false)
                .shadow(true)
                .visible(false)
                .data_directory(webview_data)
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
        .build(tauri::generate_context!())
        .expect("the setup failed to start")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                // at worst a temporary folder stays
                let _ = app.state::<Workspace>().delete_after_exit(*app.state::<Task>() == Task::Update);
            }
        });
}

fn run(command: &mut Command) -> Result<()> {
    let status = command.status()?;
    if status.success() { Ok(()) } else { Err(Error::other(format!("Rückgabewert {}", status.code().unwrap_or(-1)))) }
}
