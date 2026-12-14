# The archive format

*Version 1 · Decision #093 (idea 4) · Code: `crates/domain/src/archive.rs` · Sample: `crates/domain/fixtures/archive-v1.json`*

One format for two kinds of file:

- a **vehicle file**: one vehicle, its records and files, and the people they name, exported from the vehicle's ⬇ Export ▾ menu and imported on Manage → Backup and import (on the same server, or another household's);
- a **household backup**: everything, downloaded and restored on Manage → Backup and import, or restored while setting up a fresh server.

Later, the next-owner transfer package (plan §9) and importers from other apps build on it.

## The file

A `.zip` holding three things:

```text
Test truck 2026-12-10.zip
├─ manifest.json
├─ data.json
└─ files/
   ├─ 3f6c…e1.jpg
   └─ 9a02…7b.pdf
```

- **`manifest.json`** says what the file is (below). It's read first: a file from a newer app is refused before anything else in it is read.
- **`data.json`** holds the records. Its SHA-256 is in the manifest, so a damaged or changed file is refused.
- **`files/`** holds each photo, thumbnail, PDF, photo metadata file, and original the records name, as `<sha256>.<ext>`. An import checks each file's contents against its name.

Both JSON files are UTF-8 and pretty-printed, so a person can read them.

## The manifest

| Field | Meaning |
|---|---|
| `format` | Always `vehicle-manager-archive`. |
| `version` | The format's version, `1` (below). |
| `kind` | `vehicle` or `backup`. |
| `id` | The file's own ID (a UUIDv7), so importing the same file twice is caught. |
| `made` | When it was made, in milliseconds since 1970 (UTC). |
| `app` | The version of the app that made it, e.g. `0.6.0`. |
| `from` | The ID of the database its records came from. |
| `options` | `files`, `originals`, `coordinates`: what it was made with (below). |
| `left_out` | Files its records name that it doesn't hold (a desktop exporting offline hadn't downloaded them). |
| `data_sha256` | The SHA-256 of `data.json`, as 64 lowercase hex digits. |

## The records

`data.json` is one object:

| Field | Holds |
|---|---|
| `people` | Everyone the records name (in a backup, everyone, deleted people too, since records still name them): `id`, `username`, `display_name`. |
| `vehicles` | One object per vehicle (exactly one in a vehicle file): its `id` and `asset`, then `meters`, `custom_fields`, `requirements`, `bundles`, `specs`, `usages`, `documents`, `plates`, `squawks`, `events`, and `attachments`. |
| `references` | The reference documents (recalls, bulletins) the vehicles' requirements name; in a backup, all of them. |
| `shared_attachments` | The reference documents' own files. |
| `household` | **In a backup only:** `groups`, `vehicle_types`, `templates`, `custom_roles`, `grants`, `shops`, the household's `preferences`, each person's `accounts` (turned off or not, must change password, email address, own preferences, Garage order and pins), and `places` (saved places). Preferences are written **as chosen** (each setting present only if it was chosen), so a restored person still follows the household where they hadn't chosen, and the household the built-in defaults. A deleted person's account is written as turned off. |

**Records with an ID** are written as a pair, `[id, record]`, as schedule templates already store theirs. Each record is the app's own type, in the form it uses everywhere else (the API, sync): an event's fuel-up, job, tasks, parts, readings, fields, lifecycle details, and squawk dispositions are all inside the event. IDs are UUIDv7s; quantities are integers in stored units (meters, seconds, milliliters); money is integer minor units with a currency code; times are milliseconds with the zone where it happened.

**Every reference inside a file resolves:** a record never names a meter, event, squawk, document, person, or attachment the file doesn't hold. In a vehicle file, the vehicle's group and household vehicle type, and the vehicles a fuel-up towed, aren't in it: the import chooses the group, and drops a type or a towed vehicle the server doesn't have. In a backup, the groups and types must be there.

**Never in a file:** passwords, PINs, sessions, device keys, sign-in lockouts, and email links. A vehicle file never holds email addresses or saved places.

## The options

