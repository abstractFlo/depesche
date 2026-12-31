use depesche_application::ports::{Change, Flags, MessageStore, NewMessage, Operation, RemoteFolder, RemoteLocation};
use depesche_application::view::{ConversationQuery, ConversationSummary, MailView, Navigation};
use depesche_application::{Error, Result};
use depesche_domain::folder::Folder;
use depesche_domain::id::{AccountId, FolderId, LabelId, MessageId, OperationId, ThreadId};
use depesche_domain::message::Message;
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, Row, params_from_iter};

use super::{Database, all, execute, failed, json, new_id, optional, to_json};

const FOLDERS: &str = "
    SELECT folders.*,
        (SELECT count(*) FROM messages WHERE folder_id = folders.id AND NOT deleted AND NOT seen) AS unread,
        (SELECT count(*) FROM messages WHERE folder_id = folders.id AND NOT deleted) AS total
    FROM folders";

const MESSAGES: &str = "
    SELECT messages.*, (SELECT group_concat(label_id) FROM message_labels WHERE message_id = messages.id) AS label_ids
    FROM messages";

/// For lists that span folders: messages neither discarded nor in a folder the user has hidden.
const IN_SIGHT: &str = "messages.folder_id NOT IN (SELECT id FROM folders WHERE hidden OR role IN ('\"junk\"', '\"trash\"'))";

fn read_folder(row: &Row<'_>) -> rusqlite::Result<Folder> {
    Ok(Folder {
        id: FolderId(row.get("id")?),
        account_id: AccountId(row.get("account_id")?),
        remote_name: row.get("remote_name")?,
        delimiter: row.get("delimiter")?,
        name: row.get("name")?,
        depth: row.get("depth")?,
        role: json(row, "role")?,
        hidden: row.get("hidden")?,
        unread: row.get("unread")?,
        total: row.get("total")?,
    })
}

fn read_message(row: &Row<'_>) -> rusqlite::Result<Message> {
    let labels: Option<String> = row.get("label_ids")?;
    Ok(Message {
        id: MessageId(row.get("id")?),
        account_id: AccountId(row.get("account_id")?),
        folder_id: FolderId(row.get("folder_id")?),
        thread_id: ThreadId(row.get("thread_id")?),
        envelope: json(row, "envelope")?,
        preview: row.get("preview")?,
        seen: row.get("seen")?,
        flagged: row.get("flagged")?,
        answered: row.get("answered")?,
        label_ids: labels.iter().flat_map(|ids| ids.split(',')).filter_map(|id| id.parse().ok().map(LabelId)).collect(),
        attachments: json(row, "attachments")?,
    })
}

impl MessageStore for Database {
    fn navigation(&self) -> Result<Navigation> {
        let connection = self.connection();
        let count = |sql: &str| connection.prepare_cached(sql).and_then(|mut statement| statement.query_row([], |row| row.get(0))).map_err(failed);
        Ok(Navigation {
            folders: all(&connection, &format!("{FOLDERS} WHERE NOT hidden ORDER BY account_id, position"), [], read_folder)?,
            inbox_unread: count("SELECT count(*) FROM messages JOIN folders ON folders.id = folder_id WHERE role = '\"inbox\"' AND NOT deleted AND NOT seen")?,
            flagged: count(&format!("SELECT count(*) FROM messages WHERE flagged AND NOT deleted AND {IN_SIGHT}"))?,
            label_unread: all(
                &connection,
                &format!(
                    "SELECT label_id, count(*) FROM message_labels JOIN messages ON messages.id = message_labels.message_id
                     WHERE NOT seen AND NOT deleted AND {IN_SIGHT} GROUP BY label_id"
                ),
                [],
                |row| Ok((LabelId(row.get(0)?), row.get(1)?)),
            )?,
            drafts: count("SELECT count(*) FROM drafts")?,
        })
    }

    fn folders(&self, account: AccountId) -> Result<Vec<Folder>> {
        self.all(&format!("{FOLDERS} WHERE account_id = ? ORDER BY position"), [account.0], read_folder)
    }

    fn folder(&self, id: FolderId) -> Result<Folder> {
        self.one("the folder", &format!("{FOLDERS} WHERE id = ?"), [id.0], read_folder)
    }

