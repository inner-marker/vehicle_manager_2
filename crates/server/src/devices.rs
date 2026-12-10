//! Devices someone is signed in on (phaseplan-3.md 2e, decision #073): Settings → Devices for your
//! own, and the household Admin's view of anyone's (Users, in Admin mode).
//!
//! Signing a device out ends its sessions and stamps it (`storage::devices`); a desktop's key
//! then stops working, so it must sign in (pair) again. Your own list never offers to sign out
//! the device you're using (that's the account menu's Sign out).

use domain::api::{DeviceView, DevicesOutcome};
use domain::device::DeviceName;
use domain::id::DeviceId;
use domain::log_area;
use domain::time::UnixMillis;
use domain::user::UserId;
use storage::Database;
use storage::devices::StoredDevice;

use crate::sessions::SignedIn;
use crate::user_admin::AdminContext;

/// Logs a failure and turns it into [`DevicesOutcome::Unavailable`].
fn unavailable(what: &str, error: &dyn std::fmt::Display) -> DevicesOutcome {
    tracing::error!(target: log_area::AUTH, %error, what, "devices: failed");
    DevicesOutcome::Unavailable
}

fn view(device: &StoredDevice, this_device: DeviceId) -> DeviceView {
    DeviceView {
        id: device.id,
        kind: device.kind,
        name: device.name.clone(),
        paired: device.public_key.is_some(),
        added_at: device.added_at,
        last_seen: device.last_seen,
        this_device: device.id == this_device,
    }
}

/// `user`'s signed-in devices, as seen from `this_device`.
async fn list(
    database: &Database,
    user: UserId,
    this_device: DeviceId,
    now: UnixMillis,
) -> DevicesOutcome {
    match database.signed_in_devices_of(user, now).await {
        Ok(devices) => DevicesOutcome::Devices {
            devices: devices
                .iter()
                .map(|device| view(device, this_device))
                .collect(),
        },
        Err(error) => unavailable("list", &error),
    }
}

/// The device `id`, if it's `user`'s and signed in at `now`.
async fn signed_in_device_of(
    database: &Database,
    user: UserId,
    id: DeviceId,
    now: UnixMillis,
) -> Result<Option<StoredDevice>, storage::StorageError> {
    Ok(database
        .signed_in_devices_of(user, now)
        .await?
        .into_iter()
        .find(|device| device.id == id))
}

/// Your own signed-in devices, this one marked.
pub async fn my_devices(
    database: &Database,
    signed_in: &SignedIn,
    now: UnixMillis,
) -> DevicesOutcome {
    list(database, signed_in.user, signed_in.device, now).await
}

/// Renames one of your own devices.
pub async fn rename(
    database: &Database,
    signed_in: &SignedIn,
    id: DeviceId,
    name: &str,
    now: UnixMillis,
) -> DevicesOutcome {
    let name = match DeviceName::parse(name) {
        Ok(name) => name,
        Err(reason) => return DevicesOutcome::InvalidName { reason },
    };
    match signed_in_device_of(database, signed_in.user, id, now).await {
        Ok(Some(_)) => {}
        Ok(None) => return DevicesOutcome::NotFound,
        Err(error) => return unavailable("rename", &error),
    }
    match database.rename_device(id, &name).await {
        Ok(()) => {
            tracing::info!(target: log_area::AUTH, user = %signed_in.user, device = %id, "device renamed");
            DevicesOutcome::Done
        }
        Err(error) => unavailable("rename", &error),
    }
}

/// Signs out one of your own devices (not the one you're using).
pub async fn sign_out(
    database: &Database,
    signed_in: &SignedIn,
    id: DeviceId,
    now: UnixMillis,
) -> DevicesOutcome {
    if id == signed_in.device {
        return DevicesOutcome::NotAllowed;
    }
    match signed_in_device_of(database, signed_in.user, id, now).await {
        Ok(Some(_)) => {}
        Ok(None) => return DevicesOutcome::NotFound,
        Err(error) => return unavailable("sign out", &error),
    }
    match database.sign_out_device(id, now).await {
        Ok(ended) => {
            tracing::info!(target: log_area::AUTH, user = %signed_in.user, device = %id, sessions_ended = ended, "device signed out");
            DevicesOutcome::Done
        }
        Err(error) => unavailable("sign out", &error),
    }
}

/// Signs out every one of your devices except the one you're using.
pub async fn sign_out_others(
    database: &Database,
    signed_in: &SignedIn,
    now: UnixMillis,
) -> DevicesOutcome {
    let devices = match database.signed_in_devices_of(signed_in.user, now).await {
        Ok(devices) => devices,
        Err(error) => return unavailable("sign out others", &error),
    };
    let mut count = 0_u32;
    for device in devices
        .iter()
        .filter(|device| device.id != signed_in.device)
    {
        if let Err(error) = database.sign_out_device(device.id, now).await {
            return unavailable("sign out others", &error);
        }
        count += 1;
    }
    tracing::info!(target: log_area::AUTH, user = %signed_in.user, devices = count, "signed out everywhere else");
    DevicesOutcome::Done
}

