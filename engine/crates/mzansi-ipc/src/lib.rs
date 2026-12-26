//! Shared IPC helpers for Mzansi OS D-Bus services and clients.
//!
//! The crate centralises the conventions every Mzansi service follows:
//! health payloads, systemd readiness/watchdog notifications, polkit
//! authorization with caller verification, and input validation.

#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::doc_markdown
)]

pub mod health;
pub mod notify;
pub mod polkit;
pub mod validate;

pub use health::{health_map, now_rfc3339, unix_seconds};
pub use notify::sd_notify;
pub use polkit::{Authorizer, system_polkit_authorizer};
pub use validate::{sanitize_log_tail, validate_package_name, validate_search_query};
