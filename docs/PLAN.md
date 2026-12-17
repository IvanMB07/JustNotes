# JustNotes — Development Plan

## Product objective

Build a lightweight, native Windows alternative to the classic Notepad workflow: plain-text editing, tabs, standard file operations, search, and modest preferences. Exclude AI, accounts, cloud services, telemetry, and unrelated additions.

Priorities are low RAM use, small disk footprint, fast startup, and responsive editing. Rust provides a native compiled application and dependency control; Rust alone does not prove lower resource use. Compare actual measurements against Windows Notepad under documented, equivalent conditions.

## Current progress (18 December 2026)

| Area | Status | Evidence / limitation |
|---|---|---|
| Cargo project foundation | Implemented | Cargo.toml, Cargo.lock, src/lib.rs, src/main.rs |
| Document model | Implemented | src/document.rs; path, modified state, encoding/EOL metadata; no Win32 handles |
| Application document state | Implemented | src/app.rs; collection, active index, add/select/close operations |
| Core and helper tests | Implemented | 76 library/integration tests pass locally (Document, AppState/confirmation, TabsState HWND uniqueness, file I/O, commands, dialogs mapping, UTF-16 conversion, word delete, theme palette/COLORREF conversion) |
| Windows x64 CI | Configured | Windows x64 workflow runs both jobs; see the current PR checks for the latest result |
| Native Win32 main window and message loop | **Implemented** | src/main.rs, src/window.rs; class registration, resizable window, message loop, accelerator handling, window-state cleanup |
| Native multiline EDIT editing surface | **Implemented** | src/window.rs; child EDIT fills client area, resizes with window, edits active document state; Unicode smoke-tested |
| Integrated dark theme | **Implemented** | src/theme.rs; charcoal `#191B20` background, soft white `#ECEEF2` text via `WM_CTLCOLOREDIT`/`WM_CTLCOLORSTATIC`, DWM dark title bar when supported (graceful fallback); fixed theme only |
| Native menus, dialogs and file I/O | **Implemented** | src/menu.rs, src/dialogs.rs, src/file.rs, src/window.rs: native File/Edit/Help menu bar, Cmd IDs 1001–1014, accelerators, Open/Save As common dialogs, error/about/unsaved prompts, UTF-8 (+optional BOM) read/write, dynamic title, modified tracking, unsaved-change flows; Redo disabled (native EDIT lacks redo) |
| Tabs in the UI | **Implemented** | Native `SysTabControl32`, one per-document EDIT, tab switching, close-tab and application-close handling; native desktop behavior pending manual verification |
| Encoding/EOL detection and serialization | Partially implemented | Strict UTF-8 with optional UTF-8 BOM is read/written; UTF-16 BOMs rejected with a clear error; other encodings and EOL preservation deferred |
| Performance measurements | Not started | Executable exists; memory, size, startup and responsiveness measurements pending |

**Current build artifact:** `cargo build --release` builds the library and `target/release/justnotes.exe`, a Windows GUI-subsystem executable.

## Key architectural decisions

- Use the native Windows multiline EDIT control as the initial editing surface; do not build a text editor from scratch.
- Use Rust and the official windows crate. No egui, iced, Tauri, or other UI framework.
- Target one native executable; no installer initially.
- The model supports multiple documents from day one: AppState owns Vec<Document> and tracks the active document index.
- Keep file bytes separate from the EDIT control's in-memory text representation.
- Native HWND ownership is documented in ADR-0003: the Win32 UI layer (`src/window.rs`) owns the main window and EDIT control; `Document` stores no Win32 handle, and any future document-to-control mapping belongs in the UI layer.
- Integrated dark theme and GDI resource ownership are documented in ADR-0004: the palette and a single RAII-owned background brush live in `src/theme.rs`; DWM dark title-bar support is best-effort and version-dependent, with native fallback.

## Performance principles

- Minimize runtime dependencies and background work.
- No telemetry, network access, accounts, or AI integrations.
- Prefer native controls and Windows APIs.
- Measure release builds for binary size and runtime comparisons.
- Record memory conditions (idle/open document, document size, tab count, warm/cold start) and compare with Windows Notepad using the same workload.
- Treat a single-digit-MB memory objective as aspirational, not a promise.

## Current Rust foundation