/// Another person's signed-in devices: the household Admin, in Admin mode.
pub async fn devices_of(context: &AdminContext<'_>, user: UserId) -> DevicesOutcome {
    if !context.allowed() {
        return DevicesOutcome::NotAllowed;
    }
    list(
        context.database,
        user,
        context.admin.device,
        context.clock.now(),
    )
    .await
}

/// Signs out one of a person's devices, or (`id` `None`) all of them: the household Admin, in
/// Admin mode. The device the Admin is using is never among them (their account menu's Sign
/// out does that), so "all" of their own leaves it signed in.
pub async fn admin_sign_out(
    context: &AdminContext<'_>,
    user: UserId,
    id: Option<DeviceId>,
) -> DevicesOutcome {
    if !context.allowed() {
        return DevicesOutcome::NotAllowed;
    }
    let now = context.clock.now();
    let devices = match context.database.signed_in_devices_of(user, now).await {
        Ok(devices) => devices,
        Err(error) => return unavailable("admin sign out", &error),
    };
    let chosen: Vec<&StoredDevice> = devices
        .iter()
        .filter(|device| device.id != context.admin.device)
        .filter(|device| id.is_none_or(|id| device.id == id))
        .collect();
    if id.is_some() && chosen.is_empty() {
        return DevicesOutcome::NotFound;
    }
    for device in &chosen {
        if let Err(error) = context.database.sign_out_device(device.id, now).await {
            return unavailable("admin sign out", &error);
        }
    }
    tracing::info!(target: log_area::AUTH, admin = %context.admin.user, %user, devices = chosen.len(), "an Admin signed out devices");
    DevicesOutcome::Done
}

/// Records that this desktop was just unlocked after `count` wrong PINs or passwords, the last
/// at `last_at` (phaseplan-3.md 3d, #074). A count over the limit can't be real (the desktop would
/// have signed out), so it's capped; a time in the future becomes now.
pub async fn report_failed_unlocks(
    database: &Database,
    signed_in: &SignedIn,
    count: u32,
    last_at: UnixMillis,
    now: UnixMillis,
) -> DevicesOutcome {
    if count == 0 {
        return DevicesOutcome::Done;
    }
    let count = count.min(domain::pin::ALL_TRIES);
    let at = last_at.min(now);
    match database
        .record_failed_unlocks(signed_in.device, count, at)
        .await
    {
        Ok(()) => {
            tracing::warn!(target: log_area::AUTH, user = %signed_in.user, device = %signed_in.device, count, "a desktop was unlocked after wrong tries");
            DevicesOutcome::Done
        }
        Err(error) => unavailable("report failed unlocks", &error),
    }
}

/// A message for each desktop's latest failed-unlock report, for the household Admin (the
/// inbox shows them in Admin mode only).
///
/// # Errors
///
/// [`storage::StorageError`] if the database fails.
pub async fn failed_unlock_messages(
    database: &Database,
) -> Result<Vec<domain::inbox::Message>, storage::StorageError> {
    let mut messages = Vec::new();
    for report in database.failed_unlock_reports().await? {
        let person = database
            .user(report.device.user)
            .await?
            .map(|stored| stored.user.display_name)
            .unwrap_or_default();
        let name = report
            .device
            .name
            .as_ref()
            .map(|name| name.as_str().to_owned())
            .unwrap_or_default();
        messages.push(domain::inbox::failed_unlocks_message(
            report.device.id,
            &name,
            &person,
            report.count,
            report.at,
        ));
    }
    Ok(messages)
}

/// A message for each desktop whose clock was found far ahead while it sent changes, for the
/// household Admin (phaseplan-3.md 5c, #076); it goes once that desktop's changes are accepted.
///
/// # Errors
///
/// [`storage::StorageError`] if the database fails.
pub async fn clock_ahead_messages(
    database: &Database,
) -> Result<Vec<domain::inbox::Message>, storage::StorageError> {
    let mut messages = Vec::new();
    for flagged in database.devices_with_clock_ahead().await? {
        let person = database
            .user(flagged.user)
            .await?
            .map(|stored| stored.user.display_name)
            .unwrap_or_default();
        let name = database
            .device(flagged.device)
            .await?
            .and_then(|device| device.name)
            .map(|name| name.as_str().to_owned())
            .unwrap_or_default();
        messages.push(domain::inbox::clock_ahead_message(
            flagged.device,
            &name,
            &person,
            flagged.ahead_millis,
            flagged.at,
        ));
    }
    Ok(messages)
}
