//! What the page may call. Commands only translate: every decision is made in the use cases.

use std::path::Path;

use depesche_application::compose::ComposeRequest;
use depesche_application::ports::File;
use depesche_application::view::{AccountStatus, ConversationQuery, ConversationSummary, FolderChoice, FolderRemoval, MessageBody, Navigation, Release};
use depesche_application::{Error, Result};
use depesche_domain::account::{Account, AccountProfile};
use depesche_domain::draft::{Draft, DraftContent};
use depesche_domain::folder::FolderRole;
use depesche_domain::id::{AccountId, DraftAttachmentId, DraftId, FolderId, LabelId, MessageId, SignatureId};
use depesche_domain::label::Label;
use depesche_domain::message::Message;
use depesche_domain::provider::{ServerSuggestion, suggest_servers as suggest};
use depesche_domain::settings::Settings;
use depesche_domain::signature::Signature;
use tauri::ipc::Invoke;
use tauri::{AppHandle, State, Wry};
use tauri_plugin_dialog::{DialogExt, FilePath};
use tauri_plugin_opener::OpenerExt;

use crate::services::Services;
use crate::{updates, windows};

type App<'a> = State<'a, Services>;

pub fn all() -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        accounts,
        add_account,
        update_account,
        remove_account,
        suggest_servers,
        sync_states,
        refresh,
        navigation,
        conversations,
        conversation,
        message_body,
        set_seen,
        set_flagged,
        set_label,
        move_to_folder,
        move_to_role,
        delete_messages,
        folder_choices,
        show_folder,
        clear_folder,
        folder_removal,
        delete_folder,
        save_attachment,
        drafts,
        draft,
        compose,
        open_draft,
        save_draft,
        discard_draft,
        attach_files,
        detach_file,
        send_draft,
        settings,
        save_settings,
        labels,
        create_label,
        update_label,
        delete_label,
        signatures,
        create_signature,
        update_signature,
        delete_signature,
        open_link,
        version,
        find_update,
        install_update,
    ]
}

// ---- accounts ----

#[tauri::command(async)]
fn accounts(app: App<'_>) -> Result<Vec<Account>> {
    app.accounts.list()
}

#[tauri::command]
async fn add_account(app: App<'_>, profile: AccountProfile, password: String) -> Result<AccountId> {
    app.accounts.add(profile, &password).await
}

#[tauri::command]
async fn update_account(app: App<'_>, account: Account, password: Option<String>) -> Result<()> {
    app.accounts.update(account, password.as_deref()).await
}

#[tauri::command(async)]
fn remove_account(app: App<'_>, id: AccountId) -> Result<()> {
    app.accounts.remove(id)
}

#[tauri::command]
fn suggest_servers(address: String) -> Option<ServerSuggestion> {
    suggest(&address)
}

#[tauri::command]
fn sync_states(app: App<'_>) -> Vec<AccountStatus> {
    app.sync.states()
}

#[tauri::command]
fn refresh(app: App<'_>) {
    app.sync.refresh();
}

// ---- reading and filing ----

#[tauri::command(async)]
fn navigation(app: App<'_>) -> Result<Navigation> {
    app.mail.navigation()
}

#[tauri::command(async)]
fn conversations(app: App<'_>, query: ConversationQuery) -> Result<Vec<ConversationSummary>> {
    app.mail.conversations(&query)
}

#[tauri::command(async)]
fn conversation(app: App<'_>, id: MessageId) -> Result<Vec<Message>> {
    app.mail.conversation(id)
}

#[tauri::command(async)]
fn message_body(app: App<'_>, id: MessageId) -> Result<MessageBody> {
    app.mail.body(id)
}

#[tauri::command(async)]
fn set_seen(app: App<'_>, ids: Vec<MessageId>, on: bool) -> Result<()> {
    app.mail.set_seen(&ids, on)
}

#[tauri::command(async)]
fn set_flagged(app: App<'_>, ids: Vec<MessageId>, on: bool) -> Result<()> {
    app.mail.set_flagged(&ids, on)
}

#[tauri::command(async)]
fn set_label(app: App<'_>, ids: Vec<MessageId>, label: LabelId, on: bool) -> Result<()> {
    app.mail.set_label(&ids, label, on)
}

#[tauri::command(async)]
fn move_to_folder(app: App<'_>, ids: Vec<MessageId>, folder: FolderId) -> Result<()> {
    app.mail.move_to(&ids, folder)
}

#[tauri::command]
async fn move_to_role(app: App<'_>, ids: Vec<MessageId>, role: FolderRole) -> Result<()> {
    app.mail.move_to_role(&ids, role).await
}

#[tauri::command]
async fn delete_messages(app: App<'_>, ids: Vec<MessageId>) -> Result<()> {
    app.mail.delete(&ids).await
}

#[tauri::command(async)]
fn folder_choices(app: App<'_>, account: AccountId) -> Result<Vec<FolderChoice>> {
    app.folders.choices(account)
}

#[tauri::command(async)]
fn show_folder(app: App<'_>, id: FolderId, shown: bool) -> Result<()> {
    app.folders.show(id, shown)
}

#[tauri::command]
async fn clear_folder(app: App<'_>, id: FolderId) -> Result<()> {
    app.folders.clear(id).await
}

#[tauri::command(async)]
fn folder_removal(app: App<'_>, id: FolderId) -> Result<FolderRemoval> {
    app.folders.removal(id)
}

#[tauri::command]
async fn delete_folder(app: App<'_>, id: FolderId, destination: Option<FolderId>) -> Result<()> {
    app.folders.delete(id, destination).await
}

