#!/usr/bin/env bash
# Boot the verified Mzansi OS M1 development live ISO in a QEMU/KVM VM.
#
# Run inside WSL2 Ubuntu 26.04 (as root, or with /dev/kvm access):
#   bash scripts/vm/start-mzansi-vm.sh              # foreground; opens WSLg window + VNC
#   bash scripts/vm/start-mzansi-vm.sh --detach     # start in background and return
#   bash scripts/vm/start-mzansi-vm.sh --stop       # stop the running VM
#   bash scripts/vm/start-mzansi-vm.sh --status     # report whether it is running
#   options: --vnc-only, --bios, --uefi-no-sb
#
# The VM boots the live ISO only. It does not install Mzansi OS to a virtual disk.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
build_root="${MZANSI_BUILD_ROOT:-/home/mzansi/mzansi-build/m1}"
state_dir="${MZANSI_VM_STATE_DIR:-/home/mzansi/mzansi-vm/m1}"
mode="${MZANSI_VM_MODE:-uefi-sb}"
action="run"
detach=0
vnc_only=0

usage() {
    sed -n '2,15p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --detach) detach=1 ;;
        --stop) action="stop" ;;
        --status) action="status" ;;
        --vnc-only) vnc_only=1 ;;
        --bios) mode="bios" ;;
        --uefi-no-sb) mode="uefi" ;;
        -h|--help) usage; exit 0 ;;
        *) echo "error: unknown option: $1" >&2; usage >&2; exit 2 ;;
    esac
    shift
done

pid_file="${state_dir}/qemu.pid"
qmp_socket="${state_dir}/qmp.sock"
qemu_log="${state_dir}/qemu.log"
serial_log="${state_dir}/serial.log"

is_running() {
    local pid
    [[ -r "${pid_file}" ]] || return 1
    pid="$(cat "${pid_file}" 2>/dev/null || true)"
    [[ "${pid}" =~ ^[0-9]+$ ]] || return 1
    kill -0 "${pid}" 2>/dev/null || return 1
    [[ -r "/proc/${pid}/cmdline" ]] || return 1
    tr '\0' ' ' < "/proc/${pid}/cmdline" | grep -q 'qemu-system-x86_64'
}

stop_vm() {
    if is_running; then
        local pid
        pid="$(cat "${pid_file}")"
        kill "${pid}" 2>/dev/null || true
        for _ in $(seq 1 20); do
            if ! kill -0 "${pid}" 2>/dev/null; then
                break
            fi
            sleep 0.5
        done
        if kill -0 "${pid}" 2>/dev/null; then
            kill -9 "${pid}" 2>/dev/null || true
        fi
        echo "Mzansi OS VM stopped (pid ${pid})."
    else
        echo "Mzansi OS VM is not running."
    fi
    rm -f "${pid_file}" "${qmp_socket}"
}

case "${action}" in
    stop)
        stop_vm
        exit 0
        ;;
    status)
        if is_running; then
            echo "Mzansi OS VM is running (pid $(cat "${pid_file}"))."
            echo "VNC: localhost:5905 (when enabled); logs: ${state_dir}"
            exit 0
        fi
        echo "Mzansi OS VM is not running."
        exit 1
        ;;
esac

if [[ "${EUID}" -ne 0 ]]; then
    echo "error: run as root inside WSL2 so /dev/kvm is accessible (for example: wsl.exe -d Ubuntu -u root -- bash ...)" >&2
    exit 1
fi

for required in qemu-system-x86_64 sha256sum python3 setsid; do
    if ! command -v "${required}" >/dev/null 2>&1; then
        echo "error: required command not found: ${required}" >&2
        exit 1
    fi
done

if [[ ! -r /dev/kvm || ! -w /dev/kvm ]]; then
    echo "error: /dev/kvm is not readable/writable; QEMU KVM acceleration is unavailable in this WSL instance" >&2
    exit 1
fi

