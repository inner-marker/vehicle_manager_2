//! Importing past fuel-ups from a spreadsheet (phaseplan-6.md 8d, decision #095). A Maintainer
//! on the vehicle, in Maintainer mode or above, only.
//!
//! 1. [`receive`]: the file (CSV, or an Excel workbook, `.xlsx`) is streamed to
//!    `data/imports/<token>.sheet`, 20 MB at most, then read as [`read`] reads it. Uploads
//!    over a day old are removed (with 6d's).
//! 2. [`read`]: a sheet's headings, each column's first values, and what each is suggested to
//!    hold (`domain::fuel_import`).
//! 3. [`check`] with the columns and settings chosen, and any rows fixed by hand: each row read
//!    as a fuel-up, matched to a place (8c's [`Geocoder::find`], once per distinct text), and
//!    checked as a new event would be (`domain::event_check`) against the vehicle's records
//!    and the rows before it. A fuel-up already here (the same day and odometer reading) isn't
//!    imported again. The answer: how many are ready, the dates they span, and each other row
//!    with why.
//! 4. [`import`]: the same, then the ready rows are written **in one transaction** as
//!    finalized fuel-ups, imported and logged by the importer; the rows not imported come back
//!    with why, for a CSV to fix and import again. The upload is then removed.
//!
//! **An uploaded file is untrusted.** It's 20 MB at most and 20,000 rows; a workbook's parts
//! may unpack to 200 MB at most, checked before it's read. Cells are read as values (a
//! formula's last result), never run.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use axum::body::Body;
use calamine::{Data, Reader as _, Xlsx};
use domain::access::{Actor, AssetAction, permits_on_asset};
use domain::api::{
    AssetsOutcome, FuelImportCheck, FuelImportColumn, FuelImportFile, FuelImportOutcome,
    FuelImportProblem, FuelImportSettings, PlaceMatch, UploadToken,
};
use domain::asset::AssetId;
use domain::custom_field::{CustomField, CustomFieldId};
use domain::dates::utc_to_local;
use domain::event::{Event, EventId, EventLocation, EventPatch, EventStatus, Finalized, Finalizer};
use domain::event_check::{CheckContext, LocationRule, PastReading, check as check_event, tidy};
use domain::fuel::fuel_meter;
use domain::fuel_import::{
    ColumnKind, MAX_FILE_BYTES, MAX_ROWS, PlaceText, Reader, RowTrouble, SAMPLE_VALUES,
    already_here, date_orders, missing_columns, suggest_columns,
};
use domain::i18n::{MessageId, messages};
use domain::label::Label;
use domain::lifecycle::LifecycleRecord;
use domain::location::{Coordinates, CountryCode, LocationSource, Place, TimeZone};
use domain::log_area;
use domain::meter::{EventKind, Meter, MeterId};
use domain::preferences::Preferences;
use domain::sheet_utils::excel_date;
use geocoder::{Geocoder, PlaceQuery};
use storage::events::EventWriter;
use storage::files::FileStore;

use crate::archive::import::{Received, forget_old, write_body};
use crate::assets::{AssetsContext, person_preferences};
use crate::commands::{ApplyError, Batch};

/// The most a workbook's parts may unpack to.
const UNPACKED_LIMIT: u64 = 200 * 1024 * 1024;

/// Rows with their numbers in the sheet.
type NumberedRows = Vec<(usize, Vec<String>)>;

/// How a `.zip` (and so an `.xlsx`) starts.
const ZIP_START: &[u8] = b"PK\x03\x04";

/// What importing fuel-ups runs with.
#[derive(Clone, Copy)]
pub struct FuelImportContext<'a> {
    /// The person, the database, and the clock.
    pub assets: &'a AssetsContext<'a>,
    /// Where uploads wait.
    pub store: &'a FileStore,
    /// The place data, if it's loaded (without it, rows take the place chosen for them).
    pub geocoder: Option<&'a Geocoder>,
}

/// Logs a failure and answers "unavailable".
fn failed(what: &str, error: &dyn std::fmt::Display) -> FuelImportOutcome {
    tracing::error!(target: log_area::APP, %error, what, "fuel import failed");
    FuelImportOutcome::Unavailable
}

