#!/usr/bin/env bash
# Build the in-project M4 installer fixtures (NSIS EXE and WiX/wixl MSI) and
# the tiny original Windows demo executables they install.
# These are original test payloads created by the Mzansi OS project; no
# third-party or Microsoft binaries are included.
#
# Requirements:
#   - NSIS (makensis), wixl + wixl-data (msitools)
#   - MinGW-w64 cross compilers: i686-w64-mingw32-gcc, x86_64-w64-mingw32-gcc
#     (Debian/Ubuntu packages gcc-mingw-w64-i686 and gcc-mingw-w64-x86-64)
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
src="${repo_root}/fixtures/m4/src"
dist="${repo_root}/fixtures/m4/dist"
# makensis/wixl/mingw run on Linux; build in a native temp directory so Windows
# filesystem permissions do not interfere.
work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
cp -a "${src}/." "${work}/"

install -d "${dist}"

echo "== Building original Windows demo executables with MinGW-w64 =="
i686-w64-mingw32-gcc -Os -s -mwindows -o "${work}/mzansi-demo-app.exe" "${work}/demo-app.c" -lws2_32
x86_64-w64-mingw32-gcc -Os -s -mwindows -o "${work}/mzansi-msi-app.exe" "${work}/demo-app.c" -lws2_32
install -m 0644 "${work}/mzansi-demo-app.exe" "${dist}/mzansi-demo-app.exe"
install -m 0644 "${work}/mzansi-msi-app.exe" "${dist}/mzansi-msi-app.exe"

echo "== Building NSIS EXE fixture =="
makensis -V2 -NOCD -DOUTFILE="${work}/mzansi-demo-setup.exe" -DPAYLOAD="${work}/payload.txt" -DAPPSOURCE="${work}" "${work}/demo.nsi"
install -m 0644 "${work}/mzansi-demo-setup.exe" "${dist}/mzansi-demo-setup.exe"

echo "== Building WiX MSI fixture =="
wixl -v -D MSIAPPSOURCE="${work}/mzansi-msi-app.exe" -o "${work}/mzansi-demo.msi" "${work}/demo.wxs"
install -m 0644 "${work}/mzansi-demo.msi" "${dist}/mzansi-demo.msi"

echo "== Building slow NSIS fixture (cancellation/timeout tests) =="
makensis -V2 -NOCD -DOUTFILE="${work}/mzansi-slow-setup.exe" -DAPPSOURCE="${work}" "${work}/slow.nsi"
install -m 0644 "${work}/mzansi-slow-setup.exe" "${dist}/mzansi-slow-setup.exe"

echo "== Fixtures =="
ls -l "${dist}"
sha256sum "${dist}/mzansi-demo-app.exe" "${dist}/mzansi-msi-app.exe" "${dist}/mzansi-demo-setup.exe" "${dist}/mzansi-demo.msi" "${dist}/mzansi-slow-setup.exe"
