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

The repository now contains a native Win32 GUI executable and the initial Rust core model:

- Cargo package and lockfile (`windows` crate with only the Win32 features currently used).
- `Document` model with path, modified state, and encoding/EOL metadata; it stores no Win32 handles.
- `AppState` with a collection of documents and active-document selection/close operations.
- `target/release/justnotes.exe`, a Windows GUI-subsystem executable with:
  - a resizable native Win32 main window titled `JustNotes`;
  - a standard Win32 message loop;
  - an integrated dark theme: charcoal `#191B20` background, soft white `#ECEEF2` text, a native dark title bar through DWM when supported, and native system selection/caret behavior;
  - a functional multiline native `EDIT` control with dark colors that fills the client area, resizes with the window, and receives initial focus.
- Unit tests for the document model, application-state transitions, UTF-16 conversion helper, and theme palette/COLORREF conversion (28 tests total).
- GitHub Actions validation on Windows x64.

The following documented features are **not implemented yet**: native menus, New/Open/Save/Save As, unsaved-change prompts, dynamic window title from the active document, startup file paths and drag-and-drop, tabs, encoding/EOL detection and file serialization, Find/Replace, zoom, word wrap, configurable/selectable themes, and preferences. The window and `EDIT` control are not yet connected to `AppState` or file operations.

## Build and validation

From a terminal with the MSVC linker and Windows SDK available:

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo check
cargo build --release
```

`cargo build --release` produces the GUI executable at `target\release\justnotes.exe`. Start it with:

```powershell
.\target\release\justnotes.exe
```

The executable targets Windows x64 with the MSVC toolchain. Windows 10/11 compatibility is a validation target; runtime smoke checks have only been performed on the current development environment so far.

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