| Option | Backup | Vehicle file (starts as) | Off means |
|---|---|---|---|
| `files` | on | on | No attachments, and no main photo. |
| `originals` | on (can be turned off) | off | Photos keep only the size kept in the app. |
| `coordinates` | on | off | Events lose their coordinates, accuracy, fix time, and saved-place link; photos lose their coordinates and their metadata file (EXIF holds the location too); saved places go. Towns and place names stay. |

A vehicle file never links an event to a saved place: places are each person's own, and aren't in it. The event keeps the place's name.

## Versions

The format is versioned on its own, apart from the database schema and the sync API.

- **A newer version** is refused: "Update the app to import this file."
- **An older version** is upcast before it's read: each version after the first has an upcaster that turns the version before's `data.json` into its own, applied one at a time (`UPCASTERS` in the code).
- **The format is frozen by its sample:** a test writes the sample records and compares them with `crates/domain/fixtures/archive-v1.json`, and another reads that file. Any change to how a record is written fails the first test. Then the version goes up, an upcaster is added, the old sample stays (it must still read, through the upcaster), and a new sample is written.

## Importing

An uploaded `.zip` is untrusted. The server (`server::archive::import`) refuses the whole file, with nothing written, when:

- **an entry isn't one an archive holds:** only `manifest.json`, `data.json`, and `files/<64 lowercase hex>.<jpg|png|heic|pdf|bin>`; no folders, links, encrypted entries, or paths elsewhere;
- **it's too big,** by what its entries say, before anything is unpacked: 1 MB for the manifest, 1 GB for the data or any one file, 10 GB in all, 500,000 entries (`Limits::ARCHIVE`);
- **an entry holds more than it says** (each is read no further than its stated size, plus one byte);
- **a file's contents don't match the hash it's named by;**
- the manifest is a newer version, or the data doesn't match its hash, or a record points at something the file doesn't hold.

A vehicle file is imported as it is (its IDs kept) or **as a copy** (every vehicle record gets a new ID, with every reference to it changed). Each person in it is linked to an account on the server or made as a new account with no password and no role. The vehicle goes in a group chosen on the server; a vehicle type, a parent, or a towed vehicle the server doesn't have is dropped; a photo or document whose file is neither in the `.zip` nor on the server is left out. Reference documents and their files already on the server are kept as they are.

Everything is written in one transaction, as new changes, so the server's desktops pull it like any other. Each import is listed in `archive_imports`; importing the same file as it is a second time is refused, and a copy may be made again.

## Backing up and restoring

A **backup** (`server::archive::backup`) is made on the server, in the background, and written to `data/backups/household-<UTC time>.zip`; the newest 3 are kept. It downloads from a one-time link (`/downloads/backup/<ticket>`, outside `/api/` so a browser can save it straight to a file), streamed from the file; the server notes when the last byte has been sent.

**Restoring** (`server::archive::restore`) replaces everything on the server with what a backup holds. The file is checked as an import's is (above), then:

1. a snapshot of the database is saved in `data/backups/` (`snapshot-<UTC time>.sqlite`);
2. the files are stored, each checked against its name;
3. in **one transaction**: every record, field clock, tombstone, session, paired device, sign-in lockout, email link, and email address goes; the backup's records are written as new changes; and the database gets a **new ID**, so every desktop sees that the server changed (#078) and starts its copy again. If anything fails, nothing is changed.

**Passwords:** someone on the server with a password whom the backup holds keeps their password and Admin PIN; everyone else, unless turned off, gets a temporary password, shown once, to change at their first sign-in.

**On a server in use**, the household's Admin, in Admin mode, first sees what would be lost (vehicles, records, and accounts not in the backup), then a backup of what's there is made and must be downloaded to the end, then two sentences are typed: "I am about to overwrite everything in this database." and "Yes, I want to delete all of the data and write new data." (capitals, extra spaces, and a missing final full stop don't matter). **On a fresh server** (no people or vehicles), the setup code proves access instead, as for Rebuild.

## History

| Version | App | Change |
|---|---|---|
| 1 | 0.6.0 | The first. |