/// Refuses the file.
fn refused(problem: FuelImportProblem) -> FuelImportOutcome {
    tracing::info!(target: log_area::APP, ?problem, "fuel import refused");
    FuelImportOutcome::Refused { problem }
}

/// Whether the person may import onto `asset`: a Maintainer on it, in Maintainer mode or above.
async fn allowed(context: &AssetsContext<'_>, asset: AssetId) -> Result<(), FuelImportOutcome> {
    let scope = context.visible(asset).await.map_err(|outcome| {
        if matches!(outcome, AssetsOutcome::Unavailable) {
            FuelImportOutcome::Unavailable
        } else {
            FuelImportOutcome::NotFound
        }
    })?;
    if permits_on_asset(
        &context.user.grants,
        context.user.mode,
        AssetAction::ManageEvents,
        scope,
    ) {
        Ok(())
    } else {
        tracing::debug!(target: log_area::APP, user = %context.user.user, %asset, "refused: importing fuel-ups");
        Err(FuelImportOutcome::NotAllowed)
    }
}

/// Where upload `token` waits.
fn upload_path(folder: &Path, token: &UploadToken) -> PathBuf {
    folder.join(format!("{}.sheet", token.as_str()))
}

// --- Receiving and reading the file ----------------------------------------------------------

/// Receives a file of fuel-ups for vehicle `asset` (the request's `body`), then answers its
/// first sheet's columns.
pub async fn receive(
    context: FuelImportContext<'_>,
    asset: AssetId,
    body: Body,
) -> FuelImportOutcome {
    if let Err(outcome) = allowed(context.assets, asset).await {
        return outcome;
    }
    match save_upload(context.store, body, context.assets.clock.now()).await {
        Ok(token) => read(context, &token, asset, 0).await,
        Err(outcome) => outcome,
    }
}

/// Writes an uploaded file to `data/imports/`, as it arrives; its token.
async fn save_upload(
    store: &FileStore,
    body: Body,
    now: domain::time::UnixMillis,
) -> Result<UploadToken, FuelImportOutcome> {
    let folder = store
        .imports_dir()
        .map_err(|error| failed("imports folder", &error))?;
    forget_old(&folder, now);
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|error| failed("upload name", &error))?;
    let token = UploadToken::from_bytes(random);
    let partial = folder.join(format!("{}.part", token.as_str()));
    let outcome = match write_body(&partial, body, MAX_FILE_BYTES).await {
        Ok(()) => std::fs::rename(&partial, upload_path(&folder, &token))
            .map_err(|error| failed("upload", &error)),
        Err(Received::TooLarge) => Err(refused(FuelImportProblem::TooLarge)),
        Err(Received::Failed(error)) => Err(failed("upload", &error)),
    };
    if let Err(outcome) = outcome {
        let _ = std::fs::remove_file(&partial);
        return Err(outcome);
    }
    tracing::info!(target: log_area::APP, upload = token.as_str(), "fuel-ups file uploaded");
    Ok(token)
}

/// Upload `token`'s sheet `sheet` (0 for CSV): its columns, with what each is suggested to
/// hold on vehicle `asset`.
pub async fn read(
    context: FuelImportContext<'_>,
    token: &UploadToken,
    asset: AssetId,
    sheet: usize,
) -> FuelImportOutcome {
    match read_file(context, token, asset, sheet).await {
        Ok(outcome) | Err(outcome) => outcome,
    }
}

async fn read_file(
    context: FuelImportContext<'_>,
    token: &UploadToken,
    asset: AssetId,
    sheet: usize,
) -> Result<FuelImportOutcome, FuelImportOutcome> {
    allowed(context.assets, asset).await?;
    let table = load(context.store, token, sheet).await?;
    let database = context.assets.database;
    let meters = database
        .meters_of(asset)
        .await
        .map_err(|error| failed("meters", &error))?;
    let fields = database
        .custom_fields_of(asset)
        .await
        .map_err(|error| failed("fields", &error))?;
    let suggested = suggest_columns(&table.headings, &meters, &fields);
    let values: Vec<Vec<String>> = table.rows.iter().map(|(_, row)| row.clone()).collect();
    let columns = table
        .headings
        .iter()
        .zip(&suggested)
        .enumerate()
        .map(|(at, (heading, kind))| FuelImportColumn {
            heading: heading.clone(),
            samples: values
                .iter()
                .filter_map(|row| row.get(at).filter(|value| !value.is_empty()).cloned())
                .take(SAMPLE_VALUES)
                .collect(),
            suggested: *kind,
        })
        .collect();
    Ok(FuelImportOutcome::File {
        file: Box::new(FuelImportFile {
            upload: token.clone(),
            sheets: table.sheets,
            sheet,
            columns,
            rows: table.rows.len(),
            date_orders: date_orders(&values, &suggested),
        }),
    })
}

