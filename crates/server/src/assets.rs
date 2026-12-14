//! Vehicles, their meters, and their custom fields on the server (decisions #030, #052).
//!
//! Who may do what (plan §6 roles, `domain::access`):
//! - **See** a vehicle: any role that covers it (on it, its group, or all vehicles).
//! - **Add** one: the household's Admin, in Admin mode. It gets copies of its profile's
//!   meters and custom fields (the odometer in the person's miles/km preference).
//! - **Edit, archive** one: the Admin role on it, in Admin mode. **Delete** one (for mistakes):
//!   the household's Admin, typing its name. **Move** one to another group (which changes who
//!   can see it): the household's Admin, after a preview of who gains and loses access.
//! - **Meters and custom fields:** the Maintainer role on it, in Maintainer or Admin mode.
//!
//! Every change is a command made as the person, so it's in the audit trail.

use domain::access::{
    AdminAction, AssetAction, AssetScope, access_change, permits_admin, permits_on_asset, role_on,
};
use domain::api::{AssetSummary, AssetView, AssetsOutcome, GarageView, GroupSummary, MoveChange};
use domain::asset::{Asset, AssetId, AssetPatch};
use domain::asset_form::{AssetForm, FieldForm, MeterForm, Problem, confirms_name};
use domain::attachment::{AttachmentId, is_main_photo_of};
use domain::command::{Change, Clearable, Record};
use domain::custom_field::{CustomField, CustomFieldId, CustomFieldPatch, FieldKind};
use domain::garage::{GarageOrderId, GarageOrderPatch, MAX_ORDER_LENGTH};
use domain::group::GroupId;
use domain::i18n::Translator;
use domain::id::{DatabaseId, Id};
use domain::location::TimeZone;
use domain::log_area;
use domain::meter::{Meter, MeterError, MeterId, MeterPatch};
use domain::preferences::{Preferences, PreferencesId};
use domain::profile::profile;
use domain::time::Clock;
use domain::vehicle_type::TypeProblem;
use storage::Database;
use storage::assets::{AssetWriter, CustomFieldWriter, GarageOrderWriter, MeterWriter};
use storage::commands::RecordWriter;

use crate::commands::issue_from;
use crate::health::Health;
use crate::origin::Origin;
use crate::sessions::SignedIn;

/// What vehicle requests need.
pub struct AssetsContext<'a> {
    /// The database.
    pub database: &'a Database,
    /// Its ID (the household preferences' record ID).
    pub database_id: DatabaseId,
    /// Who is asking.
    pub user: &'a SignedIn,
    /// The server's health.
    pub health: Health,
    /// The real clock.
    pub clock: &'a (dyn Clock + Sync),
    /// Where the change comes from: online, or a desktop's pushed operation (`crate::origin`).
    pub origin: Origin<'a>,
}

/// Logs a failure and answers "unavailable".
pub(crate) fn unavailable(what: &str, error: &dyn std::fmt::Display) -> AssetsOutcome {
    tracing::error!(target: log_area::APP, what, %error, "vehicle request failed");
    AssetsOutcome::Unavailable
}

impl AssetsContext<'_> {
    /// Saves a change as the person.
    pub(crate) async fn save<R: Record, W: RecordWriter<R> + Sync>(
        &self,
        writer: &W,
        change: Change<R>,
    ) -> Result<(), AssetsOutcome> {
        let actor = domain::access::Actor {
            user: self.user.user,
            mode: self.user.mode,
        };
        issue_from(
            &self.origin,
            self.database,
            writer,
            change,
            self.user.device,
            Some(actor),
            self.health,
            self.clock,
        )
        .await
        .map(|_| ())
        .map_err(|error| unavailable("save", &error))
    }

    /// A new record ID.
    pub(crate) fn new_id<T>(&self) -> Result<Id<T>, AssetsOutcome> {
        self.origin
            .new_id(self.clock.now())
            .map_err(|error| unavailable("new id", &error))
    }

    /// Whether the person may do a household-wide `action` now.
    pub(crate) fn may(&self, action: AdminAction) -> bool {
        permits_admin(&self.user.grants, self.user.mode, action)
    }

    /// The vehicle as the permission check sees it, if it exists and the person can see it.
    pub(crate) async fn visible(&self, id: AssetId) -> Result<AssetScope, AssetsOutcome> {
        let scope = self
            .database
            .asset_scope(id)
            .await
            .map_err(|error| unavailable("asset scope", &error))?
            .ok_or(AssetsOutcome::NotFound)?;
        if role_on(&self.user.grants, scope).is_none() {
            return Err(AssetsOutcome::NotFound);
        }
        Ok(scope)
    }

    /// The vehicle, if the person may do `action` on it now.
    pub(crate) async fn allowed(
        &self,
        id: AssetId,
        action: AssetAction,
    ) -> Result<Asset, AssetsOutcome> {
        let scope = self.visible(id).await?;
        if !permits_on_asset(&self.user.grants, self.user.mode, action, scope) {
            return Err(AssetsOutcome::NotAllowed);
        }
        self.database
            .asset(id)
            .await
            .map_err(|error| unavailable("asset", &error))?
            .ok_or(AssetsOutcome::NotFound)
    }

    /// Whether `group` exists.
    async fn group_exists(&self, group: GroupId) -> Result<bool, AssetsOutcome> {
        let groups = self
            .database
            .groups()
            .await
            .map_err(|error| unavailable("groups", &error))?;
        Ok(groups.iter().any(|(id, _)| *id == group))
    }
}

