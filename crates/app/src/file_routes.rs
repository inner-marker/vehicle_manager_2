//! Uploading and downloading photos and PDFs (milestone 8; decisions #036, #037, #065), and
//! downloading a vehicle's file and uploading one to import (phaseplan-6.md 6c and 6d, #093),
//! and downloading and restoring a household backup (6e), and uploading a spreadsheet of past
//! fuel-ups to import (8d).
//!
//! Plain routes, not server functions: an upload's body is the file itself (up to a 50 MB PDF,
//! so only this route's limit is raised), and a download's answer is the file. Both are under
//! `/api/`, so the auth layer guards them like every server function; the work is in
//! `server::attachments`.

use dioxus::prelude::dioxus_server::axum::Router;
use dioxus::prelude::dioxus_server::axum::body::{Body, to_bytes};
use dioxus::prelude::dioxus_server::axum::extract::{Path, Request};
use dioxus::prelude::dioxus_server::axum::http::{HeaderValue, StatusCode, header};
use dioxus::prelude::dioxus_server::axum::response::{IntoResponse, Response};
use dioxus::prelude::dioxus_server::axum::routing::{get, post};
use domain::api::{
    ARCHIVE_SETUP_UPLOAD_PATH, ARCHIVE_UPLOAD_PATH, AttachmentPart, AttachmentsOutcome,
    DownloadTicket, ExportRequest, FUEL_IMPORT_UPLOAD_PATH, FuelImportOutcome, ImportOutcome,
    SETUP_CODE_HEADER, UPLOAD_PATH, UploadOutcome, UploadPurpose,
};
use domain::asset::AssetId;
use domain::attachment::{AttachmentId, PDF_MAX_BYTES};
use domain::time::Clock;
use server::sessions::SignedIn;

use crate::logging::SystemClock;

/// The most an upload's body may be (the limits layer also enforces it, decision #071).
const UPLOAD_LIMIT: usize = server::limits::UPLOAD_BODY_LIMIT;

/// The upload and download routes, to merge into the server's router (inside the auth layer).
pub fn routes<S>() -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    // The limit is checked when the body is read, against the largest file (a PDF).
    debug_assert!(u64::try_from(UPLOAD_LIMIT).is_ok_and(|limit| limit > PDF_MAX_BYTES));
    Router::new()
        .route(UPLOAD_PATH, post(upload))
        .route("/api/v1/attachments/{id}/{part}", get(download))
        .route("/api/v1/export/vehicle/{id}", get(export_vehicle))
        .route(ARCHIVE_UPLOAD_PATH, post(upload_archive))
        .route(ARCHIVE_SETUP_UPLOAD_PATH, post(upload_backup_at_setup))
        .route(FUEL_IMPORT_UPLOAD_PATH, post(upload_fuel_ups))
        .route("/downloads/backup/{ticket}", get(download_backup))
}

