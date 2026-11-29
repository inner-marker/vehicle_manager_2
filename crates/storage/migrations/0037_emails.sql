-- Final once merged into dev (decision #062).
-- Phase 6 milestone 4 step 4h: optional email (sub-plan 03; decision #091; phase-6.md
-- milestone 4).
--
-- - `user_emails`: a person's optional email address, as typed, and `email_key`, the same in
--   lowercase, unique, so two people can't share one. For reset links (and the new-user link,
--   4i). The server's own: never synced.
-- - `email_links`: open links sent by email, by the SHA-256 of their token (never the token):
--   whose, what for (`reset` or, from 4i, `new-user`), when made, and when they stop working.
--   A link is deleted when used; a new one of the same kind replaces the old. The server's
--   own: never synced.

CREATE TABLE user_emails (
    user_id   BLOB PRIMARY KEY REFERENCES users (id),
    email     TEXT NOT NULL,
    email_key TEXT NOT NULL UNIQUE
) STRICT;

CREATE TABLE email_links (
    token_hash TEXT    PRIMARY KEY NOT NULL,
    user_id    BLOB    NOT NULL REFERENCES users (id),
    purpose    TEXT    NOT NULL,
    created_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL
) STRICT;

CREATE INDEX email_links_by_user ON email_links (user_id, purpose);
