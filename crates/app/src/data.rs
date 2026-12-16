//! One data layer for screens' reads (phaseplan-3.md 4d, decision #075).
//!
//! Each function here has the same name and answer as the server function in `crate::api`
//! that it stands in for. **On the web** it is that server function. **On a desktop** with a
//! complete copy of its server's records (`crate::local_copy`), it runs the server crate's own
//! read code against the copy, as the signed-in person in their current mode, so the same
//! access checks apply (#069); online, the copy catches up first, so a change just made on the
//! server shows. Without a complete copy (the first download hasn't finished, or the server's
//! schema version differs), the desktop asks the server as before.
//!
//! **Writes** (phaseplan-3.md 5d, decision #076): the changes Driver mode allows (events, squawks,
//! the person's preferences, saved places, and Garage order) are made the same way. On a
//! desktop with a complete copy, each becomes an operation: added to the outbox, applied to
//! the copy with the server's own write code (so a mistake shows in the form at once, offline
//! too), then sent; online the form waits for the server's answer, offline it waits in the
//! outbox. Everything else, and the web, asks the server.
//!
//! **Messages** (#083) ask the server first, so its own (a failed snapshot, an unhealthy
//! server) show; a desktop that can't reach it works out the inbox from its copy instead, so
//! what's due still shows offline. Marking a message (read, dismissed, snoozed) needs the
//! server: there's no operation for it yet.
//!
//! Users, Devices, place lookup, and files stay with the server for now.

use dioxus::prelude::*;
use domain::api::{
    AssetsOutcome, AttachmentsOutcome, DocumentsOutcome, DueOutcome, EventsOutcome, FleetOutcome,
    InboxOutcome, MarkMessage, PlacesOutcome, PreferencesOutcome, ReferencesOutcome,
    ScheduleOutcome, SquawkInput, SquawksOutcome,
};
use domain::asset::AssetId;
use domain::attachment::AttachmentOwner;
use domain::dates::CalendarDate;
use domain::event::EventId;
use domain::event::EventInput;
use domain::location::{SavedPlaceForm, SavedPlaceId};
use domain::preferences::PreferencesPatch;
use domain::reference::ReferenceDocumentId;
use domain::squawk::SquawkId;

use crate::api;

/// Reading the copy on a desktop.
#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
mod local {
    use ::server::assets::AssetsContext;
    use ::server::health::Health;
    use ::server::origin::Origin;
    use ::server::places::PlacesContext;
    use ::server::preferences::PreferencesContext;
    use ::server::sessions::SignedIn;
    use domain::api::{
        AssetsOutcome, EventsOutcome, PlacesOutcome, PreferencesOutcome, SquawksOutcome,
    };
    use domain::event::{EventId, EventInput, EventPatch};
    use domain::hlc::Hlc;
    use domain::id::DatabaseId;
    use domain::location::{SavedPlaceForm, SavedPlaceId, SavedPlacePatch};
    use domain::log_area;
    use domain::operation::{OperationChange, Refusal};
    use domain::squawk::{SquawkId, SquawkPatch};
    use domain::time::Clock;
    use storage::Database;

    use crate::local_copy::Sent;
    use crate::logging::SystemClock;

    /// A server function's answer, as a save on the copy needs to read it.
    pub(super) trait Answer: Sized {
        /// Whether it saved.
        fn saved(&self) -> bool;
        /// The answer the server refused with, if it's this kind.
        fn refused(refusal: Refusal) -> Option<Self>;
        /// "Unavailable".
        fn unavailable() -> Self;
    }

    impl Answer for EventsOutcome {
        fn saved(&self) -> bool {
            matches!(self, Self::Saved { .. } | Self::Done)
        }
        fn refused(refusal: Refusal) -> Option<Self> {
            match refusal {
                Refusal::Events(answer) => Some(answer),
                Refusal::Squawks(_)
                | Refusal::Places(_)
                | Refusal::Preferences(_)
                | Refusal::Assets(_)
                | Refusal::Attachments(_) => None,
            }
        }
        fn unavailable() -> Self {
            Self::Unavailable
        }
    }

    impl Answer for SquawksOutcome {
        fn saved(&self) -> bool {
            matches!(self, Self::Saved { .. } | Self::Done)
        }
        fn refused(refusal: Refusal) -> Option<Self> {
            match refusal {
                Refusal::Squawks(answer) => Some(answer),
                Refusal::Events(_)
                | Refusal::Places(_)
                | Refusal::Preferences(_)
                | Refusal::Assets(_)
                | Refusal::Attachments(_) => None,
            }
        }
        fn unavailable() -> Self {
            Self::Unavailable
        }
    }

    impl Answer for PlacesOutcome {
        fn saved(&self) -> bool {
            matches!(self, Self::Added { .. } | Self::Done)
        }
        fn refused(refusal: Refusal) -> Option<Self> {
            match refusal {
                Refusal::Places(answer) => Some(answer),
                Refusal::Events(_)
                | Refusal::Squawks(_)
                | Refusal::Preferences(_)
                | Refusal::Assets(_)
                | Refusal::Attachments(_) => None,
            }
        }
        fn unavailable() -> Self {
            Self::Unavailable
        }
    }

