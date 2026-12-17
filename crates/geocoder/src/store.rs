//! Queries against the GeoPackage: R-tree candidates, then exact geometry in Rust.
//!
//! **Nearest searches widen.** A box of half-height `d` degrees around the point (and as wide
//! as `d` degrees of latitude in meters) holds everything within about `d × 111 km` of it. So
//! once the best candidate in a box is closer than that, nothing outside the box can beat it,
//! and the search stops; otherwise the box grows. The last box is the whole world.
//!
//! **SQL built at run time** (`AssertSqlSafe`) splices in only fixed text from here: a table
//! name, or a column or `NULL` depending on what the data has ([`Columns`]). What's searched
//! for is always bound.

use domain::location::Coordinates;
use sqlx::sqlite::{SqlitePool, SqliteRow};
use sqlx::{AssertSqlSafe, Row};

use crate::geometry::{self, Geometry, Point, Polygon};
use crate::{DataInfo, FORMAT, FORMAT_VERSION, GeocoderError};

/// The search boxes' half-heights, in degrees, smallest first; the last covers the world.
const SEARCH_DEGREES: [f64; 7] = [0.05, 0.2, 1.0, 4.0, 15.0, 60.0, 360.0];
/// Meters per degree of latitude, rounded down so the "certainly inside" test stays safe.
const SAFE_METERS_PER_DEGREE: f64 = 111_000.0;

/// A search box: longitude `west..=east`, latitude `south..=north`.
#[derive(Debug, Clone, Copy)]
struct Area {
    west: f64,
    east: f64,
    south: f64,
    north: f64,
}

impl Area {
    /// The box of half-height `degrees` around `at`, wide enough to hold the circle of that
    /// many degrees of latitude (longitude degrees shrink towards the poles). One that would
    /// cross the antimeridian becomes every longitude.
    fn around(at: Point, degrees: f64) -> Self {
        let half_width = degrees / at.y.to_radians().cos().max(0.01);
        let (west, east) = if at.x - half_width < -180.0 || at.x + half_width > 180.0 {
            (-180.0, 180.0)
        } else {
            (at.x - half_width, at.x + half_width)
        };
        Self {
            west,
            east,
            south: (at.y - degrees).max(-90.0),
            north: (at.y + degrees).min(90.0),
        }
    }

    /// Just the point.
    const fn at(at: Point) -> Self {
        Self {
            west: at.x,
            east: at.x,
            south: at.y,
            north: at.y,
        }
    }
}

/// Whether a candidate at `distance_m` found in a box of half-height `degrees` is certainly
/// the nearest (nothing outside the box can be closer), or the box was the whole world.
fn settled(distance_m: f64, degrees: f64) -> bool {
    degrees >= 180.0 || distance_m <= degrees * SAFE_METERS_PER_DEGREE
}

/// One row of a layer: its geometry, country code, name, and (for cities) time zone.
struct Feature {
    geometry: Geometry,
    code: String,
    name: String,
    time_zone: String,
    /// Cities only: GeoNames' feature code (e.g. `PPLA2`) and population.
    geonames_code: String,
    population: i64,
    /// Regions only: the postal code (`MA`), when the data has one.
    postal: String,
}

/// A row as a feature, or `None` if its geometry can't be read (logged, then skipped).
fn feature(row: &SqliteRow) -> Result<Option<Feature>, sqlx::Error> {
    let blob: Vec<u8> = row.try_get("geom")?;
    let geometry = match geometry::from_gpkg(&blob) {
        Ok(geometry) => geometry,
        Err(error) => {
            let fid: i64 = row.try_get("fid")?;
            tracing::debug!(target: domain::log_area::APP, fid, ?error, "geocoder: skipped a geometry it can't read");
            return Ok(None);
        }
    };
    Ok(Some(Feature {
        geometry,
        code: row.try_get("country_code")?,
        name: row.try_get("name")?,
        time_zone: row.try_get("time_zone").unwrap_or_default(),
        geonames_code: row.try_get("feature_code").unwrap_or_default(),
        population: row.try_get("population").unwrap_or_default(),
        postal: row
            .try_get::<Option<String>, _>("postal")
            .ok()
            .flatten()
            .unwrap_or_default(),
    }))
}