if is_running; then
    echo "Mzansi OS VM is already running (pid $(cat "${pid_file}")). Use --stop first." >&2
    exit 1
fi

# Locate the verified ISO: explicit env override, else newest in repo out/ or build root out/.
candidates=()
if [[ -n "${MZANSI_VM_ISO:-}" ]]; then
    candidates+=("${MZANSI_VM_ISO}")
else
    shopt -s nullglob
    for directory in "${repo_root}/out" "${build_root}/out"; do
        for candidate in "${directory}"/Mzansi-OS-*-amd64.iso; do
            candidates+=("${candidate}")
        done
    done
    shopt -u nullglob
fi

iso=""
for candidate in "${candidates[@]}"; do
    [[ -f "${candidate}" ]] || continue
    if [[ -z "${iso}" || "${candidate}" -nt "${iso}" ]]; then
        iso="${candidate}"
    fi
done
if [[ -z "${iso}" ]]; then
    echo "error: no Mzansi OS AMD64 ISO found. Build it first (docs/build/BUILD.md) or set MZANSI_VM_ISO." >&2
    exit 1
fi

iso_dir="$(dirname "${iso}")"
build_info="${iso_dir}/build-info.json"
expected_sha="${MZANSI_VM_EXPECTED_SHA256:-}"
if [[ -z "${expected_sha}" && -r "${build_info}" ]]; then
    expected_sha="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1], encoding="utf-8")).get("iso_sha256", ""))' "${build_info}")"
fi
if [[ -z "${expected_sha}" ]]; then
    echo "error: cannot determine expected ISO SHA-256 (missing build-info.json); set MZANSI_VM_EXPECTED_SHA256." >&2
    exit 1
fi
echo "Verifying ISO SHA-256 (${iso})..."
actual_sha="$(sha256sum "${iso}" | awk '{ print $1 }')"
if [[ "${actual_sha}" != "${expected_sha}" ]]; then
    echo "error: ISO checksum mismatch: expected ${expected_sha}, got ${actual_sha}" >&2
    exit 1
fi
echo "ISO checksum OK: ${actual_sha}"

install -d -m 0755 "${state_dir}"
rm -f "${pid_file}" "${qmp_socket}" "${qemu_log}" "${serial_log}" "${state_dir}/ovmf-vars.fd"
rm -f /tmp/mzansi-vm-serial.sock /tmp/mzansi-vm-qmp.sock

# WSLg provides an X display :0 via /tmp/.X11-unix/X0. Non-login WSL commands
# launched from Windows may not inherit DISPLAY, so supply the WSLg default.
if [[ -z "${DISPLAY:-}" && -S /tmp/.X11-unix/X0 ]]; then
    export DISPLAY=":0"
fi

qemu_args=(
    -name "Mzansi OS 0.1.0 Live (QEMU/KVM)"
    -m 3072
    -smp 2
    -boot "order=d,menu=on"
    -cdrom "${iso}"
    -netdev "user,id=net0"
    -device "virtio-net-pci,netdev=net0"
    -audiodev "none,id=snd0"
    -device "intel-hda"
    -device "hda-duplex,audiodev=snd0"
    -device "virtio-vga,xres=1280,yres=800"
    -vnc "0.0.0.0:5"
    -serial "file:${serial_log}"
    -qmp "unix:${qmp_socket},server=on,wait=off"
    -monitor none
    -accel kvm
)

gtk_enabled=0
if [[ "${vnc_only}" -eq 0 && -n "${DISPLAY:-}" && -S /tmp/.X11-unix/X0 ]]; then
    qemu_args+=(-display "gtk,gl=off,zoom-to-fit=on")
    gtk_enabled=1
else
    qemu_args+=(-display none)
fi

