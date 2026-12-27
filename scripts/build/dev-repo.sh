#!/usr/bin/env bash
# Build the Mzansi OS M1 development Debian packages and signed local APT
# repository. Run as the non-root builder account (for example `mzansi`).
#
# The archive key generated here is explicitly a NON-PRODUCTION development
# key. It lives outside the repository under ~/.config/mzansi/dev-gnupg.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# shellcheck source=../../image/m1/build.env
source "${repo_root}/image/m1/build.env"

build_root="${MZANSI_BUILD_ROOT:-${MZANSI_BUILD_ROOT_DEFAULT}}"
repo_dir="${build_root}/repo"
work_dir="${build_root}/repo-work"
gnupg_home="${MZANSI_DEV_GNUPGHOME:-${HOME}/.config/mzansi/dev-gnupg}"
key_uid="${MZANSI_DEV_KEY_UID:-Mzansi OS Development Archive (NON-PRODUCTION) <dev-archive@mzansi.invalid>}"
keyring="${work_dir}/mzansi-archive-keyring.gpg"
packages=("mzansi-release" "mzansi-theme" "mzansi-start" "mzansi-settings" "mzansi-explorer" "mzansi-app-installer" "mzansi-recovery" "mzansi-calamares" "mzansi-engine" "mzansi-wine-runtime" "mzansi-testpkg")

if [[ "${EUID}" -eq 0 && "${MZANSI_ALLOW_ROOT:-0}" != "1" ]]; then
    echo "error: run dev-repo.sh as the non-root builder account (for example: su - mzansi -c '...')" >&2
    echo "       set MZANSI_ALLOW_ROOT=1 only for controlled CI use" >&2
    exit 1
fi

for required in dpkg-buildpackage apt-ftparchive gpg gzip sed; do
    if ! command -v "${required}" >/dev/null 2>&1; then
        echo "error: required command not found: ${required}" >&2
        exit 1
    fi
done

install -d -m 0700 "${gnupg_home}"
install -d -m 0755 "${work_dir}"

echo "== Development archive key (NON-PRODUCTION) =="
if ! gpg --batch --homedir "${gnupg_home}" --list-secret-keys --with-colons "${key_uid}" 2>/dev/null | grep -q '^sec:'; then
    echo "generating development signing key in ${gnupg_home}"
    gpg --batch --homedir "${gnupg_home}" --pinentry-mode loopback --passphrase '' \
        --quick-generate-key "${key_uid}" rsa4096 sign 1y
else
    echo "reusing existing development signing key in ${gnupg_home}"
fi

fingerprint="$(gpg --batch --homedir "${gnupg_home}" --list-keys --with-colons "${key_uid}" \
    | awk -F: '$1 == "fpr" { print $10; exit }')"
if [[ -z "${fingerprint}" ]]; then
    echo "error: could not determine development key fingerprint" >&2
    exit 1
fi
export_public_key() {
    gpg --batch --homedir "${gnupg_home}" --export "${fingerprint}" > "$1"
}
export_public_key "${keyring}"
if [[ ! -s "${keyring}" ]]; then
    echo "error: exported public keyring is empty" >&2
    exit 1
fi
printf '%s\n' "${fingerprint}" > "${work_dir}/MZANSI_DEV_KEY_FINGERPRINT"
echo "development key fingerprint: ${fingerprint} (NOT a production key)"

echo
echo "== Preparing signed repository tree =="
rm -rf -- "${repo_dir}"
rm -rf -- "${work_dir}/pkgbuild"
install -d -m 0755 \
    "${repo_dir}/pool/main" \
    "${repo_dir}/dists/${MZANSI_REPO_SUITE}/${MZANSI_REPO_COMPONENT}/binary-${MZANSI_ARCH}" \
    "${work_dir}/pkgbuild"

