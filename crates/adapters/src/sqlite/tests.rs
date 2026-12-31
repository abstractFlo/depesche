//! What a sync must never get wrong: losing a change of the user, or taking apart a conversation.

use depesche_application::ports::{AccountStore, Change, DraftStore, File, Flags, MessageStore, NewMessage, ParsedMessage, PreferenceStore, RemoteFolder};
use depesche_application::view::{ConversationQuery, MailView};
use depesche_domain::account::{AccountProfile, Security, Server};
use depesche_domain::draft::{BodyFormat, DraftContent, DraftOrigin};
use depesche_domain::folder::FolderRole;
use depesche_domain::id::{AccountId, DraftId, FolderId, MessageId};
use depesche_domain::message::Envelope;

use super::*;

struct Mailbox {
    database: Database,
    account: AccountId,
    inbox: FolderId,
    archive: FolderId,
}

fn mailbox() -> Mailbox {
    let database = Database::prepare(encryption::open(Path::new(":memory:"), &[7; 32]).unwrap()).unwrap();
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
fn a_late_save_reaches_no_other_draft() {
    let mailbox = mailbox();
    let database = &mailbox.database;
    let content = |subject: &str| DraftContent {
        account_id: mailbox.account,
        to: Vec::new(),
        cc: Vec::new(),
        bcc: Vec::new(),
        subject: subject.into(),
        format: BodyFormat::Plain,
        body: String::new(),
        signature_id: None,
        quote: None,
    };
    let sent = database.create_draft(&content("sent"), &DraftOrigin::default()).unwrap();
    database.delete_draft(sent).unwrap();
    let next = database.create_draft(&content("next"), &DraftOrigin::default()).unwrap();
    assert!(database.update_draft(sent, &content("late")).is_err());
    assert_eq!(database.draft(next).unwrap().content.subject, "next");

    let file = File { name: "a".into(), media_type: "text/plain".into(), content: b"a".to_vec() };
    database.add_attachment(next, &file).unwrap();
    let attachment = database.draft(next).unwrap().attachments[0].id;
    database.remove_attachment(sent, attachment).unwrap();
    assert_eq!(database.draft(next).unwrap().attachments.len(), 1);
}

#[test]
fn a_readable_database_becomes_an_encrypted_one() {
    let folder = std::env::temp_dir().join(format!("depesche-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&folder).unwrap();
    let (running, path) = (folder.join("running.db"), folder.join("mail.db"));
    let old = Connection::open(&running).unwrap();
    old.execute_batch("PRAGMA journal_mode = WAL").unwrap();
    old.execute_batch(MIGRATIONS[0]).unwrap();
    old.execute_batch(MIGRATIONS[1]).unwrap();
    old.execute_batch(
        r#"PRAGMA user_version = 2;
        INSERT INTO accounts VALUES (1, '{}');
        INSERT INTO threads VALUES (8);
        DELETE FROM threads;
        INSERT INTO drafts VALUES (5, 1, '{"accountId":1,"to":[],"cc":[],"bcc":[],"subject":"Kuendigung","format":"plain","body":"","signatureId":null,"quote":null}', '{"answers":null,"references":[]}', 0);
        INSERT INTO message_search (rowid, subject, people, text) VALUES (1, 'Kuendigung', '', '');"#,
    )
    .unwrap();
    // as after a crash: the newest changes are still in the write-ahead log
    std::fs::copy(&running, &path).unwrap();
    std::fs::copy(folder.join("running.db-wal"), folder.join("mail.db-wal")).unwrap();
    drop(old);
    assert!(!is_encrypted(&path).unwrap());

    let key = [7; 32];
    for _ in 0..2 {
        let database = Database::open(&path, &key).unwrap();
        let draft = database.draft(DraftId(5)).unwrap();
        assert_eq!(draft.content.subject, "Kuendigung");
        assert!(database.create_draft(&draft.content, &draft.origin).unwrap() > draft.id);
        let found: u32 = database.one("", "SELECT count(*) FROM message_search WHERE message_search MATCH 'kuendigung'", [], |row| row.get(0)).unwrap();
        assert_eq!(found, 1);
        // a conversation's id must not come back either
        assert!(database.insert("INSERT INTO threads DEFAULT VALUES", []).unwrap() > 8);
    }
    assert!(is_encrypted(&path).unwrap());
    assert!(fits(&path, &key).unwrap() && !fits(&path, &[8; 32]).unwrap());
    set_aside(&path).unwrap();
    assert!(Database::open(&path, &[8; 32]).unwrap().accounts().unwrap().is_empty());

    std::fs::remove_file(running).unwrap();
    for file in std::fs::read_dir(&folder).unwrap() {
        let content = std::fs::read(file.unwrap().path()).unwrap();
        assert!(!content.windows(10).any(|bytes| bytes == b"Kuendigung"));
    }
    std::fs::remove_dir_all(folder).unwrap();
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

#[test]
fn a_hidden_folder_stays_hidden_until_the_app_needs_it() {
    let Mailbox { database, account, .. } = mailbox();
    let folder = |name: &str, role| RemoteFolder { remote_name: name.into(), delimiter: None, name: name.into(), depth: 0, role };
    let sync = |role| database.save_folders(account, &[folder("INBOX", FolderRole::Inbox), folder("INBOX.Trash", role)]).unwrap();
    let shown = || database.navigation().unwrap().folders.len();
    sync(FolderRole::Other);
    let id = database.folders(account).unwrap()[1].id;

    database.set_hidden(&[id], true).unwrap();
    sync(FolderRole::Other);
    assert_eq!(shown(), 1);

    // shown again while the server was being told to hide it: it still has to hear about that
    database.set_hidden(&[id], false).unwrap();
    database.finish_subscription(id, true).unwrap();
    assert_eq!(database.due_subscriptions(account).unwrap().len(), 1);

    database.set_hidden(&[id], true).unwrap();
    sync(FolderRole::Trash);
    assert_eq!(shown(), 2);
}
