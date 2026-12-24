# JustNotes release and local update workflow

## Prepare a release

From the repository root in PowerShell:

```powershell
.\scripts\new-release.ps1 -Version "1.2.0"
```

The script requires a semantic version, checks that JustNotes is closed and the Git working tree is clean, runs `cargo clean`, then runs the existing `scripts/validate.ps1` sequence (formatting, Clippy, tests, Cargo check and release build). It copies `target\release\justnotes.exe` to the release directory as `JustNotes-X.Y.Z-windows-x64.exe` and prints its size and SHA-256 checksum.

Default release directory: `%USERPROFILE%\Documents\Ivan\Proyectos\JustNotes-Releases`.

Optional custom directory:

```powershell
.\scripts\new-release.ps1 -Version "1.2.0" -ReleaseDirectory "D:\Releases\JustNotes"
```

The script prepares the artifact only. It does not create a Git tag, publish a GitHub release or upload the executable. Create the GitHub release with tag `vX.Y.Z`, target `main`, and attach the generated executable manually.

## Update the local installation

After preparing or downloading the matching executable:

```powershell
.\scripts\update-local.ps1 -Version "1.2.0"
```

The updater checks that the release artifact and existing installation exist, refuses to run while JustNotes is open, creates a timestamped backup, replaces the installed executable and verifies the copy using SHA-256. If copying or verification fails, it restores the backup. It then offers to launch the updated application.

Default installation directory: `%LOCALAPPDATA%\Programs\JustNotes`.

Both directories can be overridden using `-ReleaseDirectory` and `-InstallDirectory` respectively.

## Recommended sequence

1. Finish development and integrate the intended changes.
2. Confirm the intended stable commit is on `main` and CI has passed.
3. Run `new-release.ps1` from that clean checkout.
4. Create the GitHub release using tag `vX.Y.Z`, targeting `main`.
5. Attach the generated executable and include the printed SHA-256 in the release notes.
6. Run `update-local.ps1` with the same version.
7. Launch JustNotes and perform a brief manual smoke test.

## Versioning note

The scripts use the supplied release version for the tag convention and artifact filename. The current Cargo package version in `Cargo.toml` is separate and is not modified by these scripts. If the project adopts a single source of truth for application versioning, update this workflow and the application version metadata together.

## Safety and scope

- `cargo clean` removes Rust build output under `target`; it does not remove source files or user documents.
- Release artifacts are stored outside the repository by default.
- The updater replaces only the installed executable, not user documents or application settings.
- Timestamped executable backups are retained in the installation directory and can be removed manually after testing.
