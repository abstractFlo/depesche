-- What sets the names of a folder's subfolders apart on the server. NULL until the next sync.
ALTER TABLE folders ADD COLUMN delimiter TEXT;