/// A sheet's cells as text: its headings, and each row under them with its row number.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Table {
    /// A workbook's sheets' names (none for CSV).
    sheets: Vec<String>,
    /// The headings.
    headings: Vec<String>,
    /// Each row's number in the sheet (the headings' is 1 in a CSV) and cells, as many as
    /// there are headings.
    rows: NumberedRows,
}

/// Reads upload `token`'s sheet `sheet` (off the async threads: it's file work).
async fn load(
    store: &FileStore,
    token: &UploadToken,
    sheet: usize,
) -> Result<Table, FuelImportOutcome> {
    let folder = store
        .imports_dir()
        .map_err(|error| failed("imports folder", &error))?;
    let path = upload_path(&folder, token);
    tokio::task::spawn_blocking(move || {
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(refused(FuelImportProblem::UploadGone));
            }
            Err(error) => return Err(failed("read upload", &error)),
        };
        read_table(&bytes, sheet).map_err(refused)
    })
    .await
    .map_err(|error| failed("read upload", &error))?
}

/// A file's sheet `sheet` as a table: a workbook if it's a `.zip`, else CSV.
fn read_table(bytes: &[u8], sheet: usize) -> Result<Table, FuelImportProblem> {
    if bytes.starts_with(ZIP_START) {
        let (sheets, rows) = read_workbook(bytes, sheet)?;
        table_of(sheets, rows)
    } else if sheet == 0 {
        table_of(Vec::new(), read_csv(bytes)?)
    } else {
        Err(FuelImportProblem::Unreadable)
    }
}

/// A CSV file's rows, numbered from 1. UTF-8, or else each byte one character (Latin-1).
fn read_csv(bytes: &[u8]) -> Result<NumberedRows, FuelImportProblem> {
    let text = std::str::from_utf8(bytes).map_or_else(
        |_| bytes.iter().copied().map(char::from).collect(),
        str::to_owned,
    );
    // Text has no NULs; something else (a picture, a PDF) does.
    if text.contains('\0') {
        return Err(FuelImportProblem::Unreadable);
    }
    Ok(domain::csv_utils::read(&text)
        .into_iter()
        .enumerate()
        .map(|(at, row)| (at + 1, row))
        .collect())
}

/// A workbook's sheets' names, and sheet `sheet`'s rows with their numbers in it.
fn read_workbook(
    bytes: &[u8],
    sheet: usize,
) -> Result<(Vec<String>, NumberedRows), FuelImportProblem> {
    check_unpacked_size(bytes)?;
    let mut workbook = Xlsx::new(Cursor::new(bytes)).map_err(|_| FuelImportProblem::Unreadable)?;
    let names = workbook.sheet_names();
    let name = names.get(sheet).ok_or(FuelImportProblem::Unreadable)?;
    let range = workbook
        .worksheet_range(name)
        .map_err(|_| FuelImportProblem::Unreadable)?;
    let first = range
        .start()
        .and_then(|(row, _)| usize::try_from(row).ok())
        .unwrap_or(0);
    let rows = range
        .rows()
        .enumerate()
        .map(|(at, cells)| (first + at + 1, cells.iter().map(cell_text).collect()))
        .collect();
    Ok((names, rows))
}

/// Refuses a workbook whose parts would unpack to more than [`UNPACKED_LIMIT`].
fn check_unpacked_size(bytes: &[u8]) -> Result<(), FuelImportProblem> {
    let mut zip =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| FuelImportProblem::Unreadable)?;
    let mut total = 0_u64;
    for index in 0..zip.len() {
        let entry = zip
            .by_index_raw(index)
            .map_err(|_| FuelImportProblem::Unreadable)?;
        total = total.saturating_add(entry.size());
    }
    if total > UNPACKED_LIMIT {
        return Err(FuelImportProblem::TooLarge);
    }
    Ok(())
}

