# M8.5 Wine / Windows-application compatibility research (initial notes)

**Date:** 2026-12-27  
**Status:** Started at the architecture-gating level only. **No ARM64 Windows application is supported or claimed.** No x86/x64 translation layer has been evaluated or integrated. G8 is not met.

## 1. What the engine already enforces

| Control | Location | Behaviour on ARM64 |
| --- | --- | --- |
| Host architecture identifier | `engine/crates/mzansi-appd/src/runtime.rs` `host_architecture()` | `x86_64` → `amd64`; `aarch64` → `arm64` |
| Application architecture gate | `engine/crates/mzansi-appd/src/service.rs` `architecture_supported()` | `amd64` accepts `x86`, `x64`, `any`; `arm64` accepts only `arm64`, `any`; any other host returns false. x86/x64 Windows binaries are refused on arm64 |
| Runtime compatibility | `runtime.rs` `discover_runtimes()` / `default_runtime()` / `find_runtime()` | A runtime is usable only when `manifest.host_architecture == host_arch` and installed. With only the amd64 runtime present on arm64, `default_runtime()` is `None` → `Runtimes` reports `default_runtime_id = null` and installs fail closed |
| Wine runtime package | `packaging/mzansi-wine-runtime/debian/control` + `runtime.json` | Package is `Architecture: amd64`, depends on amd64 `wine64`/`libwine`, manifest id `wine-10.0-amd64` with `host_architecture: amd64`. There is **no arm64 Wine runtime package** |
| Compatibility database | `engine/crates/mzansi-compat/src/lib.rs` | Entries carry both `architecture` (`x86`, `x64`, `arm64`, `any`) and `host_architecture` (`amd64` or `arm64`). Validation rejects other values; lookup requires `entry.host_architecture == host_architecture` and architecture/type/hash match, so amd64 ratings can never be reused on arm64. Database is currently empty (everything `untested`) |

### Tests

- New host-architecture-agnostic unit test `architecture_gating_is_keyed_by_host_architecture` (`mzansi-appd/src/service.rs`) asserts amd64/arm64/unsupported-host combinations, including `architecture_supported("arm64", "x86") == false` and `architecture_supported("arm64", "x64") == false`.
- The x86-fixture D-Bus integration test (`mzansi-appd/tests/dbus_service.rs`) is now `cfg(target_arch = "x86_64")`: on aarch64 the engine correctly reports the amd64 Wine runtime as incompatible and `default_runtime_id = null`. aarch64 workspace test run: 101 passed, 0 failed, 1 ignored (`docs/testing/evidence/m8/aarch64-workspace-tests.log`).

## 2. ARM64 Windows compatibility gaps

1. **ARM64 Windows binaries and fixtures:** no original ARM64 PE EXE/MSI fixtures exist in `fixtures/`; only x86 NSIS EXE / WiX MSI fixtures exist.
2. **ARM64 Wine runtime:** Wine is packaged only as `wine-10.0-amd64` using Ubuntu amd64 `wine64`/`libwine`. An arm64 runtime manifest/package (Wine built for arm64 running ARM64 Windows binaries) would be a separate package and compatibility record; nothing has been built or tested.
3. **x86/x64 Windows apps on ARM64:** would require a tested user-mode x86/x64 translation layer combined with Wine (for example FEX-Emu or box64 class projects). No evaluation, packaging, security review or test has been performed; this is explicitly untested and unsupported.
4. **Compatibility DB:** no ARM64 entries; no cross-architecture rating reuse is allowed by the schema and none is present.
5. **Software Centre / App Installer UX arch handling:** M5.2 Software Centre is not built; App Installer inspection already reports `architecture_supported` from the host architecture, but there is no dedicated ARM64 UI flow or Software Centre filter yet. Requirement for M8.5: hide/block untested architectures with clear explanation and never show amd64 Wine/compat ratings on arm64.

## 3. Next steps (time-boxed evaluation)

1. Add original ARM64 Windows test fixtures (small in-project PE EXE/MSI built with the existing MinGW/wixl toolchains if an aarch64-w64-mingw32 toolchain is available, or document absence honestly).
2. Evaluate whether an arm64 Wine runtime package can be produced from Ubuntu ports/archive or source; if not, record ARM64 Windows compatibility as unsupported with the explicit reason.
3. Time-boxed evaluation of x86/x64 translation options (FEX-Emu/box64 class): packaging, Bubblewrap compatibility, security model, performance, and whether it can stay inside the existing per-app sandbox. No integration without evidence and security review.
4. Extend `mzansi-compat` tests to cover architecture-keyed lookups explicitly (amd64 entry never matches arm64 host; arm64 entry never matches amd64 host).
5. Keep Software Centre/App Installer arch messaging aligned with the engine's `architecture_supported` and `runtimes` output once M5.2 exists.
