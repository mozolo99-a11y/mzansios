#!/usr/bin/env bash
# Build and test the Mzansi OS M1 toolchain bootstrap:
#   - Rust Cargo workspace (format, clippy, unit tests)
#   - C++/QML Qt 6 + KF6 smoke test (offscreen)
#
# Usage: bash scripts/build/verify-toolchains.sh [build-dir]
# The default build directory lives on the Linux-native builder filesystem.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
build_root="${1:-/home/mzansi/mzansi-build/toolchains}"

export CARGO_TARGET_DIR="${build_root}/rust-target"
export QT_QPA_PLATFORM=offscreen
export CTEST_OUTPUT_ON_FAILURE=1

mkdir -p "${build_root}"

echo "== Toolchain versions =="
rustc --version
cargo --version
cmake --version | head -1
ninja --version
qmake6 --version 2>/dev/null | head -1 || true

rust_version="$(rustc --version | awk '{print $2}')"
if [[ "${rust_version}" != "1.93.1" ]]; then
    echo "error: rustc ${rust_version} does not match pinned baseline 1.93.1" >&2
    exit 1
fi

echo
echo "== Rust: format =="
(
    cd "${repo_root}/engine"
    cargo fmt --all -- --check
)

echo
echo "== Rust: clippy (warnings are errors) =="
(
    cd "${repo_root}/engine"
    cargo clippy --workspace --all-targets --locked -- -D warnings
)

echo
echo "== Rust: unit tests =="
(
    cd "${repo_root}/engine"
    cargo test --workspace --locked
)

echo
echo "== C++/QML: configure (Qt 6, KF6, QML, offscreen test) =="
cmake -S "${repo_root}/desktop/toolchain-smoke" -B "${build_root}/cpp" -G Ninja \
    -DCMAKE_BUILD_TYPE=Debug

echo
echo "== C++/QML: build =="
cmake --build "${build_root}/cpp"

echo
echo "== C++/QML: test (offscreen) =="
ctest --test-dir "${build_root}/cpp" --output-on-failure --no-tests=error

echo
echo "toolchain bootstrap verification passed"
