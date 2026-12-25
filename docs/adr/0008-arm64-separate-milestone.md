# ADR-0008: ARM64 as a separate build, compatibility and validation track

- **Status:** Accepted for planning (validated at gate G8)
- **Date:** 2026-12-25
- **Owners:** Release engineering, hardware enablement, compatibility engineering

## Context

Mzansi OS targets AMD64 and ARM64, but ARM64 computers are not interchangeable: firmware, boot chain, GPU, Wi-Fi/Bluetooth, power management and device trees vary by SoC and board. Wine on ARM64 has different capabilities from Wine on AMD64, and running x86/x64 Windows applications on ARM64 requires an additional translation path that must be researched and tested rather than assumed. The AMD64 target must not be delayed by these unknowns.

## Decision

1. **AMD64 is the first production target.** ARM64 is Milestone 8, built only after the AMD64 foundation, desktop, engine, compatibility, installer and release process are validated. Limited ARM64 build-environment preparation may be scheduled earlier, but no ARM64 artifact is advertised before G8.
2. **Separate outputs.** ARM64 has its own root filesystem build, package builds/repository suites, ISO/recovery artifacts, checksums/signatures, SBOMs and test reports. An AMD64 artifact never implies an ARM64 artifact.
3. **Generic UEFI ARM64 first.** The initial ARM64 image targets UEFI-bootable ARM64 systems with validated firmware. Device-specific images (for example, boards needing U-Boot/device trees) are separate profiles with their own validation, not hidden inside a generic ISO.
4. **Hardware compatibility profiles.** Each supported device class has a documented profile (firmware, boot method, graphics, networking, storage, known gaps, test evidence). Firmware comes from Ubuntu packages or vendor-provided, legally redistributable firmware; no closed firmware is silently bundled.
5. **Wine honesty.** On ARM64, only Windows binaries whose architecture is supported by the tested runtime/translation stack are offered. x86/x64 execution through translation layers (for example FEX/Box64/Wine WOW64 variants) is evaluated in a time-boxed M8 spike. No claim is made that Wine automatically supports all x86/x64 Windows applications on ARM64, and no compatibility rating crosses architectures: every entry and test is keyed by host architecture.
6. **Native build and test.** Preferred ARM64 build/test is native ARM64 hardware or an ARM64 CI runner/VM. QEMU TCG aarch64 is useful for boot smoke tests only; physical-device validation is mandatory before release claims.
7. **Desktop and services parity where supportable.** KDE Plasma, Mzansi services and Mzansi applications are built and tested for ARM64. Features whose upstream components do not support ARM64 are reported as unavailable rather than stubbed.
8. **Release naming:** ARM64 images use the same versioning policy only when their own gates pass; synchronized `1.0.0` naming is not automatic.

## Consequences

- AMD64 1.0.0 can ship without ARM64 and without implying ARM64 support.
- ARM64 needs separate hardware access and CI resources; availability of those resources is a project risk tracked in the plan.
- Compatibility database, Software Centre and installer must be architecture-aware from the start, even while only AMD64 is enabled.
- Cross-compilation alone is insufficient; package and boot testing happen in ARM64 environments.

## Alternatives considered

- **Ship one "multi-arch" ISO:** rejected; boot firmware, kernel and device support do not generalize cleanly.
- **Treat ARM64 as equivalent to AMD64 with a different package architecture only:** rejected; ignores firmware/graphics/networking and Wine translation differences.
- **Promise x86/x64 Windows app support via Wine on ARM64 from day one:** rejected as unverified and likely misleading.

## Validation and exit gates

Gate G8 requires: ARM64 build pipeline from clean checkout; UEFI boot on QEMU and at least the selected physical device classes; Plasma session, networking, audio, graphics (where supported), storage, installer, recovery, services and Mzansi apps tested; ARM64 package repository with signed metadata; SBOM/licenses; performance measurements; documented hardware compatibility profiles; honest Wine/translation coverage with arch-specific compatibility entries; signed release artifacts.
