-- Final once merged into dev (decision #062).
-- Phase 6 milestone 6 step 6c: import and export (decision #093; phaseplan-6.md milestone 6).
--
-- - `archive_imports`: each archive imported (a vehicle file, 6d) or restored (a backup, 6e):
--   the file's own ID (from its manifest), its kind, the database it came from, when, by whom,
--   and what was added (JSON, for the history). Importing the same file twice is refused by
--   its `archive_id`; a copy of it (new IDs for everything) is listed again. The server's own:
--   never synced.
--
-- Its other purpose: a new migration makes the schema check stop an older desktop and ask it
-- to update. An older desktop can't read a custom role holding 6c's new `export-vehicle`
-- permission.

CREATE TABLE archive_imports (
    id               BLOB    PRIMARY KEY CHECK (length(id) = 16),
    archive_id       BLOB    NOT NULL CHECK (length(archive_id) = 16),
    kind             TEXT    NOT NULL CHECK (kind IN ('vehicle', 'backup')),
    from_database_id BLOB    NOT NULL CHECK (length(from_database_id) = 16),
    as_copy          INTEGER NOT NULL CHECK (as_copy IN (0, 1)),
    imported_ms      INTEGER NOT NULL,
    user_id          BLOB    CHECK (user_id IS NULL OR length(user_id) = 16),
    summary          TEXT    NOT NULL DEFAULT '{}'
) STRICT;

CREATE INDEX archive_imports_by_archive ON archive_imports (archive_id);
