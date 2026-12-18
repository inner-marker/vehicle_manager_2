# Test plan: Phase 6, polish

*`docs/phase_plans/phaseplan-6.md` · decisions #081, #089, #090 · built up milestone by milestone, run at the end of the phase*

**How this plan works (#081):** each milestone adds its section here as its last step. Nothing is run until the end of Phase 6. Then the human runs the whole plan on the **test server**, before the `v0.6.0` release, as its regression pass. Its last part, **Earlier releases and the exit criteria**, is added with the release. A failure is fixed on `dev`, and its section is run again.

## Setup (for the whole run)

> **Milestones 4 and 5 run together first (2026-12-05):** the NAS is back. Once milestone 5 is merged, update the test server to `:dev` (`docs/deploying-nas.md`, "Updating"), set up email on it, and run the Setup and the milestone 4 and milestone 5 sections. The whole plan still runs at the end of the phase.

- **The image:** the test server on `:dev` (or the release PR's merge into `dev`), once every milestone is in. On the NAS over SSH, in `/volume1/docker/vehicle_manager_test`: `.env` has `VEHICLEMANAGER_IMAGE_TAG=dev` and `VEHICLEMANAGER_TEST_MINUTES=` empty.
- **The desktop app, packaged from `dev`:** in GitHub → Actions → **Desktop packages** → Run workflow, choose `dev` and tick **Sign and notarize the Mac package**, then approve the `release` environment when asked (its one-time setup is in `docs/releasing.md`). When the run passes, download its **`desktop-packages`** artifact. Open the `.dmg`, drag the app to Applications, open it and sign in to the **test server** as `admin`. Until signing is set up, run it without signing, or make the package on the Mac (`git switch dev`, `git pull`, `scripts/desktop/package.sh macos`; it ends in `target/package/packages/`), and open the app the first time with a right-click → **Open**.
- **People:** `admin` (the household's Admin, also a Maintainer) and Sam (Driver).
- **Devices:** the Mac (the desktop app, and a browser) and the phone's browser. **Offline** means **Tailscale off on the Mac**; the phone stays on Tailscale. Milestone 1 also turns the Mac's **Wi-Fi** off once, and needs a **second monitor** for one step.
- **The vehicle:** `Test truck`, with its odometer.

## If a step fails, capture

- **The step's number,** a screenshot, the device and browser (or the desktop app), and who was signed in, in which mode.
- **Desktop:** Diagnostics → the log viewer (Minimum level: Debug), or the log export.
- **The desktop's settings file:** `~/Library/Application Support/vehiclemanager/settings.json` (the server address and the window's place; no passwords).
- **Container logs:** `sudo docker logs --since 30m vehiclemanager-test 2>&1`.
- **Never share** a password, a PIN, `.env`, a cookie, a token, or a document with personal details on it.

---

## Milestone 1: fixes and Settings

**Intended behavior:**
- **Settings** is a column of sections down the left: **You** (Units and formats; Vehicles and messages; Photos; Sign-in), **This device** (Appearance; Lock and PIN, on a desktop with a PIN; Devices), and **Household** (Defaults for everyone, in Admin mode only). Each row works as before. The last section opened is remembered on each device. On a narrow window, the column is a list; a section opens on its own, with **← Settings** above it.
- **Type to confirm:** "To confirm, type:" and then the exact text, in a highlighted monospace chip.
- **🔒 Lock now** in the account menu and in Settings → Lock and PIN, on a desktop with a PIN.
- **The desktop window** reopens at its size and place (it used to forget its size on macOS), and back on the main screen if its monitor is gone.
- **No network at all** (Wi-Fi off): the desktop opens its copy at once, without the 8-second wait. With Wi-Fi on but Tailscale off, the wait is as before.
- **Timeline paging:** once a list has more than 50 records, a bar above and below it: "Records 1–100 of …", ‹ Newer and Older ›, **Per page** (50, 100, 250; remembered on each device), and **Jump to** a date.

| Done | # | Step | Expected result |
|---|---|---|---|
| [x] | 1.1 | **Mac browser**, `admin` in Driver mode: **Settings** | A column on the left: **YOU** (Units and formats, Vehicles and messages, Sign-in), **THIS DEVICE** (Appearance, Devices). No Photos (Maintainer mode and above), no Lock and PIN (the web has no lock), no Household. **Units and formats** is open, with its rows as before. |
| [x] | 1.1a | **Maintainer mode** → Settings | **Photos** appears under YOU, with keeping originals. |
| [x] | 1.2 | Open each section in turn; in **Units and formats**, change the date format, then change it back | Each shows its own rows; the chosen one is highlighted in the column. The change saves as before. |
| [x] | 1.3 | Open **Vehicles and messages**; reload the page | It opens on **Vehicles and messages** again. |
| [x] | 1.4 | **Admin mode** (with your password) → Settings | A **HOUSEHOLD** heading with **Defaults for everyone**, which has the household rows under the same four headings. |
| [x] | 1.4a | Open **Defaults for everyone**, then **Leave** Admin mode | Settings shows **Units and formats** (Household is gone). |
| [x] | 1.5 | **Phone**, Sam: **Settings** | A list of the sections, each with ›. Tap one: it opens on its own, with **← Settings** above it; **← Settings** goes back to the list. |
| [x] | 1.6 | **Desktop:** Settings | **THIS DEVICE** also has **Lock and PIN** (Lock after, Lock now, Change PIN) and Appearance has **Keep window on top**. |
| [x] | 1.7 | **Mac browser**, Maintainer mode: **+ Vehicle** `Scrap car` → **Save**; its **Setup** → **Delete…** | "To confirm, type:", then `Scrap car` in a monospace chip with an amber outline; the box below is monospace. **Delete** stays off until it's typed (capitals and spaces at either end don't matter). Type it → **Delete**: the vehicle is gone. |
| [x] | 1.8 | **Desktop:** the account menu (your name, top right) → **🔒 Lock now** (between Change password and Sign out) | The lock screen shows at once. Unlock with your PIN: back where you were. |
| [x] | 1.9 | Settings → **Lock and PIN** → **🔒 Lock now** | Locks at once, as in 1.8. Unlock. |
| [x] | 1.10 | **Mac browser:** the account menu | No **Lock now**. |
| [x] | 1.11 | **Desktop:** quit (⌘Q) and start it again (the first time after this milestone) | It may open one title bar higher than before (the older saved place); that's expected once. |
| [x] | 1.12 | Drag the window's corner to make it clearly **smaller** and move it somewhere else; quit (⌘Q); start again | It opens **at that size and in that place**. |
| [x] | 1.13 | Make it **larger** by dragging an edge; quit; start again. Then once more without touching it | The larger size, in the same place, both times (it doesn't creep up the screen). |
| [x] | 1.14 | Maximize it (double-click the title bar, or Window → Zoom); quit; start again; then un-maximize | It opens maximized; un-maximizing returns it to step 1.13's size and place. |
| [ ] | 1.15 | **Second monitor:** plug it in; move the window onto it; quit; start again | It opens on the second monitor, at its size. |
| [ ] | 1.16 | Quit; **unplug** the second monitor; start again | It opens in the middle of the Mac's own screen, at its size. |
| [x] | 1.17 | **Desktop:** quit. Turn the Mac's **Wi-Fi off** (leave Tailscale running). Start the desktop app and unlock | It opens its copy **at once** (**OFFLINE**), with no "Connecting to the server…" countdown. Turn **Wi-Fi on**: it reconnects (or **Sync now**). |
| [x] | 1.18 | Quit. **Wi-Fi on, Tailscale off.** Start and unlock | As before: "Connecting to the server…" with its countdown (up to 8 s, and **Start in Offline Mode Now**), then **OFFLINE**. Turn Tailscale on afterwards. |
| [x] | 1.19 | **Mac browser:** `Test truck` → **Timeline**; note how many records it has | **50 or fewer:** no paging bar. To see the bar, add readings until it has 51 or more (the phone's **+ Reading** is quickest), then go on. |
| [x] | 1.20 | With more than 50 records: the **Timeline** | Above and below the list: "Records 1–50 of …" (or 1–100), **‹ Newer** greyed out, **Older ›**. Above it: **Per page** (100) and **Jump to**. |
| [x] | 1.21 | **Per page: 50**; **Older ›** in the bar *below* the list | "Records 51–100 of …" (or 51 to the end); the page scrolls back to the top bar. **‹ Newer** is on. A correction and its corrected original stay together on one page. |
| [x] | 1.22 | **Jump to:** a date in the middle of the truck's history | The page holding that date's records (or the nearest older ones). |
| [x] | 1.23 | The **Fuel-ups** filter, then **Readings** | Each starts on its newest page, paged the same way (the bar only if that filter has more than 50). |
| [x] | 1.24 | Reload the page; open the Timeline | **Per page** is still 50 (remembered in this browser). The **phone's** browser still shows 100 (each device keeps its own). Set the Mac back to 100 if you like. |
| [x] | 1.25 | **Desktop:** `Test truck` → **Timeline** | The same paging; **Per page** is its own (100 until chosen). |

**Milestone 1 also checks, in the automated tests:** which Settings sections show and which opens; the window's size worked out from its frame on macOS; the no-network rule (including Tailscale addresses), and a route check on macOS, Windows, and Linux in CI; the timeline's records, pages, remembered page size, and Jump to.

**Not by hand:** the **REBUILD** dialog uses the same type-to-confirm box as step 1.7, but it shows only when the desktop's copy needs rebuilding, which can't be caused on purpose.

---

## Milestone 2: Faster logging

**Intended behavior:**
- **Photos and documents before the first save:** a new fuel-up, reading, maintenance, or repair has the photo strip ("Added when you save. ✕ removes one first."). Files upload as they're added and are tied to the record on **Save**; ✕ or **Cancel** drops them. Offline on the desktop they go into the outbox after the record.
- **Scan pages:** **+ Add → Scan pages**: 📷 First page, 📷 Next page, ‹ › to move a page, ✕ to drop one, **Make PDF (n pages)**: one PDF, "Scan" and today's date, its pages in order. On the desktop, the camera choice opens the file picker. Offline, the desktop's copy makes the PDF.
- **Pinch to zoom** in the photo viewer: pinch (up to 5×) and pan, double-tap for 2× and back; on a computer, the trackpad's pinch, Ctrl + scroll, and double-click. Swiping changes photos only when not zoomed; the next photo starts at 1×.
- **☆ Save as a place…** under Where on every log form, while the record's point isn't in one of your saved places: name and radius, then it's yours (offline too).
- **Labor rates** (Maintainer mode and above): **Settings → HOUSEHOLD → Labor rates**: the household rate, then the shops (name, contact, own rate). On a job, **Done by → Someone else** suggests the shops; a task's labor time fills its cost from the shop's rate, or the household's; a typed cost stays, with **↺ Use the rate**. Changed on the server only; the desktop shows them offline.
- **A vehicle's main photo:** in the Overview's photo viewer, ☆ "Make Main Photo" / gold ★ (click again for none), for an Admin on the vehicle in Admin mode; shown on the Garage card (at the left) and in the Overview's header; without one, the vehicle kind's icon. Chosen on the server only.

| Done | # | Step | Expected result |
|---|---|---|---|
| [x] | 2.1 | **Phone**, Sam: `Test truck` → **+ Fuel-up** | Under the form, **PHOTOS** with **+ Add** and "Added when you save. ✕ removes one first." |
| [x] | 2.2 | **+ Add → Take photo**: a receipt. Add a second photo, then **✕** it | The receipt's tile shows; the second goes. |
| [x] | 2.3 | Fill in the fuel-up → **Save**; open it from the Timeline | Saved with the **receipt photo** on it, and only that one. |
| [x] | 2.4 | **+ Fuel-up** again; **+ Add** a photo; **Cancel** | Nothing saved; the photo isn't on any record. |
| [x] | 2.5 | **Mac browser**, Maintainer mode: **+ Maintenance**; **+ Add** a PDF to the job's photos; finish the job | The job has the PDF. |
| [x] | 2.6 | **Desktop, offline** (Tailscale off): **+ Fuel-up** with a photo → **Save** | Saved in the copy with its photo; the tile shows **↑** (waiting to upload). |
| [x] | 2.7 | Tailscale on; wait for the sync (or **Sync now**). **Mac browser:** open that fuel-up | It has the photo. |
| [x] | 2.8 | **Phone**: `Test truck` → Overview → **Photos & documents** → **+ Add → Scan pages** | **Scan pages**, with **📷 First page**. |
| [x] | 2.9 | Shoot three pages (📷 First page, 📷 Next page ×2); **›** on page 1; **✕** on page 2 (as it now is); **📷 Next page** once more | Three pages; the strip's order is what you made it. **Make PDF (3 pages)**. |
| [x] | 2.10 | **Make PDF**; open it | One PDF, "Scan" and today's date, **3 pages, in the strip's order**, upright. |
| [ ] | 2.11 | **Desktop, offline:** a vehicle's **+ Add → Scan pages**; choose two photos as pages → **Make PDF** | The PDF is added (made by the copy), 2 pages. Tailscale on: after the sync, the **Mac browser** shows it with 2 pages. |
| [x] | 2.12 | **Phone**: open a photo in a strip; **pinch** to zoom in, drag, **double-tap** | Only the photo zooms (not the page), up to 5×; dragging stops at its edges; double-tap toggles 2× and back to fit. |
| [x] | 2.13 | Not zoomed: **swipe** left, then right. Zoom in and swipe | Unzoomed, swiping changes photos (each starts at 1×); zoomed, it pans instead. |
| [x] | 2.14 | **Desktop:** open a photo; **pinch** on the trackpad; **Ctrl + scroll**; **double-click** | Each zooms the photo only; ‹ › and the arrow keys still change photos. |
| [x] | 2.15 | **Mac browser:** the same as 2.14 (pinch, Ctrl + scroll, double-click) | The same; the page itself doesn't zoom. |
| [x] | 2.16 | **Phone**, Sam, somewhere **not** a saved place: **+ Reading** → let it find where you are | Under Where, **☆ Save as a place…** |
| [x] | 2.17 | **☆ Save as a place…** | **Save as a place**: "Here: …" with the point and the town; the name (the town); radius 150 m. |
| [x] | 2.18 | Name it `Test spot`, **Save**; then save the reading | Where shows 📍 **Test spot**; the link has gone. **Places** lists **Test spot** for Sam only (`admin` doesn't see it). |
| [x] | 2.19 | **Desktop, offline:** a log form with a point that isn't a saved place → **☆ Save as a place…** → **Save** | Added in the copy; after the sync, **Places** on the web shows it. Remove **Test spot** and this one afterwards. |
| [x] | 2.20 | **Mac browser**, `admin`, **Driver mode**: Settings | No **Labor rates** (and no HOUSEHOLD heading). |
| [x] | 2.21 | **Maintainer mode** → Settings | **HOUSEHOLD → Labor rates**: "For everyone in the household, in USD…", **Household rate** (empty), **SHOPS**: "No shops yet…", **+ Shop**. |
| [x] | 2.22 | Household rate `95` → **Save** | Saved; it reads 95.00. |
| [x] | 2.23 | **+ Shop**: `Joe's Auto`, contact `541-555-0100`, own rate `120` → Save. **+ Shop**: `Tire Barn`, no rate → Save. **+ Shop**: `joe's auto` | Joe's Auto "$120.00 / h"; Tire Barn "household rate". The third is refused: "There's already a shop with that name." |
| [x] | 2.24 | **+ Repair** on `Test truck`; **Who and notes → Done by: Someone else** | Under the name, chips: **Joe's Auto · $120.00 / h**, **Tire Barn · household rate**. Type `ti`: only Tire Barn. |
| [x] | 2.25 | Choose **Joe's Auto** | Name `Joe's Auto`, contact `541-555-0100`; the chips go. |
| [x] | 2.26 | Add a task; labor time `230` (it shows 2:30) | Labor cost **300.00**, and "2:30 × $120.00 / h (Joe's Auto). Change it for a discount or a fixed price…". The total includes it. |
| [x] | 2.27 | Type the cost `250` | It stays 250; "At the rate: 2:30 × $120.00 / h (Joe's Auto) is $300.00. **↺ Use the rate**". |
| [x] | 2.28 | **↺ Use the rate**; then change Done by to **Me** | 300.00 again; then **237.50** (the household's 95.00), "(household rate)". |
| [x] | 2.29 | Save the draft; in Settings make the household rate `100`; open the draft | The task still costs **237.50** (a job keeps the cost it was saved with). |
| [x] | 2.30 | **Desktop, offline:** Settings → **Labor rates**; then a new job's Done by | The rates and shops show, with no buttons and "This needs the server…"; the chips and the cost from the rate work offline. Delete the draft afterwards. |
| [x] | 2.31 | **Mac browser**, **Admin mode**: `Test truck` → Overview → **Photos & documents**; add a photo if it has none; open it | A hollow **☆** in the viewer's bar; its tooltip **Make Main Photo**. |
| [x] | 2.32 | Click **☆** | It turns gold **★**. The header shows the photo beside the name; **Garage**: the truck's card has it at its left, the card no taller than the others. |
| [x] | 2.33 | **Phone**, Sam: the Garage; open the truck's photo | The photo on the card; in the viewer, only the gold **★** on that photo (nothing to click). |
| [x] | 2.34 | **Mac browser**, `admin` in **Maintainer mode**: the photo viewer | No star to click (only the gold one shows). |
| [x] | 2.35 | Back in **Admin mode**: click the gold **★** | No main photo: the header and the card show the truck icon. |
| [x] | 2.36 | Make it the main photo again; then **Remove** that photo | The card and the header go back to the truck icon. Other vehicles show their kind's icon (car, trailer, generator…). |
| [x] | 2.37 | **Desktop, offline:** the Garage and the truck's Overview; open a photo | The main photo (or icon) shows from the copy; the star is greyed out, its tooltip "This needs the server…". |

**Milestone 2 also checks, in the automated tests:** the held files becoming the record's attachments in order; packing scanned pages and joining them into one PDF (order, page sizes, orientation, the 100-page and 50 MB limits); the place saved while logging; the rate's limits and a shop's checks; who may change shops and rates; the cost at the rate (rounded to the cent) and which rate applies; the suggestions; which costs the rate fills and which stay; the main photo's rules (only a vehicle's own photo, who may choose, a removed photo counting as none); no shops, rate, or main photo in any older release's database.

**Not by hand:** the 100-page and 50 MB limits on a scan (too many photos to take by hand; the tests cover them).

---

## Milestone 3: Vehicles and schedules

**Intended behavior:**
- **Pinned vehicles** (each person's own): **Pin** in a card's **⋯** menu (and in Arrange mode) puts 📌 before its name, and it comes first in its own group whatever the sort; among the pinned, the sort holds. **Unpin** undoes it. Works offline on the desktop.
- **Chained intervals:** a meter or calendar rule's **A different first interval** ("First at 100,000 mi, then every 50,000 mi"). Until it's done once, or "last done before these records" is typed, the first interval counts from the meter's zero, or from the vehicle's **In service since** (else Acquired, else the day it was added); then only the repeating part.
- **In service since** on Setup → Edit details: a date (not after today) and **Estimated**; shown "12 Jun 2019 (est.)".
- **The catalogue:** Setup → Custom fields → **+ From the catalogue**: the sets (Trip computer, Trip computer (hybrid), Engine and idle, **Tires**), then single fields; one already on the vehicle is greyed out. A set added again gets " B". **Tires** asks for the axles and the tires on each, and adds a **pressure** (in your pressure unit) and a **tread depth** (32nds of an inch with miles, mm with kilometers) for each tire.
- **Vehicle types** (Manage → **Vehicle types**; the Admin, in Admin mode, changes them): each built on a kind, with an icon, its default usage's documents, its kind's fields on or off, fields from the catalogue, and a template. **+ Add vehicle** lists them after the kinds; a vehicle of a type shows its icon (with no main photo) and name. A change reaches only vehicles added afterwards; a deleted type's vehicles show their kind.

| Done | # | Step | Expected result |
|---|---|---|---|
| [x] | 3.1 | **Phone**, Sam: the Garage; `Test truck`'s **⋯** | **Open**, **Pin 📌** (no Move to group: Sam isn't the Admin). |
| [x] | 3.2 | **Pin**; then try each sort (most urgent, newest activity, name, custom) | 📌 before its name; it stays first in its group in every sort. |
| [x] | 3.3 | **Mac browser**, `admin`: the Garage | `Test truck` isn't pinned for `admin` (pins are each person's own). |
| [x] | 3.4 | **Desktop, offline**, as Sam: **Arrange** → **Unpin** on the truck; Tailscale on, sync | Unpinned in the copy at once; after the sync, unpinned on the phone too. |
| [x] | 3.5 | **Mac browser**, `admin`, **Admin mode**: **+ Add vehicle** → Car: `Used car`, year 2015. Setup → **Edit details**: In service since **2018-06-01**, **Estimated** → Save | The details show **In service since 1 Jun 2018 (est.)**. |
| [x] | 3.6 | Edit details again: In service since **tomorrow** | Refused: the date can't be after today. Put back 2018-06-01. |
| [x] | 3.7 | **Maintainer mode**: `Used car` → Schedule → **+ Requirement** `Coolant`: **Every 2 years**, tick **A different first interval**: **First at 5 years** → Save | The Schedule reads **First at 5 years, then every 2 years**; **overdue** (since 1 Jun 2023, five years after In service since). |
| [x] | 3.8 | Edit `Coolant`: **Last done before these records** `2025-09-01` → Save | **Every 2 years**; due **1 Sep 2027** (two years after it), no longer the first interval. |
| [x] | 3.9 | `Test truck` → Schedule → **+ Requirement** `Timing belt`: **Every 50,000 mi** on the odometer, **First at 100,000 mi** → Save | **First at 100,000 mi, then every 50,000 mi**; due at **100,000 mi** (from the meter's zero), not at the odometer now + 50,000. |
| [x] | 3.10 | **Log this service** for `Timing belt`, at today's odometer reading | Now **Every 50,000 mi**, due 50,000 mi after that reading. |
| [x] | 3.11 | **Copy schedule** from `Test truck` to `Used car` (or save it as a template and apply it) | The timing belt's first interval comes too (Used car shows "First at 100,000 mi…"; its own odometer is used). |
| [x] | 3.12 | `Test truck` → **Setup** → Custom fields → **+ From the catalogue** | **From the catalogue · Test truck**: SETS (Trip computer, Trip computer (hybrid), Engine and idle, Tires), FIELDS; **Trip time** greyed "Duration · already on this vehicle". |
| [x] | 3.13 | **Trip computer (hybrid) → Add** | Six new fields (trip distance, average speed, fuel economy, fuel used, EV share, EV time); **Trip time** kept; **Trip EV distance** turned **on**. Average speed and EV share show **fx** and their formulas. |
| [x] | 3.14 | **+ From the catalogue** → **Trip computer (hybrid)** again | Eight more, labelled **… B** (e.g. **Trip distance B**, key `trip-distance-b`); **Trip EV share B**'s formula is `trip-ev-distance-b ÷ trip-distance-b`. Remove the B fields afterwards. |
| [x] | 3.15 | **+ From the catalogue → Tires → Add**: **2** axles; Axle 1 **2**, Axle 2 **4 (dual)** | "6 tires · 12 fields: … (1L, 1R, 2L outer, 2L inner, 2R inner, 2R outer)"; the button reads **Add 12 fields**. |
| [x] | 3.16 | **Add 12 fields**; then **+ Reading** on the truck | The reading form has **Tire pressure 1L (psi)** … and **Tread depth 1L (/32 in)** …, by tire. |
| [x] | 3.17 | Type pressure `35` and tread `7` on 1L → Save; open the reading | **35 psi** and **7/32 in**. |
| [x] | 3.18 | Settings → pressure **kPa**, distance **kilometers**; open the reading again | **241 kPa** and **5.6 mm**. Put your units back. |
| [x] | 3.19 | **Phone**, Sam: Manage → **Vehicle types** | The list (none yet); no **+ Add type** (Sam can't change types). |
| [x] | 3.20 | **Mac browser**, `admin`, **Admin mode**: Manage → **Vehicle types** → **+ Add type**: name `Track car`, icon **Race** (flag), Built on **Car**; documents: only **Insurance**; Trip time **off**; from the catalogue: **Tires: 2 axles, 4 tires**; template: one you have (or none) → **Save** | Saved; the list shows 🏁 **Track car · 0 vehicles**; the summary reads "Needs Insurance · 1 meters · 10 fields · …". |
| [x] | 3.21 | Add a second type with the same name in other capitals (`TRACK CAR`) | Refused: "Another vehicle type has that name." |
| [x] | 3.22 | Make a type built on **Trailer** with **Trip computer** from the catalogue | Refused: something from the catalogue doesn't fit (a trailer has no fuel-ups). |
| [x] | 3.23 | **+ Add vehicle** | The kinds, then **Your household's types**: 🏁 **Track car**. |
| [x] | 3.24 | **Track car** → name `Miata` → **Add** | Added. If the template had meter rules with no matching meter, they're listed before the dialog closes. |
| [x] | 3.25 | The Garage, and `Miata`'s Overview | The card: the **flag** icon, **Track car**; the header: **Track car (Car)**. Its readiness needs only **Insurance**. Setup: Trip time off; four tires' pressure and tread depth fields; the template's schedule (if one was chosen). |
| [x] | 3.26 | Change `Track car`'s documents (add Registration) → Save; open `Miata` | `Miata` is unchanged (still Insurance only): a change reaches only vehicles added afterwards. |
| [x] | 3.27 | `Used car` → Setup → **Edit details** → **Type** | Lists **Track car** (built on Car) and "None: shows as its kind". Choose **Track car** → Save: only its label and icon change (its fields are as they were). Set it back to None. |
| [x] | 3.28 | **Desktop, offline:** Manage → **Vehicle types**; **+ Add vehicle** | The types show from the copy (read only); adding a vehicle needs the server. |
| [x] | 3.29 | **Mac browser**, Admin mode: **Track car → Delete type** → confirm | Gone from the list; `Miata` shows as a **Car** (the car icon, "Car"), with everything it had. Remove `Miata` and `Used car` afterwards. |

**Milestone 3 also checks, in the automated tests:** the Garage's sort with pins in every sort, and a pin for a vehicle that's gone or in another group; the pin operation offline and synced (API version 3, version 2 still accepted); a first interval from each base (zero, In service since, Acquired, the day added), when done, and with "last done before"; its checks and stored form; copying it; the catalogue's data (unique keys, labels, every formula checking); a set again with " B" and " C", a kind's own fields used and turned on, a removed field's key never reused, the vehicle's kinds of events; the tires' names for 1–4 axles; pressure and tread depth both ways in every unit; a vehicle type's checks, who may change it, a vehicle added as one (kind, fields, documents, template, rules left out), a type's change and removal leaving its vehicles be, and a vehicle's type only one of its kind; no pins, In service since, or types in any older release's database.

**Not by hand:** an older desktop against the new server (API versions; the tests cover it).

## Milestone 4: People and security

**Before this section:** email on the test server (`docs/deploying-nas.md`, "Email"), with `VEHICLEMANAGER_BASE_URL=https://<nas-name>.<tailnet>.ts.net:8443`, and **two inboxes you can read** (for `admin` and a new person, Pat; a `+` alias of one address works with Gmail, e.g. `you+pat@…`). Steps 4.34 and 4.35 turn email off for a while.

**Intended behavior:**
- **Names (#44):** the Admin changes anyone's display name and username (Users → **Change name…**, Admin mode). Settings → Household → **Names** (off at first): with **Each person**, everyone gets **Your name and username…** in the account menu. A new username works from the next sign-in; sessions and desktops go on.
- **Custom roles (#27):** Manage → **Roles**: the built-in roles (read only), then the household's, each a name and ticked permissions at the Driver or Maintainer level; the Admin, in Admin mode, adds, changes, and deletes them. Users' role menus offer them; screens show only what a person's permissions allow, in their mode.
- **A PIN for Admin mode:** the account menu → **Admin mode: password or PIN…**: the password (the default) or a PIN of 6 to 12 digits. Wrong ones count toward the sign-in lockout.
- **Lockouts:** 5 wrong passwords (or PINs, or codes) in 15 minutes lock the username and the device for 15 minutes, then 30, 1 hour, … up to a day; a restart doesn't clear them. Every API request is rate-limited (429 with a wait).
- **Email (optional):** Settings → Household → **Email** shows the setup (never the password) and **Send test email**. Each person may have an email address (the account menu → **Your email address…**; the Admin, on Users). **Forgot your password?** then takes a username or email and says the same thing for everyone; a link works once, for 30 minutes. **Add user** with an address emails a "Create your password" link (once, 10 minutes) instead of a temporary password.

| Done | # | Step | Expected result |
|---|---|---|---|
| [x] | 4.1 | **Mac browser**, `admin`, **Admin mode**: Users → Sam → **Change name…**: name `Samuel`, username `sam2` → Save | Sam's row shows **Samuel**, `sam2`. |
| [x] | 4.2 | Change name again with username `ADMIN` | Refused: someone already has that username (ignoring capitals). |
| [x] | 4.3 | **Phone**, still signed in as Sam; then sign out, and sign in as `sam`, then as `sam2` | Still signed in, the account chip saying **Samuel**. `sam` is refused; `sam2` signs in. |
| [x] | 4.4 | **Phone**: the account menu | No **Your name and username…** (the household hasn't allowed it). |
| [x] | 4.5 | **Mac browser**, Admin mode: Settings → Household → **Names**: **Each person** | Saved. |
| [x] | 4.6 | **Phone**: account menu → **Your name and username…** → name `Sam`, username `sam` → Save; sign out and in as `sam` | Signed in as Sam. Put **Names** back to off. |
| [x] | 4.7 | **Phone**, Sam: Manage → **Roles** | Admin, Maintainer, Driver, Viewer with their permissions ticked (read only); no **+ Add role**. |
| [x] | 4.8 | **Mac browser**, Admin mode: Manage → Roles → **+ Add role**: `Chauffeur`, tick **Log fuel-ups** and **Log readings** only → Save | Saved; "Its holders pick Driver mode." 0 people. |
| [x] | 4.9 | **+ Add role** `driver` (any capitals), and one with nothing ticked | Refused: the name is taken (a built-in role's); a role needs at least one permission. |
| [x] | 4.10 | Users → Sam → his **all vehicles** role → **Chauffeur** | Sam's row: "Chauffeur · all vehicles". Roles shows Chauffeur · 1 person. |
| [x] | 4.11 | **Phone**, Sam: refresh; `Test truck` → **+ Log** | Only **Fuel-up** and **Reading**; no squawk button; Setup is view only. |
| [x] | 4.12 | Log a fuel-up | Saved. |
| [x] | 4.13 | **Mac browser**: add `Apprentice`: **Log fuel-ups**, and **Log maintenance and repairs** (Maintainer level) → Save; give it to Sam on `Test truck` only (Users → Sam → **+ Add role** → the truck) | "Its holders pick Driver or Maintainer mode." |
| [x] | 4.14 | **Phone**, Sam: refresh; the mode picker; `Test truck` → **+ Log** in **Driver** mode, then in **Maintainer** mode | Driver and Maintainer offered. Driver mode: Fuel-up (and Reading, from Chauffeur). Maintainer mode: also **Maintenance** and **Repair**; no Setup changes, no sign-off. |
| [x] | 4.15 | **Desktop, offline**, as Sam | The same choices as the phone, from the copy. Tailscale on. |
| [x] | 4.16 | **Mac browser**: Roles → **Chauffeur**: also tick **Open squawks** (your household's word) → Save; **Phone**: refresh the truck | Sam can open a squawk now (the change reaches him at once). |
| [x] | 4.17 | Roles → **Apprentice** → **Delete role** → confirm | Gone; Sam's truck role with it (Users). Then give Sam back **Driver** on all vehicles, and delete **Chauffeur**. |
| [x] | 4.18 | **Mac browser**, `admin`: account menu → **Admin mode: password or PIN…** → **A PIN**: `12345` | Refused: 6 to 12 digits. |
| [x] | 4.19 | PIN `482916` twice, your password → Save; switch to Driver mode, then **Admin mode** | The dialog says **Type your PIN** (a number pad on the phone). Your password: refused. `482916`: in Admin mode. |
| [x] | 4.20 | Back to **My password** (confirm with the password); Admin mode with `482916`, then with the password | The PIN is refused; the password works. |
| [x] | 4.21 | Settings → Household → **Email** | "✓ Set up: smtp…:587 (STARTTLS), from …" and "Links go to https://…:8443". No password anywhere on the screen. |
| [x] | 4.22 | **Send test email** | "Add your own email address first…". |
| [x] | 4.23 | Account menu → **Your email address…** → `not an address` → Save; then your first inbox's address → Save | The first is refused; the second saved. |
| [x] | 4.24 | **Send test email** | "Sent to …"; the email arrives ("Vehicle Manager: a test email"). |
| [x] | 4.25 | Users → Sam → **Email address…** → your first inbox's address in other capitals | Refused: someone else has that email address. Leave Sam without one. |
| [x] | 4.26 | Users → **Add user**: `pat`, `Pat`, Driver, email: the second inbox | **Link sent** to that address, "once, for 10 minutes". The email names the username `pat` and the link (`…:8443/#welcome=…`). |
| [x] | 4.27 | **Phone** (signed out of Sam, or a private window): open the link | **Create your password**; the address bar no longer shows the link's token. Choose a 12-character password twice: signed in as Pat, with no "choose a new password" step. |
| [x] | 4.28 | Open the same link again | "This link has been used or has expired. Ask your Admin to send another." |
| [x] | 4.29 | **Mac browser**: Users → **Add user** `alex`, email: the second inbox's address | Refused: someone else has that email address. Add `alex` without one: the temporary password, as before. |
| [x] | 4.30 | **Sign out** (Mac browser); **Forgot your password?** | "Enter your username or email address." Type your own address (any capitals) → **Continue**: "If that account has an email address, a link is on its way. It works once, for 30 minutes." |
| [x] | 4.31 | Again with `nobody@example.com`, then `sam` | The same words both times; no email arrives (nobody has that address; Sam has none). |
| [x] | 4.32 | Your inbox: "Vehicle Manager: choose a new password"; open its link in the Mac browser | **Choose a new password**. A short one: refused (the link still works). A good one twice: signed in. The **desktop app** (signed in as `admin`) is signed out. |
| [x] | 4.33 | Ask for another reset, and again at once | One email only (at most one a minute). Ignore it. |
| [x] | 4.34 | On the NAS: empty `VEHICLEMANAGER_SMTP_HOST`, `sudo docker compose up -d`; Settings → Household → Email; sign out → **Forgot your password?** | "Email is off…" and how to turn it on; Forgot your password asks for the **username** only (as before email). Put the host back and `up -d`. |
| [x] | 4.35 | Point `VEHICLEMANAGER_SMTP_PASSWORD_FILE` at a file that isn't there; `up -d`; the container log; Settings → Household | `email is set up wrongly, so it's off` naming the setting; "set up wrongly". Put it back and `up -d`. |
| [x] | 4.36 | **Phone**, private window: sign in as `alex` with a wrong password **5 times** | The 6th try (even with the right password): "Too many attempts. Try again in 15 minutes." The container log has five `auth-failure client=100.… user=alex` lines. |
| [x] | 4.37 | On the NAS: `sudo docker restart vehiclemanager-test`; sign in as `alex` on the phone again | Still "Too many attempts" (the lockout outlived the restart). From the **Mac browser**, `alex` too waits (the username is locked); `admin` on the Mac signs in. |
| [x] | 4.38 | After 15 minutes: `alex` with the temporary password | Signed in (asked to choose a password). Remove `alex` and `pat` afterwards (Users → Disable). |

**Milestone 4 also checks, in the automated tests:** renaming's rules (taken in other capitals, a bad username, nothing to write, sessions going on, the old username refused, a person's own only when allowed); every built-in role's permissions in every mode as before; custom roles' checks, a Chauffeur and an Apprentice in each mode, on a group and a vehicle, a change reaching its holders and a removal taking its grants, on the server and the desktop's copy; the PIN's rule, setting, using, clearing, and wrong PINs locking Admin mode and sign-in; the rate limits (a burst then the steady rate, sign-in 10 a minute per client with `Retry-After`, pages never counted); lockouts doubling to a day and starting over, kept across a restart, and forgotten after a day; the `auth-failure` line's fixed form (a username with a line break can't fake one); email's settings (the password only from its file, never in debug output, each wrong setting); addresses unique ignoring case and who may set whose; reset and new-user links (once, expiry, replacing, one a minute, a reset link not taken as a new-user link, wrong links locking the device, no email for an unknown name or address); no names choice, custom roles, PINs, lockouts, addresses, or links in any older release's database.

**Not by hand:** the 300-a-minute API limit and its 429 (the tests cover it; a person can't make that many requests); fail2ban and running on the internet (`docs/deploying-internet.md`, for a public server, which this project doesn't run); an older desktop against the new server (API versions; the tests cover it).

## Milestone 5: Reports

**Before this section:** add a vehicle **`Report van`** (a car, with its odometer in miles), and log these as `admin` (Admin mode) on the **Mac browser**, each with the date typed. The figures below are worked out from them. The person's units are miles, US gallons, mpg, and US dollars. Run it before 10 January 2027 (the 12-month view must still reach back to the first fill-up).

| Date | Record | Odometer | Details |
|---|---|---|---|
| 1 Dec 2025 | Reading | 10,000 | |
| 10 Jan 2026 | Fuel-up, full | 10,100 | 10 gal, $40.00 |
| 10 Mar 2026 | Fuel-up, full | 10,400 | 12 gal, $54.00 |
| 20 Mar 2026 | Maintenance | 10,450 | Task **Oil change**: part **Oil filter**, part number `PF-48`, quantity 1, $15.00; labor $45.00. Notes: `Drain plug washer replaced` |
| 5 Apr 2026 | Fuel-up, full | 10,700 | 8 gal, **CA$**50.00 (currency CAD) |

So for **2026**: fuel $94.00, maintenance & repairs $60.00, send-outs $0.00, total **$154.00**; distance **700 mi** (10,700 less 10,000, the last reading before 2026); per mile **$0.22**; **4** records; CA$50.00 apart. For **2025**: one record, no distance (one reading alone). Prices: $4.000 and $4.500 a gallon, average **$4.273** ($94 over 22 gal). Economy: 300 mi on 12 gal (25.0 mpg), then 300 mi on 8 gal (37.5 mpg): **30.0 mpg** for 2026 over 2 stretches.

**Intended behavior:**
- **Better charts:** the Fuel tab's economy chart has a value axis in round steps with its unit (mpg), months along the bottom, the average as a bold labelled line, the last and best stretches labelled, and a skipped stretch's slot explaining itself on hover; each band bar sits on a track with its figure and stretches at its end.
- **Reports** opens on **Household costs**: year chips, **Table** and **Chart** (remembered on each device); a row per vehicle the person can see (fuel, maintenance & repairs, send-outs, total, distance, per mile, or per hour for an hour meter; — without two readings), **All vehicles**, other currencies on their own lines, never converted. The chart: a stacked bar per vehicle with its total.
- **A vehicle's reports** (its name in Household costs): **Costs** (columns by year, this year "so far"; Ownership; the table by year), **Fuel trends** (12 months, 2 years, or all: price per gallon, spend by month with empty months, economy by year), and **Service history** (a period, Include ticks, **Print**: a clean black-on-white page, or Save as PDF).
- **The test server's icon** is orange; the household's own server's stays blue.
- Everything works on the **desktop offline**, from its copy.

| Done | # | Step | Expected result |
|---|---|---|---|
| [x] | 5.1 | **Mac browser**: `Test truck` → **Fuel** tab | The chart's axis shows round steps with **mpg** above it, month names along the bottom, "average …" in bold on its line, and the latest stretch labelled "… last" (and the best "… best", if it isn't the latest). Hovering a shaded slot: "Not counted (a missed fill-up or a missing reading)", if there is one. Each band bar has its figure and stretches at the end. |
| [x] | 5.2 | Switch the theme to light, then back | The chart and bars are readable in both: grey axis text, blue line and bars. |
| [x] | 5.3 | **Reports** (the main menu) | **HOUSEHOLD COSTS**, the current year's chip chosen, **Table** chosen; a row per vehicle with a total, distance, and per mile (or —); **All vehicles** at the bottom; "Purchase and sale prices aren't running costs…" below. |
| [x] | 5.4 | The **2026** chip; find `Report van` | Fuel **$94.00**, Maintenance & repairs **$60.00**, Send-outs **$0.00**, Total **$154.00**, Distance **700 mi**, Per mile **$0.22**. Below the table: "Also in CAD: Report van, CA$50.00". |
| [x] | 5.5 | The **2025** chip | `Report van`: $0.00 everywhere, Distance **—**, Per mile **—**. |
| [x] | 5.6 | **Chart** (2026) | A bar per vehicle on a track, its parts blue (fuel), green (maintenance & repairs), pink (send-outs) with a thin gap between, a legend above, the total at each bar's end. Hovering the van's green part: "Maintenance & repairs: $60.00". |
| [x] | 5.7 | Refresh the page; then open Reports on the **phone** | The Mac shows the **chart** again (remembered on this device); the phone shows the **table** (its own choice). |
| [x] | 5.8 | **Mac**: click `Report van` | "Reports · Report van" in the top bar; **← Household costs**, the vehicle picker on Report van, and **Costs** chosen of Costs, Fuel trends, Service history. |
| [x] | 5.9 | Look at the columns | Two columns, 2025 (no bar; $0.00 on top) and **2026 (so far)** with **$154.00** on top, blue below green; a $ axis in round steps from $0; a legend. |
| [x] | 5.10 | **Ownership** | Bought **—**, Running costs since **$154.00**, Sold **—**, Distance recorded **700 mi**, Running cost per mile **$0.22**; "The purchase price isn't a running cost, so it isn't included." |
| [x] | 5.11 | The table under it | 2026 (so far): $94.00, $60.00, $0.00, $154.00, 700 mi, $0.22, **4** records; 2025: $0.00 … —, —, **1** record. "Also in CAD in 2026: CA$50.00". |
| [x] | 5.12 | The vehicle picker → `Test truck` | The truck's Costs; the picker and chips stay. Pick `Report van` again. |
| [x] | 5.13 | **Fuel trends** (12 months) | **PRICE PER GAL**: two dots ($4.000 in January, $4.500 in March) joined, "average 4.273" on its line, "4.500 last"; "$/gal" above the axis. "1 fill-up in another currency isn't in the price or the spend (never converted)." |
| [x] | 5.14 | **SPEND BY MONTH**: hover January, then February | Columns for each month in the period; January: "Jan 2026: $40.00 · 10.00 gal · 1 fill-up"; February: "$0.00 · … · 0 fill-ups" (an empty month still has its slot). |
| [x] | 5.15 | **Show as a table** | Each month, newest first: Month, Spend, Volume, Fill-ups; March $54.00, February $0.00, January $40.00. |
| [x] | 5.16 | **ECONOMY BY YEAR (MPG)**; then **2 years** and **All time** | 2026: **30.0 mpg · 2 stretches**. With **2 years** the spend chart reaches back two years (empty months before January 2026); with **All time** it starts at the first fill-up, January 2026. |
| [x] | 5.17 | **Service history** | "Service history: Report van" with its details; **All time** chosen; Costs, Parts, Notes ticked, Fuel-ups not. One record: its date (20 March 2026, in your date format) · Maintenance · the odometer at 10,450 mi; **Oil change** with "Oil filter · PF-48 · × 1", the cost $60.00, the note "Drain plug washer replaced". **TOTALS**: 1 record; Fuel $0.00, Maintenance & repairs $60.00, Send-outs $0.00, Total $60.00. |
| [x] | 5.18 | Tick **Fuel-ups** | Four records, oldest first (the reading isn't one); the CA$ fill-up shows CA$50.00. Totals: 4 records, Fuel $94.00, Total $154.00; "Also in CAD: CA$50.00". |
| [x] | 5.19 | Untick **Costs**, **Parts**, **Notes** | No costs, no part lines, no note; Totals only "4 records". Tick them again. |
| [x] | 5.20 | The year picker → **2025**; then **Custom dates** from 1 Mar 2026 to 31 Mar 2026 | 2025: "No records in this period." March: the 10 Mar fill-up and the 20 Mar job only. Back to **All time**. |
| [x] | 5.21 | **Print** | The print dialog. Its preview: white page, black text; no sidebar, top bar, picker, chips, ticks, or Print button; the van's details at the top, the records, the totals; a record not split across pages. |
| [x] | 5.22 | In the dialog: **Save as PDF** (Chrome: Destination; Safari: PDF ▾); open the PDF | The same pages as the preview; page numbers in the footer if the dialog's "Headers and footers" is on. |
| [x] | 5.23 | **Phone**: the van's Service history → **Print** (Safari: Share → Print) | The print preview is the clean page too. |
| [x] | 5.24 | **Desktop app**: Tailscale **off** (offline); Reports | Household costs from the copy: the van's 2026 row as in 5.4. |
| [x] | 5.25 | Offline: Report van → Costs, Fuel trends, Service history | The same figures as 5.9 to 5.18. |
| [x] | 5.26 | Offline: Service history → **Print** | The Mac's print dialog opens (from the app window), with the clean page; **PDF ▾ → Save as PDF** saves it. Tailscale on. |
| [x] | 5.27 | **Mac browser**: a new tab on the **test server** (`https://…:8443`); wait for the page to load | The tab's icon is the gauge on an **orange** tile (reload once if the browser showed the blue one from before). |
| [x] | 5.28 | A tab on the household's **own** server (`https://…`, no `:8443`) | The **blue** icon. |
| [x] | 5.29 | **Phone**, the test server in Safari: Share → **Add to Home Screen** | The home-screen icon is orange. Remove it afterwards. |

**Milestone 5 also checks, in the automated tests:** running costs by year and category with other currencies apart, an event's local year, corrections, the first year with readings, Ownership with a withdrawn sale, the meter chosen (odometer, else hours, never a trip meter), cost per mile, km, and hour; Household costs on the server (who sees what, rows by group then name, totals, the years offered, archived vehicles only with costs); the chart pieces (round axis steps, tick text, a label moving off the average's, month labels thinned); the columns' scale; fill prices in each volume unit, months with no fill-ups, economy by year; the service history's list, periods, and Include ticks; the test server's icons, and the orange PNGs matching their SVG.

**Not by hand:** a household with hour meters, send-outs, and several currencies at once (the tests cover each; the van has one of each kind that matters); printing on Windows or Linux (the desktop app is built for the Mac).

## Milestone 6: Import and export

**Before this section:** milestone 5's **`Report van`** with its records as logged there, unchanged. Have **Numbers** on the Mac, and about 20 minutes with SSH to the NAS for 6.26 to 6.29 (the test server is set up afresh and restored). Downloads go to the Mac's **Downloads** folder; keep every file this section makes until its end, then delete them (a vehicle file or backup isn't encrypted).

**Intended behavior:**
- **⬇ Export ▾** on a vehicle's page, for **anyone who can see it**: **Fuel-ups (.csv)**, **Jobs (.csv)** (a row per task), **Costs by year (.csv)**; and **Vehicle file (.zip)…** for those with the **Export the vehicle as a file** permission (Maintainers and Admins, in Maintainer mode or above, and custom roles that tick it). The desktop makes them offline too, from its copy.
- **CSV:** the person's units in the headings, money a plain number beside a Currency column, dates local with a Time zone column; text that looks like a formula stays text (a `'` in front).
- **Manage → Backup and import** (the household's Admin, Admin mode): **Back up the household** (made on the server, the newest 3 kept, downloaded once ready), **Import a vehicle** in three steps (the file; People; Group), and **Restore a backup** (in red) in four steps: what would be lost, a backup of now downloaded first, then two typed sentences. A restore gives the server a new database ID and signs everyone out; people already on the server keep their passwords, others get temporary ones, shown once.
- **A fresh server** can be restored while setting it up, with its setup code.

| Done | # | Step | Expected result |
|---|---|---|---|
| [x] | 6.1 | **Mac browser**, `admin`, **Admin mode**: `Report van` → **⬇ Export ▾** | **Fuel-ups (.csv)**, **Jobs (.csv)**, **Costs by year (.csv)**, **Vehicle file (.zip)…**. |
| [x] | 6.2 | **Fuel-ups (.csv)** | "Making the spreadsheet…", then "Saved Report van fuel-ups <today>.csv." The file is in Downloads. |
| [x] | 6.3 | Open it in **Numbers** | One table. Headings: Date, Time, Time zone, Odometer (mi), Fuel (gal), Cost, Currency, Price per gal, Full tank, Missed a fill-up before, Highway (%), Towing (%), Hauling (%), Economy (mpg), Notes. Three rows, oldest first (the reading isn't one): 2026-01-10, 10100, 10, 40, USD, 4, Yes, …, no economy; 2026-03-10, 10400, 12, 54, USD, 4.5, …, economy **25**; 2026-04-05, 10700, 8, 50, **CAD**, 6.24, …, economy **37.5**. Numbers are numbers (right-aligned), the time zone is yours (e.g. `America/New_York`). |
| [x] | 6.4 | **Jobs (.csv)**; open it | Headings: Date, Time, Time zone, Odometer (mi), Kind, Done by, Task, Labor (h), Labor cost, Parts, Parts cost, Currency. One row: 2026-03-20, 10450, Maintenance, your display name, **Oil change**, (empty), 45, **Oil filter (PF-48) × 1**, 15, USD. |
| [x] | 6.5 | **Costs by year (.csv)**; open it | Headings: Year, Fuel, Maintenance & repairs, Send-outs, Total, Currency, Distance (mi), Cost per mi, Records. Rows: **2026**, 94, 60, 0, 154, USD, 700, 0.22, 4; **2026**, 50, 0, 0, 50, **CAD**, then empty; **2025**, 0, 0, 0, 0, USD, empty, empty, 1. The same figures as Reports → Costs (5.11). |
| [x] | 6.6 | `Test truck`: log a fuel-up with the notes `=2+3, "top tier"`; then its **Fuel-ups (.csv)**, opened in Numbers | The new row's Notes cell is the text `'=2+3, "top tier"` (with the `'`), not 5, and the comma didn't split it into two cells. |
| [x] | 6.7 | Settings → your units: kilometers, liters, L/100 km; `Report van` → **Fuel-ups (.csv)** again; then put miles, US gallons, mpg back | Headings say Odometer (km), Fuel (L), Price per L, Economy (L/100 km); the March fill-up: 16737.2, Fuel 45.42, Economy 9.4. |
| [x] | 6.8 | **Phone**, Sam (Driver): `Report van` → **⬇ Export ▾** → **Costs by year (.csv)** | The menu has the three spreadsheets and **no** Vehicle file. Safari downloads the file (Downloads, or the ⬇ in the address bar); it opens in a preview with the same rows as 6.5. |
| [x] | 6.9 | **Mac browser**, `admin`, **Driver mode**: `Report van` → **⬇ Export ▾** | Only the three spreadsheets (the vehicle file is a Maintainer's). Back to Admin mode. |
| [x] | 6.10 | **⬇ Export ▾** → **Vehicle file (.zip)…** | "Export Report van", "Every record, meter, schedule, *squawk* (your word) and document of this vehicle, in one .zip." **Photos and documents** ticked; **Originals (as taken)** and **Exact locations (coordinates)** not, each with its note. |
| [x] | 6.11 | **⬇ Export** | "Making the file…", then "Saved Report van <today>.zip.", and "The file isn't encrypted…". **Close**. |
| [x] | 6.12 | **Desktop app**, `admin`: let it sync; Tailscale **off** (offline); `Report van` → **⬇ Export ▾** → **Vehicle file (.zip)…** → **⬇ Export** | The Mac's Save dialog, the name suggested; save it as `Report van offline.zip`. Saved; if photos weren't downloaded to this computer, "N files weren't here, so they were left out." |
| [x] | 6.13 | Offline: **Jobs (.csv)** | The Save dialog; the same row as 6.4. Tailscale on. |
| [x] | 6.14 | **Mac browser**, Admin mode: Manage → Roles → **+ Add role** `Chauffeur`: tick **Log fuel-ups** and **Export the vehicle as a file** → Save; Users → Sam → **+ Add role** → Chauffeur on `Report van` | "Its holders pick Driver or Maintainer mode." Sam's row shows it. |
| [x] | 6.15 | **Phone**, Sam: refresh; **Maintainer** mode; `Report van` → **⬇ Export ▾** | **Vehicle file (.zip)…** is there; exporting it downloads `Report van <today>.zip`. In **Driver** mode it isn't in the menu. |
| [x] | 6.16 | **Mac browser**: delete the **Chauffeur** role | Gone, and Sam's van role with it (Sam keeps Driver on all vehicles). |
| [x] | 6.17 | Manage → **Backup and import** (Admin mode) | Three sections: **Back up the household**, **Import a vehicle**, and **Restore a backup** in red. In Driver mode, Manage has no Backup and import. |
| [x] | 6.18 | **Import a vehicle** → **Choose a vehicle file (.zip)…** → `Report van <today>.zip` (from 6.11) | "Step 1 of 3": Report van, its records, files and people, "Exported … by version …". "This vehicle is already on this server, so it can only be imported as a copy." **Import as a copy** ticked and fixed; the copy's name `Report van (imported)`. |
| [x] | 6.19 | **Next** | "Step 2 of 3", **People**: you, linked to your own account. **Next**. |
| [x] | 6.20 | Step 3: **Put it in** a group → **Import** | "Importing…", then "Imported." **Open the vehicle**: `Report van (imported)` with the same records (Fuel tab: the same 25.0 and 37.5 mpg); its Costs report the same as the van's. |
| [x] | 6.21 | Delete `Report van (imported)` (Setup → delete) | Gone; `Report van` untouched. |
| [x] | 6.22 | Users → **Add user** `jordan`, `Jordan`, **Driver** on all vehicles (note the temporary password); then **+ Add vehicle** `Moved van` (a car, odometer in miles) | Both saved. They're **not** in the backup made next; they come back in 6.32. |
| [x] | 6.23 | **Back up the household**: leave originals off → **Make a backup** | "Making the backup…", then "household-<date>.zip is ready (… MB)." **Download it**: "Downloading…", "Downloaded." The file is in Downloads. "The last backup was made …" shows today. |
| [x] | 6.24 | **Import a vehicle** → choose that backup | "This is a backup of a whole household, not a vehicle file." |
| [x] | 6.25 | **Phone**, private window: sign in as `jordan` (choose a password); `Moved van` → log a **Reading** `500` and a **Fuel-up** at `620`. **Mac browser**: `Moved van` → log a **Reading** `700`; then **⬇ Export ▾** → **Vehicle file (.zip)…** → **⬇ Export** | `Moved van <today>.zip` in Downloads, naming you and Jordan. |
| [x] | 6.26 | **Set the test server up afresh** over SSH: stop it, set its database aside, start it, get the setup code: <br>`cd /volume1/docker/vehicle_manager_test`<br>`sudo docker compose stop`<br>`sudo mkdir -p data/before-6`<br>`sudo mv data/vehiclemanager.sqlite data/vehiclemanager.sqlite-wal data/vehiclemanager.sqlite-shm data/before-6/`<br>`sudo docker compose start`<br>`sudo docker logs --since 5m vehiclemanager-test 2>&1 \| grep -i "setup code"` | The log shows `database open` with `created=true`, and a setup code. (A missing `-wal` or `-shm` file in `mv` is fine.) |
| [x] | 6.27 | **Mac browser**, the test server: the setup screen → type the setup code → **Restore from a backup instead** | "Restore from a backup": "Put a household backup onto this new server. Everyone in it gets a temporary password, shown once." |
| [x] | 6.28 | Choose the backup from 6.23 → **Restore** | "Restoring…", then "Restored." and the **temporary passwords**, one for each person not turned off (you and Sam; not Jordan, who came after the backup, nor milestone 4's disabled `alex` and `pat`), shown once. Copy yours and Sam's. **Sign in**. |
| [x] | 6.29 | Sign in as `admin` with your temporary password | Asked to choose a new password; then the Garage has every vehicle but `Moved van`; `Report van`'s photos, records, and reports as before; your units and the theme as you chose them. Messages, Settings → Household: as before. Jordan isn't in Users. |
| [x] | 6.30 | **Desktop app**: open it | "Syncing stopped: the server's database changed (it was reset, or it's another server). This computer's copy is kept." (or "the server no longer knows this computer"). **Use this server** (and sign in again if asked): its copy downloads again from the restored server. |
| [x] | 6.31 | **Phone**: sign in as `sam` with Sam's temporary password | A new password chosen; Sam sees the vehicles as before. |
| [x] | 6.32 | **Mac browser**, Admin mode: **Import a vehicle** → `Moved van <today>.zip` (6.25) | Not refused (the van isn't here): **Import as a copy** not ticked. **Next**: People: you, linked to yourself; **Jordan**, suggested **A new account** ("…no password and no role…"). **Next**, a group, **Import**: "Imported." and "New accounts: Jordan." |
| [x] | 6.33 | `Moved van`; Users | The van with its three records (two logged by Jordan, one by you). Jordan is in Users with no role. |
| [x] | 6.34 | Import `Moved van <today>.zip` again | "This file was already imported here. Import it as a copy instead." Cancel. |
| [x] | 6.35 | **Restore a backup** → **Choose a backup (.zip)…** → the backup from 6.23 | "Step 1 of 4": what it holds, what's here now, and "Not in the backup, so lost: 1 vehicle, 3 records" (`Moved van`) and "Not in the backup, so their accounts go: Jordan". |
| [x] | 6.36 | **Next** | "A backup of now": it's made, then **Download it**; "Next stays off until the backup of now is downloaded." **Next** is off. |
| [x] | 6.37 | **Download it** | Downloaded (a second `household-<date>.zip`, larger: it has `Moved van`). **Next** comes on. |
| [x] | 6.38 | Step 3: type `I am about to overwrite everything` → **Next** | Refused: "Type each sentence as it's shown." |
| [x] | 6.39 | Type `i am about to overwrite everything in this database` (lower case, no full stop) → Next; step 4: `Yes, I want to delete all of the data and write new data.` | Both accepted. **Replace everything** comes on. |
| [x] | 6.40 | **Replace everything** | "Restoring. Keep this page open.", then "Restored. Everyone has been signed out." No temporary passwords: everyone the backup holds already has a password here (from 6.28), so keeps it. **Sign in** with the password from 6.29. |
| [x] | 6.41 | Look around; the **phone** | `Moved van` is gone, Jordan is gone from Users; everything else as in 6.29. The phone is signed out; Sam signs in with the password from 6.31. The desktop says syncing stopped again (as 6.30); **Use this server**. |
| [x] | 6.42 | Over SSH: `ls -l data/backups/` in the test server's folder | The backups from 6.23 and 6.36 (`household-<UTC time>.zip`), and a `snapshot-<UTC time>.sqlite` from just before each restore (6.28 and 6.40). (The server keeps the newest 3 backups; the tests check the rotation.) |
| [x] | 6.43 | **Put the test server back** as it was before 6.26: <br>`sudo docker compose stop`<br>`sudo mkdir -p data/replaced-6`<br>`sudo mv data/vehiclemanager.sqlite data/vehiclemanager.sqlite-wal data/vehiclemanager.sqlite-shm data/replaced-6/`<br>`sudo mv data/before-6/* data/`<br>`sudo docker compose start` | `created=false`; the old data, with its own database ID; sign in again if asked; sign in with your password from before 6.26. On the desktop, **Use this server** once more. Delete `data/before-6`, `data/replaced-6`, and this section's files in Downloads. |

**Milestone 6 also checks, in the automated tests:** the archive format (round trips, a newer version refused, upcasting, every reference resolving, the frozen sample, coordinates left out); who may export (a Driver refused, a custom role with the permission only in Maintainer mode); a vehicle file's contents with each option, and files left out offline; importing (a vehicle moved between servers, already here then as a copy, the same file twice, people linked and made, a damaged file, a wrong hash, a path outside `files/`, a newer format, a zip bomb, each refused with nothing written); backups (their contents with no password, the newest 3 kept), restoring onto a fresh server and over one in use through every gate (out of order, mistyped, without the download), passwords kept and made, a new database ID, a damaged backup changing nothing; CSV quoting, line ends, the byte-order mark, the formula guard, and each file's headings and rows in each unit and another currency.

**Not by hand:** a backup of many gigabytes (streamed both ways; the tests and the limits cover it); a damaged or hostile `.zip` (the tests make them); restoring while setting up from the desktop app (the same server path as the browser); a CSV in Excel (no Excel on the Mac; the byte-order mark is what Excel needs, and the tests check it).

## Milestone 7: Standalone mode

**Before this section:** about 40 minutes, the Mac, SSH to the NAS for 7.18 and 7.26 (the test server is set up afresh, then put back), and a picture on the Mac to attach. **The desktop app signs out of the test server in 7.1**, so its copy of the test server's records is deleted (it downloads again when you sign back in). The packages don't hold the server program yet (milestone 10), so the app is started from Terminal with it named. In the repository, on `dev`, after the bundle in Setup:

```sh
scripts/desktop/standalone-server.sh --test-timers
```

**"Start it standalone"** below means, in that Terminal, from the repository's folder:

```sh
VEHICLEMANAGER_STANDALONE_SERVER="$PWD/target/standalone/vehiclemanager-server" VEHICLEMANAGER_TEST_MINUTES=2 "$PWD/target/dx/app/bundle/macos/macos/Vehicle Manager.app/Contents/MacOS/vehiclemanager"
```

Its records live in `~/Library/Application Support/vehiclemanager/standalone/` (Finder: Go → Go to Folder…).

**Intended behavior:**
- **This computer only** in the sign-in card's SERVER list: the desktop runs the server program beside it, on 127.0.0.1 only, from the next start. It's set up as the Admin with no setup code to type; then "There's no second copy anywhere", once.
- **Snapshots** each day it's used and before each update, the newest 7, in `standalone/data/snapshots/`. The server stops when the app quits.
- **Export backup…** (account menu, Admin mode): the household backup saved where you choose. **A message** for the Admin after 30 days with no backup downloaded (2 minutes with test timers), with Export backup… in it.
- **Move to a server…** (account menu, Admin mode): onto a freshly set-up server with its setup code; everyone gets a temporary password there. **Settings → This computer's records** removes what's left here, once the app uses the server.

| Done | # | Step | Expected result |
|---|---|---|---|
| [x] | 7.1 | **Desktop app**, signed in to the test server: account menu → **Sign out** | The sign-in card. Its SERVER list has the test server and **This computer only**, "No server: records stay on this computer". |
| [x] | 7.2 | **This computer only** | "Saved. Quit and reopen the app to use this computer only." Quit the app. |
| [x] | 7.3 | Tailscale **off**; **start it standalone** | "Set up this computer", "You're the Admin. Your records stay in this computer's data folder.", and that the computer's disk encryption protects them. No setup code to type, no Back. **Restore from a backup instead** is there. |
| [x] | 7.4 | Name `Jordan`, username `jordan`, a password → create | "There's no second copy anywhere": the snapshots, and Export backup… with its reminder. **Got it**; then choose a PIN, as on any desktop. |
| [x] | 7.5 | **+ Add vehicle** `Home car` (a car, miles); log a **Fuel-up** at `1000` with the picture attached, and a **Reading** `1100` | Both saved, the photo shown. No offline banner, though Tailscale is off. |
| [x] | 7.6 | Diagnostics → the log viewer, area **Standalone server** | "server program started" and "this computer's server is listening", among the server program's own lines (its start, its database opened). No setup code anywhere in the log. |
| [x] | 7.7 | Account menu | **Lock now**, then **Export backup…** and **Move to a server…**. |
| [x] | 7.8 | In **Driver mode**: **Export backup…** | "Export backup", what it saves, and "Exporting a backup needs Admin mode." **Switch to Admin mode…** asks for the PIN or password; then the dialog has **Make a backup**. **Close**. |
| [x] | 7.9 | **Admin mode** (test timers end it after 2 idle minutes: switch back when needed); 2 minutes after 7.3, **Messages** | **Time to export a backup**, a Warning: "Your records are only on this computer, and no backup has been exported for 30 days…", with **Export backup…**. (In Driver mode it isn't listed.) |
| [x] | 7.10 | **Export backup…** (the message's button) → **Make a backup** → **Download it** | The Save dialog; save it to Documents. "Downloaded." The file `household-<date>.zip` is there. **Close**. |
| [x] | 7.11 | Messages again (reload if it's still there) | The reminder is gone. About 2 minutes later a new one comes, unread. |
| [x] | 7.12 | Manage → **Backup and import** | Back up the household says when the last backup was made and "The last backup was downloaded <today>." |
| [x] | 7.13 | Finder: `standalone/data/` | `vehiclemanager.sqlite`, `last-build.txt`, `backups/` (with `last-downloaded.txt`), and `snapshots/` with at least one `snapshot-<UTC time>.sqlite` (with test timers the daily snapshot runs every 2 minutes). Leave it 15 minutes: never more than **7** snapshots. |
| [x] | 7.14 | Quit the app; in Terminal: `pgrep -fl vehiclemanager-server` | Nothing: the server stopped with the app. |
| [x] | 7.15 | **An update:** open `standalone/data/last-build.txt` in TextEdit, change its text to `0.0.0 test`, save; **start it standalone** | The app opens (unlock with the PIN) with `Home car` as before. `snapshots/` has a new snapshot from the moment it started; `last-build.txt` names this build again. |
| [x] | 7.16 | Quit; Tailscale **on**; open the app from Finder (no server program named) | It can't start this computer's server: it opens from its copy offline, or the sign-in card says "This computer's server program is missing. Install the app again." Quit; **start it standalone** again. |
| [x] | 7.17 | **Move to a server…** in **Driver mode** | "Moving needs Admin mode.", with **Switch to Admin mode…**. Switch. |
| [x] | 7.18 | **Set the test server up afresh** over SSH, as 6.26 but into `data/before-7`: <br>`cd /volume1/docker/vehicle_manager_test`<br>`sudo docker compose stop`<br>`sudo mkdir -p data/before-7`<br>`sudo mv data/vehiclemanager.sqlite data/vehiclemanager.sqlite-wal data/vehiclemanager.sqlite-shm data/before-7/`<br>`sudo docker compose start`<br>`sudo docker logs --since 5m vehiclemanager-test 2>&1 \| grep -i "setup code"` | `created=true`, and a setup code. |
| [x] | 7.19 | **Move to a server…**: the test server's address and a **wrong** code → **Move** | "Checking the server…", then "That setup code isn't right. The server's log shows it." Nothing else happened. |
| [x] | 7.20 | The right code → **Move** | Each stage in turn: Checking the server, Making a backup here, Copying the backup, Sending it to the server, Restoring it on the server; then "Moved." with **Jordan's temporary password**, shown once (copy it), and "Quit and reopen the app to use the server…". **Close**. |
| [x] | 7.21 | **Move to a server…** again, the same address and code | "Someone is already set up on that server…", pointing to vehicle files instead. Cancel. |
| [x] | 7.22 | **Mac browser**: the test server; sign in as `jordan` with the temporary password | Asked for a new password; then `Home car` with its fuel-up, photo, and reading. |
| [x] | 7.23 | Quit the desktop app; open it from **Finder** | The sign-in card, the test server chosen; sign in as `jordan` (the new password; **Use this server** if asked). `Home car` as on the browser. `pgrep -fl vehiclemanager-server` prints nothing. |
| [x] | 7.24 | Settings → **This computer's records** (under This device) | What's kept here, and that removing can't be undone; **Remove this computer's records…**. |
| [x] | 7.25 | **Remove this computer's records…** → type `REMOVE` → **Remove them** | **Remove them** stays off until `REMOVE` is typed. "Removed."; `standalone/` is gone in Finder; after reopening Settings the section is gone. Signed out, the SERVER list still offers This computer only, as on a first run (choosing it would start afresh with no records). |
| [x] | 7.26 | **Put the test server back** as it was before 7.18: <br>`sudo docker compose stop`<br>`sudo mkdir -p data/replaced-7`<br>`sudo mv data/vehiclemanager.sqlite data/vehiclemanager.sqlite-wal data/vehiclemanager.sqlite-shm data/replaced-7/`<br>`sudo mv data/before-7/* data/`<br>`sudo docker compose start` | `created=false`. Desktop and browser: sign in as `admin` (**Use this server** on the desktop if asked). Delete `data/before-7`, `data/replaced-7`, and the backup in Documents. |

**Milestone 7 also checks, in the automated tests:** only `VEHICLEMANAGER_STANDALONE=1` turns standalone mode on; a non-loopback address refused; the setup code taken from the app and no other; the snapshot rules (first start, the same build, another build, 7 kept); the program found or missing, the lock held by one app, the port kept or moved with its pairing; choosing this computer keeping one port and entry; the reminder's rule (never, 29 and 30 days, after a download, only standalone, test timers); the download noted across a restart; each move refusal; switching and removing (refused while in use). Two tests run the real server program (`cargo test -p app --features desktop --lib -- --ignored`, with the program named): setting up with the app's code, and a whole move onto a fresh server.

**Not by hand:** Windows (the server program isn't packaged for it until milestone 10); a computer off for days (the daily snapshot runs at the first start after); another program taking the saved port (the tests move it); moving a household of many gigabytes (streamed both ways, as 6e's backups).

## Milestone 8: Importing past fuel-ups

**Before this section:** about 30 minutes, the Mac (desktop app and Numbers), and the phone for 8.2. The test server's `:dev` image must hold place data **2026-12-15** (milestone 8's image does). It uses a **new vehicle, `Import truck`** (a truck, miles), not `Test truck`, so its readings are only the file's and the results below are certain. Make the spreadsheet first, in **Numbers**: one table on a sheet named `Log`, with these headings and rows (leave the empty cells empty):

| Date | Odo | Gal | Total $ | Town | Notes |
|---|---|---|---|---|---|
| 3/14/2025 | 48,210 | 11.2 | $41.20 | Asheville, NC | first |
| 3/29/2025 | 48530 | 12.0 | 45.10 | Charlotte, NC | |
| 4/12/2025 | 48890 | 11.5 | 43.70 | Springfield, MA | |
| 4/20/2025 | 48100 | 10.8 | 40.00 | Asheville, NC | |
| 5/2/2025 | 49250 | about 12 | 44.00 | Asheville, NC | |
| 5/16/2025 | 49610 | 12.3 | 46.10 | Nowhereville, NC | |
| | 49980 | 11.9 | 44.90 | Asheville, NC | |
| 6/14/2025 | 50340 | 12.6 | 47.00 | | |

The bad rows: **5** (odometer lower than row 4's), **6** (gallons not a number), **7** (no such town), **8** (no date), **9** (no town). Export it twice (File → Export To): **CSV** (`Log.csv`) and **Excel** (`Log.xlsx`). Then make a second copy with a sheet added, `Other`, holding a table headed `Date, Gallons` with one row (`1/5/2025, 9`), and export it as `Two sheets.xlsx`.

**Intended behavior:**
- **⬆ Import fuel-ups…** on the vehicle's Fuel tab, above the economy, for a Maintainer on the vehicle in Maintainer mode or above; off while offline (the server reads the file).
- **① The file:** CSV or `.xlsx`, up to 20 MB and 20,000 rows; a sheet chooser for a workbook with several sheets.
- **② The columns:** each column's heading, first values, **Import as** (suggested from the heading, changeable), and a unit for distances and fuel. For every row: the date order (found from the dates, or asked), the currency, full tank, the time for rows with only a date (noon), and the place for rows with none or none found (none, a saved place, or a town typed).
- **③ The check:** how many are ready and the dates they span, the places matched, and each row that won't go in, with why; runs of rows already here share one line. **Fix…** corrects a row by hand; **Check again**. **Import N fuel-ups**.
- **④ Done:** how many were imported, **⬇ The rows not imported (.csv)** (the file's columns plus "Why not imported"), **Open Fuel**. Imported fuel-ups are finalized, logged by you, marked "imported", and in the economy and reports.

| Done | # | Step | Expected result |
|---|---|---|---|
| [x] | 8.1 | **Desktop app**, `admin` in **Maintainer mode**: **+ Add vehicle** `Import truck` (a truck, miles); its **Fuel** tab | **⬆ Import fuel-ups…** above the economy. In **Driver mode** it's not there. Back to Maintainer mode. |
| [x] | 8.2 | **Phone**, Sam (Driver) on `Import truck` (give Sam the Driver role on it first): the Fuel tab | No **⬆ Import fuel-ups…**. |
| [x] | 8.3 | **Desktop**, Tailscale **off**: the Fuel tab | The button is there but off (it needs the server). Tailscale **on**. |
| [x] | 8.4 | **⬆ Import fuel-ups…** | "Import fuel-ups", that it takes a CSV or an Excel workbook (and to export from Numbers first), **Choose a file…**, "CSV or .xlsx, up to 20 MB and 20,000 rows". |
| [x] | 8.5 | **Choose a file…** → `Log.csv` | "Step 2 of 3", "8 rows". Each column with its first values; **Import as**: Date → Date; Odo → Odometer, unit mi; Gal → Fuel amount, unit gal; Total $ → Cost (total); Town → **City**; Notes → Notes. Dates are written month/day/year "(found from the dates)". Currency USD, full tank on, time 12:00, place "None: leave those rows out". |
| [x] | 8.6 | Set Date's **Import as** to "(not imported)" | **Next** is off: "Some columns still need choosing." Set it back to Date. Set Notes to **Date** too: "Each thing can come from one column only." Set Notes back to Notes. |
| [x] | 8.7 | **Next** (Town still City) | "Step 3 of 3". Places: **0 of 4 found** ("Asheville, NC" isn't a city's name): every row with a town and a date is "No town by this name was found…". **Back**. |
| [x] | 8.8 | Town → **City, state** → **Next** | **3 fuel-ups ready to import**, from 3/14/2025 to 4/12/2025. Places: **3 of 4 found** (open the list): Asheville, NC → Asheville, North Carolina (4 rows), Charlotte, NC → Charlotte, Springfield, MA → Springfield, Massachusetts (not Illinois), Nowhereville, NC → not found. **5 rows won't be imported:** Row 5: Odo: "That reading doesn't fit…"; Row 6: Gal: Not a number; Row 7: No town by this name was found…; Row 8: Date: No date; Row 9: No place: choose one for the rows without. Each with **Fix…**. |
| [x] | 8.9 | Row 6 → **Fix…** | "Row 6, as it will be read": each cell under the file's headings. Change Gal `about 12` to `12.1` → **Check again** <br>**4 fuel-ups ready**, to 5/2/2025; "1 row corrected by hand"; row 6 gone from the list. |
| [x] | 8.10 | **Back**; Place, for rows with none or none found → **A town I type**: City or town `Asheville`, State or province `NC`, Country code `US` → **Next** | **6 ready**, to 6/14/2025: rows 7 (town not found) and 9 (no town) take Asheville; the fix from 8.9 is kept. **2 rows won't be imported:** rows 5 and 8. |
| [x] | 8.11 | **Import 6 fuel-ups** | "Importing…", then "Imported 6 fuel-ups.", "They're on the Fuel tab and in the reports, finalized, marked as imported.", **⬇ The rows not imported (.csv)** with its note, **Open Fuel**. |
| [x] | 8.12 | **⬇ The 2 rows not imported (.csv)** → save to Documents | "Saved." The file `Import truck fuel-ups not imported.csv`. Open it in Numbers: rows 5 and 8 under the file's six headings, plus **Why not imported** ("That reading doesn't fit…", "No date"). |
| [x] | 8.13 | **Open Fuel** | The panel closes; the timeline has the 6 imported fuel-ups, newest first, each finalized with "imported", logged by `admin`, at noon, in Asheville, Charlotte, or Springfield. Row 2's note "first" is on its fuel-up; its cost $41.20. The economy has mpg between full fill-ups; spot-check one: 3/29, 48530 − 48210 = 320 mi on 12.0 gal ≈ 26.7 mpg. |
| [x] | 8.14 | Open one imported fuel-up | Its place, odometer 48,210 (or the row's), 11.2 gal, $41.20; the source says imported. It can be edited like any other. |
| [x] | 8.15 | In Numbers, fix the downloaded file: the 48100 row's Odo → `48950`, the empty date → `5/30/2025`; export it as CSV and import it (Town → City, state; Why not imported → "(not imported)" if it isn't already) | **2 fuel-ups ready**, then imported. The timeline has all 8 in date order. |
| [x] | 8.16 | Import **`Log.csv` again**, as in 8.8 (no fix, no place for rows without) | **0 ready.** One line "Rows 2–4: Already here: a fuel-up on this day with this odometer reading", then rows 5 to 9 as in 8.8. **Cancel**: nothing was written. |
| [x] | 8.17 | **⬆ Import fuel-ups…** → `Two sheets.xlsx` | A **Sheet** chooser: Log and Other. Log's columns as in 8.5; the dates arrive as dates (`2025-03-14`), which every order reads, so the date order says "Every date could be read more than one way" though any choice gives the same dates (note it). Choose **Other**: its two columns, Date and Gallons → Fuel amount. Back to **Log**; **Cancel**. |
| [x] | 8.18 | Import **`Log.xlsx`** onto a second new vehicle `Import van` (miles) with Town → City, state and Place for rows without → a **saved place** (from the list) | Without a fix this time: **5 ready**, rows 7 and 9 at the saved place; rows 5, 6, 8 won't be imported. **Import 5 fuel-ups**; they're on `Import van`'s Fuel tab, none on `Import truck`'s. |
| [x] | 8.19 | **Reports** for `Import truck`, March to June 2025 | The fuel-ups imported, their total gallons and cost, and the economy, as for any fuel-ups. |
| [x] | 8.20 | The **phone**, Sam: `Import truck`'s Fuel tab | The imported fuel-ups (synced like any others). |
| [x] | 8.21 | Container logs: `sudo docker logs --since 30m vehiclemanager-test 2>&1 \| grep -i "fuel"` | Counts, row numbers and IDs only: no town, note, or amount from the file. |
| [x] | 8.22 | Clean up: archive or delete `Import truck` and `Import van`; delete the spreadsheets and the downloaded CSVs | Gone. |

**Milestone 8 also checks, in the automated tests:** reading CSV (quotes, line ends, the byte-order mark, comma, semicolon, or tab, Latin-1) and workbooks (dates, two sheets); the limits (20 MB, 20,000 rows, 200 MB unpacked) and an unreadable file, each refused with nothing written; the headings suggested (the app's own Fuel-ups CSV round-trips onto another vehicle); every kind of cell and each date order, and the ambiguous case; each row problem kept out with the rest imported; a row fixed by hand; the same file twice; readings out of order with records already there; who may import (a Driver, a Maintainer outside Maintainer mode); the rows-not-imported CSV; places by name against the test map and the real place data (Asheville, Springfield in MA and IL, Winston Salem, Montreal, Zurich, Paris).

**Not by hand:** a file near the limits, or a damaged or hostile workbook (the tests make them); a date order that must be asked (every day 12 or under: the tests cover it); Excel itself (no Excel on the Mac; Numbers' `.xlsx` is what's used here).

## Milestone 9: Help in the app

**Before this section:** about 25 minutes, the Mac (the desktop app and a browser) and the phone's browser. `admin` (the household's Admin) and Sam (Driver). `Test truck`, with a few fuel-ups and a maintenance schedule. For 9.17, `Log.xlsx` from milestone 8 (or any workbook whose Date column holds real dates).

**Intended behavior:**
- **Help** is last in the sidebar (and the phone's menu), for everyone, in every mode, offline too: the pages are built into the app. Five topics: **Fuel economy** (shown first), **Due soon and warnings**, **Roles and modes**, **Importing and backups**, and **Formulas**.
- **Wide window:** the topics in a column beside the page, as Settings. **Narrow window:** the list of topics; each opens alone with **← Help**.
- **Pages** have headings, paragraphs, lists, tables, bold, and `code`. A link to another topic opens it in the app; nothing on a page runs as HTML.
- **ⓘ** shows a short summary in a popover beside it, closing on a click outside it or Escape; **More in Help →** opens the topic's page in a **panel over the screen**, closing on ✕, a click outside it, or Escape, and what's typed behind it stays. Links in the panel change its page.
- **The ⓘs:** Filled to full and Missed a fill-up on the fuel-up form; the Fuel tab's Economy by stretch; Due & squawks (after its filters); a requirement's Due when, whichever comes first; beside the mode menu; the Roles screen; a person's Roles in Users; Back up the household, Restore a backup, and Import a vehicle; Import fuel-ups' first step; Export backup… (standalone only).
- **The formula box's Full guide →** opens Formulas in the panel, not GitHub.
- **An `.xlsx`'s dates** (written-out dates, which every order reads alike) no longer ask for the date order: "(found from the dates)".

| Done | # | Step | Expected result |
|---|---|---|---|
| [ ] | 9.1 | **Desktop app**, `admin` in **Driver mode**: the sidebar | **Help** last, with a ⓘ-like question-mark icon. |
| [ ] | 9.2 | **Help** | The top bar says Help; the topics in a column (Fuel economy marked), its page beside them. The address is `/help`. |
| [ ] | 9.3 | Each topic in turn | Each page opens beside the list, starting with its title. Due soon and warnings has the table of steps (OK to Overdue) with borders; Roles and modes the table of roles; Formulas both its tables, scrolling sideways on their own if the window is narrow. Bold and `code` show as such; no `**`, `#`, or `|` left showing. |
| [ ] | 9.4 | Fuel economy → the link **Importing and backups** at the bottom | Importing and backups opens (`/help/importing-and-backups`). The browser's back (or the desktop's) returns to Fuel economy. |
| [ ] | 9.5 | Reread each page against the app | Every screen, button, and setting named is there under that name; nothing described works differently. Note anything that doesn't match. |
| [ ] | 9.6 | **Tailscale off**: Help, and two topics | The pages still open (built in). Tailscale **on**. |
| [ ] | 9.7 | **Phone**, Sam: the menu → **Help** | The list of topics alone. Tap Due soon and warnings: its page alone, with **← Help** at the top; the tables scroll sideways inside the page, not the whole screen. **← Help** returns to the list. |
| [ ] | 9.8 | **Phone**, Sam: `Test truck` → **+ Log** → Fuel-up. Type a volume and a price, then tap the **ⓘ** beside **Filled to full** | A popover beside the ⓘ: "Filled full: the tank was filled until…", and **More in Help →**. It stays on the screen. Tap outside it: it closes, and nothing else happened (the tap didn't press what was under it). |
| [ ] | 9.9 | The ⓘ beside **Missed a fill-up** → **More in Help →** | The popover closes; Fuel economy opens in a panel over the form. Its **Importing and backups** link changes the panel's page. ✕ closes it: the volume and price typed are still there. Cancel the fuel-up. |
| [ ] | 9.10 | **Desktop**, a fuel-up form: open an ⓘ, then press **Escape**; then **More in Help →**, and **Escape** again | Escape closes the popover; Escape closes the panel. Cancel the fuel-up. |
| [ ] | 9.11 | `Test truck`'s **Fuel** tab: the ⓘ beside **ECONOMY BY STRETCH** | Its summary (stretches, averages, gaps); **More in Help →** opens Fuel economy. |
| [ ] | 9.12 | **Due & squawks**: the ⓘ after the filters | Its summary (the steps, open squawks under the household's word); More in Help → Due soon and warnings. |
| [ ] | 9.13 | Maintainer mode: `Test truck` → Maintenance → **Set up** → a requirement: the ⓘ beside **DUE WHEN, WHICHEVER COMES FIRST** | Its summary; More in Help → Due soon and warnings. Close without saving. |
| [ ] | 9.14 | The ⓘ beside the **mode menu** (top right), on the desktop and on the phone | Its summary opens leftwards and stays on the screen on both; More in Help → Roles and modes. The mode menu still opens and works. |
| [ ] | 9.15 | Admin mode: **Roles**, the ⓘ after the intro; **Users** → a person → the ⓘ beside **ROLES** | Each summary; each More in Help → Roles and modes. |
| [ ] | 9.16 | Admin mode: **Backup and import**: the ⓘs beside **Back up the household**, **Import a vehicle**, and **Restore a backup** | Each summary; each More in Help → Importing and backups. |
| [ ] | 9.17 | Maintainer mode: `Test truck` → Fuel → **⬆ Import fuel-ups…**: the ⓘ after the intro; then **Choose a file…** → `Log.xlsx` | The summary; More in Help → Importing and backups. Step 2: the date order says the dates' order was **found from the dates**, with no choice to make (milestone 8's 8.17 asked). **Cancel**. |
| [ ] | 9.18 | **Desktop**, a vehicle's Setup → **+ Calculated field**: type `cost ÷`, then **ⓘ How to write one** → **Full guide →** | Formulas opens in the panel inside the app (not a browser or GitHub). ✕: the formula `cost ÷` is still typed. Cancel. |
| [ ] | 9.19 | **Standalone** (if milestone 7's this-computer-only household is still on the Mac; else skip): account menu → **Export backup…** → the ⓘ after the intro | Its summary, inside the dialog; More in Help → Importing and backups opens over the dialog; ✕ returns to the dialog. |
| [ ] | 9.20 | The browser, signed in: type the address `/help/no-such-topic` | The list of topics (as `/help`), not an error. |
| [ ] | 9.21 | Desktop: Diagnostics, Minimum level **Debug**, after a few ⓘs and panels | "help panel opened" lines with the topic's name only; nothing else from the pages. |

**Milestone 9 also checks, in the automated tests:** the Markdown reader (headings, paragraphs, nested lists, tables, bold, code, links, escapes, unclosed marks as text; any text reads without panicking and keeps its words); every topic's page starts with its title, links only to topics or `https://`, and has whole table rows; every topic's title and every ⓘ's summary exist in English; every topic but Formulas has an ⓘ leading to it; a language without a page shows English; where links go (`javascript:`, `http:`, and unknown topics are only text); the Help routes and the sidebar (15 items, Help last, for everyone); dates that read alike in every order need no choice.

**Not by hand:** a translated page (only English exists); a page with HTML or a script in it (the reader never makes HTML, and the tests cover such text).

## Milestone 10: Desktop packages and signing

**Before this section:** about 40 minutes.
- **What you need:**
  - **The Mac.**
  - **A Windows PC** for 10.10–10.13.
  - **A Linux computer** for 10.14–10.17: Ubuntu 24.04 or newer, or a current Fedora; a virtual machine is fine.

  Each must reach the test server over Tailscale. Without a Windows or Linux computer, mark its steps skipped and say so in the notes; the workflow's own smoke test still installs and starts the Linux packages.
- **Signing set up** (`docs/releasing.md`, "Signing the Mac package"), and **the signed run on `dev` from the Setup**, with its `desktop-packages` artifact downloaded and unzipped in Downloads.
- **10.3 and 10.4 are the app's first opening.** If the Setup already installed it, drag Vehicle Manager from Applications to the Trash, and download the artifact again: a fresh download is checked by the Mac again.
- **The desktop app signs out of the test server in 10.7**, so its copy of the test server's records is deleted (it downloads again when you sign back in).

**Intended behavior:**
- **One artifact, `desktop-packages`:**
  - four packages named `vehicle-manager-<version>-…`: `macos-arm64.dmg`, `windows-x64-setup.exe`, `linux-amd64.deb`, and `linux-x86_64.rpm`;
  - a `SHA256SUMS` file that matches them.

  A release attaches the same files.
- **Inside every package:** the app (named Vehicle Manager, with its icon), the server program for standalone mode, and the place data. With no Terminal and no setup, **This computer only** works, and places are suggested offline.
- **The Mac package** (Apple Silicon) is signed with the Developer ID and notarized. It opens with only the Mac's usual "downloaded from the Internet" question: never "can't be opened" or "unidentified developer".
- **The Windows setup** is unsigned until its certificate is bought, so Windows warns first: **More info → Run anyway**.
- **The Linux packages** install their dependencies with the system's own tool, and add a menu entry.

| Done | # | Step | Expected result |
|---|---|---|---|
| [ ] | 10.1 | GitHub → Actions → the Setup's **Desktop packages** run | Every job passed: Place data, Package (macos, windows, linux, fedora), the two smoke tests, and Packages and checksums. Package (macos) asked for the `release` environment's approval, and its log ends "the package is signed and notarized". |
| [ ] | 10.2 | Terminal, in the unzipped artifact's folder: `ls`, then `shasum -a 256 -c SHA256SUMS` | The four packages and `SHA256SUMS`, named with the version; each package `OK`. |
| [ ] | 10.3 | Double-click the `.dmg` | It opens with no warning: a window with **Vehicle Manager** (its icon) and **Applications**. Drag the app to Applications; eject the disk. |
| [ ] | 10.4 | Open **Vehicle Manager** from Applications | At most: "Vehicle Manager is an app downloaded from the Internet. Are you sure you want to open it?" → **Open**. Never "can't be opened", "Apple could not verify…", or "unidentified developer". The app opens; the Dock and the menu bar say **Vehicle Manager**. |
| [ ] | 10.5 | Terminal, in the repository on `dev`: `scripts/desktop/verify-macos.sh ~/Downloads/<the artifact's folder>/vehicle-manager-<version>-macos-arm64.dmg` | Each check passes. Both programs (`vehiclemanager`, `vehiclemanager-server`) are listed as "signed, hardened runtime, timestamped", then "the package is signed and notarized". |
| [ ] | 10.6 | Sign in to the **test server** as `admin` (with the PIN); **Diagnostics** → About | App: this version, its build naming the run's commit on `dev`. Server: the test server's. |
| [ ] | 10.7 | Account menu → **Sign out**; **This computer only**; quit; Tailscale **off**; open the app from **Applications** (no Terminal) | "Set up this computer": the server program inside the app started. If milestone 7's household is still here, it opens instead (unlock with its PIN). Otherwise set up `Jordan`, username `jordan`, with a password and a PIN. |
| [ ] | 10.8 | **Diagnostics** → About | **Place data**: a version (a date), not "Not available". |
| [ ] | 10.9 | A vehicle (add `Home car`, a car, miles, if there's none) → **+ Log** → Fuel-up → Where → **Type coordinates** `35.5951, -82.5515` → **Use these** | "Suggested: Asheville, North Carolina, US" (or as the place data names it), with "Time zone America/New_York · from place data <the version in 10.8>". Offline, so this came from the package's own place data. Cancel the fuel-up. |
| [ ] | 10.10 | Tailscale **on**. Settings → **This computer's records** → **Remove this computer's records…** → `REMOVE` → **Remove them**; then choose the test server and sign in as `admin` | "Removed."; the app back on the test server, its records downloading again. (Skip the removal if milestone 7's household is still wanted.) |
| [ ] | 10.11 | **Windows:** run `vehicle-manager-<version>-windows-x64-setup.exe` | "Windows protected your PC" (unsigned, as expected) → **More info** → **Run anyway**. The setup installs; **Vehicle Manager** is in the Start menu, with its icon. |
| [ ] | 10.12 | Open it; sign in to the test server as `admin`; then the Start menu entry → right-click → **Open file location** (twice, to the install folder) | Signed in; your vehicles shown. The install folder holds `vehiclemanager.exe`, `vehiclemanager-server.exe`, and `geodata-bundled.gpkg`. |
| [ ] | 10.13 | Sign out → **This computer only** → quit and reopen → set up `jordan`; Diagnostics → About; then 10.9's coordinates on a fuel-up; then 10.10's removal, back to the test server | "Set up this computer" appears; About shows the place data's version; Asheville is suggested; then removed, and signed in to the test server again. |
| [ ] | 10.14 | **Windows:** Settings → Apps → Vehicle Manager → **Uninstall** | It's removed; the Start menu entry is gone. |
| [ ] | 10.15 | **Linux:** in the package's folder, `sudo apt install ./vehicle-manager-<version>-linux-amd64.deb` (Ubuntu), or `sudo dnf install ./vehicle-manager-<version>-linux-x86_64.rpm` (Fedora) | It installs, with WebKitGTK and the rest it needs. **Vehicle Manager** is in the app menu, with its icon. `ls -l /usr/bin/vehiclemanager-server /usr/lib/Vehiclemanager/` shows the program runnable (`-rwxr-xr-x`) and a `geodata-*.gpkg`. |
| [ ] | 10.16 | Open it from the app menu; sign in to the test server as `admin`; then 10.13's standalone checks | As on Windows: signed in; then "Set up this computer", the place data's version, Asheville suggested, removed, and back on the test server. |
| [ ] | 10.17 | `sudo apt remove vehiclemanager` (or `sudo dnf remove vehiclemanager`) | Removed; the menu entry gone. |

**If a step here fails, also capture:**
- **CI:** the failed job's log, from the job's page (⋯ → View raw logs).
- **macOS warnings:**
  - a screenshot of the warning;
  - the output of `spctl --assess --type execute --verbose=2 /Applications/Vehicle\ Manager.app`;
  - the output of `xcrun stapler validate` on the app and on the `.dmg`.
- **Notarization refused:** the submission id from the Package (macos) log, then `xcrun notarytool log <id>` with the key, as `docs/releasing.md` says.
- **A package that won't start:** start the app from a terminal and copy what it prints:
  - Mac: `/Applications/Vehicle\ Manager.app/Contents/MacOS/vehiclemanager`;
  - Linux: `vehiclemanager`;
  - Windows: run `vehiclemanager.exe` from the install folder in PowerShell.

**Milestone 10 also checks, in the automated tests and CI:**
- **Tests:** where each package keeps the place data, found on each system, with the server image's own folder first; the bundle's ID and icons.
- **On every pull request that changes packaging, and at each release:**
  - all four packages are built;
  - the `.deb` and the `.rpm` are installed on current Ubuntu and Fedora, the server program is runnable, the place data is there, and the app keeps running for 15 seconds;
  - the checksums are made.
- **On a signed run:** the `.dmg` and every program in it are checked (`scripts/desktop/verify-macos.sh`).
- **At a release:** all four packages must be there and match their checksums before the release is created.

**Not by hand:**
- **Intel Macs:** not supported (#097).
- **A signed Windows package:** there's no certificate yet.
- **The release itself:** it runs at the next release, and `docs/releasing.md` step 8 checks a package then.
- **Older Linux systems:** the `.deb` is built on Ubuntu 22.04 and the `.rpm` on Fedora 45, so systems older than those aren't tried (Fedora 44 can't run the `.rpm`; decision #097).

## Human notes

- on the locked screen, even if the focus is not on the pin field, typing numbers should fill in the PIN. Currently, after locking from the menu, I have to click the 6 empty circles before typing.
- currently unable to test on multi-monitor. Those tests will not be accomplished. A larger plan note should note that and future test plans should not include multi-monitor tests until requested.
- BUG: With tailscale off, on desktop. When logging a fuel-up, I select a saved location, but the City, state, and country fields are not auto-filled in.
- Step 2.9, when scanning pages to make a PDF, I should be able to name the PDF. Also, how do we handle corner detection and cropping?
- 2.11. Adding scanned pages offline is not an option. that is OK.
- as many fields as practical should include the thousands seperator, especially odometer.
- permissions for default roles should be editable. The only default role that cannot be edited is admin. These should be listed out as additional checkboxes (albeit uneditable): "the vehicles' own details, archiving and deleting them, their purchase and sale, and the household's people, groups, types, templates, and settings."
- When viewing roles' permissions, the built-in roles show the check boxes in a column, whereas custom roles show them in a paragraph, one after the other. All should be in a column (list).
- I want to pivot the plan for setting up email. I want it all done via the GUI, web in admin mode. Further discussion of methods for securing the app-specific password and other critical details. The sqlite db is already encrypted, are there additional steps?
- After "forgot my password" and after entering the user email, the page should not forward to a screen asking for a recovery code and new password. The screen should be a "if your account exists, a recovery email has been sent" screen. 
  - Also, there was a delay in reaching that screen; I suspect there was non-async code running. That could be a security vulnerability. If it take a bit to send (0.5 seconds?) then the email/account exists. If it is immediate, the account does not.
- There should be a reset rate limit on accounts for "forgot my password". Maybe 1 per minute, 3 per hour, then account lock until admin unlocks it. No outward indication should be given except if the user enters their current correct username and password, then an "Account Locked, please contact your administrator" message should be displayed.
- When I am logged in as admin, if I click a new user's new password link from email, there should be a pop-up that says "You are already logged in as <username>, please log out to set a new password for this user." This is a potential security vulnerability. Currently it just loads the site's home page with no message.
- In timeline views, fuel mileage graphs, vehicle statuses, and other relevant places, when a fuel-up, maintenance, or repair is logged but not finalized, the timelines, status, or graphs should show as if the pending action was finalized. but add an indication that it is draft/pending/non-finalized; maybe a dotted line for graphs, a chip with a "draft" or "pending" label, and a different color for the timeline/status. Discuss ideas.
- The reports tab has the basic functionality, we need to make more details included in a report and discuss further the report flow.
- The file name for an exported PDF report should be more descriptive.
  - YYYY-MM-DD HH:MM - Report van - Report.pdf
  - may require a dedicated "Export PDF" button.

Fuelup import:
- The select file button is too small and does not match the style for other buttons.