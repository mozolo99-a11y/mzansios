//! Per-user SQLite registry for installed Windows applications.
//!
//! The database lives at `~/.local/share/mzansi/apps/registry.db` (mode 0600
//! where the filesystem allows it). Application identifiers are generated
//! from the installer SHA-256 and are never derived solely from an untrusted
//! display name.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// Current registry schema version.
pub const SCHEMA_VERSION: i64 = 1;

/// A registered Windows application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledApp {
    /// Stable identifier (`mzansi-` followed by 12 hex characters).
    pub app_id: String,
    /// Display name shown in the App Installer and desktop shortcuts.
    pub display_name: String,
    /// Publisher string as detected (not a verified claim unless the inspection says so).
    pub publisher: String,
    /// Version string as detected.
    pub version: String,
    /// Application architecture (`x86`, `x64`, `arm64`, `any`).
    pub architecture: String,
    /// Runtime identifier selected for this application.
    pub runtime_id: String,
    /// SHA-256 of the exact installer that was installed.
    pub installer_sha256: String,
    /// Installer type (`exe` or `msi`).
    pub installer_type: String,
    /// Signature state observed at install time.
    pub signature_state: String,
    /// Installation timestamp (RFC 3339).
    pub installed_at: String,
    /// Last update timestamp (RFC 3339).
    pub updated_at: String,
    /// Executable path relative to the per-app home directory (POSIX separators).
    pub executable: String,
    /// Optional uninstaller path relative to the per-app home directory.
    pub uninstaller: Option<String>,
    /// Command-line arguments recorded for the primary executable.
    pub arguments: String,
    /// Whether the application may use the network (default false).
    pub network: bool,
    /// Prefix size in bytes recorded at install time.
    pub prefix_size_bytes: u64,
    /// Start Menu shortcut display names discovered inside the prefix.
    pub shortcuts: Vec<String>,
    /// Whether a desktop shortcut was requested.
    pub desktop_shortcut: bool,
}

/// A granted host folder mapped to a Windows user folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderGrant {
    /// Host directory.
    pub host_path: String,
    /// Windows user folder name (`Documents`, `Downloads`, ...).
    pub windows_dir: String,
}

/// Outcome of one installer run recorded in the `installs` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallRecord {
    /// Job identifier.
    pub job_id: String,
    /// Installer SHA-256.
    pub installer_sha256: String,
    /// Installer file name.
    pub file_name: String,
    /// Final state (`succeeded`, `failed`, `cancelled`, `rejected`).
    pub state: String,
    /// Human-readable summary.
    pub summary: String,
    /// Start timestamp.
    pub started_at: String,
    /// Finish timestamp.
    pub finished_at: String,
    /// Registered application id when the install succeeded.
    pub app_id: Option<String>,
}

/// Errors returned by registry operations.
#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    /// SQLite failure.
    #[error("registry database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// JSON (de)serialisation failure.
    #[error("registry data error: {0}")]
    Json(#[from] serde_json::Error),
    /// The requested application is not registered.
    #[error("application '{0}' is not registered")]
    NotFound(String),
    /// An application with this id already exists.
    #[error("application '{0}' is already registered")]
    AlreadyExists(String),
}

/// SQLite-backed application registry.
pub struct Registry {
    conn: Connection,
}

fn row_to_app(row: &rusqlite::Row<'_>) -> rusqlite::Result<InstalledApp> {
    let shortcuts_json: String = row.get("shortcuts")?;
    let shortcuts: Vec<String> = serde_json::from_str(&shortcuts_json).unwrap_or_default();
    Ok(InstalledApp {
        app_id: row.get("app_id")?,
        display_name: row.get("display_name")?,
        publisher: row.get("publisher")?,
        version: row.get("version")?,
        architecture: row.get("architecture")?,
        runtime_id: row.get("runtime_id")?,
        installer_sha256: row.get("installer_sha256")?,
        installer_type: row.get("installer_type")?,
        signature_state: row.get("signature_state")?,
        installed_at: row.get("installed_at")?,
        updated_at: row.get("updated_at")?,
        executable: row.get("executable")?,
        uninstaller: row.get("uninstaller")?,
        arguments: row.get("arguments")?,
        network: row.get::<_, i64>("network")? != 0,
        prefix_size_bytes: row
            .get::<_, i64>("prefix_size_bytes")?
            .max(0)
            .cast_unsigned(),
        shortcuts,
        desktop_shortcut: row.get::<_, i64>("desktop_shortcut")? != 0,
    })
}

