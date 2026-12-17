# JustNotes — Development Plan

## Product objective

Build a lightweight, native Windows alternative to the classic Notepad experience. The application should focus on the functions expected from a straightforward text editor—editing plain text, tabs, creating/opening/saving files, search, and essential preferences—without AI features, accounts, cloud services, telemetry, or unrelated product additions.

The primary engineering priorities are low RAM use, small disk footprint, fast startup, and responsive editing. Rust is selected for a native compiled application and control over dependencies; using Rust alone does not prove that the application will be lighter. Compare actual measurements against Windows Notepad under documented, equivalent conditions.

**Compatibility boundary:** the target is the classic, focused Notepad workflow, not feature parity with every current or future Windows Notepad capability. New features require an explicit scope decision.

## Key architectural decisions

- Do not implement a text editor from scratch. Use the native Windows multiline `EDIT` control as the initial editing surface.
- Use Rust and the official `windows` crate.
- No UI frameworks such as egui, iced, or Tauri.
- One native executable; no installer initially.
- Design the document model for multiple documents from day one: `Vec<Document>` plus an active-document identity/index. Each `Document` is associated with its EDIT control and metadata (path, modified state, encoding, and EOL).
- Keep file bytes and the EDIT control's in-memory text representation separate.

## Performance principles

- Keep runtime dependencies and background work to a minimum.
- Avoid telemetry, network access, account systems, AI integrations, and unnecessary services.
- Prefer native controls and Windows APIs where they provide the required behavior.
- Measure release builds, not debug builds, for binary size and runtime comparisons.
- Record memory conditions (idle/open document, document size, number of tabs, warm/cold start) and compare with Windows Notepad using the same workload.
- Treat the single-digit-MB memory objective as aspirational. Do not trade correctness or stability for an unverified number.

## Target structure

```
JustNotes/
├── Cargo.toml
├── Cargo.lock
├── src/
│   ├── main.rs
│   ├── app.rs
│   ├── menu.rs
│   ├── file.rs
│   ├── find.rs
│   ├── settings.rs
│   └── win32.rs
├── tests/
├── docs/
└── README.md
```

Modules and test locations may evolve as implementation makes their responsibilities clearer. Do not create empty modules solely to match this diagram.

## Cargo and release configuration

Use Rust stable, edition 2021 initially, and the official `windows` crate. Add only the Win32 feature modules required by the APIs actually used; do not enable a speculative superset. The initial candidate features include Foundation, Gdi, LibraryLoader, Controls, Controls_Dialogs, Input_KeyboardAndMouse, Shell, and WindowsAndMessaging. Add DWM only if a concrete feature needs it.

Use a Windows GUI subsystem so the application does not open a console. Tune the release profile for compact output only after measuring the effect of options such as size optimization, LTO, one codegen unit, stripping, and abort-on-panic.

## Development method: TDD

Every behavior-sized task follows **Red-Green-Refactor**:

1. **Red:** write focused tests first and run them. Observe and inspect the expected failure; distinguish it from test/build setup failures.
2. **Green:** implement the minimum code required to pass.
3. **Refactor:** improve the design while keeping tests green.
4. Run formatting, relevant tests, static checks, and builds; inspect the full diff.

Do not create all future tests in advance. Add tests alongside each small capability. Keep the Red state local and uncommitted; only publish a passing state so GitHub Actions remains a useful quality gate. Use automated tests for pure logic and file behavior. For native window/message behavior that cannot be tested reliably in CI, maintain explicit manual test steps.

## Delivery sequence

Each numbered item is a separate, small task or prompt. Do not ask the coding agent to implement an entire phase at once.

### Phase 0 — Project and quality foundation

0.1. Initialize the minimal Cargo project and test layout. Add the smallest meaningful tests for the initial document-state model first, observe the expected Red result, implement the minimum model, and reach Green. Keep Win32 UI out of this task.

0.2. Confirm GitHub Actions runs formatting, Clippy, tests, compilation, and release build on Windows x64. Ensure the workflow is green on the first Rust-enabled commit.

### Phase 1 — Core single-window editor

1. Create the main native Win32 window and message loop.
2. Add the multiline EDIT child control and resize it with the parent.
3. Add native File/Edit/View menus and command routing.
4. Implement New/Open/Save/Save As for the active document.
5. Add unsaved-change prompts, modified-state tracking, and a dynamic window title.
6. Support opening a path at startup and file drag-and-drop.

### Phase 2 — Tabs and essential document workflow

7. Add native tabs using `SysTabControl32`, with one EDIT child per document. Switching tabs shows the corresponding control and hides inactive ones, preserving selection and undo state where Windows supports it.
8. Add new-tab behavior, close-tab behavior, Ctrl+W, and per-document unsaved-change handling.
9. Verify document lifecycle, active-document routing, and resource cleanup with tests where possible and a documented manual UI checklist.

### Phase 3 — Text compatibility and daily-use features

10. Detect UTF-8, UTF-16 LE, and UTF-16 BE BOMs. Without a BOM, assume UTF-8 and define/test a fallback policy for invalid byte sequences.
11. Normalize line endings for the EDIT control's representation and preserve the original document EOL convention when saving.
12. Add Find/Replace using native common dialogs and registered notifications.
13. Add Go To Line, Select All, F5 date/time insertion, and zoom controls.
14. Add word wrap. Recreating the EDIT control may be necessary; preserve text, selection, and document state during the transition.
15. Evaluate an optional status bar for line/column, encoding, and EOL.

### Phase 4 — Modest customization and polish

16. Add font selection through the native Choose Font dialog.
17. Add a dark editing area and title-bar treatment. Native menus may remain light if dark-mode support adds disproportionate complexity.
18. Persist settings and window geometry under `%APPDATA%\JustNotes\`.
19. Add an application icon, manifest, and Per-Monitor V2 DPI awareness.
20. Add rounded window corners where supported, with graceful fallback.

## Explicitly out of scope

Session auto-restore, spell checking, syntax highlighting, plugins, advanced printing, Fluent/Mica styling, accounts, cloud synchronization, AI features, and background telemetry.

## CI quality gate

GitHub Actions should run on Windows x64 for pushes and pull requests to `main` and `develop`:

- `cargo fmt --all -- --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test --all-targets`
- `cargo check`
- `cargo build --release`

The documentation validation job may run before a Cargo project exists. The Rust job should be conditional on `Cargo.toml` existing. Keep the pipeline simple; add matrix builds or extra platforms only when the supported platform scope expands.

## Verification strategy

### Automated tests

Prioritize deterministic tests for document-state transitions, path/title derivation, encoding detection/serialization, EOL conversion, and file operations. Test the behavior, including error cases. Do not claim these tests validate native UI interactions.

### Manual Windows test corpus

- Empty file.
- Accented characters and emoji.
- UTF-16 file.
- LF-only file from Linux.
- Representative large text file.
- Close with unsaved changes.
- Open multiple files and switch tabs.
- Drag and drop a file.
- Resize, minimize, restore, and close the window.

### Performance evaluation

Compare release JustNotes and Windows Notepad under the same Windows version and equivalent conditions. Record executable size, process memory (including private bytes/private working set where available), startup behavior, document size, and number of open documents. Repeat measurements and report methodology. No numeric performance claim is accepted without measurements.

## Known technical risks

- Win32 API signatures and feature gates depend on the selected `windows` crate version.
- The native EDIT control has limits and behavior that must be validated against intended document sizes and features.
- Native message handling, tab/document lifecycle, encoding conversion, and dark-mode behavior require careful testing.
- Windows UI automation may not be practical for every interaction; document manual validation honestly.