/// Turns `Result<AssetsOutcome, AssetsOutcome>` into the outcome either way.
fn either(result: Result<AssetsOutcome, AssetsOutcome>) -> AssetsOutcome {
    result.unwrap_or_else(|outcome| outcome)
}

// --- The Garage and one vehicle ----------------------------------------------------------

/// The Garage: the groups and vehicles the person can see, each with its most urgent due step
/// in the person's `zone` (#082).
pub async fn garage(context: &AssetsContext<'_>, zone: &TimeZone) -> AssetsOutcome {
    either(garage_view(context, zone).await)
}

async fn garage_view(
    context: &AssetsContext<'_>,
    zone: &TimeZone,
) -> Result<AssetsOutcome, AssetsOutcome> {
    let database = context.database;
    let groups = database
        .groups()
        .await
        .map_err(|error| unavailable("groups", &error))?;
    let all = database
        .assets()
        .await
        .map_err(|error| unavailable("assets", &error))?;
    let grants = &context.user.grants;
    let types = database
        .vehicle_types()
        .await
        .map_err(|error| unavailable("vehicle types", &error))?;
    // Each vehicle the person's grants cover, with their role on it.
    let mut assets: Vec<AssetSummary> = all
        .into_iter()
        .filter_map(|(id, asset)| {
            let scope = AssetScope {
                id,
                group: asset.group,
            };
            role_on(grants, scope).map(|role| AssetSummary {
                id,
                permissions: domain::access::permissions_on(grants, scope),
                vehicle_type: domain::vehicle_type::label_of(asset.vehicle_type, &types),
                standing: domain::lifecycle::Standing::default(),
                asset,
                role,
                plate: None,
                due: None,
                ready: None,
            })
        })
        .collect();
    let fleet = fill_in_summaries(context, &mut assets, zone).await?;
    let can_manage_groups = context.may(AdminAction::ManageGroups);
    // Each group with how many visible vehicles it has; empty ones only for the Admin.
    let groups: Vec<GroupSummary> = groups
        .into_iter()
        .map(|(id, group)| GroupSummary {
            id,
            group,
            vehicles: assets
                .iter()
                .filter(|summary| summary.asset.group == id)
                .count(),
        })
        .filter(|summary| summary.vehicles > 0 || can_manage_groups)
        .collect();
    let garage_order = database
        .garage_order(context.user.user.cast())
        .await
        .map_err(|error| unavailable("garage order", &error))?
        .unwrap_or_default();
    tracing::debug!(target: log_area::APP, user = %context.user.user, vehicles = assets.len(), groups = groups.len(), "garage");
    Ok(AssetsOutcome::Garage {
        view: Box::new(GarageView {
            groups,
            assets,
            can_add: context.may(AdminAction::AddAsset),
            can_manage_groups,
            sort: person_preferences(context).await?.garage_sort,
            order: garage_order.order,
            pinned: garage_order.pinned,
            fleet,
        }),
    })
}

/// Fills in each Garage card's due step, plate, and lifecycle standing, and gives the fleet
/// strip's counts over the vehicles the Garage shows (not retired or disposed, #083).
async fn fill_in_summaries(
    context: &AssetsContext<'_>,
    assets: &mut [AssetSummary],
    zone: &TimeZone,
) -> Result<domain::due::FleetCounts, AssetsOutcome> {
    let database = context.database;
    let warnings = crate::due::household_warnings(database, context.database_id.cast())
        .await
        .map_err(|error| unavailable("due warnings", &error))?;
    let now = context.clock.now();
    // The fleet strip counts what the Garage shows: not retired or disposed vehicles (#083).
    let mut steps = Vec::new();
    let mut open_squawks = 0;
    for summary in assets.iter_mut() {
        let due = crate::due::vehicle_due_in_full(database, summary.id, zone, now, &warnings)
            .await
            .map_err(|error| unavailable("due", &error))?;
        summary.due = due.most_urgent();
        summary.ready =
            crate::readiness::default_badge(database, summary.id, &due.entries, zone, now)
                .await
                .map_err(|error| unavailable("readiness", &error))?;
        summary.plate = current_plate(database, summary.id).await?;
        summary.asset.main_photo = live_main_photo(database, summary.id, &summary.asset).await?;
        summary.standing = crate::lifecycle::standing(database, summary.id, summary.asset.status)
            .await
            .map_err(|error| unavailable("lifecycle", &error))?;
        if summary.standing.status.shows_in_garage() {
            steps.extend(due.entries.iter().map(|entry| entry.due.step));
            open_squawks += database
                .outstanding_squawks_of(summary.id)
                .await
                .map_err(|error| unavailable("squawks", &error))?
                .len();
        }
    }
    Ok(domain::due::FleetCounts::of(steps, open_squawks))
}

/// One vehicle's page.
pub async fn view(context: &AssetsContext<'_>, id: AssetId) -> AssetsOutcome {
    either(asset_view(context, id).await)
}