    fn save_folders(&self, account: AccountId, folders: &[RemoteFolder]) -> Result<()> {
        self.transaction(|transaction| {
            let names = to_json(&folders.iter().map(|folder| folder.remote_name.as_str()).collect::<Vec<_>>())?;
            execute(transaction, "DELETE FROM folders WHERE account_id = ? AND remote_name NOT IN (SELECT value FROM json_each(?))", (account.0, names))?;
            for (position, folder) in (0_i64..).zip(folders) {
                execute(
                    transaction,
                    "INSERT INTO folders (account_id, remote_name, delimiter, name, depth, role, position) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                     ON CONFLICT DO UPDATE SET delimiter = excluded.delimiter, name = excluded.name, depth = excluded.depth, role = excluded.role, position = excluded.position,
                         hidden = hidden AND ?8",
                    (account.0, &folder.remote_name, &folder.delimiter, &folder.name, folder.depth, to_json(&folder.role)?, position, folder.role.can_be_hidden()),
                )?;
            }
            Ok(())
        })
    }

    fn set_hidden(&self, folders: &[FolderId], hidden: bool) -> Result<()> {
        self.execute("UPDATE folders SET hidden = ?, subscription_due = 1 WHERE id IN (SELECT value FROM json_each(?))", (hidden, to_json(&folders)?)).map(drop)
    }

    fn due_subscriptions(&self, account: AccountId) -> Result<Vec<Folder>> {
        self.all(&format!("{FOLDERS} WHERE account_id = ? AND subscription_due ORDER BY position"), [account.0], read_folder)
    }

    fn finish_subscription(&self, folder: FolderId, hidden: bool) -> Result<()> {
        self.execute("UPDATE folders SET subscription_due = 0 WHERE id = ? AND hidden = ?", (folder.0, hidden)).map(drop)
    }

    fn open_folder(&self, folder: FolderId, uid_validity: u32) -> Result<bool> {
        self.transaction(|transaction| {
            let known: Option<Option<u32>> = optional(transaction, "SELECT uid_validity FROM folders WHERE id = ?", [folder.0], |row| row.get(0))?;
            let known = known.flatten();
            if known != Some(uid_validity) {
                execute(transaction, "DELETE FROM messages WHERE remote_folder_id = ?", [folder.0])?;
                execute(transaction, "UPDATE folders SET uid_validity = ? WHERE id = ?", (uid_validity, folder.0))?;
            }
            Ok(known == Some(uid_validity))
        })
    }

    fn uids(&self, folder: FolderId) -> Result<Vec<u32>> {
        self.all("SELECT uid FROM messages WHERE remote_folder_id = ?", [folder.0], |row| row.get(0))
    }

    fn insert_message(&self, message: &NewMessage<'_>) -> Result<Option<MessageId>> {
        self.transaction(|transaction| {
            let envelope = &message.parsed.envelope;
            let thread = join_thread(transaction, message)?;
            let id = new_id(transaction)?;
            let inserted = execute(
                transaction,
                "INSERT INTO messages (id, account_id, folder_id, remote_folder_id, uid, thread_id, message_id, envelope, date, preview, attachments, seen, flagged, answered)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT DO NOTHING",
                (
                    id,
                    message.account_id.0,
                    message.folder_id.0,
                    message.uid.map(|_| message.folder_id.0),
                    message.uid,
                    thread,
                    &envelope.message_id,
                    to_json(envelope)?,
                    envelope.date,
                    &message.parsed.preview,
                    to_json(&message.parsed.attachments)?,
                    message.flags.seen,
                    message.flags.flagged,
                    message.flags.answered,
                ),
            )?;
            if inserted == 0 {
                return Ok(None);
            }
            execute(transaction, "INSERT INTO message_sources VALUES (?, ?)", (id, message.source))?;
            let people: Vec<_> = envelope.from.iter().chain(&envelope.to).chain(&envelope.cc).map(ToString::to_string).collect();
            execute(
                transaction,
                "INSERT INTO message_search (rowid, subject, people, text) VALUES (?, ?, ?, ?)",
                (id, &envelope.subject, people.join(" "), &message.parsed.text),
            )?;
            set_labels(transaction, id, &message.flags.keywords)?;
            Ok(Some(MessageId(id)))
        })
    }