/// An answer as JSON.
fn json(value: &impl serde::Serialize) -> Response {
    match serde_json::to_vec(value) {
        Ok(body) => (
            [(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            )],
            body,
        )
            .into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `POST /api/v1/files/upload?for=…`: stores the body for what the query says. Answers an
/// [`UploadOutcome`] as JSON.
async fn upload(request: Request) -> Response {
    let purpose = request.uri().query().and_then(UploadPurpose::from_query);
    let user = request.extensions().get::<SignedIn>().cloned();
    let (Some(database), Some(store), Some(user)) = (
        server::startup::database(),
        server::startup::file_store(),
        user,
    ) else {
        return json(&UploadOutcome::Unavailable);
    };
    let Some(purpose) = purpose else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Ok(bytes) = to_bytes(request.into_body(), UPLOAD_LIMIT).await else {
        return json(&UploadOutcome::Invalid {
            problem: domain::attachment::AttachmentProblem::PdfTooLarge,
        });
    };
    let files = storage::files::Files::Folder(store.clone());
    let context = server::attachments::UploadContext {
        database,
        files: &files,
        user: &user,
        health: server::health::current(),
        now: SystemClock.now(),
    };
    json(&server::attachments::upload(&context, purpose, bytes.to_vec()).await)
}

/// A file name for `Content-Disposition`, percent-encoded (RFC 5987).
fn encoded_name(name: &str) -> String {
    name.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b".-_~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

/// `GET /api/v1/attachments/<id>/<part>`: the file, if the person may see it.
async fn download(Path((id, part)): Path<(String, String)>, request: Request) -> Response {
    let (Ok(id), Some(part)) = (id.parse::<AttachmentId>(), AttachmentPart::parse(&part)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let user = request.extensions().get::<SignedIn>().cloned();
    let (Some(database), Some(database_id), Some(store), Some(user)) = (
        server::startup::database(),
        server::startup::database_id(),
        server::startup::file_store(),
        user,
    ) else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let context = server::assets::AssetsContext {
        database,
        database_id,
        user: &user,
        health: server::health::current(),
        clock: &SystemClock,
        origin: ::server::origin::Origin::Online,
    };
    match server::attachments::download(&context, store, id, part).await {
        Ok(file) => {
            let disposition = format!(
                "inline; filename*=UTF-8''{}",
                encoded_name(file.name.as_str())
            );
            let mut response = Response::new(Body::from(file.bytes));
            let headers = response.headers_mut();
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(file.mime));
            if let Ok(value) = HeaderValue::from_str(&disposition) {
                headers.insert(header::CONTENT_DISPOSITION, value);
            }
            // Never changes (files are named by their contents), but only for this person.
            headers.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, max-age=86400"),
            );
            headers.insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            response
        }
        Err(AttachmentsOutcome::NotAllowed) => StatusCode::FORBIDDEN.into_response(),
        Err(
            AttachmentsOutcome::NotFound
            | AttachmentsOutcome::Invalid { .. }
            | AttachmentsOutcome::Attachments { .. }
            | AttachmentsOutcome::Saved { .. }
            | AttachmentsOutcome::Done,
        ) => StatusCode::NOT_FOUND.into_response(),
        Err(AttachmentsOutcome::Unavailable) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

/// `GET /api/v1/export/vehicle/<id>?files=…&originals=…&coordinates=…&zone=…`: the vehicle's
/// file (a `.zip`), if the person may export it. How many files weren't on this server is in
/// `X-Files-Left-Out`.
async fn export_vehicle(Path(id): Path<String>, request: Request) -> Response {
    let Ok(asset) = id.parse::<AssetId>() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(export) = request.uri().query().and_then(ExportRequest::from_query) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let user = request.extensions().get::<SignedIn>().cloned();
    let (Some(database), Some(database_id), Some(store), Some(user)) = (
        server::startup::database(),
        server::startup::database_id(),
        server::startup::file_store(),
        user,
    ) else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let context = server::assets::AssetsContext {
        database,
        database_id,
        user: &user,
        health: server::health::current(),
        clock: &SystemClock,
        origin: ::server::origin::Origin::Online,
    };
    let files = storage::files::Files::Folder(store.clone());
    let outcome = server::archive::export_vehicle(
        &context,
        &files,
        asset,
        export.options,
        &export.zone,
        env!("CARGO_PKG_VERSION"),
    )
    .await;
    match outcome {
        server::archive::ExportOutcome::Exported(archive) => {
            let disposition = format!(
                "attachment; filename*=UTF-8''{}",
                encoded_name(&archive.name)
            );
            let mut response = Response::new(Body::from(archive.bytes));
            let headers = response.headers_mut();
            headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/zip"),
            );
            if let Ok(value) = HeaderValue::from_str(&disposition) {
                headers.insert(header::CONTENT_DISPOSITION, value);
            }
            headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            headers.insert(
                domain::api::EXPORT_LEFT_OUT_HEADER,
                HeaderValue::from(archive.left_out),
            );
            response
        }
        server::archive::ExportOutcome::NotFound => StatusCode::NOT_FOUND.into_response(),
        server::archive::ExportOutcome::NotAllowed => StatusCode::FORBIDDEN.into_response(),
        server::archive::ExportOutcome::Unavailable => {
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

/// `POST /api/v1/archive/upload`: a `.zip` to import, its body streamed to the server's
/// imports folder (`server::archive::import`). Answers an [`ImportOutcome`] as JSON.
async fn upload_archive(request: Request) -> Response {
    let user = request.extensions().get::<SignedIn>().cloned();
    let (Some(database), Some(store), Some(user)) = (
        server::startup::database(),
        server::startup::file_store(),
        user,
    ) else {
        return json(&ImportOutcome::Unavailable);
    };
    let context = server::user_admin::AdminContext {
        database,
        admin: &user,
        health: server::health::current(),
        clock: &SystemClock,
    };
    json(&server::archive::import::receive(&context, store, request.into_body()).await)
}

/// `POST /api/v1/fuel-import/upload?asset=<id>`: a spreadsheet of past fuel-ups for the
/// vehicle, its body streamed to the server's imports folder (`server::fuel_import`). Answers a
/// [`FuelImportOutcome`] as JSON.
async fn upload_fuel_ups(request: Request) -> Response {
    let asset = request
        .uri()
        .query()
        .and_then(|query| query.strip_prefix("asset="))
        .and_then(|id| id.parse::<AssetId>().ok());
    let user = request.extensions().get::<SignedIn>().cloned();
    let (Some(database), Some(database_id), Some(store), Some(user)) = (
        server::startup::database(),
        server::startup::database_id(),
        server::startup::file_store(),
        user,
    ) else {
        return json(&FuelImportOutcome::Unavailable);
    };
    let Some(asset) = asset else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let assets = server::assets::AssetsContext {
        database,
        database_id,
        user: &user,
        health: server::health::current(),
        clock: &SystemClock,
        origin: server::origin::Origin::Online,
    };
    let context = server::fuel_import::FuelImportContext {
        assets: &assets,
        store,
        geocoder: server::places::geocoder(),
    };
    json(&server::fuel_import::receive(context, asset, request.into_body()).await)
}

/// `POST /api/v1/archive/setup-upload`: a backup to restore while setting up a fresh server,
/// proved by the setup code in its header (no one is signed in). Wrong codes count against the
/// sign-in limit, as for setup.
async fn upload_backup_at_setup(request: Request) -> Response {
    let (Some(database), Some(store)) =
        (server::startup::database(), server::startup::file_store())
    else {
        return json(&ImportOutcome::Unavailable);
    };
    let code = request
        .headers()
        .get(SETUP_CODE_HEADER)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let forwarded_for = request
        .headers()
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .map(str::to_owned)
        .reduce(|all, next| format!("{all},{next}"));
    let client_key = format!(
        "setup:{}",
        server::client_address::client_from_forwarded(
            forwarded_for.as_deref(),
            server::client_address::proxy_hops(),
        )
    );
    let now = SystemClock.now();
    let limiter = server::startup::login_limiter();
    if limiter.check(&[&client_key], now).is_err() {
        return json(&ImportOutcome::NotAllowed);
    }
    if !server::setup::code_is_valid(&code) {
        limiter.record_failure(&[&client_key], now).await;
        return json(&ImportOutcome::NotAllowed);
    }
    json(
        &server::archive::restore::receive_for_setup(
            database,
            store,
            &SystemClock,
            &code,
            request.into_body(),
        )
        .await,
    )
}

/// `GET /downloads/backup/<ticket>`: the backup the ticket was given for, streamed from its
/// file. Outside `/api/`, so a browser can download it straight to a file; the ticket is the
/// proof (only the household's Admin is given one).
async fn download_backup(Path(ticket): Path<String>) -> Response {
    let Ok(ticket) = DownloadTicket::try_from(ticket) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some((name, path, bytes)) = server::archive::backup::download(&ticket) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut response = Response::new(server::archive::backup::body(path, ticket));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/zip"),
    );
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(bytes));
    if let Ok(value) = HeaderValue::from_str(&format!(
        "attachment; filename*=UTF-8''{}",
        encoded_name(&name)
    )) {
        headers.insert(header::CONTENT_DISPOSITION, value);
    }
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_percent_encoded_for_downloads() {
        assert_eq!(encoded_name("Invoice 2291.pdf"), "Invoice%202291.pdf");
        assert_eq!(encoded_name("café\";.jpg"), "caf%C3%A9%22%3B.jpg");
    }
}
