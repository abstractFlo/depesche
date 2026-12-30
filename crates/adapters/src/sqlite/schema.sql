CREATE TABLE accounts (
    id INTEGER PRIMARY KEY,
    profile TEXT NOT NULL
);

CREATE TABLE folders (
    id INTEGER PRIMARY KEY,
    account_id INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    remote_name TEXT NOT NULL,
    name TEXT NOT NULL,
    depth INTEGER NOT NULL,
    role TEXT NOT NULL,
    position INTEGER NOT NULL,
    uid_validity INTEGER,
    UNIQUE (account_id, remote_name)
);

CREATE TABLE messages (
    id INTEGER PRIMARY KEY,
    account_id INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    -- where the app shows the message, and where the server has it: a move under way sets them apart
    folder_id INTEGER NOT NULL REFERENCES folders (id) ON DELETE CASCADE,
    remote_folder_id INTEGER REFERENCES folders (id) ON DELETE CASCADE,
    uid INTEGER,
    thread_id INTEGER NOT NULL,
    message_id TEXT,
    envelope TEXT NOT NULL,
    date INTEGER NOT NULL,
    preview TEXT NOT NULL,
    attachments TEXT NOT NULL,
    seen INTEGER NOT NULL,
    flagged INTEGER NOT NULL,
    answered INTEGER NOT NULL,
    -- removed by the user, not yet by the server
    deleted INTEGER NOT NULL DEFAULT 0,
    UNIQUE (remote_folder_id, uid)
);
CREATE INDEX messages_by_folder ON messages (folder_id, date DESC);
CREATE INDEX messages_by_thread ON messages (thread_id);
CREATE INDEX messages_by_account ON messages (account_id);

CREATE TABLE message_sources (
    message_id INTEGER PRIMARY KEY REFERENCES messages (id) ON DELETE CASCADE,
    source BLOB NOT NULL
);

-- Which conversation a Message-ID belongs to, known or only referred to.
CREATE TABLE thread_links (
    account_id INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    message_id TEXT NOT NULL,
    thread_id INTEGER NOT NULL,
    PRIMARY KEY (account_id, message_id)
) WITHOUT ROWID;
CREATE INDEX thread_links_by_thread ON thread_links (thread_id);
CREATE TABLE threads (id INTEGER PRIMARY KEY AUTOINCREMENT);

CREATE VIRTUAL TABLE message_search USING fts5 (subject, people, text, content = '', contentless_delete = 1, tokenize = 'unicode61 remove_diacritics 2');
CREATE TRIGGER message_search_delete AFTER DELETE ON messages BEGIN
    DELETE FROM message_search WHERE rowid = old.id;
END;

CREATE TABLE operations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    message_id INTEGER NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
    change TEXT NOT NULL
);
CREATE INDEX operations_by_message ON operations (message_id);

CREATE TABLE labels (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    color TEXT NOT NULL,
    keyword TEXT NOT NULL UNIQUE COLLATE NOCASE
);
CREATE TABLE message_labels (
    message_id INTEGER NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
    label_id INTEGER NOT NULL REFERENCES labels (id) ON DELETE CASCADE,
    PRIMARY KEY (message_id, label_id)
) WITHOUT ROWID;
CREATE INDEX message_labels_by_label ON message_labels (label_id);

CREATE TABLE signatures (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    html TEXT NOT NULL
);

CREATE TABLE settings (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    value TEXT NOT NULL
);

CREATE TABLE drafts (
    id INTEGER PRIMARY KEY,
    account_id INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    content TEXT NOT NULL,
    origin TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE draft_attachments (
    id INTEGER PRIMARY KEY,
    draft_id INTEGER NOT NULL REFERENCES drafts (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    media_type TEXT NOT NULL,
    content BLOB NOT NULL
);
