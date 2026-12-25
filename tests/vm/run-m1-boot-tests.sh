#!/usr/bin/env bash
# Run the M1 QEMU boot matrix (UEFI Secure Boot, UEFI without SB, BIOS) against
# the newest Mzansi OS development ISO.
#
# Usage (as root so /dev/kvm is available):
#   bash tests/vm/run-m1-boot-tests.sh [out-dir] [iso-path]
set -uo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
build_root="${MZANSI_BUILD_ROOT:-/home/mzansi/mzansi-build/m1}"
out_dir="${1:-${build_root}/vm-tests}"
iso="${2:-}"

if [[ -z "${iso}" ]]; then
    iso="$(find "${build_root}/out" -maxdepth 1 -type f -name 'Mzansi-OS-*-amd64.iso' -printf '%T@ %p\n' 2>/dev/null | sort -n | tail -1 | cut -d' ' -f2-)"
fi
if [[ -z "${iso}" || ! -f "${iso}" ]]; then
    echo "error: no ISO found; pass the ISO path explicitly or build it first" >&2
    exit 1
fi

accel="${MZANSI_QEMU_ACCEL:-kvm}"
timeout_seconds="${MZANSI_QEMU_TIMEOUT:-900}"
overall=0

echo "ISO: ${iso}"
echo "out: ${out_dir}"
echo "accelerator: ${accel}"

for mode in uefi-sb uefi bios; do
    echo
    echo "== QEMU boot test: ${mode} =="
    if python3 "${repo_root}/tests/vm/run_boot_test.py" \
        --iso "${iso}" \
        --mode "${mode}" \
        --accel "${accel}" \
        --out-dir "${out_dir}" \
        --timeout "${timeout_seconds}"; then
        echo "result ${mode}: PASS"
    else
        echo "result ${mode}: FAIL"
        overall=1
    fi
done

echo
if [[ "${overall}" -eq 0 ]]; then
    echo "all QEMU boot modes passed"
else
    echo "one or more QEMU boot modes failed; inspect ${out_dir}/*/result.json and logs" >&2
fi
exit "${overall}"