    impl Answer for PreferencesOutcome {
        fn saved(&self) -> bool {
            matches!(self, Self::Preferences { .. })
        }
        fn refused(refusal: Refusal) -> Option<Self> {
            match refusal {
                Refusal::Preferences(answer) => Some(answer),
                Refusal::Events(_)
                | Refusal::Squawks(_)
                | Refusal::Places(_)
                | Refusal::Assets(_)
                | Refusal::Attachments(_) => None,
            }
        }
        fn unavailable() -> Self {
            Self::Unavailable
        }
    }

    impl Answer for domain::api::AttachmentsOutcome {
        fn saved(&self) -> bool {
            matches!(self, Self::Saved { .. } | Self::Done)
        }
        fn refused(refusal: Refusal) -> Option<Self> {
            match refusal {
                Refusal::Attachments(answer) => Some(answer),
                Refusal::Events(_)
                | Refusal::Squawks(_)
                | Refusal::Places(_)
                | Refusal::Preferences(_)
                | Refusal::Assets(_) => None,
            }
        }
        fn unavailable() -> Self {
            Self::Unavailable
        }
    }

    impl Answer for AssetsOutcome {
        fn saved(&self) -> bool {
            matches!(self, Self::Done | Self::Added { .. })
        }
        fn refused(refusal: Refusal) -> Option<Self> {
            match refusal {
                Refusal::Assets(answer) => Some(answer),
                Refusal::Events(_)
                | Refusal::Squawks(_)
                | Refusal::Places(_)
                | Refusal::Preferences(_)
                | Refusal::Attachments(_) => None,
            }
        }
        fn unavailable() -> Self {
            Self::Unavailable
        }
    }

    /// The copy and who is reading it.
    pub(super) struct Reader {
        database: Database,
        database_id: DatabaseId,
        user: SignedIn,
        /// This computer's files (6c), if they're open.
        files: Option<storage::local_files::LocalFiles>,
    }

    impl Reader {
        /// The copy, caught up, and the signed-in person as the copy knows them (their grants
        /// from it, their mode from the session); `None` to ask the server instead.
        pub(super) async fn new() -> Option<Self> {
            let session = crate::local_copy::session()?;
            let (database, state) = crate::local_copy::for_reading().await?;
            let user = match database.user_by_username(&session.username).await {
                Ok(Some(user)) => user,
                Ok(None) => return None,
                Err(error) => {
                    tracing::warn!(target: log_area::SYNC, %error, "reading the copy: can't find the person");
                    return None;
                }
            };
            let grants = database
                .grants_for(user.id)
                .await
                .ok()?
                .into_iter()
                .map(|(_, grant)| grant)
                .collect();
            Some(Self {
                files: crate::copy_files::current(),
                database,
                database_id: state.database_id,
                user: SignedIn {
                    // Not a session on the server: reads never use these two.
                    token_hash: [0; 32],
                    device: state.database_id.cast(),
                    user: user.id,
                    username: session.username,
                    display_name: session.display_name,
                    must_change_password: session.must_change_password,
                    grants,
                    mode: session.mode,
                },
            })
        }

        /// Reading the household's roles (changing them needs the server).
        pub(super) fn admin(&self) -> ::server::user_admin::AdminContext<'_> {
            ::server::user_admin::AdminContext {
                database: &self.database,
                admin: &self.user,
                health: Health::Healthy,
                clock: &SystemClock,
            }
        }

