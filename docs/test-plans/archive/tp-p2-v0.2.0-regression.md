# Regression checklist: `v0.2.0`

*The `v0.2.0` release plan (`docs/phase_plans/phaseplan-2.md`), question 2 · plan §9 "Before a release, the relevant plans are re-run as a manual regression checklist" · decisions #062, #070*

A short pass through every Phase 2 milestone, on the **test server** with the **`:dev`** image, **after the release PR (`chore: release v0.2.0`) has merged into `dev`** and before the PR from `dev` into `main`. It doesn't re-run the milestone plans; it checks that each milestone's main path still works together. A failure is fixed on `dev` (and the pass run again) before anything reaches `main`.

## Setup

- **The image:** the "Dev image" run for the release PR's merge finished successfully (Actions).
- **On the NAS over SSH,** the test server's folder:

  ```sh
  cd /volume1/docker/vehicle_manager_test
  vi .env
  ```

  Set `VEHICLEMANAGER_IMAGE_TAG=dev` and leave `VEHICLEMANAGER_TEST_MINUTES=` empty. Then `Esc`, `:wq`.
- **People:** `admin`, Sam (Driver), and `vera` (Viewer, from milestone 9).
- **Devices:** the phone's browser and the Mac's.
- **The main server is untouched** until the release is tagged.

## Checklist

| Done | # | Step | Expected result |
|---|---|---|---|
| [x] | 1 | `sudo docker compose pull && sudo docker compose up -d`, then `sudo docker logs --since 5m vehiclemanager-test 2>&1` | `database open` with `schema_now=15` (no migration: milestone 9's image already upgraded it), `database integrity check passed`, `scheduled jobs started`, no `ERROR` lines. The top bar has **TEST SERVER** and **no** TEST TIMERS tag. |
| [x] | 2 | **Diagnostics** (any signed-in person) | **About**: App `0.2.0`, and the place data's version. **Run checks** passes. |
| [x] | 3 | **Mac**: sign out, then sign in as `admin` with a wrong password, then the right one | "Wrong username or password."; then signed in, in **Driver** mode. |
| [x] | 4 | **Admin mode** (asks for the password) | The orange banner; **Users** and **Groups** appear in the sidebar. |
| [x] | 5 | **Users** → Sam | His page, his **Driver** role on all vehicles. (Nothing changed.) |
| [x] | 6 | **Garage** | The vehicles in their groups, with plates on their cards; **Sort** works; **Show archived** shows any archived. |
| [x] | 7 | **Add vehicle** → a car named `Regression car` → its page | Created with its profile's odometer; the **Setup** tab lists it. |
| [x] | 8 | **Phone**, Sam: **+** → **Fuel-up** for `Test truck` (odometer, fuel, price, **Use my location**) → **Save** | Saved, with the town filled in; its page shows the price per unit. |
| [x] | 9 | **Phone**, Sam: the fuel-up's **+ Add** → **Take photo** → **Add 1** | The photo's tile appears (Small); it opens full screen. |
| [x] | 10 | **Phone**, Sam: **+** → **Issue** on `Test truck`: `Regression rattle`, Low | Saved; it's on **Issues** as Open. |
| [x] | 11 | **Mac**, `admin`, **Maintainer mode**: `Test truck` → **+ Log** → **Repair**: a task, the complaint, the odometer; under issues, **Sign off** `Regression rattle` with that task; **Finish…** → **Finish and lock** | Finished; the issue is **Resolved**. |
| [x] | 12 | The repair's page → **Correct…** → change the task's labor, a reason → **Save** | A correction (a **Draft**, marked **Correction**); on the Timeline the original shows **Corrected**. |
| [x] | 13 | `Test truck` → **Maintenance** | **Open** (the default) and **All**; **YOUR SCHEDULE** and **RECALLS AND BULLETINS**; the recall from milestone 9 under **All** with **Complied**. |
| [x] | 14 | **Set up** → **+ Recall or bulletin** → **+ A new one**: a title, a number, **Save**; then **+ Add** → a PDF | Its view opens; the PDF's tile appears and opens in the viewer (pages, zoom). |
| [x] | 15 | **+ Log** → **Maintenance** with a task from **+ From a recall or bulletin…** → **Finish and lock** | The recall moves out of **Open**; under **All**, **Complied** with the job as **Last done**. |
| [x] | 16 | **Documents**: **+ Document** → Insurance, with an expiry; then **Renew…** | The new one is **Current**, the old **Superseded**; the plate card still shows its state and number. |
| [x] | 17 | **+ Log** → **Sent out** (a shop, due back tomorrow) → **Save** | **Out for service** and the banner on `Test truck`; **Record return** opens the return. Record it: back to its status, no banner. |
| [x] | 18 | **Admin mode** → `Regression car` → **+ Log** → **Disposed** (Sold) → **Save the disposal** → **Finalize now** | **Disposed**, the banner, and nothing new offered for it (+ Log, + Issue, + Document). It's archived in the Garage. |
| [x] | 19 | **Messages** | Read and dismiss one; the badge counts down. (Admin messages only in Admin mode.) |
| [x] | 20 | **Settings**, **Admin mode** → **Household** → **Distance**: kilometers, then back to miles | The Garage and readings follow at once, then go back. |
| [x] | 21 | **Leave** Admin mode | No Users, Groups, or Household picker. |
| [x] | 22 | **Phone**, Sam: **Settings** and `Test truck` → **Setup** and **Maintenance** | No picker, no originals row; Setup says "You can see this vehicle's setup; a Maintainer or the Admin changes it."; **Schedule** and **Jobs** only. |
| [x] | 23 | **Phone**, as `vera` (Viewer) | No **+**, no **+ Issue**; she can open `Test truck`'s pages. |
| [x] | 24 | **The nightly snapshot:** `ls -l data/snapshots/` the next morning | A new `snapshot-<date>.sqlite` from last night; `sudo docker logs --since 24h vehiclemanager-test 2>&1 \| grep -E "nightly-snapshot\|file-check"` shows both jobs ran, with no failure. |
| [x] | 25 | `sudo docker logs --since 24h vehiclemanager-test 2>&1 \| grep ERROR` | Nothing. |

## If a step fails, capture

- **Container logs:** `sudo docker logs --since 30m vehiclemanager-test 2>&1`.
- **The step's number,** a screenshot, the device and browser, and who was signed in, in which mode.
- **Never share** a password, `.env`, a cookie, or a document with personal details on it.

## Results

**The pass** (the human, on the test server with `:dev`, 2026-11-07): **all 25 steps passed.** Steps 1 and 3–25 ran on a `:dev` image with the same code as the release except the version number; step 2 (Diagnostics showing App `0.2.0`) once the release PR had merged into `dev` and `:dev` had rebuilt, before the PR into `main`.
