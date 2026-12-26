//! Data model for the package service: jobs, history and catalog items.

use serde::{Deserialize, Serialize};

/// Transaction action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum JobAction {
    /// Install (or upgrade) a package.
    Install,
    /// Remove a package.
    Remove,
    /// Refresh the package index (`apt-get update`).
    Refresh,
}

impl JobAction {
    /// Stable string identifier used in JSON and D-Bus signals.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::Remove => "remove",
            Self::Refresh => "refresh",
        }
    }
}

/// Lifecycle state of a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum JobState {
    /// The job is queued or executing.
    Running,
    /// The job finished successfully.
    Succeeded,
    /// The job finished with an error.
    Failed,
}

impl JobState {
    /// Stable string identifier used in JSON and D-Bus signals.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
        }
    }
}

/// Snapshot of a job, returned by `JobStatus` and stored in history.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobRecord {
    /// Unique job identifier.
    pub id: String,
    /// Action performed.
    pub action: JobAction,
    /// Package name (empty for index refresh).
    pub package: String,
    /// Current state.
    pub state: JobState,
    /// Current phase text (`resolving`, `downloading`, `unpacking`, ...).
    pub phase: String,
    /// Progress percentage (0..=100).
    pub progress: u32,
    /// Process exit code when finished.
    pub exit_code: Option<i32>,
    /// Unique bus name of the authorized caller.
    pub caller: String,
    /// Start time (UTC, RFC 3339).
    pub started_at: String,
    /// Finish time (UTC, RFC 3339) when finished.
    pub finished_at: Option<String>,
    /// Sanitised tail of the backend output.
    pub log_tail: String,
    /// Short human-readable result summary.
    pub summary: String,
}

/// Persistent history entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    /// Job identifier.
    pub id: String,
    /// Action performed.
    pub action: JobAction,
    /// Package name (empty for refresh).
    pub package: String,
    /// Final state.
    pub state: JobState,
    /// Process exit code.
    pub exit_code: Option<i32>,
    /// Start time.
    pub started_at: String,
    /// Finish time.
    pub finished_at: String,
    /// Caller unique bus name.
    pub caller: String,
    /// Result summary.
    pub summary: String,
}

/// One catalogue search result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogItem {
    /// Package name.
    pub name: String,
    /// Short summary line.
    pub summary: String,
}

/// One installed package.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledItem {
    /// Package name.
    pub name: String,
    /// Installed version.
    pub version: String,
    /// Architecture.
    pub architecture: String,
    /// Short description.
    pub summary: String,
}

/// One pending update.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateItem {
    /// Package name.
    pub name: String,
    /// Installed version.
    pub current: String,
    /// Candidate version.
    pub candidate: String,
    /// Whether the update comes from a security pocket.
    pub security: bool,
}

/// Summary of pending updates produced by a simulated upgrade.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateSummary {
    /// Schema version.
    pub schema: u32,
    /// Time the check ran (UTC, RFC 3339).
    pub checked_at: String,
    /// Total number of upgradable packages.
    pub total_upgradable: u32,
    /// Number of updates from security pockets.
    pub security_upgradable: u32,
    /// Individual updates.
    pub packages: Vec<UpdateItem>,
    /// Backend identifier.
    pub backend: String,
    /// Extra status text.
    pub detail: String,
}

/// Signals emitted by the service to the daemon event loop.
#[derive(Debug, Clone)]
pub enum SignalEvent {
    /// A job changed state or progress.
    JobChanged {
        /// Job identifier.
        id: String,
        /// State string.
        state: String,
        /// Progress percentage.
        progress: u32,
    },
    /// A job finished.
    JobFinished {
        /// Job identifier.
        id: String,
        /// Whether the job succeeded.
        success: bool,
        /// Result summary.
        summary: String,
    },
}
