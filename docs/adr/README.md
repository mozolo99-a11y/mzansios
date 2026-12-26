# Architecture Decision Records

Architecture Decision Records (ADRs) capture decisions that are costly to reverse or that constrain several milestones. They are short, dated and version-controlled.

## Status vocabulary

- **Proposed** — under evaluation; not a commitment.
- **Accepted for planning** — the chosen baseline; implementation must validate the stated gates before it is treated as proven.
- **Accepted** — implemented and validated against its gates.
- **Superseded** — replaced by a later ADR; the old record is kept.

"Accepted for planning" is deliberate: no ADR below claims that a feature has been built or tested.

## Index

| ADR | Decision | Status |
| --- | --- | --- |
| [0001](0001-ubuntu-2604-lts-base.md) | Ubuntu 26.04 LTS AMD64 as the first base | Accepted for planning |
| [0002](0002-kde-plasma-6-shell-foundation.md) | Extend KDE Plasma 6 rather than replace the shell | Accepted for planning |
| [0003](0003-rust-system-engine-topology.md) | Rust workspace, toolchain and service topology | Accepted for planning |
| [0004](0004-dbus-polkit-privilege-boundary.md) | D-Bus + polkit privilege boundary and no shell from QML | Accepted for planning |
| [0005](0005-wine-per-app-isolation.md) | Signed Wine runtimes with per-application sandboxed prefixes | Accepted for planning |
| [0006](0006-image-build-pipeline.md) | Automated Linux image pipeline with pinned inputs | Accepted — direct pipeline selected at G1 |
| [0007](0007-release-signing-and-channels.md) | Signed repositories, release channels and artifact policy | Accepted for planning |
| [0008](0008-arm64-separate-milestone.md) | ARM64 as a separate build, compatibility and validation track | Accepted for planning |
| [0009](0009-mzansi-start-menu.md) | Mzansi Start as a standalone Qt/QML app with a minimal Plasma applet | Accepted for M2 foundation |
| [0010](0010-mzansi-settings-hub.md) | Mzansi Settings as a curated hub over KDE control modules | Accepted for the M2 settings slice |
| [0011](0011-mzansi-explorer-kio-qml.md) | Mzansi Explorer as a dedicated KIO/Solid/Baloo desktop application | Accepted for the M2 Explorer slice |
| [0012](0012-system-engine-implementation.md) | Mzansi OS Rust system engine implementation patterns (zbus, polkit, controlled APT, AppArmor) | Accepted for the M3 system engine slice |

## Adding or changing an ADR

1. Copy the template below into `NNNN-short-title.md` with the next number.
2. Record context, decision, consequences, alternatives and validation/migration notes.
3. To change an accepted decision, add a new ADR that supersedes it; do not rewrite history.
4. Update this index and reference the ADR from the implementation plan or status tracker.

```markdown
# ADR-NNNN: Title

- Status: Proposed | Accepted for planning | Accepted | Superseded by ADR-NNNN
- Date: YYYY-MM-DD
- Owners: ...

## Context
## Decision
## Consequences
## Alternatives considered
## Validation and exit gates
```
