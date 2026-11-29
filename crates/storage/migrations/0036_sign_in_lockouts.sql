-- Final once merged into dev (decision #062).
-- Phase 6 milestone 4 step 4f: lasting sign-in lockouts (sub-plan 04 §5.1; decision #071;
-- phase-6.md milestone 4).
--
-- - `sign_in_lockouts`: the sign-in limiter's state per key (`user:<username>` or
--   `client:<address>`), so a restart doesn't clear it: the failure times still in the
--   15-minute window (a JSON list of Unix milliseconds), when the key is locked until, how
--   many lockouts in a row (each doubles the next, up to a day), and the last failure. A good
--   sign-in deletes its username's row. The server's own: never synced.

CREATE TABLE sign_in_lockouts (
    key TEXT PRIMARY KEY NOT NULL,
    failures TEXT NOT NULL,
    locked_until_ms INTEGER,
    lockouts INTEGER NOT NULL DEFAULT 0,
    last_failure_ms INTEGER NOT NULL
) STRICT;
