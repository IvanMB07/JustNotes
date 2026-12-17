# JustNotes — Architecture Overview

## Architectural style

JustNotes is a small, single-process Win32 desktop application. Rust owns application orchestration and state; Windows provides the native windowing system, common dialogs, and text-editing control.

**Implementation status:** the repository contains a Rust library with pure document/application models and a native Win32 GUI executable. The current executable provides a main window with an integrated dark theme, message loop, native `SysTabControl32` tabs, one themed multiline `EDIT` control per document, native File/Edit/Help menus with accelerators, native dialogs, strict UTF-8 (optional BOM) file operations, per-document unsaved-change prompts and dynamic titles. Broader encoding/EOL support remains planned.

## Implemented components

### Entry point — src/main.rs

- Declares `#![windows_subsystem = "windows"]` so release and debug binaries use the Windows GUI subsystem.
- Calls `justnotes::window::run()`.
- On fatal startup error, calls `justnotes::window::show_error_dialog()` to present a native `MessageBoxW` error dialog. This is the last-resort GUI error channel.

### Window and EDIT surface — src/window.rs

- Creates the theme GDI resources before registering the window class `JustNotesMainWindow`; the class uses the owned charcoal brush as `hbrBackground` with `CS_HREDRAW | CS_VREDRAW`, the arrow cursor, and the custom window procedure.
- Creates a resizable top-level window with `WS_OVERLAPPEDWINDOW`, 800x600 initial size, and `CW_USEDEFAULT` position; the title is derived from the active document (`Untitled - JustNotes`, `document.txt - JustNotes`, or `*document.txt - JustNotes` when modified).
- Creates a multiline child `EDIT` control with `WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_HSCROLL | ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL | ES_WANTRETURN`.
- Positions the `EDIT` control over the main window's full client area initially and after every `WM_SIZE`.
- Handles `WM_CTLCOLOREDIT` and `WM_CTLCOLORSTATIC` by setting the control device-context colors and returning the owned class background brush.
- Forwards `WM_SETFOCUS` to the `EDIT` control so the editing surface receives initial focus.
- Attaches the native menu bar created by `menu.rs` and stores UI-owned `WindowState` in `GWLP_USERDATA` as a boxed pointer freed in `WM_NCDESTROY`: `AppState`, the EDIT HWND and a change-suppression flag. `Document`/`AppState` remain Win32-free.
- Starts with one untitled document; `EN_CHANGE` reads the native `EM_GETMODIFY` flag to update document modified state and title without copying the full EDIT text on every keystroke. Full text is read on save, and the document's content/path/modified state are updated only after a successful write. Open/New replace the active document only after successful read/preparation.
- Dispatches `WM_COMMAND` command IDs for menu selections and accelerator notifications, routes edit operations (Undo, Cut, Copy, Paste, Select All) to the native EDIT control, implements Ctrl+Delete/Ctrl+Backspace word deletion with UTF-16 range helpers, and shows About/error/unsaved-change dialogs through `dialogs.rs`.
- Enforces unsaved-change confirmation through the reusable `AppState::confirm_modified_document` policy for New, Open, Exit and `WM_CLOSE`; Save must succeed before the action continues, Cancel aborts, and Don't Save discards.
- Runs `GetMessageW` / `TranslateAcceleratorW` / `TranslateMessage` / `DispatchMessageW`; the accelerator table is RAII-owned by `menu.rs`.
- Requests the native DWM dark title bar before showing the window; failure is non-fatal.
- Handles `WM_DESTROY` by posting `WM_QUIT`; `WM_CLOSE` confirms discard before using the default destruction path.
- On startup or message-loop failure, destroys the main window (and its child control) before returning an error; unregisters the window class after the message loop finishes and only then releases the theme brush.
- Converts error text to null-terminated UTF-16 with the unit-tested helper in `win32.rs`; static Win32 strings use the `windows` crate's `w!` literals.

### Menus, commands and accelerators — src/menu.rs

- Defines `Command` (New, Open, Save, SaveAs, Exit, Undo, Redo, Cut, Copy, Paste, SelectAll, DeleteNextWord, DeletePreviousWord, About) with unique IDs 1001–1014 and `from_id` round-trip resolution.
- Builds File/Edit/Help popup menus and the top-level menu bar with `CreateMenu`/`CreatePopupMenu`/`AppendMenuW`; failure paths destroy any partially created menus. `SetMenu` transfers menu ownership to the main window.
- Builds an accelerator table with `CreateAcceleratorTableW` wrapped in `Accelerators` RAII (`DestroyAcceleratorTable` on drop) for Ctrl+N/O/S, Ctrl+Shift+S, Ctrl+Z/Y, Ctrl+X/C/V/A, Ctrl+Delete and Ctrl+Backspace.
- Redo is shown grayed/disabled and its accelerator is a no-op because the classic Win32 EDIT control supports undo only.

### Dialogs and file I/O — src/dialogs.rs, src/file.rs

