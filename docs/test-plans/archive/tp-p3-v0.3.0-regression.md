# Regression checklist: `v0.3.0`

*The `v0.3.0` release plan (`docs/phase_plans/phaseplan-3.md`), question 3 · plan §9 "Before a release, the relevant plans are re-run as a manual regression checklist" · decisions #062, #070, #079*

A short pass on the **test server** with the **`:dev`** image, **after the release PR (`chore: release v0.3.0`) has merged into `dev`** and before the PR from `dev` into `main`. **Part A** is `v0.2.0`'s web pass, shortened. **Part B** is Phase 3's exit criteria, on the desktop app built from `dev`. It doesn't re-run the milestone plans; it checks that each milestone's main path still works together. A failure is fixed on `dev`, and the pass is run again, before anything reaches `main`.

## Setup

- **The image:** the "Dev image" run for the release PR's merge finished successfully (Actions).
- **On the NAS over SSH,** in the test server's folder (`/volume1/docker/vehicle_manager_test`): `.env` has `VEHICLEMANAGER_IMAGE_TAG=dev` and `VEHICLEMANAGER_TEST_MINUTES=` empty.
- **The desktop app, bundled from `dev`** (the way the household will run it):

  ```sh
  git switch dev
  git pull
  cd crates/app
  dx bundle --platform desktop --package-types app
  ```

  Open the `.app` from `target/dx/app/bundle/macos/` (right-click → **Open** the first time). Sign in to the **test server** as `admin` (choose a PIN if asked).
