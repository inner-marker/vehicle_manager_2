//! The app library: everything behind the entry point in `main.rs`.
//!
//! UI components never touch the database and never contain business rules;
//! those live in `domain`, `storage`, and `server`. Keeping this a library makes
//! its modules unit-testable and lets later code use them before the UI does.

pub mod api;
pub mod build_info;
pub mod client;
#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
pub mod copy_files;
pub mod data;
#[cfg(not(target_arch = "wasm32"))]
pub mod data_folder;
#[cfg(not(target_arch = "wasm32"))]
pub mod device_credential;
#[cfg(feature = "server")]
pub mod file_routes;
pub mod files;
#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
pub mod local_copy;
pub mod logging;
#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
pub mod moving;
#[cfg(not(target_arch = "wasm32"))]
pub mod network_route;
pub mod pairing;
#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
pub mod protect;
pub mod save_file;
#[cfg(not(target_arch = "wasm32"))]
pub mod sealed;
#[cfg(not(target_arch = "wasm32"))]
pub mod settings;
#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
pub mod standalone;
pub mod ui;
#[cfg(not(target_arch = "wasm32"))]
pub mod window_placement;
