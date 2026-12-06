use super::*;
use domain::notes::Notes;

fn utc() -> TimeZone {
    TimeZone::parse("UTC").unwrap()
}

#[test]
fn a_year_or_custom_dates_cover_whole_days() {
    let zone = utc();
    assert_eq!(span(Period::All, "", "", &zone), (None, None));
    let (start, end) = span(Period::Year(2026), "", "", &zone);
    assert_eq!(
        start,
        domain::dates::local_to_utc("2026-01-01", "00:00", &zone).ok()
    );
    assert_eq!(
        end.map(|at| at.as_millis() + 1),
        domain::dates::local_to_utc("2027-01-01", "00:00", &zone)
            .ok()
            .map(UnixMillis::as_millis),
        "up to the last millisecond of 31 December"
    );
    let (start, end) = span(Period::Custom, "2026-03-01", "", &zone);
    assert!(start.is_some());
    assert_eq!(end, None, "a date not typed yet leaves that end open");
}

#[test]
fn include_starts_with_everything_but_fuel_ups() {
    let include = Include::default();
    assert!(include.costs && include.parts && include.notes);
    assert!(!include.fuel);
}

#[test]
fn notes_only_when_included() {
    let mut event = test_event();
    event.notes = Notes::parse("Rattle from the back").unwrap();
    let with = notes_of(&event, Include::default());
    assert_eq!(with, ["Rattle from the back"]);
    let without = notes_of(
        &event,
        Include {
            notes: false,
            ..Include::default()
        },
    );
    assert!(without.is_empty());
}

fn test_event() -> Event {
    let at = UnixMillis::from_millis(1_767_225_600_000);
    Event {
        asset: domain::test_support::test_id(1),
        kind: domain::meter::EventKind::Maintenance,
        dates: domain::dates::EventDates::new(at, None, utc()).unwrap(),
        location: domain::event::EventLocation {
            place: None,
            coordinates: None,
            accuracy_m: None,
            fix_time: None,
            source: domain::location::LocationSource::Manual,
            place_name: None,
            saved_place: None,
            geocoder_version: None,
            missing_reason: None,
        },
        readings: vec![],
        skipped: vec![],
        fields: vec![],
        notes: Notes::default(),
        source: domain::event::EventSource::Typed,
        logged_by: domain::test_support::test_id(2),
        performed_by: None,
        fuel: None,
        work: None,
        lifecycle: None,
        reading_override: None,
        status: domain::event::EventStatus::Finalized,
        last_edited_at: at,
        received_at: at,
        finalized: None,
        corrects: None,
        correction_reason: None,
    }
}