    fn remove_uids(&self, folder: FolderId, uids: &[u32]) -> Result<()> {
        self.execute("DELETE FROM messages WHERE remote_folder_id = ? AND uid IN (SELECT value FROM json_each(?))", (folder.0, to_json(&uids)?)).map(drop)
    }

    fn update_flags(&self, folder: FolderId, flags: &[(u32, Flags)], keep_labels: bool) -> Result<bool> {
        self.transaction(|transaction| {
            let mut changed = false;
            for (uid, flags) in flags {
                // a change of the user under way is newer than what the server says
                let id: Option<i64> = optional(
                    transaction,
                    "SELECT id FROM messages WHERE remote_folder_id = ? AND uid = ? AND NOT EXISTS (SELECT 1 FROM operations WHERE message_id = messages.id)",
                    (folder.0, uid),
                    |row| row.get(0),
                )?;
                let Some(id) = id else { continue };
                changed |= execute(
                    transaction,
                    "UPDATE messages SET seen = ?1, flagged = ?2, answered = ?3, folder_id = remote_folder_id, deleted = 0
                     WHERE id = ?4 AND (seen, flagged, answered, folder_id, deleted) IS NOT (?1, ?2, ?3, remote_folder_id, 0)",
                    (flags.seen, flags.flagged, flags.answered, id),
                )? > 0;
                if !keep_labels {
                    changed |= set_labels(transaction, id, &flags.keywords)?;
                }
            }
            Ok(changed)
        })
    }

    fn conversations(&self, query: &ConversationQuery, grouped: bool) -> Result<Vec<ConversationSummary>> {
        let mut conditions = vec!["NOT messages.deleted".to_owned()];
        let mut values: Vec<Value> = Vec::new();
        match query.view {
            MailView::Inbox => conditions.push("messages.folder_id IN (SELECT id FROM folders WHERE role = '\"inbox\"')".to_owned()),
            MailView::Flagged => conditions.push(format!("messages.flagged AND {IN_SIGHT}")),
            MailView::Folder(id) => {
                conditions.push("messages.folder_id = ?".to_owned());
                values.push(id.0.into());
            }
            MailView::Label(id) => {
                conditions.push(format!("messages.id IN (SELECT message_id FROM message_labels WHERE label_id = ?) AND {IN_SIGHT}"));
                values.push(id.0.into());
            }
        }
        if let Some(words) = search_words(&query.search) {
            conditions.push("messages.id IN (SELECT rowid FROM message_search WHERE message_search MATCH ?)".to_owned());
            values.push(words.into());
        }
        let key = if grouped { "messages.thread_id" } else { "messages.id" };
        let having = if query.unread_only { "HAVING min(messages.seen) = 0" } else { "" };
        let sql = format!(
            "SELECT group_concat(messages.id ORDER BY messages.date DESC, messages.id DESC) AS ids, min(messages.seen) AS seen,
                    max(messages.flagged) AS flagged, max(messages.attachments <> '[]') AS has_attachments
             FROM messages WHERE {} GROUP BY {key} {having} ORDER BY max(messages.date) DESC, max(messages.id) DESC LIMIT ?",
            conditions.join(" AND ")
        );
        values.push(i64::from(query.limit).into());

        let connection = self.connection();
        let rows = all(&connection, &sql, params_from_iter(values), |row| {
            let ids: String = row.get("ids")?;
            let ids: Vec<_> = ids.split(',').filter_map(|id| id.parse().ok().map(MessageId)).collect();
            Ok((ids, row.get::<_, bool>("seen")?, row.get("flagged")?, row.get("has_attachments")?))
        })?;
        rows.into_iter()
            .map(|(message_ids, seen, flagged, has_attachments)| {
                let newest = message_ids.first().ok_or_else(|| Error::NotFound("the message".to_owned()))?;
                let latest = message(&connection, newest.0)?;
                let (message_count, participants) = if grouped { thread_facts(&connection, &latest)? } else { (1, sender_of(&latest)) };
                Ok(ConversationSummary {
                    thread_id: latest.thread_id,
                    label_ids: all(
                        &connection,
                        "SELECT DISTINCT label_id FROM message_labels WHERE message_id IN (SELECT value FROM json_each(?)) ORDER BY label_id",
                        [to_json(&message_ids)?],
                        |row| row.get(0).map(LabelId),
                    )?,
                    latest,
                    message_ids,
                    message_count,
                    unread: !seen,
                    flagged,
                    has_attachments,
                    participants,
                })
            })
            .collect()
    }

