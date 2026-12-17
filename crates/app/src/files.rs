//! Sending photos and PDFs to the server and fetching them back (milestone 8; decisions #036,
//! #037).
//!
//! Uploads and downloads use the server's plain file routes (`domain::api::UPLOAD_PATH` and
//! `domain::api::download_path`), not server functions, so they're sent here with the headers
//! a request carries ([`crate::client::current_headers_for`]): the API version, and on desktop
//! the session token and a signature for this request alone (#073). On the web the session
//! cookie goes with them.
//!
//! A fetched file is shown from a `data:` URL, because an `<img src>` pointing at the server
//! couldn't carry those headers.

use dioxus::prelude::dioxus_fullstack::{get_server_url, reqwest};
use dioxus::prelude::*;
use domain::api::{AttachmentPart, UPLOAD_PATH, UploadOutcome, UploadPurpose, download_path};
use domain::attachment::AttachmentId;
use domain::log_area;

/// The server's address: the desktop app's chosen server, or (on the web) the page's own.
async fn base_url() -> Result<String, String> {
    let set = get_server_url();
    if !set.is_empty() {
        return Ok(set.trim_end_matches('/').to_owned());
    }
    document::eval("return location.origin")
        .join::<String>()
        .await
        .map_err(|error| error.to_string())
}

/// Sends `bytes` for `purpose`; the server's answer.
///
/// # Errors
///
/// What went wrong reaching the server (not a refusal, which is an [`UploadOutcome`]).
pub async fn upload(purpose: UploadPurpose, bytes: Vec<u8>) -> Result<UploadOutcome, String> {
    let path = format!("{UPLOAD_PATH}?{}", purpose.to_query());
    let url = format!("{}{path}", base_url().await?);
    let response = reqwest::Client::new()
        .post(url)
        .headers(crate::client::current_headers_for("POST", &path))
        .body(bytes)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    // The server's size limit (`server::limits`) refuses an oversized body before the upload
    // route sees it; it's the same refusal as the check before sending.
    if response.status() == StatusCode::PAYLOAD_TOO_LARGE {
        return Ok(UploadOutcome::Invalid {
            problem: domain::attachment::AttachmentProblem::PdfTooLarge,
        });
    }
    response
        .json::<UploadOutcome>()
        .await
        .map_err(|error| error.to_string())
}

/// One part of an attachment's file.
///
/// # Errors
///
/// What went wrong, including a refusal (e.g. "403 Forbidden").
pub async fn download(id: AttachmentId, part: AttachmentPart) -> Result<Vec<u8>, String> {
    let path = download_path(id, part);
    let url = format!("{}{path}", base_url().await?);
    let response = reqwest::Client::new()
        .get(url)
        .headers(crate::client::current_headers_for("GET", &path))
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(response.status().to_string());
    }
    response
        .bytes()
        .await
        .map(|bytes| bytes.to_vec())
        .map_err(|error| error.to_string())
}

/// A vehicle's file, made (phaseplan-6.md 6c, #093).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VehicleFile {
    /// Its suggested name (`Test truck 2026-12-10.zip`).
    pub name: String,
    /// The `.zip`.
    pub bytes: Vec<u8>,
    /// How many of its files weren't there to put in.
    pub left_out: usize,
}

/// Why a vehicle's file wasn't made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFailure {
    /// The person may not export it.
    NotAllowed,
    /// The vehicle isn't there.
    NotFound,
    /// The server (or this computer's copy) couldn't do it right now.
    Unavailable,
}