        pub(super) fn assets(&self) -> AssetsContext<'_> {
            self.assets_from(Origin::Online)
        }

        pub(super) fn preferences(&self) -> PreferencesContext<'_> {
            self.preferences_from(Origin::Online)
        }

        pub(super) fn places(&self) -> PlacesContext<'_> {
            self.places_from(Origin::Online)
        }

        /// The message center on the copy: what's due, forgotten jobs, and overdue returns
        /// (the server's own messages need the server).
        pub(super) fn messages(&self) -> ::server::messages::MessagesContext<'_> {
            ::server::messages::MessagesContext {
                database: &self.database,
                database_id: self.database_id,
                user: &self.user,
                health: Health::Healthy,
                problem: None,
                clock: &SystemClock,
                timers: domain::timers::Timers::NORMAL,
            }
        }

        /// For a change from `origin` (an operation, applied to the copy).
        pub(super) fn assets_from<'a>(&'a self, origin: Origin<'a>) -> AssetsContext<'a> {
            AssetsContext {
                database: &self.database,
                database_id: self.database_id,
                user: &self.user,
                // The copy is always "healthy": the server checks its own health when the
                // change reaches it.
                health: Health::Healthy,
                clock: &SystemClock,
                origin,
            }
        }

        pub(super) fn preferences_from<'a>(&'a self, origin: Origin<'a>) -> PreferencesContext<'a> {
            PreferencesContext {
                database: &self.database,
                database_id: self.database_id,
                user: &self.user,
                health: Health::Healthy,
                clock: &SystemClock,
                origin,
            }
        }

        pub(super) fn places_from<'a>(&'a self, origin: Origin<'a>) -> PlacesContext<'a> {
            PlacesContext {
                database: &self.database,
                user: &self.user,
                health: Health::Healthy,
                clock: &SystemClock,
                origin,
                // A saved place's list and changes need no place data.
                geocoder: None,
            }
        }

        /// Saves `change` on the desktop (5d): into the outbox, then onto the copy with the
        /// server's own code (`apply`, which also says the time of the last command it wrote);
        /// out of the outbox again if the copy refuses it. Then it's sent: online the answer is
        /// the server's (a refusal shows in the form), offline it waits.
        pub(super) async fn save<T: Answer>(
            &self,
            change: OperationChange,
            apply: impl AsyncFnOnce(Origin<'_>) -> (T, Option<Hlc>),
        ) -> T {
            let Some(operation) = self.queue(change).await else {
                return T::unavailable();
            };
            // Boxed: a server function's future is large.
            let (answer, last) = Box::pin(apply(Origin::pushed(&operation))).await;
            if !answer.saved() {
                self.unqueue(operation.id).await;
                return answer;
            }
            self.move_clock(last).await;
            // A refused change opened again (Messages, 2A) and now saved anew: the old one goes.
            if let Some(reopened) = crate::ui::outbox::settle_reopened(&operation.change)
                && let Err(error) = self.database.remove_from_outbox(reopened).await
            {
                tracing::warn!(target: log_area::SYNC, %error, "couldn't take a reopened change out of the outbox");
            }
            tracing::debug!(target: log_area::SYNC, operation = %operation.id, "saved on this computer");
            match crate::local_copy::send_now(&self.database, operation.id).await {
                Sent::Applied | Sent::Waiting => answer,
                Sent::Refused(refusal) => T::refused(refusal).unwrap_or_else(T::unavailable),
            }
        }

        /// A new operation for `change`, added to the outbox; `None` (logged) if it can't be.
        async fn queue(&self, change: OperationChange) -> Option<domain::operation::Operation> {
            let operation = crate::local_copy::new_operation(&self.database, change)
                .await
                .inspect_err(|error| {
                    tracing::error!(target: log_area::SYNC, %error, "couldn't make a change");
                })
                .ok()?;
            self.database
                .add_to_outbox(&operation, SystemClock.now())
                .await
                .inspect_err(|error| {
                    tracing::error!(target: log_area::SYNC, %error, "couldn't add a change to the outbox");
                })
                .ok()?;
            Some(operation)
        }

        /// Takes a change the copy refused out of the outbox.
        async fn unqueue(&self, id: domain::operation::OperationId) {
            if let Err(error) = self.database.remove_from_outbox(id).await {
                tracing::error!(target: log_area::SYNC, %error, "couldn't take a refused change out of the outbox");
            }
        }

        /// Moves the desktop's clock past the last command a change wrote.
        async fn move_clock(&self, last: Option<Hlc>) {
            if let Some(last) = last
                && let Err(error) = self.database.advance_device_hlc(last).await
            {
                tracing::warn!(target: log_area::SYNC, %error, "couldn't move the desktop's clock");
            }
        }

        /// This computer's files as the server code reads them, if they're open.
        pub(super) fn files_here(&self) -> Option<storage::files::Files> {
            self.files.clone().map(storage::files::Files::Local)
        }

        /// Uploads `bytes` for `purpose` on this computer (6d): the server's own processing,
        /// its files kept as uploads waiting, and the bytes as picked kept to send later.
        /// `None` without this computer's files (then the server is asked).
        pub(super) async fn upload(
            &self,
            purpose: domain::api::UploadPurpose,
            bytes: Vec<u8>,
        ) -> Option<domain::api::UploadOutcome> {
            let files = self.files.clone()?;
            let here = storage::files::Files::Local(files.clone());
            let now = SystemClock.now();
            let context = ::server::attachments::UploadContext {
                database: &self.database,
                files: &here,
                user: &self.user,
                health: Health::Healthy,
                now,
            };
            let outcome = Box::pin(::server::attachments::upload(
                &context,
                purpose,
                bytes.clone(),
            ))
            .await;
            if let domain::api::UploadOutcome::Uploaded { uploaded } = &outcome
                && let Err(error) = files.add_upload(&purpose, &bytes, uploaded, now).await
            {
                tracing::error!(target: log_area::SYNC, %error, "couldn't keep an upload to send");
                return Some(domain::api::UploadOutcome::Unavailable);
            }
            Some(outcome)
        }

        /// What an event's edit changes, against the copy's event (nothing if it's not there:
        /// the edit then says "not found").
        pub(super) async fn event_changes(&self, id: EventId, input: EventInput) -> EventPatch {
            match self.database.event(id).await {
                Ok(Some(current)) => input.changes_from(&current),
                Ok(None) | Err(_) => EventPatch::default(),
            }
        }

        /// What a squawk's edit changes, against the copy's squawk.
        pub(super) async fn squawk_changes(
            &self,
            id: SquawkId,
            input: domain::api::SquawkInput,
        ) -> SquawkPatch {
            match self.database.squawk(id).await {
                Ok(Some(current)) => input.changes_from(&current),
                Ok(None) | Err(_) => SquawkPatch::default(),
            }
        }

        /// What a saved place's edit changes, against the copy's place; the form's problem if
        /// it doesn't read.
        pub(super) async fn place_changes(
            &self,
            id: SavedPlaceId,
            form: &SavedPlaceForm,
        ) -> Result<SavedPlacePatch, PlacesOutcome> {
            let wanted = form
                .parse(self.user.user)
                .map_err(|problem| PlacesOutcome::Invalid { problem })?;
            Ok(match self.database.saved_place(id).await {
                Ok(Some(current)) => current.changes_to(wanted),
                Ok(None) | Err(_) => SavedPlacePatch::default(),
            })
        }
    }
}

