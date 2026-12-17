# Due soon and warnings

Each vehicle's maintenance schedule says when each job is due. **Due & squawks** lists what's coming due on every vehicle you can see, with the open squawks; a vehicle's **Maintenance** tab shows its own. (Your household may call squawks issues, faults, or write-ups: the household's Admin chooses the word in Settings.)

## Requirements and their rules

A **requirement** is something done again and again, such as an oil change, new tires, or an inspection. A Maintainer sets them up under the vehicle's **Maintenance → Set up**. Each has rules for when it's due, and it's due at **whichever comes first**:

- **A meter rule:** every so many miles, kilometers, or hours on a meter, such as every 5,000 mi.
- **A calendar rule:** every so many days, months, or years. Months can run **by the month's end**.
- **A fixed date:** the next date is given each time it's done.
- **When a meter reaches** a mark, such as when oil life reaches 15%.

With no rules, it's done **when needed**.

A **bundle** is a service done as one, such as a 5,000-mile service that covers an oil change and a tire rotation. Logging the bundle's service does each requirement in it.

### A different first interval

A meter or calendar rule can have **a different first interval**: "First at 100,000 mi, then every 50,000 mi" for a timing belt, or "First at 3 years, then every 2 years". The first counts from zero on the meter, or, for a calendar rule, from the vehicle's **In service since** date (else the day it was acquired).

## Counted from when it was last done

A rule counts from the last job that did it. Without one, it counts from **Last done before these records**, if you give it: when it was last done before you used the app. Otherwise it counts from the vehicle's first reading of the meter, or the day the requirement was added, and shows **Not done yet**.

For a meter rule, the app also estimates the date ("~ 12 Mar 2027") from how much the meter was used over its last 90 days of readings, or over all of them when those aren't enough.

## The warnings

Each requirement, and each document with an expiry date (a registration, an insurance card), is at one step. The step's word always shows with its colour:

| Step | A meter or calendar rule | A date (a fixed date, an expiry) |
|---|---|---|
| **OK** | more than 20% of the interval left | more than 60 days away |
| **Coming up** (yellow) | 20% or less left | 60 days or less |
| **Due soon** (orange) | 10% or less left | 30 days or less |
| **Due very soon** (red) | 5% or less left | 14 days or less |
| **Overdue** | past it | past it |

These are the built-in warnings. The household's Admin can change them for everyone (**Settings → Defaults for everyone → Due soon warnings**), and a requirement or a document can have its own (**Warn me**). A requirement with several rules takes its most urgent rule's step.

## Messages

Messages about what's due start at the step the household's Admin chooses (**Settings → Defaults for everyone → Messages about what's due start at**); being overdue always sends one. Each person can **Snooze** their own message, for a while or a distance, or dismiss it.

## Squawks

A **squawk** is a problem someone noticed: a noise, a warning light, a chip in the windshield. Anyone who can drive a vehicle can report one, with a **severity**:

- **Low** and **Medium:** noted, to be dealt with.
- **High** keeps the vehicle out of use: it shows as **Not drivable** (or **Not towable**, or **Out of service**, depending on the vehicle).

Open squawks show on **Due & squawks** and on the vehicle's page until a Maintainer deals with them in a job: fixed and **signed off**, or **deferred** with a reason.

Who can do what is in [Roles and modes](help:roles-and-modes).
