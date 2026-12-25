# ADR-0004: D-Bus and polkit as the privilege boundary

- **Status:** Accepted for planning (validated at G3 and re-audited at G7)
- **Date:** 2026-12-25
- **Owners:** Security engineering, systems engineering

## Context

Mzansi services perform privileged operations (package transactions, firewall changes, snapshots, boot repair, writing recovery media) while the QML front end runs with user privileges. Untrusted downloaded files and Wine applications must not reach privileged APIs. D-Bus policy alone is coarse; local applications can typically send messages to system services, so authorization must be enforced by the service itself.

## Decision

1. **Typed interfaces only.** Every Mzansi D-Bus method accepts a small, versioned, typed payload (no opaque "run command" strings, no caller-supplied shell arguments). Interfaces live in `engine/ipc/` and are documented from the same source used to generate/test client bindings.
2. **Authorize in the service, fail closed.** Each system service that exposes mutations is a hardened root service. Every mutating method authenticates the caller through the bus daemon's credentials and checks a fine-grained polkit action (via the polkit authority) before acting. Unknown callers, failed checks, cancelled prompts and polkit unavailability result in denial. Read-only methods may be accessible to local users only when their data is non-sensitive.
3. **Least privilege inside the service.** Polkit action IDs are per capability (for example update installation, firewall policy change, snapshot rollback, recovery USB write), not one "admin" action. Destructive operations require both an explicit UI confirmation describing the exact target and a successful polkit authorization. Services run with systemd sandboxing (`NoNewPrivileges`, `ProtectSystem`, `ProtectHome` where compatible, `PrivateTmp`, `RestrictAddressFamilies`, capability bounding, syscall/namespace restrictions as applicable) and no listening network sockets.
4. **No shell.** Privileged code invokes a fixed executable with an argument vector after validating and canonicalizing inputs. `sh -c`, string-built commands and environment-variable injection from callers are prohibited. Programs that have native libraries/APIs (libapt/PackageKit, D-Bus of UDisks2/NetworkManager/fwupd, systemd, UFW's Python API or validated command) are preferred where practical.
5. **QML has no execution capability.** QML imports must not expose `Process`, `execute`, arbitrary file writes or unrestricted D-Bus calls to privileged interfaces. QML talks to C++ view-models; C++ clients call a shared typed client library or D-Bus. Any sandbox/permission capability is enforced by `mzansi-appd` and Linux primitives, never by QML checks alone.
6. **Split only if audit demands it.** Starting from hardened per-domain root services with polkit keeps the design implementable. A security review in M3/M7 must examine the privileged surface; if one daemon has excessive code paths for its privilege, extract narrow helpers (for example a recovery-media writer) and record the change. A single all-purpose root broker is rejected.
7. **Credentials and secrets.** User passwords and tokens are never stored or logged by Mzansi services. Secret storage uses the Secret Service/KWallet; polkit prompts handle authorization. Sensitive temporary data uses restrictive permissions and private temporary directories; logs redact paths/tokens when they are not needed for diagnostics.
8. **Downloaded files are untrusted input.** EXE/MSI inspection is performed by unprivileged pure parsers with size limits and fuzzing. It never executes, mounts or expands a download with privileges. Network-facing policy: the system firewall denies unsolicited inbound traffic by default; Mzansi adds no network listeners.

## Consequences

- Users get normal graphical authorization prompts for privileged actions; there is no passwordless privileged Mzansi API.
- Polkit policy files, D-Bus policy, AppArmor profiles and systemd hardening become release artifacts with tests, not optional hardening notes.
- Test harnesses must run a private D-Bus/polkit environment or use a test authority; real authorization tests run in VMs.
- Some originally convenient operations (for example launching `wine` directly from a `.desktop` file) move behind `mzansi-appd`/`mzansi-launch` so inputs and environment stay controlled.

## Alternatives considered

- **Setuid helpers:** rejected as a primary design; difficult to audit, poor argument boundary, and polkit/systemd services are more observable.
- **D-Bus policy-only access control:** rejected; it does not let the service make action-specific, target-aware authorization decisions.
- **Asking for the user's password in each Mzansi app:** rejected; duplicates credential handling and conflicts with the OS authorization model.

## Validation and exit gates

- G3: unauthorized-call tests, cancelled/denied polkit tests, interface fuzzing/type validation, no-shell static checks, systemd-analyze security review, service-stop tests.
- G4: sandboxed installer cannot reach host session/system privileged APIs beyond its allowlist.
- G7: independent security audit and penetration-style checks against D-Bus surfaces and polkit rules before release.
