//! Lookups against the small hand-made GeoPackage in `crate::test_map` (its map is drawn
//! there), with real R-tree indexes.

use domain::location::Coordinates;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool};

use crate::{FORMAT, Geocoder, GeocoderError};

/// Writes the test map to a GeoPackage in a temporary folder, and opens it.
async fn test_map(format: &str) -> (tempfile::TempDir, Result<Geocoder, GeocoderError>) {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("geodata-test.gpkg");
    crate::test_map::write(&path, format).await.unwrap();
    let geocoder = Geocoder::open(&path).await;
    (temp, geocoder)
}

fn at(lon: f64, lat: f64) -> Coordinates {
    Coordinates::from_degrees(lat, lon).unwrap()
}

/// (city, region, country code, inside the country).
async fn place(geocoder: &Geocoder, lon: f64, lat: f64) -> (String, String, String, bool) {
    let found = geocoder.lookup(at(lon, lat)).await.unwrap();
    (
        found.place.city.as_str().to_owned(),
        found.place.region.as_str().to_owned(),
        found.place.country.as_str().to_owned(),
        found.inside_country,
    )
}

fn expect(city: &str, region: &str, country: &str, inside: bool) -> (String, String, String, bool) {
    (
        city.to_owned(),
        region.to_owned(),
        country.to_owned(),
        inside,
    )
}

#[tokio::test]
async fn a_point_inside_gets_its_country_region_city_and_time_zone() {
    let (_temp, geocoder) = test_map(FORMAT).await;
    let geocoder = geocoder.unwrap();
    assert_eq!(geocoder.info().data_version, "test-1");
    let found = geocoder.lookup(at(1.0, 1.0)).await.unwrap();
    assert_eq!(found.place.city.as_str(), "Alpha");
    assert_eq!(found.place.region.as_str(), "South");
    assert_eq!(found.place.country.as_str(), "AA");
    assert_eq!(found.country_name, "Aland");
    assert_eq!(
        found
            .time_zone
            .map(|zone| zone.as_str().to_owned())
            .as_deref(),
        Some("Etc/GMT")
    );
    assert!(found.inside_country);
    assert_eq!(found.data_version, "test-1");
    // 1° east and 1° north at the equator: about 157 km.
    assert!(
        (found.city_distance_m - 157_000.0).abs() < 2_000.0,
        "{}",
        found.city_distance_m
    );
}

#[tokio::test]
async fn both_sides_of_a_border_and_an_enclave() {
    let (_temp, geocoder) = test_map(FORMAT).await;
    let geocoder = geocoder.unwrap();
    // Just inside AA: Beta (in BB, 2° away) is nearer, but the city comes from the same
    // country: Aleph (about 6.3° away), not Alpha (8°).
    assert_eq!(
        place(&geocoder, 9.99, 2.0).await,
        expect("Aleph", "South", "AA", true)
    );
    assert_eq!(
        place(&geocoder, 10.01, 2.0).await,
        expect("Beta", "East", "BB", true)
    );
    // The enclave is a hole in AA, and its own country.
    assert_eq!(
        place(&geocoder, 5.0, 5.0).await,
        expect("Middle", "Enclave", "CC", true)
    );
    assert_eq!(
        place(&geocoder, 3.9, 5.0).await,
        expect("Alpha", "North", "AA", true)
    );
}

#[tokio::test]
async fn off_the_coast_the_nearest_country_and_region_are_used() {
    let (_temp, geocoder) = test_map(FORMAT).await;
    let geocoder = geocoder.unwrap();
    // 0.01° west of AA's coast (about 1.1 km), at the latitude of North.
    assert_eq!(
        place(&geocoder, -0.01, 7.0).await,
        expect("Alpha", "North", "AA", false)
    );
    // Far out at sea, nearer the Dee Islands than BB; DD has no regions, so it's its own.
    assert_eq!(
        place(&geocoder, 28.0, 0.5).await,
        expect("Dee", "Dee Islands", "DD", false)
    );
    // Between the islands.
    assert_eq!(
        place(&geocoder, 31.4, 0.5).await,
        expect("Dee", "Dee Islands", "DD", false)
    );
}

#[tokio::test]
async fn the_r_tree_is_what_finds_candidates() {
    let (temp, geocoder) = test_map(FORMAT).await;
    drop(geocoder);
    let path = temp.path().join("geodata-test.gpkg");
    // Remove AA from the countries' index only: a point in AA no longer finds it inside.
    let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    sqlx::query("DELETE FROM rtree_countries_geom WHERE id = 1")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    let geocoder = Geocoder::open(&path).await.unwrap();
    let (_, _, country, inside) = place(&geocoder, 1.0, 1.0).await;
    // Not found inside AA; the nearest indexed boundary is CC's (about 4.2° away).
    assert_eq!(country, "CC", "only the indexed countries are candidates");
    assert!(!inside);
}

