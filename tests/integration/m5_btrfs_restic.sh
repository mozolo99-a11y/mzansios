#!/usr/bin/env bash
# Host-level M5.1 integration test: real Btrfs root snapshot/prune and real
# restic encrypted backup/restore through the mzansi-recd backend.
#
# Requires root (loop mount), btrfs-progs, restic and a btrfs-capable kernel.
# Usage: sudo bash tests/integration/m5_btrfs_restic.sh
set -euo pipefail

if [[ "${EUID}" -ne 0 ]]; then
    echo "error: run this integration test as root (it mounts a loopback Btrfs filesystem)" >&2
    exit 1
fi

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
image="/tmp/mzansi-m5-btrfs.img"
mnt="/tmp/mzansi-m5-btrfs-mnt"
source_dir="${mnt}/root"
snapshots_dir="${mnt}/snapshots"
cleanup() {
    set +e
    mountpoint -q "${mnt}" && umount "${mnt}"
    rm -f "${image}"
    rm -rf "${mnt}"
}
trap cleanup EXIT

if ! grep -q btrfs /proc/filesystems; then
    modprobe btrfs 2>/dev/null || true
fi
if ! grep -q btrfs /proc/filesystems; then
    echo "btrfs is not supported by this kernel; cannot run the Btrfs integration test" >&2
    exit 1
fi
for tool in mkfs.btrfs btrfs restic cargo; do
    command -v "${tool}" >/dev/null 2>&1 || { echo "error: required tool not found: ${tool}" >&2; exit 1; }
done

rm -f "${image}"; rm -rf "${mnt}"
truncate -s 768M "${image}"
mkfs.btrfs -q -f "${image}"
mkdir -p "${mnt}"
mount -o loop "${image}" "${mnt}"
btrfs subvolume create "${source_dir}" >/dev/null
btrfs subvolume create "${snapshots_dir}" >/dev/null
printf 'Mzansi M5 Btrfs root snapshot integration data\n' > "${source_dir}/root-test.txt"
mkdir -p "${source_dir}/etc"
printf 'NAME="Mzansi OS Btrfs integration"\n' > "${source_dir}/etc/os-release"

echo "== Btrfs filesystem prepared =="
btrfs subvolume list "${mnt}"

export MZANSI_BTRFS_TEST_SOURCE="${source_dir}"
export MZANSI_BTRFS_TEST_SNAPSHOTS="${snapshots_dir}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/home/mzansi/.cache/mzansi-target}"

# Optional MZANSI_CARGO_HELPER points at a wrapper that copies the workspace to
# a native Linux filesystem before invoking cargo (faster on WSL2). Without
# it the test runs directly in engine/.
if [[ -n "${MZANSI_CARGO_HELPER:-}" && -x "${MZANSI_CARGO_HELPER}" ]]; then
    bash "${MZANSI_CARGO_HELPER}" test -p mzansi-recd --test btrfs_restic_round_trip -- --ignored --nocapture
else
    (cd "${repo_root}/engine" && cargo test --locked -p mzansi-recd --test btrfs_restic_round_trip -- --ignored --nocapture)
fi
echo "== M5.1 Btrfs/restic host integration PASS =="
