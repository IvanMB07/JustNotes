# ADR-0013: Per-user `.txt` handler registration and default-app flow

- Status: Accepted (implements the 2026-12-23 feature request)
- Date: 2026-12-23
- Related: ADR-0004 (dark theme), ADR-0012 (persistent settings)

## Context

JustNotes must be selectable as the default app for `.txt` files. On current Windows versions `.txt` is a protected system file type: the effective `HKCU\Software\Classes\.txt\UserChoice\ProgId` is protected by a hash, while a plain legacy "Open with" choice is ignored. JustNotes had no ProgID, application registration, capability registration or explicit AppUserModelID, so Windows had nothing to list in Default Apps.

## Decision

- **Per-user registration only.** `src/association.rs` writes under `HKCU\Software\Classes` and `HKCU\Software`, requiring no elevation and no installer:
  - `Software\Classes\JustNotes.txt` ProgID with description, `AppUserModelID=JustNotes`, `DefaultIcon`, and `shell\open\command` = `"<exe>" "%1"`.
  - `Software\Classes\Applications\<exe name>` with friendly name, icon and open command.
  - `Software\Classes\.txt\OpenWithProgids` value `JustNotes.txt` as a `REG_NONE` flag. Existing values (such as `VSCode.txt`) are preserved.
  - `Software\JustNotes\Capabilities` with application name, description, icon and `.txt -> JustNotes.txt`, registered under `Software\RegisteredApplications`.
  - `Software\Classes\AppUserModelId\JustNotes` with display name `JustNotes`.
- **Never touch the current default.** Registration does not write `Software\Classes\.txt`'s default value, does not write `UserChoice` and does not remove other handlers' values. The user chooses JustNotes in the Windows Default Apps UI, where Windows performs the protected selection legitimately.
- **Explicit application identity.** Startup calls `SetCurrentProcessExplicitAppUserModelID("JustNotes")`; failure is logged and does not block startup.
- **Shell notification.** After a successful registration, `SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None)` tells Explorer to refresh associations.
- **Menu flow.** File → Set as Default App for `.txt...` (command id 1030, localized in English/Spanish) registers the running executable, shows a confirmation explaining the next step, and opens `ms-settings:defaultapps?registeredAppUser=JustNotes`. If Windows rejects the settings launch, an error dialog is shown; registration remains in place.
- **Registry abstraction and tests.** Registry writes are described as a pure list in `registration_writes`, checked by unit tests for command quoting, ProgID/application/capability values, `.txt` OpenWithProgids and absence of a default-value overwrite. A destructive real-registry test is marked `#[ignore]` and must be run manually on Windows; it refuses to run if JustNotes entries already exist, preserves unrelated existing values, reads back the written values and cleans up its own keys/values.

## Consequences

- No new runtime dependency; only `Win32_System_Registry` and `Win32_Security` features of the existing `windows` crate.
- The first-run flow cannot silently take over `.txt`; the user confirms the selection in Windows Settings. This is required by Windows' UserChoice protection.
- Multiple JustNotes executables (for example a portable build and an installed build) share the per-user ProgID and application registration, so the last registration decides which executable the command points to until re-registered.
- `src/association.rs` contains narrow documented `unsafe` FFI calls; user-facing failures are returned as strings and presented through the existing dialog layer.
