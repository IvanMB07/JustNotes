# JustNotes

**JustNotes** is a lightweight, native Windows text editor built with Rust and the Win32 API.

The project aims to provide a focused, classic Notepad-like experience with plain-text editing, tabs, file operations, search, and modest customization—without UI frameworks, accounts, cloud services, telemetry, or AI features.

## Project goals

- Native Win32 interface using the official Rust `windows` crate.
- Small, self-contained Windows executable.
- Native Windows multiline `EDIT` control as the editing surface.
- Multi-document/tab support.
- Explicit handling of text encodings and line endings.
- Incremental development with TDD and verifiable changes.

The single-digit-MB memory target is an optimization goal to measure, not a guaranteed result. Rust alone does not establish that the finished application will use fewer resources than Windows Notepad.

## Platform and toolchain

- Windows x64 (Windows 10/11 compatibility is a target to validate).
- Rust stable, edition 2021.
- MSVC toolchain and Windows SDK.
- Official Rust `windows` crate.

## Current implementation status

The repository foundation and initial Rust core model are implemented:

- Cargo package and lockfile.
- `Document` model with path, modified state, encoding/EOL metadata, and a provisional EDIT-handle placeholder.
- `AppState` with a collection of documents and active-document selection/close operations.
- Unit tests for the document model and application-state transitions.
- GitHub Actions validation on Windows x64.

**The Win32 application has not been implemented yet.** There is currently no `src/main.rs`, main window, message loop, EDIT control, menus, or file-dialog integration. Consequently, `cargo build --release` currently builds the Rust library, not `justnotes.exe`.

## Build and validation

From a terminal with the MSVC linker and Windows SDK available:

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo check
cargo build --release
```

The current release build validates the library. An application executable will be produced only after the Windows GUI entry point is implemented.

## Project documentation

- [Development plan](docs/PLAN.md)
- [Architecture overview](docs/ARCHITECTURE.md)
- [Requirements baseline](docs/REQUIREMENTS.md)
- [Architecture decisions](docs/decisions/)
- [Contribution and TDD workflow](CONTRIBUTING.md)
- [Agent instructions](AGENTS.md)

## Development workflow

- `main`: stable baseline.
- `develop`: integration branch.
- Focused `feature/*`, `fix/*`, `refactor/*`, `test/*`, and `docs/*` branches are created from `develop`.
- Ordinary work is integrated through pull requests into `develop`.

See [CONTRIBUTING.md](CONTRIBUTING.md).

## Scope exclusions

Session auto-restore, spell checking, syntax highlighting, plugins, advanced printing, Fluent/Mica styling, accounts, cloud synchronization, AI features, and background telemetry are out of scope unless explicitly reconsidered.
