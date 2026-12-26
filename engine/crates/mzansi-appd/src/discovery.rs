//! Prefix inspection after a sandboxed installer exits.
//!
//! Discovery only looks inside the application's own Wine prefix
//! (`<app-home>/.wine`). It reads Start Menu `.lnk` files with the bounded
//! `mzansi-lnk` parser, finds candidate executables and the vendor uninstaller,
//! and computes the prefix size. It never follows symbolic links and limits
//! directory traversal so a hostile installer cannot make discovery loop or
//! scan indefinitely.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Wine prefix directory name inside the per-application home.
pub const PREFIX_DIR: &str = ".wine";

/// Maximum directory depth inspected below the prefix.
const MAX_DEPTH: usize = 14;
/// Maximum number of directory entries inspected below the prefix.
const MAX_ENTRIES: usize = 40_000;

/// One Start Menu shortcut discovered inside the prefix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredShortcut {
    /// Shortcut display name (LNK name or file stem).
    pub name: String,
    /// Shortcut path relative to the app home (POSIX separators).
    pub relative_path: String,
    /// Working directory recorded in the link.
    pub working_dir: String,
    /// Arguments recorded in the link.
    pub arguments: String,
}

/// Result of inspecting a prefix after an installer run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrefixDiscovery {
    /// Start Menu shortcuts.
    pub shortcuts: Vec<DiscoveredShortcut>,
    /// Candidate application executables relative to the app home.
    pub executables: Vec<String>,
    /// Chosen primary executable relative to the app home.
    pub primary_executable: Option<String>,
    /// Vendor uninstaller relative to the app home when one was found.
    pub uninstaller: Option<String>,
    /// Total file count below the prefix.
    pub files: usize,
    /// Total size in bytes below the prefix (not following symlinks).
    pub prefix_size_bytes: u64,
    /// Whether any candidate executable was found.
    pub has_executable: bool,
}

fn is_uninstaller(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("unins") || lower.contains("uninstall")
}

fn collect_entries(
    directory: &Path,
    depth: usize,
    files: &mut Vec<PathBuf>,
    links: &mut Vec<PathBuf>,
    counters: &mut (usize, u64),
) {
    if depth > MAX_DEPTH || counters.0 >= MAX_ENTRIES {
        return;
    }
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        if counters.0 >= MAX_ENTRIES {
            return;
        }
        counters.0 += 1;
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            collect_entries(&path, depth + 1, files, links, counters);
        } else if file_type.is_file() {
            counters.1 = counters
                .1
                .saturating_add(entry.metadata().map(|metadata| metadata.len()).unwrap_or(0));
            if path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("lnk"))
            {
                links.push(path);
            } else {
                files.push(path);
            }
        }
    }
}

fn relative_posix(path: &Path, base: &Path) -> Option<String> {
    let relative = path.strip_prefix(base).ok()?;
    let parts: Option<Vec<String>> = relative
        .components()
        .map(|component| match component {
            std::path::Component::Normal(part) => part.to_str().map(ToString::to_string),
            _ => None,
        })
        .collect();
    Some(parts?.join("/"))
}