async fn asset_view(
    context: &AssetsContext<'_>,
    id: AssetId,
) -> Result<AssetsOutcome, AssetsOutcome> {
    let scope = context.visible(id).await?;
    let database = context.database;
    let mut asset = database
        .asset(id)
        .await
        .map_err(|error| unavailable("asset", &error))?
        .ok_or(AssetsOutcome::NotFound)?;
    asset.main_photo = live_main_photo(database, id, &asset).await?;
    let meters = database
        .meters_of(id)
        .await
        .map_err(|error| unavailable("meters", &error))?;
    let fields = database
        .custom_fields_of(id)
        .await
        .map_err(|error| unavailable("custom fields", &error))?;
    let grants = &context.user.grants;
    let mode = context.user.mode;
    let standing = crate::lifecycle::standing(database, id, asset.status)
        .await
        .map_err(|error| unavailable("lifecycle", &error))?;
    let vehicle_type = match asset.vehicle_type {
        Some(type_id) => database
            .vehicle_type(type_id)
            .await
            .map_err(|error| unavailable("vehicle type", &error))?
            .map(|kept| domain::vehicle_type::TypeLabel {
                name: kept.name,
                icon: kept.icon,
            }),
        None => None,
    };
    Ok(AssetsOutcome::Asset {
        view: Box::new(AssetView {
            id,
            vehicle_type,
            permissions: domain::access::permissions_on(grants, scope),
            asset,
            role: role_on(grants, scope).ok_or(AssetsOutcome::NotFound)?,
            can_manage: permits_on_asset(grants, mode, AssetAction::ManageAsset, scope),
            can_configure: permits_on_asset(grants, mode, AssetAction::ConfigureMaintenance, scope),
            can_move: context.may(AdminAction::ManageGroups),
            meters,
            fields,
            plate: current_plate(database, id).await?,
            standing,
        }),
    })
}

/// Vehicle `id`'s main photo (#24), if it's still one of its own photos: one removed since it
/// was chosen counts as none.
async fn live_main_photo(
    database: &Database,
    id: AssetId,
    asset: &Asset,
) -> Result<Option<AttachmentId>, AssetsOutcome> {
    let Some(photo) = asset.main_photo else {
        return Ok(None);
    };
    let found = database
        .attachment(photo)
        .await
        .map_err(|error| unavailable("main photo", &error))?;
    Ok(found
        .is_some_and(|attachment| is_main_photo_of(&attachment, id))
        .then_some(photo))
}

/// Makes `photo` vehicle `id`'s main photo, or leaves it with none (#24, phaseplan-6.md 2h): whoever
/// may change the vehicle's own photos. Changed on the server only (the human's choice,
/// 2026-11-23), as the vehicle's setup is.
pub async fn set_main_photo(
    context: &AssetsContext<'_>,
    id: AssetId,
    photo: Option<AttachmentId>,
) -> AssetsOutcome {
    either(save_main_photo(context, id, photo).await)
}

async fn save_main_photo(
    context: &AssetsContext<'_>,
    id: AssetId,
    photo: Option<AttachmentId>,
) -> Result<AssetsOutcome, AssetsOutcome> {
    let current = context.allowed(id, AssetAction::ManageAsset).await?;
    if let Some(photo) = photo {
        let found = context
            .database
            .attachment(photo)
            .await
            .map_err(|error| unavailable("photo", &error))?;
        if !found.is_some_and(|attachment| is_main_photo_of(&attachment, id)) {
            return Err(AssetsOutcome::NotFound);
        }
    }
    if current.main_photo != photo {
        let patch = AssetPatch {
            main_photo: Some(Clearable::from_option(photo)),
            ..AssetPatch::default()
        };
        context
            .save(&AssetWriter, Change::Update { id, patch })
            .await?;
    }
    tracing::debug!(target: log_area::APP, user = %context.user.user, asset = %id, chosen = photo.is_some(), "main photo");
    Ok(AssetsOutcome::Done)
}

/// A vehicle's current license plate, as shown ("NC · NCX 4471").
async fn current_plate(database: &Database, id: AssetId) -> Result<Option<String>, AssetsOutcome> {
    let plates = database
        .plates_of(id)
        .await
        .map_err(|error| unavailable("plates", &error))?;
    Ok(domain::plate::current(&plates).map(|(_, plate)| domain::plate::label(plate)))
}

/// Saves the person's custom Garage order (#056): their own, so anyone signed in may.
pub async fn set_order(context: &AssetsContext<'_>, order: Vec<AssetId>) -> AssetsOutcome {
    either(save_order(context, order).await)
}

async fn save_order(
    context: &AssetsContext<'_>,
    mut order: Vec<AssetId>,
) -> Result<AssetsOutcome, AssetsOutcome> {
    order.truncate(MAX_ORDER_LENGTH);
    let id: GarageOrderId = context.user.user.cast();
    let exists = context
        .database
        .garage_order(id)
        .await
        .map_err(|error| unavailable("garage order", &error))?
        .is_some();
    let patch = GarageOrderPatch {
        order: Some(order),
        pinned: None,
    };
    save_garage_order(context, id, exists, patch).await?;
    tracing::debug!(target: log_area::APP, user = %context.user.user, "garage order saved");
    Ok(AssetsOutcome::Done)
}

/// Saves the vehicles the person has pinned in the Garage (#090): their own, so anyone
/// signed in may. Kept with their Garage order; a vehicle listed twice is listed once.
pub async fn set_pins(context: &AssetsContext<'_>, pinned: Vec<AssetId>) -> AssetsOutcome {
    either(save_pins(context, pinned).await)
}

async fn save_pins(
    context: &AssetsContext<'_>,
    pinned: Vec<AssetId>,
) -> Result<AssetsOutcome, AssetsOutcome> {
    let mut unique: Vec<AssetId> = Vec::with_capacity(pinned.len());
    for id in pinned {
        if !unique.contains(&id) {
            unique.push(id);
        }
    }
    unique.truncate(MAX_ORDER_LENGTH);
    let id: GarageOrderId = context.user.user.cast();
    let exists = context
        .database
        .garage_order(id)
        .await
        .map_err(|error| unavailable("garage order", &error))?
        .is_some();
    let patch = GarageOrderPatch {
        order: None,
        pinned: Some(unique),
    };
    save_garage_order(context, id, exists, patch).await?;
    tracing::debug!(target: log_area::APP, user = %context.user.user, "garage pins saved");
    Ok(AssetsOutcome::Done)
}

