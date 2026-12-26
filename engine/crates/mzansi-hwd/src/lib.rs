//! Mzansi OS hardware inventory service.
//!
//! Runs on the system bus as `os.mzansi.Hardware` and serves the
//! `os.mzansi.Hardware1` interface at `/os/mzansi/Hardware`.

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
pub mod inventory;

pub use interface::HardwareService;
