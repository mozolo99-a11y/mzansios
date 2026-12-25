# Mzansi OS

**Our OS. Our Way.**

> **Project state: planning only.** This repository currently contains the implementation plan, initial architecture decision records and an honest project status. There is **no bootable ISO, installer, Rust service, desktop component or Mzansi application yet.**

Mzansi OS is an independent Ubuntu-based Linux distribution. Its target foundation is Ubuntu 26.04 LTS, KDE Plasma 6, Qt 6 / KDE Frameworks 6, and a Rust system engine. AMD64 is the first production target; ARM64 is a separate engineering and validation milestone.

## Start here

| Document | Purpose |
| --- | --- |
| [Implementation Plan](docs/plans/IMPLEMENTATION_PLAN.md) | Architecture, repository layout, milestone work packages, exit gates, testing and release process |
| [Project Status](docs/project/PROJECT_STATUS.md) | What is completed, in progress, blocked or not started, and what has actually been tested |
| [Environment Assessment](docs/project/ENVIRONMENT_ASSESSMENT.md) | What was inspected on the development machine and what is still missing |
| [Ubuntu Foundation](docs/foundation/UBUNTU_FOUNDATION.md) | Base release, package baseline, boot chain and package policy |
| [Architecture Decision Records](docs/adr/README.md) | Initial architectural decisions and their validation gates |

## Planning snapshot

- **Complete:** repository inspection, development-environment inspection, implementation plan, initial ADRs, milestone tracker.
- **In progress:** nothing beyond planning.
- **Not started:** Milestone 1 (foundation and first bootable development ISO) and all later milestones.
- **Tested:** no Mzansi OS code or image exists yet, so no product functionality is tested.

## Immediate next step

Execute Milestone 1 as defined in the implementation plan: bootstrap the builder, create the repository skeleton (Cargo workspace plus a minimal C++/QML toolchain smoke test), document the Ubuntu foundation, build the AMD64 image pipeline, produce the first development ISO and boot it in QEMU. See [Milestone 1](docs/plans/IMPLEMENTATION_PLAN.md#milestone-1-operating-system-foundation) and the [ordered next actions](docs/plans/IMPLEMENTATION_PLAN.md#15-immediate-next-actions).

## Repository layout (target)

The monorepo layout is defined in [section 5 of the implementation plan](docs/plans/IMPLEMENTATION_PLAN.md#5-repository-and-toolchain-layout). Only planning documents and repository metadata exist at this stage. Source, packaging, image and test directories are created during Milestone 1 and later milestones as their gates are reached.

## Licensing

No project license has been selected yet. That is an open decision that must be resolved before any public source or binary distribution. In all cases, Mzansi OS must not redistribute proprietary Microsoft branding, icons, fonts, system files or software, and all third-party licenses must be inventoried before release.
