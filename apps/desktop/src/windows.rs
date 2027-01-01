//! The app's windows: the main one, and one per message being written, so that others can be read meanwhile. Each loads the same page, which looks at its window's label to know what to show.

use std::time::Duration;

use depesche_application::{Error, Result};
use depesche_domain::id::DraftId;
use depesche_domain::settings::OnClose;
use tauri::{AppHandle, CloseRequestApi, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tokio::time::sleep;

use crate::services::Services;

const MAIN: &str = "main";
const COMPOSER: &str = "composer-";
/// How long the messages being written may take to be saved.
const SAVING_TRIES: u32 = 100;
const SAVING_PAUSE: Duration = Duration::from_millis(100);

struct Shape {
    title: &'static str,
    size: (f64, f64),
    min_size: (f64, f64),
}

pub fn open_main(app: &AppHandle) -> tauri::Result<()> {
    open(app, MAIN, &Shape { title: "Depesche", size: (1360.0, 860.0), min_size: (900.0, 560.0) })
}

pub fn show_main(app: &AppHandle) {
    // the app could not open its data and is only saying so
    if app.try_state::<Services>().is_none() {
        return;
    }
    if let Err(error) = open_main(app) {
        tracing::error!(%error, "the main window did not open");
    }
}

pub fn open_composer(app: &AppHandle, draft: DraftId) -> tauri::Result<()> {
    open(app, &format!("{COMPOSER}{draft}"), &Shape { title: "Nachricht verfassen", size: (820.0, 720.0), min_size: (560.0, 480.0) })
}

/// Opens a window, or brings it to the front when it is open. The page shows it once it has something to show.
fn open(app: &AppHandle, label: &str, shape: &Shape) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(label) {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    WebviewWindowBuilder::new(app, label, WebviewUrl::default())
        .title(shape.title)
        .inner_size(shape.size.0, shape.size.1)
        .min_inner_size(shape.min_size.0, shape.min_size.1)
        .center()
        .decorations(false)
        .shadow(true)
        .visible(false)
        // Tauri's own file drop would keep the page from handling dragged messages
        .disable_drag_drop_handler()
        // "Einfügen" in the page's own context menu reads the clipboard; messages run no scripts that could
        .enable_clipboard_access()
        .build()?;
    Ok(())
}

/// Closes the main window as the user wants it. Until they have said how, the page asks and closes again.
pub fn before_close(app: &AppHandle, label: &str, request: &CloseRequestApi) {
    if label != MAIN {
        return;
    }
    let handled = match app.state::<Services>().preferences.settings().map(|settings| settings.on_close) {
        Ok(OnClose::Ask) => app.emit_to(MAIN, "close-asked", ()),
        Ok(OnClose::KeepRunning) => app.get_webview_window(MAIN).map_or(Ok(()), |window| window.hide()),
        Ok(OnClose::Quit) | Err(_) => return,
    };
    match handled {
        Ok(()) => request.prevent_close(),
        Err(error) => tracing::error!(%error, "the window closes without asking"),
    }
}

pub fn after_close(app: &AppHandle, label: &str) {
    if label == MAIN {
        app.exit(0);
    } else if let Some(id) = label.strip_prefix(COMPOSER).and_then(|id| id.parse().ok()) {
        discard_if_empty(app, DraftId(id));
    }
}

/// Closes the windows of messages being written, each of which saves its draft first and stays open if it cannot.
pub async fn close_composers(app: &AppHandle) -> Result<()> {
    let is_sending = || app.state::<Services>().compose.is_sending();
    // its window is the one to say so if that fails
    if is_sending() {
        return Err(Error::MessageUnderWay);
    }
    for window in composers(app) {
        window.close().map_err(|error| Error::Internal(error.to_string()))?;
    }
    for _ in 0..SAVING_TRIES {
        if composers(app).is_empty() {
            return if is_sending() { Err(Error::MessageUnderWay) } else { Ok(()) };
        }
        sleep(SAVING_PAUSE).await;
    }
    Err(Error::MessageUnderWay)
}

fn composers(app: &AppHandle) -> Vec<WebviewWindow> {
    app.webview_windows().into_iter().filter(|(label, _)| label.starts_with(COMPOSER)).map(|(_, window)| window).collect()
}

fn discard_if_empty(app: &AppHandle, id: DraftId) {
    let compose = &app.state::<Services>().compose;
    // no draft: it was sent or thrown away
    let Ok(draft) = compose.draft(id) else { return };
    if draft.content.is_empty()
        && draft.attachments.is_empty()
        && let Err(error) = compose.discard(id)
    {
        tracing::warn!(%error, "an empty draft stayed");
    }
}