case "${mode}" in
    bios)
        qemu_args+=(-machine pc)
        ;;
    uefi|uefi-sb)
        if [[ "${mode}" == "uefi-sb" ]]; then
            ovmf_code="/usr/share/OVMF/OVMF_CODE_4M.secboot.fd"
            ovmf_vars_template="/usr/share/OVMF/OVMF_VARS_4M.ms.fd"
            qemu_args+=(
                -machine "q35,smm=on"
                -global "driver=cfi.pflash01,property=secure,value=on"
            )
        else
            ovmf_code="/usr/share/OVMF/OVMF_CODE_4M.fd"
            ovmf_vars_template="/usr/share/OVMF/OVMF_VARS_4M.fd"
            qemu_args+=(-machine q35)
        fi
        if [[ ! -r "${ovmf_code}" || ! -r "${ovmf_vars_template}" ]]; then
            echo "error: OVMF firmware missing (${ovmf_code} / ${ovmf_vars_template})" >&2
            exit 1
        fi
        cp "${ovmf_vars_template}" "${state_dir}/ovmf-vars.fd"
        qemu_args+=(
            -drive "if=pflash,format=raw,readonly=on,file=${ovmf_code}"
            -drive "if=pflash,format=raw,file=${state_dir}/ovmf-vars.fd"
        )
        ;;
    *)
        echo "error: unknown MZANSI_VM_MODE '${mode}' (use uefi-sb, uefi or bios)" >&2
        exit 2
        ;;
esac

print_started() {
    local pid="$1"
    echo
    echo "Mzansi OS live VM started."
    echo "  PID:            ${pid}"
    echo "  Firmware mode:  ${mode}"
    if [[ "${gtk_enabled}" -eq 1 ]]; then
        echo "  Window:         WSLg QEMU window titled 'Mzansi OS 0.1.0 Live (QEMU/KVM)'"
    fi
    echo "  VNC fallback:   localhost:5905 (no password; local development VM only)"
    echo "  ISO SHA-256:    ${actual_sha}"
    echo "  QEMU log:       ${qemu_log}"
    echo "  Serial log:     ${serial_log}"
    echo "  Stop command:   bash '${repo_root}/scripts/vm/start-mzansi-vm.sh' --stop"
    echo
    echo "Live ISO only: nothing is installed to a virtual disk; changes are lost when the VM stops."
}

if [[ "${detach}" -eq 1 ]]; then
    # Start a new session so QEMU is not killed by SIGHUP when wsl.exe returns.
    # QEMU writes its own PID via -pidfile, which is authoritative even if
    # setsid decides to fork. Do not rely on nohup: QEMU's signal setup can
    # override SIGHUP ignoring and terminate when the launching WSL command exits.
    setsid qemu-system-x86_64 "${qemu_args[@]}" -pidfile "${pid_file}" > "${qemu_log}" 2>&1 < /dev/null &
    launcher_pid=$!
    for _ in $(seq 1 40); do
        [[ -s "${pid_file}" ]] && break
        if ! kill -0 "${launcher_pid}" 2>/dev/null && [[ ! -s "${pid_file}" ]]; then
            break
        fi
        sleep 0.25
    done
    pid="$(cat "${pid_file}" 2>/dev/null || true)"
    if [[ ! "${pid}" =~ ^[0-9]+$ ]] || ! kill -0 "${pid}" 2>/dev/null; then
        echo "error: QEMU exited during startup; log:" >&2
        tail -30 "${qemu_log}" >&2 || true
        rm -f "${pid_file}"
        exit 1
    fi
    for _ in $(seq 1 20); do
        [[ -S "${qmp_socket}" ]] && break
        sleep 0.25
    done
    print_started "${pid}"
else
    echo "Starting QEMU (foreground). Press Ctrl+C in this terminal or shut down inside the VM to stop it."
    if [[ "${gtk_enabled}" -eq 1 ]]; then
        echo "A WSLg window should open; VNC fallback is available at localhost:5905."
    else
        echo "No WSLg display detected; use VNC at localhost:5905."
    fi
    exec qemu-system-x86_64 "${qemu_args[@]}"
fi
