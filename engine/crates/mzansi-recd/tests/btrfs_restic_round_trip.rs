//! Host-level integration test for real `btrfs` snapshots and real `restic`
//! encrypted backup/restore. Run through `tests/integration/m5_btrfs_restic.sh`,
//! which prepares a loopback Btrfs filesystem and exports
//! `MZANSI_BTRFS_TEST_SOURCE` and `MZANSI_BTRFS_TEST_SNAPSHOTS`.
//!
//! The test is marked `#[ignore]` so ordinary `cargo test` runs do not need
//! loop devices or root privileges. Without the environment variables it
//! exits without asserting.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use mzansi_recd::RecoveryService;
use mzansi_recd::backend::{CommandOutput, MountEntry, RealRunner, RecoveryPaths, SystemRunner};

/// Real command execution with a loopback Btrfs root reported to the service.
struct LoopbackRunner {
    snapshots_dir: PathBuf,
}

impl SystemRunner for LoopbackRunner {
    fn run(
        &self,
        program: &str,
        args: &[String],
        envs: &[(String, String)],
        timeout_secs: u64,
    ) -> Result<CommandOutput, String> {
        RealRunner.run(program, args, envs, timeout_secs)
    }

    fn root_filesystem(&self) -> Result<String, String> {
        Ok("btrfs".to_string())
    }

    fn mount_entries(&self) -> Result<Vec<MountEntry>, String> {
        Ok(vec![
            MountEntry {
                mount_point: "/".to_string(),
                fstype: "btrfs".to_string(),
            },
            MountEntry {
                mount_point: self.snapshots_dir.to_string_lossy().into_owned(),
                fstype: "btrfs".to_string(),
            },
        ])
    }
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
}

#[test]
#[ignore = "requires a loopback Btrfs mount; run tests/integration/m5_btrfs_restic.sh"]
fn real_btrfs_snapshot_prune_and_restic_round_trip() {
    let (Some(source), Some(snapshots)) = (
        env_path("MZANSI_BTRFS_TEST_SOURCE"),
        env_path("MZANSI_BTRFS_TEST_SNAPSHOTS"),
    ) else {
        eprintln!("MZANSI_BTRFS_TEST_SOURCE / MZANSI_BTRFS_TEST_SNAPSHOTS not set; skipping");
        return;
    };
    let base = std::env::temp_dir().join(format!("mzansi-recd-btrfs-int-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let paths = RecoveryPaths {
        snapshots_dir: snapshots.clone(),
        state_dir: base.join("state"),
        diagnostics_dir: base.join("diagnostics"),
        root: source.clone(),
        btrfs_bin: PathBuf::from("/usr/bin/btrfs"),
        restic_bin: PathBuf::from("/usr/bin/restic"),
        tar_bin: PathBuf::from("/usr/bin/tar"),
        mzansi_bin: PathBuf::from("/usr/bin/mzansi"),
        journalctl_bin: PathBuf::from("/usr/bin/journalctl"),
    };
    let service = RecoveryService::with_runner(
        paths.clone(),
        Arc::new(LoopbackRunner {
            snapshots_dir: snapshots.clone(),
        }),
    );
    // Real Btrfs read-only snapshot of the mounted Btrfs subvolume.
    let created: serde_json::Value = serde_json::from_str(
        &service
            .create_snapshot_inner("host btrfs integration", "host-test")
            .unwrap(),
    )
    .unwrap();
    let name = created["snapshot"]["name"].as_str().unwrap().to_string();
    let snapshot_path = snapshots.join(&name);
    assert!(snapshot_path.is_dir(), "snapshot directory was not created");
    assert!(
        snapshot_path.join("root-test.txt").is_file(),
        "snapshot did not capture the root subvolume contents"
    );
    // A read-only snapshot cannot be modified through the host path either.
    let read_only_probe = snapshot_path.join("should-not-exist.txt");
    assert!(
        std::fs::write(&read_only_probe, b"x").is_err(),
        "snapshot must be read-only"
    );
    let listed: serde_json::Value = serde_json::from_str(&service.snapshots_json_inner()).unwrap();
    assert_eq!(listed["snapshots"][0]["name"], name);
    let pruned: serde_json::Value =
        serde_json::from_str(&service.prune_snapshot_inner(&name, "host-test").unwrap()).unwrap();
    assert_eq!(pruned["deleted"], name);
    assert!(!snapshot_path.exists(), "pruned snapshot still exists");

    // Real restic encrypted backup and restore of test data.
    let data = base.join("data");
    std::fs::create_dir_all(data.join("nested")).unwrap();
    std::fs::write(
        data.join("nested/backup.txt"),
        b"real restic round trip content\n",
    )
    .unwrap();
    let repo = base.join("repo");
    let passphrase = "integration-passphrase-7c1e";
    let backup: serde_json::Value = serde_json::from_str(
        &service
            .create_backup_inner(
                &serde_json::json!([data]).to_string(),
                &repo.to_string_lossy(),
                passphrase,
                "host-test",
            )
            .unwrap(),
    )
    .unwrap();
    assert_ne!(
        backup["snapshot_id"], "latest",
        "restic did not report a snapshot id"
    );
    assert!(repo.join("config").is_file());
    // Encrypted repository files must not contain the plaintext test data.
    let repo_json = std::fs::read(repo.join("config")).unwrap();
    assert!(!String::from_utf8_lossy(&repo_json).contains("real restic round trip"));
    let target = base.join("restore");
    let restored: serde_json::Value = serde_json::from_str(
        &service
            .restore_backup_inner(
                &repo.to_string_lossy(),
                &target.to_string_lossy(),
                passphrase,
                "host-test",
            )
            .unwrap(),
    )
    .unwrap();
    assert_eq!(restored["target"], target.to_string_lossy().as_ref());
    let restored_file = walk_find(&target, "backup.txt").expect("restored file not found");
    assert_eq!(
        std::fs::read_to_string(restored_file).unwrap(),
        "real restic round trip content\n"
    );
    // Wrong passphrase fails and does not leak the secret.
    let error = service
        .restore_backup_inner(
            &repo.to_string_lossy(),
            &base.join("wrong").to_string_lossy(),
            "wrong",
            "host-test",
        )
        .expect_err("wrong passphrase must fail");
    assert!(!error.to_string().contains(passphrase));
    let history = service.history_json_inner();
    assert!(!history.contains(passphrase));
    assert!(history.contains("snapshot.create"));
    let _ = std::fs::remove_dir_all(&base);
}

fn walk_find(root: &Path, name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = walk_find(&path, name) {
                return Some(found);
            }
        } else if path.file_name().and_then(|part| part.to_str()) == Some(name) {
            return Some(path);
        }
    }
    None
}