The package is `justnotes`, edition 2021, and uses `windows = 0.58` with only the Win32 features currently needed by the implementation: `Win32_Foundation`, `Win32_System_LibraryLoader`, `Win32_UI_WindowsAndMessaging`, `Win32_Graphics_Gdi`, `Win32_Graphics_Dwm`, `Win32_UI_Input_KeyboardAndMouse`, and `Win32_UI_Controls_Dialogs`. The unused `tempfile` dev-dependency and speculative features were removed from the manifest.

The release profile sets `opt-level = "z"`, LTO, one codegen unit, stripping, and `panic = "abort"`. These are configuration choices, not validated performance wins. A release executable now exists; measure its size, memory use, and startup behavior before making performance claims.

## Target structure

Current source files are `src/lib.rs`, `src/main.rs`, `src/document.rs`, `src/app.rs`, `src/theme.rs`, `src/window.rs`, `src/menu.rs`, `src/dialogs.rs`, `src/file.rs`, and `src/win32.rs`. Responsibilities:

- `main.rs`: GUI entry point and fatal-error reporting (implemented; delegates to `window.rs`).
- `window.rs`: Win32 window class, main window, message loop, EDIT control, UI-owned `WindowState`/`AppState` integration, command routing, title/dirty tracking and handle lifecycle (implemented for the Phase 1 surface).
- `theme.rs`: fixed dark palette, GDI brush ownership, EDIT coloring and DWM dark title-bar request (implemented).
- `app.rs`: application state, active-document management, reusable unsaved-change confirmation and document replacement (implemented).
- `document.rs`: Win32-free document metadata and content model (implemented).
- `menu.rs`: native menu bar, command identifiers and RAII accelerator table (implemented).
- `dialogs.rs`: native Open/Save As common dialogs, error/about/unsaved-change message boxes (implemented).
- `file.rs`: UTF-8 (optional BOM) text reading/writing and encoding errors (implemented; UTF-16 decoding and EOL preservation deferred).
- `win32.rs`: shared null-terminated UTF-16 helper (implemented).
- `find.rs`: find/replace integration (planned).
- `settings.rs`: user preferences (planned).

Introduce modules when a concrete responsibility exists; do not create empty placeholders.

## Development method: TDD

Every behavior-sized task follows Red-Green-Refactor:

1. **Red:** write focused tests first, run them, and inspect the expected failure. Distinguish behavior failures from setup/build failures.
2. **Green:** implement the minimum code required to pass.
3. **Refactor:** improve design while keeping tests green.
4. Run formatting, relevant tests, static checks, and builds; inspect the full diff.

Add tests incrementally, not speculatively for all future features. Keep Red local and uncommitted; publish only passing states. Use automated tests for pure logic and file behavior. For native window/message behavior that cannot be tested reliably in CI, maintain explicit manual test steps.

## Delivery sequence

Each numbered item is a separate, bounded task. Do not implement an entire phase in one change.

### Phase 0 — Project and quality foundation

**Status: core model and CI foundation implemented.**

- [x] Initialize Cargo project and library crate.
- [x] Implement the initial Document model.
- [x] Implement AppState with multi-document collection and active-document transitions.
- [x] Add focused unit tests for the implemented model.
- [x] Add Windows x64 GitHub Actions validation.
- [x] Fix the workflow so documentation and Rust jobs execute.
- [ ] Reconcile remaining manifest/documentation details as implementation advances (unused dependencies/features, license file, measured release profile).

### Phase 1 — Core single-window editor

**Status: items 1–6 completed, plus the integrated dark theme extension; next is item 7. The phase is not complete.**

1. [x] Resolve ownership/lifetime boundary between Document and native EDIT HWNDs before introducing handles into UI code.
2. [x] Add the Windows GUI executable entry point and create the main native Win32 window with a message loop.
3. [x] Add a multiline EDIT child control and resize it with the parent.
   - [x] Extend with the fixed integrated dark theme: `#191B20` background, `#ECEEF2` text, native Win32 `EDIT` coloring (`WM_CTLCOLOREDIT`/`WM_CTLCOLORSTATIC`), RAII GDI brush ownership, and DWM dark title bar when supported. No configurable themes or light theme yet.