#[tokio::test]
async fn other_files_are_refused() {
    let (_temp, geocoder) = test_map("something-else").await;
    assert!(matches!(geocoder, Err(GeocoderError::WrongFormat(_))));
    let missing = Geocoder::open(std::path::Path::new("/nonexistent/geodata.gpkg")).await;
    assert!(matches!(missing, Err(GeocoderError::Sqlite(_))));
}

#[tokio::test]
async fn countries_are_listed_by_name() {
    let (_temp, geocoder) = test_map(FORMAT).await;
    let names: Vec<String> = geocoder
        .unwrap()
        .countries()
        .await
        .unwrap()
        .into_iter()
        .map(|(code, name)| format!("{} {name}", code.as_str()))
        .collect();
    // One name per code, from its largest area.
    assert_eq!(
        names,
        ["AA Aland", "BB Bland", "CC Centre", "DD Dee Islands"]
    );
}

#[tokio::test]
async fn nearby_places_are_offered_and_the_default_skips_districts() {
    use domain::location::{Compass, PlaceKind, Seat};
    let (_temp, geocoder) = test_map(FORMAT).await;
    let geocoder = geocoder.unwrap();
    // Between Alpha and its two districts (both nearer): within 25 km of them, and of the
    // locality Alphaville; Aleph and the other countries' places are far away.
    let found = geocoder.lookup(at(2.08, 2.0)).await.unwrap();
    let names: Vec<&str> = found
        .nearby
        .iter()
        .map(|place| place.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Alpha 02 Quay", "Alpha Old Town", "Alpha", "Alphaville"],
        "nearest first"
    );
    // "Alpha 02 Quay" counts as a district (a numbered part of Alpha), though it's coded as an
    // ordinary place, like "Paris 04".
    assert_eq!(found.nearby[0].kind, PlaceKind::District);
    assert_eq!(found.nearby[1].kind, PlaceKind::District);
    assert_eq!(found.nearby[1].direction, Compass::E);
    assert!(
        (2_000..2_400).contains(&found.nearby[1].distance_m),
        "{}",
        found.nearby[1].distance_m
    );
    assert_eq!(
        (found.nearby[2].kind, found.nearby[2].seat),
        (PlaceKind::Town, Some(Seat::Region))
    );
    assert_eq!(found.nearby[2].direction, Compass::W);
    assert_eq!(found.nearby[3].kind, PlaceKind::Locality);
    // The suggestion skips both districts.
    assert_eq!(found.place.city.as_str(), "Alpha");

    // Nothing within 25 km: no choices, and the nearest city (never a district) is suggested.
    let far = geocoder.lookup(at(5.0, 9.5)).await.unwrap();
    assert!(far.nearby.is_empty());
    assert_eq!(far.place.city.as_str(), "Aleph");
}

// --- Finding a place by its name (8c) ------------------------------------------------------

/// What `find` gives for `city`, `region`, and `country` with AA as home: (city, region,
/// country), or `None`.
async fn find(
    geocoder: &Geocoder,
    city: &str,
    region: Option<&str>,
    country: Option<&str>,
) -> Option<(String, String, String)> {
    let home = domain::location::CountryCode::parse("AA").unwrap();
    let query = crate::PlaceQuery {
        city,
        region,
        country,
    };
    geocoder
        .find(query, Some(&home))
        .await
        .unwrap()
        .map(|found| {
            (
                found.place.city.as_str().to_owned(),
                found.place.region.as_str().to_owned(),
                found.place.country.as_str().to_owned(),
            )
        })
}

fn named(city: &str, region: &str, country: &str) -> (String, String, String) {
    (city.to_owned(), region.to_owned(), country.to_owned())
}

#[test]
fn search_keys_ignore_case_accents_and_punctuation() {
    assert_eq!(crate::search_key("Winston-Salem"), "winston salem");
    assert_eq!(crate::search_key("  MONTRÉAL "), "montreal");
    assert_eq!(crate::search_key("Coeur d’Alene"), "coeur dalene");
    assert_eq!(crate::search_key("Straße"), "strasse");
    assert_eq!(crate::search_key("St. Louis"), "st louis");
    assert_eq!(crate::search_key("—"), "");
    assert_eq!(crate::search_key("Москва"), "");
}

