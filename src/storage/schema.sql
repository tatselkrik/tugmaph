CREATE TABLE applicants (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    revision INTEGER NOT NULL DEFAULT 1,
    archived INTEGER NOT NULL DEFAULT 0 CHECK(archived IN (0,1)),
    updated INTEGER NOT NULL DEFAULT (unixepoch()),
    profile BLOB NOT NULL,
    evidence BLOB NOT NULL,
    document BLOB NOT NULL
) STRICT;
PRAGMA user_version = 1;
