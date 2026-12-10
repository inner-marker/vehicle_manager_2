//! Saving a file the app made (a vehicle's file, phaseplan-6.md 6c, #093) where the person says.
//!
//! On a desktop the system's Save dialog asks where (`rfd`); in a browser the file downloads,
//! to wherever the browser puts downloads (a link to a `Blob`, clicked).

/// What came of saving.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    /// Saved (in a browser: handed to its downloads).
    Saved,
    /// The person closed the Save dialog.
    Cancelled,
    /// It couldn't be written (why, for the log).
    Failed(String),
}

/// Saves `bytes`, suggesting `name`, of type `mime`.
pub async fn save(name: &str, mime: &str, bytes: &[u8]) -> Saved {
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    {
        let _ = mime;
        let Some(handle) = rfd::AsyncFileDialog::new()
            .set_file_name(name)
            .save_file()
            .await
        else {
            return Saved::Cancelled;
        };
        match handle.write(bytes).await {
            Ok(()) => Saved::Saved,
            Err(error) => Saved::Failed(error.to_string()),
        }
    }
    #[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
    {
        download(name, mime, bytes).await
    }
}

/// What the download script is sent.
#[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
#[derive(serde::Serialize)]
struct DownloadInput<'a> {
    name: &'a str,
    mime: &'a str,
    data: String,
}

/// Turns the Base64 it's sent into a `Blob` and clicks a download link to it; answers `true`.
#[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
const DOWNLOAD_SCRIPT: &str = r#"
const input = await dioxus.recv();
const text = atob(input.data);
const bytes = new Uint8Array(text.length);
for (let i = 0; i < text.length; i++) { bytes[i] = text.charCodeAt(i); }
const url = URL.createObjectURL(new Blob([bytes], { type: input.mime }));
const link = document.createElement("a");
link.href = url;
link.download = input.name;
document.body.appendChild(link);
link.click();
link.remove();
setTimeout(() => URL.revokeObjectURL(url), 60000);
return true;
"#;

/// The browser's download of `bytes`.
#[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
async fn download(name: &str, mime: &str, bytes: &[u8]) -> Saved {
    let eval = dioxus::prelude::document::eval(DOWNLOAD_SCRIPT);
    let input = DownloadInput {
        name,
        mime,
        data: crate::files::to_base64(bytes),
    };
    if let Err(error) = eval.send(input) {
        return Saved::Failed(error.to_string());
    }
    match eval.join::<bool>().await {
        Ok(true) => Saved::Saved,
        Ok(false) => Saved::Failed("the download didn't start".to_owned()),
        Err(error) => Saved::Failed(error.to_string()),
    }
}