/// Vehicle `asset`'s file, from the server.
///
/// # Errors
///
/// Why it wasn't made; anything wrong reaching the server is [`ExportFailure::Unavailable`].
pub async fn export_vehicle(
    asset: domain::asset::AssetId,
    request: &domain::api::ExportRequest,
) -> Result<VehicleFile, ExportFailure> {
    let path = format!(
        "{}?{}",
        domain::api::export_vehicle_path(asset),
        request.to_query()
    );
    let url = format!(
        "{}{path}",
        base_url().await.map_err(|_| ExportFailure::Unavailable)?
    );
    let response = reqwest::Client::new()
        .get(url)
        .headers(crate::client::current_headers_for("GET", &path))
        .send()
        .await
        .map_err(|error| {
            tracing::warn!(target: log_area::APP, %error, "couldn't fetch a vehicle's file");
            ExportFailure::Unavailable
        })?;
    match response.status() {
        StatusCode::FORBIDDEN => return Err(ExportFailure::NotAllowed),
        StatusCode::NOT_FOUND => return Err(ExportFailure::NotFound),
        status if !status.is_success() => return Err(ExportFailure::Unavailable),
        _ => {}
    }
    let left_out = response
        .headers()
        .get(domain::api::EXPORT_LEFT_OUT_HEADER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let name = response
        .headers()
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok())
        .and_then(disposition_name)
        .unwrap_or_else(|| "Vehicle.zip".to_owned());
    let bytes = response.bytes().await.map_err(|error| {
        tracing::warn!(target: log_area::APP, %error, "couldn't read a vehicle's file");
        ExportFailure::Unavailable
    })?;
    Ok(VehicleFile {
        name,
        bytes: bytes.to_vec(),
        left_out,
    })
}

/// The file name in a `Content-Disposition` of `attachment; filename*=UTF-8''<percent-encoded>`.
fn disposition_name(header: &str) -> Option<String> {
    let encoded = header.split_once("filename*=UTF-8''")?.1;
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut rest = encoded.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let high = char::from(rest.next()?).to_digit(16)?;
            let low = char::from(rest.next()?).to_digit(16)?;
            bytes.push(u8::try_from(high * 16 + low).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes)
        .ok()
        .filter(|name| !name.is_empty())
}

/// Sends a `.zip` to import (phaseplan-6.md 6d); the server's answer: what it holds, or why
/// it can't be imported.
///
/// # Errors
///
/// What went wrong reaching the server.
pub async fn upload_archive(bytes: Vec<u8>) -> Result<domain::api::ImportOutcome, String> {
    let path = domain::api::ARCHIVE_UPLOAD_PATH;
    let url = format!("{}{path}", base_url().await?);
    let response = reqwest::Client::new()
        .post(url)
        .headers(crate::client::current_headers_for("POST", path))
        .body(bytes)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if response.status() == StatusCode::PAYLOAD_TOO_LARGE {
        return Ok(domain::api::ImportOutcome::Refused {
            problem: domain::api::ImportProblem::TooLarge,
        });
    }
    response
        .json::<domain::api::ImportOutcome>()
        .await
        .map_err(|error| error.to_string())
}

/// Sends a spreadsheet of past fuel-ups for vehicle `asset` (phaseplan-6.md 8d); the server's
/// answer: its first sheet's columns, or why it can't be read.
///
/// # Errors
///
/// What went wrong reaching the server.
pub async fn upload_fuel_ups(
    asset: domain::asset::AssetId,
    bytes: Vec<u8>,
) -> Result<domain::api::FuelImportOutcome, String> {
    let path = domain::api::FUEL_IMPORT_UPLOAD_PATH;
    let url = format!("{}{path}?asset={asset}", base_url().await?);
    let response = reqwest::Client::new()
        .post(url)
        .headers(crate::client::current_headers_for("POST", path))
        .body(bytes)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if response.status() == StatusCode::PAYLOAD_TOO_LARGE {
        return Ok(domain::api::FuelImportOutcome::Refused {
            problem: domain::api::FuelImportProblem::TooLarge,
        });
    }
    response
        .json::<domain::api::FuelImportOutcome>()
        .await
        .map_err(|error| error.to_string())
}

