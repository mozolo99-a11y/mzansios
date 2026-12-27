#!/usr/bin/env bash
# Mzansi OS M7.3 CI entry point: repeatable source and quality checks.
#
# Usage: scripts/ci/run-checks.sh [--skip-rust] [--artifacts=<build-out-dir>]
#
# This runs the fast checks available on the builder: Python unit tests,
# ShellCheck (when installed), Rust format/lint/tests, and optional artifact
# verification when --artifacts points at a build output directory.
# It does NOT substitute for the VM suites (tests/vm), a clean-from-empty
# rebuild/reproducibility comparison, performance benchmarks, or signing.
set -uo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
skip_rust=0
artifacts=""

for arg in "$@"; do
    case "$arg" in
        --skip-rust) skip_rust=1 ;;
        --artifacts=*) artifacts="${arg#*=}" ;;
        -h|--help)
            sed -n '2,9p' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        *)
            echo "error: unknown option: $arg" >&2
            exit 2
            ;;
    esac
done

fail=0
run_step() {
    local name="$1"
    shift
    echo "=== $name ==="
    if "$@"; then
        echo "PASS: $name"
    else
        echo "FAIL: $name"
        fail=1
    fi
}

python_unit_tests() {
    cd "$repo_root" && python3 -m unittest discover -s tests/unit -v
}

shellcheck_scripts() {
    if ! command -v shellcheck >/dev/null 2>&1; then
        echo "SKIP: shellcheck not installed"
        return 0
    fi
    shellcheck -S warning \
        "$repo_root"/scripts/build/*.sh \
        "$repo_root"/scripts/vm/*.sh \
        "$repo_root"/scripts/ci/*.sh
}

rust_format() {
    cd "$repo_root/engine" && cargo fmt --all --check
}

rust_clippy() {
    cd "$repo_root/engine" && cargo clippy --workspace --all-targets -- -D warnings
}

rust_tests() {
    cd "$repo_root/engine" && cargo test --workspace
}

verify_artifacts() {
    python3 "$repo_root/tools/mzansi_image/verify_artifacts.py" "$artifacts"
}

echo "Mzansi OS checks started: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "Repository: $repo_root"
run_step "Python unit tests" python_unit_tests
run_step "ShellCheck (warning severity)" shellcheck_scripts
if [[ "$skip_rust" -eq 0 ]]; then
    run_step "Rust formatting" rust_format
    run_step "Rust clippy (-D warnings)" rust_clippy
    run_step "Rust workspace tests" rust_tests
else
    echo "=== Rust checks skipped (--skip-rust) ==="
fi
if [[ -n "$artifacts" ]]; then
    run_step "Artifact verification ($artifacts)" verify_artifacts
fi

if [[ "$fail" -eq 0 ]]; then
    echo "RESULT: PASS"
else
    echo "RESULT: FAIL"
fi
exit "$fail"
