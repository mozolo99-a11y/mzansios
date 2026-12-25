# ADR-0001: Ubuntu 26.04 LTS AMD64 as the first base

- **Status:** Accepted for planning (validated at gate G1)
- **Date:** 2026-12-25
- **Owners:** Distribution architecture, release engineering

## Context

Mzansi OS must be an independently branded, installable distribution that preserves Ubuntu's hardware support, package management and security maintenance. It must not replace the Linux foundation with a custom kernel. The inspected environment already runs Ubuntu 26.04 LTS, whose archive provides Plasma 6.6, Calamares 3.3, Wine 10, Qt 6.10, KF6, Rust 1.93 and image-building tools.

## Decision

1. Use **Ubuntu 26.04 LTS ("Resolute Raccoon")** as the foundation for the first production target, **AMD64**.
2. Keep Ubuntu's kernel, systemd, APT/dpkg, NetworkManager, PipeWire, BlueZ, UFW, fwupd and other core infrastructure. Mzansi adds or configures packages; it does not replace them.
3. For Secure Boot, use the Canonical-signed `shim` → GRUB → Ubuntu kernel chain unmodified. Apply Mzansi branding through boot configuration, Plymouth, SDDM and desktop presentation until a separately signed Mzansi chain exists.
4. Pin release builds to a timestamped Ubuntu archive snapshot (or a mirrored equivalent) and record resolved package versions.
5. Treat a later Ubuntu LTS as a planned rebase, not an automatic rolling change.

## Consequences

- Mzansi inherits Ubuntu's hardware enablement and archive security updates, but is dependent on Canonical's archive and signing infrastructure for those packages.
- Mzansi cannot claim that its boot binaries are Mzansi-signed while using the Canonical chain.
- Package availability was observed on 2026-12-25; availability alone does not prove compatibility. Each component needs the validation tasks in the plan.
- Archive snapshots and snapshot-service availability must be verified in Milestone 1.

## Alternatives considered

- **Debian unstable/testing as a base:** more control, but weaker LTS and hardware-enablement alignment, and more integration burden.
- **A custom kernel or from-scratch distribution:** rejected by the project requirements and would create unsustainable maintenance.
- **Ubuntu 24.04 LTS:** viable fallback only if 26.04 validation fails; older desktop and installer components would then need re-baselining.

## Validation and exit gates

Gate G1/F1–F7 in the [Ubuntu Foundation](../foundation/UBUNTU_FOUNDATION.md) document: snapshot resolution, hybrid ISO boot under UEFI with Secure Boot on/off and BIOS, Plasma live session, networking/audio, signed test repository consumption, KVM confirmation, package delta and SBOM.
