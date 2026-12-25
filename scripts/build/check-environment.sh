#!/usr/bin/env bash
# Inspect the Ubuntu builder and report whether Milestone 1 prerequisites are
# present. This script is read-only: it installs and changes nothing.
set -u

failures=0
warnings=0

section() {
    printf '\n== %s ==\n' "$1"
}

ok() {
    printf '  [ok]   %s\n' "$1"
}

warn() {
    printf '  [warn] %s\n' "$1"
    warnings=$((warnings + 1))
}

fail() {
    printf '  [fail] %s\n' "$1"
    failures=$((failures + 1))
}

section "Operating system"
if [[ -r /etc/os-release ]]; then
    # shellcheck disable=SC1091
    source /etc/os-release
    printf '  %s %s (%s), kernel %s, arch %s\n' \
        "${NAME:-?}" "${VERSION_ID:-?}" "${VERSION_CODENAME:-?}" "$(uname -r)" "$(uname -m)"
    if [[ "${ID:-}" == "ubuntu" && "${VERSION_CODENAME:-}" == "resolute" ]]; then
        ok "Ubuntu 26.04 LTS (resolute)"
    else
        fail "expected Ubuntu 26.04 LTS (resolute)"
    fi
else
    fail "/etc/os-release is missing"
fi

if [[ "$(uname -m)" == "x86_64" ]]; then
    ok "x86_64 architecture"
else
    fail "expected x86_64 builder, found $(uname -m)"
fi

section "CPU, memory and disk"
printf '  vCPU: %s\n' "$(nproc)"
mem_kib="$(awk '/^MemTotal:/ {print $2}' /proc/meminfo)"
mem_gib="$(awk -v kib="${mem_kib}" 'BEGIN {printf "%.1f", kib / 1048576}')"
printf '  memory: %s GiB\n' "${mem_gib}"
if awk -v kib="${mem_kib}" 'BEGIN {exit !(kib >= 5242880)}'; then
    ok "at least 5 GiB RAM visible"
else
    fail "less than 5 GiB RAM visible; image build likely to be unreliable"
fi

avail_kib="$(df -Pk / | awk 'NR==2 {print $4}')"
avail_gib="$(awk -v kib="${avail_kib}" 'BEGIN {printf "%.1f", kib / 1048576}')"
printf '  free on /: %s GiB\n' "${avail_gib}"
if awk -v kib="${avail_kib}" 'BEGIN {exit !(kib >= 20971520)}'; then
    ok "at least 20 GiB free on /"
else
    fail "less than 20 GiB free on /"
fi

build_parent="/home/mzansi"
if [[ -d "${build_parent}" ]]; then
    fs_type="$(df -PT "${build_parent}" | awk 'NR==2 {print $2}')"
    printf '  filesystem for %s: %s\n' "${build_parent}" "${fs_type}"
    if [[ "${fs_type}" == "ext4" || "${fs_type}" == "btrfs" || "${fs_type}" == "xfs" ]]; then
        ok "builder workspace is on a Linux-native filesystem"
    else
        warn "builder workspace should be on a Linux-native filesystem, not ${fs_type}"
    fi
else
    warn "${build_parent} does not exist yet; run scripts/build/bootstrap-wsl.sh as root"
fi

section "Virtualisation"
if [[ -e /dev/kvm ]]; then
    if [[ -r /dev/kvm && -w /dev/kvm ]]; then
        ok "/dev/kvm is present and read/write"
    else
        warn "/dev/kvm exists but is not read/write for $(id -un); QEMU may need root or TCG"
    fi
else
    warn "/dev/kvm is missing; QEMU would fall back to slow TCG"
fi
if [[ -r /sys/module/kvm/refcnt ]]; then
    printf '  kvm module refcount: %s\n' "$(cat /sys/module/kvm/refcnt)"
fi

section "Required commands"
commands=(
    cargo rustc cmake ninja pkg-config
    lb debootstrap mmdebstrap mksquashfs unsquashfs xorriso
    qemu-system-x86_64 qemu-img
    dpkg-buildpackage dh debuild gpg
    rsync curl python3 shellcheck
)
for command_name in "${commands[@]}"; do
    if command -v "${command_name}" >/dev/null 2>&1; then
        ok "${command_name}: $(command -v "${command_name}")"
    else
        fail "missing command: ${command_name}"
    fi
done

section "Key versions"
for tool in rustc cargo cmake ninja lb qemu-system-x86_64 xorriso mksquashfs; do
    if command -v "${tool}" >/dev/null 2>&1; then
        version_line="$("${tool}" --version 2>&1 | head -1 || true)"
        printf '  %-22s %s\n' "${tool}" "${version_line}"
    fi
done

rust_version="$(rustc --version 2>/dev/null | awk '{print $2}' || true)"
if [[ "${rust_version}" == "1.93.1" ]]; then
    ok "rustc matches pinned baseline 1.93.1"
elif [[ -n "${rust_version}" ]]; then
    warn "rustc ${rust_version} differs from pinned baseline 1.93.1"
else
    fail "rustc is not available"
fi

section "KVM/QEMU firmware"
for firmware in \
    /usr/share/OVMF/OVMF_CODE_4M.fd \
    /usr/share/OVMF/OVMF_CODE_4M.secboot.fd \
    /usr/share/OVMF/OVMF_VARS_4M.fd \
    /usr/share/OVMF/OVMF_VARS_4M.ms.fd; do
    if [[ -e "${firmware}" ]]; then
        ok "${firmware}"
    else
        warn "firmware image not found at ${firmware}"
    fi
done

section "Summary"
printf '  failures: %s, warnings: %s\n' "${failures}" "${warnings}"
if [[ "${failures}" -gt 0 ]]; then
    echo "environment is NOT ready for Milestone 1"
    exit 1
fi
echo "environment prerequisites are present (KVM behaviour still requires an actual QEMU boot test)"