/// Sends a household backup to restore (phaseplan-6.md 6e), **streamed from the file** (a
/// backup can be gigabytes): on a desktop, the file chosen in the Open dialog; in a browser,
/// the file in the file input `input_id`. While setting up a fresh server, `setup_code` goes
/// with it (to [`domain::api::ARCHIVE_SETUP_UPLOAD_PATH`]). `None` if no file was chosen.
///
/// # Errors
///
/// What went wrong reaching the server or reading the file.
pub async fn upload_backup(
    input_id: &str,
    setup_code: Option<&str>,
) -> Result<Option<domain::api::ImportOutcome>, String> {
    let path = if setup_code.is_some() {
        domain::api::ARCHIVE_SETUP_UPLOAD_PATH
    } else {
        domain::api::ARCHIVE_UPLOAD_PATH
    };
    let mut headers = crate::client::current_headers_for("POST", path);
    if let Some(code) = setup_code {
        let value = reqwest::header::HeaderValue::from_str(code.trim())
            .map_err(|error| error.to_string())?;
        headers.insert(domain::api::SETUP_CODE_HEADER, value);
    }
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    {
        let _ = input_id;
        let Some(handle) = rfd::AsyncFileDialog::new()
            .add_filter("Backup", &["zip"])
            .pick_file()
            .await
        else {
            return Ok(None);
        };
        let file = tokio::fs::File::open(handle.path())
            .await
            .map_err(|error| error.to_string())?;
        let url = format!("{}{path}", base_url().await?);
        let response = reqwest::Client::new()
            .post(url)
            .headers(headers)
            .body(file)
            .send()
            .await
            .map_err(|error| error.to_string())?;
        if response.status() == StatusCode::PAYLOAD_TOO_LARGE {
            return Ok(Some(domain::api::ImportOutcome::Refused {
                problem: domain::api::ImportProblem::TooLarge,
            }));
        }
        response
            .json::<domain::api::ImportOutcome>()
            .await
            .map(Some)
            .map_err(|error| error.to_string())
    }
    #[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
    {
        let headers: Vec<(String, String)> = headers
            .iter()
            .filter_map(|(name, value)| {
                Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned()))
            })
            .collect();
        let eval = document::eval(UPLOAD_FILE_SCRIPT);
        eval.send(UploadFileInput {
            input: input_id,
            path,
            headers,
        })
        .map_err(|error| error.to_string())?;
        let answer: Option<(u16, String)> = eval.join().await.map_err(|error| error.to_string())?;
        let Some((status, body)) = answer else {
            return Ok(None);
        };
        if status == StatusCode::PAYLOAD_TOO_LARGE.as_u16() {
            return Ok(Some(domain::api::ImportOutcome::Refused {
                problem: domain::api::ImportProblem::TooLarge,
            }));
        }
        serde_json::from_str(&body)
            .map(Some)
            .map_err(|error| error.to_string())
    }
}

/// What the upload script is sent.
#[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
#[derive(serde::Serialize)]
struct UploadFileInput<'a> {
    input: &'a str,
    path: &'a str,
    headers: Vec<(String, String)>,
}

/// Sends the file chosen in the input as the request's body (the browser streams it from the
/// disk); answers `[status, body]`, or `null` with no file chosen.
#[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
const UPLOAD_FILE_SCRIPT: &str = r#"
const input = await dioxus.recv();
const element = document.getElementById(input.input);
const file = element && element.files && element.files[0];
if (!file) { return null; }
const headers = new Headers();
for (const [name, value] of input.headers) { headers.append(name, value); }
headers.set("content-type", "application/zip");
const response = await fetch(input.path, { method: "POST", headers, body: file, credentials: "same-origin" });
return [response.status, await response.text()];
"#;

/// Downloads the backup `ticket` is for to a file the person chooses in the Save dialog,
/// written as it arrives (phaseplan-6.md 6e; on a desktop: a browser downloads it itself from
/// the link). `false` if they closed the dialog.
///
/// # Errors
///
/// What went wrong reaching the server or writing the file.
#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
pub async fn download_backup(
    ticket: &domain::api::DownloadTicket,
    name: &str,
) -> Result<bool, String> {
    let Some(handle) = rfd::AsyncFileDialog::new()
        .set_file_name(name)
        .save_file()
        .await
    else {
        return Ok(false);
    };
    download_backup_to(ticket, handle.path()).await?;
    Ok(true)
}

