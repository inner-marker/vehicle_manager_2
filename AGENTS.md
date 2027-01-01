# AGENTS.md

Instructions for AI coding agents (Claude Code, GitHub Copilot, and others) working on this repository. Humans should follow them too.

The global rules (workflow, access, git, code quality, testing, privacy and logging, planning, and the language rules) apply here. This file adds what is specific to this project, and **wins where they conflict**.

---

## 1. Read first

- **Layout options for new or redesigned screens** are saved in `docs/ui-sketches/`. Build the one the human chooses (decision #040).
- **Each phase's open questions** are in `docs/plan.md` §10, "Open Questions by Phase".
- **Digital signatures are on hold:** don't implement any part of them until the human's records and signatures plan, `docs/sub-plans/01-signatures-and-records.md` (draft), is reviewed and confirmed (`docs/ideas-to-discuss.md` idea 12).
- **`../xplm-oxide`** (the human's X-Plane plugin library) is a **read-only reference** for conventions, or when a task mentions it. Ask for read access first, as the global access rule describes. Never edit it, and don't add it as a dependency unless that is recorded in `docs/decisions.md`.

## 2. Pinned versions

These crates change quickly, so be especially careful to use the locked version's documentation:

- **Dioxus 0.7.x** (APIs changed significantly across 0.5 → 0.6 → 0.7, especially fullstack and server functions)
- **Axum 0.8.x**

## 3. Architecture: where things go

The workspace has five crates. **Dependencies flow one way:** `domain` ← `storage` ← `server` ← `app`, and `domain` ← `geocoder` ← `server`. Never add a dependency against that direction.

| Concern | Lives in | Rule |
|---|---|---|
| Domain types (`Asset`, `Event`, `Meter`, ...) | `domain` | Defined once, used everywhere |
| Validation (readings, permissions, squawk disposition) | `domain` | Runs on device *and* server; never duplicated in UI or server code |
| Sync commands and upcasters | `domain` | The **only** way data is changed |
| HLC | `domain` | |
| Row structs, `TryFrom` row ↔ domain, queries, snapshots | `storage` | Maps rows to domain types; no unit conversion |
| Unit conversion and display rounding | `domain` (`quantity`, `spec`, `formula::units`) | New conversions go here, never in `storage` or `app` |
| Migrations | `storage` (`migrations/`) | Numbered, forward-only (stricter than the global rule). **Never edit a migration once it's merged into `dev`, not even a comment** (the main server runs `dev`, decision #062; sqlx checksums each applied file, so any edit makes existing databases refuse to open); one on a milestone branch may change until its PR merges |
| Offline place lookup (reverse geocoding) | `geocoder` | Native-only; reads its GeoPackage file read-only, never the network |
| Sync engine, auth/permission enforcement, integrity checks, admin ops | `server` (library) | Used by the NAS server, standalone mode (#094), and (later) desktop host mode |
| UI components | `app` | Never touches the database directly; never contains business rules |
| Server functions | `app` (server feature) | Thin: authenticate, call into `server`/`domain`, respond |

Crate rules:
- **`domain` has no I/O and no database code.** It must compile to WASM.
- **`storage`, `geocoder` and `server` are native-only.** In `app` they sit behind native-only features, so the web (WASM) build never pulls in sqlx. If a change makes the web build depend on them, stop and redesign.

Hard rules:
- **All writes go through commands.** No direct database writes from UI or server handlers.
- **Every server function goes through the auth middleware.** No exceptions. Concretely: every server function lives under `/api/` (the auth layer in `server::auth` guards that whole prefix, and a test enforces it), and **server functions are never called during server-side rendering**: on the server such a call runs in-process and skips the auth layer. Call them from event handlers or effects.
- **Quantities are stored and passed around as integers** (meters, seconds, milliliters; decision #098); only formula calculations use `f64`. `uom` is used only for conversions, in `domain::quantity` and `domain::spec`.
- **Money is integer minor units plus an ISO currency code.** Never assume dollars or two decimal places.
- **Times are a UTC instant plus the IANA time zone where the event happened.** Never store local times without a zone.
- **Terminology:** the tracked thing is an **`Asset`** in code, tables, commands, and APIs (`asset_id`); the UI says "vehicle" (or the kind's own word). Never introduce `Vehicle` types or `vehicle_id` fields.
- **No hard-coded asset-kind logic.** Behavior that differs by kind comes from **asset profiles** (data), not `if kind == ...` checks scattered through the code.
- **Keep core and specialty code apart:** generic concepts in the core of `domain`; ground-vehicle specifics (fuel economy, towing) in their own module.
- **All user-facing text goes through the translation layer** (`domain::i18n`, decision #022). No hard-coded UI strings, error messages shown to users, or report text. To add a message, add it to `crates/domain/locales/en-US/app.ftl` **and** add one line to `define_messages!` in `crates/domain/src/i18n/message_id.rs`; then use `Translator::english().tr(messages::...)`.
- **No `unsafe` code** (stricter than the global rule).
- **App identity comes from one place:** the bundle ID, internal app ID, and data-folder name are constants in `domain`'s identity module. Read them from there; never hard-code copies.
- **Never derive file paths, data directories, keychain entries, or other storage locations from the display name.** The display name may change; storage locations must not.
- **Never change the bundle ID.** If a task seems to require it, stop and ask.

## 4. Reuse before you write

Shared helpers live in topic modules, usually named `*_utils.rs` and usually in `domain`:

| Module | Contents |
|---|---|
| `quantity.rs` | Unit conversion and display rounding (a vehicle's specs: `spec.rs`; calculations in formulas: `formula/units.rs`) |
| `hlc_utils.rs` | Hybrid logical clock helpers |
| `time_utils.rs` | Date and calendar-interval helpers |
| `csv_utils.rs` | Writing CSV a spreadsheet opens (quoting, the formula guard, CRLF, the byte-order mark), and reading it back |
| `sheet_utils.rs` | Reading spreadsheet cells as people type them: numbers with separators and signs, yes and no, dates in any order, times, Excel date numbers |
| `markdown_utils.rs` | Reading the help pages' small Markdown (headings, paragraphs, nested lists, tables, bold, code, links) into blocks; never HTML |
| *(add rows as modules are created)* | |

## 5. Documentation and comments

- Write `# Examples` for non-obvious public APIs in `domain` and `storage`.

## 6. Code style

- `hlc` is also an accepted abbreviation.
- **Logging:** `tracing` only. Always pass an area from `domain::log_area` as the target (e.g. `tracing::debug!(target: log_area::SYNC, ...)`), so the log viewer can filter by area and its level can be raised at runtime.
- **What logs may contain** (phaseplan-3.md 1d; `docs/sub-plans/04-security.md` §7.4), beyond the global rules:
  - Hold every password, code, and token in `domain::secret::Secret` (it prints as `[redacted]` and has no `Display`) from the moment it arrives, and call `.expose()` only where it's used (hashed, compared, sent). A new struct holding a secret uses `Secret` for that field, so its derived `Debug` stays safe.
  - **Codes a person must read from the server log** (the setup code, #028; a recovery code, #047) are logged on purpose, at `warn`, with `console_only = true`: they reach the container's console but never the log files or the in-app log viewer (`app::logging::capture`). (Differs from the global rule: a person needs these codes to get in.)
  - `crates/server/tests/secrets_in_logs.rs` runs every path a secret travels at `trace` and fails if one reaches the log; extend it when adding such a path (PINs, device keys).

## 7. Testing

See "Testing strategy" and "Manual testing by the human" in `docs/plan.md` for the full approach.

**Automated tests**
- Domain logic (intervals, fuel economy, validation, permissions, HLC) is written **test-first**. (Stricter than the global rule.)
- **Per crate:** `domain` uses pure unit tests; `storage` uses a fresh temporary SQLite database per test; `server` uses integration tests with real sync round-trips; `app` has component logic tests; the UI is checked through the manual test plan.
- **Use the shared test data builders** in `domain::test_support` to set up assets, meters, intervals, history, and users (and `ManualClock` for time). Other crates enable them only in `[dev-dependencies]` with `domain = { workspace = true, features = ["test-support"] }`.
- Sync changes need **sync scenario tests**; schema changes need a **migration fixture test**.
- **The human's real setup,** where you need it, is in **`local/equipment.md`**, which git ignores.

**Manual test plans** (decision #081)

- **The phase's cumulative plan is required at the end of the phase:** the human runs it on the test server before the release, as the release's regression pass (with the exit criteria and the earlier releases' main paths).
- **What to export if a step fails:** Settings → Diagnostics → Export.
- When the human reports a failure, ask for the debug log preferably as the **JSON-lines export**.

## 8. Scope discipline

The global workflow rules cover this: one focused task per change, and no new dependencies without approval.

## 8a. Branches, commits, and pull requests

- **One PR per milestone** (decision #021). Work happens on a **milestone branch cut from `dev`**, named `milestone/p<phase>-m<n>-<slug>`. Each planned step is **one Conventional Commit** on that branch, pushed as a backup; no PR until the milestone is done. When the milestone is finished, draft the **PR title and description** for the human to paste. The PR is merged into `dev` with a **merge commit**, not a squash.
  - Standalone branches and PRs (e.g. `fix/hlc-overflow`) are only for work outside a milestone, such as urgent fixes.
- If the current branch is `main` or `dev`, draft the switch to the work branch **before making changes**.
- **Commit and PR title types** (`.github/workflows/pr-title.yml` checks PR titles against the same list): `feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`, `ci:`, `build:`, `perf:`.
- **Don't edit `CHANGELOG.md` by hand;** it is generated by `git-cliff` during release preparation. (Stricter than the global rule.)
- Don't change the sync API version unless the task explicitly changes the API; it is separate from the app version.

## 9. Before you finish: self-review checklist

Run and pass:

```sh
cargo fmt --all --check                              # formatting
cargo clippy --workspace --all-targets -- -D warnings # all lints as errors
cargo test --workspace                                # all tests
cargo clippy -p app --all-targets --no-default-features --features server -- -D warnings  # the server build
cargo test -p app --no-default-features --features server                                 # the server build's tests
cargo clippy -p app --features desktop --all-targets -- -D warnings                       # the desktop build
cargo check -p app --target wasm32-unknown-unknown                                        # the web build
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps  # docs build cleanly (warnings as errors, as in CI)
cargo deny check                                      # advisories, licenses, sources (when dependencies change)
scripts/release/test.sh                               # release scripts (when scripts/release/ changes)
```

No `--all-features` (differs from the global rule, decision #099: it would combine builds that are meant to be separate: web, desktop, mobile, and server).

If you added a shared helper module, update the table in section 4.

<!-- global-rules: reviewed 2027-01-01, change 5 -->