/// Answers from the copy on a desktop that has one (`$read` with a `local::Reader` named
/// `$reader`), otherwise from the server (`$server`).
macro_rules! read {
    ($reader:ident => $read:expr, $server:expr) => {{
        #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
        if let Some($reader) = local::Reader::new().await {
            return Ok($read);
        }
        $server.await
    }};
}

/// Saves on the desktop's copy and outbox when it has a complete copy (`$change` applied with
/// `$apply`, a server function given the context `$context` from a `local::Reader` named
/// `$reader`), otherwise asks the server (`$server`).
macro_rules! write {
    ($reader:ident, $change:expr, $context:ident => $make:ident, $apply:expr, $server:expr) => {{
        #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
        // Boxed: catching the copy up first makes a large future.
        if let Some($reader) = Box::pin(local::Reader::new()).await {
            let change = $change;
            return Ok($reader
                .save(change, async |origin| {
                    let $context = $reader.$make(origin);
                    let answer = $apply.await;
                    (answer, $context.origin.last_command_hlc().ok().flatten())
                })
                .await);
        }
        $server.await
    }};
}

/// Logs an event (`api::add_event`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn add_event(input: EventInput) -> ServerFnResult<EventsOutcome> {
    write!(
        reader,
        domain::operation::OperationChange::AddEvent { input: input.clone() },
        context => assets_from,
        ::server::events::add(&context, input.clone()),
        api::add_event(input)
    )
}

/// Changes a draft (`api::edit_event`): on the desktop, only the fields the person changed.
///
/// # Errors
///
/// As the server function.
pub(crate) async fn edit_event(id: EventId, input: EventInput) -> ServerFnResult<EventsOutcome> {
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    if let Some(reader) = Box::pin(local::Reader::new()).await {
        let changes = reader.event_changes(id, input.clone()).await;
        let change = domain::operation::OperationChange::EditEvent {
            id,
            changes: changes.clone(),
        };
        return Ok(reader
            .save(change, async |origin| {
                let context = reader.assets_from(origin);
                let answer = ::server::events::edit_changes(&context, id, changes).await;
                (answer, context.origin.last_command_hlc().ok().flatten())
            })
            .await);
    }
    api::edit_event(id, input).await
}

/// **Finalize now** (`api::finalize_event`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn finalize_event(id: EventId) -> ServerFnResult<EventsOutcome> {
    write!(
        reader,
        domain::operation::OperationChange::FinalizeEvent { id },
        context => assets_from,
        ::server::events::finalize_now(&context, id),
        api::finalize_event(id)
    )
}

/// **Finish** (`api::finish_event`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn finish_event(id: EventId) -> ServerFnResult<EventsOutcome> {
    write!(
        reader,
        domain::operation::OperationChange::FinishEvent { id },
        context => assets_from,
        ::server::events::finish(&context, id),
        api::finish_event(id)
    )
}

/// Deletes a draft (`api::delete_event`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn delete_event(id: EventId) -> ServerFnResult<EventsOutcome> {
    write!(
        reader,
        domain::operation::OperationChange::DeleteEvent { id },
        context => assets_from,
        ::server::events::delete(&context, id),
        api::delete_event(id)
    )
}

/// Corrects a finalized event (`api::correct_event`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn correct_event(
    original: EventId,
    input: EventInput,
    reason: String,
) -> ServerFnResult<EventsOutcome> {
    write!(
        reader,
        domain::operation::OperationChange::CorrectEvent {
            original,
            input: input.clone(),
            reason: reason.clone(),
        },
        context => assets_from,
        ::server::events::correct(&context, original, input.clone(), &reason),
        api::correct_event(original, input, reason)
    )
}

/// Opens a squawk (`api::open_squawk`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn open_squawk(input: SquawkInput) -> ServerFnResult<SquawksOutcome> {
    write!(
        reader,
        domain::operation::OperationChange::OpenSquawk { input: input.clone() },
        context => assets_from,
        ::server::squawks::open(&context, input.clone()),
        api::open_squawk(input)
    )
}