impl Registry {
    /// Open (creating if needed) the registry at `path` and run migrations.
    pub fn open(path: &Path) -> Result<Self, RegistryError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                rusqlite::Error::InvalidPath(PathBuf::from(format!(
                    "{}: {error}",
                    parent.display()
                )))
            })?;
        }
        let conn = Connection::open(path)?;
        let registry = Self { conn };
        registry.migrate()?;
        Ok(registry)
    }

    /// Open an in-memory registry (tests).
    pub fn open_in_memory() -> Result<Self, RegistryError> {
        let conn = Connection::open_in_memory()?;
        let registry = Self { conn };
        registry.migrate()?;
        Ok(registry)
    }

    fn migrate(&self) -> Result<(), RegistryError> {
        self.conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS schema_migrations (
                 version INTEGER PRIMARY KEY,
                 applied_at TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS apps (
                 app_id TEXT PRIMARY KEY,
                 display_name TEXT NOT NULL,
                 publisher TEXT NOT NULL DEFAULT '',
                 version TEXT NOT NULL DEFAULT '',
                 architecture TEXT NOT NULL,
                 runtime_id TEXT NOT NULL,
                 installer_sha256 TEXT NOT NULL,
                 installer_type TEXT NOT NULL,
                 signature_state TEXT NOT NULL,
                 installed_at TEXT NOT NULL,
                 updated_at TEXT NOT NULL,
                 executable TEXT NOT NULL,
                 uninstaller TEXT,
                 arguments TEXT NOT NULL DEFAULT '',
                 network INTEGER NOT NULL DEFAULT 0,
                 prefix_size_bytes INTEGER NOT NULL DEFAULT 0,
                 shortcuts TEXT NOT NULL DEFAULT '[]',
                 desktop_shortcut INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS installs (
                 job_id TEXT PRIMARY KEY,
                 installer_sha256 TEXT NOT NULL,
                 file_name TEXT NOT NULL,
                 state TEXT NOT NULL,
                 summary TEXT NOT NULL,
                 started_at TEXT NOT NULL,
                 finished_at TEXT NOT NULL,
                 app_id TEXT
             );
             CREATE TABLE IF NOT EXISTS permission_grants (
                 app_id TEXT NOT NULL REFERENCES apps(app_id) ON DELETE CASCADE,
                 host_path TEXT NOT NULL,
                 windows_dir TEXT NOT NULL,
                 PRIMARY KEY (app_id, host_path, windows_dir)
             );
             CREATE TABLE IF NOT EXISTS file_associations (
                 app_id TEXT NOT NULL REFERENCES apps(app_id) ON DELETE CASCADE,
                 extension TEXT NOT NULL,
                 user_confirmed INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (app_id, extension)
             );",
        )?;
        let applied: Option<i64> = self
            .conn
            .query_row(
                "SELECT version FROM schema_migrations WHERE version = ?1",
                params![SCHEMA_VERSION],
                |row| row.get(0),
            )
            .optional()?;
        if applied.is_none() {
            self.conn.execute(
                "INSERT INTO schema_migrations(version, applied_at) VALUES (?1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))",
                params![SCHEMA_VERSION],
            )?;
        }
        Ok(())
    }

    /// Insert a newly installed application.
    pub fn insert_app(&self, app: &InstalledApp) -> Result<(), RegistryError> {
        let shortcuts = serde_json::to_string(&app.shortcuts)?;
        let result = self.conn.execute(
            "INSERT INTO apps (app_id, display_name, publisher, version, architecture, runtime_id,
                 installer_sha256, installer_type, signature_state, installed_at, updated_at,
                 executable, uninstaller, arguments, network, prefix_size_bytes, shortcuts, desktop_shortcut)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
            params![
                app.app_id,
                app.display_name,
                app.publisher,
                app.version,
                app.architecture,
                app.runtime_id,
                app.installer_sha256,
                app.installer_type,
                app.signature_state,
                app.installed_at,
                app.updated_at,
                app.executable,
                app.uninstaller,
                app.arguments,
                i64::from(app.network),
                app.prefix_size_bytes.cast_signed(),
                shortcuts,
                i64::from(app.desktop_shortcut),
            ],
        );
        match result {
            Ok(_) => Ok(()),
            Err(rusqlite::Error::SqliteFailure(error, _))
                if error.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                Err(RegistryError::AlreadyExists(app.app_id.clone()))
            }
            Err(error) => Err(error.into()),
        }
    }

    /// Update an existing application record.
    pub fn update_app(&self, app: &InstalledApp) -> Result<(), RegistryError> {
        let shortcuts = serde_json::to_string(&app.shortcuts)?;
        let changed = self.conn.execute(
            "UPDATE apps SET display_name = ?2, publisher = ?3, version = ?4, architecture = ?5,
                 runtime_id = ?6, installer_sha256 = ?7, installer_type = ?8, signature_state = ?9,
                 updated_at = ?10, executable = ?11, uninstaller = ?12, arguments = ?13,
                 network = ?14, prefix_size_bytes = ?15, shortcuts = ?16, desktop_shortcut = ?17
             WHERE app_id = ?1",
            params![
                app.app_id,
                app.display_name,
                app.publisher,
                app.version,
                app.architecture,
                app.runtime_id,
                app.installer_sha256,
                app.installer_type,
                app.signature_state,
                app.updated_at,
                app.executable,
                app.uninstaller,
                app.arguments,
                i64::from(app.network),
                app.prefix_size_bytes.cast_signed(),
                shortcuts,
                i64::from(app.desktop_shortcut),
            ],
        )?;
        if changed == 0 {
            return Err(RegistryError::NotFound(app.app_id.clone()));
        }
        Ok(())
    }

    /// Fetch one application.
    pub fn get_app(&self, app_id: &str) -> Result<Option<InstalledApp>, RegistryError> {
        let app = self
            .conn
            .query_row(
                "SELECT app_id, display_name, publisher, version, architecture, runtime_id,
                        installer_sha256, installer_type, signature_state, installed_at, updated_at,
                        executable, uninstaller, arguments, network, prefix_size_bytes, shortcuts, desktop_shortcut
                 FROM apps WHERE app_id = ?1",
                params![app_id],
                row_to_app,
            )
            .optional()?;
        Ok(app)
    }

    /// List all registered applications ordered by display name.
    pub fn list_apps(&self) -> Result<Vec<InstalledApp>, RegistryError> {
        let mut statement = self.conn.prepare(
            "SELECT app_id, display_name, publisher, version, architecture, runtime_id,
                    installer_sha256, installer_type, signature_state, installed_at, updated_at,
                    executable, uninstaller, arguments, network, prefix_size_bytes, shortcuts, desktop_shortcut
             FROM apps ORDER BY display_name COLLATE NOCASE, app_id",
        )?;
        let rows = statement.query_map([], row_to_app)?;
        let mut apps = Vec::new();
        for row in rows {
            apps.push(row?);
        }
        Ok(apps)
    }

    /// Remove an application and its grants/associations.
    pub fn remove_app(&self, app_id: &str) -> Result<bool, RegistryError> {
        let changed = self
            .conn
            .execute("DELETE FROM apps WHERE app_id = ?1", params![app_id])?;
        Ok(changed > 0)
    }

    /// Set the network permission for an application.
    pub fn set_network(&self, app_id: &str, network: bool, now: &str) -> Result<(), RegistryError> {
        let changed = self.conn.execute(
            "UPDATE apps SET network = ?2, updated_at = ?3 WHERE app_id = ?1",
            params![app_id, i64::from(network), now],
        )?;
        if changed == 0 {
            return Err(RegistryError::NotFound(app_id.to_string()));
        }
        Ok(())
    }

    /// Set whether a desktop shortcut should be generated for an application.
    pub fn set_desktop_shortcut(
        &self,
        app_id: &str,
        enabled: bool,
        now: &str,
    ) -> Result<(), RegistryError> {
        let changed = self.conn.execute(
            "UPDATE apps SET desktop_shortcut = ?2, updated_at = ?3 WHERE app_id = ?1",
            params![app_id, i64::from(enabled), now],
        )?;
        if changed == 0 {
            return Err(RegistryError::NotFound(app_id.to_string()));
        }
        Ok(())
    }

    /// Add a folder grant for an application.
    pub fn add_grant(
        &self,
        app_id: &str,
        host_path: &str,
        windows_dir: &str,
    ) -> Result<(), RegistryError> {
        if self.get_app(app_id)?.is_none() {
            return Err(RegistryError::NotFound(app_id.to_string()));
        }
        self.conn.execute(
            "INSERT OR REPLACE INTO permission_grants (app_id, host_path, windows_dir) VALUES (?1, ?2, ?3)",
            params![app_id, host_path, windows_dir],
        )?;
        Ok(())
    }

    /// Remove a folder grant.
    pub fn remove_grant(
        &self,
        app_id: &str,
        host_path: &str,
        windows_dir: &str,
    ) -> Result<(), RegistryError> {
        self.conn.execute(
            "DELETE FROM permission_grants WHERE app_id = ?1 AND host_path = ?2 AND windows_dir = ?3",
            params![app_id, host_path, windows_dir],
        )?;
        Ok(())
    }

    /// List folder grants for an application.
    pub fn grants(&self, app_id: &str) -> Result<Vec<FolderGrant>, RegistryError> {
        let mut statement = self.conn.prepare(
            "SELECT host_path, windows_dir FROM permission_grants WHERE app_id = ?1 ORDER BY windows_dir, host_path",
        )?;
        let rows = statement.query_map(params![app_id], |row| {
            Ok(FolderGrant {
                host_path: row.get(0)?,
                windows_dir: row.get(1)?,
            })
        })?;
        let mut grants = Vec::new();
        for row in rows {
            grants.push(row?);
        }
        Ok(grants)
    }

    /// Record the outcome of an installer run.
    pub fn record_install(&self, record: &InstallRecord) -> Result<(), RegistryError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO installs (job_id, installer_sha256, file_name, state, summary, started_at, finished_at, app_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                record.job_id,
                record.installer_sha256,
                record.file_name,
                record.state,
                record.summary,
                record.started_at,
                record.finished_at,
                record.app_id,
            ],
        )?;
        Ok(())
    }

    /// Recent installer records, newest first.
    pub fn install_history(&self, limit: usize) -> Result<Vec<InstallRecord>, RegistryError> {
        let mut statement = self.conn.prepare(
            "SELECT job_id, installer_sha256, file_name, state, summary, started_at, finished_at, app_id
             FROM installs ORDER BY finished_at DESC, job_id DESC LIMIT ?1",
        )?;
        let rows = statement.query_map(params![limit.cast_signed()], |row| {
            Ok(InstallRecord {
                job_id: row.get(0)?,
                installer_sha256: row.get(1)?,
                file_name: row.get(2)?,
                state: row.get(3)?,
                summary: row.get(4)?,
                started_at: row.get(5)?,
                finished_at: row.get(6)?,
                app_id: row.get(7)?,
            })
        })?;
        let mut records = Vec::new();
        for row in rows {
            records.push(row?);
        }
        Ok(records)
    }
}

