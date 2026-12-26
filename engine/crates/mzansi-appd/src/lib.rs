//! Mzansi OS per-user Windows application service.
//!
//! `mzansi-appd` owns the per-user SQLite application registry, inspects
//! EXE/MSI installers, runs installers and applications inside the
//! Bubblewrap + per-app-prefix sandbox, discovers what an installer created,
//! and generates XDG desktop shortcuts. It listens on the session bus as
//! `os.mzansi.Apps` (`os.mzansi.Apps1`).
//!
//! No method requires root, nothing is launched outside the sandbox, and a
//! compatibility rating is only shown when the signed compatibility database
//! has an exact installer-hash, host-architecture and runtime match.

#![forbid(unsafe_code)]
#![allow(missing_docs)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::doc_markdown,
    clippy::uninlined_format_args,
    clippy::assigning_clones
)]

pub mod discovery;
pub mod registry;
pub mod runtime;
pub mod service;
pub mod supervisor;
