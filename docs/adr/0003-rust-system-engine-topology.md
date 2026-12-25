# ADR-0003: Rust workspace, toolchain and service topology

- **Status:** Accepted for planning (workspace bootstrap in G1; services validated at G3–G6)
- **Date:** 2026-12-25
- **Owners:** Systems engineering, security

## Context

New system components must be written in stable Rust. Services need clear responsibilities, documented interfaces, structured logs, permission boundaries, health checks and tests. Putting every capability in one daemon or one crate would blur ownership and increase the privileged attack surface. Introducing a database server or a large desktop framework would add unnecessary footprint.

## Decision

1. **Toolchain:** pin stable Rust **1.93.1** from Ubuntu 26.04 via `rust-toolchain.toml` and the builder image. Production artifacts are built on Linux with that toolchain. Upgrading is an explicit change with tests. Dependencies are admitted only if maintained, license-compatible, free of unpatched critical advisories and justified in size; `Cargo.lock` is committed and `cargo vendor` is used for offline Debian builds and license inventory.
2. **Workspace:** a Cargo workspace under `engine/` separates pure domain/parsing crates from daemons:
   - shared: `mzansi-core` (IDs, errors, version/health types), `mzansi-ipc` (versioned D-Bus interface definitions and client types), `mzansi-client` (Rust client library), `mzansi-cli` (`mzansi` command line);
   - pure Wine/installer crates: executable/MSI detection, PE/MSI inspection, signature verification, architecture detection, compatibility checks, registry schema, shortcut/association generation, sandbox argument construction;
   - service crates: `mzansi-appd`, `mzansi-hwd`, `mzansi-pkgd`, `mzansi-secd`, `mzansi-recd`.
3. **Service boundaries and delivery milestones:**

   | Service | Bus / execution | Privilege | Owns | First delivery |
   | --- | --- | --- | --- | --- |
   | `mzansi-appd` | Session bus, per user, D-Bus activated | Unprivileged user | EXE/MSI install lifecycle, per-app Wine runtimes/prefixes, app registry, shortcuts, file associations, launch, repair, backup | M4 |
   | `mzansi-hwd` | System bus, dedicated unprivileged service user | No root | Hardware inventory and capability/health reporting; fwupd delegation | M3 |
   | `mzansi-pkgd` | System bus, systemd activated | Root service with polkit on mutations | APT/Mzansi repository/Flatpak catalogue and transactions, update checks/history, requesting pre-update snapshots | M3 |
   | `mzansi-secd` | System bus, systemd activated | Root service with polkit on changes | Security posture and audit views (UFW, AppArmor, LUKS, Secure Boot, permissions, security updates), recommendations, explicit confirmations | M3 |
   | `mzansi-recd` | System bus, systemd activated | Root service with polkit on mutations | Btrfs root snapshots, backup/restore, boot repair, recovery USB creation, diagnostics, recovery logs | M5; completed/validated with recovery media in M6 |

4. **No reimplementation of standard services.** Display, audio, networking, Bluetooth, printers, power, accounts and firmware use existing services and KDE KCMs. Mzansi services aggregate or orchestrate; they do not replace NetworkManager, PipeWire, BlueZ, UPower, UDisks2, fwupd or systemd.
5. **Runtime model:** Tokio is used in daemons and clients where concurrent I/O or cancellation benefits. Pure parsers and policy logic stay synchronous and independently testable. Long-running subprocesses are wrapped with deadlines, cancellation, captured output and no shell interpolation. CPU-heavy parsing runs off async executor threads.
6. **Storage and state:**
   - compatibility database: signed, read-only artifact installed under `/usr/share/mzansi/compat/`;
   - per-user application registry: SQLite database under `~/.local/share/mzansi/` with schema migrations and `0700`/`0600` permissions, accessed only by `mzansi-appd`;
   - per-user prefixes: `~/.local/share/mzansi/apps/<app-id>/prefix`;
   - system configuration: `/etc/mzansi/`; service state: `/var/lib/mzansi/`; runtime files: `/run/mzansi/` with tmpfs and least privilege;
   - logs: structured `tracing` events to systemd journal, with stable fields (service, version, operation/correlation id, error code) and no secrets.
   - No database server is introduced.
7. **Uniform service contract:** each daemon has a responsibility document, D-Bus interface specification, systemd unit with sandboxing and watchdog, polkit action list (if privileged), AppArmor profile (if beneficial), health method, `mzansi` CLI access for diagnostics, unit tests, D-Bus integration tests and failure-mode tests. A service failure must leave the desktop and user files unaffected.

## Consequences

- Five focused services mean more packaging and interface work than one daemon, but each privilege boundary and failure domain is explicit.
- `mzansi-appd` can be killed or removed without affecting the Plasma desktop; `mzansi-pkgd`/`mzansi-recd` failures affect installs/updates/recovery, not file access.
- Cross-service operations (for example pkgd asking recd for a snapshot) use versioned D-Bus calls and must degrade explicitly if the peer is unavailable.
- Pure crates enable parser fuzzing and property tests without starting a service.

## Alternatives considered

- **Single privileged `mzansid` daemon:** rejected; too much blast radius and violates separation of responsibilities.
- **All services unprivileged with no privileged helpers:** insufficient for APT, firewall, snapshot and boot operations; a narrow polkit-checked service boundary is required.
- **Microservices per operation:** rejected; excessive process count and latency for a desktop OS.
- **PackageKit-only / custom package engine:** evaluate PackageKit/libapt reuse in M3 before writing APT transaction code; do not silently pass raw user arguments to APT.

## Validation and exit gates

- G1: workspace compiles, lints and passes tests in the pinned builder; a Linux-built Rust binary is included as a development package only if needed for the image; no Mzansi product service is claimed yet.
- G3: service framework, D-Bus/polkit tests, health/watchdog checks, structured logs, dependency/license checks, failure-mode tests and packaging.
- G4/G5/G6: `mzansi-appd`, `mzansi-recd` and their integrations meet their milestone acceptance criteria.