/// A workbook cell as the text the import reads: dates written out (`2025-03-14 15:30`), a
/// time alone as `15:30`, yes and no for a checkbox, and an error as Excel shows it.
fn cell_text(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(text) | Data::DurationIso(text) => text.trim().to_owned(),
        Data::DateTimeIso(text) => text.replacen('T', " ", 1),
        Data::Int(value) => value.to_string(),
        Data::Float(value) => value.to_string(),
        Data::Bool(value) => if *value { "yes" } else { "no" }.to_owned(),
        Data::DateTime(at) => {
            let serial = at.as_f64().to_string();
            if at.is_duration() {
                return serial;
            }
            let written = excel_date(&serial).unwrap_or_else(|| serial.clone());
            if at.as_f64() < 1.0 {
                // A time of day alone: Excel's day 0 is no date.
                written
                    .split_once(' ')
                    .map_or_else(|| "00:00".to_owned(), |(_, time)| time.to_owned())
            } else {
                written
            }
        }
        Data::Error(_) => cell.to_string(),
    }
}

/// The table from a sheet's `rows`: the first that isn't blank is the headings, blank rows
/// are left out, and each row has a cell for each heading.
fn table_of(sheets: Vec<String>, rows: NumberedRows) -> Result<Table, FuelImportProblem> {
    let blank = |row: &[String]| row.iter().all(|cell| cell.trim().is_empty());
    let mut rows = rows.into_iter().filter(|(_, row)| !blank(row));
    let Some((_, headings)) = rows.next() else {
        return Err(FuelImportProblem::Empty);
    };
    let headings: Vec<String> = headings.iter().map(|cell| cell.trim().to_owned()).collect();
    let mut table = Table {
        sheets,
        rows: Vec::new(),
        headings,
    };
    for (number, mut row) in rows {
        if table.rows.len() == MAX_ROWS {
            return Err(FuelImportProblem::TooManyRows);
        }
        row.resize(table.headings.len(), String::new());
        table.rows.push((number, row));
    }
    if table.rows.is_empty() {
        return Err(FuelImportProblem::Empty);
    }
    Ok(table)
}

// --- Checking and importing ------------------------------------------------------------------

/// What importing upload `token` with `settings` would do.
pub async fn check(
    context: FuelImportContext<'_>,
    token: &UploadToken,
    settings: &FuelImportSettings,
) -> FuelImportOutcome {
    match plan(context, token, settings).await {
        Ok(planned) => {
            let span = planned
                .ready
                .iter()
                .filter_map(|event| utc_to_local(event.dates.start, &event.dates.zone).ok())
                .map(|(day, _)| day)
                .fold(None, |span: Option<(String, String)>, day| match span {
                    None => Some((day.clone(), day)),
                    Some((first, last)) => Some((first.min(day.clone()), last.max(day))),
                });
            FuelImportOutcome::Checked {
                check: Box::new(FuelImportCheck {
                    missing: planned.missing,
                    ready: planned.ready.len(),
                    span,
                    troubles: planned.troubles,
                    places: planned.places,
                }),
            }
        }
        Err(outcome) => outcome,
    }
}

/// Imports upload `token`'s ready rows with `settings`, together, then removes the upload.
pub async fn import(
    context: FuelImportContext<'_>,
    token: &UploadToken,
    settings: &FuelImportSettings,
) -> FuelImportOutcome {
    let planned = match plan(context, token, settings).await {
        Ok(planned) => planned,
        Err(outcome) => return outcome,
    };
    if !planned.missing.is_empty() {
        return FuelImportOutcome::Checked {
            check: Box::new(FuelImportCheck {
                missing: planned.missing,
                ready: 0,
                span: None,
                troubles: Vec::new(),
                places: Vec::new(),
            }),
        };
    }
    let imported = planned.ready.len();
    if let Err(error) = write(context.assets, planned.ready).await {
        return failed("write fuel-ups", &error);
    }
    if let Ok(folder) = context.store.imports_dir()
        && let Err(error) = std::fs::remove_file(upload_path(&folder, token))
    {
        tracing::warn!(target: log_area::APP, %error, "couldn't remove an imported upload");
    }
    tracing::info!(target: log_area::APP, asset = %settings.asset, imported, not_imported = planned.troubles.len(), "fuel-ups imported");
    FuelImportOutcome::Imported {
        imported,
        headings: planned.headings,
        not_imported: planned.troubles,
    }
}

