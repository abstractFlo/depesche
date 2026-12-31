ALTER TABLE folders ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0;
-- The user showed or hid the folder, and the server has not been told to change its subscription yet.
ALTER TABLE folders ADD COLUMN subscription_due INTEGER NOT NULL DEFAULT 0;
