# JustNotes

**JustNotes** is a lightweight, native Windows plain-text editor built with Rust and the Win32 API.

Its goal is a focused, classic Notepad-like workflow: documents, tabs, file operations, search and modest preferences. It deliberately excludes UI frameworks, accounts, cloud services, telemetry and AI features.

## Product principles

- Native Windows desktop application; x64 is the initial target.
- Rust stable (edition 2021) and the official `windows` crate.
- Native Win32 controls and common dialogs; no egui, iced, Tauri or web runtime.
- Small dependency footprint, low memory use, fast startup and responsive editing.
- Performance goals must be measured against equivalent workloads; they are not assumed from the language or architecture.
- Plain text only. No syntax highlighting, plugins, spell checking or cloud features.

## Current implementation

### Completed implementation scope

- Native resizable Win32 main window and message loop.
- Native multiline `EDIT` control for text editing.
- Integrated fixed dark editor palette: charcoal `#191B20`, soft white `#ECEEF2`, orange accent `#FF7B1D`.
- DWM dark title-bar request with graceful system fallback.
- Embedded Windows application manifest with Per-Monitor V2 DPI awareness and native Common Controls v6.
- DPI-change handling for monitor transitions and scaled tab/status/editor layout metrics.
- Native File/Edit/Help menus, keyboard accelerators and common Open/Save As dialogs.
- New, Open, Save, Save As, Exit, Undo, Cut, Copy, Paste and Select All commands.
- UTF-8 file read/write, including preservation of an optional UTF-8 BOM; unsupported UTF-16 BOMs and invalid UTF-8 are reported explicitly.
- Atomic replacement-based save implementation.
- Multi-document model with opaque `DocumentId` identity.
- Native `SysTabControl32` tab strip, a separate EDIT child control for each document, and a native new-tab (+) button.
- Per-document modified state, tab/window titles, tab switching and close flows.
- Save / Don't Save / Cancel handling for modified documents, including sequential application-close handling.
- Automated tests for domain logic, file operations, command mapping, tab associations and selected Win32 message-routing helpers.

Phase 2 is implemented in the current `feature/multiple-document-tabs` line. The native UI still requires the manual acceptance checks in [the Phase 2 checklist](docs/PHASE-2-ACCEPTANCE.md). Do not interpret automated tests as proof of all desktop interactions.

### Not implemented yet

- Opening a file path at startup and file drag-and-drop.
- UTF-16 LE/BE decoding and serialization.
- Line-ending detection, normalization and preservation.
- Find and Replace, Go To Line, date/time insertion, zoom and word wrap.
- Optional status bar.
- Configurable fonts, themes and accent colors.
- Persisted preferences and window geometry.
- Manual Per-Monitor V2 validation across monitors and Windows scaling factors.
- Performance measurements against Windows Notepad.

The classic Win32 `EDIT` control does not provide redo. Redo is intentionally disabled rather than simulated.

## Build

Requirements: Windows x64, Rust stable, the MSVC toolchain and Windows SDK.

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo check
cargo build --release
```

The GUI executable is produced at `target\release\justnotes.exe`.

## Development workflow

- `main`: stable baseline.
- `develop`: integration branch.
- Focused `feature/*`, `fix/*`, `refactor/*`, `test/*` and `docs/*` branches.
- Ordinary work is integrated through pull requests into `develop`.
- Use Red-Green-Refactor for behavior-sized tasks; publish only passing states.
- Review the full diff and report only commands and test outcomes that were actually observed.

See [AGENTS.md](AGENTS.md), [CONTRIBUTING.md](CONTRIBUTING.md) and the [development plan](docs/PLAN.md).

## Documentation

- [Development plan](docs/PLAN.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Requirements and status](docs/REQUIREMENTS.md)
- [Phase 2 manual acceptance checklist](docs/PHASE-2-ACCEPTANCE.md)
- [Architecture decision records](docs/decisions/)

## Explicit exclusions

Session auto-restore, spell checking, syntax highlighting, plugins, advanced printing, Fluent/Mica styling, accounts, cloud synchronization, AI features and background telemetry are outside the current product scope.
