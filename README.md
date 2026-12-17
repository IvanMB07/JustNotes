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
- `Document` model with path, content, modified state, and encoding/EOL metadata; it stores no Win32 handles.
- `AppState` with a collection of documents, active-document selection/close operations, reusable unsaved-change confirmation, and active-document replacement.
- `target/release/justnotes.exe`, a Windows GUI-subsystem executable with:
  - a resizable native Win32 main window with native `SysTabControl32` tabs and dynamic titles (`Untitled - JustNotes`, `document.txt - JustNotes`, `*document.txt - JustNotes` for modified documents);
  - one native multiline `EDIT` control per document, preserving each control's selection, scroll and undo state while switching tabs;
  - a standard Win32 message loop and native File/Edit/Help menu bar;
  - File commands: New Tab, Open, Save, Save As, Close Tab, Exit; Edit commands: Undo, Cut, Copy, Paste, Select All; Help: About JustNotes (name and version);
  - keyboard shortcuts: Ctrl+N/O/S, Ctrl+Shift+S, Ctrl+W, Ctrl+Z, Ctrl+X/C/V/A, Ctrl+Delete, and Ctrl+Backspace (Redo is disabled because the native EDIT control has no redo);
  - native Open and Save As dialogs plus Save/Don't Save/Cancel prompts when New, Open, Exit, or closing the window would discard unsaved changes;
  - strict UTF-8 text file reading/writing with optional UTF-8 BOM preservation; UTF-16 BOM files and invalid UTF-8 are rejected with explicit error dialogs;
  - an integrated dark theme: charcoal `#191B20` background, soft white `#ECEEF2` text, a native dark title bar through DWM when supported, and native system selection/caret behavior;
  - a functional multiline native `EDIT` control with dark colors that fills the client area, resizes with the window, and receives initial focus.
- 76 library/integration tests covering the document/application models, tab HWND associations, file I/O, command IDs, UTF-16 conversion, word-delete ranges, dialog result mapping, and theme palette/COLORREF conversion.
- GitHub Actions validation on Windows x64.

The following documented features are **not implemented yet**: startup file paths and drag-and-drop, UTF-16 decoding and general encoding/EOL preservation, Find/Replace, Go To Line, zoom, word wrap, configurable/selectable themes, a settings dialog, and persisted preferences. Redo is not available because the classic Win32 `EDIT` control supports undo only. Native menus and scrollbars may remain system-themed/light.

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