/// Generate a stable, validated application identifier from an installer hash.
pub fn app_id_for_installer(installer_sha256: &str) -> String {
    let prefix: String = installer_sha256
        .chars()
        .filter(char::is_ascii_hexdigit)
        .take(12)
        .map(|character| character.to_ascii_lowercase())
        .collect();
    format!("mzansi-{prefix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_app() -> InstalledApp {
        InstalledApp {
            app_id: app_id_for_installer(&"a".repeat(64)),
            display_name: "Mzansi Demo App".to_string(),
            publisher: "Mzansi OS Test Fixtures".to_string(),
            version: "1.0.0".to_string(),
            architecture: "x86".to_string(),
            runtime_id: "wine-10.0-amd64".to_string(),
            installer_sha256: "a".repeat(64),
            installer_type: "exe".to_string(),
            signature_state: "unsigned".to_string(),
            installed_at: "2026-12-26T15:00:00Z".to_string(),
            updated_at: "2026-12-26T15:00:00Z".to_string(),
            executable: "drive_c/users/mzansi/AppData/Local/MzansiDemo/mzansi-demo-app.exe"
                .to_string(),
            uninstaller: Some(
                "drive_c/users/mzansi/AppData/Local/MzansiDemo/uninstall.exe".to_string(),
            ),
            arguments: String::new(),
            network: false,
            prefix_size_bytes: 4096,
            shortcuts: vec!["Mzansi Demo".to_string()],
            desktop_shortcut: true,
        }
    }

    #[test]
    fn app_id_is_valid_and_stable() {
        let id = app_id_for_installer(
            "639BC5B4935E3B89629CFAC04B59DAED50937C80E3AC0B3370CA81FFF499B698",
        );
        assert_eq!(id, "mzansi-639bc5b4935e");
        assert!(id.len() >= 3 && id.len() <= 64);
        assert!(
            id.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        );
    }

    #[test]
    fn insert_get_list_update_remove_round_trip() {
        let registry = Registry::open_in_memory().unwrap();
        let mut app = sample_app();
        registry.insert_app(&app).unwrap();
        assert!(matches!(
            registry.insert_app(&app),
            Err(RegistryError::AlreadyExists(_))
        ));
        let loaded = registry.get_app(&app.app_id).unwrap().expect("stored app");
        assert_eq!(loaded, app);
        app.display_name = "Renamed Demo".to_string();
        app.network = true;
        app.desktop_shortcut = false;
        app.prefix_size_bytes = 8192;
        registry.update_app(&app).unwrap();
        let loaded = registry.get_app(&app.app_id).unwrap().expect("updated app");
        assert_eq!(loaded.display_name, "Renamed Demo");
        assert!(loaded.network);
        assert!(!loaded.desktop_shortcut);
        assert_eq!(loaded.prefix_size_bytes, 8192);
        assert_eq!(registry.list_apps().unwrap().len(), 1);
        // Permission helpers.
        registry
            .add_grant(&app.app_id, "/home/alice/Documents", "Documents")
            .unwrap();
        let grants = registry.grants(&app.app_id).unwrap();
        assert_eq!(grants.len(), 1);
        assert_eq!(grants[0].windows_dir, "Documents");
        registry
            .remove_grant(&app.app_id, "/home/alice/Documents", "Documents")
            .unwrap();
        assert!(registry.grants(&app.app_id).unwrap().is_empty());
        assert!(registry.set_network("missing-app", true, "now").is_err());
        // Install history.
        let record = InstallRecord {
            job_id: "job-1".to_string(),
            installer_sha256: app.installer_sha256.clone(),
            file_name: "mzansi-demo-setup.exe".to_string(),
            state: "succeeded".to_string(),
            summary: "installed".to_string(),
            started_at: "2026-12-26T15:00:00Z".to_string(),
            finished_at: "2026-12-26T15:01:00Z".to_string(),
            app_id: Some(app.app_id.clone()),
        };
        registry.record_install(&record).unwrap();
        assert_eq!(registry.install_history(5).unwrap(), vec![record]);
        assert!(registry.remove_app(&app.app_id).unwrap());
        assert!(!registry.remove_app(&app.app_id).unwrap());
        assert!(registry.get_app(&app.app_id).unwrap().is_none());
    }
}