    fn message(&self, id: MessageId) -> Result<Message> {
        message(&self.connection(), id.0)
    }

    fn thread(&self, id: ThreadId) -> Result<Vec<Message>> {
        self.all(&format!("{MESSAGES} WHERE thread_id = ? AND NOT deleted ORDER BY date, id"), [id.0], read_message)
    }

    fn source(&self, id: MessageId) -> Result<Vec<u8>> {
        self.one("the message", "SELECT source FROM message_sources WHERE message_id = ?", [id.0], |row| row.get(0))
    }

    fn apply(&self, messages: &[MessageId], change: &Change) -> Result<()> {
        let record = to_json(change)?;
        self.transaction(|transaction| {
            for MessageId(id) in messages {
                match change {
                    Change::Seen(on) => execute(transaction, "UPDATE messages SET seen = ? WHERE id = ?", (on, id))?,
                    Change::Flagged(on) => execute(transaction, "UPDATE messages SET flagged = ? WHERE id = ?", (on, id))?,
                    Change::Answered => execute(transaction, "UPDATE messages SET answered = 1 WHERE id = ?", [id])?,
                    Change::Label { id: label, on: true } => execute(transaction, "INSERT OR IGNORE INTO message_labels VALUES (?, ?)", (id, label.0))?,
                    Change::Label { id: label, on: false } => {
                        execute(transaction, "DELETE FROM message_labels WHERE message_id = ? AND label_id = ?", (id, label.0))?
                    }
                    Change::MoveTo(folder) => execute(transaction, "UPDATE messages SET folder_id = ? WHERE id = ?", (folder.0, id))?,
                    Change::Delete => execute(transaction, "UPDATE messages SET deleted = 1 WHERE id = ?", [id])?,
                    Change::Upload => 0,
                };
                execute(transaction, "INSERT INTO operations (message_id, change) SELECT id, ? FROM messages WHERE id = ?", (&record, id))?;
            }
            Ok(())
        })
    }

    fn pending(&self, account: AccountId) -> Result<Vec<Operation>> {
        self.all(
            "SELECT operations.* FROM operations JOIN messages ON messages.id = operations.message_id WHERE account_id = ? ORDER BY operations.id",
            [account.0],
            |row| Ok(Operation { id: OperationId(row.get("id")?), message_id: MessageId(row.get("message_id")?), change: json(row, "change")? }),
        )
    }

    fn remote_location(&self, message: MessageId) -> Result<Option<RemoteLocation>> {
        optional(
            &self.connection(),
            "SELECT remote_name, uid FROM messages JOIN folders ON folders.id = remote_folder_id WHERE messages.id = ? AND uid IS NOT NULL",
            [message.0],
            |row| Ok(RemoteLocation { folder: row.get(0)?, uid: row.get(1)? }),
        )
    }

    fn set_remote_location(&self, message: MessageId, folder: FolderId, uid: u32) -> Result<()> {
        self.transaction(|transaction| {
            execute(transaction, "DELETE FROM messages WHERE remote_folder_id = ? AND uid = ? AND id <> ?", (folder.0, uid, message.0))?;
            execute(transaction, "UPDATE messages SET remote_folder_id = ?, uid = ? WHERE id = ?", (folder.0, uid, message.0)).map(drop)
        })
    }

    fn relocate(&self, from: FolderId, to: FolderId, messages: &[(u32, String)]) -> Result<()> {
        self.transaction(|transaction| {
            for (uid, message_id) in messages {
                execute(
                    transaction,
                    "UPDATE OR IGNORE messages SET folder_id = ?1, remote_folder_id = ?1, uid = ?2
                     WHERE id = (SELECT id FROM messages WHERE remote_folder_id = ?3 AND message_id = ?4 LIMIT 1)",
                    (to.0, uid, from.0, message_id),
                )?;
            }
            Ok(())
        })
    }

