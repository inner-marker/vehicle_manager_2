# AGENTS.md

Instructions for AI coding agents (Claude Code, GitHub Copilot, and others) working on this repository. Humans should follow them too.

The code must stay **human-readable and human-maintainable**, even though most of it is written by agents.

---

## 1. Read first

- **`docs/plan.md`** is the source of truth for architecture and features.
- **`docs/ideas-to-discuss.md`** lists ideas that are **not decided.** Never implement anything from it; if a task touches one of those ideas, point it out and ask.
- **`docs/decisions.md`** records settled decisions (SQLite everywhere, HLC ordering, table per event type, etc.). Do not re-open a recorded decision; if you think one is wrong, say so and stop.
- For any task larger than a small fix, **write a short plan and wait for approval** before writing code.
- **New or redesigned screens:** the plan includes **SVG layout options** saved in `docs/ui-sketches/` for the human to choose from (usually two or three; one when only one makes sense). Build the chosen one (decision #040).
- **`docs/phase_plans/`** holds the agreed plan for each roadmap phase (`phaseplan-N.md`), so the human can follow along. **File names** (the human, 2026-12-10): phase plans are `phaseplan-N.md` and every test plan starts `tp-p<phase>-` (e.g. `tp-p6-phase.md`), so open tabs are easy to tell apart. Once a phase plan, or the detailed plan for one of its PRs, is agreed, **save it there** and keep its status column current as work progresses. When a new phase plan file is created, **link it from that phase's section** in `docs/plan.md` §9 Roadmap.
- **Estimated and actual agent work time** (the human, 2026-11-25): every phase plan's milestone table and every milestone's step table has a **Time** column.
  - **Before work starts,** each phase, milestone, and step gets an **estimate** of the agent's work time, e.g. `est. 2 h`. A milestone's is the sum of its steps', and a phase's the sum of its milestones'.
  - **What counts:** from the human's go-ahead (e.g. "next") to the step's report with its drafted commands. That includes check runs and fixing what they find. It leaves out time spent waiting for the human's answers, and any check run that hung or was stopped (say so in the step's notes).
  - **After each step,** replace its estimate with the **actual** time, e.g. `1 h 15 min (est. 2 h)`, keeping the estimate beside it for comparison. Work the actual out from the session's message timestamps, not from memory.
  - **Then re-estimate** the remaining steps, milestones, and the phase from experience so far (e.g. if steps with migrations keep taking half again as long, say so and raise those estimates). Update the milestone's and phase's totals to match.
- **Before starting work on a roadmap phase,** check that phase's section in "Open Questions by Phase" in `docs/plan.md`. If any question is unresolved, **ask the user and stop** until it's answered. Then record the answer in `docs/decisions.md`, update the plan, and remove the question from the list.
- **`docs/sub-plans/`** holds smaller, detailed design plans for one feature area, so `docs/plan.md` stays clean. Each sub-plan is **linked from `docs/plan.md`** (its list near the top, and the section it details), which keeps only a short summary. When a design grows too detailed for the plan, propose moving it into a sub-plan. **Naming:** `NN-topic.md`, where `NN` is the next two-digit number in the order sub-plans are added (`01-signatures-and-records.md`, `02-voice-capture.md`, …), so they sort oldest first; a number is never reused or changed, and there's no `-plan` suffix. A sub-plan marked draft is not part of the plan until the human confirms it.
- **Digital signatures are on hold:** don't implement any part of them until the human's records and signatures plan, `docs/sub-plans/01-signatures-and-records.md` (draft), is reviewed and confirmed (`docs/ideas-to-discuss.md` idea 12).
- **Every new phase plan or milestone plan starts with a review** of `docs/ideas-to-discuss.md`, every sub-plan in `docs/sub-plans/`, **the open GitHub issues** (`gh issue list`; the human often adds issues and bug reports from a phone), and (for a phase) that phase's open questions in `docs/plan.md` §10. For each idea, sub-plan, and issue, decide whether:
  - it **belongs** in this phase or milestone (for a phase plan, also say **which milestone** it fits);
  - it needs **cheap groundwork now**: something small (a field, a column, a naming choice) that would mean a migration or rework if left for later;
  - or it has **no effect** now.

  Put a short **"Reviewed against"** note in the plan: what's proposed, what needs the human's decision first, and what had no effect (one line, by idea number, sub-plan name, and issue number). A bug report in released code can be raised as its own fix branch instead of waiting for the milestone. **Only propose:** draft sub-plans and undecided ideas aren't built until the human confirms them, and a conflict with a recorded decision is raised as a question, not resolved.
