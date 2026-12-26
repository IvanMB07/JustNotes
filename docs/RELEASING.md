# JustNotes release and local update workflow

## Validation and CI

The **Windows CI** workflow runs on pull requests targeting `main` or `develop`, and on pushes to `main`.

It contains two independent jobs that run in parallel:

- **Validate repository foundation** checks that the required project documentation exists.
- **Rust validation (Windows x64)** checks formatting, runs Clippy with warnings denied, executes all targets' tests, and builds the optimized release executable.

The `main` push run is intentional: it validates the exact commit that will be published. The release workflow checks the successful results of both CI jobs for that exact SHA. This avoids repeating formatting, Clippy and tests during publication while retaining a commit-specific quality gate. Pull-request validation and post-merge validation apply to different Git commits/contexts; they are not treated as interchangeable.

The standalone `cargo check` step is omitted because the test and release-build steps already compile the project. CI retains a single Windows Rust job so that Cargo's build outputs and cache are reused rather than split across separate runners.

## Publish a stable release

Stable releases are created through GitHub Actions. The release workflow is manual and can publish only from `main`.

1. Merge the intended changes into `main`.
2. Wait for **Windows CI** on the resulting `main` commit to finish successfully.
3. Open **GitHub → Actions → Create JustNotes Release**.
4. Select `main`, enter a new semantic version (`X.Y.Z`) and provide release notes.
5. Run the workflow.

Before building, the workflow validates the version, release notes and tag availability. It then verifies that both required CI jobs succeeded for the exact commit being checked out. If those checks are absent, pending or failed, publication stops before building or creating a release.

The workflow then builds the optimized Windows x64 executable with the supplied `JUSTNOTES_VERSION`, prepares the executable and SHA-256 checksum, and writes the checksum into the release notes. The notes are assembled as plain PowerShell string lines; Markdown code fences are deliberately not embedded in a PowerShell quoted string.

After packaging, the workflow uploads a short-lived Actions artifact (seven-day retention), creates the `vX.Y.Z` tag and `JustNotes X.Y.Z` GitHub Release, and attaches the executable and checksum file.

## Release asset retention

After publishing a stable release, the workflow keeps JustNotes executable and checksum assets attached to the two newest non-draft, non-prerelease releases. It deletes only assets matching the JustNotes executable/checksum naming convention from older stable releases; unrelated release assets are left untouched.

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

For normal releases, prefer the GitHub Actions workflow so that the published executable is built from the exact `main` commit that passed CI.

## Safety and scope

- The release workflow is manual; ordinary pushes and pull requests do not publish releases.
- The release job is restricted to `main` and serializes release runs.
- A failed release-request check, CI gate, build or packaging step prevents release creation and asset cleanup.
- The release workflow does not modify or commit `Cargo.toml`.
- Release asset cleanup deletes only JustNotes executable/checksum attachments; it does not delete release metadata, tags or unrelated assets.
- The local updater replaces only the installed executable, not user documents or application settings.
- Timestamped executable backups are retained in the installation directory and can be removed manually after testing.
