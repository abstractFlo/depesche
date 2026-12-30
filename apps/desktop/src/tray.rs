//! The icon next to the clock, which brings back an app that goes on without a window.

use tauri::AppHandle;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

use crate::windows;

const OPEN: &str = "open";
const QUIT: &str = "quit";

pub fn show(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[&MenuItem::with_id(app, OPEN, "Depesche öffnen", true, None::<&str>)?, &MenuItem::with_id(app, QUIT, "Beenden", true, None::<&str>)?],
    )?;
    let mut tray = TrayIconBuilder::new().tooltip("Depesche").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.on_menu_event(|app, event| match event.id().as_ref() {
        OPEN => windows::show_main(app),
        QUIT => app.exit(0),
        _ => {}
    })
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            windows::show_main(tray.app_handle());
        }
    })
    .build(app)?;
    Ok(())
}
