# Importing and backups

## Backing up the household

In Admin mode, **Backup and import** (under Manage) makes a **backup**: one `.zip` with every vehicle, its records, photos, and documents, and everyone's accounts (never their passwords or PINs). **Make a backup**, then **Download it** and keep it somewhere safe: it isn't encrypted. The server also keeps its newest 3 backups in its `data/backups` folder.

**Include photos' originals** makes it larger, and keeps where each photo was taken.

## Restoring a backup

- **Onto a new server:** while setting it up, choose **Restore from a backup instead**. Everyone in the backup gets a temporary password, shown once.
- **Over a server in use:** **Restore a backup**, in **Backup and import**. It shows what the backup holds and what would be lost. Then it makes a backup of what's here now, which must be downloaded before going on, and asks for two sentences, typed as shown. Everyone is signed out, and each desktop sees that the server changed. People already on the server keep their passwords.

## A vehicle's own file

- **Exporting:** on the vehicle's page, **Export → Vehicle file (.zip)…** saves the vehicle with every record, meter, schedule, squawk, and document. Photos and documents, their originals, and exact locations can each be left out. Maintainers can export a vehicle, as Admins can.
- **Importing:** **Import a vehicle**, in **Backup and import**, in Admin mode. A vehicle already here, or the same file twice, is refused; **Import as a copy** makes it a separate vehicle. Under **People**, each person the file's records name is linked to someone here, or made a new account with no password or roles yet.

## Spreadsheets

The vehicle's **Export** menu also saves **Fuel-ups**, **Jobs** (a row per task), and **Costs by year** as CSV files, to open in a spreadsheet. They're for reading, not for bringing back in.

## Importing past fuel-ups

On a vehicle's **Fuel** tab, **⬆ Import fuel-ups…** brings in past fuel-ups from a spreadsheet: a CSV file or an Excel workbook (`.xlsx`), up to 20 MB and 20,000 rows. From Numbers, export as CSV or Excel first. It needs a Maintainer's role on the vehicle, in Maintainer mode, and a connection to the server.

1. **Choose a file.**
2. **Check the columns.** They're matched from their headings, and each can be changed. If the dates could be read more than one way (is 3/4 the 4th of March, or the 3rd of April?), choose the order.
3. **Check the rows.** It shows how many fuel-ups are ready, and lists each row that won't go in, with why. Fix a row by hand and check it again, or download the rest as a CSV with a "Why not imported" column.

Places come from the file's city, state, and country columns (or its latitude and longitude), matched without going online; rows without one take a place you choose. Each fuel-up goes in finalized, marked as imported, and checked as if it were typed in. A row matching a fuel-up already there (the same day and odometer) is skipped, so the same file twice adds nothing.

## This computer only

When the desktop app keeps the records on this computer only, nothing else holds them until you export a backup. **Export backup…**, in the account menu, saves the household's `.zip` to a folder you choose, such as a USB drive; a message reminds you after 30 days without one. The app also keeps a snapshot each day it's used, the newest 7.

**Move to a server…**, in the same menu, puts everything onto a newly set-up server and switches to it.