    fn finish(&self, operation: OperationId) -> Result<()> {
        self.execute("DELETE FROM operations WHERE id = ?", [operation.0]).map(drop)
    }

    fn forget(&self, message: MessageId) -> Result<()> {
        self.execute("DELETE FROM messages WHERE id = ?", [message.0]).map(drop)
    }
}

fn message(connection: &Connection, id: i64) -> Result<Message> {
    optional(connection, &format!("{MESSAGES} WHERE id = ?"), [id], read_message)?.ok_or_else(|| Error::NotFound("the message".to_owned()))
}

/// Finds the conversation a message continues, starts one, or makes one of several that turn out to belong together.
fn join_thread(connection: &Connection, message: &NewMessage<'_>) -> Result<i64> {
    let envelope = &message.parsed.envelope;
    let ids: Vec<&String> = envelope.references.iter().chain(&envelope.message_id).collect();
    let account = message.account_id.0;
    let known: Vec<i64> = all(
        connection,
        "SELECT DISTINCT thread_id FROM thread_links WHERE account_id = ? AND message_id IN (SELECT value FROM json_each(?)) ORDER BY thread_id",
        (account, to_json(&ids)?),
        |row| row.get(0),
    )?;
    let thread = if let Some(oldest) = known.first() {
        *oldest
    } else {
        execute(connection, "INSERT INTO threads DEFAULT VALUES", [])?;
        connection.last_insert_rowid()
    };
    for other in known.iter().skip(1) {
        execute(connection, "UPDATE messages SET thread_id = ? WHERE thread_id = ?", (thread, other))?;
        execute(connection, "UPDATE thread_links SET thread_id = ? WHERE thread_id = ?", (thread, other))?;
    }
    for id in ids {
        execute(connection, "INSERT OR IGNORE INTO thread_links VALUES (?, ?, ?)", (account, id, thread))?;
    }
    Ok(thread)
}

/// Gives a message the labels its keywords stand for. True when that changed something.
fn set_labels(connection: &Connection, message: i64, keywords: &[String]) -> Result<bool> {
    const WANTED: &str = "SELECT id FROM labels WHERE keyword COLLATE NOCASE IN (SELECT value FROM json_each(?))";
    let keywords = to_json(&keywords)?;
    let removed = execute(connection, &format!("DELETE FROM message_labels WHERE message_id = ? AND label_id NOT IN ({WANTED})"), (message, &keywords))?;
    let added = execute(
        connection,
        "INSERT OR IGNORE INTO message_labels SELECT ?, id FROM labels WHERE keyword COLLATE NOCASE IN (SELECT value FROM json_each(?))",
        (message, &keywords),
    )?;
    Ok(removed + added > 0)
}

/// How many messages a conversation has and who wrote them, oldest first.
fn thread_facts(connection: &Connection, latest: &Message) -> Result<(u32, Vec<String>)> {
    let filter = format!("thread_id = ?1 AND NOT deleted AND (folder_id = ?2 OR {IN_SIGHT})");
    let count = connection
        .prepare_cached(&format!("SELECT count(DISTINCT iif(message_id IS NULL, id, envelope)) FROM messages WHERE {filter}"))
        .and_then(|mut statement| statement.query_row((latest.thread_id.0, latest.folder_id.0), |row| row.get(0)).optional())
        .map_err(failed)?
        .unwrap_or(1);
    let participants = all(
        connection,
        &format!(
            "SELECT coalesce(envelope ->> '$.from.name', envelope ->> '$.from.address') AS author FROM messages
             WHERE {filter} AND author IS NOT NULL GROUP BY author ORDER BY min(date)"
        ),
        (latest.thread_id.0, latest.folder_id.0),
        |row| row.get(0),
    )?;
    Ok((count, participants))
}

fn sender_of(message: &Message) -> Vec<String> {
    message.envelope.from.iter().map(|from| from.display_name().to_owned()).collect()
}

/// All words have to occur, each at least as the start of one.
fn search_words(search: &str) -> Option<String> {
    let words: Vec<_> = search.split_whitespace().map(|word| format!("\"{}\"*", word.replace('"', "\"\""))).collect();
    (!words.is_empty()).then(|| words.join(" "))
}
