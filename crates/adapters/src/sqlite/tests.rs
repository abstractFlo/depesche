//! What a sync must never get wrong: losing a change of the user, or taking apart a conversation.

use depesche_application::ports::{AccountStore, Change, Flags, MessageStore, NewMessage, ParsedMessage, PreferenceStore, RemoteFolder};
use depesche_application::view::{ConversationQuery, MailView};
use depesche_domain::account::{AccountProfile, Security, Server};
use depesche_domain::folder::FolderRole;
use depesche_domain::id::{AccountId, FolderId, MessageId};
use depesche_domain::message::Envelope;

use super::*;

struct Mailbox {
    database: Database,
    account: AccountId,
    inbox: FolderId,
    archive: FolderId,
}

fn mailbox() -> Mailbox {
    let database = Database::open(Path::new(":memory:")).unwrap();
    let server = Server { host: "localhost".into(), port: 1, security: Security::None, username: "anna".into() };
    let account = database
        .create_account(&AccountProfile {
            label: "Test".into(),
            sender_name: "Anna".into(),
            address: "anna@example.org".into(),
            color: "#000000".into(),
            incoming: server.clone(),
            outgoing: server,
            signature_id: None,
        })
        .unwrap();
    let folder = |name: &str, role| RemoteFolder { remote_name: name.into(), delimiter: None, name: name.into(), depth: 0, role };
    database.save_folders(account, &[folder("INBOX", FolderRole::Inbox), folder("Archive", FolderRole::Archive)]).unwrap();
    let folders = database.folders(account).unwrap();
    let id_of = |role| folders.iter().find(|folder| folder.role == role).unwrap().id;
    Mailbox { inbox: id_of(FolderRole::Inbox), archive: id_of(FolderRole::Archive), database, account }
}

impl Mailbox {
    fn receive(&self, uid: u32, message_id: &str, references: &[&str]) -> MessageId {
        let envelope = Envelope {
            message_id: Some(message_id.into()),
            references: references.iter().map(ToString::to_string).collect(),
            subject: "Hut".into(),
            date: uid.into(),
            ..Envelope::default()
        };
        let parsed = ParsedMessage { envelope, ..ParsedMessage::default() };
        let message = NewMessage { account_id: self.account, folder_id: self.inbox, uid: Some(uid), flags: &Flags::default(), parsed: &parsed, source: b"" };
        self.database.insert_message(&message).unwrap().unwrap()
    }
}

#[test]
fn a_change_under_way_outlives_what_the_server_says() {
    let mailbox = mailbox();
    let database = &mailbox.database;
    let message = mailbox.receive(1, "a", &[]);
    database.apply(&[message], &Change::Seen(true)).unwrap();
    database.apply(&[message], &Change::MoveTo(mailbox.archive)).unwrap();

    let unread = [(1, Flags::default())];
    database.update_flags(mailbox.inbox, &unread, false).unwrap();
    let shown = database.message(message).unwrap();
    assert!(shown.seen);
    assert_eq!(shown.folder_id, mailbox.archive);

    // once the queue is empty, the server is right
    for operation in database.pending(mailbox.account).unwrap() {
        database.finish(operation.id).unwrap();
    }
    database.update_flags(mailbox.inbox, &unread, false).unwrap();
    let shown = database.message(message).unwrap();
    assert!(!shown.seen);
    assert_eq!(shown.folder_id, mailbox.inbox);
}

#[test]
fn a_conversation_joins_in_whatever_order_it_arrives() {
    let mailbox = mailbox();
    mailbox.receive(3, "c", &["a", "b"]);
    mailbox.receive(1, "a", &[]);
    let middle = mailbox.receive(2, "b", &["a"]);
    let thread = mailbox.database.message(middle).unwrap().thread_id;
    let order: Vec<_> = mailbox.database.thread(thread).unwrap().into_iter().filter_map(|message| message.envelope.message_id).collect();
    assert_eq!(order, ["a", "b", "c"]);
}

#[test]
fn every_list_can_be_read() {
    let mailbox = mailbox();
    let database = &mailbox.database;
    let message = mailbox.receive(1, "a", &[]);
    let label = database.create_label("Travel", "#000000", "Travel").unwrap();
    database.apply(&[message], &Change::Label { id: label, on: true }).unwrap();
    database.apply(&[message], &Change::Flagged(true)).unwrap();

    assert_eq!(database.navigation().unwrap().inbox_unread, 1);
    for view in [MailView::Inbox, MailView::Flagged, MailView::Folder(mailbox.inbox), MailView::Label(label)] {
        for search in ["", "hut"] {
            for grouped in [true, false] {
                let query = ConversationQuery { view: view.clone(), search: search.into(), unread_only: true, limit: 10 };
                assert_eq!(database.conversations(&query, grouped).unwrap().len(), 1, "{view:?} {search:?} grouped: {grouped}");
            }
        }
    }
}