/// Writes `events` as new records, in one transaction.
async fn write(context: &AssetsContext<'_>, events: Vec<Event>) -> Result<(), ApplyError> {
    let device = crate::startup::server_device().unwrap_or(context.user.device);
    let actor = Actor {
        user: context.user.user,
        mode: context.user.mode,
    };
    let mut batch = Batch::begin(
        context.database,
        context.health,
        device,
        Some(actor),
        context.clock,
    )
    .await?;
    for event in events {
        let id: EventId = crate::ids::new_id(context.clock.now()).map_err(ApplyError::NewId)?;
        batch
            .create(&EventWriter, id, EventPatch::all(event))
            .await?;
    }
    batch.commit().await
}

/// What importing would do.
#[derive(Debug, Default)]
struct Planned {
    /// What the columns still need (then no row is read).
    missing: Vec<MessageId>,
    /// The file's headings.
    headings: Vec<String>,
    /// The fuel-ups ready to go in, finalized.
    ready: Vec<Event>,
    /// The rows that won't, and why.
    troubles: Vec<RowTrouble>,
    /// The places the rows give.
    places: Vec<PlaceMatch>,
}

/// Reads, places, and checks every row of upload `token` with `settings`.
async fn plan(
    context: FuelImportContext<'_>,
    token: &UploadToken,
    settings: &FuelImportSettings,
) -> Result<Planned, FuelImportOutcome> {
    let assets = context.assets;
    allowed(assets, settings.asset).await?;
    let table = load(context.store, token, settings.sheet).await?;
    let mut missing = missing_columns(&settings.columns);
    if settings.columns.len() != table.headings.len() {
        missing.push(messages::FUEL_IMPORT_COLUMNS_MISSING);
    }
    if !missing.is_empty() {
        return Ok(Planned {
            missing,
            headings: table.headings,
            ..Planned::default()
        });
    }
    let vehicle = Vehicle::load(assets, settings.asset).await?;
    let units = person_preferences(assets)
        .await
        .map_err(|_| FuelImportOutcome::Unavailable)?;
    let home = settings
        .place
        .as_ref()
        .and_then(|location| location.place.as_ref())
        .map(|place| place.country)
        .or(vehicle.home);
    let mut rows = Rows {
        context,
        settings,
        units,
        vehicle,
        places: Places {
            geocoder: context.geocoder,
            home,
            found: BTreeMap::new(),
        },
        ready: Vec::new(),
        troubles: Vec::new(),
    };
    for (number, values) in &table.rows {
        let values = settings
            .fixed
            .iter()
            .find(|fixed| fixed.row == *number)
            .map_or(values, |fixed| &fixed.values);
        rows.take(*number, values).await;
    }
    Ok(Planned {
        missing,
        headings: table.headings,
        ready: rows.ready,
        troubles: rows.troubles,
        places: rows.places.matches(),
    })
}

/// What a vehicle's rows are checked against.
struct Vehicle {
    /// Its kinds of events.
    kinds: Vec<EventKind>,
    /// Its meters.
    meters: Vec<(MeterId, Meter)>,
    /// Its custom fields.
    fields: Vec<(CustomFieldId, CustomField)>,
    /// Its fuel odometer.
    odometer: Option<MeterId>,
    /// Its events (and the rows ready so far).
    events: Vec<Event>,
    /// The readings that count (and the rows ready so far).
    history: Vec<PastReading>,
    /// Its lifecycle events.
    lifecycle: Vec<LifecycleRecord>,
    /// The country of its latest event with a place.
    home: Option<CountryCode>,
}

