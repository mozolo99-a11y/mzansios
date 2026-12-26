//! Wine runtime catalogue and compatibility database loading.
//!
//! Runtimes are shipped as signed Mzansi packages under
//! `/usr/lib/mzansi/wine/<runtime-id>/runtime.json`; nothing is downloaded or
//! unpacked by the service. The catalogue is read fresh so a runtime installed
//! or removed through `mzansi-pkgd` is reflected immediately.

use std::path::{Path, PathBuf};

use mzansi_compat::CompatDatabase;
use mzansi_compat::parse_database;
use serde::{Deserialize, Serialize};

/// Default directory containing versioned Wine runtime directories.
pub const RUNTIMES_ROOT: &str = "/usr/lib/mzansi/wine";
/// Installed compatibility database (validated structure; package signing is
/// enforced by the signed APT repository that delivers it).
pub const COMPAT_DB_PATH: &str = "/usr/share/mzansi/compat/compat-db.json";

/// Host architecture identifier used by Mzansi compatibility records.
pub fn host_architecture() -> String {
    match std::env::consts::ARCH {
        "x86_64" => "amd64".to_string(),
        "aarch64" => "arm64".to_string(),
        other => other.to_string(),
    }
}

/// One runtime manifest (`runtime.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeManifest {
    /// Manifest schema (1).
    pub schema: u32,
    /// Runtime identifier, for example `wine-10.0-amd64`.
    pub id: String,
    /// Wine version implemented by the runtime.
    pub wine_version: String,
    /// Host architecture this runtime runs on (`amd64` or `arm64`).
    pub host_architecture: String,
    /// Components shipped by the runtime package.
    #[serde(default)]
    pub components: Vec<String>,
    /// Human-readable limitations.
    #[serde(default)]
    pub notes: String,
}

/// A runtime with its installation directory and compatibility for this host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Runtime {
    /// Manifest data.
    #[serde(flatten)]
    pub manifest: RuntimeManifest,
    /// Host directory of the runtime.
    pub path: PathBuf,
    /// Whether the runtime can execute on this host.
    pub compatible_with_host: bool,
    /// Whether the runtime directory and manifest exist.
    pub installed: bool,
}

/// Validate a runtime identifier.
pub fn validate_runtime_id(id: &str) -> bool {
    id.len() >= 3
        && id.len() <= 64
        && id.chars().all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || matches!(character, '-' | '.')
        })
        && !id.starts_with('.')
        && !id.contains("..")
}

fn read_manifest(directory: &Path) -> Option<RuntimeManifest> {
    let text = std::fs::read_to_string(directory.join("runtime.json")).ok()?;
    let manifest: RuntimeManifest = serde_json::from_str(&text).ok()?;
    if manifest.schema != 1 || !validate_runtime_id(&manifest.id) {
        return None;
    }
    Some(manifest)
}

/// Scan a runtime root and return manifests sorted by identifier.
pub fn discover_runtimes(root: &Path, host_arch: &str) -> Vec<Runtime> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut runtimes = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(manifest) = read_manifest(&path) else {
            continue;
        };
        let compatible_with_host = manifest.host_architecture == host_arch;
        runtimes.push(Runtime {
            manifest,
            path,
            compatible_with_host,
            installed: true,
        });
    }
    runtimes.sort_by(|left, right| left.manifest.id.cmp(&right.manifest.id));
    runtimes
}

/// Find an installed, host-compatible runtime by identifier.
pub fn find_runtime(root: &Path, id: &str, host_arch: &str) -> Option<Runtime> {
    discover_runtimes(root, host_arch)
        .into_iter()
        .find(|runtime| {
            runtime.manifest.id == id && runtime.compatible_with_host && runtime.installed
        })
}

