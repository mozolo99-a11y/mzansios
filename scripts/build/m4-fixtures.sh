#!/usr/bin/env bash
# Build the in-project M4 installer fixtures (NSIS EXE and WiX/wixl MSI).
# These are original test payloads created by the Mzansi OS project; no
# third-party or Microsoft binaries are included.
#
# Requirements (builder host): nsis (makensis), wixl + wixl-data.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
src="${repo_root}/fixtures/m4/src"
dist="${repo_root}/fixtures/m4/dist"
# makensis/wixl run on Linux; build in a native temp directory so Windows
# filesystem permissions do not interfere.
work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
cp -a "${src}/." "${work}/"

install -d "${dist}"

echo "== Building NSIS EXE fixture =="
makensis -V2 -NOCD -DOUTFILE="${work}/mzansi-demo-setup.exe" -DPAYLOAD="${work}/payload.txt" "${work}/demo.nsi"
install -m 0644 "${work}/mzansi-demo-setup.exe" "${dist}/mzansi-demo-setup.exe"

echo "== Building WiX MSI fixture =="
wixl -v -o "${work}/mzansi-demo.msi" "${work}/demo.wxs"
install -m 0644 "${work}/mzansi-demo.msi" "${dist}/mzansi-demo.msi"

echo "== Fixtures =="
ls -l "${dist}"
sha256sum "${dist}/mzansi-demo-setup.exe" "${dist}/mzansi-demo.msi"