- `dialogs.rs` wraps native `GetOpenFileNameW`/`GetSaveFileNameW` (`OFN_EXPLORER`, file/path existence checks, overwrite prompt for Save, `OFN_NOCHANGEDIR`, text/all file filters, default `txt` extension), `MessageBoxW` error/about/unsaved prompts (Save/Don't Save/Cancel) and maps unknown/closed prompt results to Cancel.
- `file.rs` reads strict UTF-8, strips an optional UTF-8 BOM and records `Encoding::Utf8Bom`; UTF-16 LE/BE BOMs return a comprehensible unsupported-encoding error; invalid UTF-8 returns an explicit error; `from_utf8_lossy` is never used. Writing emits UTF-8 with a BOM only when the document encoding is `Utf8Bom`.
- **Safe save mechanism**: `write_text_file` creates a uniquely named temporary file in the same directory using `create_new` to avoid collisions, writes all bytes, calls `flush` and `sync_all`, drops the handle, then atomically replaces the target using `MoveFileExW` with `MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH` on Windows (which replaces an existing destination or creates it if absent) or `fs::rename` on other platforms. If any step fails before the replacement, the original file is untouched and the temporary file is cleaned up. Errors are reported as distinct `FileError` variants (`Write`, `Sync`, `Replace`, `Cleanup`) with the target path and underlying OS error.
- Encoding/EOL preservation beyond UTF-8/BOM is deferred; full UTF-16 decoding and EOL normalization are not implemented.

### Visual theme — src/theme.rs

The integrated dark theme is fixed and centralized in `src/theme.rs`:

- Palette: background `#191B20` (charcoal), primary text `#ECEEF2` (soft white), accent `#FF7B1D` (orange).
- `colorref()` converts 8-bit RGB channels into the Win32 `0x00BBGGRR` byte order; unit tests assert the palette values and conversion byte order.
- `ThemeResources` owns the single solid charcoal GDI brush (`CreateSolidBrush`) and deletes it with `DeleteObject` in `Drop`. It is created in `run()` before `RegisterClassExW`, borrowed for the window class background and returned from `WM_CTLCOLOREDIT`/`WM_CTLCOLORSTATIC`, and dropped after `UnregisterClassW` when no class or window can reference it. No GDI object is created on repaint or inside the window procedure.
- `color_edit_control()` applies `SetTextColor`, `SetBkColor`, and `SetBkMode(OPAQUE)` to the `EDIT` device context supplied by Windows when the control asks its parent for colors.
- `apply_dark_title_bar()` calls `DwmSetWindowAttribute` with `DWMWA_USE_IMMERSIVE_DARK_MODE` (attribute 20), with attribute 19 as fallback for Windows 10 version 1809. Any DWM error is ignored as non-fatal so unsupported Windows versions keep the native system title bar and caption buttons.
- Text selection uses the native `EDIT` control's system highlight colors, and the caret remains the native blinking caret. The orange accent is defined for future interactive accents; it is not applied to body text or selection, where it could reduce contrast.
- No custom text layout, selection drawing, or title-bar replacement is implemented. Native scrollbars remain system-themed and may appear light in some Windows configurations.

### HWND ownership and lifecycle

ADR-0003 records the ownership decision:

- The Win32 UI layer (`src/window.rs`) owns creation and destruction of the main window and the `EDIT` control.
- The main window owns the `EDIT` control through the Win32 parent-child relationship. `DestroyWindow` on the main window automatically destroys the child control; no separate manual child destruction is required.
- The main window's `GWLP_USERDATA` stores a boxed `WindowState` owned by the UI layer (`AppState`, the non-owning EDIT `HWND`, and change-suppression state); it is freed exactly once in `WM_NCDESTROY`. The main window also owns the attached menu through Win32.
- `Document` and `AppState` contain no native handles and remain independent of Win32. The UI layer synchronizes native EDIT state with the active document.
- When multiple documents and tab controls are introduced, the UI layer will extend its document-to-control association and native lifecycle; the domain model will not store HWNDs.

### Document — src/document.rs

Current fields:
- Optional `PathBuf`.
- In-memory `content: String` (synced on load/save; not copied from EDIT on every keystroke).
- Modified flag.
- `Encoding` enum: UTF-8, UTF-8 with BOM, UTF-16 LE, UTF-16 BE.
- `EolFormat` enum: LF, CRLF, CR.
- Methods include `from_loaded`, content accessors, and `window_title` (`*` marker when modified).

`file.rs` currently reads/writes strict UTF-8 with optional UTF-8 BOM and rejects UTF-16 BOMs with an explicit error. UTF-16 decoding, legacy encodings, EOL detection/normalization/preservation, and general encoding serialization remain planned.

### AppState — src/app.rs

Current responsibilities:
- Owns `Vec<Document>`.
- Tracks the active document with `Option<usize>`.
- Adds, creates, selects, replaces and closes documents.
- Returns references to the active document and derives the application window title.
- Provides `confirm_modified_document`, a reusable Save/Don't Save/Cancel policy shared by New, Open, Exit and close flows; Save continues only when the save callback succeeds.

It does not create or destroy Windows resources. The window layer connects one visible `EDIT` control to the active document and handles prompts and file operations around this state.

## Module map

| Module | Responsibility | Status |
|---|---|---|
| `main.rs` | GUI entry point, subsystem configuration, fatal error dialog | Implemented |
| `window.rs` | Win32 class registration, main window, message loop, EDIT child integration, command dispatch, file flows, unsaved prompts, dynamic title, window-state lifecycle | Implemented for Phase 1 single-document surface |
| `theme.rs` | Fixed dark palette, GDI brush ownership, EDIT color setup, DWM dark title-bar request | Implemented |
| `app.rs` | Application state, document collection, active-document selection/replacement, unsaved-change policy | Implemented |
| `document.rs` | Document content/metadata and title derivation | Implemented; Win32-free |
| `menu.rs` | Native menu bar, command identifiers, accelerators, command ID round-trip | Implemented |
| `dialogs.rs` | Native Open/Save As dialogs, error/about/unsaved-change message boxes | Implemented |
| `file.rs` | Strict UTF-8 (+ optional BOM) file reading/writing and explicit encoding errors | Implemented; UTF-16/EOL work deferred |
| `find.rs` | Find/Replace dialog integration and search notifications | Not implemented |
| `settings.rs` | Font, zoom, configurable theme, word wrap and persisted preferences | Not implemented |
| `win32.rs` | Shared null-terminated UTF-16 helper | Implemented |

Modules are introduced when a concrete responsibility exists, not as empty placeholders.

## Text editing surface

Use the native multiline Win32 `EDIT` control as the initial editing surface. Do not implement text layout, cursor movement, selection, clipboard, or undo machinery independently unless a demonstrated platform limitation requires a documented architectural change.

Current limitations of the implemented `EDIT` surface:
- One control and one visible document; no tabs or per-document controls.
- Fixed dark colors only; no configurable theme or light theme.
- Native selection colors and scrollbars are OS-controlled; scrollbars and native menus may remain light in some Windows configurations.
- Redo is not available (native EDIT supports undo only); word wrap, zoom, and font customization are not implemented.
- Startup file path and drag-and-drop opening are not implemented.
- Full UTF-16/legacy encoding support and EOL preservation are not implemented; only UTF-8 with optional BOM is supported.

## Future document and UI lifecycle

The application model supports multiple documents. When tabs are added in Phase 2, the UI layer will:

- Create and destroy each per-document `EDIT` control.
- Maintain the association between document identity/index and native control in UI-owned state.
- Synchronize the visible control and command routing when the active document changes.
- Ensure each control is destroyed exactly once when its document closes or the main window is destroyed.

Do not assume that storing a handle makes the document its owner. Keep HWND lifetime tied to the Win32 UI layer unless an explicit ADR justifies another model.

## File representation

Keep file bytes and EDIT-control text representation separate. `src/file.rs` is the file layer and currently:
- Detects a UTF-8 BOM and strips it from in-memory text while remembering `Encoding::Utf8Bom`.
- Decodes remaining bytes as strict UTF-8; invalid sequences return an explicit error rather than lossy replacement.
- Rejects UTF-16 LE/BE BOMs with a clear unsupported-encoding error.
- Writes UTF-8 bytes, re-adding the BOM only when the encoding is `Utf8Bom`.

Still planned: UTF-16 decoding and legacy encoding policy, EOL detection/normalization/preservation, and serialization to encodings other than UTF-8. Any fallback for ambiguous or invalid encodings must be explicit, tested, and documented.

## Resource and safety rules

- Prefer RAII wrappers and narrow unsafe boundaries where practical.
- Every unsafe block must explain pointer/handle validity, ownership, lifetime, and other relevant invariants.
- GDI resources are owned by `ThemeResources`; do not create brushes or other GDI objects per paint or inside the window procedure, and do not delete a brush while a window class or device context can still use it.
- Do not silently ignore Win32 failures. Window-procedure paths that cannot return errors (resize, focus forwarding) and unsupported DWM title-bar attributes document why a failure is non-fatal; startup and message-loop failures are propagated and shown via `MessageBoxW`.
- No `unwrap()` or `expect()` on Win32 calls or recoverable runtime paths.
- Use correctly encoded, null-terminated UTF-16 strings for Win32 APIs (`w!` literals or the tested `to_wide_null` helper).
- UI handles and callbacks must respect Win32 lifetime and threading rules.
- All `unsafe` code is confined to thin Win32 wrapper functions in `window.rs`, `theme.rs`, `menu.rs` (menu/accelerator creation) and `dialogs.rs` (message boxes/common dialogs), using narrow blocks with safety comments.

## Status

The current tested implementation includes the document/application-state library, UTF-8/BOM file I/O layer, command/menu/accelerator definitions, dialog wrappers, UTF-16 helper, and the Phase 1 Win32 window/EDIT surface with an integrated dark theme and best-effort DWM dark title bar. New/Open/Save/Save As, unsaved-change prompts, dynamic title, native menus/shortcuts and About are implemented for the single visible document. Tabs, startup/drag-and-drop opening, configurable themes and preferences, broader encoding/EOL support, Find/Replace, zoom and word wrap remain planned work. Record material architectural changes as Architecture Decision Records under `docs/decisions/`.