impl Vehicle {
    async fn load(context: &AssetsContext<'_>, id: AssetId) -> Result<Self, FuelImportOutcome> {
        let database = context.database;
        let asset = database
            .asset(id)
            .await
            .map_err(|error| failed("asset", &error))?
            .ok_or(FuelImportOutcome::NotFound)?;
        let meters = database
            .meters_of(id)
            .await
            .map_err(|error| failed("meters", &error))?;
        let mut events: Vec<Event> = database
            .events_of(id)
            .await
            .map_err(|error| failed("events", &error))?
            .into_iter()
            .map(|(_, event)| event)
            .collect();
        events.sort_by_key(|event| event.dates.start);
        let home = events
            .iter()
            .rev()
            .find_map(|event| event.location.place.as_ref().map(|place| place.country));
        Ok(Self {
            kinds: domain::profile::event_kinds(&asset.kind),
            odometer: fuel_meter(&meters),
            fields: database
                .custom_fields_of(id)
                .await
                .map_err(|error| failed("fields", &error))?,
            history: database
                .readings_of(id)
                .await
                .map_err(|error| failed("readings", &error))?
                .into_iter()
                .map(|reading| PastReading {
                    meter: reading.meter,
                    at: reading.at,
                    value: reading.value,
                    reset: reading.reset,
                })
                .collect(),
            lifecycle: crate::lifecycle::records(database, id, &[])
                .await
                .map_err(|error| failed("lifecycle", &error))?,
            meters,
            events,
            home,
        })
    }
}

/// A row's problem: the column at fault, if it's one, and why.
type Problem = (Option<usize>, MessageId);

/// The rows being read, and what's ready so far.
struct Rows<'a> {
    context: FuelImportContext<'a>,
    settings: &'a FuelImportSettings,
    units: Preferences,
    vehicle: Vehicle,
    places: Places<'a>,
    ready: Vec<Event>,
    troubles: Vec<RowTrouble>,
}

impl Rows<'_> {
    /// Reads row `number`'s `values`: ready, or a trouble.
    async fn take(&mut self, number: usize, values: &[String]) {
        match self.event(values).await {
            Ok(event) => {
                self.vehicle
                    .history
                    .extend(event.readings.iter().map(|reading| PastReading {
                        meter: reading.meter,
                        at: event.dates.start,
                        value: reading.value,
                        reset: reading.reset,
                    }));
                self.vehicle.events.push(event.clone());
                self.ready.push(event);
            }
            Err((column, problem)) => self.troubles.push(RowTrouble {
                row: number,
                values: values.to_vec(),
                column,
                problem,
            }),
        }
    }

    /// The column holding `wanted`, if one does.
    fn column(&self, wanted: fn(&ColumnKind) -> bool) -> Option<usize> {
        self.settings.columns.iter().position(wanted)
    }

    /// Row `values` as a finalized fuel-up, checked.
    async fn event(&mut self, values: &[String]) -> Result<Event, Problem> {
        let reader = Reader {
            columns: &self.settings.columns,
            meters: &self.vehicle.meters,
            fields: &self.vehicle.fields,
            units: &self.units,
            order: self.settings.order,
            currency: self.settings.currency,
            full_by_default: self.settings.full_by_default,
        };
        let row = reader
            .read(values)
            .map_err(|problem| (problem.column, problem.problem))?;
        let (location, zone) = self.locate(&row.place).await?;
        let date_column =
            self.column(|kind| matches!(kind, ColumnKind::Date | ColumnKind::DateTime));
        let assets = self.context.assets;
        let input = row
            .into_input(
                self.settings.asset,
                location,
                zone.unwrap_or_else(|| self.settings.zone.clone()),
                self.settings.minutes,
            )
            .map_err(|problem| (date_column, problem))?;
        if already_here(&input, &self.vehicle.events, self.vehicle.odometer) {
            return Err((None, messages::FUEL_IMPORT_ALREADY_HERE));
        }
        let now = assets.clock.now();
        let mut event = input.into_draft(assets.user.user, now);
        let checks = CheckContext {
            kinds: &self.vehicle.kinds,
            meters: &self.vehicle.meters,
            fields: &self.vehicle.fields,
            history: &self.vehicle.history,
            location_rule: LocationRule::Required,
            may_override_readings: false,
            requirements: &[],
            outstanding_squawks: &[],
            lifecycle: &self.vehicle.lifecycle,
        };
        let warnings = check_event(&event, &checks).map_err(|problem| (None, problem.message()))?;
        tidy(&mut event, &checks, &warnings);
        event.status = EventStatus::Finalized;
        event.finalized = Some(Finalized {
            at: now,
            by: Finalizer::User(assets.user.user),
        });
        Ok(event)
    }

    /// Where row `place` was, and its place's time zone: the place found, else the one chosen
    /// for rows without.
    async fn locate(
        &mut self,
        place: &PlaceText,
    ) -> Result<(EventLocation, Option<TimeZone>), Problem> {
        let name_column = self.column(|kind| matches!(kind, ColumnKind::PlaceName));
        let name = place
            .name
            .as_deref()
            .map(Label::parse)
            .transpose()
            .map_err(|error| (name_column, error.message()))?;
        let found = self.places.find(place).await;
        if let Some(Some((found, zone))) = found {
            let location = EventLocation {
                place: Some(found),
                coordinates: place.coordinates,
                accuracy_m: None,
                fix_time: None,
                source: LocationSource::Manual,
                place_name: name,
                saved_place: None,
                geocoder_version: self
                    .places
                    .geocoder
                    .map(|geocoder| geocoder.info().data_version.clone()),
                missing_reason: None,
            };
            return Ok((location, zone));
        }
        let Some(chosen) = &self.settings.place else {
            return Err(if found.is_some() {
                let city = self.column(|kind| {
                    matches!(
                        kind,
                        ColumnKind::City | ColumnKind::CityRegion | ColumnKind::Latitude
                    )
                });
                (city, messages::FUEL_IMPORT_PLACE_NOT_FOUND)
            } else {
                (None, messages::FUEL_IMPORT_NO_PLACE)
            });
        };
        let mut location = chosen.clone();
        if name.is_some() {
            location.place_name = name;
        }
        Ok((location, None))
    }
}