/// Changes a squawk (`api::edit_squawk`): on the desktop, only the fields the person changed.
///
/// # Errors
///
/// As the server function.
pub(crate) async fn edit_squawk(
    id: SquawkId,
    input: SquawkInput,
) -> ServerFnResult<SquawksOutcome> {
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    if let Some(reader) = Box::pin(local::Reader::new()).await {
        let changes = reader.squawk_changes(id, input.clone()).await;
        let change = domain::operation::OperationChange::EditSquawk {
            id,
            changes: changes.clone(),
        };
        return Ok(reader
            .save(change, async |origin| {
                let context = reader.assets_from(origin);
                let answer = ::server::squawks::edit_changes(&context, id, changes).await;
                (answer, context.origin.last_command_hlc().ok().flatten())
            })
            .await);
    }
    api::edit_squawk(id, input).await
}

/// Removes a squawk (`api::delete_squawk`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn delete_squawk(id: SquawkId) -> ServerFnResult<SquawksOutcome> {
    write!(
        reader,
        domain::operation::OperationChange::DeleteSquawk { id },
        context => assets_from,
        ::server::squawks::delete(&context, id),
        api::delete_squawk(id)
    )
}

/// Changes the person's own preferences (`api::set_my_preferences`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn set_my_preferences(
    patch: PreferencesPatch,
) -> ServerFnResult<PreferencesOutcome> {
    write!(
        reader,
        domain::operation::OperationChange::SetMyPreferences { patch },
        context => preferences_from,
        ::server::preferences::set_mine(&context, patch),
        api::set_my_preferences(patch)
    )
}

/// Adds a saved place (`api::add_place`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn add_place(form: SavedPlaceForm) -> ServerFnResult<PlacesOutcome> {
    write!(
        reader,
        domain::operation::OperationChange::AddPlace { form: form.clone() },
        context => places_from,
        ::server::places::add(&context, &form),
        api::add_place(form)
    )
}

/// Changes a saved place (`api::edit_place`): on the desktop, only the fields the person
/// changed.
///
/// # Errors
///
/// As the server function.
pub(crate) async fn edit_place(
    id: SavedPlaceId,
    form: SavedPlaceForm,
) -> ServerFnResult<PlacesOutcome> {
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    if let Some(reader) = Box::pin(local::Reader::new()).await {
        let changes = match reader.place_changes(id, &form).await {
            Ok(changes) => changes,
            Err(problem) => return Ok(problem),
        };
        let change = domain::operation::OperationChange::EditPlace {
            id,
            changes: changes.clone(),
        };
        return Ok(reader
            .save(change, async |origin| {
                let context = reader.places_from(origin);
                let answer = ::server::places::edit_changes(&context, id, changes).await;
                (answer, context.origin.last_command_hlc().ok().flatten())
            })
            .await);
    }
    api::edit_place(id, form).await
}

/// Removes a saved place (`api::delete_place`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn delete_place(id: SavedPlaceId) -> ServerFnResult<PlacesOutcome> {
    write!(
        reader,
        domain::operation::OperationChange::DeletePlace { id },
        context => places_from,
        ::server::places::delete(&context, id),
        api::delete_place(id)
    )
}

/// Saves the person's Garage order (`api::set_garage_order`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn set_garage_order(order: Vec<AssetId>) -> ServerFnResult<AssetsOutcome> {
    write!(
        reader,
        domain::operation::OperationChange::SetGarageOrder { order: order.clone() },
        context => assets_from,
        ::server::assets::set_order(&context, order.clone()),
        api::set_garage_order(order)
    )
}

/// Saves the vehicles the person has pinned in the Garage (`api::set_garage_pins`; #090).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn set_garage_pins(pinned: Vec<AssetId>) -> ServerFnResult<AssetsOutcome> {
    write!(
        reader,
        domain::operation::OperationChange::SetGaragePins { pinned: pinned.clone() },
        context => assets_from,
        ::server::assets::set_pins(&context, pinned.clone()),
        api::set_garage_pins(pinned)
    )
}

/// Uploads a photo, PDF, original, or metadata for `purpose` (`files::upload`): on a desktop
/// with a complete copy, processed here by the server's own code and sent later (6d).
///
/// # Errors
///
/// What went wrong reaching the server (online only).
pub(crate) async fn upload(
    purpose: domain::api::UploadPurpose,
    bytes: Vec<u8>,
) -> Result<domain::api::UploadOutcome, String> {
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    if let Some(reader) = Box::pin(local::Reader::new()).await
        && let Some(outcome) = reader.upload(purpose, bytes.clone()).await
    {
        return Ok(outcome);
    }
    crate::files::upload(purpose, bytes).await
}

/// Adds a photo or document from files already uploaded (`api::add_attachment`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn add_attachment(
    input: domain::api::AttachmentInput,
) -> ServerFnResult<AttachmentsOutcome> {
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    if let Some(reader) = Box::pin(local::Reader::new()).await
        && let Some(files) = reader.files_here()
    {
        let change = domain::operation::OperationChange::AddAttachment {
            input: input.clone(),
        };
        return Ok(reader
            .save(change, async |origin| {
                let context = reader.assets_from(origin);
                let answer = ::server::attachments::add(&context, &files, input).await;
                (answer, context.origin.last_command_hlc().ok().flatten())
            })
            .await);
    }
    api::add_attachment(input).await
}

