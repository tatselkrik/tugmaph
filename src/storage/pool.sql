ALTER TABLE applicants ADD COLUMN pooled INTEGER NOT NULL DEFAULT 0
    CHECK (pooled IN (0, 1) AND (pooled = 0 OR archived = 0));
PRAGMA user_version = 5;
