//! SQLite storage for devices and the server: migrations, row structs,
//! row ↔ domain `TryFrom` conversions, queries, and snapshots; and the desktop's encrypted
//! copy (`local`, with the `sqlcipher` feature).
//!
//! Quantities are whole numbers in the database and in the domain types alike, so **no unit
//! conversion happens here**: that's `domain`'s (`domain::quantity`; decision #098).
//!
//! Native only: the web (WASM) build must never depend on this crate.

pub mod archive_imports;
pub mod assets;
pub mod attachments;
pub mod commands;
pub mod convert;
pub mod custom_roles;
pub mod database;
pub mod devices;
pub mod documents;
pub mod emails;
mod error;
pub mod events;
pub mod file_audit;
pub mod files;
mod integrity;
pub mod jobs;
pub mod local;
pub mod local_files;
pub mod local_snapshots;
pub mod message_marks;
pub mod outbox;
pub mod places;
pub mod preferences;
pub mod rebuild;
pub mod references;
pub mod requirements;
pub mod restore;
pub mod shops;
pub mod sign_in_lockouts;
pub mod snapshot;
pub mod specs;
pub mod squawks;
pub mod sync;
pub mod templates;
pub mod usages;
pub mod users;
pub mod vehicle_types;

pub use database::{Database, NewDatabaseIds, OpenReport};
pub use error::StorageError;
pub use local::{CopyOf, LocalKey, LocalOpenReport};