/// Moves a photo or document to another task of its event (`api::move_attachment`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn move_attachment(
    id: domain::attachment::AttachmentId,
    task: Option<u16>,
) -> ServerFnResult<AttachmentsOutcome> {
    write!(
        reader,
        domain::operation::OperationChange::MoveAttachment { id, task },
        context => assets_from,
        ::server::attachments::move_to(&context, id, task),
        api::move_attachment(id, task)
    )
}

/// Removes a photo or document (`api::remove_attachment`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn remove_attachment(
    id: domain::attachment::AttachmentId,
) -> ServerFnResult<AttachmentsOutcome> {
    write!(
        reader,
        domain::operation::OperationChange::RemoveAttachment { id },
        context => assets_from,
        ::server::attachments::remove(&context, id),
        api::remove_attachment(id)
    )
}

/// The person's preferences (`api::get_preferences`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn get_preferences() -> ServerFnResult<PreferencesOutcome> {
    read!(reader => ::server::preferences::view(&reader.preferences()).await, api::get_preferences())
}

/// The person's saved places (`api::get_places`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn get_places() -> ServerFnResult<PlacesOutcome> {
    read!(reader => ::server::places::list(&reader.places()).await, api::get_places())
}

/// The Garage (`api::get_garage`), with each vehicle's due step in the device's zone.
///
/// # Errors
///
/// As the server function.
pub(crate) async fn get_garage() -> ServerFnResult<AssetsOutcome> {
    let zone = crate::ui::device_zone().await;
    read!(reader => ::server::assets::garage(&reader.assets(), &zone).await, api::get_garage(zone.clone()))
}

/// Vehicle `asset`'s file (phaseplan-6.md 6c, #093), named with the device's date: from the
/// server, or on a desktop that can't reach it, made from its copy and the files it has here.
///
/// # Errors
///
/// Why it wasn't made.
pub(crate) async fn export_vehicle(
    asset: AssetId,
    options: domain::archive::ExportOptions,
) -> Result<crate::files::VehicleFile, crate::files::ExportFailure> {
    let zone = crate::ui::device_zone().await;
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    if crate::local_copy::is_offline()
        && let Some(reader) = Box::pin(local::Reader::new()).await
    {
        use crate::files::{ExportFailure, VehicleFile};
        use ::server::archive::ExportOutcome;
        let Some(files) = reader.files_here() else {
            return Err(ExportFailure::Unavailable);
        };
        return match ::server::archive::export_vehicle(
            &reader.assets(),
            &files,
            asset,
            options,
            &zone,
            env!("CARGO_PKG_VERSION"),
        )
        .await
        {
            ExportOutcome::Exported(archive) => Ok(VehicleFile {
                name: archive.name,
                bytes: archive.bytes,
                left_out: archive.left_out,
            }),
            ExportOutcome::NotFound => Err(ExportFailure::NotFound),
            ExportOutcome::NotAllowed => Err(ExportFailure::NotAllowed),
            ExportOutcome::Unavailable => Err(ExportFailure::Unavailable),
        };
    }
    let request = domain::api::ExportRequest { options, zone };
    crate::files::export_vehicle(asset, &request).await
}

/// Sends a vehicle file to import (phaseplan-6.md 6d): the server's only (the import writes
/// there).
///
/// # Errors
///
/// What went wrong reaching the server.
pub(crate) async fn upload_archive(bytes: Vec<u8>) -> Result<domain::api::ImportOutcome, String> {
    crate::files::upload_archive(bytes).await
}

/// Imports an uploaded vehicle file (`api::import_vehicle`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn import_vehicle(
    upload: domain::api::UploadToken,
    choices: domain::archive::import::ImportChoices,
) -> ServerFnResult<domain::api::ImportOutcome> {
    api::import_vehicle(upload, choices).await
}

/// Sends a spreadsheet of past fuel-ups for vehicle `asset` (`files::upload_fuel_ups`).
///
/// # Errors
///
/// What went wrong reaching the server.
pub(crate) async fn upload_fuel_ups(
    asset: AssetId,
    bytes: Vec<u8>,
) -> Result<domain::api::FuelImportOutcome, String> {
    crate::files::upload_fuel_ups(asset, bytes).await
}

/// Reads another sheet of an uploaded workbook (`api::read_fuel_import`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn read_fuel_import(
    upload: domain::api::UploadToken,
    asset: AssetId,
    sheet: usize,
) -> ServerFnResult<domain::api::FuelImportOutcome> {
    api::read_fuel_import(upload, asset, sheet).await
}

/// What importing an uploaded file of fuel-ups would do (`api::check_fuel_import`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn check_fuel_import(
    upload: domain::api::UploadToken,
    settings: domain::api::FuelImportSettings,
) -> ServerFnResult<domain::api::FuelImportOutcome> {
    api::check_fuel_import(upload, settings).await
}

/// Imports an uploaded file's ready fuel-ups (`api::import_fuel_ups`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn import_fuel_ups(
    upload: domain::api::UploadToken,
    settings: domain::api::FuelImportSettings,
) -> ServerFnResult<domain::api::FuelImportOutcome> {
    api::import_fuel_ups(upload, settings).await
}

