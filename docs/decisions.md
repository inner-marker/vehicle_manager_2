# Decision Log

*Companion to `docs/plan.md` · started October 19, 2026*

Settled decisions. **Don't re-open a recorded decision.** If one seems wrong, raise it with the human first. Each entry gives the decision, the reason for it, and where the plan covers it. Add new entries at the bottom.

**Entry template**

```markdown
### NNN. Short title
*Decided: YYYY-MM-DD · Plan: section name*

- **Decision:** what was decided.
- **Why:** the main reasons.
```

---

### 001. Rust 2024 with Dioxus fullstack
*Decided: before 2026-10-19 · Plan: §2 Technology Choices, §6 Backend*

- **Decision:** Rust (2024 edition) everywhere. Dioxus (0.7.x) for the UI on web, desktop, and mobile. Dioxus fullstack (on Axum) for the backend.
- **Why:** one codebase and shared types for client and server. Alternatives (egui, Iced, Slint, Tauri) were weaker on mobile or needed a second UI language.

### 002. SQLite everywhere
*Decided: before 2026-10-19 · Plan: §2, §6 Master database*

- **Decision:** SQLite on every device and as the master database on the NAS. WAL mode, busy timeout, `STRICT` tables, and the file on a local volume (never a network share). Backups via `VACUUM INTO` or the online backup API.
- **Why:** one migration set and shared SQL, no database container or port, and a single file to back up. Easily handles personal scale. sqlx keeps a later move to PostgreSQL possible.

### 003. Four-crate workspace with one-way dependencies
*Decided: before 2026-10-19 · Plan: §3 Workspace layout*

- **Decision:** crates `domain` ← `storage` ← `server` ← `app`. `storage`/`server` are native-only and sit behind native-only features in `app`.
- **Why:** sqlx doesn't compile to WASM; each layer is testable on its own; desktop host mode reuses the `server` library.

### 004. Hybrid logical clocks with last-write-wins per record
*Decided: before 2026-10-19 · Plan: §3 Sync & conflict handling, Hybrid logical clocks*

- **Decision:** every change gets an HLC stamp (48-bit ms + 16-bit counter packed into a `u64`, device ID as tiebreak). Drafts and configuration use last-write-wins per record. Finalized events are immutable and corrected by amendments.
- **Why:** device clocks drift; HLC gives a total, deterministic order without heavy conflict machinery.
- **Refined by #043:** last-write-wins is now **per field**, with field-level commands.

### 005. Sync: push typed commands, pull current state
*Decided: before 2026-10-19 · Plan: §3 Sync protocol*

- **Decision:** devices push a versioned, idempotent outbox of typed domain commands (absolute values, never deltas). The server re-validates them and upcasts old formats. Devices pull current state since a sequence-number cursor. Deletes are tombstones.
- **Why:** client-sent SQL is unsafe, and SQLite changesets tie sync to the table layout. Commands are a stable, versioned API.

### 006. A table per event type, plus a JSON `extras` column
*Decided: before 2026-10-19 · Plan: §4 Event*

- **Decision:** a common `events` spine table plus 1:1 detail tables keyed by `event_id` (e.g. `fuel_details`). User-defined custom field values go in a validated JSON `extras` column. Core fields never go there.
- **Why:** real typed columns with `CHECK` constraints and plain-SQL statistics, while custom fields still stay flexible.

### 007. Integers in the database, `uom` in the domain
*Decided: before 2026-10-19 · Plan: §4 Units of measure, Storing quantities*

- **Decision:** quantities are stored as integers in a fixed unit (meters, seconds, milliliters) and are `uom` types in the domain. Conversion and rounding happen only in `storage`'s row ↔ domain `TryFrom`. Sync payloads carry the integer form.
- **Why:** exact, deterministic values on every device, with clean SQL comparisons, plus type safety in app logic.
- **Partly superseded by #098:** the domain holds integers too, and conversion and rounding happen in `domain`. Integer storage and sync payloads stand.

### 008. Time: UTC epoch ms plus IANA zone; dates are date-only
*Decided: before 2026-10-19 · Plan: §4 Time storage*

- **Decision:** instants are stored as `i64` Unix epoch milliseconds (UTC) plus the IANA time zone where they happened. Calendar dates (due dates, expirations) are date-only `YYYY-MM-DD`.
- **Why:** unambiguous and sortable. Events display in local time after travel, and due dates never shift between time zones.

### 009. Money: integer minor units plus ISO currency code
*Decided: before 2026-10-19 · Plan: §4 Storing quantities*

- **Decision:** every cost is an integer in minor units with an ISO 4217 currency code.
- **Why:** exact, and not every currency has two decimal places.

### 010. `Asset` in code, "vehicle" in the UI
*Decided: before 2026-10-19 · Plan: §4 Terminology*

