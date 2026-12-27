CREATE TABLE records (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    revision INTEGER NOT NULL DEFAULT 1,
    application INTEGER NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    offer INTEGER NOT NULL CHECK(offer IN (0,1)),
    details BLOB NOT NULL
) STRICT;
CREATE INDEX records_by_application ON records(application);
CREATE UNIQUE INDEX application_offer ON records(application) WHERE offer=1;
PRAGMA user_version=4;