fn features(rows: &[SqliteRow]) -> Result<Vec<Feature>, sqlx::Error> {
    Ok(rows
        .iter()
        .map(feature)
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect())
}

/// A feature's polygons (none for a point).
fn polygons(feature: &Feature) -> &[Polygon] {
    match &feature.geometry {
        Geometry::Polygons(polygons) => polygons,
        Geometry::Point(_) => &[],
    }
}

/// The first feature that contains `at`.
fn containing(features: Vec<Feature>, at: Point) -> Option<Feature> {
    features
        .into_iter()
        .find(|feature| geometry::contains(polygons(feature), at))
}

/// The feature whose boundary is nearest `at`, with its distance in meters.
fn nearest_boundary(features: Vec<Feature>, at: Point) -> Option<(Feature, f64)> {
    features
        .into_iter()
        .map(|feature| {
            let distance = geometry::distance_to_boundary_m(polygons(&feature), at);
            (feature, distance)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

// --- Info ----------------------------------------------------------------------------------

/// Reads and checks `geodata_info`.
pub(crate) async fn read_info(pool: &SqlitePool) -> Result<DataInfo, GeocoderError> {
    let rows = sqlx::query("SELECT key, value FROM geodata_info")
        .fetch_all(pool)
        .await?;
    let value = |key: &str| -> Option<String> {
        rows.iter()
            .find(|row| row.try_get::<String, _>("key").is_ok_and(|k| k == key))
            .and_then(|row| row.try_get("value").ok())
    };
    match (value("format"), value("format_version")) {
        (Some(format), Some(version)) if format == FORMAT && version == FORMAT_VERSION => {}
        (format, version) => {
            return Err(GeocoderError::WrongFormat(format!(
                "format {format:?}, version {version:?}; this build reads {FORMAT} {FORMAT_VERSION}"
            )));
        }
    }
    Ok(DataInfo {
        data_version: value("data_version")
            .ok_or_else(|| GeocoderError::WrongFormat("no data_version".to_owned()))?,
        attribution: value("attribution").unwrap_or_default(),
    })
}

// --- Columns -------------------------------------------------------------------------------

/// Which of the columns added for finding places by name (8c) the data has: an older file
/// has none of them, and still finds places by their full names.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Columns {
    /// `regions.postal`.
    pub postal: bool,
    /// `cities.search_name` and `cities.search_ascii`, indexed.
    pub search_name: bool,
    /// `countries.iso_a3` and `countries.name_long`.
    pub country_names: bool,
}

/// Whether `table` has `column`.
async fn has_column(pool: &SqlitePool, table: &str, column: &str) -> Result<bool, sqlx::Error> {
    let rows = sqlx::query(AssertSqlSafe(format!("PRAGMA table_info({table})")))
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().any(|row| {
        row.try_get::<String, _>("name")
            .is_ok_and(|name| name == column)
    }))
}

/// Which of the newer columns the data has.
pub(crate) async fn columns(pool: &SqlitePool) -> Result<Columns, sqlx::Error> {
    Ok(Columns {
        postal: has_column(pool, "regions", "postal").await?,
        search_name: has_column(pool, "cities", "search_name").await?
            && has_column(pool, "cities", "search_ascii").await?,
        country_names: has_column(pool, "countries", "name_long").await?,
    })
}

// --- Countries -----------------------------------------------------------------------------

/// The country found for a point.
pub(crate) struct Country {
    pub code: String,
    pub name: String,
    /// Inside its boundary (false: it's the nearest).
    pub inside: bool,
}

async fn countries_in(pool: &SqlitePool, area: Area) -> Result<Vec<Feature>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT c.fid, c.geom, c.country_code, c.name FROM rtree_countries_geom AS r
         JOIN countries AS c ON c.fid = r.id
         WHERE r.maxx >= ? AND r.minx <= ? AND r.maxy >= ? AND r.miny <= ?",
    )
    .bind(area.west)
    .bind(area.east)
    .bind(area.south)
    .bind(area.north)
    .fetch_all(pool)
    .await?;
    features(&rows)
}

