//! Core domain types shared by Mzansi OS components.
//!
//! This crate deliberately contains no D-Bus, filesystem or process logic. It is
//! the dependency-light foundation that services and clients can share.

#![forbid(unsafe_code)]

use std::fmt;

/// Product name used in diagnostics and user-facing metadata.
pub const PROJECT_NAME: &str = "Mzansi OS";

/// Version of the core crate compiled into a component.
pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The Mzansi system services described in the architecture plan.
///
/// Only the naming contract lives here. Service implementations arrive in their
/// own milestones; listing a service does not imply that it is implemented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Service {
    /// Per-user Windows application lifecycle service (session bus).
    Apps,
    /// Hardware inventory service (system bus).
    Hardware,
    /// Package, repository and update service (system bus).
    Packages,
    /// Security posture and policy service (system bus).
    Security,
    /// Recovery, snapshot and backup service (system bus).
    Recovery,
}

impl Service {
    /// Every service, in a stable order suitable for diagnostics.
    pub const ALL: [Self; 5] = [
        Self::Apps,
        Self::Hardware,
        Self::Packages,
        Self::Security,
        Self::Recovery,
    ];

    /// Well-known D-Bus bus name owned by the service.
    #[must_use]
    pub const fn bus_name(self) -> &'static str {
        match self {
            Self::Apps => "os.mzansi.Apps",
            Self::Hardware => "os.mzansi.Hardware",
            Self::Packages => "os.mzansi.Packages",
            Self::Security => "os.mzansi.Security",
            Self::Recovery => "os.mzansi.Recovery",
        }
    }

    /// Versioned D-Bus interface implemented at the service's primary object.
    #[must_use]
    pub const fn interface_name(self) -> &'static str {
        match self {
            Self::Apps => "os.mzansi.Apps1",
            Self::Hardware => "os.mzansi.Hardware1",
            Self::Packages => "os.mzansi.Packages1",
            Self::Security => "os.mzansi.Security1",
            Self::Recovery => "os.mzansi.Recovery1",
        }
    }

    /// Primary D-Bus object path.
    #[must_use]
    pub const fn object_path(self) -> &'static str {
        match self {
            Self::Apps => "/os/mzansi/Apps",
            Self::Hardware => "/os/mzansi/Hardware",
            Self::Packages => "/os/mzansi/Packages",
            Self::Security => "/os/mzansi/Security",
            Self::Recovery => "/os/mzansi/Recovery",
        }
    }

    /// systemd unit name for the service's D-Bus activation.
    #[must_use]
    pub const fn unit_name(self) -> &'static str {
        match self {
            Self::Apps => "mzansi-appd.service",
            Self::Hardware => "mzansi-hwd.service",
            Self::Packages => "mzansi-pkgd.service",
            Self::Security => "mzansi-secd.service",
            Self::Recovery => "mzansi-recd.service",
        }
    }

    /// Whether the service belongs on the user's session bus rather than the
    /// system bus. Only `mzansi-appd` is a session service.
    #[must_use]
    pub const fn is_session_service(self) -> bool {
        matches!(self, Self::Apps)
    }
}

/// Stable machine-readable error categories for core operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    /// Input did not satisfy a documented type or range constraint.
    InvalidInput,
    /// The requested operation is not supported by this version or host.
    Unsupported,
    /// The caller is not authorized for the requested operation.
    NotAuthorized,
    /// A required resource, service or file was not found.
    NotFound,
    /// A resource already exists or conflicts with an existing operation.
    Conflict,
    /// An operation exceeded its allowed time budget.
    TimedOut,
    /// An operation was cancelled by the user or the system.
    Cancelled,
    /// A backend or dependency failed while carrying out a valid request.
    BackendFailure,
    /// An invariant check failed inside Mzansi code.
    Internal,
}

impl ErrorCode {
    /// Stable identifier used in logs and future D-Bus error names.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidInput => "invalid-input",
            Self::Unsupported => "unsupported",
            Self::NotAuthorized => "not-authorized",
            Self::NotFound => "not-found",
            Self::Conflict => "conflict",
            Self::TimedOut => "timed-out",
            Self::Cancelled => "cancelled",
            Self::BackendFailure => "backend-failure",
            Self::Internal => "internal",
        }
    }
}

/// Error returned by core Mzansi operations.
///
/// The display form is intentionally free of secrets unless a caller puts them
/// in `detail`; callers must log only sanitized detail strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreError {
    code: ErrorCode,
    detail: String,
}

impl CoreError {
    /// Construct an error with a stable category and human-readable detail.
    #[must_use]
    pub fn new(code: ErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    /// Stable machine-readable category.
    #[must_use]
    pub const fn code(&self) -> ErrorCode {
        self.code
    }

    /// Human-readable, non-localized diagnostic detail.
    #[must_use]
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.detail)
    }
}

impl std::error::Error for CoreError {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn service_names_are_unique_and_follow_the_contract() {
        let mut bus_names = HashSet::new();
        let mut interfaces = HashSet::new();
        let mut paths = HashSet::new();
        let mut units = HashSet::new();

        for service in Service::ALL {
            assert!(bus_names.insert(service.bus_name()));
            assert!(interfaces.insert(service.interface_name()));
            assert!(paths.insert(service.object_path()));
            assert!(units.insert(service.unit_name()));
            assert!(service.bus_name().starts_with("os.mzansi."));
            assert!(service.interface_name().ends_with('1'));
            assert!(service.object_path().starts_with("/os/mzansi/"));
            assert!(service.unit_name().starts_with("mzansi-"));
            assert!(service.unit_name().ends_with(".service"));
        }
    }

    #[test]
    fn only_the_application_service_is_a_session_service() {
        for service in Service::ALL {
            assert_eq!(service.is_session_service(), service == Service::Apps);
        }
    }

    #[test]
    fn packages_service_contract_is_stable() {
        let service = Service::Packages;
        assert_eq!(service.bus_name(), "os.mzansi.Packages");
        assert_eq!(service.interface_name(), "os.mzansi.Packages1");
        assert_eq!(service.object_path(), "/os/mzansi/Packages");
        assert_eq!(service.unit_name(), "mzansi-pkgd.service");
    }

    #[test]
    fn error_display_contains_code_and_detail() {
        let error = CoreError::new(ErrorCode::NotAuthorized, "polkit denied the request");
        assert_eq!(error.code(), ErrorCode::NotAuthorized);
        assert_eq!(error.detail(), "polkit denied the request");
        assert_eq!(
            error.to_string(),
            "not-authorized: polkit denied the request"
        );
    }

    #[test]
    fn error_codes_have_unique_stable_identifiers() {
        let codes = [
            ErrorCode::InvalidInput,
            ErrorCode::Unsupported,
            ErrorCode::NotAuthorized,
            ErrorCode::NotFound,
            ErrorCode::Conflict,
            ErrorCode::TimedOut,
            ErrorCode::Cancelled,
            ErrorCode::BackendFailure,
            ErrorCode::Internal,
        ];
        let unique: HashSet<&str> = codes.iter().map(|code| code.as_str()).collect();
        assert_eq!(unique.len(), codes.len());
        assert_eq!(ErrorCode::BackendFailure.as_str(), "backend-failure");
    }

    #[test]
    fn project_identity_is_present() {
        assert_eq!(PROJECT_NAME, "Mzansi OS");
        assert_eq!(CORE_VERSION, env!("CARGO_PKG_VERSION"));
    }
}
