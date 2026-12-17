//! Pure domain logic shared by every target: domain types, validation,
//! sync commands and upcasters, and the hybrid logical clock.
//!
//! This crate performs **no I/O** and contains no database code, so it
//! compiles to WebAssembly for the web UI. It never reads the real clock,
//! random numbers, or location directly; callers pass those in.

pub mod access;
pub mod api;
pub mod archive;
pub mod asset;
pub mod asset_form;
pub mod attachment;
pub mod build_info;
pub mod calculated;
pub mod catalogue;
pub mod command;
pub mod csv_utils;
pub mod custom_field;
pub mod custom_role;
pub mod dates;
pub mod device;
pub mod device_signature;
pub mod document;
pub mod due;
pub mod email;
pub mod event;
pub mod event_check;
pub mod event_form;
pub mod formula;
pub mod fuel;
pub mod fuel_import;
pub mod garage;
pub mod group;
pub mod help;
pub mod hlc;
pub mod hlc_utils;
pub mod i18n;
pub mod id;
pub mod identity;
pub mod idle;
pub mod inbox;
pub mod label;
pub mod lifecycle;
pub mod location;
pub mod log_area;
pub mod markdown_utils;
pub mod meter;
pub mod notes;
pub mod operation;
pub mod pin;
pub mod plate;
pub mod preferences;
pub mod profile;
pub mod quantity;
pub mod readiness;
pub mod reference;
pub mod report;
pub mod requirement;
pub mod secret;
pub mod server_address;
pub mod sheet_utils;
pub mod shop;
pub mod spec;
pub mod squawk;
pub mod sync;
pub mod template;
pub mod time;
pub mod time_utils;
pub mod timers;
pub mod usage;
pub mod user;
pub mod vehicle_type;

#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
