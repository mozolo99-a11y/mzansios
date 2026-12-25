# ADR-0005: Signed Wine runtimes with per-application sandboxed prefixes

- **Status:** Accepted for planning (validated at gate G4; the G4 acceptance test is release-blocking)
- **Date:** 2026-12-25
- **Owners:** Compatibility engineering, security engineering

## Context

Installing compatible Windows EXE/MSI applications is a core product requirement. Users must double-click a downloaded installer, follow its normal graphical wizard and launch the result from Mzansi Start without opening a terminal, configuring Wine or creating a prefix. Wine is a compatibility layer, **not a security sandbox**. Downloaded installers are untrusted code, and a normal user must never run them as root.

## Decision

### Runtimes and components

1. Wine runtimes are **signed Mzansi packages in the Mzansi APT repository**, installed under versioned runtime identifiers (for example under `/usr/lib/mzansi/wine/<runtime-id>/`). The initial baseline is Ubuntu 26.04's Wine 10.0 package set. Users never download or unpack Wine manually.
2. Supporting components (for example Wine Mono/Gecko or runtime libraries) are explicit, versioned, hash-pinned packages from the signed repository. Arbitrary `winetricks` scripts or third-party DLL downloads are not part of the default workflow. No Microsoft DLLs, fonts or system files are redistributed.
3. A compatibility entry and the runtime manager select the runtime/components by tested `(host_arch, app, version, installer_type)` evidence. If no tested runtime exists, the user sees an honest "untested/unsupported" result, not a compatibility claim.

### Prefixes

4. Every application gets an isolated writable prefix: `~/.local/share/mzansi/apps/<app-id>/prefix` (directory mode `0700`, owned by the user). Unrelated applications never share a writable prefix by default. The Wine server for a prefix is scoped to that prefix.
5. `<app-id>` is a stable generated identifier stored in the per-user SQLite registry; it is not derived solely from an untrusted display name. The registry owns prefix path, runtime ID, installer hash, signature summary, installed manifest, shortcuts, file associations, permission grants and uninstall information.

### Sandbox and process supervision

6. Installers and installed applications run **as the invoking user**, never root, inside:
   - a transient **systemd user unit/scope** so the entire descendant process tree is tracked, timed out, cancelled and killed by cgroup;
   - a **Bubblewrap** mount/namespace sandbox that exposes read-only host runtime files, a private tmpfs, the application prefix read-write, the selected installer (read-only, for installation) and only explicitly granted folders;
   - an **AppArmor** profile constraining the sandboxed processes as defence in depth where compatible.
7. Default filesystem view: host OS directories read-only as needed to run Wine; **no access to the real home directory** except the prefix and explicit grants; explicitly granted user folders are bound to the expected Windows user directories. Installer files are bound read-only. Removing or narrowing a grant requires restarting the app.
8. Network access is a per-application permission. The default is shown clearly at install time; turning it off removes network access from the sandbox. Audio, display and GPU device access are restricted to what Wine needs. The host session bus is **not** mounted by default; a filtered proxy (`xdg-dbus-proxy`-style allowlist) may be added only for a named, tested need. The system bus is never exposed.
9. Preferred session is Plasma Wayland. X11/XWayland keyboard-snooping risks are documented as residual limitations; tests run on the default session and any supported fallback session.
10. If the sandbox cannot be constructed for a required flow, launch fails with a diagnostic. Running a Wine application unsandboxed requires an explicit ADR exception, visible user warning and recorded residual risk; it is never a silent fallback.

### Installation lifecycle and desktop integration

11. A file manager double-click on a supported EXE/MSI opens the graphical `mzansi-app-installer`. The flow is: detect type → detect architecture → inspect metadata/resources → verify signatures and compute hash → security checks → compatibility lookup → choose tested runtime → show a clear summary/warnings → create prefix → run the graphical installer in the sandbox → wait for the whole cgroup to exit → diff prefix and discover installed application → extract metadata/icon → register → create Start menu shortcut, optional desktop shortcut, and only user-confirmed file associations.
12. Discovery uses evidence in the prefix: Start Menu `.lnk` files, uninstall registry entries, newly added PE files and icons. Detection must handle launchers that spawn child processes and exit early (wait for the cgroup, not only the first process). Failed or cancelled installations are not registered; the user can retry or discard the prefix.
13. Desktop shortcuts and file associations are generated as XDG `.desktop` files and `mimeapps.list` entries that call `mzansi-launch <app-id>`, which re-applies the same sandbox, registry, runtime and permission policy. Direct `wine` invocations are not used in shortcuts. Existing default associations are not hijacked without user confirmation.
14. Uninstall, repair, backup and update are registry-driven operations using the same sandbox. Uninstall runs the application's uninstaller where available; deleting a prefix is a separate, explicitly confirmed action. Automatic updates never install unverified installers.

### Signature and compatibility honesty

15. Signature checks distinguish invalid/tampered, valid but untrusted signer, unsigned and unsupported signature forms. Embedded Authenticode and catalog-signed MSI verification are separate capabilities; catalog-signed MSI support must not be claimed until implemented and tested. Publisher labels are only shown as verified when trust was actually established.
16. The compatibility database is a signed, versioned artifact with the required fields: application name, publisher, version, architecture, installer type, Wine version, required components, known problems, tested status, rating (Platinum/Gold/Silver/Bronze/Unsupported), installation instructions and test date, plus host architecture, installer hash and evidence reference. An entry gets a rating only from a recorded test. Untested applications are marked untested and are not presented as compatible.
17. No antivirus claim is made. Local checks cover signature state, cryptographic hashes, malformed/anomalous files and user warnings. An optional scanning engine is only advertised if a real engine is integrated and tested.

## Consequences

- The system needs a Bubblewrap/AppArmor/systemd-user integration that is proven with real Wine installers on Ubuntu 26.04; this is the highest-risk engineering item in M4 and gets a dedicated spike at its start.
- Some Windows applications will not work under the default sandbox or base Wine runtime. That is recorded honestly in the compatibility database and UI.
- Per-app prefixes consume disk space; the registry provides size reporting and explicit cleanup.
- Signature verification implementation is selected by a spike (embedded Authenticode first; catalog-signed MSI coverage documented separately).

## Alternatives considered

- **Shared default Wine prefix:** rejected; cross-application data access and corruption risk.
- **System-wide Wine installed/configured manually by the user:** rejected; violates the no-terminal/no-Wine-knowledge requirement.
- **Wine alone as isolation:** rejected; Wine is not a security boundary.
- **Requiring root for installers:** rejected outright.
- **Container/VM per application:** stronger isolation, but heavier; a future option for high-risk apps, not the baseline.

## Validation and exit gates

G4 is release-blocking and must demonstrate, on a freshly built M4 ISO:

1. A supported legally obtained EXE and a supported MSI install through double-click and graphical wizard with no terminal/Wine interaction.
2. Both launch from Mzansi Start afterwards and open an explicitly granted file through a registered association.
3. Two apps have isolated prefixes; one cannot read the other's prefix or ungranted home files; network-deny is enforced; no app runs as root.
4. A tampered/invalid installer is blocked with a clear reason; unsigned installers follow the documented warning/consent policy; malformed fixtures fail safely.
5. A failed/cancelled install leaves no registered application; cleanup/retry works.
6. Stopping or crashing `mzansi-appd` does not affect the desktop or native files.
7. Evidence, application hashes and test dates are recorded before any compatibility rating is published.