/// Sends a backup to restore, streamed from the file (`files::upload_backup`); `None` if no
/// file was chosen.
///
/// # Errors
///
/// What went wrong reaching the server or reading the file.
pub(crate) async fn upload_backup(
    input_id: &str,
    setup_code: Option<&str>,
) -> Result<Option<domain::api::ImportOutcome>, String> {
    crate::files::upload_backup(input_id, setup_code).await
}

/// Where making a backup stands (`api::backup_status`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn backup_status() -> ServerFnResult<domain::api::BackupOutcome> {
    api::backup_status().await
}

/// Starts making a backup (`api::start_backup`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn start_backup(
    originals: bool,
    zone: domain::location::TimeZone,
) -> ServerFnResult<domain::api::BackupOutcome> {
    api::start_backup(originals, zone).await
}

/// Starts making the backup of now before a restore (`api::prepare_restore`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn prepare_restore(
    upload: domain::api::UploadToken,
    zone: domain::location::TimeZone,
) -> ServerFnResult<domain::api::BackupOutcome> {
    api::prepare_restore(upload, zone).await
}

/// Replaces everything with an uploaded backup (`api::replace_with_backup`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn replace_with_backup(
    upload: domain::api::UploadToken,
    first: String,
    second: String,
) -> ServerFnResult<domain::api::RestoreOutcome> {
    api::replace_with_backup(upload, first, second).await
}

/// Restores an uploaded backup onto a fresh server (`api::restore_at_setup`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn restore_at_setup(
    code: domain::secret::Secret,
    upload: domain::api::UploadToken,
) -> ServerFnResult<domain::api::RestoreOutcome> {
    api::restore_at_setup(code, upload).await
}

/// How a restore is going (`api::restore_status`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn restore_status(
    upload: domain::api::UploadToken,
) -> ServerFnResult<domain::api::RestoreOutcome> {
    api::restore_status(upload).await
}

/// Cancels an uploaded vehicle file (`api::cancel_import`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn cancel_import(
    upload: domain::api::UploadToken,
) -> ServerFnResult<domain::api::ImportOutcome> {
    api::cancel_import(upload).await
}

/// What comes due on one vehicle (`api::vehicle_due`), in the device's zone.
///
/// # Errors
///
/// As the server function.
pub(crate) async fn vehicle_due(asset: AssetId) -> ServerFnResult<DueOutcome> {
    let zone = crate::ui::device_zone().await;
    read!(reader => ::server::due::list(&reader.assets(), asset, &zone).await, api::vehicle_due(asset, zone.clone()))
}

/// The person's messages (`api::get_messages`), in the device's zone: the server's answer, or
/// on a desktop that can't reach it, its copy's (#083).
///
/// # Errors
///
/// As the server function, when there's no copy to fall back on.
pub(crate) async fn get_messages() -> ServerFnResult<InboxOutcome> {
    let zone = crate::ui::device_zone().await;
    let answer = api::get_messages(zone.clone()).await;
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    if answer.is_err()
        && let Some(reader) = local::Reader::new().await
    {
        return Ok(::server::messages::view(&reader.messages(), &zone).await);
    }
    answer
}

/// Marks a message (`api::mark_message`), in the device's zone. Always the server's: there's
/// no operation for marks yet.
///
/// # Errors
///
/// As the server function.
pub(crate) async fn mark_message(key: String, action: MarkMessage) -> ServerFnResult<InboxOutcome> {
    api::mark_message(key, action, crate::ui::device_zone().await).await
}

/// Due & squawks (`api::fleet_due`), in the device's zone (#083).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn fleet_due() -> ServerFnResult<FleetOutcome> {
    let zone = crate::ui::device_zone().await;
    read!(reader => ::server::due::fleet(&reader.assets(), &zone).await, api::fleet_due(zone.clone()))
}

/// A vehicle's fuel economy (`api::vehicle_fuel`, #085), from the copy on a desktop that has
/// one, offline too.
///
/// # Errors
///
/// As the server function.
pub(crate) async fn vehicle_fuel(asset: AssetId) -> ServerFnResult<domain::api::FuelOutcome> {
    read!(reader => ::server::fuel::summary(&reader.assets(), asset).await, api::vehicle_fuel(asset))
}

/// Household costs in `year` (`api::household_costs`, #092; this year if `None`), in the
/// device's zone, from the copy on a desktop that has one, offline too.
///
/// # Errors
///
/// As the server function.
pub(crate) async fn household_costs(
    year: Option<i32>,
) -> ServerFnResult<domain::api::ReportOutcome> {
    let zone = crate::ui::device_zone().await;
    read!(reader => ::server::reports::household_costs(&reader.assets(), year, &zone).await, api::household_costs(year, zone.clone()))
}