/// Saves a change to the person's garage order record, making it if it isn't there yet.
async fn save_garage_order(
    context: &AssetsContext<'_>,
    id: GarageOrderId,
    exists: bool,
    patch: GarageOrderPatch,
) -> Result<(), AssetsOutcome> {
    let change = if exists {
        Change::Update { id, patch }
    } else {
        Change::Create { id, values: patch }
    };
    context.save(&GarageOrderWriter, change).await?;
    Ok(())
}

// --- Adding, editing, archiving, deleting ------------------------------------------------

/// Adds a vehicle from `form`, with copies of its profile's meters and custom fields.
pub async fn add(context: &AssetsContext<'_>, form: &AssetForm) -> AssetsOutcome {
    either(add_asset(context, form).await)
}

async fn add_asset(
    context: &AssetsContext<'_>,
    form: &AssetForm,
) -> Result<AssetsOutcome, AssetsOutcome> {
    if !context.may(AdminAction::AddAsset) {
        return Err(AssetsOutcome::NotAllowed);
    }
    let mut asset = form
        .parse_on(latest_today(context).as_deref())
        .map_err(invalid)?;
    // A vehicle type (#090) gives its kind, fields, documents, and template.
    let vehicle_type = match form.vehicle_type {
        Some(type_id) => Some(kept_type(context, type_id).await?),
        None => None,
    };
    if let Some(kept) = &vehicle_type {
        asset.kind = kept.kind.clone();
    }
    let kind_profile = profile(&asset.kind).ok_or_else(|| invalid(Problem::UnknownKind))?;
    if !context.group_exists(asset.group).await? {
        return Err(invalid(Problem::UnknownGroup));
    }
    let id: AssetId = context.new_id()?;
    context
        .save(
            &AssetWriter,
            Change::Create {
                id,
                values: AssetPatch::all(asset),
            },
        )
        .await?;
    let distance = person_preferences(context).await?.distance;
    let english = Translator::english();
    let meters = kind_profile.new_meters(id, distance, english);
    let fields = match &vehicle_type {
        Some(kept) => kept
            .new_fields(id, &meters, english)
            .map_err(|_| invalid(Problem::Type(TypeProblem::BadCatalogue)))?,
        None => kind_profile.new_fields(id, english),
    };
    for meter in meters {
        let meter_id: MeterId = context.new_id()?;
        let values = MeterPatch::all(meter);
        context
            .save(
                &MeterWriter,
                Change::Create {
                    id: meter_id,
                    values,
                },
            )
            .await?;
    }
    for field in fields {
        let field_id: CustomFieldId = context.new_id()?;
        let values = CustomFieldPatch::all(field);
        context
            .save(
                &CustomFieldWriter,
                Change::Create {
                    id: field_id,
                    values,
                },
            )
            .await?;
    }
    let mut left_out = Vec::new();
    if let Some(kept) = &vehicle_type {
        crate::usages::save_default(context, kept.default_usage(id)).await?;
        if let Some(template) = kept.template {
            left_out = crate::templates::copy_onto_new(context, template, id).await?;
        }
    } else {
        crate::usages::make_default(context, id, &kind_profile.id).await?;
    }
    tracing::info!(target: log_area::APP, user = %context.user.user, asset = %id, kind = kind_profile.id.as_str(), typed = vehicle_type.is_some(), "vehicle added");
    Ok(AssetsOutcome::Added { id, left_out })
}

/// Vehicle type `id`, unless it's been removed (#090).
async fn kept_type(
    context: &AssetsContext<'_>,
    id: domain::vehicle_type::VehicleTypeId,
) -> Result<domain::vehicle_type::VehicleType, AssetsOutcome> {
    context
        .database
        .vehicle_type(id)
        .await
        .map_err(|error| unavailable("vehicle type", &error))?
        .ok_or_else(|| invalid(Problem::Type(TypeProblem::UnknownType)))
}

/// The preferences in effect for the person (for a new odometer's unit).
pub(crate) async fn person_preferences(
    context: &AssetsContext<'_>,
) -> Result<Preferences, AssetsOutcome> {
    let mine: PreferencesId = context.user.user.cast();
    let household: PreferencesId = context.database_id.cast();
    let database = context.database;
    let mine = database
        .preference_choices(mine)
        .await
        .map_err(|error| unavailable("preferences", &error))?;
    let household = database
        .preference_choices(household)
        .await
        .map_err(|error| unavailable("preferences", &error))?;
    Ok(Preferences::resolve(&mine, &household))
}

fn invalid(problem: Problem) -> AssetsOutcome {
    AssetsOutcome::Invalid { problem }
}

/// A derived meter's refusal as an answer.
fn derived_refusal(error: domain::calculated::DerivedError) -> AssetsOutcome {
    match error {
        domain::calculated::DerivedError::Meter(error) => invalid(Problem::Meter(error)),
        domain::calculated::DerivedError::Formula(problem) => {
            AssetsOutcome::InvalidFormula { problem }
        }
    }
}

/// "In use": a formula (called `by`) uses the field or meter.
fn in_use(by: &domain::label::Label) -> AssetsOutcome {
    AssetsOutcome::InUse {
        by: by.as_str().to_owned(),
    }
}

impl AssetsContext<'_> {
    /// Vehicle `asset`'s meters and custom fields.
    async fn setup_of(
        &self,
        asset: AssetId,
    ) -> Result<(Vec<(MeterId, Meter)>, Vec<(CustomFieldId, CustomField)>), AssetsOutcome> {
        let meters = self
            .database
            .meters_of(asset)
            .await
            .map_err(|error| unavailable("meters", &error))?;
        let fields = self
            .database
            .custom_fields_of(asset)
            .await
            .map_err(|error| unavailable("custom fields", &error))?;
        Ok((meters, fields))
    }
}

