# ADR-0007: Signed repositories, release channels and artifact policy

- **Status:** Accepted for planning (development keys/repo proven at G1/G3; production key ceremony and release gates at G7)
- **Date:** 2026-12-25
- **Owners:** Release engineering, security engineering

## Context

Mzansi packages and updates must be delivered through signed repositories with verifiable metadata. Users need stable, beta, developer and security channels. Release artifacts need version, build date, architecture, package manifest, release notes, checksums, signatures, SBOM and documentation. A compromised signing key would undermine every installation, so development signing and production signing must be separated.

## Decision

1. **Versioning:** releases use SemVer (`MAJOR.MINOR.PATCH`). Development/nightly images carry a clearly marked pre-release version and commit identifier. The first production target is `1.0.0` for AMD64 after gates G1–G7. ARM64 artifacts are versioned separately unless and until an ARM64 release is explicitly validated and approved.
2. **APT repository layout:** Mzansi publishes its own packages under distinct suites for `stable`, `beta`, `developer` and `security`. Every installation enables a stable-or-beta-or-developer selection plus the always-on `security` suite. Security updates are not tied to opting into pre-release channels. APT pinning ensures pre-release suites are never implicitly mixed into stable. Ubuntu's own `resolute-security` pocket remains separately configured and signed by Canonical.
3. **Signing keys and roles:**
   - an offline root key signs/authorizes signing subkeys and is kept outside CI and the repository;
   - separate signing subkeys (or purpose-separated keys) exist for archive metadata per channel, security archive, and release-artifact checksum signing;
   - development and CI test keys are generated separately and are clearly fingerprinted as non-production; they cannot be accepted by a release build;
   - private keys are never committed, embedded in images, logged or placed in package payloads;
   - the image carries only public keyrings, APT source/pin definitions and the release key package;
   - key rotation, revocation and compromise-response runbooks are written before production signing.
4. **Repository verification is real:** builds and image tests run `apt-get update` and a signed test transaction against the local repository. Unsigned or bad-signature metadata must be rejected. Release publication verifies signatures with a clean keyring.
5. **Release artifacts:** for every public release, produce the installer ISO(s) and recovery ISO(s) using the required filenames (for example `Mzansi-OS-1.0.0-amd64.iso`, `Mzansi-OS-1.0.0-recovery-amd64.iso`), plus:
   - version, build date, architecture and source commit metadata;
   - full package manifest and Software Bill of Materials (SPDX or CycloneDX JSON) including licenses;
   - release notes and installation documentation;
   - `SHA256SUMS` and a detached cryptographic signature over the checksum file (and per-artifact signatures where useful);
   - test report references and known-issues list.
6. **Release verification:** before publication, a clean environment verifies checksums/signatures, boots the ISO from USB on a physical test machine and in QEMU, performs the required install matrix, and re-runs the release-blocking EXE/MSI acceptance flow on the final candidate.
7. **Channels are delivered through packages/configuration**, not by asking users to hand-edit source files. Switching channels is an explicit action with a clear explanation of stability/security implications; the security suite cannot be disabled as a side effect of switching to developer.
8. **Flatpak and third-party software:** Flatpak packages remain third-party unless built by Mzansi. Any configured remote (e.g. Flathub) is labelled as third-party, reviewed before enablement and removable. Unreviewed remote additions are not bundled.

## Consequences

- Production signing requires a documented key ceremony and secure storage (offline machine/HSM) before 1.0.0; this is not something to improvise in CI.
- Development is not blocked on production keys: M1/M3 use explicitly non-production test keys and local signed repositories.
- The release engineer cannot publish artifacts from an unverified working tree; metadata and SBOMs are generated from the built artifacts.
- Revocation/rotation needs a built-in path for clients (keyring package updates) and must be tested before 1.0.0.

## Alternatives considered

- **Single key for all channels and ISO signing:** rejected; excessive blast radius, no clean revocation per role.
- **Unsigned local repositories for development carried into release:** rejected.
- **Security as just another optional suite:** rejected; security fixes must reach stable users without opting into beta/developer.
- **Snap/Flatpak-only delivery for Mzansi components:** rejected; signed APT packages are the primary distribution mechanism.

## Validation and exit gates

- G1: a local test repository with a clearly non-production key is consumed successfully by the built ISO; bad metadata is rejected.
- G3: development packages (services, branding) are installed/updated from the test repository.
- G7: production key ceremony, clean-keyring verification, full artifact set, SBOM/license audit, signed checksum verification, channel switch tests and release-candidate re-validation.
