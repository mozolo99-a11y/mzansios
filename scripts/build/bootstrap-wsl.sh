#!/usr/bin/env bash
# Bootstrap the Ubuntu 26.04 WSL2 builder for Mzansi OS Milestone 1.
#
# Run as root inside the WSL2 Ubuntu 26.04 distribution:
#   sudo bash scripts/build/bootstrap-wsl.sh
#
# The script is idempotent: it installs pinned Ubuntu 26.04 archive packages and
# creates a non-root builder account/work directory. It does not clone secrets,
# create signing keys, or build images.
set -euo pipefail

if [[ "${EUID}" -ne 0 ]]; then
    echo "error: run as root inside WSL2 (sudo bash $0)" >&2
    exit 1
fi

if [[ ! -r /etc/os-release ]]; then
    echo "error: /etc/os-release not found" >&2
    exit 1
fi

# shellcheck disable=SC1091
source /etc/os-release

if [[ "${ID:-}" != "ubuntu" || "${VERSION_CODENAME:-}" != "resolute" ]]; then
    echo "error: expected Ubuntu 26.04 'resolute'; found ID=${ID:-?} VERSION_CODENAME=${VERSION_CODENAME:-?}" >&2
    exit 1
fi

if [[ "$(dpkg --print-architecture)" != "amd64" ]]; then
    echo "error: this builder bootstrap targets amd64 builders" >&2
    exit 1
fi

export DEBIAN_FRONTEND=noninteractive

apt-get update

# Keep this list explicit. Exact resolved versions are recorded by the image
# build lock/manifest rather than hard-coded here.
apt-get install -y --no-install-recommends \
    adduser \
    apt-utils \
    build-essential \
    ca-certificates \
    cargo \
    casper \
    cmake \
    curl \
    debhelper \
    debootstrap \
    devscripts \
    dosfstools \
    dpkg-dev \
    efibootmgr \
    extra-cmake-modules \
    flatpak \
    gnupg \
    grub-common \
    grub-efi-amd64-bin \
    grub-efi-amd64-signed \
    grub-pc-bin \
    grub2-common \
    isolinux \
    kmod \
    libkf6config-dev \
    libkf6coreaddons-dev \
    liblayershellqtinterface-dev \
    libqt6svg6 \
    librsvg2-bin \
    live-build \
    mmdebstrap \
    mtools \
    ninja-build \
    os-prober \
    ovmf \
    parted \
    pkg-config \
    python3-venv \
    qemu-system-gui \
    qemu-system-x86 \
    qemu-utils \
    qt6-base-dev \
    qt6-declarative-dev \
    qt6-l10n-tools \
    qt6-qpa-plugins \
    qt6-svg-dev \
    qt6-tools-dev \
    qml6-module-qtqml-workerscript \
    qml6-module-qttest \
    qml6-module-qtquick \
    qml6-module-qtquick-controls \
    qml6-module-qtquick-layouts \
    qml6-module-qtquick-window \
    rsync \
    rust-clippy \
    rustc \
    rustfmt \
    shellcheck \
    shim-signed \
    squashfs-tools \
    syslinux-common \
    syslinux-efi \
    xorriso

if ! id -u mzansi >/dev/null 2>&1; then
    useradd --create-home --shell /bin/bash --comment "Mzansi OS Builder" mzansi
    echo "created non-root builder account: mzansi"
fi

install -d -o mzansi -g mzansi -m 0755 /home/mzansi/mzansi-build

echo "bootstrap complete: Ubuntu ${VERSION_ID} ${VERSION_CODENAME} builder packages installed"
echo "next: bash scripts/build/check-environment.sh"