/// Changes a vehicle's details (not its kind or group) to `form`'s, including its lifecycle
/// status (archiving is setting it to retired or disposed).
pub async fn edit(context: &AssetsContext<'_>, id: AssetId, form: &AssetForm) -> AssetsOutcome {
    either(edit_asset(context, id, form).await)
}

async fn edit_asset(
    context: &AssetsContext<'_>,
    id: AssetId,
    form: &AssetForm,
) -> Result<AssetsOutcome, AssetsOutcome> {
    let current = context.allowed(id, AssetAction::ManageAsset).await?;
    // The kind and group can't change here, whatever the form says.
    let wanted = AssetForm {
        kind: current.kind.as_str().to_owned(),
        group: current.group,
        ..form.clone()
    }
    .parse_on(latest_today(context).as_deref())
    .map_err(invalid)?;
    // A new type must be one built on its kind (only its name and icon change, #090).
    if wanted.vehicle_type != current.vehicle_type
        && let Some(type_id) = wanted.vehicle_type
    {
        let kept = kept_type(context, type_id).await?;
        if kept.kind != current.kind {
            return Err(invalid(Problem::Type(TypeProblem::WrongKind)));
        }
    }
    let patch = changes(&current, &wanted);
    if !domain::command::Patch::changed_fields(&patch).is_empty() {
        context
            .save(&AssetWriter, Change::Update { id, patch })
            .await?;
    }
    tracing::debug!(target: log_area::APP, user = %context.user.user, asset = %id, "vehicle edited");
    Ok(AssetsOutcome::Done)
}

/// Today's date where it's latest on Earth (UTC+14), so a vehicle's In service since may be
/// today wherever the household is (#090).
fn latest_today(context: &AssetsContext<'_>) -> Option<String> {
    let zone = TimeZone::parse("Pacific/Kiritimati").ok()?;
    domain::dates::today(context.clock.now(), &zone).ok()
}

/// Only the fields that differ, so a change never overwrites someone else's newer change to
/// a field this person didn't touch (#043).
fn changes(current: &Asset, wanted: &Asset) -> AssetPatch {
    /// `Some(change)` when `wanted` differs from `current`.
    fn differs<T: PartialEq + Clone>(current: &T, wanted: &T) -> Option<T> {
        (current != wanted).then(|| wanted.clone())
    }
    /// The same for an optional field, as a clear-or-set change.
    fn clears<T: PartialEq + Clone>(
        current: Option<&T>,
        wanted: Option<&T>,
    ) -> Option<Clearable<T>> {
        (current != wanted).then(|| Clearable::from_option(wanted.cloned()))
    }
    AssetPatch {
        kind: None,
        name: differs(&current.name, &wanted.name),
        make: clears(current.make.as_ref(), wanted.make.as_ref()),
        model: clears(current.model.as_ref(), wanted.model.as_ref()),
        year: clears(current.year.as_ref(), wanted.year.as_ref()),
        colour: clears(current.colour.as_ref(), wanted.colour.as_ref()),
        description: differs(&current.description, &wanted.description),
        group: None,
        parent: None,
        status: differs(&current.status, &wanted.status),
        identifiers: differs(&current.identifiers, &wanted.identifiers),
        // Chosen in the photo viewer (`set_main_photo`), never by the form.
        main_photo: None,
        in_service: clears(current.in_service.as_ref(), wanted.in_service.as_ref()),
        vehicle_type: clears(current.vehicle_type.as_ref(), wanted.vehicle_type.as_ref()),
    }
}

/// Deletes a vehicle added by mistake (soft delete), if `typed_name` is its name.
pub async fn delete(context: &AssetsContext<'_>, id: AssetId, typed_name: &str) -> AssetsOutcome {
    either(delete_asset(context, id, typed_name).await)
}

async fn delete_asset(
    context: &AssetsContext<'_>,
    id: AssetId,
    typed_name: &str,
) -> Result<AssetsOutcome, AssetsOutcome> {
    if !context.may(AdminAction::AddAsset) {
        return Err(AssetsOutcome::NotAllowed);
    }
    let asset = context.allowed(id, AssetAction::ManageAsset).await?;
    if !confirms_name(typed_name, &asset.name) {
        return Err(invalid(Problem::NameMismatch));
    }
    context
        .save(&AssetWriter, Change::<Asset>::Delete { id })
        .await?;
    tracing::info!(target: log_area::APP, user = %context.user.user, asset = %id, "vehicle deleted");
    Ok(AssetsOutcome::Done)
}

// --- Moving between groups ---------------------------------------------------------------

/// Who gains, loses, or changes access if the vehicle moves to `to`.
pub async fn preview_move(context: &AssetsContext<'_>, id: AssetId, to: GroupId) -> AssetsOutcome {
    either(move_preview(context, id, to).await)
}

async fn move_preview(
    context: &AssetsContext<'_>,
    id: AssetId,
    to: GroupId,
) -> Result<AssetsOutcome, AssetsOutcome> {
    let from = check_move(context, id, to).await?;
    let database = context.database;
    let grants: Vec<_> = database
        .all_grants()
        .await
        .map_err(|error| unavailable("grants", &error))?
        .into_iter()
        .map(|(_, grant)| grant)
        .collect();
    let users = database
        .users()
        .await
        .map_err(|error| unavailable("users", &error))?;
    // Each affected person, with their name for the preview.
    let changes = access_change(&grants, id, from, to)
        .into_iter()
        .map(|change| MoveChange {
            user: change.user,
            display_name: users
                .iter()
                .find(|stored| stored.id == change.user)
                .map(|stored| stored.user.display_name.clone())
                .unwrap_or_default(),
            before: change.before,
            after: change.after,
        })
        .collect();
    Ok(AssetsOutcome::MovePreview { changes })
}