/// Asks where to put an attachment. True when it was saved, false when the user changed their mind.
#[tauri::command(async)]
fn save_attachment(handle: AppHandle, app: App<'_>, message: MessageId, index: u32) -> Result<bool> {
    let file = app.mail.attachment(message, index)?;
    let Some(target) = handle.dialog().file().set_file_name(&file.name).blocking_save_file() else { return Ok(false) };
    let path = local_path(target)?;
    std::fs::write(&path, file.content).map_err(|error| Error::Storage(error.to_string()))?;
    if let Err(error) = mark_as_downloaded(&path) {
        // FAT and exFAT, as on many USB sticks, cannot store the mark
        tracing::warn!(%error, "the attachment is not marked as downloaded");
    }
    Ok(true)
}

/// Tells Windows that a file came from the internet, so that it warns before starting it and Office opens it protected.
fn mark_as_downloaded(path: &Path) -> std::io::Result<()> {
    let mut mark = path.as_os_str().to_owned();
    mark.push(":Zone.Identifier");
    std::fs::write(mark, "[ZoneTransfer]\r\nZoneId=3\r\n")
}

// ---- writing ----

#[tauri::command(async)]
fn drafts(app: App<'_>) -> Result<Vec<Draft>> {
    app.compose.drafts()
}

#[tauri::command(async)]
fn draft(app: App<'_>, id: DraftId) -> Result<Draft> {
    app.compose.draft(id)
}

#[tauri::command(async)]
fn compose(handle: AppHandle, app: App<'_>, request: ComposeRequest) -> Result<()> {
    open_draft(handle, app.compose.start(&request)?)
}

#[tauri::command(async)]
fn open_draft(handle: AppHandle, id: DraftId) -> Result<()> {
    windows::open_composer(&handle, id).map_err(window_failed)
}

#[tauri::command(async)]
fn save_draft(app: App<'_>, id: DraftId, content: DraftContent) -> Result<()> {
    app.compose.save(id, &content)
}

#[tauri::command(async)]
fn discard_draft(app: App<'_>, id: DraftId) -> Result<()> {
    app.compose.discard(id)
}

/// Lets the user pick files and adds them to a draft.
#[tauri::command(async)]
fn attach_files(handle: AppHandle, app: App<'_>, id: DraftId) -> Result<Draft> {
    let picked = handle.dialog().file().blocking_pick_files().unwrap_or_default();
    let files = picked.into_iter().map(|path| read_file(&local_path(path)?)).collect::<Result<Vec<_>>>()?;
    app.compose.attach(id, &files)
}

#[tauri::command(async)]
fn detach_file(app: App<'_>, id: DraftId, attachment: DraftAttachmentId) -> Result<Draft> {
    app.compose.detach(id, attachment)
}

#[tauri::command]
async fn send_draft(app: App<'_>, id: DraftId) -> Result<()> {
    app.compose.send(id).await
}

// ---- preferences ----

#[tauri::command(async)]
fn settings(app: App<'_>) -> Result<Settings> {
    app.preferences.settings()
}

#[tauri::command(async)]
fn save_settings(app: App<'_>, settings: Settings) -> Result<()> {
    app.preferences.save_settings(settings)
}

#[tauri::command(async)]
fn labels(app: App<'_>) -> Result<Vec<Label>> {
    app.preferences.labels()
}

#[tauri::command(async)]
fn create_label(app: App<'_>, name: String, color: String) -> Result<LabelId> {
    app.preferences.create_label(&name, &color)
}

#[tauri::command(async)]
fn update_label(app: App<'_>, label: Label) -> Result<()> {
    app.preferences.update_label(&label)
}

#[tauri::command(async)]
fn delete_label(app: App<'_>, id: LabelId) -> Result<()> {
    app.preferences.delete_label(id)
}

#[tauri::command(async)]
fn signatures(app: App<'_>) -> Result<Vec<Signature>> {
    app.preferences.signatures()
}

#[tauri::command(async)]
fn create_signature(app: App<'_>, name: String) -> Result<SignatureId> {
    app.preferences.create_signature(&name)
}

#[tauri::command(async)]
fn update_signature(app: App<'_>, signature: Signature) -> Result<()> {
    app.preferences.update_signature(signature)
}

#[tauri::command(async)]
fn delete_signature(app: App<'_>, id: SignatureId) -> Result<()> {
    app.preferences.delete_signature(id)
}

// ---- links ----

/// Opens a link of a message in the browser. Links come from strangers, so nothing but web pages is let through.
#[tauri::command(async)]
fn open_link(handle: AppHandle, url: String) -> Result<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(Error::Refused(format!("this kind of link is not opened: {url}")));
    }
    handle.opener().open_url(url, None::<&str>).map_err(|error| Error::Refused(error.to_string()))
}

// ---- updates ----

#[tauri::command]
fn version(handle: AppHandle) -> String {
    handle.package_info().version.to_string()
}

#[tauri::command]
async fn find_update(handle: AppHandle) -> Result<Option<Release>> {
    updates::find(&handle).await
}

/// Installs what `find_update` found. That ends the app, so this only comes back when it did not work.
#[tauri::command]
async fn install_update(handle: AppHandle) -> Result<()> {
    updates::install(&handle).await
}

fn window_failed(error: tauri::Error) -> Error {
    Error::Refused(error.to_string())
}

fn local_path(path: FilePath) -> Result<std::path::PathBuf> {
    path.into_path().map_err(|error| Error::Storage(error.to_string()))
}

fn read_file(path: &Path) -> Result<File> {
    Ok(File {
        name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        media_type: mime_guess::from_path(path).first_or_octet_stream().to_string(),
        content: std::fs::read(path).map_err(|error| Error::Storage(error.to_string()))?,
    })
}