/// The data's search names are written by `scripts/geodata/cities.awk` with the same accents
/// as [`crate::search_key`] takes off.
#[test]
fn the_build_folds_the_same_accents() {
    let awk = include_str!("../../../scripts/geodata/cities.awk");
    for (accented, plain) in crate::FOLDS {
        let line = awk
            .lines()
            .find(|line| {
                line.contains(&format!(", \"{plain}\", s)"))
                    && accented.chars().all(|c| line.contains(c))
            })
            .unwrap_or_else(|| panic!("no awk line folds {accented} to {plain:?}"));
        // Each letter's capital too, where it's one letter (ŉ's isn't).
        for c in accented.chars() {
            let mut upper = c.to_uppercase();
            if let (Some(capital), None) = (upper.next(), upper.next())
                && !capital.is_ascii()
            {
                assert!(line.contains(capital), "{capital} in: {line}");
            }
        }
    }
}

#[tokio::test]
async fn a_city_is_found_by_its_name_in_a_state_by_name_or_code() {
    let (_temp, geocoder) = test_map(FORMAT).await;
    let geocoder = geocoder.unwrap();
    // Two Alphas: the more populous, unless the state says which.
    assert_eq!(
        find(&geocoder, "alpha", None, None).await,
        Some(named("Alpha", "South", "AA"))
    );
    assert_eq!(
        find(&geocoder, "Alpha", Some("North"), None).await,
        Some(named("Alpha", "North", "AA"))
    );
    assert_eq!(
        find(&geocoder, "ALPHA", Some("no"), None).await,
        Some(named("Alpha", "North", "AA"))
    );
    // A state that holds no Alpha: nothing, rather than a guess.
    assert_eq!(find(&geocoder, "Alpha", Some("EA"), None).await, None);
    // Accents and case.
    assert_eq!(
        find(&geocoder, "burg", Some("East"), None).await,
        Some(named("Bürg", "East", "BB"))
    );
    // Or as GeoNames' ASCII name writes it.
    assert_eq!(
        find(&geocoder, "Buerg", None, None).await,
        Some(named("Bürg", "East", "BB"))
    );
    assert_eq!(find(&geocoder, "Nowhere", None, None).await, None);
    assert_eq!(find(&geocoder, " ", None, None).await, None);
}

#[tokio::test]
async fn the_country_narrows_it_and_home_comes_first() {
    let (_temp, geocoder) = test_map(FORMAT).await;
    let geocoder = geocoder.unwrap();
    // Not at home (AA): found anywhere.
    assert_eq!(
        find(&geocoder, "Beta", None, None).await,
        Some(named("Beta", "East", "BB"))
    );
    // By code, three-letter code, or name (its own or its short one).
    for country in ["BB", "bbb", "Bland"] {
        assert_eq!(
            find(&geocoder, "Beta", None, Some(country)).await,
            Some(named("Beta", "East", "BB")),
            "{country}"
        );
    }
    assert_eq!(
        find(&geocoder, "Alpha", None, Some("Aland Republic")).await,
        Some(named("Alpha", "South", "AA"))
    );
    // Beta isn't in AA, and an unknown country finds nothing.
    assert_eq!(find(&geocoder, "Beta", None, Some("AA")).await, None);
    assert_eq!(find(&geocoder, "Beta", None, Some("Atlantis")).await, None);
    // A country with no regions is its own, as in a lookup.
    assert_eq!(
        find(&geocoder, "Dee", None, None).await,
        Some(named("Dee", "Dee Islands", "DD"))
    );
    // The time zone and the position come with it.
    let query = crate::PlaceQuery {
        city: "Beta",
        region: None,
        country: None,
    };
    let found = geocoder.find(query, None).await.unwrap().unwrap();
    assert_eq!(found.time_zone.unwrap().as_str(), "Etc/GMT-1");
    assert_eq!(found.coordinates, at(12.0, 2.0));
}

#[tokio::test]
async fn older_data_still_finds_places_by_their_full_names() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("geodata-older.gpkg");
    crate::test_map::write_older(&path).await.unwrap();
    let geocoder = Geocoder::open(&path).await.unwrap();
    // Full names, case ignored.
    assert_eq!(
        find(&geocoder, "alpha", Some("north"), None).await,
        Some(named("Alpha", "North", "AA"))
    );
    assert_eq!(
        find(&geocoder, "Beta", None, Some("Bland")).await,
        Some(named("Beta", "East", "BB"))
    );
    // No postal codes or search names to match.
    assert_eq!(find(&geocoder, "Alpha", Some("NO"), None).await, None);
    assert_eq!(find(&geocoder, "Burg", None, None).await, None);
    // Lookups by position work as before.
    assert_eq!(
        place(&geocoder, 1.0, 1.0).await,
        expect("Alpha", "South", "AA", true)
    );
}