/// Moves a vehicle to group `to`.
pub async fn move_to(context: &AssetsContext<'_>, id: AssetId, to: GroupId) -> AssetsOutcome {
    either(move_asset(context, id, to).await)
}

async fn move_asset(
    context: &AssetsContext<'_>,
    id: AssetId,
    to: GroupId,
) -> Result<AssetsOutcome, AssetsOutcome> {
    let from = check_move(context, id, to).await?;
    if from != to {
        let patch = AssetPatch {
            group: Some(to),
            ..AssetPatch::default()
        };
        context
            .save(&AssetWriter, Change::Update { id, patch })
            .await?;
    }
    tracing::info!(target: log_area::APP, user = %context.user.user, asset = %id, from = %from, to = %to, "vehicle moved");
    Ok(AssetsOutcome::Done)
}

/// Checks a move is allowed and the group exists; returns the vehicle's current group.
async fn check_move(
    context: &AssetsContext<'_>,
    id: AssetId,
    to: GroupId,
) -> Result<GroupId, AssetsOutcome> {
    if !context.may(AdminAction::ManageGroups) {
        return Err(AssetsOutcome::NotAllowed);
    }
    let scope = context.visible(id).await?;
    if !context.group_exists(to).await? {
        return Err(invalid(Problem::UnknownGroup));
    }
    Ok(scope.group)
}

// --- Meters ------------------------------------------------------------------------------

/// Adds a meter to a vehicle.
pub async fn add_meter(
    context: &AssetsContext<'_>,
    asset: AssetId,
    form: &MeterForm,
) -> AssetsOutcome {
    either(add_meter_to(context, asset, form).await)
}

async fn add_meter_to(
    context: &AssetsContext<'_>,
    asset: AssetId,
    form: &MeterForm,
) -> Result<AssetsOutcome, AssetsOutcome> {
    context
        .allowed(asset, AssetAction::ConfigureMaintenance)
        .await?;
    let parsed = form.parse().map_err(invalid)?;
    let (meters, fields) = context.setup_of(asset).await?;
    let meter = Meter {
        key: domain::calculated::new_key(&parsed.name, &fields, &meters),
        formula: form.formula.clone(),
        asset,
        name: parsed.name,
        dimension: parsed.dimension,
        unit: parsed.unit,
        precision: parsed.precision,
        description: parsed.description,
        required_for: parsed.required_for,
        direction: parsed.direction,
        reset_to: parsed.reset_to,
    };
    domain::calculated::check_derived(None, &meter, &meters).map_err(derived_refusal)?;
    let id: MeterId = context.new_id()?;
    context
        .save(
            &MeterWriter,
            Change::Create {
                id,
                values: MeterPatch::all(meter),
            },
        )
        .await?;
    tracing::debug!(target: log_area::APP, asset = %asset, meter = %id, "meter added");
    Ok(AssetsOutcome::Done)
}

/// Changes a meter's settings (not what it measures, nor, once it has a reading, which way it
/// counts).
pub async fn edit_meter(
    context: &AssetsContext<'_>,
    id: MeterId,
    form: &MeterForm,
) -> AssetsOutcome {
    either(edit_meter_settings(context, id, form).await)
}

async fn edit_meter_settings(
    context: &AssetsContext<'_>,
    id: MeterId,
    form: &MeterForm,
) -> Result<AssetsOutcome, AssetsOutcome> {
    let current = existing_meter(context, id).await?;
    // What a meter measures is fixed: its readings depend on it.
    let parsed = MeterForm {
        dimension: current.dimension,
        ..form.clone()
    }
    .parse()
    .map_err(invalid)?;
    let patch = MeterPatch {
        name: (parsed.name != current.name).then_some(parsed.name),
        unit: (parsed.unit != current.unit).then_some(parsed.unit),
        precision: (parsed.precision != current.precision).then_some(parsed.precision),
        description: (parsed.description != current.description)
            .then(|| Clearable::from_option(parsed.description)),
        required_for: (parsed.required_for != current.required_for).then_some(parsed.required_for),
        direction: (parsed.direction != current.direction).then_some(parsed.direction),
        reset_to: (parsed.reset_to != current.reset_to)
            .then(|| Clearable::from_option(parsed.reset_to)),
        ..MeterPatch::default()
    };
    // A derived meter's formula may change; a typed meter stays typed (#087).
    let patch = MeterPatch {
        formula: form
            .formula
            .clone()
            .filter(|formula| current.derived() && current.formula.as_ref() != Some(formula)),
        ..patch
    };
    // Which way it counts is fixed once it has a reading: they'd no longer fit (#080).
    if patch.direction.is_some() && has_readings(context, &current, id).await? {
        return Err(invalid(Problem::Meter(MeterError::DirectionFixed)));
    }
    check_meter_change(context, id, &current, &patch).await?;
    if !domain::command::Patch::changed_fields(&patch).is_empty() {
        context
            .save(&MeterWriter, Change::Update { id, patch })
            .await?;
    }
    Ok(AssetsOutcome::Done)
}

