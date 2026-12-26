#!/usr/bin/env bash
# Generate a vendored crate tree for offline Rust builds of the Mzansi OS
# system engine. The generated engine/vendor directory is not committed; the
# packaging rules (packaging/mzansi-engine/debian/rules) switch to it
# automatically when it exists.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "${repo_root}/engine"
cargo vendor --locked vendor
echo
echo "Vendored crates written to ${repo_root}/engine/vendor"
echo "Run 'cargo build --release --locked --offline' inside engine/ to build without network access."