/// Inspect a per-application home directory (the `.wine` prefix lives below it).
pub fn discover_prefix(app_home: &Path) -> PrefixDiscovery {
    let prefix = app_home.join(PREFIX_DIR);
    let mut discovery = PrefixDiscovery::default();
    if !prefix.is_dir() {
        return discovery;
    }
    let mut files = Vec::new();
    let mut links = Vec::new();
    let mut counters = (0_usize, 0_u64);
    collect_entries(&prefix, 0, &mut files, &mut links, &mut counters);
    discovery.files = files.len();
    discovery.prefix_size_bytes = counters.1;

    links.sort();
    for link in links {
        let Some(relative) = relative_posix(&link, app_home) else {
            continue;
        };
        let stem = link
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        let info = std::fs::read(&link)
            .ok()
            .and_then(|data| mzansi_lnk::parse_lnk(&data).ok());
        let (name, working_dir, arguments) = match info {
            Some(info) => {
                let name = if info.name.trim().is_empty() {
                    stem.clone()
                } else {
                    info.name.trim().to_string()
                };
                (name, info.working_dir, info.arguments)
            }
            None => (stem.clone(), String::new(), String::new()),
        };
        let directory_name = link
            .parent()
            .and_then(Path::file_name)
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let display_name = if name.is_empty() {
            if directory_name.is_empty() {
                stem
            } else {
                directory_name
            }
        } else {
            name
        };
        discovery.shortcuts.push(DiscoveredShortcut {
            name: display_name,
            relative_path: relative,
            working_dir,
            arguments,
        });
    }

    // Candidate executables: never look in the Windows system directory, Temp,
    // or at the installer itself. Prefer user-local and Program Files paths.
    let mut candidates: Vec<(u8, u8, usize, String)> = Vec::new();
    for file in &files {
        let Some(relative) = relative_posix(file, app_home) else {
            continue;
        };
        let prefix_relative = relative.strip_prefix(".wine/").unwrap_or(&relative);
        let lower = prefix_relative.to_ascii_lowercase();
        if file
            .extension()
            .and_then(|extension| extension.to_str())
            .is_none_or(|extension| !extension.eq_ignore_ascii_case("exe"))
        {
            continue;
        }
        let file_name = file.file_name().map_or_else(String::new, |name| {
            name.to_string_lossy().to_ascii_lowercase()
        });
        if is_uninstaller(&file_name) {
            if discovery.uninstaller.is_none() {
                discovery.uninstaller = Some(relative);
            }
            continue;
        }
        if lower.starts_with("drive_c/windows/")
            || lower.contains("/appdata/local/temp/")
            || lower.contains("/start menu/")
        {
            continue;
        }
        let priority = if lower.contains("/appdata/local/") {
            0_u8
        } else if lower.contains("/program files") || lower.contains("/program files (x86)/") {
            1
        } else if lower.contains("/users/") {
            2
        } else {
            3
        };
        let depth = relative.matches('/').count();
        // A shortcut that names the executable (RELATIVE_PATH/working dir) wins.
        let referenced = discovery.shortcuts.iter().any(|shortcut| {
            let work = shortcut.working_dir.replace('\\', "/").to_ascii_lowercase();
            work.ends_with(&format!(
                "/{}",
                file.parent()
                    .and_then(Path::file_name)
                    .map_or_else(String::new, |name| name
                        .to_string_lossy()
                        .to_ascii_lowercase())
            )) || work.ends_with(&lower)
        });
        candidates.push((u8::from(!referenced), priority, depth, relative));
    }
    candidates.sort();
    discovery.executables = candidates
        .into_iter()
        .map(|(_, _, _, relative)| relative)
        .collect();
    discovery.primary_executable = discovery.executables.first().cloned();
    discovery.has_executable = discovery.primary_executable.is_some();
    discovery
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path, data: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
    }

    #[test]
    fn discovers_shortcut_executable_and_uninstaller() {
        let base =
            std::env::temp_dir().join(format!("mzansi-discovery-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let prefix = base.join(".wine/drive_c");
        touch(
            &prefix.join("users/alice/AppData/Local/MzansiDemo/mzansi-demo.exe"),
            b"MZ",
        );
        touch(
            &prefix.join("users/alice/AppData/Local/MzansiDemo/uninstall.exe"),
            b"MZ",
        );
        touch(&prefix.join("windows/system32/notepad.exe"), b"MZ");
        touch(
            &prefix.join("users/alice/AppData/Local/MzansiDemo/data.txt"),
            b"hi",
        );
        // Copy the real captured Wine shortcut fixture into the fake prefix.
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/m4/dist/mzansi-demo.lnk");
        if let Ok(link) = std::fs::read(&fixture) {
            touch(
                &prefix.join("users/alice/AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Mzansi Demo/Mzansi Demo.lnk"),
                &link,
            );
        }
        let discovery = discover_prefix(&base);
        assert_eq!(
            discovery.primary_executable.as_deref(),
            Some(".wine/drive_c/users/alice/AppData/Local/MzansiDemo/mzansi-demo.exe")
        );
        assert_eq!(
            discovery.uninstaller.as_deref(),
            Some(".wine/drive_c/users/alice/AppData/Local/MzansiDemo/uninstall.exe")
        );
        assert!(discovery.has_executable);
        assert!(
            !discovery
                .executables
                .iter()
                .any(|path| path.contains("system32"))
        );
        assert!(discovery.prefix_size_bytes >= 6);
        assert_eq!(discovery.files, 4);
        if fixture.exists() {
            assert_eq!(discovery.shortcuts.len(), 1);
            assert_eq!(discovery.shortcuts[0].name, "Mzansi Demo");
            assert!(discovery.shortcuts[0].working_dir.contains("MzansiDemo"));
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn empty_or_missing_prefix_is_reported_honestly() {
        let base =
            std::env::temp_dir().join(format!("mzansi-discovery-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let discovery = discover_prefix(&base);
        assert!(!discovery.has_executable);
        assert!(discovery.primary_executable.is_none());
        assert_eq!(discovery.prefix_size_bytes, 0);
        // Temp and system executables are never chosen as the primary app.
        touch(
            &base.join(".wine/drive_c/windows/system32/regedit.exe"),
            b"MZ",
        );
        touch(
            &base.join(".wine/drive_c/users/a/AppData/Local/Temp/setup.exe"),
            b"MZ",
        );
        let discovery = discover_prefix(&base);
        assert!(!discovery.has_executable);
        let _ = std::fs::remove_dir_all(&base);
    }
}