4. [x] Add native File/Edit/Help menus and command routing (with keyboard accelerators; Redo disabled because native EDIT lacks redo).
5. [x] Implement New/Open/Save/Save As for the active document (strict UTF-8, optional UTF-8 BOM; UTF-16 rejected with an explicit error).
6. [x] Add unsaved-change prompts, modified-state tracking, and a dynamic window title.
7. [ ] Support opening a path at startup and file drag-and-drop. **(next task)**

Keep the first UI milestone bounded. It may expose one document even though the model supports several.

### Phase 2 — Tabs and essential document workflow

8. [x] Add native tabs using SysTabControl32, with one EDIT child per document. Switching tabs shows the corresponding control and hides inactive ones, preserving selection and undo state where Windows supports it.
9. [x] Add new-tab behavior, close-tab behavior, Ctrl+W, and per-document unsaved-change handling.
10. [x] Implement document lifecycle and active-document routing with automated model/tests plus a documented manual UI checklist.

### Phase 3 — Text compatibility and daily-use features

11. Detect UTF-8, UTF-16 LE, and UTF-16 BE BOMs. Without a BOM, assume UTF-8 and define/test a fallback policy for invalid byte sequences.
12. Normalize line endings for the EDIT control's representation and preserve the original document EOL convention when saving.
13. Add Find/Replace using native common dialogs and registered notifications.
14. Add Go To Line, Select All, F5 date/time insertion, and zoom controls.
15. Add word wrap. Recreating the EDIT control may be necessary; preserve text, selection, and document state during the transition.
16. Evaluate an optional status bar for line/column, encoding, and EOL.

### Phase 4 — Modest customization and polish

17. Add font selection through the native Choose Font dialog.
18. Add optional configurable theme selection/accent customization. The fixed integrated dark theme and DWM dark title-bar request are implemented in Phase 1; native menus may remain light if dark-mode support adds disproportionate complexity.
19. Persist settings and window geometry under %APPDATA%\JustNotes\.
20. Add an application icon, manifest, and Per-Monitor V2 DPI awareness.
21. Add rounded window corners where supported, with graceful fallback.

## Explicitly out of scope

Session auto-restore, spell checking, syntax highlighting, plugins, advanced printing, Fluent/Mica styling, accounts, cloud synchronization, AI features, and background telemetry.

## CI quality gate

GitHub Actions runs on Windows x64 for pushes and pull requests to main and develop:

- cargo fmt --all -- --check
- cargo clippy --all-targets -- -D warnings
- cargo test --all-targets
- cargo check
- cargo build --release

A separate documentation job checks required repository documents. Both jobs were observed passing in the PR #2 validation run after removal of the unsupported job-level hashFiles() condition.

## Verification strategy

### Automated tests

Prioritize deterministic tests for document-state transitions, path/title derivation, encoding detection/serialization, EOL conversion, and file operations. Test behavior, including error cases. Do not claim these tests validate native UI interactions.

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

### Phase 1 window smoke checks (17 December 2026)

Executed locally against `target/release/justnotes.exe` using Win32 API checks (not part of CI):

- Main window is visible with class `JustNotesMainWindow` and title `JustNotes`, created as a resizable `WS_OVERLAPPEDWINDOW` window.
- Child `EDIT` exists with `WS_CHILD`, `WS_VISIBLE`, `WS_VSCROLL`, `ES_MULTILINE`, `ES_AUTOVSCROLL`, and `ES_WANTRETURN`.
- `EDIT` fills the client area initially and after resizing the main window.
- `EDIT` accepts and returns Unicode text (accented characters and emoji) via `WM_SETTEXT`/`WM_GETTEXT`, and accepts character input via `WM_CHAR`.
- Posting `WM_CLOSE` terminates the process with exit code 0.
- The release executable uses the Windows GUI PE subsystem.

### Phase 1 dark theme checks (17 December 2026)

Executed locally against `target/release/justnotes.exe` with Win32 API checks and screen captures (not part of CI; one Windows 11 development environment):

- Captured EDIT background is `#191B20`; rendered text pixels are `#ECEEF2`; no large white background region was present in the captured window.
- Text selection uses the native system highlight colors (observed `#0078D4` highlight with `#FFFFFF` selected text) and remains legible.
- The native caret is owned by the `EDIT` control and visibly rendered over the dark background.
- `DwmGetWindowAttribute` reported `DWMWA_USE_IMMERSIVE_DARK_MODE` as active; the native dark title bar and native caption buttons appeared in the capture.
- `WM_SIZE` resizing, minimize/maximize/restore, and Unicode text continued to work; the EDIT control still filled the client area.
- `GetGuiResources` reported the same GDI object count before and after repeated resize/repaint cycles.
- `WM_CLOSE` exited with code 0; release PE subsystem remained Windows GUI (2).