/// A place found, and its time zone.
type FoundPlace = (Place, Option<TimeZone>);

/// The places rows give, each looked up once.
struct Places<'a> {
    geocoder: Option<&'a Geocoder>,
    /// The country to look in first when a row doesn't say.
    home: Option<CountryCode>,
    /// Each distinct text, what it was matched to, and how many rows give it.
    found: BTreeMap<String, (Option<FoundPlace>, usize)>,
}

impl Places<'_> {
    /// The place `text` gives: `None` if it gives none, `Some(None)` if none was found.
    async fn find(&mut self, text: &PlaceText) -> Option<Option<FoundPlace>> {
        let (key, query) = if let Some(point) = text.coordinates {
            (
                format!("{}, {}", point.latitude(), point.longitude()),
                Query::Point(point),
            )
        } else {
            let parts = text.parts()?;
            let key = [
                Some(&parts.city),
                parts.region.as_ref(),
                parts.country.as_ref(),
            ]
            .into_iter()
            .flatten()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
            (key, Query::Named(parts))
        };
        if let Some((found, rows)) = self.found.get_mut(&key) {
            *rows += 1;
            return Some(found.clone());
        }
        let found = self.look_up(&query).await;
        self.found.insert(key, (found.clone(), 1));
        Some(found)
    }

    /// Asks the place data.
    async fn look_up(&self, query: &Query) -> Option<FoundPlace> {
        let geocoder = self.geocoder?;
        let found = match query {
            Query::Point(point) => geocoder
                .lookup(*point)
                .await
                .map(|found| Some((found.place, found.time_zone))),
            Query::Named(parts) => geocoder
                .find(
                    PlaceQuery {
                        city: &parts.city,
                        region: parts.region.as_deref(),
                        country: parts.country.as_deref(),
                    },
                    self.home.as_ref(),
                )
                .await
                .map(|found| found.map(|found| (found.place, found.time_zone))),
        };
        found.unwrap_or_else(|error| {
            tracing::warn!(target: log_area::APP, %error, "fuel import: place lookup failed");
            None
        })
    }

    /// Each text and what it was matched to.
    fn matches(&self) -> Vec<PlaceMatch> {
        self.found
            .iter()
            .map(|(text, (found, rows))| PlaceMatch {
                text: text.clone(),
                place: found.as_ref().map(|(place, _)| place.clone()),
                rows: *rows,
            })
            .collect()
    }
}

/// What a row's place is looked up by.
enum Query {
    /// Its coordinates.
    Point(Coordinates),
    /// Its city, state or province, and country.
    Named(domain::fuel_import::PlaceParts),
}

#[cfg(test)]
mod tests;