/// The country `at` is in, or the nearest one.
pub(crate) async fn country(pool: &SqlitePool, at: Point) -> Result<Option<Country>, sqlx::Error> {
    if let Some(found) = containing(countries_in(pool, Area::at(at)).await?, at) {
        return Ok(Some(Country {
            code: found.code,
            name: found.name,
            inside: true,
        }));
    }
    for degrees in SEARCH_DEGREES {
        let candidates = countries_in(pool, Area::around(at, degrees)).await?;
        if let Some((found, distance)) = nearest_boundary(candidates, at)
            && settled(distance, degrees)
        {
            return Ok(Some(Country {
                code: found.code,
                name: found.name,
                inside: false,
            }));
        }
    }
    Ok(None)
}

/// Every country, by name: one name per code, from its largest area (e.g. `FR` covers both
/// France and Clipperton Island, and is listed as France).
pub(crate) async fn countries(
    pool: &SqlitePool,
) -> Result<Vec<(domain::location::CountryCode, String)>, GeocoderError> {
    let rows = sqlx::query(
        "SELECT c.country_code, c.name FROM countries AS c
         JOIN rtree_countries_geom AS r ON r.id = c.fid
         ORDER BY c.country_code, (r.maxx - r.minx) * (r.maxy - r.miny) DESC",
    )
    .fetch_all(pool)
    .await?;
    let mut list: Vec<(domain::location::CountryCode, String)> = Vec::new();
    for row in &rows {
        let (Ok(code), Ok(name)) = (
            row.try_get::<String, _>("country_code"),
            row.try_get::<String, _>("name"),
        ) else {
            continue;
        };
        let Ok(code) = domain::location::CountryCode::parse(&code) else {
            continue;
        };
        // The largest area comes first for each code.
        if list.last().is_none_or(|(last, _)| *last != code) {
            list.push((code, name));
        }
    }
    list.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(list)
}

/// Every country code with each name it goes by (its name, and in newer data its
/// three-letter code and short name), for finding one by what it's called.
pub(crate) async fn country_names(
    pool: &SqlitePool,
    columns: Columns,
) -> Result<Vec<(String, Vec<String>)>, sqlx::Error> {
    let extra = if columns.country_names {
        "iso_a3, name_long"
    } else {
        "NULL AS iso_a3, NULL AS name_long"
    };
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT country_code, name, {extra} FROM countries ORDER BY country_code"
    )))
    .fetch_all(pool)
    .await?;
    let mut by_code: Vec<(String, Vec<String>)> = Vec::new();
    for row in &rows {
        let Ok(code) = row.try_get::<String, _>("country_code") else {
            continue;
        };
        let names = ["name", "iso_a3", "name_long"]
            .into_iter()
            .filter_map(|column| row.try_get::<Option<String>, _>(column).ok().flatten())
            .filter(|name| !name.is_empty() && name != "-99");
        match by_code.last_mut() {
            Some((previous, known)) if *previous == code => known.extend(names),
            _ => by_code.push((code, names.collect())),
        }
    }
    Ok(by_code)
}

// --- Regions -------------------------------------------------------------------------------

async fn regions_in(
    pool: &SqlitePool,
    area: Area,
    country_code: &str,
    columns: Columns,
) -> Result<Vec<Feature>, sqlx::Error> {
    let postal = if columns.postal { "c.postal" } else { "NULL" };
    let query = format!(
        "SELECT c.fid, c.geom, c.country_code, c.name, {postal} AS postal FROM rtree_regions_geom AS r
         JOIN regions AS c ON c.fid = r.id
         WHERE r.maxx >= ? AND r.minx <= ? AND r.maxy >= ? AND r.miny <= ?
           AND c.country_code = ?"
    );
    let rows = sqlx::query(AssertSqlSafe(query))
        .bind(area.west)
        .bind(area.east)
        .bind(area.south)
        .bind(area.north)
        .bind(country_code)
        .fetch_all(pool)
        .await?;
    features(&rows)
}

