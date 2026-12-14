//! Restoring a household backup (phaseplan-6.md 6e, decision #093): the pure parts.
//!
//! - The two sentences the household's Admin types before a server in use is replaced
//!   ([`FIRST_SENTENCE`], [`SECOND_SENTENCE`]), and how typing is compared ([`typed_matches`]).
//! - What a backup would lose of what's here ([`loss`]): vehicles, records, and people here that
//!   it doesn't hold.
//! - A backup's file name ([`backup_file_name`]) and size ([`size_text`]).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::archive::ArchiveData;
use crate::asset::AssetId;
use crate::event::EventId;
use crate::user::{UserId, Username};

/// The first sentence typed before a server in use is replaced (sketch part 4, ③).
pub const FIRST_SENTENCE: &str = "I am about to overwrite everything in this database.";

/// The second sentence (sketch part 4, ④).
pub const SECOND_SENTENCE: &str = "Yes, I want to delete all of the data and write new data.";

/// Whether `typed` is `sentence`: capitals, spaces around it, runs of spaces inside it, and a
/// missing final full stop don't matter; any other difference does.
#[must_use]
pub fn typed_matches(typed: &str, sentence: &str) -> bool {
    /// The words, lowercase, without a final full stop.
    fn normal(text: &str) -> String {
        let words: Vec<&str> = text.split_whitespace().collect();
        let joined = words.join(" ").to_lowercase();
        joined.strip_suffix('.').unwrap_or(&joined).to_owned()
    }
    !typed.trim().is_empty() && normal(typed) == normal(sentence)
}

/// What this server has, that a restore replaces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HereNow {
    /// Its vehicles.
    pub vehicles: BTreeSet<AssetId>,
    /// Its records (events).
    pub records: BTreeSet<EventId>,
    /// Its people.
    pub people: Vec<(UserId, Username)>,
}

/// What restoring a backup would lose of what's here: what's here and not in it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loss {
    /// Vehicles here that it doesn't hold.
    pub vehicles: usize,
    /// Records here that it doesn't hold (newer ones, or ones it never had).
    pub records: usize,
    /// People here it doesn't hold: their accounts go.
    pub people: Vec<Username>,
}

/// What restoring `data` would lose of `here`.
#[must_use]
pub fn loss(here: &HereNow, data: &ArchiveData) -> Loss {
    let vehicles: BTreeSet<AssetId> = data.vehicles.iter().map(|vehicle| vehicle.id).collect();
    let records: BTreeSet<EventId> = data
        .vehicles
        .iter()
        .flat_map(|vehicle| vehicle.events.iter().map(|(id, _)| *id))
        .collect();
    let people: BTreeSet<UserId> = data.people.iter().map(|person| person.id).collect();
    Loss {
        vehicles: here.vehicles.difference(&vehicles).count(),
        records: here.records.difference(&records).count(),
        people: here
            .people
            .iter()
            .filter(|(id, _)| !people.contains(id))
            .map(|(_, username)| username.clone())
            .collect(),
    }
}

/// A backup's file name, with the date it was made (`2026-12-11`): `household-2026-12-11.zip`.
#[must_use]
pub fn backup_file_name(date: &str) -> String {
    format!("household-{date}.zip")
}

/// A file's size for people: `812 bytes`, `46 KB`, `46 MB`, `1.3 GB` (decimal units, as file
/// managers show them; one decimal below 10).
#[must_use]
pub fn size_text(bytes: u64) -> String {
    const UNITS: [(u64, &str); 3] = [(1_000_000_000, "GB"), (1_000_000, "MB"), (1_000, "KB")];
    for (unit, name) in UNITS {
        if bytes >= unit {
            let tenths = bytes.saturating_mul(10) / unit;
            return if tenths < 100 {
                format!("{}.{} {name}", tenths / 10, tenths % 10)
            } else {
                format!("{} {name}", (tenths + 5) / 10)
            };
        }
    }
    format!("{bytes} bytes")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::Person;
    use crate::test_support::test_id;

    #[test]
    fn typing_ignores_capitals_spaces_and_a_missing_full_stop() {
        for typed in [
            FIRST_SENTENCE,
            "i am about to overwrite everything in this database",
            "  I am about to  overwrite everything in this DATABASE.  ",
        ] {
            assert!(typed_matches(typed, FIRST_SENTENCE), "{typed}");
        }
        for typed in [
            "",
            "   ",
            "I am about to overwrite everything in this database!",
            "I am about to overwrite everything in this databas",
            "I am about to overwrite everything",
            SECOND_SENTENCE,
        ] {
            assert!(!typed_matches(typed, FIRST_SENTENCE), "{typed}");
        }
        assert!(typed_matches(
            "yes, i want to delete all of the data and write new data",
            SECOND_SENTENCE
        ));
    }

    #[test]
    fn the_loss_is_what_is_here_and_not_in_the_backup() {
        let sam = Username::parse("sam").unwrap();
        let pat = Username::parse("pat").unwrap();
        let here = HereNow {
            vehicles: [test_id(1), test_id(2)].into_iter().collect(),
            records: [test_id(10), test_id(11), test_id(12)]
                .into_iter()
                .collect(),
            people: vec![(test_id(20), sam.clone()), (test_id(21), pat.clone())],
        };
        let data = ArchiveData {
            people: vec![Person {
                id: test_id(20),
                username: sam,
                display_name: "Sam".to_owned(),
            }],
            ..ArchiveData::default()
        };
        assert_eq!(
            loss(&here, &data),
            Loss {
                vehicles: 2,
                records: 3,
                people: vec![pat],
            }
        );
        assert_eq!(loss(&HereNow::default(), &data), Loss::default());
    }

    #[test]
    fn sizes_read_as_a_file_manager_shows_them() {
        assert_eq!(size_text(812), "812 bytes");
        assert_eq!(size_text(46_000), "46 KB");
        assert_eq!(size_text(1_250_000), "1.2 MB");
        assert_eq!(size_text(46_400_000), "46 MB");
        assert_eq!(size_text(1_300_000_000), "1.3 GB");
    }

    #[test]
    fn a_backup_is_named_by_its_date() {
        assert_eq!(backup_file_name("2026-12-11"), "household-2026-12-11.zip");
    }
}
