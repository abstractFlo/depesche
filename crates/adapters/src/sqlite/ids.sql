-- Ids of messages and drafts are never given twice: a window can still hold the id of one that is gone.
CREATE TABLE ids (id INTEGER PRIMARY KEY AUTOINCREMENT);
INSERT INTO ids SELECT max(ifnull((SELECT max(id) FROM messages), 0), ifnull((SELECT max(id) FROM drafts), 0)) + 1;