/// A state or province: its name, and its postal code (empty when the data has none).
pub(crate) struct Region {
    pub name: String,
    pub postal: String,
}

/// The state or province of `country_code` that `at` is in, or the nearest one of that
/// country's; `None` if the country has none.
pub(crate) async fn region(
    pool: &SqlitePool,
    at: Point,
    country_code: &str,
    columns: Columns,
) -> Result<Option<Region>, sqlx::Error> {
    let region = |found: Feature| Region {
        name: found.name,
        postal: found.postal,
    };
    let inside = regions_in(pool, Area::at(at), country_code, columns).await?;
    if let Some(found) = containing(inside, at) {
        return Ok(Some(region(found)));
    }
    for degrees in SEARCH_DEGREES {
        let candidates = regions_in(pool, Area::around(at, degrees), country_code, columns).await?;
        if let Some((found, distance)) = nearest_boundary(candidates, at)
            && settled(distance, degrees)
        {
            return Ok(Some(region(found)));
        }
    }
    Ok(None)
}

// --- Cities --------------------------------------------------------------------------------

/// The city found for a point.
pub(crate) struct City {
    pub name: String,
    pub time_zone: String,
    pub distance_m: f64,
}

async fn cities_in(
    pool: &SqlitePool,
    area: Area,
    country_code: Option<&str>,
) -> Result<Vec<Feature>, sqlx::Error> {
    let rows = match country_code {
        Some(code) => sqlx::query(
            "SELECT c.fid, c.geom, c.country_code, c.name, c.time_zone, c.feature_code, c.population FROM rtree_cities_geom AS r
                 JOIN cities AS c ON c.fid = r.id
                 WHERE r.maxx >= ? AND r.minx <= ? AND r.maxy >= ? AND r.miny <= ?
                   AND c.country_code = ?",
        )
        .bind(area.west)
        .bind(area.east)
        .bind(area.south)
        .bind(area.north)
        .bind(code)
        .fetch_all(pool)
        .await?,
        None => sqlx::query(
            "SELECT c.fid, c.geom, c.country_code, c.name, c.time_zone, c.feature_code, c.population FROM rtree_cities_geom AS r
                 JOIN cities AS c ON c.fid = r.id
                 WHERE r.maxx >= ? AND r.minx <= ? AND r.maxy >= ? AND r.miny <= ?",
        )
        .bind(area.west)
        .bind(area.east)
        .bind(area.south)
        .bind(area.north)
        .fetch_all(pool)
        .await?,
    };
    features(&rows)
}

