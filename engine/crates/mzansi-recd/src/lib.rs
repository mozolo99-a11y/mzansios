//! Mzansi OS recovery service.
//!
//! Runs on the system bus as `os.mzansi.Recovery` and serves
//! `os.mzansi.Recovery1` at `/os/mzansi/Recovery`. Mutating operations are
//! protected by polkit actions. Root snapshots require a Btrfs root with a
//! separately mounted snapshot subvolume; backups use restic with the
//! passphrase supplied only through the child environment; diagnostics are
//! administrator-only. Boot repair and recovery USB creation are deliberately
//! not enabled until they are validated with the M6 recovery environment.

#![forbid(unsafe_code)]
#![allow(missing_docs)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::uninlined_format_args,
    clippy::assigning_clones,
    clippy::struct_excessive_bools
)]

pub mod backend;
pub mod service;

pub use backend::{
    CommandOutput, RealRunner, RecoveryPaths, SystemRunner, root_filesystem_from_mounts,
};
pub use service::RecoveryService;
