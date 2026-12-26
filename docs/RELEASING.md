# JustNotes release and local update workflow

## Publish a stable release

Stable releases are created through GitHub Actions. The release workflow is intentionally manual and can publish only from `main`.

1. Finish development and merge the tested changes into `main`.
2. Confirm that the normal CI workflow has passed for the intended `main` commit.
3. Open **GitHub → Actions → Create JustNotes Release**.
4. Select the `main` branch, enter a new semantic version (`X.Y.Z`) and provide release notes using the established JustNotes format.
5. Run the workflow.

The workflow checks the version and confirms that its tag does not already exist. It then runs formatting, Clippy, tests, Cargo check and an optimized Windows x64 release build. The supplied version is injected into the executable and displayed by the About dialog; no manual source edit is required for each release.

After successful validation, the workflow creates the `vX.Y.Z` tag and the `JustNotes X.Y.Z` GitHub Release, attaches the standalone executable and a SHA-256 checksum file, and appends the executable's SHA-256 value to the release notes.

The workflow also uploads a short-lived Actions artifact for troubleshooting. It expires after seven days.

## Release asset retention

After publishing a stable release, the workflow keeps executable/checksum assets attached to the two newest non-draft, non-prerelease releases. Assets attached to older stable releases are deleted.

Older release pages, descriptions and Git tags remain available as history. GitHub's automatically generated source archives are not managed by this cleanup step.

## Version displayed in the About dialog

The About dialog reads the build-time `JUSTNOTES_VERSION` value. The release workflow sets it from the version input, so the published executable displays the same version as its GitHub Release and tag.

Local development builds fall back to the Cargo package version when `JUSTNOTES_VERSION` is not set. This fallback is intended for development builds; use the release workflow for published binaries.

## Update the local installation

After the GitHub release has been published, download its `JustNotes-X.Y.Z-windows-x64.exe` asset into the default release directory:

`%USERPROFILE%\Documents\Ivan\Proyectos\JustNotes-Releases`

Then run the updater from the repository root in PowerShell:

```powershell
.\scripts\update-local.ps1 -Version "X.Y.Z"
```

The updater checks that the release artifact and existing installation exist, refuses to run while JustNotes is open, creates a timestamped backup, replaces the installed executable and verifies the copy using SHA-256. If copying or verification fails, it restores the backup. It then offers to launch the updated application.

Default installation directory: `%LOCALAPPDATA%\Programs\JustNotes`.

Both directories can be overridden using `-ReleaseDirectory` and `-InstallDirectory` respectively.

## Local release builder

`scripts/new-release.ps1` remains available as a local fallback. It cleans the Rust build output, runs the local validation sequence and prepares the executable and SHA-256 in the release directory. It does not publish a GitHub Release.

For normal releases, prefer the GitHub Actions workflow so that the published executable is built from the selected `main` commit in a clean Windows runner.

## Safety and scope

- The release workflow is manual; ordinary pushes and pull requests do not publish releases.
- The release job is restricted to `main` and serializes release runs.
- A failed validation prevents release creation and asset cleanup.
- The release workflow does not modify or commit `Cargo.toml`.
- Release asset cleanup deletes binaries/checksum attachments only; it does not delete release metadata or tags.
- The local updater replaces only the installed executable, not user documents or application settings.
- Timestamped executable backups are retained in the installation directory and can be removed manually after testing.
