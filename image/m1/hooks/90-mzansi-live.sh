#!/usr/bin/env bash
# Mzansi OS M1 live image configuration hook.
#
# Runs inside the target rootfs chroot after packages are installed from the
# pinned Ubuntu snapshot and the signed local Mzansi repository. It integrates
# the Mzansi live session, branding defaults, casper identity, services and
# initramfs. It is idempotent so `build_image.py --reuse-rootfs` can re-run it.
set -euo pipefail

: "${MZANSI_VERSION:?MZANSI_VERSION is required}"
: "${MZANSI_VERSION_ID:?MZANSI_VERSION_ID is required}"
: "${MZANSI_EDITION:?MZANSI_EDITION is required}"
: "${MZANSI_ARCH:?MZANSI_ARCH is required}"
: "${MZANSI_UBUNTU_SERIES:?MZANSI_UBUNTU_SERIES is required}"
: "${MZANSI_BUILD_OVERLAY:=/opt/mzansi-build-overlay}"

log() {
    printf '[mzansi-live-hook] %s\n' "$*"
}

export DEBIAN_FRONTEND=noninteractive
export LC_ALL=C

# --- 1. Release identity -----------------------------------------------------
if [[ ! -r /usr/share/mzansi/release/os-release || ! -r /usr/share/mzansi/release/issue ]]; then
    echo "error: mzansi-release identity files are missing from /usr/share/mzansi/release" >&2
    exit 1
fi
install -m 0644 /usr/share/mzansi/release/os-release /etc/os-release
install -m 0644 /usr/share/mzansi/release/issue /etc/issue
cat > /etc/lsb-release <<EOF
DISTRIB_ID=Mzansi
DISTRIB_RELEASE=${MZANSI_VERSION_ID}
DISTRIB_CODENAME=mzansi
DISTRIB_DESCRIPTION="Mzansi OS ${MZANSI_VERSION} (${MZANSI_EDITION})"
EOF
chmod 0644 /etc/lsb-release
log "applied Mzansi OS ${MZANSI_VERSION} (${MZANSI_EDITION}) release identity"

# --- 2. Live host identity and casper live user -----------------------------
printf 'mzansi-live\n' > /etc/hostname
# Provide a UTF-8 locale to SDDM/Plasma and user services without pulling in
# generated locales. C.UTF-8 is always available from glibc.
printf 'LANG=C.UTF-8\n' > /etc/default/locale
chmod 0644 /etc/default/locale
cat > /etc/hosts <<'EOF'
127.0.0.1 localhost
127.0.1.1 mzansi-live
::1 localhost ip6-localhost ip6-loopback
ff02::1 ip6-allnodes
ff02::2 ip6-allrouters
EOF

# Casper creates the live user, sets its blank live password, configures sudo
# for the live session and writes SDDM autologin on boot. FLAVOUR is set
# explicitly so casper does not derive the username from .disk/info.
#
# BUILD_SYSTEM must remain "Ubuntu" for casper 26.04: its helpers only set
# MP_QUIET="-q" for Debian/Ubuntu, and casper quotes "$MP_QUIET" in modprobe
# calls. Any other value passes an empty argument to modprobe and breaks
# overlay/cow setup. Mzansi identity is provided by /etc/os-release instead.
cat > /etc/casper.conf <<'EOF'
# Mzansi OS live session identity. Read by casper from the initramfs.
export USERNAME="mzansi"
export USERFULLNAME="Mzansi Live User"
export HOST="mzansi-live"
export BUILD_SYSTEM="Ubuntu"
export FLAVOUR="mzansi"
EOF
chmod 0644 /etc/casper.conf
log "configured casper live identity (user=mzansi, host=mzansi-live)"

# --- 3. Apply static live overlay -------------------------------------------
if [[ -d "${MZANSI_BUILD_OVERLAY}" ]]; then
    cp -a "${MZANSI_BUILD_OVERLAY}/." /
    log "applied live overlay from ${MZANSI_BUILD_OVERLAY}"
fi

# --- 3b. Pre-apply the Mzansi Plasma look-and-feel for new live users --------
# Writing LookAndFeelPackage alone does not apply a KDE look-and-feel: the
# palette and kdedefaults must be materialised. Run the real KDE tool against
# a temporary home (no session needed), then seed the result into /etc/skel so
# every casper-created live user starts with Mzansi colours and defaults.
lookandfeel_home="$(mktemp -d /tmp/mzansi-lookandfeel.XXXXXX)"
mkdir -p "${lookandfeel_home}/.config"
if env HOME="${lookandfeel_home}" \
    XDG_CONFIG_HOME="${lookandfeel_home}/.config" \
    XDG_CACHE_HOME="${lookandfeel_home}/.cache" \
    QT_QPA_PLATFORM=offscreen \
    plasma-apply-lookandfeel -a org.mzansi.desktop >/tmp/mzansi-lookandfeel.log 2>&1; then
    install -d -m 0755 /etc/skel/.config
    cp -a "${lookandfeel_home}/.config/." /etc/skel/.config/
    find /etc/skel/.config -type d -exec chmod 0755 {} +
    find /etc/skel/.config -type f -exec chmod 0644 {} +
    log "pre-applied Plasma look-and-feel org.mzansi.desktop into /etc/skel/.config"
