//! Server library: the sync engine (apply commands, serve pulls), auth and
//! permission enforcement, integrity checks, nightly snapshots, and admin
//! operations.
//!
//! Used by the NAS server and, later, desktop host mode, so both share the
//! same code. Native only: the web (WASM) build must never depend on this crate.

pub mod admin_pin;
pub mod archive;
pub mod assets;
pub mod attachments;
pub mod auth;
pub mod client_address;
pub mod codes;
pub mod commands;
pub mod custom_roles;
pub mod devices;
pub mod documents;
pub mod due;
pub mod email;
pub mod email_links;
pub mod events;
pub mod formulas;
pub mod fuel;
pub mod fuel_import;
pub mod groups;
pub mod health;
pub mod ids;
pub mod jobs;
pub mod lifecycle;
pub mod limits;
pub mod login_limiter;
pub mod messages;
pub mod origin;
pub mod passwords;
pub mod places;
pub mod preferences;
pub mod rate_limit;
pub mod readiness;
pub mod rebuild;
pub mod recovery;
pub mod references;
pub mod reports;
pub mod schedule;
pub mod sessions;
pub mod setup;
pub mod shops;
pub mod squawks;
pub mod standalone;
pub mod startup;
pub mod sync;
pub mod templates;
pub mod usages;
pub mod user_admin;
pub mod vehicle_types;