- **People:** `admin` (the household's Admin), Sam (Driver), and `vera` (Viewer).
- **Devices:** the Mac (the desktop app, and a browser), and the phone's browser.
- **Offline** is **Tailscale off on the Mac**; the phone stays on Tailscale.
- **The main server is untouched** until the release is tagged.

## Checklist

### Part A: the web (`v0.2.0`'s pass)

| Done | # | Step | Expected result |
|---|---|---|---|
| [x] | 1 | **NAS:** `sudo docker compose pull && sudo docker compose up -d`, then `sudo docker logs --since 5m vehiclemanager-test 2>&1` | `database open` with `schema_now=21` (no migration: milestone 7's image already upgraded it), `database integrity check passed`, `scheduled jobs started`, no `ERROR` lines. The top bar has **TEST SERVER** and **no** TEST TIMERS tag. |
| [x] | 2 | **Mac browser**, Diagnostics | **About**: App `0.3.0`, and the place data's version. **Run checks** passes. |
| [x] | 3 | Diagnostics → About → **Licenses** → **Third-party notices** | A dialog with the notices, scrolling: "Vehicle Manager: third-party notices", then Lucide, pdf.js, SQLCipher, OpenSSL, and the Rust crates. **Close** closes it. |
| [x] | 4 | **Mac browser**: sign out, then sign in as `admin` with a wrong password, then the right one | "Wrong username or password."; then signed in, in **Driver** mode. |
| [x] | 5 | **Admin mode** → **Users** → Sam; then the **Garage** | Sam's page with his **Driver** role. The vehicles in their groups, with plates; **Sort** works. |
| [x] | 6 | **Phone**, Sam: **+** → **Fuel-up** for `Test truck` (odometer, fuel, price, **Use my location**) → **Save**; then its **+ Add** → **Take photo** → **Add 1** | Saved, with the town filled in; the photo's tile appears and opens full screen. |
| [x] | 7 | **Phone**, Sam: **+** → **Issue** on `Test truck`: `Regression rattle`, Low | Saved; it's on **Issues** as Open. |
| [x] | 8 | **Mac browser**, `admin`, **Maintainer mode**: `Test truck` → **+ Log** → **Repair**: a task, the odometer; **Sign off** `Regression rattle` with it; **Finish…** → **Finish and lock** | Finished; the issue is **Resolved**. |
| [x] | 9 | The repair's page → **Correct…** → change the task's labor, a reason → **Save** | A correction (a **Draft**, marked **Correction**); on the Timeline the original shows **Corrected**. |
| [x] | 10 | `Test truck` → **Maintenance** → **Set up** → **+ Recall or bulletin** → **+ A new one** (a title, a number) → **Save**; then **+ Add** → a PDF | Its view opens; the PDF's tile appears and opens in the viewer (pages, zoom). |
| [x] | 11 | **Documents**: **+ Document** → Insurance, with an expiry; then **Renew…** | The new one is **Current**, the old **Superseded**. |
| [x] | 12 | **+ Log** → **Sent out** (a shop, due back tomorrow) → **Save**; then **Record return** | **Out for service** and the banner; after the return, back to its status, no banner. |
| [x] | 13 | **Messages** | Read and dismiss one; the badge counts down. |
| [x] | 14 | **Phone**, Sam: `Test truck` → **Setup** and **Maintenance**; then as `vera` (Viewer) | Sam: "You can see this vehicle's setup…", **Schedule** and **Jobs** only. Vera: no **+**, no **+ Issue**; she can open the pages. |

### Part B: the desktop app (Phase 3's exit criteria)

| Done | # | Step | Expected result |
|---|---|---|---|
| [x] | 15 | **Desktop:** unlock with the PIN; Diagnostics | **About**: App `0.3.0`; Server `0.3.0` with its build. **Offline copy**: Up to date, its records and files. **Snapshots of this copy**: today's. |
| [x] | 16 | Diagnostics → About → **Licenses** → **Third-party notices** | The same notices as step 3, in the desktop app. |
| [x] | 17 | The desktop's Garage, `Test truck`'s Timeline | Part A's fuel-up (with its photo's thumbnail), issue, repair, and correction are all here. |
| [x] | 18 | **Offline logging** (exit criterion): **Tailscale off**; wait for **OFFLINE**. **+ Log** → **Fuel-up** for `Test truck` → **Save**, then **+ Add** a photo | Saved here, with **↑** on the photo's tile and **↑ 2 to send** at the top. |
| [x] | 19 | **Tailscale on**; wait a minute (or Diagnostics → Sync now). **Phone** (reload) | The tag and the **↑** go. On the phone: the fuel-up **with its photo**, which opens full size. |
| [x] | 20 | **Edits merge** (exit criterion): **Mac browser**, Maintainer mode: `Test truck` → **+ Log** → **Maintenance** with a task → **Save** as a draft. **Desktop:** Sync now; it's there | The draft on both. |
| [x] | 21 | **Desktop:** **Tailscale off**; open the draft, change its **notes** → **Save**. **Phone, signed in as `admin`** in Maintainer mode (the Mac's browser is offline too): change the same draft's **task title** → **Save**. Then **Tailscale on**, Sync now | Both changes stand, on the desktop and the web: the new notes and the new task title. |
| [x] | 22 | Same field: **Tailscale off**; **desktop:** change the draft's notes to `desktop`, **Save**. Then **phone** (`admin`): change them to `phone`, **Save**. **Tailscale on**, Sync now | Both show `phone` (the later edit wins). |
| [x] | 23 | **A refused change** (exit criterion): **Tailscale off**; **desktop:** log a **reading** on `Test truck` 10 miles above its latest. **Phone**, Sam: log a reading 50 miles above it. **Tailscale on**, Sync now | The desktop's reading is refused: **Messages** shows "Not saved: …" with why (lower than one logged meanwhile), "Made on this computer, …", and **Open** and **Discard**. Nothing is lost: **Open** shows it, to fix. Then **Discard** it. |
| [x] | 24 | **Lock:** Settings → You → This device → **Lock after** → **5 minutes**; leave the app idle 5 minutes; then 1 wrong PIN, then the right one. Set **Lock after** back | Locked; "Wrong PIN." once; then open as before. |
| [x] | 25 | **A lost laptop** (exit criterion): **Mac browser**, Admin mode → Users → `admin` → **Devices** → sign the Mac's desktop out. **Desktop:** wait a minute (or quit, start, unlock) | The sign-in card, with "The server no longer knows this computer. Its copy and 0 unsent changes are kept…" and **Delete this computer's copy**. Terminal: `head -c 15 ~/Library/Application\ Support/vehiclemanager/servers/*-test/vehiclemanager.sqlite; echo` prints gibberish, not `SQLite format 3`. |
| [x] | 26 | Sign in again on the desktop; choose a PIN | The same copy opens (no long download); Settings → Devices lists the Mac again. |
| [x] | 27 | **Loss detection** (exit criterion): **NAS:** `ls -lt data/snapshots/ \| head -3`; note the newest. **Mac browser:** log a reading on `Test truck`. **Desktop:** Sync now | The reading is on the desktop. |
| [x] | 28 | **NAS:** restore the noted snapshot (`docs/deploying-nas.md`, "Restoring a snapshot", in `vehicle_manager_test`, container `vehiclemanager-test`). **Desktop:** Sync now | **PROTECTED**: "the server went back in time". The desktop still has step 27's reading; nothing is pushed or pulled. |
| [x] | 29 | **Details** → **Use this server** | A snapshot first (Diagnostics → Snapshots: one more), then the copy downloads again and matches the server (step 27's reading goes, as the server lost it). No tag. |
| [x] | 30 | **Old and new apps** (exit criterion) | Covered by the server's tests (an app an API version behind syncs; two behind is told to update and keeps its outbox); nothing to do by hand. Tick it. |
| [x] | 31 | **The nightly jobs:** the next morning, `ls -l data/snapshots/` and `sudo docker logs --since 24h vehiclemanager-test 2>&1 \| grep -E "nightly-snapshot\|file-check"` | A new snapshot from last night; both jobs ran with no failure. |
| [x] | 32 | `sudo docker logs --since 24h vehiclemanager-test 2>&1 \| grep ERROR` | Nothing (or only lines you can explain from step 28's restore). |

## If a step fails, capture

- **The step's number,** a screenshot, the device and browser (or the desktop app), and who was signed in, in which mode.
- **Desktop:** Diagnostics → the log viewer, **Area: Sync** (Minimum level: Debug), or the log export.
- **Container logs:** `sudo docker logs --since 30m vehiclemanager-test 2>&1`.
- **Never share** a password, a PIN, `.env`, a cookie, a token, `device-credentials.json`, the copy's or a snapshot's file, or a document with personal details on it.

## Results

**The pass** (the human, on the test server with `:dev`, the desktop app bundled from `dev`): **all 32 steps passed**, after the release PR (#52) merged into `dev` and before the PR from `dev` into `main` (#53). `v0.3.0` was then tagged on `main`, and the main and test servers moved to `0.3.0` (2026-11-15).

# Human Notes
