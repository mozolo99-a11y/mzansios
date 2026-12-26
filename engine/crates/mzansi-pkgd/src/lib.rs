//! Mzansi OS package and update service.
//!
//! Runs on the system bus as `os.mzansi.Packages` and serves
//! `os.mzansi.Packages1` at `/os/mzansi/Packages`.

#![forbid(unsafe_code)]
#![allow(missing_docs)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::doc_markdown,
    clippy::too_many_lines
)]

pub mod backend;
pub mod model;
pub mod service;

pub use backend::{AptBackend, MockBackend, PackageBackend};
pub use model::{JobAction, JobRecord, JobState, SignalEvent};
pub use service::PackageService;
