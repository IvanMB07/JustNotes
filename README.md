# JustNotes

**JustNotes** is a lightweight native Windows plain-text editor built with Rust and the Win32 API. It aims to provide a focused Notepad-like workflow with tabs, file operations, search and practical preferences.

The application uses native Windows controls and a native multiline `EDIT` control. It does not use a web runtime or a cross-platform UI framework, and it has no AI, accounts, cloud synchronization or telemetry.

## Current functionality

### Documents and files
- Create documents and manage multiple open tabs.
- Open, save and Save As using native Windows file dialogs.
- Track modified documents and prompt with Save / Don't Save / Cancel before destructive actions.
- Keep a recent-files list (up to 10 entries) between sessions.
- Save using UTF-8, UTF-8 with BOM, UTF-16 LE or UTF-16 BE according to the opened document's encoding.
- Preserve CRLF, LF and CR line endings; mixed line endings require confirmation before normalization after an edit.
- Reject malformed text rather than silently performing lossy decoding.

### Editing
- Undo, Cut, Copy, Paste and Select All.
- Find, Find Next, Find Previous and Replace, including Match case and Wrap around.
- Go To Line.
- Insert the Windows regional date and time with F5.
- Per-document zoom from 50% to 300%, in 10% steps.
- Per-document Word Wrap.
- Native EDIT undo behavior; Redo is unavailable because the classic Win32 EDIT control does not provide it.

### Preferences and appearance
- Application language: English and Spanish.
- Persistent defaults for new documents: Word Wrap and zoom.
- Font selection and restoring the default font.
- Dark visual direction with the project palette:
  - Background: `#191B20`
  - Text: `#ECEEF2`
  - Accent: `#FF7B1D`
- Custom-drawn tab/menu top area and themed application dialogs where implemented.
- Embedded application icon and Windows manifest, including Per-Monitor V2 DPI awareness.

Some native Windows surfaces (including common file dialogs and system-provided window chrome) remain controlled by Windows and may not exactly match the application palette.

## Architecture

- Rust stable, edition 2021.
- Official Microsoft `windows` crate and native Win32 APIs.
- Native multiline `EDIT` controls; one editor control per open document.
- Single-process, single native GUI executable.
- No egui, iced, Tauri, Electron or web runtime.

The logical document model is separate from HWND ownership. `AppState` owns document identity and ordering; the Win32 UI layer owns and coordinates native controls. See [Architecture](docs/ARCHITECTURE.md) and the [development plan](docs/PLAN.md).

## Build on Windows

Requirements:
- Windows x64.
- Rust stable with the MSVC toolchain.
- Visual Studio Build Tools / MSVC linker and Windows SDK.

From PowerShell at the repository root:

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo check
cargo build --release
```

The GUI executable is generated at:

```text
target\\release\\justnotes.exe
```

For the repository's full local validation sequence, run:

```powershell
.\\scripts\\validate.ps1
```

Close any running JustNotes process before rebuilding Release, because Windows may lock the executable while it is running.

## Git workflow

- `main`: stable releases.
- `develop`: integration branch.
- `feature/*`, `fix/*`, `refactor/*`, `test/*` and `docs/*`: focused work branches.
- Ordinary changes are proposed through pull requests into `develop`.
- A tested release is promoted from `develop` to `main`.

## Documentation

- [Requirements and verification status](docs/REQUIREMENTS.md)
- [Development plan](docs/PLAN.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Phase 2 desktop acceptance](docs/PHASE-2-ACCEPTANCE.md)
- [Phase 3 desktop acceptance](docs/PHASE-3-ACCEPTANCE.md)
- [Architecture decision records](docs/decisions/)

## Scope and known limitations

JustNotes is a plain-text editor, not a code IDE or word processor. Syntax highlighting, plugins, spell checking, AI features, accounts, cloud synchronization, telemetry and advanced printing are out of scope.

The classic Win32 EDIT control limits undo/redo behavior. Performance targets (including low memory use and a small executable) are goals to measure, not claims. Windows UI behavior must be validated on the target desktop; automated tests alone do not prove native window interactions or visual correctness.