/// A vehicle's readiness for each of its usages (`api::vehicle_readiness`, #086), in the
/// device's zone, from the copy on a desktop that has one, offline too.
///
/// # Errors
///
/// As the server function.
pub(crate) async fn vehicle_readiness(
    asset: AssetId,
) -> ServerFnResult<domain::api::ReadinessOutcome> {
    let zone = crate::ui::device_zone().await;
    read!(reader => ::server::readiness::view(&reader.assets(), asset, &zone).await, api::vehicle_readiness(asset, zone.clone()))
}

/// The Templates screen (`api::list_templates`, #084): read from the copy on a desktop that
/// has one, offline too. Saving and applying a template need the server.
///
/// # Errors
///
/// As the server function.
pub(crate) async fn list_templates() -> ServerFnResult<domain::api::TemplatesOutcome> {
    read!(reader => ::server::templates::list(&reader.assets()).await, api::list_templates())
}

/// Manage → Vehicle types (`api::list_vehicle_types`, phaseplan-6.md 3e): read from the copy on a
/// desktop that has one, offline too, so adding a vehicle offers them. Changing them needs the
/// server.
///
/// # Errors
///
/// As the server function.
pub(crate) async fn list_vehicle_types() -> ServerFnResult<domain::api::TypesOutcome> {
    read!(reader => ::server::vehicle_types::list(&reader.assets()).await, api::list_vehicle_types())
}

/// Manage → Roles (`api::list_custom_roles`, phaseplan-6.md 4d): read from the copy on a desktop
/// that has one, offline too, as everyone's permissions are checked there. Changing them needs
/// the server.
///
/// # Errors
///
/// As the server function.
pub(crate) async fn list_custom_roles() -> ServerFnResult<domain::api::RolesOutcome> {
    read!(reader => ::server::custom_roles::list(&reader.admin()).await, api::list_custom_roles())
}

/// Settings → Labor rates (`api::list_shops`, phaseplan-6.md 2f): read from the copy on a desktop
/// that has one, offline too, so a job logged offline is priced from the rates. Changing them
/// needs the server.
///
/// # Errors
///
/// As the server function.
pub(crate) async fn list_shops() -> ServerFnResult<domain::api::ShopsOutcome> {
    read!(reader => ::server::shops::list(&reader.assets()).await, api::list_shops())
}

/// One vehicle's page (`api::vehicle_page`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn vehicle_page(id: AssetId) -> ServerFnResult<AssetsOutcome> {
    read!(reader => ::server::assets::view(&reader.assets(), id).await, api::vehicle_page(id))
}

/// A vehicle's events (`api::vehicle_events`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn vehicle_events(asset: AssetId) -> ServerFnResult<EventsOutcome> {
    read!(reader => ::server::events::list(&reader.assets(), asset).await, api::vehicle_events(asset))
}

/// One event (`api::event_view`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn event_view(id: EventId) -> ServerFnResult<EventsOutcome> {
    read!(reader => ::server::events::view(&reader.assets(), id).await, api::event_view(id))
}

/// What the log form needs (`api::event_log_context`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn event_log_context(asset: AssetId) -> ServerFnResult<EventsOutcome> {
    read!(reader => ::server::events::log_context(&reader.assets(), asset).await, api::event_log_context(asset))
}

/// A vehicle's squawks (`api::vehicle_squawks`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn vehicle_squawks(asset: AssetId) -> ServerFnResult<SquawksOutcome> {
    read!(reader => ::server::squawks::list(&reader.assets(), asset).await, api::vehicle_squawks(asset))
}

/// One squawk (`api::squawk_view`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn squawk_view(id: SquawkId) -> ServerFnResult<SquawksOutcome> {
    read!(reader => ::server::squawks::view(&reader.assets(), id).await, api::squawk_view(id))
}

/// A record's photos and documents, as a list (`api::attachments`; the files themselves come
/// from the server until milestone 6).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn attachments(
    asset: AssetId,
    owner: AttachmentOwner,
) -> ServerFnResult<AttachmentsOutcome> {
    read!(reader => ::server::attachments::list(&reader.assets(), asset, owner).await, api::attachments(asset, owner))
}

/// A vehicle's documents and plates (`api::documents`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn documents(
    asset: AssetId,
    today: CalendarDate,
) -> ServerFnResult<DocumentsOutcome> {
    read!(reader => ::server::documents::list(&reader.assets(), asset, &today).await, api::documents(asset, today))
}

/// The reference documents (`api::references`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn references() -> ServerFnResult<ReferencesOutcome> {
    read!(reader => ::server::references::list(&reader.assets()).await, api::references())
}

/// One reference document (`api::reference`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn reference(id: ReferenceDocumentId) -> ServerFnResult<ReferencesOutcome> {
    read!(reader => ::server::references::view(&reader.assets(), id).await, api::reference(id))
}

/// A vehicle's maintenance schedule (`api::vehicle_schedule`).
///
/// # Errors
///
/// As the server function.
pub(crate) async fn vehicle_schedule(asset: AssetId) -> ServerFnResult<ScheduleOutcome> {
    let zone = crate::ui::device_zone().await;
    read!(reader => ::server::schedule::view(&reader.assets(), asset, &zone).await, api::vehicle_schedule(asset, zone.clone()))
}
