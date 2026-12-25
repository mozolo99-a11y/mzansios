#!/usr/bin/env bash
# Build the Mzansi OS M1 development packages/repository (as the non-root
# builder) and then the AMD64 development ISO (as root).
#
# Usage (inside Ubuntu 26.04 WSL2 or a Linux builder):
#   sudo bash scripts/build/run-m1-pipeline.sh [build_image.py options...]
#
# Extra arguments are passed to tools/mzansi_image/build_image.py (for example
# --reuse-rootfs to rebuild the ISO from an existing rootfs).
set -euo pipefail

if [[ "${EUID}" -ne 0 ]]; then
    echo "error: run the M1 pipeline as root (it uses chroot/mount and the non-root mzansi account for packaging)" >&2
    exit 1
fi

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
printf -v repo_root_quoted '%q' "${repo_root}"

if ! id -u mzansi >/dev/null 2>&1; then
    echo "error: builder account 'mzansi' does not exist; run scripts/build/bootstrap-wsl.sh first" >&2
    exit 1
fi

echo "== Step 1/2: build development packages and signed local repository (as mzansi) =="
su - mzansi -c "bash ${repo_root_quoted}/scripts/build/dev-repo.sh"

echo
echo "== Step 2/2: build Mzansi OS AMD64 development ISO (as root) =="
exec python3 "${repo_root}/tools/mzansi_image/build_image.py" "$@"