### Phase 1 file, menu and dialog smoke checks (17 December 2026)

Executed locally against `target/release/justnotes.exe` using Win32 control/message automation (not part of CI; one Windows 11 development environment; 43 assertions passed):

- Initial window title was `Untitled - JustNotes` with an empty themed `EDIT` and a native menu bar with top-level `&File`, `&Edit`, `&Help` (6/8/1 items respectively); Redo was grayed/disabled.
- Menu/accelerator commands were dispatched with `WM_COMMAND` notification codes 0 (menu) and 1 (accelerator); typing marked the title `*Untitled - JustNotes`, and Ctrl+Delete removed the next word while Ctrl+Backspace removed the previous word; Select All selected the full text.
- Save As opened the native dialog, wrote UTF-8 bytes, cleared the native modify flag and updated the title to the file name; Save on the existing path rewrote the file without prompting.
- Unsaved-change prompts appeared for New, Open, Exit and window close; Cancel kept content and modified state, Don't Save discarded edits, and Save continued only after a successful Save As. Cancelling Save As during a prompt aborted the pending action.
- Open loaded UTF-8 text with accents/emoji; invalid UTF-8 and UTF-16 LE BOM files produced explicit error dialogs and left the current document/title unchanged; a UTF-8 BOM file round-tripped with its BOM preserved.
- Saving to a read-only file produced a save error, left the file unchanged, and kept the modified title and editor content.
- Synthetic key messages routed through `TranslateAcceleratorW` were observed to open Save As (Ctrl+S), open the unsaved prompt on New (Ctrl+N), and delete the previous word (Ctrl+Backspace).

Pending manual verification for this milestone:

- Physical keyboard typing/shortcut combinations and visual inspection of native menus, dialogs, message boxes, and focus/caret behavior on a real desktop session.
- Clean-machine Windows 10/11 x64 checks, alternate DPI/scaling, and dark-menu/scrollbar appearance under different Windows themes.
- Large-file behavior, permission-denied/missing-file dialogs chosen interactively, and final UTF-16/legacy encoding policy.

Pending manual/version verification (not yet performed):

- Physical keyboard typing, selection/clipboard shortcuts, mouse caret placement, and visual inspection on a real display.
- Windows 10 (including the attribute-19 title-bar fallback) and clean-machine Windows 10/11 x64 checks; dark title-bar support is version-dependent and not guaranteed.
- Subjective visual review of native light scrollbars on configurations where they remain system-themed, and of selection contrast under other Windows accent/theme settings.

Pending manual verification from the earlier Win32 surface (not yet performed):

- Physical keyboard typing, Enter/line breaks, selection, clipboard shortcuts, and mouse caret placement.
- Visual inspection of window frame, scrollbars, caret, and startup focus.
- Minimize, maximize, restore, Alt+F4, and repeated launch/close cycles.
- Clean-machine Windows 10 and Windows 11 x64 compatibility checks.

### Performance evaluation

Compare release JustNotes and Windows Notepad under the same Windows version and equivalent conditions. Record executable size, process memory (including private bytes/private working set where available), startup behavior, document size, and number of open documents. Repeat measurements and report methodology. No numeric performance claim is accepted without measurements.

### Phase 2 native manual checklist

Pending visual and interaction verification:

- Start with one empty Untitled tab.
- Create multiple tabs and enter different text in each.
- Switch repeatedly and verify cursor, selection, scroll and undo are preserved.
- Open several files and switch between them.
- Save and Save As documents while each tab is active or inactive.
- Close unmodified, modified-Save, modified-Don't-Save and modified-Cancel tabs.
- Close an inactive tab and the last tab.
- Close the application with several modified documents and cancel/complete prompts.
- Repeat tab create/close cycles and watch for resource leaks.

## Known technical risks

- Win32 API signatures and feature gates depend on the selected windows crate version.
- The native EDIT control has limits and behavior that must be validated against intended document sizes and features.
- Native message handling, tab/document lifecycle, encoding conversion, and dark-mode behavior require careful testing.
- Windows UI automation may not be practical for every interaction; document manual validation honestly.