/// Downloads the backup `ticket` is for to `path`, written as it arrives (moving to a server
/// keeps it in the data folder while it's sent on; phaseplan-6.md 7f).
///
/// # Errors
///
/// What went wrong reaching the server or writing the file.
#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
pub async fn download_backup_to(
    ticket: &domain::api::DownloadTicket,
    path: &std::path::Path,
) -> Result<(), String> {
    use std::io::Write;

    let url = format!(
        "{}{}",
        base_url().await?,
        domain::api::backup_download_path(ticket)
    );
    let mut response = reqwest::Client::new()
        .get(url)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(response.status().to_string());
    }
    let mut file = std::fs::File::create(path).map_err(|error| error.to_string())?;
    while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
        file.write_all(&chunk).map_err(|error| error.to_string())?;
    }
    file.sync_all().map_err(|error| error.to_string())?;
    Ok(())
}

/// One part of an attachment's file, for showing: on a desktop, from this computer if it has
/// it (phaseplan-3.md 6c), otherwise from the server (and then kept); offline, only what's here.
///
/// # Errors
///
/// What went wrong, including a refusal, or "not on this computer" offline.
pub async fn fetch(id: AttachmentId, part: AttachmentPart) -> Result<Vec<u8>, String> {
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    {
        if let Some(bytes) = crate::copy_files::local(id, part).await {
            return Ok(bytes);
        }
        if crate::local_copy::is_offline() {
            return Err(NOT_HERE.to_owned());
        }
    }
    let bytes = download(id, part).await?;
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    crate::copy_files::keep(id, part, &bytes).await;
    Ok(bytes)
}

/// [`fetch`]'s answer offline for a file this computer doesn't have.
pub const NOT_HERE: &str = "not on this computer (offline)";

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `bytes` in standard Base64 (with padding).
#[must_use]
pub fn to_base64(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let [a, b, c] = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let sextets = [
            a >> 2,
            ((a & 0b11) << 4) | (b >> 4),
            ((b & 0x0F) << 2) | (c >> 6),
            c & 0x3F,
        ];
        for (index, sextet) in sextets.iter().enumerate() {
            if index <= chunk.len() {
                text.push(char::from(ALPHABET[usize::from(*sextet)]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

/// The bytes of standard Base64 text (padding optional), if it is that.
#[must_use]
pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let mut buffer = 0_u32;
    let mut bits = 0;
    for character in text.bytes().filter(|byte| *byte != b'=') {
        let value = ALPHABET.iter().position(|letter| *letter == character)?;
        buffer = (buffer << 6) | u32::try_from(value).ok()?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push(u8::try_from((buffer >> bits) & 0xFF).ok()?);
        }
    }
    Some(bytes)
}

/// A `data:` URL for showing `bytes` of type `mime`.
#[must_use]
pub fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", to_base64(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_downloads_file_name_is_read_back_from_its_header() {
        assert_eq!(
            disposition_name("attachment; filename*=UTF-8''Test%20truck%202026-12-10.zip"),
            Some("Test truck 2026-12-10.zip".to_owned())
        );
        assert_eq!(
            disposition_name("attachment; filename*=UTF-8''caf%C3%A9.zip"),
            Some("café.zip".to_owned())
        );
        assert_eq!(disposition_name("attachment; filename*=UTF-8''bad%2"), None);
        assert_eq!(disposition_name("attachment"), None);
    }

    #[test]
    fn base64_round_trips_and_matches_the_standard() {
        assert_eq!(to_base64(b""), "");
        assert_eq!(to_base64(b"f"), "Zg==");
        assert_eq!(to_base64(b"fo"), "Zm8=");
        assert_eq!(to_base64(b"foo"), "Zm9v");
        assert_eq!(to_base64(&[0xFF, 0xD8, 0xFF, 0xE0]), "/9j/4A==");
        for length in 0..40_u8 {
            let bytes: Vec<u8> = (0..length).map(|n| n.wrapping_mul(37)).collect();
            assert_eq!(from_base64(&to_base64(&bytes)), Some(bytes));
        }
        assert_eq!(from_base64("not base64!"), None);
        assert_eq!(
            data_url("image/jpeg", b"foo"),
            "data:image/jpeg;base64,Zm9v"
        );
    }
}