/// Checks a change to meter `id` (now `current`) against the formulas: a derived meter's new
/// settings, and no typed meter a derived one uses made resettable.
async fn check_meter_change(
    context: &AssetsContext<'_>,
    id: MeterId,
    current: &Meter,
    patch: &MeterPatch,
) -> Result<(), AssetsOutcome> {
    let (meters, _) = context.setup_of(current.asset).await?;
    let changed = Meter {
        required_for: patch
            .required_for
            .clone()
            .unwrap_or_else(|| current.required_for.clone()),
        reset_to: patch
            .reset_to
            .map_or(current.reset_to, Clearable::into_option),
        formula: patch.formula.clone().or_else(|| current.formula.clone()),
        ..current.clone()
    };
    domain::calculated::check_derived(Some(id), &changed, &meters).map_err(derived_refusal)?;
    if changed.resettable() && !current.resettable() {
        let derived_user = meters.iter().find(|(_, meter)| {
            meter
                .formula
                .as_ref()
                .is_some_and(|formula| formula.keys().contains(current.key.as_str()))
        });
        if let Some((_, user)) = derived_user {
            return Err(in_use(&user.name));
        }
    }
    Ok(())
}

/// Removes a meter (not one a formula uses).
pub async fn delete_meter(context: &AssetsContext<'_>, id: MeterId) -> AssetsOutcome {
    either(remove_meter(context, id).await)
}

async fn remove_meter(
    context: &AssetsContext<'_>,
    id: MeterId,
) -> Result<AssetsOutcome, AssetsOutcome> {
    let meter = existing_meter(context, id).await?;
    let (meters, fields) = context.setup_of(meter.asset).await?;
    if let Some(by) = domain::calculated::used_by(&meter.key, &fields, &meters) {
        return Err(in_use(by));
    }
    context
        .save(&MeterWriter, Change::<Meter>::Delete { id })
        .await?;
    Ok(AssetsOutcome::Done)
}

/// Whether meter `id` has a reading that counts.
async fn has_readings(
    context: &AssetsContext<'_>,
    meter: &Meter,
    id: MeterId,
) -> Result<bool, AssetsOutcome> {
    let readings = context
        .database
        .readings_of(meter.asset)
        .await
        .map_err(|error| unavailable("readings", &error))?;
    Ok(readings.iter().any(|reading| reading.meter == id))
}

/// A meter, if the person may configure its vehicle now.
async fn existing_meter(context: &AssetsContext<'_>, id: MeterId) -> Result<Meter, AssetsOutcome> {
    let meter = context
        .database
        .meter(id)
        .await
        .map_err(|error| unavailable("meter", &error))?
        .ok_or(AssetsOutcome::NotFound)?;
    context
        .allowed(meter.asset, AssetAction::ConfigureMaintenance)
        .await?;
    Ok(meter)
}

// --- Custom fields -----------------------------------------------------------------------

/// Adds a custom field to a vehicle.
pub async fn add_field(
    context: &AssetsContext<'_>,
    asset: AssetId,
    form: &FieldForm,
) -> AssetsOutcome {
    either(add_field_to(context, asset, form).await)
}

async fn add_field_to(
    context: &AssetsContext<'_>,
    asset: AssetId,
    form: &FieldForm,
) -> Result<AssetsOutcome, AssetsOutcome> {
    context
        .allowed(asset, AssetAction::ConfigureMaintenance)
        .await?;
    let parsed = form.parse().map_err(invalid)?;
    let label = parsed.label;
    let (meters, fields) = context.setup_of(asset).await?;
    // A field's key is never reused, even once it's removed.
    let mut taken = context
        .database
        .field_keys_of(asset)
        .await
        .map_err(|error| unavailable("field keys", &error))?;
    taken.extend(meters.iter().map(|(_, meter)| meter.key.clone()));
    let field = CustomField {
        asset,
        shown_on: parsed.shown_on,
        key: domain::calculated::new_key_among(&label, taken),
        label,
        kind: form.kind.clone(),
        enabled: form.enabled,
        required_for: parsed.required_for,
        range: form.range,
    };
    domain::calculated::check_calculated(&field, &fields, &meters)
        .map_err(|problem| AssetsOutcome::InvalidFormula { problem })?;
    let id: CustomFieldId = context.new_id()?;
    context
        .save(
            &CustomFieldWriter,
            Change::Create {
                id,
                values: CustomFieldPatch::all(field),
            },
        )
        .await?;
    tracing::debug!(target: log_area::APP, asset = %asset, field = %id, "custom field added");
    Ok(AssetsOutcome::Done)
}

/// Adds a field, a set, or the Tires set from the catalogue (#090): copies of its fields, and
/// the set's fields the vehicle already has turned on.
pub async fn add_from_catalogue(
    context: &AssetsContext<'_>,
    asset: AssetId,
    choice: &domain::catalogue::CatalogueChoice,
) -> AssetsOutcome {
    either(add_catalogue_fields(context, asset, choice).await)
}