- **Whenever you review open questions, ideas, or sub-plans** (for a plan or otherwise), **review the open GitHub issues too.** Read-only `gh issue list` and `gh issue view` are fine; closing, labelling, or commenting on an issue is outward-facing, so ask first.
- Don't answer open questions yourself by picking a default. If a question blocks only part of a task, say which part and continue with the rest.
- **`../xplm-oxide`** (the human's X-Plane plugin library) is available as **read-only reference** context. Look at it for conventions or when a task mentions it; never edit it, and don't add it as a dependency unless that is recorded in `docs/decisions.md`.

## 2. Pinned versions

Your training data may describe older APIs. **Do not write code from memory for these crates.** Check the version in `Cargo.toml` / `Cargo.lock` and use that version's documentation.

- **Dioxus 0.7.x** (APIs changed significantly across 0.5 → 0.6 → 0.7, especially fullstack and server functions)
- **Axum 0.8.x**
- **sqlx**: check the lockfile
- **uom**: check the lockfile

## 3. Architecture: where things go

The workspace has four crates. **Dependencies flow one way:** `domain` ← `storage` ← `server` ← `app`. Never add a dependency against that direction.

| Concern | Lives in | Rule |
|---|---|---|
| Domain types (`Asset`, `Event`, `Meter`, ...) | `domain` | Defined once, used everywhere |
| Validation (readings, permissions, squawk disposition) | `domain` | Runs on device *and* server; never duplicated in UI or server code |
| Sync commands and upcasters | `domain` | The **only** way data is changed |
| HLC | `domain` | |
| Row structs, `TryFrom` row ↔ domain, queries, snapshots | `storage` | The **only** place unit conversion and rounding happen |
| Migrations | `storage` (`migrations/`) | Numbered, forward-only. **Never edit a migration once it's merged into `dev`, not even a comment** (the main server runs `dev`, decision #062; sqlx checksums each applied file, so any edit makes existing databases refuse to open); one on a milestone branch may change until its PR merges |
| Sync engine, auth/permission enforcement, integrity checks, admin ops | `server` (library) | Used by the NAS server and (later) desktop host mode |
| UI components | `app` | Never touches the database directly; never contains business rules |
| Server functions | `app` (server feature) | Thin: authenticate, call into `server`/`domain`, respond |

Crate rules:
- **`domain` has no I/O and no database code.** It must compile to WASM.
- **`storage` and `server` are native-only.** In `app` they sit behind native-only features, so the web (WASM) build never pulls in sqlx. If a change makes the web build depend on them, stop and redesign.

Hard rules:
- **All writes go through commands.** No direct database writes from UI or server handlers.
- **Every server function goes through the auth middleware.** No exceptions. Concretely: every server function lives under `/api/` (the auth layer in `server::auth` guards that whole prefix, and a test enforces it), and **server functions are never called during server-side rendering**: on the server such a call runs in-process and skips the auth layer. Call them from event handlers or effects.
- **Quantities are integers in the database** (meters, seconds, milliliters) and `uom` types in the domain.
- **Money is integer minor units plus an ISO currency code.** Never assume dollars or two decimal places.
- **Times are a UTC instant plus the IANA time zone where the event happened.** Never store local times without a zone.
- **Terminology:** the tracked thing is an **`Asset`** in code, tables, commands, and APIs (`asset_id`); the UI says "vehicle" (or the kind's own word). Never introduce `Vehicle` types or `vehicle_id` fields.
- **No hard-coded asset-kind logic.** Behavior that differs by kind comes from **asset profiles** (data), not `if kind == ...` checks scattered through the code.
- **Keep core and specialty code apart:** generic concepts in the core of `domain`; ground-vehicle specifics (fuel economy, towing) in their own module.
- **All user-facing text goes through the translation layer** (`domain::i18n`, decision #022). No hard-coded UI strings, error messages shown to users, or report text. To add a message, add it to `crates/domain/locales/en-US/app.ftl` **and** add one line to `define_messages!` in `crates/domain/src/i18n/message_id.rs`; then use `Translator::english().tr(messages::...)`.
- **No `unsafe` code.**
- **App identity comes from one place:** the bundle ID, internal app ID, and data-folder name are constants in `domain`'s identity module. Read them from there; never hard-code copies.
- **Never derive file paths, data directories, keychain entries, or other storage locations from the display name.** The display name may change; storage locations must not.
- **Never change the bundle ID.** If a task seems to require it, stop and ask.

## 4. Reuse before you write

**Before writing any helper function, search the codebase for an existing one.** Duplicated functions are treated as a bug.

Shared helpers live in `*_utils.rs` modules, grouped by topic, in the **lowest crate that can hold them** (usually `domain`). Add new helpers to the matching module rather than inside the file that first needs them.

| Module | Contents |
|---|---|
| `units_utils.rs` | Unit conversion and display rounding |
| `hlc_utils.rs` | Hybrid logical clock helpers |
| `time_utils.rs` | Date and calendar-interval helpers |
| `csv_utils.rs` | Writing CSV a spreadsheet opens (quoting, the formula guard, CRLF, the byte-order mark), and reading it back |
| `sheet_utils.rs` | Reading spreadsheet cells as people type them: numbers with separators and signs, yes and no, dates in any order, times, Excel date numbers |
| `markdown_utils.rs` | Reading the help pages' small Markdown (headings, paragraphs, nested lists, tables, bold, code, links) into blocks; never HTML |
| *(add rows as modules are created)* | |

If a helper doesn't fit an existing module, propose a new `xxx_utils.rs` in your plan.

## 5. Documentation and comments

**Doc comments (rustdoc conventions)**
- Every module starts with a `//!` doc comment explaining its purpose.
- Every public item has a `///` doc comment: the first line is a one-sentence summary.
- Include sections where they apply:
  - `# Errors`: when and why a function returns `Err`
  - `# Panics`: if it can panic (it should almost never)
  - `# Examples`: for non-obvious public APIs in `domain` and `storage`

**In-code comments**
- Comments explain **intent and reasons**, not what the syntax already says.
- **Iterator chains and other intricate patterns** (`.iter().filter().map().fold()`, nested combinators, closures with captured state):
  - A comment above the chain says **what it produces and why**.
  - Add per-step comments on any step that isn't obvious.
- If a chain needs a paragraph to explain, **split it into named intermediate variables or a well-named helper**. Readable code beats commented clever code.
- Explain every "magic" number with a named constant or a comment.

## 6. Code style

- Small, single-purpose functions. Watch for clippy's `too_many_lines` and `cognitive_complexity` warnings; treat them as a signal to split.
- Descriptive names; no abbreviations beyond the common ones (`id`, `db`, `hlc`).
- **Errors:** `thiserror` enums in the library crates (`domain`, `storage`, `server`); propagate with `?`.
- **No `unwrap()`, `expect()`, or `panic!()` outside tests.** Handle the error or return it.
- **Logging:** `tracing` only; never `println!` / `eprintln!` / `dbg!`. Always pass an area from `domain::log_area` as the target (e.g. `tracing::debug!(target: log_area::SYNC, ...)`), so the log viewer can filter by area and its level can be raised at runtime.
- **What logs may contain** (phaseplan-3.md 1d; `docs/sub-plans/04-security.md` §7.4). Logs are exported and shared for troubleshooting, so:
  - **Never** a password, PIN, session token, key, temporary password, or the text of a record (notes, descriptions, names of places). Hold every password, code, and token in `domain::secret::Secret` (it prints as `[redacted]` and has no `Display`) from the moment it arrives, and call `.expose()` only where it's used (hashed, compared, sent). A new struct holding a secret uses `Secret` for that field, so its derived `Debug` stays safe.
  - **IDs, not contents:** log record and user IDs, counts, kinds, and outcomes ("sign-in refused: wrong password", `user = %id`), never what someone typed.
  - **Codes a person must read from the server log** (the setup code, #028; a recovery code, #047) are logged on purpose, at `warn`, with `console_only = true`: they reach the container's console but never the log files or the in-app log viewer (`app::logging::capture`).
  - **Levels:** `error` and `warn` for what an Admin should act on; `info` for what happened (sign-ins, jobs, changes); `debug` for why (refusal reasons, decisions); `trace` for step-by-step detail. The rules above hold at every level.
  - `crates/server/tests/secrets_in_logs.rs` runs every path a secret travels at `trace` and fails if one reaches the log; extend it when adding such a path (PINs, device keys).
- **Lint overrides (`#[allow(...)]` / `#[expect(...)]`) are a last resort.** Fix the code first. Override only when it is strictly necessary or there is a genuinely good reason (e.g. a false positive, generated or macro code, a deliberate and documented trade-off).
  - **Every override has a justifying comment** directly above it explaining *why* the lint is wrong here or why fixing it is worse, plus a `reason = "..."` in the attribute. Clippy enforces the `reason`; reviewers check the comment.
  - **Prefer `#[expect]` over `#[allow]`:** `expect` errors once the lint stops firing, so stale overrides don't linger. Use `#[allow]` when `expect` doesn't fit, e.g. a lint that fires only on some platforms or `cfg` combinations.
  - Apply it to the **smallest possible item** (one statement or function, never a whole module or crate). Never disable lints crate-wide.
  - List every override you added in your final summary so the human can review it.

  ```rust
  // `meters` was validated above as finite, non-negative, and below MAX_ODOMETER_M,
  // so after rounding it always fits in i64; the cast cannot truncate.
  #[expect(clippy::cast_possible_truncation, reason = "range checked against MAX_ODOMETER_M above")]
  let odometer_m = meters.round() as i64;
  ```
- `rustfmt` formatting, always.

## 7. Testing

See "Testing strategy" and "Manual testing by the human" in `docs/plan.md` for the full approach.

**Automated tests**
- **Every change includes tests.**
- Domain logic (intervals, fuel economy, validation, permissions, HLC) is written **test-first**.
- **Where tests go:** unit tests in a `#[cfg(test)] mod tests` block in the same file; integration tests in the crate's `tests/` folder; `# Examples` in doc comments must compile and run.
- **Per crate:** `domain` uses pure unit tests; `storage` uses a fresh temporary SQLite database per test; `server` uses integration tests with real sync round-trips; `app` has component logic tests plus a few end-to-end web tests.
- **Deterministic:** code in `domain` never reads the real clock, random numbers, or location directly; they are passed in. Tests never depend on the current time.
- **Use the shared test data builders** in `domain::test_support` to set up assets, meters, intervals, history, and users (and `ManualClock` for time). Extend them rather than writing one-off setup code. Other crates enable them only in `[dev-dependencies]` with `domain = { workspace = true, features = ["test-support"] }`.
- Use **property-based tests** for invariants (HLC monotonic, unit conversion round-trips, command idempotency) and **snapshot tests** for generated output (reports, user-facing messages).
- Sync changes need **sync scenario tests**; schema changes need a **migration fixture test**.
- No network access and no shared state between tests.
- **No personal information in the repository** (the human, 2026-11-14): not the human's name, any real person's name, email, address, places, vehicles (VINs, plates), or equipment (the NAS's model, host names, tailnet names). Tests, examples, sketches, fixtures, and docs use made-up people (`jordan`, `sam`, `alex`, `pat`) and example hosts (`nas.example.ts.net`). The human's real setup, where you need it, is in **`local/equipment.md`**, which git ignores: read it, never copy from it into tracked files.
- **Name tests after the behavior** (e.g. `oil_interval_resets_from_start_reading`).
- **Bug fixes start with a failing test** that reproduces the bug.
- Don't write filler tests to raise coverage; coverage is informational only.

**Manual test plans: one per phase, built up as it goes** (the human, 2026-11-16; decision #081)

Anything only a person can verify (real devices, the NAS, Tailscale, camera, OBD adapter, UI behavior) goes into the phase's **cumulative test plan**, `docs/test-plans/tp-p<phase>-phase.md`:

- **Each milestone adds its own section** to it as the milestone's last step: what it changed, and the steps that check it. Nothing is run then.
- **The whole plan is required at the end of the phase:** the human runs it on the test server before the release, as the release's regression pass (with the exit criteria and the earlier releases' main paths).
- **A milestone's own test plan is optional:** written only when the human asks for one, or when the agent thinks something risky needs a person before it merges (say why, and ask). It's saved as `docs/test-plans/tp-p<phase>-m<milestone>-<feature>.md`.

Each plan, and each milestone's section, has:

1. **Intended behavior:** what the feature should do, including edge cases and what should be rejected.
2. **Setup:** device, data, mode, and server state needed first.
3. **Checklist:** numbered steps, each with its **expected result**, so each item is clearly pass or fail.
4. **If a step fails, capture:** which debug log area and level to enable before testing (e.g. `sync` at `debug`), what to export afterward (Settings → Diagnostics → Export), and any screenshots or error messages.

**Older test plans go into `docs/test-plans/archive/`** (the human, 2026-11-09): once a plan's milestone (or fix, or release) has merged into `dev` and its results are recorded, it moves there, and links to it are updated to the new path. `docs/test-plans/` holds only plans still to be run or being run.

**Container logs by time, not by line count:** steps that read the server's log use `docker logs --since 5m <container>` (or a time that fits the step), never `--tail N`. The server logs a line for every route it registers at startup, so a fixed number of lines cuts off the first startup messages as the API grows (the human, 2026-11-04).

When the human reports a failure, **ask for the exported debug log** (preferably the JSON-lines export, limited to the relevant time range and areas) and other captured details. **Read and analyze the log before proposing a fix;** don't guess.

Add **useful `tracing` messages** at debug level in new code paths (never logging secrets), so a failed manual test produces a log that explains what happened.

## 8. Scope discipline

- **One focused task per change.** Don't refactor, rename, or reformat unrelated code.
- **No new dependencies without approval.** Propose them in your plan with a reason.
- Don't modify generated code, migrations merged into `dev`, or `Cargo.lock` by hand.
- Keep commits small, with clear messages describing *why*.

## 8a. Branches, commits, and pull requests

- **The human runs all git and GitHub write operations. Agents never do.** Do not run any command that changes repository state or history, locally or on GitHub, including:
  - `git add`, `git commit`, `git push`, `git merge`, `git rebase`, `git cherry-pick`, `git tag`, `git reset`, `git checkout`/`git switch` to create or change branches, `git branch -d`, `git stash`
  - creating, merging, or closing pull requests, or creating releases (e.g. via `gh`)
- **Read-only git is fine:** `git status`, `git diff`, `git log`, `git show`, `git blame`.
- **Instead, draft the commands** for the human to run when your work is ready, in a code block, for example:

  ```sh
  git switch -c milestone/p2-m1-meters dev     # milestone branch from dev (once per milestone)
  git add crates/domain/src/meter.rs           # stage only the files this step touched
  git commit -m "feat: add meter reading validation"
  git push                                     # back up the branch; no PR until the milestone is done
  ```

- **One PR per milestone** (decision #021). Work happens on a **milestone branch cut from `dev`**, named `milestone/p<phase>-m<n>-<slug>`. Each planned step is **one Conventional Commit** on that branch. When the milestone is finished, draft the **PR title and description** for the human to paste. The PR is merged into `dev` with a **merge commit**, not a squash.
  - Standalone branches and PRs (e.g. `fix/hlc-overflow`) are only for work outside a milestone, such as urgent fixes.
- Never work directly on `main` or `dev`. If the current branch is `main` or `dev`, say so and draft the command to create or switch to the milestone branch before making changes.
- **Conventional Commits** for every commit message and PR title: `feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`, `ci:`, `build:`, `perf:`. Mark breaking changes with `!` (e.g. `feat!:`) or a `BREAKING CHANGE:` footer. The changelog is generated from these messages, so write them for a reader.
- **Don't edit `CHANGELOG.md` by hand;** it is generated by `git-cliff` during release preparation.
- **Don't change the version** in `Cargo.toml` or create tags unless the task is explicitly release preparation.
- Don't change the sync API version unless the task explicitly changes the API; it is separate from the app version.

## 9. Before you finish: self-review checklist

Run and pass:

```sh
cargo fmt --all --check                              # formatting
cargo clippy --workspace --all-targets -- -D warnings # all lints as errors
cargo test --workspace                                # all tests
cargo doc --workspace --no-deps                       # docs build cleanly
cargo deny check                                      # advisories, licenses, sources (when dependencies change)
scripts/release/test.sh                               # release scripts (when scripts/release/ changes)
```

Then confirm:
- [ ] Every new public item has a doc comment
- [ ] Intricate patterns have intent comments
- [ ] I searched for and reused existing helpers; no duplicated functions
- [ ] New helpers went into the right `*_utils.rs` module (and the table in section 4 is updated)
- [ ] Tests cover the change
- [ ] If the human must verify anything, it's in the phase's cumulative test plan (`docs/test-plans/tp-p<phase>-phase.md`)
- [ ] New code paths have debug-level `tracing` messages useful for troubleshooting
- [ ] No personal information (names, places, equipment) in tracked files
- [ ] No unrelated changes
- [ ] No new dependencies without approval