/// Choose the default runtime for this host (the only runtime when one exists;
/// when several are installed the highest Wine version string wins, never a
/// runtime built for another architecture).
pub fn default_runtime(root: &Path, host_arch: &str) -> Option<Runtime> {
    let mut runtimes: Vec<Runtime> = discover_runtimes(root, host_arch)
        .into_iter()
        .filter(|runtime| runtime.compatible_with_host && runtime.installed)
        .collect();
    runtimes.sort_by(|left, right| {
        right
            .manifest
            .wine_version
            .cmp(&left.manifest.wine_version)
            .then_with(|| left.manifest.id.cmp(&right.manifest.id))
    });
    runtimes.into_iter().next()
}

/// Load the compatibility database. A missing file means the database is empty
/// (every installer is reported as untested); a malformed file is reported as
/// an error so a broken database never silently turns into claims.
pub fn load_compat_database(path: &Path) -> Result<CompatDatabase, String> {
    match std::fs::read(path) {
        Ok(data) => parse_database(&data).map_err(|errors| errors.join("; ")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(CompatDatabase {
            schema: 1,
            generated_at: "1970-01-01".to_string(),
            entries: Vec::new(),
        }),
        Err(error) => Err(format!("compatibility database could not be read: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_runtime(root: &Path, id: &str, arch: &str, version: &str) {
        let directory = root.join(id);
        std::fs::create_dir_all(&directory).unwrap();
        let manifest = RuntimeManifest {
            schema: 1,
            id: id.to_string(),
            wine_version: version.to_string(),
            host_architecture: arch.to_string(),
            components: vec!["wine64".to_string(), "libwine".to_string()],
            notes: "test runtime".to_string(),
        };
        std::fs::write(
            directory.join("runtime.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn runtimes_are_discovered_filtered_by_arch_and_sorted() {
        let root = std::env::temp_dir().join(format!("mzansi-runtime-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        write_runtime(&root, "wine-10.0-amd64", "amd64", "10.0");
        write_runtime(&root, "wine-9.0-arm64", "arm64", "9.0");
        write_runtime(&root, "wine-11.0-amd64", "amd64", "11.0");
        // A malformed directory and a wrong-schema manifest are ignored.
        std::fs::create_dir_all(root.join("broken")).unwrap();
        std::fs::write(root.join("broken/runtime.json"), "{not json").unwrap();
        let bad = root.join("bad-schema");
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::write(
            bad.join("runtime.json"),
            br#"{"schema":2,"id":"bad-schema","wine_version":"1","host_architecture":"amd64"}"#,
        )
        .unwrap();

        let runtimes = discover_runtimes(&root, "amd64");
        let ids: Vec<&str> = runtimes
            .iter()
            .map(|runtime| runtime.manifest.id.as_str())
            .collect();
        assert_eq!(
            ids,
            vec!["wine-10.0-amd64", "wine-11.0-amd64", "wine-9.0-arm64"]
        );
        assert!(runtimes[0].compatible_with_host);
        assert!(!runtimes[2].compatible_with_host);
        assert!(find_runtime(&root, "wine-10.0-amd64", "amd64").is_some());
        assert!(find_runtime(&root, "wine-9.0-arm64", "amd64").is_none());
        assert_eq!(
            default_runtime(&root, "amd64").unwrap().manifest.id,
            "wine-11.0-amd64"
        );
        assert_eq!(
            default_runtime(&root, "arm64").unwrap().manifest.id,
            "wine-9.0-arm64"
        );
        assert!(default_runtime(&root, "riscv64").is_none());
        assert!(host_architecture() == "amd64" || host_architecture() == "arm64");
        assert!(validate_runtime_id("wine-10.0-amd64"));
        assert!(!validate_runtime_id("../evil"));
        assert!(!validate_runtime_id("Wine_10"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_compat_database_is_empty_and_malformed_is_an_error() {
        let base = std::env::temp_dir().join(format!("mzansi-compat-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let missing = load_compat_database(&base.join("missing.json")).unwrap();
        assert!(missing.entries.is_empty());
        let malformed = base.join("malformed.json");
        std::fs::write(&malformed, b"{not json").unwrap();
        assert!(load_compat_database(&malformed).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