async fn add_catalogue_fields(
    context: &AssetsContext<'_>,
    asset: AssetId,
    choice: &domain::catalogue::CatalogueChoice,
) -> Result<AssetsOutcome, AssetsOutcome> {
    let vehicle = context
        .allowed(asset, AssetAction::ConfigureMaintenance)
        .await?;
    let (meters, fields) = context.setup_of(asset).await?;
    // A field's key is never reused, even once it's removed.
    let mut taken = context
        .database
        .field_keys_of(asset)
        .await
        .map_err(|error| unavailable("field keys", &error))?;
    taken.extend(meters.iter().map(|(_, meter)| meter.key.clone()));
    let current: Vec<CustomField> = fields.iter().map(|(_, field)| field.clone()).collect();
    let addition = domain::catalogue::fields_to_add(
        choice,
        asset,
        &domain::profile::event_kinds(&vehicle.kind),
        &current,
        &taken,
        Translator::english(),
    )
    .map_err(|error| invalid(Problem::Catalogue(error)))?;
    // Every formula checked against the vehicle's fields as they'll be (the new ones added,
    // the set's turned on), before saving any.
    let mut all = fields.clone();
    for (_, field) in &mut all {
        field.enabled |= addition.turn_on.contains(&field.key);
    }
    for field in &addition.new {
        all.push((context.new_id()?, field.clone()));
    }
    for (_, field) in all.iter().skip(fields.len()) {
        domain::calculated::check_calculated(field, &all, &meters)
            .map_err(|problem| AssetsOutcome::InvalidFormula { problem })?;
    }
    for (id, field) in fields {
        if addition.turn_on.contains(&field.key) {
            let patch = CustomFieldPatch {
                enabled: Some(true),
                ..CustomFieldPatch::default()
            };
            context
                .save(&CustomFieldWriter, Change::Update { id, patch })
                .await?;
        }
    }
    let count = addition.new.len();
    for (id, field) in all.into_iter().skip(current.len()) {
        context
            .save(
                &CustomFieldWriter,
                Change::Create {
                    id,
                    values: CustomFieldPatch::all(field),
                },
            )
            .await?;
    }
    tracing::debug!(target: log_area::APP, asset = %asset, count, "catalogue fields added");
    Ok(AssetsOutcome::Done)
}

/// Changes a custom field's label, kinds of events, on/off, required-for, or range (not what it
/// holds).
pub async fn edit_field(
    context: &AssetsContext<'_>,
    id: CustomFieldId,
    form: &FieldForm,
) -> AssetsOutcome {
    either(edit_field_settings(context, id, form).await)
}

async fn edit_field_settings(
    context: &AssetsContext<'_>,
    id: CustomFieldId,
    form: &FieldForm,
) -> Result<AssetsOutcome, AssetsOutcome> {
    let current = existing_field(context, id).await?;
    // What it holds is fixed: values depend on it. A calculated field's formula and what it
    // shows as may change: it holds no values (#087).
    let kind = match (&current.kind, &form.kind) {
        (FieldKind::Calculated { .. }, FieldKind::Calculated { .. }) => form.kind.clone(),
        _ => current.kind.clone(),
    };
    let checked = FieldForm {
        kind,
        ..form.clone()
    };
    let parsed = checked.parse().map_err(invalid)?;
    let patch = CustomFieldPatch {
        label: (parsed.label != current.label).then_some(parsed.label),
        shown_on: (parsed.shown_on != current.shown_on).then_some(parsed.shown_on),
        enabled: (checked.enabled != current.enabled).then_some(checked.enabled),
        required_for: (parsed.required_for != current.required_for).then_some(parsed.required_for),
        range: (checked.range != current.range).then(|| Clearable::from_option(checked.range)),
        kind: (checked.kind != current.kind).then(|| checked.kind.clone()),
        ..CustomFieldPatch::default()
    };
    check_field_change(context, &current, &checked).await?;
    if !domain::command::Patch::changed_fields(&patch).is_empty() {
        context
            .save(&CustomFieldWriter, Change::Update { id, patch })
            .await?;
    }
    Ok(AssetsOutcome::Done)
}

/// Checks a change to field `current` (to `form`'s settings) against the formulas: a
/// calculated field's formula, and no field a formula uses turned off or moved off a kind.
async fn check_field_change(
    context: &AssetsContext<'_>,
    current: &CustomField,
    form: &FieldForm,
) -> Result<(), AssetsOutcome> {
    let (meters, fields) = context.setup_of(current.asset).await?;
    let changed = CustomField {
        kind: form.kind.clone(),
        enabled: form.enabled,
        shown_on: form.shown_on.clone(),
        ..current.clone()
    };
    let others: Vec<(CustomFieldId, CustomField)> = fields
        .iter()
        .filter(|(_, field)| field.key != current.key)
        .cloned()
        .collect();
    domain::calculated::check_calculated(&changed, &others, &meters)
        .map_err(|problem| AssetsOutcome::InvalidFormula { problem })?;
    let narrower = (current.enabled && !changed.enabled)
        || current
            .shown_on
            .iter()
            .any(|kind| !changed.shown_on.contains(kind));
    if narrower && let Some(by) = domain::calculated::used_by(&current.key, &fields, &meters) {
        return Err(in_use(by));
    }
    Ok(())
}

/// Removes a custom field (not one a formula uses).
pub async fn delete_field(context: &AssetsContext<'_>, id: CustomFieldId) -> AssetsOutcome {
    either(remove_field(context, id).await)
}

async fn remove_field(
    context: &AssetsContext<'_>,
    id: CustomFieldId,
) -> Result<AssetsOutcome, AssetsOutcome> {
    let field = existing_field(context, id).await?;
    let (meters, fields) = context.setup_of(field.asset).await?;
    if let Some(by) = domain::calculated::used_by(&field.key, &fields, &meters) {
        return Err(in_use(by));
    }
    context
        .save(&CustomFieldWriter, Change::<CustomField>::Delete { id })
        .await?;
    Ok(AssetsOutcome::Done)
}

/// A custom field, if the person may configure its vehicle now.
async fn existing_field(
    context: &AssetsContext<'_>,
    id: CustomFieldId,
) -> Result<CustomField, AssetsOutcome> {
    let field = context
        .database
        .custom_field(id)
        .await
        .map_err(|error| unavailable("custom field", &error))?
        .ok_or(AssetsOutcome::NotFound)?;
    context
        .allowed(field.asset, AssetAction::ConfigureMaintenance)
        .await?;
    Ok(field)
}
