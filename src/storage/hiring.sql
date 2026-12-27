CREATE TABLE jobs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    revision INTEGER NOT NULL DEFAULT 1,
    details BLOB NOT NULL,
    closed INTEGER NOT NULL DEFAULT 0 CHECK(closed IN (0,1)),
    created INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;
CREATE TABLE applications (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    job INTEGER NOT NULL REFERENCES jobs(id),
    applicant INTEGER NOT NULL REFERENCES applicants(id) ON DELETE CASCADE,
    stage INTEGER NOT NULL DEFAULT 0 CHECK(stage BETWEEN 0 AND 6),
    revision INTEGER NOT NULL DEFAULT 1,
    applied INTEGER NOT NULL DEFAULT (unixepoch()),
    UNIQUE(job,applicant)
) STRICT;
CREATE INDEX application_person ON applications(applicant);
CREATE TABLE transitions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    application INTEGER NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    stage INTEGER NOT NULL CHECK(stage BETWEEN 0 AND 6),
    changed INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;
CREATE INDEX transition_history ON transitions(application,id);
PRAGMA user_version=2;