render_templates() {
    local stage="$1"
    local output_dir="$stage/rootfs/usr/share/mzansi/release"
    install -d -m 0755 "${output_dir}"
    local template
    for template in "${stage}"/templates/*.in; do
        [[ -e "${template}" ]] || continue
        local output_name
        output_name="$(basename "${template}" .in)"
        sed \
            -e "s/@VERSION@/${MZANSI_VERSION}/g" \
            -e "s/@VERSION_ID@/${MZANSI_VERSION_ID}/g" \
            -e "s/@EDITION@/${MZANSI_EDITION}/g" \
            "${template}" > "${output_dir}/${output_name}"
        chmod 0644 "${output_dir}/${output_name}"
    done
}

build_package() {
    local pkg="$1"
    local stage="${work_dir}/pkgbuild/${pkg}"
    rm -rf -- "${stage}"
    install -d -m 0755 "${stage}"
    cp -a "${repo_root}/packaging/${pkg}/." "${stage}/"
    chmod +x "${stage}/debian/rules"

    local package_version
    package_version="$(dpkg-parsechangelog -l "${stage}/debian/changelog" -S Version)"
    if [[ "${package_version}" != "${MZANSI_VERSION}" ]]; then
        echo "error: ${pkg} changelog version ${package_version} != MZANSI_VERSION ${MZANSI_VERSION}" >&2
        exit 1
    fi

    case "${pkg}" in
        mzansi-release)
            render_templates "${stage}"
            install -d -m 0755 "${stage}/rootfs/usr/share/keyrings"
            install -m 0644 "${keyring}" "${stage}/rootfs/usr/share/keyrings/mzansi-archive-keyring.gpg"
            ;;
        mzansi-theme)
            bash "${repo_root}/scripts/build/render-branding.sh" "${stage}/rootfs"
            ;;
        mzansi-start)
            install -d -m 0755 "${stage}/src"
            cp -a "${repo_root}/desktop/mzansi-start/." "${stage}/src/"
            ;;
        mzansi-settings)
            install -d -m 0755 "${stage}/src"
            cp -a "${repo_root}/desktop/mzansi-settings/." "${stage}/src/"
            ;;
        mzansi-explorer)
            install -d -m 0755 "${stage}/src"
            cp -a "${repo_root}/desktop/mzansi-explorer/." "${stage}/src/"
            ;;
        mzansi-app-installer)
            install -d -m 0755 "${stage}/src"
            cp -a "${repo_root}/desktop/mzansi-app-installer/." "${stage}/src/"
            ;;
        mzansi-recovery)
            install -d -m 0755 "${stage}/src"
            cp -a "${repo_root}/desktop/mzansi-recovery/." "${stage}/src/"
            ;;
        mzansi-engine)
            # The Rust workspace is copied next to the Debian packaging tree;
            # debian/rules builds all crates and installs the binary packages.
            # Never copy host build artefacts (engine/target can be many GiB
            # and is unused because debian/rules sets CARGO_TARGET_DIR=build).
            tar -C "${repo_root}/engine" --exclude=./target --exclude=./.cargo -cf - . \
                | tar -C "${stage}" -xf -
            ;;
        mzansi-wine-runtime|mzansi-testpkg|mzansi-calamares)
            # Static packaging trees (debian/ + rootfs/ + optional data/) are copied as-is.
            ;;
        *)
            echo "error: no staged build recipe for package ${pkg}" >&2
            exit 1
            ;;
    esac

    # The source tree lives on a Windows filesystem where files can carry
    # synthetic executable permissions. Normalise package payloads so local
    # configuration and theme data are never installed world-writable/executable.
    if [[ -d "${stage}/rootfs" ]]; then
        find "${stage}/rootfs" -type d -exec chmod 0755 {} +
        find "${stage}/rootfs" -type f -exec chmod 0644 {} +
    fi

    echo "building ${pkg} ${package_version}"
    (
        cd "${stage}"
        dpkg-buildpackage -us -uc -b
    )

    local binaries=("${pkg}")
    if [[ "${pkg}" == "mzansi-engine" ]]; then
        binaries=("mzansi-hwd" "mzansi-secd" "mzansi-pkgd" "mzansi-cli" "mzansi-appd" "mzansi-recd")
    fi
    local binary deb found
    for binary in "${binaries[@]}"; do
        found=0
        for deb in "${work_dir}/pkgbuild/${binary}_"*.deb; do
            [[ -e "${deb}" ]] || continue
            local letter="${binary:0:1}"
            install -d -m 0755 "${repo_dir}/pool/main/${letter}/${binary}"
            install -m 0644 "${deb}" "${repo_dir}/pool/main/${letter}/${binary}/"
            found=$((found + 1))
        done
        if [[ "${found}" -ne 1 ]]; then
            echo "error: expected exactly one built .deb for ${binary}, found ${found}" >&2
            exit 1
        fi
    done
}

for package in "${packages[@]}"; do
    build_package "${package}"
done

echo
echo "== Publishing signed APT metadata =="
install -m 0644 "${keyring}" "${repo_dir}/mzansi-archive-keyring.gpg"
(
    cd "${repo_dir}"
    suite_dir="dists/${MZANSI_REPO_SUITE}"
    component_dir="${suite_dir}/${MZANSI_REPO_COMPONENT}/binary-${MZANSI_ARCH}"
    apt-ftparchive packages pool > "${component_dir}/Packages"
    gzip -9 -n -c "${component_dir}/Packages" > "${component_dir}/Packages.gz"

    apt-ftparchive \
        -o "APT::FTPArchive::Release::Origin=Mzansi OS" \
        -o "APT::FTPArchive::Release::Label=Mzansi OS Development" \
        -o "APT::FTPArchive::Release::Suite=${MZANSI_REPO_SUITE}" \
        -o "APT::FTPArchive::Release::Codename=${MZANSI_REPO_SUITE}" \
        -o "APT::FTPArchive::Release::Architectures=${MZANSI_ARCH}" \
        -o "APT::FTPArchive::Release::Components=${MZANSI_REPO_COMPONENT}" \
        -o "APT::FTPArchive::Release::Description=Mzansi OS development archive signed with a NON-PRODUCTION key" \
        release "${suite_dir}" > "${suite_dir}/Release.tmp"
    mv "${suite_dir}/Release.tmp" "${suite_dir}/Release"
    rm -f "${suite_dir}/InRelease" "${suite_dir}/Release.gpg"
    gpg --batch --homedir "${gnupg_home}" --pinentry-mode loopback --passphrase '' \
        --clearsign --output "${suite_dir}/InRelease" "${suite_dir}/Release"
    gpg --batch --homedir "${gnupg_home}" --pinentry-mode loopback --passphrase '' \
        --armor --detach-sign --output "${suite_dir}/Release.gpg" "${suite_dir}/Release"
)

echo
echo "development repository ready: ${repo_dir}"
echo "  suite: ${MZANSI_REPO_SUITE}"
echo "  key fingerprint: ${fingerprint}"
find "${repo_dir}/pool" -type f -name '*.deb' -printf '  package: %P\n' | sort