- **Decision:** the tracked thing is `Asset` / `asset_id` in code, tables, commands, and APIs. The UI says "vehicle" (or the kind's own word). Behavior that differs by kind comes from data-driven asset profiles.
- **Why:** not everything tracked is a vehicle, and components (engines, propellers) are assets too. Renaming after release would be very costly.

### 011. One adaptive UI layout
*Decided: before 2026-10-19 · Plan: §5 UI direction*

- **Decision:** a single responsive UI built from the same Dioxus components for desktop, web, and mobile (wide / medium / narrow). Platforms differ only in behavior.
- **Why:** one UI to build and maintain.

### 012. Theme: Light / Dark / System, default Dark
*Decided: before 2026-10-19 · Plan: §5 UI direction*

- **Decision:** a three-way theme setting, defaulting to Dark, stored per device. The toggle sits top-right on desktop/web and in the ☰ menu on narrow layouts.
- **Why:** user preference.

### 013. Tailscale via host `tailscale serve`, no sidecar
*Decided: before 2026-10-19 · Plan: §6 Security, §7 Networking*

- **Decision:** the app container publishes only to host loopback, and the host's Tailscale runs `tailscale serve` for HTTPS on the MagicDNS name. Tailscale is the only access path, even at home.
- **Why:** defense in depth with nothing exposed on the LAN, a real certificate, and a simpler compose setup.

### 014. License: MIT OR Apache-2.0
*Decided: before 2026-10-19 · Plan: §2*

- **Decision:** dual license, with `LICENSE-MIT` and `LICENSE-APACHE` in the repo root.
- **Why:** the Rust ecosystem standard.

### 015. Agent instructions in `AGENTS.md`, enforced by lints
*Decided: before 2026-10-19 · Plan: §8 Development Conventions*

- **Decision:** `AGENTS.md` is the single agent instruction file (`CLAUDE.md` points to it). Strict workspace lints and `clippy.toml` enforce the rules mechanically. Agents never run git or GitHub write operations.
- **Why:** multiple agent tools read `AGENTS.md`; agents reliably fix lint failures but can forget prose rules.

### 016. App identity
*Decided: 2026-10-19 · Plan: §3 App identity · Resolves the Phase 1 open question*

- **Decision:**
  - Bundle ID: `com.innermarker.vehiclemanager`
  - Internal app ID: `vehiclemanager`
  - Data-folder name: `vehiclemanager`
  - All three are constants in `domain::identity`. The display name is still undecided.
- **Why:** the bundle ID must be settled before the first release package, and can't change once installs exist. The internal ID and data folder stay neutral so the display name can change freely.

### 017. Merge strategy: squash into `dev`, merge commit into `main`
*Decided: 2026-10-28 · Plan: §8 Repository & branches · **Superseded by #021***

- **Decision:**
  - Feature PRs into `dev` are **squash-merged**, and the squash commit message is the PR title.
  - `dev` → `main` release PRs use a **merge commit**, so `dev` history stays intact.
  - Rebase merging is disabled on GitHub.
- **Why:** each feature lands as one Conventional Commit, the PR title the PR check already validates, and that gives git-cliff a clean changelog. Merge commits on `main` keep release history traceable to `dev`.

### 018. Translation layer moves into Phase 1
*Decided: 2026-10-28 · Plan: §9 Roadmap (Phase 1), §5 Extensibility groundwork*

- **Decision:** a minimal Fluent-based translation layer (English only) is built in Phase 1, **before** the skeleton UI. Locale formatting of dates, numbers, and units stays in Phase 2, when those values first appear in the UI.
- **Why:** AGENTS.md forbids hard-coded user-facing text, and the Phase 1 skeleton screens need text. Building the layer first means no hard-coded strings ever exist to be cleaned up later.

### 019. Auth middleware ships with or before the first server function
*Decided: 2026-10-28 · Plan: §9 Roadmap (Phase 1)*

- **Decision:** the Phase 1 test server functions (ping, server version/time) move out of milestone 1 and into milestone 2, delivered together with the auth middleware stub (hardcoded test credential) and the version handshake.
- **Why:** AGENTS.md requires every server function to go through auth middleware with no exceptions. This ordering means no unauthenticated server function ever exists, even briefly.

### 020. Dependency license policy: permissive licenses plus MPL-2.0
*Decided: 2026-10-28 · Plan: §8 CI/CD pipelines (cargo-deny)*

- **Decision:** `deny.toml` allows permissive licenses (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0, BSL-1.0, CC0, Unlicense, NCSA, CDLA-Permissive-2.0) and **MPL-2.0**. Any other license fails the PR-to-`main` gate until reviewed.
- **Why:** MPL-2.0 is a weak, file-level copyleft that only requires sharing changes to the MPL-licensed files themselves, and it's compatible with shipping under MIT OR Apache-2.0. It comes in through Dioxus (`cssparser`, `selectors`, `dtoa-short`, `option-ext`), so it can't be avoided without dropping Dioxus.

### 021. One PR per milestone, merged with a merge commit
*Decided: 2026-10-28 · Plan: §8 Repository & branches, CI/CD pipelines · Supersedes #017*

- **Decision:**
  - Work is done on one **milestone branch** per roadmap milestone (`milestone/p<phase>-m<n>-<slug>`, cut from `dev`). Each planned step is one **Conventional Commit** on that branch.
  - **One PR into `dev` per milestone**, opened when the milestone is finished and merged with a **merge commit**, so every step's commit stays in `dev` history for git-cliff.
  - `dev` → `main` release PRs still use a merge commit.
  - Fast checks run on **PRs into `dev`** only, not again on the push to `dev` after merging.
  - Standalone PRs are only for things outside a milestone: urgent fixes and Dependabot updates.
- **Why:** CI on GitHub takes time to run, and a PR per small step multiplied that wait. The milestone PR still gets the full checks, the PR title check, and the human's review of the whole milestone. Merge commits keep the per-step changelog entries that squashing would collapse.
- **Trade-off:** commit messages on the branch aren't checked by CI (only the PR title is). Agents draft every commit message as a Conventional Commit.

### 022. Translation layer: `fluent-bundle` in `domain::i18n`, with typed message IDs
*Decided: 2026-10-28 · Plan: §5 Extensibility groundwork · Phase plan: phaseplan-1.md step 5*

- **Decision:**
  - All user-facing text comes from Fluent catalogs (`crates/domain/locales/<language>/*.ftl`), embedded at compile time and looked up through `domain::i18n::Translator`.
  - The engine is `fluent-bundle` plus `unic-langid`, behind our own small wrapper (`MessageArg`, fallback to the message ID).
  - Code refers to messages only through `MessageId` constants declared with `define_messages!`. Tests check that the constants and the English file match in both directions.
  - Message IDs are kebab-case and grouped by prefix (`nav-`, `error-`, ...).
  - Bidi isolation marks are off until a right-to-left language is added.
- **Why:**
  - It lives in `domain` so every crate can produce user-facing text, including server-side reports and exports later.
  - `fluent-bundle` is the official, lightest Fluent engine and works on WASM.
  - Typed IDs plus the consistency test catch typos and missing messages without the heavier compile-time macro crates (`i18n-embed-fl`).
  - `dioxus-i18n` was rejected because it would tie translation to the UI crate.
- **Not decided here:** choosing the language per user or device, and switching language at runtime (the Phase 2 display-preferences question); locale formatting of dates, numbers, and units (Phase 2).

### 023. The repository is public during development
*Decided: 2026-10-29 · Plan: §8 Repository & branches, §7 Getting the image onto the NAS · Amends the plan's "private until ready to publish"*

- **Decision:**
  - `inner-marker/vehicle_manager_2` is public now, while still in development. It was always intended as FOSS (MIT OR Apache-2.0, decision #014).
  - Before going public, the history was rewritten so that every commit uses the project's dedicated contact address. The repo was then recreated, which also removed GitHub's hidden PR references to the old commits.
  - Release images go to **GHCR**. The plan's "private repo: attach a `docker save` file to the release" stage no longer applies; manual `docker save`/`load` stays available for development builds before a release exists.
  - **amd64** joins the image before the first image is published to GHCR, instead of "before the repo goes public". Exact tags and timing are settled when milestone 3 is planned.
- **Why:**
  - GitHub Actions jobs on the private repo were refused for billing. Public repos run on standard GitHub-hosted runners at no cost, including the macOS and Windows builds in the main gate.
  - Branch protection and rulesets, secret scanning with push protection, and code scanning are available on public repos.
- **Kept as-is:** the name in the MIT copyright line, the bundle ID, and the example data in the plan and UI sketches. They were reviewed before going public and judged fine.
- **Follow-ups:**
  - branch protection for `main` and `dev` (plan §8);
  - secret scanning and push protection turned on in repository settings.

### 024. Phase 1 test credential: from an environment variable, fail closed
*Decided: 2026-10-29 · Plan: §9 Roadmap, Phase 1 milestone 2 · Phase plan: phaseplan-1.md step 7 · Replaces the plan's "hardcoded test credential"*

- **Decision:**
  - The server reads the single Phase 1 test credential from `VEHICLEMANAGER_TEST_CREDENTIAL`. The name is built from `domain::identity::APP_ID`, never the display name. The credential is never in the repository.
  - If the variable is unset or blank, the server refuses **every** API request with `503 auth-not-configured`. Pages and assets still load.
  - Clients send it as `Authorization: Bearer <credential>`, with `x-api-version` on every request. On the web, it's typed into the Diagnostics "Connection" panel and kept in memory only.
  - One Axum layer in `server::auth` guards every path under `/api/`: credential first (constant-time compare), then API version. Refusals are `401`, `400`, `426`, or `503`, with an `ApiError` reason code the UI translates.
  - A test proves every registered server function is under `/api/` and refuses unauthenticated requests.
- **Why:**
  - The repository is public (#023), and milestone 3 puts this server on the NAS, so a hardcoded credential would protect nothing.
  - An environment variable keeps it out of the repo and lets the exit criterion ("a wrong credential is rejected cleanly") be tested.
  - Failing closed means a misconfigured server can't be open by accident.
- **Replaced later by:** web login with session cookies (Phase 2 open question) and per-device tokens hashed with argon2 (Phase 3 pairing). Rate limiting arrives with them.
- **Retired 2026-10-30** (Phase 2 step 2e): replaced by sign-in with sessions (#028). The variable, its handling, and the Connection panel's credential field are gone.

### 025. First server image is linux/amd64; arm64 later
*Decided: 2026-10-29 · Plan: §7 Target NAS & image architectures · Reverses the plan's "arm64 first"*

- **Decision:**
  - The NAS is a Synology with an Intel (x86_64) processor, on DSM 7.4, with Container Manager and Tailscale installed.
  - Server images start **amd64-only**. **arm64 is kept for later**, for hosts such as a Raspberry Pi, as a multi-arch image under one tag.
  - Builds target the default `x86-64` baseline and never `-C target-cpu=native`, because the NAS CPU has no AVX.
  - `rust-toolchain.toml` pins `x86_64-unknown-linux-gnu` instead of `aarch64-unknown-linux-gnu`.
- **Why:**
  - The plan assumed an ARM Synology. The real CPU, checked in DSM's Info Center before milestone 3 as the plan required, is x86_64, so an arm64-only image wouldn't run.
  - amd64 also builds natively on GitHub's standard runners, without cross-compiling or emulation.

### 026. `dev` is the repository's default branch; milestone branches get their own images
*Decided: 2026-10-29 · Plan: §8 Repository & branches, CI/CD pipelines · Phase plan: phaseplan-1.md step 9d*

- **Decision:**
  - The GitHub default branch is **`dev`**. `main` keeps its role: released code only, changed only by release PRs from `dev`, with tags `vX.Y.Z` on `main`.
  - Development server images are built when code, the Dockerfile, or the deploy files change on `dev` or a `milestone/**` branch. Each is tagged by branch (`:dev`, `:milestone-<name>`) and commit (`:sha-<commit>`), so a milestone can be tested on the NAS before its PR without moving `:dev`.
- **Why:**
  - GitHub runs `workflow_dispatch`, `schedule`, and `pull_request_target` workflows only from the default branch. With `main` as default, none of them could run until the first release.
  - PRs now default to targeting `dev`, which is where every milestone PR goes.
  - `workflow_dispatch` still needs the workflow file *on* `dev`, so the push trigger is what lets a milestone branch get an image before it's merged.
- **Unaffected:** tag-triggered releases, which run the workflow from the tagged commit, and the branch rules in plan §8.

### 027. First desktop platform is macOS; server address set at launch; credential in memory
*Decided: 2026-10-29 · Plan: §9 Roadmap, Phase 1 milestone 4 · Phase plan: phaseplan-1.md milestone 4 · Reverses the plan's "Linux first"*

- **Decision:**
  - **macOS is the first desktop platform** for Phase 1's first runs. Linux (WebKitGTK) and Windows follow; all three still build in the PR-to-`main` gate.
  - **The server address is a desktop setting**, saved in `settings.json` in the platform data folder (from `domain::identity::DATA_DIR_NAME`) and **applied at launch**. A changed address takes effect after a restart, and the app says so.
  - Accepted addresses: `https://`, or `http://` only for a loopback host (local `dx serve`).
  - **The desktop credential is typed in and kept in memory only**, as on the web (#024). No keychain. *(Replaced by #073, 2026-11-09: a paired desktop keeps its key and token in the OS keychain.)*
  - **Desktop packages** (`.deb`, `.rpm`, and the macOS bundle) are set up with the first release, not in milestone 4. During development the app runs with `dx serve --platform desktop`.
- **Why:**
  - The human develops on a Mac, so macOS gives the quickest first end-to-end runs. The exit criterion needs "the desktop app", not a particular OS.
  - Dioxus 0.7.10 stores the server address once per process (`set_server_url` is a `OnceLock`, and Dioxus falls back to `http://127.0.0.1:8080` if it's unset), so it can't change while the app runs.
  - Phase 2 logins replace the test credential, so saving it now would add a keychain dependency for nothing.
  - The exit criterion doesn't need packages, and packaging belongs with the release pipeline it runs in.

### 028. Login: username and password with session cookies; first Admin by one-time setup code
*Decided: 2026-10-29 · Plan: §6 Security (Application), §10 Phase 2 open questions · Replaces the Phase 1 test credential (#024)*

- **Decision:**
  - **Sign-in is a username and password.** Passwords are hashed with **argon2** on the server. Login attempts are rate-limited.
  - **The web UI gets a session cookie** after login: `HttpOnly`, `Secure`, `SameSite=Strict`. The auth middleware accepts it on every `/api/` request.
  - **Native apps** (desktop now, mobile later) sign in with the same username and password until Phase 3 pairing issues per-device tokens.
  - **First Admin:** while the server has no users, it writes a **one-time setup code** to its log at every startup. The first visitor enters the code, then chooses the Admin's username and password. The code stops working once an Admin exists.
  - **Passkeys are later,** not in Phase 2.
- **Why:**
  - A password is enough behind Tailscale (only approved devices can reach the server), and works the same in every browser and in the native apps.
  - The setup code means only someone who can read the server's log (NAS access) can claim Admin, so another tailnet device can't get there first.
  - Passkeys need extra browser and platform work for little gain on a private tailnet.

### 029. Display preferences: per user, with server-wide defaults; each setting its own record
*Decided: 2026-10-29 · Plan: §10 Phase 2 open questions; ideas-to-discuss.md idea 7 (in part)*

- **Decision:**
  - **Units** (distance, volume, and the rest, chosen separately, so miles with litres is allowed), **default currency**, **language**, and **date format** have **server-wide defaults** set by the Admin.
  - **Each user can override any of them.** A user's choices follow them to every device they sign in on.
  - **Not per device.** The theme stays the only device-only setting.
  - **Each setting is its own record** (one per user per setting, and one per server default), stamped with the **HLC** of the change. Changes go through commands like every other write. Two devices changing settings offline then merge by **last-write-wins per setting**: a newer change to one setting doesn't undo an older change to a different one.
  - Display only: stored values stay metric integers and currency codes (§3, AGENTS.md).
- **Why:**
  - One household default saves every user setting things up, while still allowing a personal choice.
  - A record per setting makes #004 (last-write-wins per record, by HLC) work per setting, without a new merge rule. The HLC is the "timestamp": it follows real time, but stays ordered even when device clocks disagree.
  - Per-device units would show the same person different numbers on phone and laptop.
- **Idea 7 (layered settings):** this sets two layers, server and user. Whether device and asset layers are needed is still open.

### 030. Phase 2 asset kinds and profiles; trip computer readings on fuel-ups
*Decided: 2026-10-29 · Plan: §3 Asset profiles, Custom fields, §10 Phase 2 open questions*

- **Decision: six kinds ship in Phase 2,** each as a profile (seed data, never `if kind == ...`):

  | Kind | Default meters | Event types | Extra sections |
  |---|---|---|---|
  | Car | Odometer | Fuel, maintenance, repair, reading | Fuel economy |
  | Truck | Odometer | Fuel, maintenance, repair, reading | Fuel economy, towing and hauling |
  | Motorcycle | Odometer | Fuel, maintenance, repair, reading | Fuel economy |
  | Trailer | none (odometer optional) | Maintenance, repair, reading | none |
  | Generator | Run hours | Fuel, maintenance, repair, reading | none |
  | Other equipment | none (add any) | Maintenance, repair, reading | none |

  - Identifier types: VIN or serial number, and license plate.
  - Expected documents: title, registration, and insurance for cars, trucks, motorcycles, and trailers.
  - A fuel-up requires the odometer (run hours for the generator).
  - Boats, aircraft, and components are later; the model already allows them.
- **Decision: groundwork for trip computer readings** (what the vehicle's own display reports at a fill-up):
  - **Quantity types for custom fields:** besides text, number, date, yes/no, and choice list, a custom field can be a **distance**, **duration** (entered and shown as `HH:MM:SS`), **volume**, or **fuel economy**. Values are stored as integers in base units (meters, seconds, milliliters, meters per liter) and displayed in the user's units (#029).
  - **Profiles can ship custom field definitions** per event type, which the user can turn off or extend. Car, truck, and motorcycle fuel-ups ship with **trip time** (duration) and **trip EV distance** (distance; for hybrids, off by default), and the user can add more (e.g. trip distance, average speed).
  - **Vehicle-reported fuel economy is a real, optional column** on the fuel-up details, not a custom field, because the app compares it with its own calculated fuel economy, and the plan's rule is that anything the app computes on gets a real column (§3 Custom fields).
- **Why:**
  - These six cover the household's vehicles and equipment, and "other equipment" catches anything else without a new profile.
  - Trip computer values vary by vehicle, so most belong in defined custom fields; the one the app calculates with gets a column, so comparisons are plain SQL.

### 031. Intervals and service bundles belong to one asset; templates are copies
*Decided: 2026-10-29 · Plan: §3 Recurring maintenance, §10 Phase 2 open questions*

- **Decision:**
  - **Every requirement's interval rules and every service bundle belong to one asset.** There's no live link to a shared definition.
  - **Phase 2:** "Copy schedule from another asset" copies its requirements, interval rules, and bundles onto a new asset, where they can then be changed.
  - **Phase 5 (with what's due):** **named household templates** (e.g. "F-150 factory schedule"). Applying one **copies** it onto the asset; editing the template later doesn't change assets it was applied to. The copy may remember which template it came from, for information only.
  - Factory schedules from reference data packs (post-MVP) arrive as templates too.
- **Why:**
  - Each asset drifts from its siblings (synthetic oil on one truck, not the other). A live link would let one template edit silently move every asset's due dates.
  - Copies keep each asset's schedule stable and its history easy to follow, and templates can be added later without changing how intervals are stored.

### 032. Repairs reuse maintenance tasks, plus complaint and cause; labor on every task
*Decided: 2026-10-29 · Plan: §3 Maintenance & repair events, data model, §10 Phase 2 open questions*

- **Decision:**
  - **A repair event uses the same workflow and task structure as maintenance:** draft while in progress, tasks with parts, cost, and notes, squawk sign-off or deferral, and the same finishing checks.
  - **`repair_details`** (1:1 with a repair event, per #006) holds two optional fields: **complaint** (what was wrong, as noticed) and **cause** (the diagnosis). The **correction** is the event's tasks.
  - **Every task, maintenance or repair, gets optional labor:** **labor time** (entered as `HH:MM`, stored in seconds) and its cost split into **parts cost** and **labor cost** (minor units plus currency).
  - **A task's requirement is optional:** a repair task often fixes something no interval tracks.
  - Squawks resolved by a repair link to it through the existing squawk sign-off; nothing new.
- **Why:**
  - One task structure means one set of rules; a separate repair model would duplicate them.
  - Complaint, cause, and correction is how repair shops write up work, and it makes a repair's history readable later.
  - Labor on every task makes "shop vs. DIY" and labor cost reports possible for maintenance too.

### 033. Towing and hauling are percentages, shown by profile with a per-asset switch
*Decided: 2026-10-29 · Plan: §3 Driving conditions & towing, §10 Phase 2 open questions*

- **Decision:**
  - **Towing % and hauling % are integer percentages (0–100),** like highway %, not yes/no flags. Entered with the detent slider; stored as plain integers.
  - **Both default to 0%,** so a normal fill-up needs no extra input.
  - **Shown on kinds whose profile has the "towing and hauling" section** (the truck, #030), and on **any other asset where the user turns it on** (e.g. a car pulling a small trailer).
  - Fuel-ups keep listing which asset(s) were towed.
- **Why:**
  - One tank often mixes towing and normal driving; a flag would label the whole tank "towing" and distort both averages.
  - Percentages let fuel economy be broken down by condition, as the plan describes.
  - The per-asset switch follows the plan's rule that an asset's settings start from its profile and can be changed per asset.

### 034. When events finalize; confirm before finalizing by hand
*Decided: 2026-10-29 · Plan: §3 Finalized records and amendments, Maintenance & repair events, §10 Phase 2 open questions*

- **Decision:**
  - **Fuel-ups and readings finalize 24 hours after their last edit,** or sooner with **Finalize now**. Every edit restarts the 24 hours.
  - **Maintenance and repair events finalize only when the user taps Finish,** which runs the finishing checks first. They **never finalize automatically.**
  - **A forgotten job** (a maintenance or repair draft untouched for **14 days**) gets a reminder in the message center. It's only a reminder; nothing is locked.
  - **Later event types** (documents, lifecycle) default to 24 hours after the last edit unless their own section says otherwise.
  - **The delays are defaults the Admin can change** per event type.
  - **The server finalizes automatically,** so every device agrees on when an event locked.
  - **Finalizing by hand always asks for confirmation** ("Finalize this event?"), for both Finalize now and Finish: the dialog says that afterwards it can only be corrected with an amendment, and has Finalize and Cancel buttons. Automatic finalizing has no dialog.
- **Why:**
  - Finalizing can't be undone, so tapping it by accident shouldn't lock an event.
  - A 24-hour window lets a mistyped odometer be fixed without an amendment.
  - Maintenance can take a weekend or wait weeks for parts; locking it halfway would force amendments for normal work.

### 035. Nightly snapshots in the same pool for now, with a configurable folder for a USB disk later
*Decided: 2026-10-29 · Plan: §6 Data integrity & loss detection, Backups, §10 Phase 2 open questions · Changes the plan's "different NAS disk"*

- **Decision:**
  - **The nightly `VACUUM INTO` snapshot goes to `data/snapshots/` by default,** in the same storage pool as the live database. The server keeps the **last 7** and integrity-checks each one after writing it.
  - **Groundwork for a USB disk:** the snapshot folder is configurable (`VEHICLEMANAGER_SNAPSHOT_DIR`, built from `APP_ID`), so it can later point at a second mount in `compose.yaml`, such as a USB disk. If that folder is missing or not writable, the server keeps running, skips the snapshot, and reports it (log and Admin message).
  - **Not a focus now:** no USB setup, Hyper Backup task, or docs for it in Phase 2. They come later, or with offsite backups (post-MVP).
- **Why:**
  - The NAS has one storage pool (with parity), so there's no "different NAS disk". Its parity already survives one failed disk.
  - Same-pool snapshots still cover what they're mainly for: corruption, a bad migration, a bad sync, and accidental deletion.
  - A configurable folder makes a USB disk (or any second volume) a deployment change later, not a code change.
- **Not covered until offsite backups:** losing the whole pool or the NAS.

### 036. Photos: Small, Medium, or Large JPEG per photo; originals only for Maintainers and Admins
*Decided: 2026-10-29 · Plan: §3 Photos from the web UI on a phone, Asset photos, §10 Phase 2 open questions*

- **Decision:**
  - **Every stored photo is a JPEG** (quality 85), turned upright, plus a **400 px thumbnail**. HEIC and other formats are converted. **Upload limit: 25 MB** per photo.
  - **A size picker on every photo:**

    | Size | Long edge | Typical size | For |
    |---|---|---|---|
    | **Small** | 1280 px | ~200 KB | Meter close-ups, receipts, labels |
    | **Medium** (default) | 2560 px | ~0.5–1 MB | General photos |
    | **Large** | 4096 px | ~2–3 MB | Damage, condition at the start of an event |

    A photo smaller than the chosen size is never enlarged. **Profiles can set the default size per event type** (e.g. Small on fuel-ups and readings).
  - **Keep original (gated):** a Maintainer (on that asset) or an Admin can also keep the **original file exactly as taken** (HEIC or camera JPEG), alongside the JPEG the app shows. Others never see the option. The Admin can turn the option off server-wide.
    - An original keeps everything the camera wrote, including GPS. **Exports leave originals out** unless chosen, with a warning that they include location and camera details.
  - **Metadata follows the existing photo rule:** time taken, GPS, and camera are read before resizing and kept as structured fields (shown in the photo's details and offered as suggestions); exports strip GPS by default. The JPEG files themselves carry no metadata.
  - **Where it happens:** the browser or app resizes to the chosen size before upload (less data to send); the server checks type, size, and dimensions, and converts anything that isn't a correctly sized JPEG.
  - The image-processing crate (likely `image`, plus HEIC support) is proposed for approval when the photo step is planned.
- **Why:**
  - Photos live in the database, so their size drives database, sync, and snapshot size. Choosing per photo keeps quick shots small and evidence photos sharp.
  - Originals are large and hold the most private metadata, so they're limited to the roles that do maintenance and documentation.

### 037. Documents: 50 MB per PDF; pdf.js as the viewer on every platform
*Decided: 2026-10-29 · Plan: §3 Attachments, Official asset documents, §10 Phase 2 open questions*

- **Decision:**
  - **Limit: 50 MB per PDF,** with no separate page limit.
  - **The server checks every upload** really is a PDF within the limit, and records its **page count** (shown on the document card, e.g. "12 pages").
  - **Viewer: Mozilla's pdf.js** (Apache-2.0), bundled with the app and used **on every platform:** web, macOS, Linux, Windows, and later mobile.
  - **Every PDF also has Download / Open in system viewer.**
  - The exact pdf.js version is proposed for approval when the documents step is planned.
- **Why:**
  - Size, not page count, is what affects the database, sync, and snapshots. 50 MB fits receipts, invoices, registrations, and most owner's manuals; very large manuals are better kept outside the app.
  - Linux's WebKitGTK can't show PDFs itself, and one bundled viewer looks and works the same everywhere, with room for thumbnails and search later.

### 038. Offline geocoder: GeoNames cities1000 and Natural Earth 1:10m, nearest boundary as a fallback
*Decided: 2026-10-29 · Plan: §3 Reverse geocoding, §10 Phase 2 open questions (geocoder dataset; geocoding on device vs. server) · **Cities changed to cities500 by #059***

- **Decision:**
  - **Cities:** GeoNames **cities1000** (every place with at least 1,000 people), nearest place wins.
  - **States/provinces and countries:** **Natural Earth admin boundaries at 1:10m**, slightly simplified for size.
  - **Outside every polygon, the nearest one is used.** Natural Earth doesn't trace exact coastlines, so a point on a beach, pier, causeway, or island can fall just outside its country or state. The lookup then takes the **nearest country, and the nearest state/province** (within that country where possible), by distance to the boundary. A point never ends up with no country or state.
  - **Shipped as a versioned data file** the server loads at startup, not compiled into the program, so the data can be updated without a new build (and fits reference data packs later).
  - **The crate** (`reverse_geocoder` or a small lookup of our own) is chosen, with dependency approval, when the location step is planned.
  - **Phones (Phase 4):** a budget of about **15–20 MB** for the bundled data, checked in Phase 4. If it's too large, phones store coordinates and the server fills in the place at sync, as the plan already allows.
  - **Attribution:** "Contains GeoNames data (CC BY 4.0)" on the About screen.
  - The looked-up place is a suggestion; the user can still correct the event's city, state, and country.
- **Why:**
  - cities1000 resolves small towns without the size of cities500; cities5000 would put small-town events in the next bigger town.
  - Coarser boundaries put events near a border in the wrong state, and the nearest-boundary fallback covers the coastline gaps any simplified dataset has.

### 039. No map picker in Phase 2; map tiles decided with the event map
*Decided: 2026-10-29 · Plan: §3 Event location, Event map (post-MVP), §10 Phase 2 open questions*

- **Decision:**
  - **Phase 2 has no map.** An event's location comes from the device's **GPS**, a **saved place**, or **manual entry** (city, state, country, with the geocoder's suggestion).
  - **The map picker arrives with the post-MVP event map,** and both use the same tile source, decided then.
  - **Preferred option for then:** self-hosted tiles, a **PMTiles** file (Protomaps) for the region, served by the server on the tailnet: no outside service or usage limits, and it works offline. The alternative is an online OpenStreetMap-based tile provider.
  - The `map` location source stays in the data model, so map picks need no migration later.
- **Why:**
  - GPS, saved places, and manual entry cover nearly every real event without an online dependency.
  - One tile decision for both map features avoids choosing twice.

### 040. UI direction for Phase 2 screens; SVG layout options before building each screen
*Decided: 2026-10-29 · Plan: §5 UI direction, §10 Phase 2 open questions*

- **Decision:**
  - **Garage cards:** ordered by **urgency** by default (overdue → due soon → OK, then most recent activity). Each user can switch to **My order** and drag cards (a per-user setting, #029).
  - **Vehicle detail:** a header (photo, name, main identifiers, current meter readings) and tabs **Overview** (next due, open squawks, latest fill-ups and fuel economy, last activity), **Timeline**, **Maintenance** (requirements, intervals, bundles), **Fuel** (fill-ups, economy by condition), **Documents**, and **Setup** (meters, profile overrides, custom fields). On phones the tabs are a scrollable row.
  - **Message center:** an inbox, newest first and unread on top, with a severity marker (info / warning / urgent); each message can be marked read, dismissed, and have one action; filters by severity and vehicle.
  - **Log viewer:** the Phase 1 viewer stays; search and export come later.
  - **Garage-friendly:** touch targets at least **48 px**, large numbers, high contrast in both themes, and nothing that needs precise taps (no tiny icons or hover-only controls).
  - **Quick logging:** the **+ Log** chooser (Fuel-up, Reading, Squawk, Maintenance) remembers the last vehicle and offers "Same vehicle as last time"; the fuel-up form starts with the odometer (last value as a hint), then volume and price; a vehicle card's long-press or ⋯ menu offers "Log fuel-up for this vehicle".
  - **Process:** before a screen is built, its step plan includes **SVG layout options** in `docs/ui-sketches/` for the human to choose from: usually two or three, or **one when only one makes sense**. The chosen layout is linked from the step plan.
- **Why:**
  - Urgency first puts what needs attention on top; a personal order covers households that think in their own order.
  - The tabs group a vehicle's information the way it's used, and the garage-friendly rules come from using the app with gloves or dirty hands.
  - Choosing between drawn options is quicker and clearer than describing a layout in words.

### 041. Mobile apps move to post-MVP
*Decided: 2026-10-29 · Plan: §9 Roadmap (Post-MVP: Mobile), §10 Open questions · Replaces "Phase 4: Mobile"*

- **Decision:**
  - The Android and iOS apps, and everything that needs them (offline "glovebox", native camera and document scanning, native location, the bundled geocoder), are **post-MVP**.
  - **Phones use the web UI** over Tailscale in the meantime: camera and photo library through the browser, browser location, and the adaptive narrow layout.
  - **The phase numbers stay** (Phase 3, then 5 and 6) so existing references remain valid.
  - Phase 4's open questions move: mobile distribution and camera to Post-MVP; **desktop signing** to Phase 6, since it's needed by the first release with desktop packages.
- **Why (the human's reasons):** the web UI already works on phones; app signing, sideloading, and distribution are a burden for the first mobile release; and the focus is on core features first.

### 042. Record IDs are UUIDv7; human-friendly record numbers later
*Decided: 2026-10-29 · Plan: §3 Data model, §9 Roadmap · Was idea 5 in ideas-to-discuss.md*

- **Decision:**
  - **Every record's ID is a UUIDv7,** generated on the device that creates the record (as the plan already required for offline use).
  - **The database ID** (plan §6) is a UUIDv7 too.
  - **Human-friendly record numbers** (e.g. "F-150 entry 42") are **later**, with reports or logbooks (post-MVP). When added, the server assigns them as events finalize, and a migration numbers existing finalized events in finalize order.
- **Why:**
  - UUIDv7 starts with the creation time, so IDs sort in creation order: SQLite appends new rows instead of inserting them at random places, and IDs in logs line up with time. It's as unique as random UUIDs, and can only be chosen before records exist.
  - It reveals roughly when a record was created, which doesn't matter for private, self-hosted data.
  - Nothing in Phase 2 prints records, and numbers can be added later without losing anything.

### 043. Field-level commands with last-write-wins per field; unknown fields and types are kept
*Decided: 2026-10-29 · Plan: §3 Sync & conflict handling, Sync protocol · Was idea 1 in ideas-to-discuss.md · **Refines #004** (per record → per field)*

- **Decision:**
  - **Update commands carry only the fields that changed,** each with its new absolute value, never the whole record.
  - **Conflicts resolve per field:** the server stores the HLC (and device ID) of the last accepted change **for each field** of each record. An incoming change to a field applies only if its HLC is newer than that field's; changes to different fields always merge. A record's own HLC is the newest of its fields', for ordering pulls.
  - **Creates** set every field with the command's HLC. **Deletes** are tombstones with their own HLC; a change older than the tombstone is ignored.
  - **Unknown fields are kept:** an app that receives fields it doesn't know stores and returns them untouched instead of dropping them. **Unknown event types** are kept too and shown as "Unsupported record. Update the app to view."
  - Finalized events stay immutable (#004); amendments are new records.
- **Why:**
  - Whole-record updates from an older app would silently delete fields it doesn't know about.
  - With field-level commands, last-write-wins per *record* could still drop an older-stamped edit to a *different* field (e.g. price on the laptop, notes on an offline phone). Per-field clocks merge those, like per-setting records do in #029.
  - The command format is the hardest thing to change after release, so it's settled before the first command exists (Phase 2 milestone 1).

### 044. One background job system on the server
*Decided: 2026-10-29 · Plan: §6 Data integrity, Backups · Was idea 9 in ideas-to-discuss.md*

- **Decision:**
  - **One small scheduler inside the server** runs all timed work: the nightly snapshot and periodic integrity checks first (Phase 2 milestone 1), then automatic finalizing, forgotten-job reminders, document expirations, re-geocoding, and later reference data refreshes.
  - **Each job's last run, result, and next run** are stored in the database and logged.
  - **Failures become Admin messages** in the message center (once it exists, milestone 3).
  - **An Admin "Jobs" status view** comes later, when there are enough jobs to need one.
  - Built on the server's existing async runtime (tokio timers); no scheduler crate.
- **Why:** one place to see, log, and test timed work, instead of several ad-hoc timers.

### 045. Roles are granted on one asset or on all assets; groups later
*Decided: 2026-10-30 · Plan: §6 Users, roles & permissions · ideas-to-discuss.md idea 6 (in part)*

- **Decision:**
  - **A role grant targets one asset, or "all assets".** "All assets" includes assets added later, so a household member gets one grant instead of one per vehicle.
  - **Grants combine** as the plan already says: a person's permissions on an asset are the union of every grant that covers it.
  - **The grant's target is an extensible kind** (`Asset(id)` or `AllAssets`), so a third kind, `Group(id)`, can be added later without changing existing grants.
  - **Groups ("garages") wait** until there's a real need (a club, co-ownership, a second household).
- **Why:** covers a household with almost no setup, avoids building group screens in Phase 2, and keeps the door open for groups.

### 046. User management: list and detail; server-made temporary passwords; no orange sidebar edge
*Decided: 2026-10-30 · Plan: §5 UI direction, §6 Users, roles & permissions · Phase plan: phaseplan-2.md step 2g · Sketch: `docs/ui-sketches/p2m2-users-options.svg`, option A*

- **Decision:**
  - **The Users screen is a list and a detail page** (option A): users on the left, the selected person's roles and account actions on the right; on phones, the list then a page per person. Per-vehicle roles go under the person's **Roles** in milestone 4.
  - **Temporary passwords are made by the server** (12 characters from the setup code's unambiguous alphabet) and shown to the Admin **once**, when adding a user or resetting a password. The user must choose their own at their next sign-in. Admins never type or see anyone's real password.
  - **Disable and reset ask "Are you sure?" first.** For the last enabled Admin, disabling and changing the role are unavailable, with the reason shown.
  - **Admin mode shows as the orange mode chip and the banner only**, with no orange edge on the sidebar (removed from step 2f).
- **Why:** one page per person has room for per-vehicle roles later and keeps destructive actions visible; server-made temporary passwords are never weak or reused; the banner and chip are enough to make Admin mode unmistakable.

### 047. Password recovery: a one-time code in the server log, for Admins
*Decided: 2026-10-30 · Plan: §6 Users, roles & permissions · Phase plan: phaseplan-2.md step 2h · Extends #028*

- **Decision:**
  - The sign-in screen has a **"Forgot your password?"** link for everyone. It asks for the username and always answers **"Ask your Admin for further instructions."**, whatever the username is.
  - **Only for an Admin account** does the server then write a **one-time recovery code** to its log (like the setup code). Entering the username, the code, and a new password signs them in and **ends all their other sessions**.
  - The code works **once** and **expires after 15 minutes**; requests and wrong codes count toward the sign-in attempt limit. It's kept in memory only.
  - Anyone else who forgot their password asks an Admin, who resets it from the Users screen (#046).
- **Why:**
  - If the only Admin forgets their password, there's otherwise no way back in.
  - Only someone who can read the NAS's log can finish a recovery, like first-Admin setup; anyone on the tailnet can ask, but can't use the code.
  - One generic answer for everyone reveals nothing about which usernames exist or which are Admins, and a real Admin knows to check the log.

### 048. Settings: tabs and buttons; the units, formats, and defaults offered
*Decided: 2026-10-30 · Plan: §5 UI direction · Phase plan: phaseplan-2.md step 2i · Sketch: `docs/ui-sketches/p2m2-settings-options.svg`, option B · Refines #029*

- **Decision:**
  - **Layout (option B):** two tabs, **You** and **Household** (the Household tab works only in Admin mode). Each setting is a row of buttons; on the You tab each has a **"Use household default"** switch. Currency and language use a list. The theme stays under **This device**. Changes save at once.
  - **Choices and household defaults** (the default is listed first):
    - **Distance:** miles, kilometers.
    - **Fuel volume:** US gallons, imperial gallons, liters.
    - **Fuel economy:** mpg (US), mpg (UK), L/100 km, km/L.
    - **Pressure** (e.g. tires): psi, kPa, bar.
    - **Date format:** **30 Oct 2026**, 10/30/2026, 30/10/2026, 2026-10-30.
    - **Currency:** any ISO 4217 code; default USD, with common ones listed first.
    - **Language:** English (US) only, for now.
  - **Storage (refines #029):** one preferences record for the household and one per user, **one field per setting**. With last-write-wins per field (#043), each setting still merges on its own, as #029 requires. A user's unset field means "follow the household default".
- **Why:** the human preferred buttons and an explicit "use household default" switch; pressure and the day-month-name date were asked for; per-field records give #029's per-setting merging without a second kind of record ID.

### 049. Leave Admin mode and sign out when idle
*Decided: 2026-10-30 · Phase plan: phaseplan-2.md milestone 3 (its first step) · Refines #028 (sessions) and #048 (adds a setting)*

- **Decision:**
  - **The app watches for inactivity** while someone is signed in. Only real input counts: pointer down, key down, wheel or scroll, touch. Background requests don't.
  - **After 15 idle minutes in Admin mode,** the app leaves Admin mode by itself (as **Leave** does) and shows a short notice: "Admin mode ended after 15 idle minutes."
  - **After a longer idle time,** the app signs out and the sign-in card shows a short notice ("You were signed out after N idle hours."). A setting, **Sign out when idle**, offers 1 hour, 4 hours, **8 hours** (default), 24 hours, and Never.
  - **Keeping the server in step:** while in Admin mode, the app checks its session at most once a minute (the server's own interval for recording use), and only if there was input since the last check. Real work keeps Admin mode alive on the server even without other requests, and the app notices at once if the server ended Admin mode or the session.
  - **The server stays the authority:** its 15 idle minutes for Admin mode and 30 idle days for sessions are unchanged and still apply when the app is closed.
  - **How (no new dependency):** one long-lived `document::eval` script records the last input and reports the idle time to Rust about every 15 seconds; this works on web and desktop. The decision itself (stay, keep alive, leave Admin, sign out) is a pure function, unit-tested.
  - **The setting is per person** (settled 2026-10-31, milestone 3 plan): a new field on the preferences record (#048), so each person chooses their own and the household sets the default, like the units.
- **Why:**
  - Today the app only notices the end of Admin mode at the next navigation or click, so the orange banner can outlive Admin mode on a screen left open.
  - A browser left open could stay signed in for up to 30 idle days.
  - Raised by the human during the milestone 2 NAS test.

### 050. Messages are derived from the current state; only read and dismissed are stored
*Decided: 2026-10-31 · Plan: §5 In-app notifications · Phase plan: phaseplan-2.md milestone 3 · Refines #040 (message center), #044 (job failures become Admin messages)*

- **Decision:**
  - **A message is worked out from what's true now,** not saved when something happens: "Last night's snapshot failed" exists while the snapshot job's latest result is a failure; later, "Oil change due soon" exists while the interval says so. When the cause is fixed, the message goes away by itself.
  - **Each message has a stable key** built from its cause (e.g. `job-failed:nightly-snapshot:<finish time>`), so the same cause is the same message everywhere, and a new failure is a new message.
  - **Only each person's mark is stored:** read and dismissed, per key, through the command pipeline. A dismissed message stays dismissed; a new key shows again.
  - **Who sees a message** follows roles and mode: Admin messages only in Admin mode; asset messages only for assets the person can view.
- **Why:**
  - The plan says messages are "generated locally from synced data", so they work offline with no push infrastructure (Phase 3); derived messages need no message table to sync or clean up.
  - A message can't go stale: one that's still showing is still true.
  - The human chose this over storing each message as a row (which would keep a history but need its own syncing and cleanup).

### 051. A per-vehicle dashboard and a "Ready to use?" summary
*Decided: 2026-10-31 · Plan: §4 Readiness, Squawks, Asset profiles; §5 UI direction; §10 Phase 5 open questions · Refines #040 (the Overview tab)*

- **Decision:**
  - **The vehicle's Overview tab is its dashboard:** "Ready to use?" at the top, then time and distance to each major service, open and deferred squawks (blocking ones first), latest fill-ups, and last activity. The Garage card shows the same readiness as a badge.
  - **Readiness is generic, from profiles:** requirements and official documents can be **needed for use**; profiles set the defaults per kind, and each asset can change them. Each profile lists **operation types** ("ready for what?"), each adding its own items (e.g. IFR, for hire, heavy towing). No kind-specific code.
  - **Squawks can block use,** marked when opened or at any disposition.
  - **Each item shows why** (✓ or ✗, its due date or meter value, a link), with a warning before it's due.
  - **Advisory only:** the summary reflects the records and certifies nothing; for aircraft, the pilot in command decides airworthiness.
  - **Phasing:** the Overview shell in Phase 2 milestone 4; the squawk flag in milestone 7 (it can't be filled in later); the summary, operation types, and service countdowns in Phase 5; aviation items in the aircraft phase; a person's currency (e.g. a pilot's flight review and medical) post-MVP, with credentials.
- **Why:**
  - The human asked for one place per vehicle showing open squawks and what's coming due, and for aircraft, airworthiness for a flight.
  - "Road-ready" and "airworthy" are the same question; making it data keeps aircraft possible without special cases.
  - Readiness depends on the intended use (IFR needs more than VFR), so a single yes/no would be wrong.

### 052. Groups: every asset in exactly one; roles can be granted per group
*Decided: 2026-10-31 · Plan: §4 Asset, Asset lifecycle & components; §5 UI direction; §6 Users, roles & permissions · Phase plan: phaseplan-2.md milestone 4 · Was idea 6 in ideas-to-discuss.md · Extends #045*

- **Decision:**
  - **Every asset is in exactly one group,** the place it lives ("Garage", "Hangar", "Boathouse", "Storage", …). Each group has a **name** and an **icon** from a built-in set; an uploaded logo can come after Phase 2 milestone 8 (images).
  - **A default group,** "Garage" with the garage icon, is created at setup, so every asset always has a group and a one-place household never has to think about it.
  - **Roles can be granted on a group,** as a third grant target next to one asset and all assets (#045 reserved it). A group grant covers every asset in the group, including ones added later. Permissions remain the union of all of a person's grants.
  - **Assets can move** between groups, kept in the asset's history. **Access follows the current group;** before a move is confirmed, the app shows who gains and who loses access.
  - **Components** are in their parent's group while installed and inherit its access; uninstalled, they have their own group.
  - **The household Admin stays global** (users, server, settings). A per-group Admin could come much later.
  - **The Garage screen** shows a section per group; filters can use groups.
  - **Built in Phase 2 milestone 4,** with assets: the groups table, the default group, the asset's group, group grants, moving assets, and a screen to manage groups (SVG options first, #040).
- **Why:**
  - The human wants every asset assigned to a group with its own name and icon, and different permissions per group.
  - One group per asset keeps permissions and the Garage screen easy to follow; an asset that needs different people uses a per-asset grant.
  - Deciding before milestone 4 means the first asset is already in a group, with nothing to move later.

### 053. Messages screen: list and detail, with a divider; the badge and the urgent banner
*Decided: 2026-10-31 · Plan: §5 In-app notifications · Phase plan: phaseplan-2.md step 3e · Sketches: `docs/ui-sketches/p2m3-messages-options.svg` (option B), drawn as `docs/ui-sketches/p2m3-messages-chosen.svg` · Refines #040*

- **Decision:**
  - **List and detail,** like the Users screen (#046): short rows on the left (severity stripe and word, title, time, an unread dot), the chosen message on the right (text, Admin-only details, one action, **Dismiss**). **Opening a message marks it read;** there's no Mark read button. Dismissing it chooses the next one.
  - **A clear divider on wide and medium screens:** a full-height grey line between the columns, with the list on a slightly darker panel.
  - **Phones:** the list, then a page per message with **← Messages**.
  - **Filters:** All, Urgent, Warning, Info (by vehicle once vehicles exist, milestone 4). Newest first, unread on top.
  - **Everywhere:** an unread badge on **Messages** (sidebar and phone tabs; Admin messages count only in Admin mode), and a red **urgent banner** under the top bar on every screen while an urgent message is showing, with **View**.
  - **Severity** is a colour stripe (red urgent, amber warning, blue info) **and** the word, never colour alone.
- **Why:** the human chose option B and asked for a stronger line between the columns on large screens. The list stays tidy as Phase 5 adds maintenance, squawk, and document messages, and it works like Users.

### 054. Test timers: minutes instead of hours, on test images only
*Decided: 2026-11-01 · Phase plan: phaseplan-2.md step 3i · Applies to #044 (jobs), #047 (recovery codes), #049 (idle)*

- **Decision:**
  - **Two locks:** test timers are **built only into test images** (the `test-timers` build option, turned on only by the Dev image workflow for `dev` and `milestone-…` images; never in a release or the main gate's check build), and **switched on only by `VEHICLEMANAGER_TEST_MINUTES`** = N, from 1 to 5. Anything else, or the setting on a release, is ignored with a warning.
  - **What N shortens:** Admin mode's idle limit → N minutes; Sign out when idle 1 h / 4 h / 8 h / 24 h → N / 2N / 3N / 4N minutes (still in order); the Admin keep-alive and the server's "last used" → every 15 seconds; messages reload on an open screen → every minute; the nightly snapshot and the hourly check → every N minutes; recovery codes → N minutes.
  - **Never shortened:** the sign-in attempt limit (it protects against guessing) and the 30-day session.
  - **The server decides and tells the app** with the session (`SessionInfo::timers`), so the browser, the phone, and the desktop app all follow the NAS's setting.
  - **Visible:** a `TEST TIMERS ON` warning at startup, a **TEST TIMERS · N min** tag in the top bar, and each sign-out choice shows its test length.
- **Why:** manual test plans had steps of an hour or a night; the human asked for 1–5 minute timers on milestone test builds. Two locks make sure a real install can't run them.

### 055. Notes are a Markdown subset, shown as plain text until rendering arrives
*Decided: 2026-11-01 · Plan: §3 Event, Squawks, Asset · Phase plan: phaseplan-2.md milestone 4 · Was idea 8 in ideas-to-discuss.md*

- **Decision:**
  - Every free-text notes field (an asset's description first, then event notes, squawks, tasks, documents) is stored as **text in a small Markdown subset:** bold, italics, lists, and links.
  - **For now it's entered and shown as plain text** (the Markdown characters show as typed). A Markdown editor and rendering (screens, PDF and Word reports) come later.
  - Nothing else (no HTML, images, or tables); anything outside the subset shows as typed.
- **Why:** changing the format later would mean converting every note; a subset keeps notes readable as plain text today and renderable later, in reports too (the idea's own suggestion, chosen by the human).

### 056. Vehicles: groups in the sidebar, cards per group, a Sort menu, and adding a vehicle in two steps
*Decided: 2026-11-01 · Plan: §5 UI direction (Home "Garage" screen) · Phase plan: phaseplan-2.md step 4e · Sketches: `docs/ui-sketches/p2m4-garage-options.svg` (option A), drawn as `docs/ui-sketches/p2m4-garage-chosen.svg` · Refines #040*

- **Decision:**
  - **Each group is a sidebar item,** with its icon and name, opening that group's own page (only its vehicles; **+ Add vehicle** starts in it). Above them, **All vehicles** shows every group as a section; it appears only when the person can see more than one group, so a one-group household sees just **Garage**. The screen called "Garage" goes away: "Garage" only ever means the group. The sidebar shows the groups the person can see a vehicle in (every group, for the household's Admin in Admin mode), in name order; on the icon-only sidebar, each group shows its icon with its name as a tooltip. The lower "Vehicles" placeholder becomes **Groups** (managing groups, the household's Admin, step 4g).
  - **Phones:** the first bottom tab is **Vehicles**; a menu at the top picks All vehicles or a group, and the ☰ menu lists the groups too. Each group page has its own address, so bookmarks and Back work per group.
  - **Cards in a grid, a section per group** (its icon, name, and count) on All vehicles. Cards show the name, kind with year, make, and model, and the plate or serial number; photos, readings, due items, and squawks fill them in as milestones 6–8 add them. **Show archived** adds retired and disposed vehicles, dimmed.
  - **A Sort menu** instead of the earlier "urgency or My order" toggle: **Newest activity**, **Name (A–Z)**, or **Custom**. Custom shows **Arrange**, which puts ▲▼ buttons (48 px) on each card until **Done**. The sort applies within each group; groups stay in name order. The sort and the custom order are each person's own, saved like their other settings. **Urgency** joins the menu when vehicles have due items (Phase 5).
  - **+ Add vehicle** (the household's Admin, in Admin mode) is a two-step dialog: the **kind** as large tiles, then the **details** (name, make, model, year, colour, that kind's identifiers, group).
  - **Pinning** vehicles to the top of their group is for later (idea 15).
- **Why:** the human chose option A, asked for the common Sort-menu convention, and asked for the groups in the sidebar (which also ends "Garage" meaning both a screen and a group); cards are where the Garage is heading (#040), and choosing the kind first keeps the details form to that kind's identifiers.

### 057. A vehicle's page (header, tabs, Overview, Setup); stable field keys; calculations in Phase 5
*Decided: 2026-11-01 · Plan: §3 Custom fields, §5 UI direction · Phase plan: phaseplan-2.md step 4f · Sketch: `docs/ui-sketches/p2m4-vehicle-options.svg`, option A · Refines #040, #051*

- **Decision:**
  - **Layout (option A):** a header (name; kind, year, make, model, colour; identifiers and group as chips; status), then the tabs Overview, Timeline, Maintenance, Fuel, Documents, Setup across the top (scrolling sideways on phones). Tabs without content yet say which milestone fills them.
  - **Overview** is the dashboard (#051) as panels: Ready to use? and Coming due (Phase 5), Open squawks (milestone 7), Latest fuel-ups (milestone 6), and the meters (now).
  - **Setup** is one page of sections: Details (Edit details), Meters (+ Add meter; edit, remove), Custom fields (+ Add field; on/off, edit), Required readings (a grid of meters × event kinds), and Group and status (Move to another…, with who gains and loses access shown first; the status; Delete…, with the name typed).
  - **Every custom field has a stable key** (e.g. `trip-ev-distance`) beside its label: from the profile (or later a catalogue) for built-in fields, made from the label (unique on the vehicle) for fields people add. Formulas, reports, comparisons across vehicles, and voice logging (idea 14) refer to fields by key, so renaming a label never breaks them. The key is shown, read-only, on Setup.
  - **Calculated fields** (formulas over built-in and custom fields, unit-aware, worked out when shown and never stored) come in **Phase 5**, with fuel-economy statistics. A **catalogue of ready-made fields and sets** (e.g. "Trip computer (hybrid)": trip distance, time, EV distance, fuel economy) is idea 16.
- **Why:** the human chose option A and asked for richer trip-computer fields and calculations; keys cost little before any field has values and would mean backfilling every vehicle later.


### 058. Groups screen (list and detail) and roles as a list with + Add role
*Decided: 2026-11-01 · Plan: §6 Roles · Phase plan: phaseplan-2.md step 4g · Sketch: `docs/ui-sketches/p2m4-groups-roles-options.svg` (Groups option B, roles option A) · Refines #046, #052*

- **Decision:**
  - **Groups** is a screen under Manage (the household's Admin, in Admin mode), laid out like Users: the groups on the left (icon, name, count; **+ Add group**), the chosen group on the right: its **name and icon** (saved when changed), its **vehicles** (each opens its page), **who sees it** (each person's role there and where it comes from: all vehicles, this group, or one of its vehicles), and **Delete group**, only for an empty group that isn't the last (otherwise greyed out with the reason). On phones: the list, then a page per group. Moving a vehicle stays on its own Setup tab, with its preview (#057).
  - **Roles on the Users screen** are a list of the roles the person has, each with its role menu and ✕: on **all vehicles**, **a group**, or **one vehicle**. **+ Add role** opens a dialog: what it's on (all vehicles, a group, or a vehicle) and the role; adding one where they already have a role replaces it. A note says roles add up: on each vehicle, the highest applies.
  - The list of users summarises each person's roles (e.g. "Admin · all vehicles", or "Maintainer · Hangar" when they have one role elsewhere, or "3 roles").
- **Why:** the human chose as recommended: seeing who can see a group belongs next to the group, and a short list of roles avoids menus that look like they lower a role but can't (the highest role always applies).

### 059. Location: our own geocoder on a GeoPackage built with GDAL; saved places are each person's aliases
*Decided: 2026-11-02 · Plan: §3 Event location, Saved places, Reverse geocoding · Phase plan: phaseplan-2.md milestone 5 · Refines #038*

- **Decision:**
  - **The geocoder is our own,** with only what's needed: the containing country and state or province, the nearest boundary when a point is outside every polygon (#038), and the nearest city with its **IANA time zone** (milestone 6 needs one on every event). **Lookups go through a spatial index** (R-tree), never a scan.
  - **The data file is a GeoPackage** (`.gpkg`, the OGC standard): a SQLite database with three layers (countries, states and provinces, cities), each with its R-tree index, and a metadata table (data version, sources, checksums, licences). The server reads it read-only through `sqlx`; no new dependency.
  - **It's built in a short-lived Docker stage** from the official GDAL image (pinned version and digest): pinned GeoNames **`cities500`** and Natural Earth 1:10m downloads, refused unless their SHA-256 matches, then `ogr2ogr`. Only the `.gpkg` reaches the runtime image; GDAL never runs on the NAS. A development script does the same with `docker run --rm`. The file is never committed.
  - **Cities: GeoNames `cities500`** (every place with at least 500 people), changed from #038's `cities1000`: the raw file grows from about 32 MB to 41 MB, for better accuracy in small places.
  - **If the file is missing or broken,** the server still starts; location falls back to saved places and typed entry, and an Admin message says so.
  - **Saved places are each person's own and act as aliases:** a name, coordinates, a radius (150 m by default, 25 m–2 km), and the city, state, and country. Choosing one, or being inside its radius, copies all of it into the event, so editing or removing a place never changes past events. Each person manages their own; no role is needed.
  - **Places** is a screen under Manage for everyone; attribution goes in an **About** section on Diagnostics.
- **Why:**
  - The human asked for our own lookup with a good spatial index, and for common file formats where possible. GeoPackage is the standard, opens in QGIS and GDAL, and is SQLite, which the server already reads.
  - SpatiaLite needs a native extension; FlatGeobuf needs one file per layer and two new crates; GeoJSON has no index; GDAL is the reference tool for writing GeoPackages, and a build stage keeps it off the NAS.
  - `cities500`: the human's choice; it names more small places correctly, and the size is fine on the NAS (phones are post-MVP, #038's budget).
  - Saved places as each person's aliases: the human's choice; copying keeps events unchanged when places change.

### 060. Places: one list with a place dialog that puts "where" first
*Decided: 2026-11-02 · Plan: §3 Event location, Saved places · Phase plan: phaseplan-2.md step 5f · Sketch: `docs/ui-sketches/p2m5-places-options.svg` (Places A, dialog A) · Refines #059*

- **Decision:**
  - **Places** (under Manage, for everyone): one list of the person's saved places, each with its name, city, state, and country, its radius, **Edit**, and **Remove**; **+ Add place**. Phones show the same list; tapping a place edits it.
  - **The place dialog is the location picker** milestone 6's events reuse, in three parts: **1 · Where** (**Use my location**, or **Type coordinates**, with the accuracy and age of the fix), **2 · Place** (the suggestion fills city, state or province, and country, all editable; any city or state can be typed), **3 · Name and radius**.
  - **What it can say:** offshore ("nearest is …, check it"); inside a saved place ("You're at Home garage; its city, state, and country are used"); place lookup unavailable ("type the city, state, and country").
  - **About** on Diagnostics: the app version, the place data version (or "not available"), and the GeoNames and Natural Earth credits.
  - **Not built from the sketch:** its "typed" mark on places whose city isn't from the place data. A saved place doesn't record where its city came from, and the city as typed already shows.
- **Why:** the human chose as recommended: places are short lists, one dialog serves adding, editing, and later events, and putting "where" first follows the plan's fallback order and shows where each value came from.

### 061. The location picker offers nearby places, with their distance, direction, and type
*Decided: 2026-11-02 · Plan: §3 Reverse geocoding · Phase plan: phaseplan-2.md step 5f.2 · Refines #059, #060*

- **Decision:**
  - After **Use my location** or typed coordinates, the picker lists **up to 5 nearby places** in the point's country, **within 25 km**, each with its **name**, **distance and compass direction** (eight points: N, NE, E, …, in the person's miles or kilometers), and **type**. Choosing one fills **City or town**; the state or province and country still come from the boundaries at the point. Typing any city still works.
  - **The default choice is the nearest place that isn't a district;** districts stay in the list, labelled. A district is GeoNames `PPLX`, **or a numbered part of a bigger place within 25 km**: its name, a space, then a digit (e.g. "Paris 04 Hôtel-de-Ville" beside Paris, "Lyon 3e" beside Lyon), because GeoNames codes some cities' districts as ordinary places (asked for during the test run).
  - **Types,** from GeoNames' feature code and population (population only approximates size): **Capital** (`PPLC`), **District** (`PPLX`), **Locality** (`PPLL`), otherwise **City** (100,000+ people), **Town** (10,000+), or **Village**; a seat of an administrative division (`PPLA`–`PPLA4`) adds its role, e.g. "Town · county seat".
  - **The data gains each place's feature code and population, and leaves out abandoned, destroyed, and historical places** (`PPLQ`, `PPLW`, `PPLH`, `PPLCH`), which could otherwise be "the nearest town". The data version becomes **`2026-11-02.2`** (same sources, new build); the file's format version becomes 2.
  - **Layout:** option A of `docs/ui-sketches/p2m5-nearby-options.svg`: a list of tappable rows above **City or town** ("Nearby: choose the city or town"), the chosen one marked; typing over the field still works.
  - **Where's buttons show the choice:** **Use my location** and **Type coordinates** are both plain until one is chosen; the chosen one is highlighted (asked for during the test run).
- **Why:** the human asked for choices on "my location"; the nearest GeoNames place can be a district in a big city or a small locality, and seeing the few nearest, labelled, lets the person pick the name they use.

### 062. A test server beside the everyday ("main") server; migrations freeze in `dev`
*Decided: 2026-11-03 · Plan: §7 Deployment · Phase plan: phaseplan-2.md, between milestones 6 and 7 · Closes idea 20 · Refines #026, #054*

- **Decision:**
  - **Two servers on the NAS, each its own Container Manager Project with its own data folder:**
    - **Main**, the one the household uses: `/volume1/docker/vehicle_manager`, port 8410, `https://<nas>.<tailnet>.ts.net`. It runs **`:dev`**.
    - **Test**: `/volume1/docker/vehicle_manager_test`, port 8411, `https://<nas>.<tailnet>.ts.net:8443`. It runs **`:milestone-<name>`** images (or `:dev`, or a `:sha-` build), and test plans run on it from now on.
    - **Today's install becomes the test server** (its test vehicles and events with it); **main starts empty**, with a new Admin.
  - **`:dev` is built without test timers;** milestone images keep them (#054). So main can't run test timers even by mistake, and test timers stay a test-server thing.
  - **A server instance name,** `VEHICLEMANAGER_INSTANCE` (empty on main; `test` on the test server):
    - it names the session cookie (`vehiclemanager_session` on main, `vehiclemanager_test_session` on test). Both servers answer on the same NAS hostname, and browsers share cookies across ports, so they'd otherwise sign each other out;
    - the app shows a **TEST SERVER** tag in the top bar and on the sign-in card, and the browser tab's title says "(test)".
  - **The test server keeps its own data.** When a test needs real data, a documented step copies main's newest nightly snapshot in (it stays on the NAS). The copy keeps main's database ID, which doesn't matter until sync arrives (Phase 3).
  - **Migrations freeze once merged into `dev`:** main runs `dev`, so a merged migration never changes. One on a milestone branch may still change until its PR merges. This replaces "may change until v0.2.0". **Existing migration files keep their old header comment:** sqlx checksums each applied migration, comments included, so editing one would make existing databases refuse to open. New migrations start with: `-- Final once merged into dev (decision #062).`
- **Why:** the app is close to everyday use (the human, 2026-11-03). Tests write records that can't be deleted (finalized events are only corrected), and test timers change how a server behaves; neither belongs on the household's server. Waiting for the v0.2.0 release would keep Phase 2's work out of real use until the end of the phase.
- **Unaffected:** releases (`:<version>`, `:latest`) and the release process; `main` still holds released code only.

### 063. Squawks have a severity: Low, Medium, or High; High keeps the asset out of use
*Decided: 2026-11-03 · Plan: §3 Squawks, Readiness · Phase plan: phaseplan-2.md milestone 7, choice 1 · Refines #051 · Raised by sub-plan 02 (voice capture)*

- **Decision:**
  - **Every squawk has a severity: Low, Medium, or High.** **A new squawk starts at Low**: a squawk doesn't keep an asset out of use unless someone says so.
  - **High keeps the asset out of use** (what aviation calls a grounding squawk). It replaces #051's yes-or-no "blocks use": Phase 5's readiness summary counts High squawks.
  - **Each kind's profile names High:** "Not drivable" (car, truck, motorcycle), "Not towable" (trailer), "Out of service" (generator, other equipment); aircraft (later) "Grounding". Shown as e.g. "High · Not drivable". A new kind brings its own word.
  - **Severity can change** when the squawk is opened and at any disposition (signed off or deferred), and each change is kept in its history.
- **Why:** the human, 2026-11-03: "A squawk should not block by default. In aviation there are 'grounding' squawks. I like low/medium/high severity with high as 'grounding'." Sub-plan 02 had asked whether a spoken squawk should carry a severity; three levels answer that too, and one of them is what readiness needs.
- **Unaffected:** the required disposition at every maintenance or repair (plan §3), and deferrals not carrying over.

### 064. The household chooses what squawks are called: Issues (the default), Squawks, Faults, or Write-ups
*Decided: 2026-11-03 · Plan: §3 Squawks, §5 Preferences · Phase plan: phaseplan-2.md milestone 7, choice 13 · Refines #051, #063*

- **Decision:**
  - **The Admin chooses one word for the whole household,** in Settings' household section: **Issues** (the default for a new household), **Squawks**, **Faults**, or **Write-ups**. People can't choose their own; every screen, message, and button uses the household's word.
  - **Only the words on screen change.** The code, the API, the database, and these documents keep saying "squawk" (AGENTS.md terminology).
  - Messages that name them get the word, its plural, a capitalized form, and its article ("an issue", "a squawk") from the translator, so no screen has to pass it.
- **Why:** the human, 2026-11-03: "Squawk is familiar in the aviation community, but might not be outside of it." One household-wide word keeps lists that mix vehicles consistent; per-kind words were considered and turned down.
- **Unaffected:** what squawks are and do (#051, #063).

### 065. Photos and documents are files on disk, each named by its SHA-256; the database holds what they are
*Decided: 2026-11-04 · Plan: §4 Asset, Attachment; §7 Data & operations · Phase plan: phaseplan-2.md milestone 8, question 1 · Closes idea 3 · Refines #035, #036*

- **Decision:**
  - **Every stored file** (a photo's JPEG and thumbnail, a kept original, a PDF and its first-page thumbnail) **is a file in `data/files/`,** named by the SHA-256 of its contents (`data/files/ab/cdef…`), behind a small storage interface in `storage`. It's written once and **never changed**; the same file attached twice is stored once.
  - **The database holds the attachment records** (owner, kind, size, page count, original name, photo metadata) and the hashes they point to.
  - **The integrity check** verifies files against their hashes, and reports a missing or damaged one as an Admin message (#050).
  - **A file is erased only when nothing points to it any more** (removed attachments are soft-deleted, #043).
  - **Backups and restores are the database plus `data/files/`.** Nightly snapshots stay database-only (#035): files never change, so the folder needs no copies of its own. Copying main into the test server (#062) copies both.
- **Why:** the plan kept photos as blobs in the database, but every nightly snapshot copies the whole database and 7 are kept, so each photo and PDF would take about 8× its size on the NAS. Files named by their hash keep snapshots small, make damage detectable, and can move to other storage later without touching the records.
- **Unaffected:** the photo sizes, originals, and metadata (#036); the PDF limit and viewer (#037); lazy blob sync (Phase 3).

### 066. License plates are their own records, with an issuing authority and a history
*Decided: 2026-11-04 · Plan: §3 Official asset documents; §4 Asset · Phase plan: phaseplan-2.md milestone 8, question 5*

- **Decision:**
  - **A plate is a record on the vehicle:** an issuing authority (a US state or Canadian province from a list, a country, or other text), a number, and from / until dates. **The current plate** shows on the vehicle's page; **earlier ones are its history,** e.g. after a move to another state.
  - **A registration links to the plate it's for;** renewing the registration updates that plate's expiration.
  - **Plates only, for now.** Other identifiers (VIN, serial, a boat's registration number) stay typed identifiers; the record is general enough to add other kinds later.
  - **Existing plates move over:** a migration turns each `plate` identifier into a vehicle's first plate record, with **no authority yet**, and the vehicle's page asks for one.
- **Why:** the human, 2026-11-03: a plate belongs to a state and changes when the vehicle moves; a typed identifier has neither an authority nor a history.
- **Unaffected:** the other typed identifiers (#030).

### 067. Lifecycle events: Acquired, Sent out, Returned, and Disposed; a disposed vehicle takes corrections but nothing new
*Decided: 2026-11-05 · Plan: §3 Asset lifecycle & components · Phase plan: phaseplan-2.md milestone 9, questions 1–4 · Refines #034*

- **Decision:**
  - **Four new kinds of event** on a vehicle's Timeline, from **+ Log**, each with attachments and the normal draft, finalize, and correction rules (#034):
    - **Acquired:** date, from whom, price and currency, condition notes, the starting readings. One per vehicle, added any time (vehicles already in the app get one when someone has the details); the add-vehicle form doesn't ask for it.
    - **Sent out:** date, the shop, a work order number, the expected return date, shipping and tracking, the estimated cost. Sets the status to **Out for service**.
    - **Returned:** date, the final cost, notes. Sets the status back to what it was before.
    - **Disposed:** how (sold, traded in, scrapped, given away, returned to the vendor, lost or stolen, other), date, to whom, price, the final readings, notes. Sets the status to **Disposed**.
  - **Who:** a Maintainer records Sent out and Returned; the vehicle's Admin records Acquired and Disposed. The shop's work while the vehicle is out is an ordinary maintenance job, performed by the shop.
  - **A disposed vehicle takes no new records** (events, squawks, documents) once its disposal is finished, but **corrections are still allowed** on its finished records, including the disposal itself (correcting it to "not disposed" undoes a mistake). It stays viewable and in reports.
  - **An overdue return:** a day after the expected return date with no Returned event, a message (#050) for the vehicle's Maintainers and whoever sent it out.
- **Why:** the human, 2026-11-05: questions 1, 3, and 4 as recommended; for 2, "Corrections can be done to disposed assets, but no new events."
- **Unaffected:** the five statuses and archiving (milestone 4); delete for mistakes.

### 068. Reference documents (recalls and bulletins); requirements get a compliance mode and an applicability
*Decided: 2026-11-05 · Plan: §3 Requirements & compliance; §4 Requirement, ReferenceDocument · Phase plan: phaseplan-2.md milestone 9, questions 5–6*

- **Decision:**
  - **A reference document** is a shared household record: type and issuing authority, reference numbers, title, description, remedy, issued and effective dates, a revision, applicability as written, a URL, and attachments. A Maintainer adds one from a vehicle's Maintenance › Set up, which also makes that vehicle's requirement for it; other vehicles can link the same record. A household-wide list waits.
  - **Every requirement has a mode:** **Recurring** (with its rules, as before) or **One-time** (the first finished task that does it closes it). Initial-then-recurring and terminating-action modes are Phase 5.
  - **Every requirement has an applicability:** **Applies** (the default), **Not applicable** (a reason required; out of the schedule but still listed), or **Under review**. Its status (open, complied, active, not applicable) is worked out, not stored.
- **Why:** the human, 2026-11-05, as recommended; the plan's aircraft-ready groundwork for Phase 2.
  - **Its types:** recall, technical service bulletin, service bulletin, manufacturer schedule, other (airworthiness directives come with aircraft).
  - **Its attachments belong to it, not to a vehicle** (2026-11-05): anyone who can see a vehicle whose requirement links it can read it and its attachments. **Changing it** needs a Maintainer of every vehicle that links it, or the household's Admin in Admin mode, since a change shows on all of them.
- **Unaffected:** interval rules and service bundles (#031).

### 069. Everything shows only if the person's role, capped by their current mode, allows it
*Decided: 2026-11-05 · Plan: §5 UI direction; §6 Users, roles & permissions · Phase plan: phaseplan-2.md milestone 9, questions 7–8 · Refines #045, #046*

- **Decision:**
  - **A screen, tab, button, menu item, or field shows only if the person may use it** with their role capped by their current mode (on that vehicle, where roles are per vehicle). This holds for every role and mode, not just the Admin's. Nothing is shown only to be refused.
  - So **Users, Groups, and Settings' Household tab** show only for the household's Admin in Admin mode; the mode menu is the way in.
  - **The server still checks everything;** hiding is only so people aren't shown what they can't do.
- **Why:** the human, 2026-11-05: "things should only show if the user's currently-selected role allows them to see/use it. Not just for admin." `v0.2.0` is when the rest of the household starts using the app.
- **Unaffected:** the vehicle page's "view only" note; the mode rules and timeouts (#049).

### 070. From `v0.2.0` on, the main server runs release images; the test server runs the others
*Decided: 2026-11-07 · Plan: §7 Deployment, §8 Versioning · Phase plan: phaseplan-2.md, the `v0.2.0` release plan, question 1 · Refines #062*

- **Decision:**
  - **Main runs a release's image** (`:0.2.0`, then each new release's `:X.Y.Z`), set in its `.env` as `VEHICLEMANAGER_IMAGE_TAG`. It moves to a new release by changing that tag; it never runs `:dev` again.
  - **The test server runs everything else:** `:milestone-<name>`, `:dev`, or a `:sha-` build (unchanged from #062).
  - **`:latest`** (pushed with each release) is not used on the NAS, so an update is always a deliberate change of tag.
  - Release images are built without test timers, like `:dev` (#054).
- **Why:** the human, 2026-11-07, as recommended: from `v0.2.0` the rest of the household uses the main server, so its records should change only at a release, after the regression pass, not whenever `dev` moves.
- **Unaffected:** migrations still freeze once merged into `dev` (#062), since every release comes from `dev`.

### 071. Security sub-plan confirmed: what's built when; the web app is online-only
*Decided: 2026-11-07 · Plan: §6 Security (defense in depth), §9 Phases 3, 6, 7 · Sub-plan: `docs/sub-plans/04-security.md` · Issues #27–#31*

- **Decision:** the security sub-plan is confirmed as drafted, with its open questions settled as proposed:
  - **Before Phase 3 code** (a `fix/` branch, before the app icon): the per-client sign-in limit uses only the `X-Forwarded-For` entry the proxies wrote, found by **counting proxies** (`VEHICLEMANAGER_PROXY_HOPS`, default 1 for `tailscale serve`; amended 2026-11-08, below); a cap on concurrent password hashing; request size and time limits.
  - **Phase 3:** secret types and log tiers first; then, with the device database and pairing, an encrypted (SQLCipher) device database, OS secure storage, a device key pair that signs each request (DPoP-style), an app lock with a per-device PIN, and a Devices list for signing devices out.
  - **The web app is online-only:** it stores nothing in the browser (`no-store`, cleared at sign-out), has no PIN, and keeps idle sign-out (#049).
  - **After 10 wrong PINs** a device signs out and forgets its local key.
  - **Admin-mode re-auth:** password or PIN, per Admin (Phase 6); no "none".
  - **Phase 6:** API-wide rate limits, growing sign-in delays kept in the database, a fail2ban log format, the internet-facing deployment guide, and custom roles (#27) in their own sub-plan.
  - **Phase 7:** server database, attachment, snapshot, and backup encryption, with a recovery key and rotation. Until then, the NAS guide recommends an encrypted shared folder.
- **Why:** the human, 2026-11-07, as recommended. What's hard to change later (the device database's format, the pairing protocol) is built in Phase 3; a client could set its own `X-Forwarded-For` and get around the per-client limit; custom roles sync as data, so they follow sync.
- **Amended 2026-11-08** (the human approved the `fix/sign-in-hardening` plan; done in that branch):
  - **Proxies are counted, not listed by address.** Dioxus 0.7.10's server never passes the connection's own address to the app, and inside Docker it would be Docker's network anyway, so "trust only these addresses" can't be checked. Each proxy adds the address it heard from to the end of `X-Forwarded-For`, so the entry `VEHICLEMANAGER_PROXY_HOPS` places from the right is the client; entries further left are the client's own and are ignored. Too few entries means `direct`. Confirmed on the test server: the log showed the Mac's tailnet address, and a forged entry was ignored.
  - **Hashing:** at most 2 at once, each waiting up to 10 seconds; a sign-in that can't get a turn answers "try again in 5 seconds", other password checks answer "unavailable".
  - **Limits:** bodies over 2 MB get 413 (uploads 51 MB); 1 minute to answer (uploads and downloads 10 minutes), else 408. Bodies other than uploads are read in full before the handler runs, because Dioxus's server functions panic on a body they can't read.
  - A failed sign-in logs the counted client address at `info` (no username or password), the start of the fail2ban format planned for Phase 6.

### 072. Phase 3: the desktop goes local-first; signing in pairs it; tombstones are kept forever
*Decided: 2026-11-08 · Plan: §3 Sync protocol, §6 Security, §9 Phase 3, §10 Phase 3 questions · Phase plan: `phaseplan-3.md` · Builds on #027, #043, #065, #071*

- **Decision:**
  - **Scope:** Phase 3 builds the full sync engine (encrypted local database, outbox, push and pull, loss detection) for the **desktop app**. The web app stays online-only (#071); the phone apps (post-MVP, #041) reuse the engine.
  - **Pairing is signing in:** the first sign-in on a desktop takes the server address, username, and password; it makes the device key, gets a token tied to it, and asks for a PIN (sub-plan 04 §4.1, §6). **Settings → Devices** lists and signs out devices. No pairing codes and no Admin approval. Pairing moves from Phase 6's list into Phase 3, since sync needs it.
  - **Recent servers:** the desktop's `settings.json` keeps a list of servers (address, name, TEST tag, database ID, last used), offered at sign-in with "Another server…". Each server's local data lives in its own folder named by the server's **database ID**, so a server that moves to a new address keeps its data. Switching servers restarts the app (Dioxus sets the address once per run, #027).
  - **API versions:** the server accepts the current API version and the one before, upcasting the older one's commands. An app further behind is told to update and keeps its outbox.
  - **Tombstones are kept forever.** Deletes are rare (records are archived, and finalized events are corrected, not deleted), so the table stays small and no device can miss a delete however long it's offline. A purge can be added later if it's ever needed.
  - **Erased photos and PDFs keep an audit record** on the server: the file's and its thumbnail's SHA-256, size, type, and name; the record it belonged to; who removed it and when; and when the file was erased (#065's 8-day wait). No content is kept. An audit can show the file existed and was removed, and check a copy someone produces.
  - **Files on the desktop:** thumbnails and PDFs download automatically (registration and insurance are what's needed offline); photos download when opened and are then kept; originals (#036) only on request.
  - **Also in Phase 3:** the app icon, the exact build on Diagnostics (GitHub #37), and window title and launch settings (#19). #24 (main photo) and #26 (saving a place from the fuel-up form) wait for a later phase.
- **Why:** the human, 2026-11-08, choosing the recommended options except tombstones ("keep forever", with the audit record for erased files as their idea). The desktop is the only offline-capable app before the phone apps, and building the engine now means the phone apps add no new sync design. Signing in is the same trust as the web, with the device key and PIN added.
- **Later, with email** (sub-plan 03): a new user gets an emailed "Create your new password" link, valid 10 minutes, from the Admin, instead of a temporary password.

### 073. Desktop pairing: device keys in the OS keychain, signed requests, and a Devices list
*Decided: 2026-11-09 · Plan: §6 Security → Application · Phase plan: phaseplan-3.md milestone 2 · Sub-plan: 04 §4.3, §6 · Replaces #027's memory-only desktop credential · Builds on #071, #072*

- **Decision:**
  - **Signing in on a desktop pairs it:** the desktop makes an Ed25519 key pair, sends the public key and a name (the computer's name, renameable) with the sign-in, and gets a token tied to that device. The private key and the token are kept in the **OS keychain**, so the desktop stays signed in across restarts (milestone 3's PIN then protects it). **Debug builds** keep them in a file in the data folder instead, so development rebuilds don't set off Keychain prompts.
  - **Every request from a paired desktop is signed** in our own compact format, shaped like DPoP (RFC 9449) but without JWTs: the method, path and query, time, a nonce, and the token's hash. The server refuses a paired device's token without a valid signature, a signature more than 5 minutes from its clock, or a nonce already used. The app signs with the server's time (from the handshake). Browsers keep the cookie and no key.
  - **A `devices` table**: every session belongs to a device, a desktop (with a key) or a browser (named from its user agent).
  - **Settings → Devices** (its own tab) lists your desktops and browsers, with Sign out and Sign out everywhere else; the household Admin does the same for anyone from Users, in Admin mode. A signed-out desktop's key is removed; it must pair again.
  - **Recent servers** on the desktop's sign-in screen; choosing another server says "Quit and reopen to switch".
  - **API version 2**; version-1 desktop apps still sign in, unsigned, shown as "Desktop app (older version)", within #072's window.
- **Why:** the human, 2026-11-09, choosing the recommended options except "quit and reopen" (over restarting itself). A copied token is useless without the device's key (sub-plan 04 §6); the desktop must stay signed in to work offline (Phase 3), which the memory-only token (#027) couldn't.

### 074. The desktop's app lock: a required PIN that encrypts its sign-in
*Decided: 2026-11-11 · Phase plan: phaseplan-3.md milestone 3 · Sub-plan: 04 §4.1 · Builds on #071, #073*

- **Decision:**
  - **A PIN is required** on every paired desktop, chosen right after pairing: 6 digits or more, no repeats or runs. It never leaves the computer.
  - **The PIN encrypts the stored sign-in** (the device key and token, #073): a key made from the PIN with Argon2id seals it with XChaCha20-Poly1305. A second copy is sealed with a key made from the **password**, so the password unlocks it too, offline.
  - **The desktop locks at launch and after an idle time** (15 minutes by default; 5, 15, 30, 60, or only at launch; per computer). While locked, the key and token aren't in memory.
  - **Wrong tries:** 5 wrong PINs and only the password works; 10 wrong tries in all and the desktop signs out and forgets its sign-in. Failed unlocks are reported to the server when it can, and the household Admin sees them in Messages.
  - **Screens:** choosing a PIN and the lock screen use dots and a keypad (the keyboard works too); Lock after and Change PIN are under Settings → You → This device.
  - Desktops paired before this (an unencrypted sign-in) sign in once more, then choose a PIN.
- **Why:** the human, 2026-11-11, choosing the recommended options except the keypad layouts (1B, 2B). A lost laptop must not open the household's records (sub-plan 04 §3), and milestone 4 keeps those records on the desktop.
- **Limits, accepted:** the wrong-try count lives beside the encrypted sign-in, so someone who copies the file can try PINs without it, paying an Argon2 hash per try; the release build's keychain is the first barrier.


### 075. The desktop's local copy: household records, encrypted, pulled by change number; screens read it through one data layer
*Decided: 2026-11-11 · Phase plan: phaseplan-3.md milestone 4 · Sub-plan: 04 §7.1 · Builds on #005, #043, #072, #074*

- **Decision:**
  - **What's copied:** the household's records (vehicles, groups, events, squawks, documents, references, schedules, users' names and roles), and the person's own preferences, saved places, garage order, and message marks. **Never** server-only tables (passwords, sessions, devices, jobs, applied commands) or other people's private rows. Screens hide what the person's role can't see with the same checks the server uses (#069).
  - **Encrypted:** SQLCipher, with a random 32-byte database key sealed inside the sign-in (#074), so the PIN or the password opens it. Changing the PIN reseals the key; the database isn't rewritten.
  - **Where:** one database per server, in `servers/<database ID>` in the data folder, with `-<instance>` added for a named instance (`-test`). Main and the test server can share a database ID (#062), and a moved server keeps its copy.
  - **Pull:** pages of the rows changed since the desktop's cursor (the server's change number), with tombstones and per-field clocks; first a full download, then every minute, after each change, and at unlock. Only from a server whose database version matches the desktop's; otherwise the desktop reads from the server while online and says to update.
  - **One data layer:** on the desktop, screens read the copy by running the server's own read code against it; the web calls the server as now. Messages, Users, Devices, place lookup, and files stay online-only until later milestones.
  - **Offline:** with no connection the desktop unlocks into its copy in Driver mode, with an **OFFLINE · copy 10:42** tag in the top bar (sketch 1A); saving buttons turn off with "Saving needs the server (offline)" (3A) until milestone 5. The copy's status and **Sync now** are on Diagnostics (2B).
  - **Signing out**, or the 10th wrong try, **deletes the copy** with its key (nothing unsent exists yet; milestone 5 revisits this).
- **Why:** the human, 2026-11-11, choosing the recommended options except the status's place (Diagnostics) and the saving buttons (turned off). Copying household records keeps a role change or a vehicle moving groups from needing a re-download, and running the server's read code keeps one set of access rules.
- **Limits, accepted:** the desktop build grows (it now includes the server and storage crates and SQLCipher); sign-ins sealed by milestone 3 (before the database key) are forgotten once, and the desktop signs in again.

### 076. Offline changes: operations applied to the copy, an outbox pushed before every pull, and the server re-running each one
*Decided: 2026-11-12 · Phase plan: phaseplan-3.md milestone 5 · Sketch: `docs/ui-sketches/p3m5-outbox-options.svg` (1A, 2A, 3B) · Builds on #005, #043, #072, #075*

- **Decision:**
  - **What works offline:** every change Driver mode allows the person online: events (log, edit, finish, correct, the kinds their role allows), squawks (open, edit, remove, sign off or defer as their role allows), and their own preferences, saved places, and garage order (message marks aren't needed: Messages stay online-only on the desktop). Admin work stays online-only (Admin mode needs the server); files are milestone 6.
  - **An operation** is the input a screen sends today, plus the IDs of new records and the HLC stamp (made on the desktop) and an operation ID; an edit carries only the fields the person changed (#043); versioned, absolute values (#005).
  - **The desktop applies it to its copy first** with the server's own write code, with the operation added to the **outbox** just before (and taken out if the copy refuses it). Online it's sent at once and the form waits for the answer; otherwise it waits. The outbox is **pushed before every pull**.
  - **The server re-runs each operation** through the same server function as an online save, with the desktop's IDs and stamp, so every check runs again (permissions as the person is now, domain rules, newest-wins per field). Each operation's ID and outcome are kept, so a resent one is never applied twice. **Refused** operations come back with the reason (the desktop then downloads its copy's records again, keeping its outbox); they stay on the desktop as a message in Messages (sketch 2A) with **Open** (back in its form, as typed) and **Discard**.
  - **Versions:** the server accepts the current operation format and the one before, upcasting; an older app is told to update and keeps its outbox (#072). A stamp more than 5 minutes ahead is refused and the device flagged for the Admin.
  - **On screen:** a **↑ 3 to send** chip in the top bar (1A); a message after 24 hours unsent or 100 changes; signing out with changes waiting lists them, with Send now, Cancel, and Sign out anyway (3B). The 10th wrong PIN still signs out without asking. This replaces #075's "nothing unsent exists yet".
- **Why:** the human, 2026-11-12, choosing the recommended options. Re-running the same server function keeps one set of rules for online and offline saves, and lets the server check everything again as #005 requires; applying to the copy first shows mistakes in the form, offline too.
- **Limits, accepted:** a refused change is only on the desktop that made it; its other operations still go (each stands alone); the server functions for Driver-mode writes change shape to take their IDs and stamp from either an online request or a pushed operation.

### 077. Files on the desktop: a second encrypted database, downloaded as needed, added offline and uploaded first
*Decided: 2026-11-12 · Phase plan: phaseplan-3.md milestone 6 · Sketch: `docs/ui-sketches/p3m6-files-options.svg` (1A, 2A, 3B) · Sub-plan: 04 §7.2 · Builds on #036, #037, #065, #072, #075, #076*

- **Decision:**
  - **Where:** the desktop keeps photos and PDFs in a second SQLCipher database, `files.sqlite`, beside its copy and under the same key, by SHA-256. Separate from the records, so downloading them again (#076) keeps the files; deleted with the copy (signing out, the 10th wrong PIN).
  - **What's downloaded:** thumbnails and PDFs by themselves, after each pull; a photo when opened, then kept, up to a limit set per computer on Diagnostics (default 2 GB; 1, 2, 5, 10 GB, or none), past which the photos opened longest ago are dropped. Thumbnails, PDFs, and anything not yet sent are never dropped. Originals only on request (#036).
  - **Offline:** adding (photos and PDFs), removing, and moving attachments between a job's tasks are operations (#076). An added file is processed on the desktop with the server's own code and kept as an upload waiting; a push uploads it right before the operation that uses it, and the operation goes with the server's hashes. Originals still need the server. Offline, a photo whose full size isn't here opens as its thumbnail, enlarged, with a note (1A); one waiting to upload has a small ↑ on its tile (2A).
  - **The audit record (#072):** the server records who removed an attachment and when, and the nightly file check writes an `erased_files` row for each file it erases (#065's 8 days): its SHA-256, size, kind, type, name, the attachment and record it belonged to, who removed it and when, and when it was erased. No content.
- **Why:** the human, 2026-11-12, choosing the recommended options except where the limit is set (Diagnostics, with the copy's numbers). SQLCipher is already built and tested on every platform, so files are encrypted at rest without a new dependency (sub-plan 04 §7.2).
- **Limits, accepted:** a large PDF still reaches the webview as Base64; if the desktop's processing ever differs from the server's (another version), the server's file wins and the desktop downloads it once more.

### 078. Loss detection: protective mode on every pull, suspicious pulls wait, encrypted snapshots of the copy, and rebuilding a fresh server from the Admin's desktop
*Decided: 2026-11-13 · Phase plan: phaseplan-3.md milestone 7 · Sketch: `docs/ui-sketches/p3m7-loss-detection-options.svg` (1A, 2A, 3B) · Plan §6 "Data integrity & loss detection" · Builds on #035, #065, #072, #075, #076, #077*

- **Decision:**
  - **Detecting, on every pull:** a database ID other than the copy's means "the server changed" (reset, or another server); a newest change number below the copy's cursor means "the server went back in time" (restored from an older snapshot); both put the desktop in **protective mode**. The handshake never overwrites a remembered database ID. An **unhealthy server refuses pulls and pushes**, and the desktop waits, resuming by itself.
  - **Protective mode:** nothing pulled is applied and nothing is pushed; the copy, its files, and its outbox are untouched; the app reads and saves here as usual. A red **PROTECTED** tag and strip on every screen (1A), and a sync alert in Messages (shown offline). The choices: keep protected; use this server (a snapshot first, then the copy downloads it again, keeping the outbox); rebuild the server (the Admin).
  - **If the server no longer knows this desktop** (it signed it out, or forgot the pairing in a reset or restore), the copy and its unsent changes are **kept until the person decides**: sign in again (the copy's key carries over, so the copy and outbox stay), rebuild (Admin), or delete it. Signing out from the account menu still deletes it.
  - **A suspicious pull** would delete more than 25 records and more than 10% of the copy: it waits, in a dialog naming what would go (2A), with Keep this computer's copy (protective until settled) and Apply them (a snapshot first).
  - **Snapshots of the copy**, encrypted under its key: one a day before the first pull, and before every risky step (applying a suspicious pull, using a changed server, downloading again after a refusal, a rebuild); the 7 newest kept; restored from Diagnostics. The files database isn't snapshotted.
  - **Rebuild the server from this device:** onto a fresh server (no users yet) only, proved by its setup code (as setting up is); the household Admin's desktop only, with a copy complete at its last pull and nothing waiting or refused; a step-by-step dialog ending in a typed REBUILD (3B). The server takes the copy's records with their field clocks and tombstones, re-keys the household's settings to its new database ID, gives every person a new temporary password (shown once to the Admin), and pairs this desktop; the files this desktop has are uploaded, and attachments whose file it doesn't have (photos never opened) are left out and listed. Other people's own settings, places, and Garage order start empty; other desktops see "the server changed" and choose to use it.
- **Why:** the human, 2026-11-13, choosing the recommended options throughout. The survey found that a reset or restored server could delete the desktop's copy and unsent changes, or make it skip changes for good; the desktop's copy is the household's backup (plan §6), so it must never be damaged by a damaged server.
- **Limits, accepted:** rebuilt passwords are new; photos never downloaded are lost with the server; a desktop can't tell a reset from another server (both are "the server changed", with the same choices); the SQLCipher snapshot method is settled by a spike in 7a.


### 079. `v0.3.0`: the server image only (desktop packages later), and third-party notices made by `cargo-about` and committed
*Decided: 2026-11-14 · Phase plan: phaseplan-3.md "The `v0.3.0` release plan" · `docs/releasing.md` · Builds on #041, #070*

- **Decision:**
  - **No desktop packages in `v0.3.0`.** The release publishes the server image, as `v0.2.0` did (#070: the main server runs release tags). The desktop app is built locally with `dx bundle`. Published packages, and whether to sign them (#041), are decided in Phase 6.
  - **Third-party notices:** `cargo-about` (a tool, MIT or Apache-2.0) writes the Rust crates' notices from their license data (the same data `cargo deny` checks), and `scripts/notices.sh` puts them in `crates/app/assets/THIRD-PARTY-NOTICES.txt` after Lucide's, pdf.js's, SQLCipher's, and OpenSSL's notices from their own license files. (The file sits with the app's assets so the app can bundle it.) The file is **committed**, remade at each release (like `CHANGELOG.md`), and the Main gate fails if it's out of date. The server image carries it, and Diagnostics has a **Licenses** link that shows it.
- **Why:** the human, 2026-11-14, choosing the recommended options. The desktop app is used by the household's Admin for now, who builds it locally; packages bring signing and per-system testing that can wait. The embedded icons, pdf.js, and the crates ask for their notices to go with every copy, which the image and the web app already are; a committed file is reviewed like any change, and the check keeps it current.
- **Limits, accepted:** a new dependency in the notices needs `cargo about generate` run again before the Main gate passes; the desktop's local bundles carry the notices only through the app's Licenses link until packages exist.

### 080. Phase 5: new meter kinds, three due steps, snooze by time or distance, specs that pre-fill parts, honest fuel stretches, and strict readiness
*Decided: 2026-11-15 · Phase plan: phaseplan-5.md · Plan §3 Meters, Fuel-ups & fuel economy, Recurring maintenance, Readiness; §10 Phase 5 open questions · Builds on #031, #051, #057, #063*

- **Decision:**
  - **Meters:** any meter can be a **percentage**. A meter **counts up or down**, and can be **resettable** in either direction, with a reset value (e.g. **Oil life remaining**, back to 100%). It can't be resettable if it's a distance meter used for fuel economy. A counting-down meter's readings must go down; a reset explains a jump either way. An interval rule can be **"when a meter reaches X"**, beside the others (whichever comes first), and the job that does the work offers **"Reset … to 100%"**. **Derived meters** (worked out from other meters) come in Phase 5 too.
  - **Due soon:** three steps, as fractions of each rule's interval: **yellow at 20% left, orange at 10%, red at 5%**. **Overdue** is a darker red with an **Overdue** chip, so colour is never the only sign. These are household defaults; Maintainers and Admins can change them per requirement.
  - **Snooze:** by time and by distance or hours, **whichever comes first** ("1 week or 500 mi").
  - **Specs:** a simple list per vehicle (no inventory). Requirements link to specs; a logged task's parts are **pre-filled** from them and stay editable, so the job records what was actually used, and changing one asks whether to update the spec.
  - **Fuel economy:** a **stretch** runs from one full fill to the next. Partial fills in between add their fuel to it and have no figure of their own. **"Missed previous fill-up"** drops its stretch from averages, and charts show a gap. **Filled full** and **Missed previous fill-up** each have an **ⓘ** that explains them.
  - **Readiness:** one **Normal use** operation type per ground profile (the truck adds **Towing**). Needed for use: registration and insurance current, **no open High issue (a deferred one still blocks)**, and nothing safety-related overdue. Items in their due-soon steps are warnings.
- **Why:** the human, 2026-11-15. The recommended options, with these changes:
  - due soon in three steps, with a darker red for overdue;
  - derived meters in this phase;
  - resettable meters in either direction;
  - **ⓘ** explanations on the fuel-up's two choices;
  - parts pre-filled from specs;
  - counting-down and percentage meters added ("many modern cars have Oil life remaining as a percentage").
- **Limits, accepted:** fractions of the interval warn very early on long intervals and very late on short ones; per-requirement changes are the answer. A partial fill has no figure until the next full fill. Formulas are worked out when shown, so a calculated field can't be searched or sorted on the server.

### 081. Manual test plans: one cumulative plan per phase, run at its end; a milestone's own plan is optional
*Decided: 2026-11-16 · Plan §9 Manual testing by the human · AGENTS.md "Manual test plans" · Phase plan: phaseplan-5.md (from milestone 1) · Changes the practice of Phases 1–3*

- **Decision:**
  - **One test plan per phase,** `docs/test-plans/tp-p<phase>-phase.md`, built up as the phase goes: each milestone's last step adds its section (what it changed, and the steps that check it). Nothing is run then.
  - **Required at the end of the phase:** the human runs the whole plan on the test server before the release, as its regression pass, with the phase's exit criteria and the earlier releases' main paths.
  - **A milestone's own plan is optional:** when the human asks, or when the agent thinks something risky needs a person before it merges (and says why).
- **Why:** the human, 2026-11-16: "test plans will be optional for milestones, required for end of phase only. Cumulative test plan for end of phase." Through Phase 3, every milestone had a plan run before it merged, which took much of each milestone's time. The automated tests now cover most of what those plans checked.
- **Limits, accepted:** a problem only a person can see (a screen's layout, the desktop offline, the NAS) may sit on `dev` until the end of the phase, and several may surface together. The household isn't affected: the main server runs only release tags (#070), and a release comes after the phase's plan has been run.

### 082. What's due: counted from "last done before these records", projected from 90 days, dates warned 60/30/14 days ahead; the airworthiness modes wait for the aircraft phase
*Decided: 2026-11-16 · Phase plan: phaseplan-5.md milestone 2 · Sketch: `docs/ui-sketches/p5m2-due-options.svg` (1A, 2A, 3A, 4A) · Builds on #031, #040, #080*

- **Decision:**
  - **Never done:** a requirement can say when it was **last done before these records** (a date and the readings then), and its first due counts from that. Without it, it shows **Not done yet** and counts from the vehicle's first reading of that meter (or, for months, the day it was added).
  - **Projected dates** for meter rules come from the meter's average use over its **last 90 days** of readings (at least two, 7 or more days apart), then over all its readings, then none (only what's left). They're shown as estimates ("~3 Jan").
  - **Steps:** **Coming up** (yellow), **Due soon** (orange), **Due very soon** (red), and **⚠ Overdue** (a darker red), always with their words. An interval rule warns at 20 / 10 / 5% of its interval left (#080). A date without an interval (a fixed next date, a document's expiry) warns **60 / 30 / 14 days** ahead. Both are household defaults, set in **Admin mode → Settings → Household**, and Maintainers can change them per requirement and per document.
  - **A rule "when a meter reaches X"** (Oil life 15%) joins the others, whichever comes first, with its steps measured over the span from the meter's reset value to X. A job's task for it offers **↺ Reset … to 100%**, ticked, which adds a reset reading at the job's end.
  - **Where it shows:** the Maintenance tab's cards (step, chip, what's left); the Overview's **Coming up**, the 5 most urgent items, documents included; and a badge on each Garage card, with **Most urgent** the Garage's default sort (#040). The fleet strip comes with milestone 3's messages.
  - **Moved to the aircraft phase:** the "initial deadline, then recurring" and "recurring until a terminating action" compliance modes, and supersession. Ground vehicles' recalls are one-time, which exists.
- **Why:** the human, 2026-11-16, choosing the recommended options throughout. Red is called **Due very soon** so that orange and red differ in words, not only in colour.
- **Limits, accepted:** a projected date is an estimate, and a vehicle used in bursts (a trailer, a summer car) may see it move. A requirement set up without "last done before" can warn too early or too late until its first job is logged.

### 083. Due messages: from Due soon (a household choice), one per cycle plus one for Overdue, snoozed per person by time or a meter; the fleet strip and Due & squawks
*Decided: 2026-11-16 · Phase plan: phaseplan-5.md milestone 3 · Sketch: `docs/ui-sketches/p5m3-messages-options.svg` (1A, 2A, 3A, 4A) · Builds on #040, #050, #080, #082*

- **Decision:**
  - **Due messages** are worked out from the records, like every other message (#050), so the desktop makes them offline from its own copy. They start at **Due soon** by default. The Admin can make that **Coming up** or **Due very soon** on the Household tab, beside the due warnings. Overdue always sends one.
  - **One message per cycle, and one for Overdue:** an item's message lasts from its last sign-off (or its document) to its next, showing the step it's at now. Going **⚠ Overdue** replaces it with a message of its own, so it comes back unread even if the first was dismissed or snoozed. Signing it off starts a new cycle.
  - **Who:** anyone with a role on the vehicle, as for its Maintenance tab. Coming up is **Info**; Due soon, Due very soon, and Overdue are **Warnings**, without the banner, which stays for server problems.
  - **Snooze is per person**, kept on their read and dismissed mark: a time, a value on the item's counting-up meter, or both, whichever comes first ("1 week or 500 mi"). A **Snooze ▾** menu offers 1 day, 1 week, 1 month, a meter amount fitted to the item (500 mi, 10 h), the two together, and **Custom…**. Items with only dates offer time only. Messages has a **Snoozed** filter with **Wake now**.
  - **The Garage's fleet strip:** four tiles, **⚠ Overdue**, **Due soon** (Due soon and Due very soon), **Open squawks**, and, on the desktop app, **Synced**. Each opens **Due & squawks**.
  - **Due & squawks**, the sidebar's screen, is built now: every due item the person can see across their vehicles, most urgent first, then the open squawks, with filters matching the strip.
- **Why:** the human, 2026-11-16, choosing the recommended options throughout. A separate Overdue message is what makes "Overdue breaks through" work without a snooze that watches steps.
- **Limits, accepted:** a snooze lives on one person's mark, so it doesn't hide the message from anyone else. Moving from Due soon to Due very soon doesn't make the message unread again. Snooze by meter needs a counting-up meter; Oil life items snooze by time, or by the odometer if a rule uses it.

### 084. Specs: typed amounts kept as entered, linked from requirements, pre-filling a job's parts; household templates on their own screen; "Log this service" on a bundle
*Decided: 2026-11-17 · Phase plan: phaseplan-5.md milestone 4 · Sketch: `docs/ui-sketches/p5m4-specs-options.svg` (1A, 2A, 3A, 4B, 5A) · Builds on #031, #032, #080*

- **Decision:**
  - **A spec** (a vehicle's own list, #080) has a name, an optional **amount in a unit of its own kind**, a detail ("5W-30 full synthetic"), a part number, and a note. The kinds: **volume** (qt, L, US and imperial gal, fl oz), **torque** (ft-lb, in-lb, N·m), **pressure** (psi, kPa, bar), and **length** (in, mm). A spec can also be just a name and a part number.
  - **Shown as entered, with the other system beside it:** "5.5 qt (5.2 L)", "150 ft-lb (203 N·m)". The manual's number stays exact.
  - **Requirements tick the specs their job uses.** A task added for the requirement gets a **part** for each volume spec and each spec with a part number but no amount (the quantity is the amount, the unit in its text: "Engine oil 5W-30 (qt)", 5.5). Torque, pressure, and length specs show on the task as **reminders**.
  - **"Update the spec too?"** Saving a job whose pre-filled part differs from its spec (part number or quantity) asks once, in a short dialog, each change ticked. The job always records what was used.
  - **Templates** (#031): a Maintainer saves a vehicle's requirements, bundles, and specs as a named household template, and applies one to a vehicle they maintain. Applying **copies**; meters are matched by name and kind, as Copy schedule does. They live on a **Templates** screen under Manage; the Admin can rename or delete them.
  - **Log this service:** each bundle card on the Schedule starts a maintenance job with a task for each of its requirements, parts pre-filled. Signing off a bundle in one event, each clock reset, already works (Phase 2).
- **Why:** the human, 2026-11-17: typed values with units over free text, all four kinds; the recommended layouts except templates on a screen of their own.
- **Limits, accepted:** a spec's amount converts for show only; it isn't checked against what a job used. A template's meter rules need meters of the same name and kind on the vehicle; any that don't match are left out and listed, as with Copy schedule.

### 085. Fuel economy: stretches from full fill to full fill, averages as distance over fuel, three bands per condition, and a line chart with gaps
*Decided: 2026-11-17 · Phase plan: phaseplan-5.md milestone 5 · Sketch: `docs/ui-sketches/p5m5-fuel-options.svg` (1A, 2A, 3A, 4A, 5A) · Builds on #033, #080*

- **Decision:**
  - **A stretch** runs from one full fill to the next on the vehicle's fuel odometer (its first distance meter that fuel-ups require). Its figure is that distance over all the fuel bought after the first fill, up to and including the last: partial fills add in and have no figure of their own (#080).
  - **Dropped:** a stretch with a **Missed previous fill-up** in it, or a missing reading, counts in no figure, and the chart shows a gap.
  - **Averages:** the last 5 stretches, the last 12 months, and all time, each as total distance over total fuel (never an average of figures). In each person's economy unit.
  - **Breakdowns:** a stretch's highway, towing, and hauling shares are its fills' shares weighted by fuel. Highway: mostly city (30% or less), mixed, mostly highway (70% or more). Towing and hauling: none, some (under 50%), mostly (50% or more). By towed vehicle: a stretch counts for a vehicle if any of its fills names it; "Not towing" is the stretches that name none.
  - **The car's own figure** (#033) shows beside the app's for the stretch it ends.
  - **The screens:** the Fuel tab starts with three tiles (last 5, 12 months, all time), then a line chart (a dot per stretch, gaps for dropped ones, the average as a hairline, details on hover or tap, and a table view), then the breakdowns as small bars from zero. Each fuel-up in the list says how it counted. **Filled full** and **Missed previous fill-up** get an **ⓘ** on the form. The Overview's Fuel panel shows the latest stretch, the last-5 average, and the last fill-up.
- **Why:** the human, 2026-11-17, choosing the recommended options throughout. Totals over totals keep a short stretch from weighing as much as a long one.
- **Limits, accepted:** one wrong reading or volume makes one wrong stretch, which shows plainly in the chart and the list; nothing is hidden as an outlier. A partial fill before the first full one counts in nothing.

### 086. Readiness: usages per vehicle, each standing alone; requirements tick the usages they're needed for; documents by type, missing ones blocking; High issues block every usage
*Decided: 2026-11-18 · Phase plan: phaseplan-5.md milestone 6 · Sketch: `docs/ui-sketches/p5m6-readiness-options.svg` (1A, 2A, 3A, 4A) · Builds on #051, #063, #080 · Replaces #080's "operation types in the profiles"*

- **Decision:**
  - **Usages per vehicle** ("ready for what?", #051's operation types): every vehicle has a **default usage** named for its kind (**Drivable** for a car, truck, or motorcycle; **Towable** for a trailer; **Usable** for a generator or other equipment; aircraft later **Airworthy**). Admins and Maintainers add more per vehicle (e.g. Local, Highway, Towing; for aircraft later VFR, IFR, oceanic, ETOPS). **Each usage stands alone:** it lists exactly what it needs, and an item needed for several is ticked for each.
  - **One "needed for" idea:** a requirement ticks the usages it's needed for (no separate "safety-related" flag). A new requirement starts with the default usage ticked. **Every existing requirement counts for its vehicle's default usage.** A requirement can also be needed for **none** (unticked everywhere: it then doesn't count for readiness), which is told apart from never having chosen.
  - **Documents by type:** each usage lists the document types it needs. The default usage starts with the profile's **registration and insurance** (cars, trucks, motorcycles, trailers; title never expires, so it isn't listed; generators and equipment need none). Existing vehicles get the same.
  - **Readiness for a usage:** **✗ not ready** if a requirement ticked for it is overdue, a document type it needs is expired **or not on file** ("Insurance: none on file"), or there's an open or deferred **High** issue (#063; High blocks every usage). **! a warning** if something is due soon. **✓ ready** otherwise. Every item shows its reason and a link. **Advisory:** it sums up the records and certifies nothing.
  - **Copying:** Copy schedule and templates keep a requirement's usages, matched by name and added to the vehicle if it lacks them.
  - **Signing off and deferring an issue** needs the Maintainer role on the vehicle (or higher), checked directly.
  - **The screens:** the Overview's **Ready to use?** with usage chips and every item (1A); a worded chip on each Garage card for the default usage (2A); a **Usages** section in Maintenance → Set up (3A); **Needed for** ticks in the requirement dialog (4A).
- **Why:** the human, 2026-11-18: usages are the vehicle's, made by Admins and Maintainers, and lay the groundwork for aviation's VFR, IFR, oceanic, and ETOPS; each stands alone (they may overlap by ticking); all existing schedules count for the default usage; a needed document that isn't on file blocks, since the profile expects it.
- **Limits, accepted:** every existing requirement counting for the default usage may make vehicles "not ready" for something minor that's overdue (a tire rotation) until a Maintainer unticks it. Readiness is computed from the records, so a wrong or missing record gives a wrong answer, plainly shown with its reason.

### 087. Formulas: our own small language with units checked by dimension; calculated fields per event, with history; derived meters at every input reading
*Decided: 2026-11-18 · Phase plan: phaseplan-5.md milestone 7 · Sketch: `docs/ui-sketches/p5m7-formulas-options.svg` (1 combined, 2A, 3B, 4A, 5A) · Builds on #057, #080 · Refines #057's calculated fields*

- **Decision:**
  - **The language is our own,** in `domain`: numbers with units, `+ − × ÷`, parentheses, values by stable key, and the functions `mean`, `median`, `geometric_mean`, `harmonic_mean`, `min`, `max`, `sum`, `count`, `stddev`, `round`, and `abs`. **Meters get stable keys** too, from their names. Formulas are kept as typed and worked out when shown, never stored as values.
  - **Units are checked by dimension** (distance, volume, time, money, or none): `+` and `−` need the same one, `×` and `÷` combine them, and the result must match what the field shows (e.g. money per distance). Anything else is refused when saved, with the reason in words.
  - **Calculated fields** use their event's own values (fields, readings, a fuel-up's volume and cost) and **since the last event of its kind** (`distance-since-last(odometer)`, `time-since-last`). The functions also work **over past events** with an **Over**: cumulative, or the last X events, days, weeks, months, mi/km, or hours on a named meter.
  - **Derived meters** are worked out from the vehicle's typed meters **at every reading of one of their inputs**, from each input's latest reading, and work in interval rules like any meter. They can't be reset or typed.
  - **The screens:** a typed formula box with **Functions ▾** and **Values ▾** menus and an **Over** picker, checked as you type, with a preview (1, the two options combined); ƒ rows on the log form (live) and the event's page (2A); **+ Derived meter** with its own dialog (3B); derived meters beside typed ones (4A); **ⓘ How to write one** beside every formula box, a short popup with **Full guide →** to `docs/help/formulas.md` (5A). A stylized **ƒ badge** marks every worked-out value.
- **Why:** the human, 2026-11-18: a small language of our own (no extra syntax or dependency, errors in our words, works offline), with common statistics, including over a field's history; typing with menus to help rather than menus alone; help that's short at hand, with a fuller guide (in the app later, idea 22).
- **Limits, accepted:** formulas are per vehicle and aren't copied with a schedule or template yet. A derived meter's inputs can't be resettable or derived themselves. The full guide is on GitHub, in English, until idea 22.


### 088. SQLCipher's sources come from `sqlcipher-src`, whose SQLite and libtomcrypt licenses are allowed for it alone
*Decided: 2026-11-19 · Phase plan: phaseplan-5.md, the `v0.5.0` release plan (R.a) · Builds on #079 · Closes GitHub issue #41's blocker*

- **Decision:** the desktop app's SQLCipher build moves to `libsqlite3-sys` 0.40 (with sqlx 0.9.1), which fixes RUSTSEC-2026-0459. From 0.39, `libsqlite3-sys` takes SQLCipher's C sources from a separate crate, **`sqlcipher-src`** (MIT), which declares the licenses of what it carries: SQLCipher (BSD-3-Clause), SQLite (public domain, `blessing`), and libtomcrypt (public domain or `WTFPL`). `deny.toml` allows `blessing` and `WTFPL` **for `sqlcipher-src` only** (a `[[licenses.exceptions]]` entry); every other crate still needs the allow list. The advisory's ignore is removed. The third-party notices read SQLCipher's license from `sqlcipher-src`.
- **Why:** the human, 2026-11-19. These are the same SQLite sources the app already shipped (before, inside `libsqlite3-sys`, declared MIT). libtomcrypt is only compiled for targets without a system crypto library; `libsqlite3-sys` 0.40 never compiles it for ours (macOS uses CommonCrypto, Windows and Linux OpenSSL).
- **Limits, accepted:** a new crate in the desktop's build, published by one person outside the rusqlite project, though it's what `libsqlite3-sys`'s own SQLCipher feature uses. It's a build dependency, so `cargo-about` doesn't list it among the Rust crates; its SQLCipher license is in the notices' own section.

### 089. Phase 6: labor rates per household and shop, signed desktop packages, a JSON archive and CSV, four reports, standalone mode with daily snapshots, and optional email
*Decided: 2026-11-20 · Phase plan: phaseplan-6.md · Plan §10 Phase 6 open questions · Builds on #041, #071, #072*

- **Decision:**
  - **Labor rates:** one rate for the household (Maintainers and Admins set it), which a **shop** (the "done by" performer, e.g. a dealer) can override with its own. Typed labor time fills in the cost, which can still be changed. A job keeps the cost it was saved with, so a later rate change never touches old jobs.
  - **Desktop signing:** desktop packages are published from Phase 6's release, and **signed on macOS and Windows**: macOS through Apple's developer program (notarized), Windows once its code-signing certificate is bought; until then the Windows package ships unsigned. Linux is unsigned.
  - **Import and export:** **one versioned JSON format** (idea 4) for full backups and per-vehicle exports, which can be imported back; **CSV** exports of lists (fuel-ups, jobs, costs) for spreadsheets, export only.
  - **Reports:** cost per vehicle per year, cost per mile, fuel trends, and a printable service history.
  - **Standalone mode** stays in Phase 6. Its backups: a snapshot **each day the app is used and before each update**, keeping 7, in the app's data folder, and **Export backup…** copies one to any folder.
  - **Placed in Phase 6** at the same time: ideas 13 (optional email and password reset, with sub-plan 03 once confirmed), 15, 16, 21, 22, and 23, and issues #24, #26, #27, and #44.
- **Why:** the human, 2026-11-20, as recommended, except signing: **both platforms**, not accepting the warnings. The human has an Apple developer account; the Windows certificate comes later.
- **Limits, accepted:** the yearly cost of both signing programs; until the Windows certificate is bought, SmartScreen warns on Windows.


### 090. Pinned vehicles per person, chained intervals from zero or the in-service date, a catalogue of fields copied onto the vehicle, and household vehicle types built on a kind
*Decided: 2026-11-24 · Phase plan: phaseplan-6.md milestone 3 · Sketch: `docs/ui-sketches/p6m3-vehicles-schedules-options.svg` (1A, 5A) · Builds on #030, #056, #084, #086 · Closes ideas 15, 16, 21, 23*

- **Decision:**
  - **Pinned vehicles** (idea 15) are **each person's own**, kept with their Garage order. Pinned ones come first **in their own group** whatever the sort, and among themselves follow it. A pinned card shows 📌 before its name; **Pin / Unpin** is in the card's ⋯ menu and in Arrange mode (1A). It works offline, as the Garage order does.
  - **Chained intervals** (idea 21): an every-N meter or calendar rule can have a **different first interval** ("First at 100,000 mi, then every 50,000 mi"; "First at 3 years, then every 2 years"). The first counts from the **meter's zero** for a meter rule, and for a calendar rule from the vehicle's **In service since** date: a new, optional, possibly estimated date on the vehicle (built or first registered; a used vehicle's is backdated), else its Acquired date, else the day the requirement was added. Once the requirement is done, or **last done before these records** is typed, only the repeating part counts.
  - **The catalogue** (idea 16): ready-made fields and sets, offered from **+ Add field → From the catalogue**, are **copied** onto the vehicle (key, type, unit, label), then edited like any field. Fields it already has are greyed out; a set added again gets " B" on its labels and keys. The first sets: **Trip computer**, **Trip computer (hybrid)**, **Engine and idle**, and **Tires**, which asks for the **number of axles and the tires on each** (2, or 4 for duals) and adds a pressure and a tread depth for each tire.
  - **Vehicle types** (idea 23): an Admin makes household **types built on one of the app's kinds** (e.g. "Track car" on a car): a name and icon, the documents its default usage needs, the meters and fields it starts with (its kind's, turned off or added to, from the catalogue too), and **optionally a template** (#084) copied on. It keeps its kind's rules (fuel economy, towing, what High means). **Only vehicles added afterwards** start that way; existing ones stay as they are, and each vehicle's usages still change one vehicle at a time (#086). Adding a vehicle offers the kinds, then the household's types, in **one list** (5A); a vehicle of a type shows the type's name and icon.
- **Why:** the human, 2026-11-24, choosing the recommended options, with two additions: a used vehicle's start can be backdated to an estimated build date (tested by hand), and the Tires set is laid out by axle.
- **Limits, accepted:** a type's later changes never reach the vehicles already made from it. A used vehicle bought past a first interval shows it overdue until its In service since date or "last done before" is entered.

### 091. Custom roles as permission sets, names changed by the Admin (or by each person when allowed), email set only in .env, and the rate limits as proposed
*Decided: 2026-11-27 · Phase plan: phaseplan-6.md milestone 4 · Sketch: `docs/ui-sketches/p6m4-people-security-options.svg` · Sub-plans: 05 (new), 03 (confirmed), 04 · Builds on #019, #045, #046, #047, #069, #071, #072 · Closes idea 13; issues #27, #44, and #29's code items once built*

- **Decision:**
  - **Custom roles** (#27; sub-plan 05) are **permission sets**: a name and ticked vehicle permissions, each at the Driver or Maintainer level, granted on all vehicles, a group, or one vehicle like the built-in roles. The mode picker stays **Driver / Maintainer / Admin**; in a mode, a custom role gives its ticked permissions at or below it. The built-in Viewer, Driver, and Maintainer stay fixed, and **Admin always has every permission**. Made by the Admin in Admin mode, server only; synced so the desktop checks them offline (API version 4).
  - **Names** (#44): the household's Admin changes anyone's **display name and username**; a household setting, **off by default**, lets each person change their own on Settings → You. Usernames stay unique; a new one works from the next sign-in; sessions, paired desktops, and records keep pointing at the person.
  - **Email** (idea 13; sub-plan 03, now confirmed): optional; SMTP set **only in `.env`**, the password **in a file** (`VEHICLEMANAGER_SMTP_PASSWORD_FILE`), never in the database; links to **one base URL** (`VEHICLEMANAGER_BASE_URL`); **Send test email**; **reset by email** (same answer for everyone, 30 minutes, single use, stored hashed); the Admin's **"Create your new password" link** for a new person; an optional, unique email address per person. Sent with `lettre`.
  - **Admin mode** (sub-plan 04 §4.2): each Admin chooses the password (the default) or a PIN.
  - **Limits** (sub-plan 04 §5.1, as proposed): per client 300 requests a minute with bursts of 100; sign-in, reset, and PIN 10 a minute per client; wrong sign-ins lock 15 minutes after 5, then doubling up to a day, **kept in the database**; one fixed log line per failure for fail2ban or CrowdSec; `docs/deploying-internet.md` for running on the internet.
- **Why:** the human, 2026-11-27, choosing the recommended options. An SMTP password typed into the app would sit unencrypted in the database and every backup until Phase 7, so the human wants a setup screen only after the server's database is encrypted (idea 24).
- **Limits, accepted:** a custom role can't hold Admin-only actions or household-wide powers beyond shops and rates; changing email settings means editing `.env` and restarting; an email link works only where the base URL is reachable (on Tailscale, by default).

### 092. Reports on the Reports screen: running costs per year and per mile, fuel trends, a service history printed through the browser, and better charts
*Decided: 2026-11-28 · Phase plan: phaseplan-6.md milestone 5 · Sketch: `docs/ui-sketches/p6m5-reports-options.svg` · Builds on #089*

- **Decision:**
  - **Where:** the **Reports** screen (main menu) holds the reports; the vehicle tabs stay as they are. It opens on **Household costs**: each vehicle's running costs in a year, as a **table** (fuel, maintenance and repairs, send-outs, total, distance, per mile), with a **Chart** toggle showing a stacked bar per vehicle. A vehicle's own reports: **Costs** (stacked columns by year, Ownership, a table by year), **Fuel trends**, and **Service history**.
  - **Running costs** are fuel, maintenance and repairs, and send-outs' returns. Purchase and sale prices are shown apart, as Ownership. **Another currency is totalled on its own line, never converted.** Per mile uses the main odometer's readings (per hour for an hour meter); without two readings in a year, it shows —.
  - **Fuel trends:** the price per gallon (or litre) for each fill and spend by month, as **two charts, never one with two scales**, with economy by year.
  - **The service history is printed through the browser:** a print-styled page and a Print button; the print dialog prints it or saves a PDF. Every job with its work, parts, who did it, and its cost, each of which can be left out.
  - **Better charts:** the app's charts share one set of pieces (axes with units, gridlines, labels, tooltips, a table view); the Fuel tab's economy chart and band bars are redrawn with them.
- **Why:** the human, 2026-11-28, choosing the recommended options; "I like both" for the household table and bars, so the bars are a toggle. The human asked for better charts (axes and data labels) at the same time.
- **Limits, accepted:** no currency conversion; a browser-made PDF looks a little different in each browser; distance per year is only as good as the readings logged.

### 093. One archive format in a .zip for vehicle files and household backups, a vehicle already there imported only as a copy, people linked or made empty, restoring onto a fresh server or over one in use behind a downloaded backup and two typed sentences, and CSV from the vehicle's page
*Decided: 2026-12-10 · Phase plan: phaseplan-6.md milestone 6 · Sketch: `docs/ui-sketches/p6m6-import-export-options.svg` · Builds on #065, #078, #089, #091 · Closes idea 4*

- **Decision:**
  - **One format** (idea 4): a `.zip` with `manifest.json` (format, version, kind, when, the app's version, where from, the options, files left out, the SHA-256 of `data.json`), `data.json` (the records as the app's own types, documented in `docs/archive-format.md`), and `files/<sha256>.<ext>`. A **vehicle file** and a **household backup** share it. Versioned on its own, apart from the schema and the API: a newer version is refused, an older one upcast. Never in a file: passwords, PINs, sessions, device keys, sign-in lockouts, email links. A vehicle file leaves out originals and exact coordinates unless ticked, and never holds email addresses.
  - **Importing a vehicle** (the household Admin, in Admin mode): records keep their IDs, so a vehicle already there, or the same file twice, is refused; **Import as a copy** gives everything new IDs. A step of its own, **People**, lets the importer link each person in the file to an existing account or make a **new empty account** (signed out, no password, no roles). Written all or nothing, each record checked as its command checks it.
  - **Restoring a backup:** onto a **fresh server** while setting it up (the setup code, as Rebuild, #078), or **over a server in use**: the household Admin in Admin mode only; a backup of what's there is made and **must be downloaded** first; then two typed sentences, "I am about to overwrite everything in this database." and "Yes, I want to delete all of the data and write new data." The server gets a new database ID, so desktops see "the server changed"; people already there keep their passwords.
  - **Exporting a vehicle** needs a new **export-vehicle** permission at the Maintainer level: the built-in Maintainer and Admin have it, and a custom role can tick it (#091).
  - **Where:** Manage → **Backup and import** (backup, import, restore); **⬇ Export ▾** on the vehicle's page for the vehicle file and CSV: fuel-ups, jobs (a row per task), and costs by year. CSV is export only.
- **Why:** the human, 2026-12-10, choosing the recommended options except: replacing a server in use is allowed (with a downloaded backup and more explicit typed acknowledgement than one word), people in a file become accounts (linked or new and empty) rather than a placeholder, exporting is a permission Maintainers have too, and CSV sits in one Export menu rather than on each report.
- **Limits, accepted:** files are unencrypted until Phase 7 (#31); a backup can be large (streamed, up to 10 GB on import); replacing a server signs everyone out and costs every desktop a "server changed" choice; importing from other apps waits (the format makes it possible).

### 094. Standalone mode runs the server program beside the desktop app on 127.0.0.1, Export backup… saves the household .zip, and moving to a server restores it there
*Decided: 2026-12-14 · Phase plan: phaseplan-6.md milestone 7 · Sketch: `docs/ui-sketches/p6m7-standalone-options.svg` (1A, 3A, 5A) · Builds on #028, #078, #093 · **Amends #089** (Export backup…) · Refines plan §Hosting options (Standalone mode)*

- **Decision:**
  - **How it runs:** the desktop app starts **the same server program the Docker image runs**, listening on **127.0.0.1 only**, with its data in `<data folder>/standalone/`, and connects to it like any server (its copy, its PIN). Every screen works, Admin ones included. The app gives it its setup code and stops it on quit; one person, the household Admin, set up with a name, username, and password.
  - **Snapshots:** each day the app is used and before each update, the newest 7, in that folder (#089, unchanged). **No email** (sub-plan 03).
  - **Export backup…** saves **milestone 6's household `.zip`** (records and photos) to a folder the person chooses, **in place of a snapshot copy** (#089 said a snapshot). A message reminds after 30 days without one.
  - **Moving to a server:** **Move to a server…** takes a newly set-up server's address and setup code, sends a backup made here, and restores it there (#093's restore at setup); then the app switches to it. This computer's records stay until removed. A server already in use takes vehicles one at a time, as vehicle files.
  - **Where (1A, 3A):** "This computer only" in the sign-in card's SERVER list; Export backup… and Move to a server… in the account menu, beside Lock now.
- **Why:** the human, 2026-12-14, choosing the recommended options. Running the server program keeps every screen working with no second write path; plan §Hosting's "the same app with sync turned off" would have needed every server-side change made locally too. A `.zip` holds the photos and restores onto any server, which a snapshot does neither of.
- **Limits, accepted:** two programs in the desktop package (milestone 10) and two databases on the computer; the local server's database is unencrypted until Phase 7 (#31), as the NAS's is; a port on 127.0.0.1 other programs on the computer can reach, guarded by sign-in; switching between this computer and a server means reopening the app.

### 095. Past fuel-ups imported from CSV or Excel on the vehicle's Fuel tab: columns matched from their headings, places matched offline by name, the good rows imported and the rest fixable by hand or downloaded
*Decided: 2026-12-15 · Phase plan: phaseplan-6.md milestone 8 · Sketch: `docs/ui-sketches/p6m8-fuel-import-options.svg` (1A, 3A) · Builds on #030, #033, #038, #059, #093 · Issue #73*

- **Decision:**
  - **Files:** CSV (comma, semicolon, or tab; with or without a byte-order mark) and Excel `.xlsx` (read with `calamine`, on the server only). Numbers files are saved as CSV or `.xlsx` first.
  - **Columns** are matched from their headings each time (the app's own Fuel-ups CSV, then common names), and each can be changed: to any of a fuel-up's built-in values, another meter, a custom field, or not imported, with its unit. **Nothing is saved** between imports.
  - **Places** come from the file, matched **offline** against the place data: city, state, and country columns, one "City, ST" column (state codes such as `MA` included), or latitude and longitude. Rows with no match take one place chosen for them. The place data gains the states' codes and an index of city names.
  - **Rows:** each becomes a **finalized** fuel-up marked as **imported**, logged by the person importing, and passes the same checks as one typed in. The good rows go in together; each other row is listed with why, can be **fixed by hand** in the check and checked again, and the rest download as a CSV with a "Why not imported" column. A row matching a fuel-up already there (the same day and odometer) is "already here", so the same file twice adds nothing.
  - **Where and who (1A):** **⬆ Import fuel-ups…** on the vehicle's Fuel tab, for a Maintainer's role on the vehicle in Maintainer mode or above. Online only.
  - **The check (3A):** how many are ready and their dates, then only the rows that won't go in.
- **Why:** the human, 2026-12-15, choosing the recommended options, but with Excel files as well as CSV, and asking that failed rows be fixable by hand in the check. Matching from headings needs nothing stored and catches the app's own files exactly; offline matching keeps place lookup as private as the rest (#038).
- **Limits, accepted:** two towns of one name in one state are told apart by population only (the check shows each place found); a file whose dates could be read either way asks which order; 20,000 rows and 20 MB at most per file; reported economy, towed vehicles, and photos aren't imported; only fuel-ups for now (readings, jobs, and costs later, if asked).

### 096. Help pages in the app: Markdown per topic and language, built in and shown by our own renderer; Help in the sidebar beside its topics; ⓘ popovers linking to their page
*Decided: 2026-12-16 · Phase plan: phaseplan-6.md milestone 9 · Sketch: `docs/ui-sketches/p6m9-help-options.svg` (1A, 2B, 3) · Builds on #085, #089 · Idea 22*

- **Decision:**
  - **Written in Markdown,** one file per topic and language (`crates/domain/locales/<language>/help/<topic>.md`), **built into the app**, so help works offline on the desktop and in the web app alike, and is translated by folder as `app.ftl` is. A language without a page shows the English one.
  - **Shown by a small renderer of our own** (headings, paragraphs, lists, bold, code, links between pages and to the web): no new dependency, and nothing in a page is ever treated as HTML.
  - **Topics:** formulas (moved in from `docs/help/formulas.md`), fuel economy, due soon and warnings, roles and modes, and importing and backups.
  - **The Help screen (1A):** **Help** in the sidebar, for everyone; the topics in a column with the page beside them, as Settings is laid out; on a narrow window, a list, and each page on its own with **← Help**.
  - **ⓘ (2B):** a **popover** beside the ⓘ with a short summary (a message, translated), closing on a click outside, and **More in Help →**, which opens the page in a panel over the screen, so nothing typed is lost. Filled full's and Missed's ⓘ (#085's note under the row) become popovers too.
  - **Where the ⓘs go (3):** the formula boxes (**ⓘ How to write one**, whose full guide now opens in the app, not on GitHub); Filled full, Missed, and the Fuel tab's economy; Due & squawks and the interval editor; the mode menu, Roles, and a person's role in Users; Backup and import's sections, **⬆ Import fuel-ups…**, and **Export backup…**.
  - **Also in the milestone:** an import's dates that read the same in every date order (an `.xlsx`'s) count as found, rather than asking (found in milestone 8's test plan).
- **Why:** the human, 2026-12-16, choosing the recommended options except for the ⓘ, where a popover beside it was preferred to a note under the row. Markdown suits long pages better than one message per paragraph, and needs no translation system of its own; built in, it never needs the network; a renderer of our own covers the few constructs the pages use without a dependency, and refusing HTML keeps pages from carrying markup. Turned down: help as Fluent messages (awkward for long pages), `pulldown-cmark` (a dependency for more Markdown than is needed), and pages reached only from the ⓘs.

### 097. Desktop packages: a .dmg for Apple Silicon, signed and notarized; an NSIS setup for Windows, unsigned for now; .deb and .rpm for Linux; each with the server program and the place data; built by hand from dev or by the release
*Decided: 2026-12-17 · Phase plan: phaseplan-6.md milestone 10 · Plan: §8 CI/CD (Release), §Linux desktop packaging · Builds on #016, #079, #089, #094*

- **Decision:**
  - **Formats:** macOS a **`.dmg`** for **Apple Silicon** only; Windows an **NSIS setup `.exe`** (installs per user, no admin rights); Linux **`.deb` and `.rpm`**, as the plan's Linux packaging section says (built on Ubuntu 22.04, and smoke-tested by installing and launching each on a current distribution). No AppImage.
  - **Inside each package:** the desktop app, **the server program** for standalone mode (#094) beside its executable, and **the place data** (the `.gpkg` the server image carries), so standalone finds towns and matches an import's places offline.
  - **Signing (#089):** macOS signed with a Developer ID certificate and **notarized with an App Store Connect API key**; Windows unsigned until its certificate is bought; Linux unsigned.
  - **Secrets** in a GitHub **`release` environment**: only its jobs can read them, and each run waits for the human's approval.
  - **Built by hand from `dev`** (a **Desktop packages** workflow, its packages kept as the run's artifacts) to try them before a release; the **Release** workflow calls the same workflow and attaches the packages, with a SHA-256 checksum file, to the GitHub Release.
  - **The program is named `vehiclemanager`** (added 2026-12-17, while building 10c): `dx` 0.7.10 names the installed program, the Linux package, and the Windows product after the Cargo binary, which was `app`. It matches the app ID and the data folder (#016); the server program beside it is `vehiclemanager-server`, and the Linux menu entry says "Vehicle Manager".
  - **The `.rpm` is built on Fedora 45** (added 2026-12-18, while fixing 10c's smoke test): the `.deb` is still built on Ubuntu 22.04, but an `.rpm` built there needs libxdo 3, which Fedora 45 replaced with libxdo 4 (the Dioxus desktop library needs it, with no compatibility package). Built on the oldest Fedora with libxdo 4, it runs there and on newer releases; Fedora 44 (supported until about mid-2027) is left out. The human chose this over supporting only Fedora 44, or dropping the `.rpm`.
- **Why:** the human, 2026-12-17, choosing the recommended options. For Linux the human first chose AppImage and `.deb`, then, shown the plan's section on AppImage's WebKitGTK problem, kept the plan's `.deb` and `.rpm`. An API key is revocable on its own and isn't the human's Apple ID; the environment keeps the signing secrets away from other workflows.
- **Limits, accepted:** no Intel Mac package; packages grow by the place data (about 30 to 40 MB compressed); SmartScreen warns on Windows until it's signed; `dx` 0.7.10's bundler has known gaps (an extra program on Windows needs `.exe` in its name, issue #5578; folders can't be resources, so the place data goes in as one file), worked around in the build.

### 098. Integers in the domain too; `uom` only for conversions, which live in `domain`
*Decided: 2027-01-01 · Plan: §4 Units of measure, Storing quantities · Amends #007*

- **Decision:**
  - **Quantities are whole numbers** in a fixed unit (meters, seconds, milliliters) in the database, in the domain types, and in sync payloads. Only formula calculations use `f64`.
  - **Unit conversion and rounding happen only in `domain`:** `domain::quantity` and `domain::spec`, through `uom`, and `domain::formula::units`, with its own factors. `storage` maps rows to domain types and converts no units.
- **Why:** the human, 2027-01-01, choosing to match the code, which was already built this way, over moving it to #007's `uom` domain types. The reasons for integers in #007 still hold.
- **Not there yet:** `report::cost_per` (in `domain`) and the nearby-place distance in `app`'s `ui/location.rs` have conversion factors of their own.

### 099. `AGENTS.md` holds only this project's rules; the human's global rules cover the rest, with two deliberate differences
*Decided: 2027-01-01 · Plan: §8 Agent instructions · Refines #015*

- **Decision:**
  - **Rules every project shares** live in the human's global agent rules, and aren't repeated in `AGENTS.md`, which wins where they conflict. `CLAUDE.md` imports `AGENTS.md`.
  - **Checks run without `--all-features`** (the global Rust rule uses it). The server, desktop, and web builds are checked with their own commands instead, listed in `AGENTS.md` §9.
  - **Setup and recovery codes are logged,** to the server's console only (the global rule: never a password, PIN, token, or key). This is as #028 and #047 decided; nothing changes.
- **Why:** each rule is written in one place, and the human is the only developer, on computers that all have the global rules. `--all-features` would combine the web, desktop, mobile, and server builds, which are meant to be separate. A person needs the codes to get in, and they never reach the log files or the in-app viewer.
- **Limit, accepted:** anyone else working on the project, and cloud agents, wouldn't have the global rules; if that changes, `AGENTS.md` needs them back.
