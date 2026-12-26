//! Mzansi OS security posture service.
//!
//! Runs on the system bus as `os.mzansi.Security` and serves
//! `os.mzansi.Security1` at `/os/mzansi/Security`.

#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::doc_markdown,
    clippy::too_many_lines
)]

pub mod interface;
pub mod status;

pub use interface::SecurityService;