/// The nearest city among `features` that isn't a district (GeoNames `PPLX`, or a numbered
/// part of a bigger place among them, #061), with its distance from `point` in meters.
fn nearest_city(features: Vec<Feature>, point: Coordinates) -> Option<(Feature, f64)> {
    // A numbered part of a bigger place among them (e.g. "Paris 04" beside Paris) is a
    // district too, though GeoNames codes it as an ordinary place.
    let numbered_part = |feature: &Feature| {
        features.iter().any(|other| {
            other.population > feature.population
                && domain::location::is_numbered_part(&feature.name, &other.name)
        })
    };
    let parts: Vec<bool> = features.iter().map(numbered_part).collect();
    features
        .into_iter()
        .zip(parts)
        .filter(|(feature, part)| feature.geonames_code != "PPLX" && !part)
        .map(|(feature, _)| feature)
        .filter_map(|feature| {
            let Geometry::Point(at) = feature.geometry else {
                return None;
            };
            let distance = Coordinates::from_degrees(at.y, at.x)
                .ok()?
                .distance_m(point);
            Some((feature, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// The nearest city to `point` in `country_code`, or anywhere if that country has none.
pub(crate) async fn city(
    pool: &SqlitePool,
    point: Coordinates,
    country_code: &str,
) -> Result<Option<City>, sqlx::Error> {
    let at = Point {
        x: point.longitude(),
        y: point.latitude(),
    };
    for filter in [Some(country_code), None] {
        for degrees in SEARCH_DEGREES {
            let candidates = cities_in(pool, Area::around(at, degrees), filter).await?;
            if let Some((found, distance)) = nearest_city(candidates, point)
                && settled(distance, degrees)
            {
                return Ok(Some(City {
                    name: found.name,
                    time_zone: found.time_zone,
                    distance_m: distance,
                }));
            }
        }
    }
    Ok(None)
}

/// A city found by its name.
pub(crate) struct Named {
    pub name: String,
    pub country_code: String,
    pub time_zone: String,
    pub at: Point,
    /// A district (GeoNames `PPLX`).
    pub district: bool,
    pub population: i64,
}

/// The cities called `name` (case, accents, and punctuation ignored, by either search name;
/// in older data, the full name with case ignored), in `country_code` if given, the most populous first and
/// districts last.
pub(crate) async fn cities_named(
    pool: &SqlitePool,
    name: &str,
    country_code: Option<&str>,
    columns: Columns,
) -> Result<Vec<Named>, sqlx::Error> {
    let (matching, value) = if columns.search_name {
        (
            "(c.search_name = ?1 OR c.search_ascii = ?1)",
            crate::search_key(name),
        )
    } else {
        ("c.name = ?1 COLLATE NOCASE", name.trim().to_owned())
    };
    let country = if country_code.is_some() {
        " AND c.country_code = ?2"
    } else {
        ""
    };
    let query = format!(
        "SELECT c.fid, c.geom, c.country_code, c.name, c.time_zone, c.feature_code, c.population
         FROM cities AS c WHERE {matching}{country}"
    );
    let mut statement = sqlx::query(AssertSqlSafe(query)).bind(value);
    if let Some(code) = country_code {
        statement = statement.bind(code);
    }
    let rows = statement.fetch_all(pool).await?;
    let mut named: Vec<Named> = features(&rows)?
        .into_iter()
        .filter_map(|feature| {
            let Geometry::Point(at) = feature.geometry else {
                return None;
            };
            Some(Named {
                name: feature.name,
                country_code: feature.code,
                time_zone: feature.time_zone,
                at,
                district: feature.geonames_code == "PPLX",
                population: feature.population,
            })
        })
        .collect();
    named.sort_by(|a, b| {
        a.district
            .cmp(&b.district)
            .then(b.population.cmp(&a.population))
    });
    Ok(named)
}

/// A nearby city, with what the picker shows and the city's time zone.
pub(crate) struct Near {
    pub name: String,
    pub time_zone: String,
    pub distance_m: f64,
    pub bearing: f64,
    pub feature_code: String,
    pub population: i64,
}

/// Up to `limit` cities in `country_code` within `within_m` of `point`, nearest first (#061).
pub(crate) async fn nearby(
    pool: &SqlitePool,
    point: Coordinates,
    country_code: &str,
    limit: usize,
    within_m: f64,
) -> Result<Vec<Near>, sqlx::Error> {
    let at = Point {
        x: point.longitude(),
        y: point.latitude(),
    };
    let degrees = within_m / SAFE_METERS_PER_DEGREE;
    let candidates = cities_in(pool, Area::around(at, degrees), Some(country_code)).await?;
    let mut near: Vec<Near> = candidates
        .into_iter()
        .filter_map(|feature| {
            let Geometry::Point(spot) = feature.geometry else {
                return None;
            };
            let there = Coordinates::from_degrees(spot.y, spot.x).ok()?;
            let distance_m = point.distance_m(there);
            (distance_m <= within_m).then(|| Near {
                name: feature.name,
                time_zone: feature.time_zone,
                distance_m,
                bearing: point.bearing_to(there),
                feature_code: feature.geonames_code,
                population: feature.population,
            })
        })
        .collect();
    near.sort_by(|a, b| a.distance_m.total_cmp(&b.distance_m));
    near.truncate(limit);
    Ok(near)
}
