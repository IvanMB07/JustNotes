# JustNotes — Development Plan

## Objective

Build a lightweight clone of the classic Windows Notepad, using native Win32 controls, with basic tabs. Windows only; no AI, accounts, or cloud services. A single-digit-MB memory footprint is an optimization target to measure, not a promise.

## Key architectural decision

Do not implement a text editor from scratch. Use the native Windows `EDIT` control as a child of the main window. It provides text input, cursor, selection, undo, clipboard integration, IME input, and painting. Application code orchestrates menus, files, search, zoom, and theme.

- Rust crate: official `windows` bindings.
- No UI frameworks such as egui, iced, or Tauri.
- One executable; no installer initially.

## Target structure

```
JustNotes/
├── Cargo.toml
├── src/
│   ├── main.rs
│   ├── app.rs
│   ├── menu.rs
│   ├── file.rs
│   ├── find.rs
│   ├── settings.rs
│   └── win32.rs
├── docs/
│   ├── PLAN.md
│   ├── ARCHITECTURE.md
│   ├── REQUIREMENTS.md
│   └── decisions/
└── README.md
```

The application state must be designed for multiple documents from day one: a `Vec<Document>` plus an active-document index. Each `Document` owns its EDIT control handle and document metadata (path, modified state, encoding, and line-ending format). Initially there may be only one document, but the model must not be a single global document.

## Cargo configuration

Use Rust edition 2021 and the official `windows` crate. Select the required Win32 feature modules as implementation needs become clear. The initial dependency feature set is expected to cover:

- `Win32_Foundation`
- `Win32_Graphics_Gdi`
- `Win32_Graphics_Dwm`
- `Win32_System_LibraryLoader`
- `Win32_UI_Controls`
- `Win32_UI_Controls_Dialogs`
- `Win32_UI_Input_KeyboardAndMouse`
- `Win32_UI_Shell`
- `Win32_UI_WindowsAndMessaging`

Use a Windows GUI subsystem so the application does not open a console. Release profile targets compact binaries (`opt-level = "s"`, LTO, one codegen unit, stripping, and abort-on-panic), subject to verification.

## Phase 1 — MVP

1. Main Win32 window with File/Edit/View menus and a multiline EDIT control filling the client area; resize it on `WM_SIZE`.
2. Configure the EDIT text limit deliberately and verify actual behavior for large documents.
3. New, Open, Save, and Save As using native common file dialogs.
4. Prompt before closing when the active document has unsaved changes; use the EDIT modified flag.
5. Window title shows the file name and modified marker.
6. Accept a file path from the command line and support drag-and-drop via `WM_DROPFILES`.

## Phase 2 — Daily usability

7. Encoding support: detect UTF-8, UTF-16 LE, and UTF-16 BE BOMs. Without a BOM, assume UTF-8 and define a documented fallback policy for invalid byte sequences. Save using the encoding selected for that document.
8. Line endings: normalize text for the EDIT control's expected CRLF representation and preserve the original document EOL format when saving.
9. Find/Replace using the common Win32 Find/Replace dialogs and registered notification message.
10. Go To Line, Select All, F5 date/time insertion, zoom with Ctrl+mouse wheel and Ctrl +/-.
11. Word wrap. The EDIT control may need to be recreated with appropriate horizontal-scroll styles; preserve text, selection, and document state during the transition.
12. Optional, initially hidden status bar showing line/column, encoding, and EOL.

## Phase 3 — Customization

13. Font selection via the native Choose Font dialog; default to Cascadia Code or Consolas when available.
14. Dark theme for the edit area and title bar. Native dark menus are a known complexity and may remain light initially.
15. Persist settings and window geometry under `%APPDATA%\JustNotes\`.
16. Application icon and manifest with Per-Monitor V2 DPI awareness.

## Phase 4 — Tabs and basic settings

17. Native `SysTabControl32` tabs, one EDIT child per document. Switching tabs shows the corresponding EDIT control and hides the others. Add a new-tab affordance, middle-click close, Ctrl+W, and unsaved-change prompts.
18. A simple settings dialog for font, size, light/dark theme, word wrap, and default zoom.
19. Rounded window corners where supported by Windows 11; unsupported systems should degrade gracefully.

## Explicitly out of scope

Session auto-restore, spell checking, syntax highlighting, plugins, advanced printing, Fluent/Mica styling, accounts, cloud services, and AI functionality.

## OpenCode working method

Use small, bounded tasks rather than asking the agent to build the entire application at once. For each task:

1. Inspect the current code and relevant documentation.
2. Agree on a small implementation plan when the task is non-trivial.
3. Implement one coherent change.
4. Run relevant checks/tests and inspect the diff.
5. Report evidence, limitations, and the next step.

Suggested implementation sequence:

1. Create a minimal Win32 window and File/Edit/View menus. Keep the document model as `Vec<Document>` from the start.
2. Add a multiline EDIT control belonging to the active Document and resize it on `WM_SIZE`.
3. Implement New/Open/Save/Save As for the active Document.
4. Add unsaved-change handling and window-title updates.
5. Continue through the phases above, one bounded capability at a time.

## Repository agent rules

See the root `AGENTS.md`. In particular:
- Use only the official `windows` crate for Win32 bindings; no UI frameworks.
- Explain every unsafe block with its safety rationale.
- Avoid `unwrap()` in user-driven operations; report recoverable errors through appropriate UI.
- Pass null-terminated UTF-16 strings to Win32 APIs.
- Do not claim tests or commands passed unless actually executed.

## Known technical risks

- Exact signatures and feature gates in the `windows` crate vary by crate version; consult compiler diagnostics and current crate documentation.
- Win32 message handling and dark native menus require careful validation.
- EDIT control limitations and memory behavior must be measured, especially with large files and multiple open documents.

## Verification strategy

### Build
- `cargo check`
- `cargo build`
- `cargo build --release`

### Manual test corpus
- Empty file.
- Accented characters and emoji.
- UTF-16 file.
- LF-only file from Linux.
- 10 MB text file.
- Close with unsaved changes.
- Drag and drop a file.

### Memory measurement
Compare JustNotes and Windows Notepad with the same test document. Record process memory (including PrivateMemorySize64) and test conditions. The target below 10 MB is aspirational and must be reported with actual measurements, not assumed.

## Initial effort estimate

The original planning estimate is 1–2 days for the MVP and roughly another week of part-time work for daily-use features. These are informal estimates, not commitments; actual effort depends on Win32 integration and debugging.