else
    echo "warning: plasma-apply-lookandfeel failed; keeping static skel defaults (see /tmp/mzansi-lookandfeel.log)" >&2
fi
rm -rf "${lookandfeel_home}" /tmp/mzansi-lookandfeel.log

# --- 3b. Default panel layout -------------------------------------------------
# Plasma 6.6 builds the first-run panel from the defaultPanel layout template,
# not from a look-and-feel layout.js. Install the Mzansi layout as that template
# so new live users receive the custom taskbar and Mzansi Start button.
layout_source="/usr/share/plasma/look-and-feel/org.mzansi.desktop/contents/layout.js"
layout_template="/usr/share/plasma/layout-templates/org.kde.plasma.desktop.defaultPanel/contents/layout.js"
if [[ -r "${layout_source}" && -f "${layout_template}" ]]; then
    cp "${layout_source}" "${layout_template}"
    chmod 0644 "${layout_template}"
    log "installed Mzansi panel layout over the defaultPanel template"
else
    echo "warning: Mzansi panel layout source or defaultPanel template is missing" >&2
fi

# --- 3c. Default desktop shortcuts for new live users ------------------------
install -d -m 0755 /etc/skel/Desktop
for desktop_file in mzansi-start.desktop mzansi-explorer.desktop org.kde.konsole.desktop mzansi-settings.desktop; do
    if [[ -r "/usr/share/applications/${desktop_file}" ]]; then
        install -m 0755 "/usr/share/applications/${desktop_file}" "/etc/skel/Desktop/${desktop_file}"
    fi
done
log "installed default desktop shortcuts (Mzansi Start, Files, Terminal, Settings)"

# --- 4. SDDM / services ------------------------------------------------------
if [[ -x /usr/bin/sddm ]]; then
    printf '/usr/bin/sddm\n' > /etc/X11/default-display-manager
    chmod 0644 /etc/X11/default-display-manager
    ln -sf /lib/systemd/system/sddm.service /etc/systemd/system/display-manager.service
    systemctl enable sddm.service >/dev/null
    log "enabled SDDM display manager"
else
    echo "error: sddm is not installed" >&2
    exit 1
fi

for unit in NetworkManager.service systemd-resolved.service ufw.service apparmor.service; do
    if systemctl list-unit-files "${unit}" --no-legend 2>/dev/null | grep -q "^${unit}"; then
        systemctl enable "${unit}" >/dev/null 2>&1 || log "warning: could not enable ${unit}"
    fi
done
systemctl set-default graphical.target >/dev/null
log "default target: $(readlink -f /etc/systemd/system/default.target)"

# UFW policy is enabled in configuration; kernel filtering is exercised in later
# security milestones. Do not attempt to load netfilter modules in the chroot.
if [[ -f /etc/ufw/ufw.conf ]]; then
    sed -i 's/^ENABLED=.*/ENABLED=yes/' /etc/ufw/ufw.conf
fi

# --- 5. Plymouth theme -------------------------------------------------------
# Ubuntu 26.04's plymouth package does not ship plymouth-set-default-theme.
# Select the theme through plymouthd.conf, which has priority over defaults.
if [[ -r /usr/share/plymouth/themes/mzansi/mzansi.plymouth ]]; then
    install -d -m 0755 /etc/plymouth /usr/share/plymouth/themes
    cat > /etc/plymouth/plymouthd.conf <<'EOF'
# Mzansi OS Plymouth configuration (created by the M1 live image hook).
[Daemon]
Theme=mzansi
ShowDelay=0
DeviceTimeout=8
UseSimpledrm=1
EOF
    chmod 0644 /etc/plymouth/plymouthd.conf
    # The initramfs-tools plymouth hook reads the default.plymouth alternative
    # to decide which theme and binaries to include. Register the Mzansi theme
    # explicitly (Ubuntu 26.04's plymouth package has no set-default helper).
    update-alternatives \
        --install /usr/share/plymouth/themes/default.plymouth default.plymouth \
        /usr/share/plymouth/themes/mzansi/mzansi.plymouth 200 >/dev/null
    update-alternatives --set default.plymouth /usr/share/plymouth/themes/mzansi/mzansi.plymouth >/dev/null
    log "Plymouth theme mzansi registered as default.plymouth and selected"
else
    echo "error: Mzansi Plymouth theme is missing from /usr/share/plymouth/themes/mzansi" >&2
    exit 1
fi

# --- 6. Development-only live self-test timer --------------------------------
if [[ -f /etc/systemd/system/mzansi-live-selftest.timer ]]; then
    systemctl enable mzansi-live-selftest.timer >/dev/null
    log "enabled development live self-test timer"
fi

# --- 7. Initramfs ------------------------------------------------------------
# Rebuild after casper.conf, Plymouth theme and package installation so the live
# boot layer and casper scripts include the final configuration.
update-initramfs -u -k all
log "initramfs rebuild complete"
