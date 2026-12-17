# JustNotes — Architecture Overview

## Architectural style

JustNotes is a small, single-process Win32 desktop application. Rust owns application orchestration and state; Windows provides the native windowing system, common dialogs, and text-editing control.

**Implementation status:** the repository contains a Rust library with pure document/application models and a native Win32 GUI executable. The current executable provides a main window, message loop, and one multiline `EDIT` control. Menus, dialogs, file I/O, tabs, and text/document synchronization are planned work.

## Implemented components

### Entry point — src/main.rs

- Declares `#![windows_subsystem = "windows"]` so release and debug binaries use the Windows GUI subsystem.
- Calls `justnotes::window::run()`.
- On fatal startup error, calls `justnotes::window::show_error_dialog()` to present a native `MessageBoxW` error dialog. This is the last-resort GUI error channel.

### Window and EDIT surface — src/window.rs

- Registers the window class `JustNotesMainWindow` with `CS_HREDRAW | CS_VREDRAW`, the arrow cursor, and the system window background brush.
- Creates a resizable top-level window titled `JustNotes` with `WS_OVERLAPPEDWINDOW`, 800x600 initial size, and `CW_USEDEFAULT` position.
- Creates a multiline child `EDIT` control with `WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_HSCROLL | ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL | ES_WANTRETURN`.
- Positions the `EDIT` control over the main window's full client area initially and after every `WM_SIZE`.
- Forwards `WM_SETFOCUS` to the `EDIT` control so the editing surface receives initial focus.
- Runs the standard `GetMessageW` / `TranslateMessage` / `DispatchMessageW` message loop.
- Handles `WM_DESTROY` by posting `WM_QUIT`; `WM_CLOSE` uses the default `DefWindowProcW` destruction path.
- On startup or message-loop failure, destroys the main window (and its child control) before returning an error; unregisters the window class after the message loop finishes.
- Converts error text to null-terminated UTF-16 with a unit-tested helper; static Win32 strings use the `windows` crate's `w!` literals.

### HWND ownership and lifecycle

ADR-0003 records the ownership decision:

- The Win32 UI layer (`src/window.rs`) owns creation and destruction of the main window and the `EDIT` control.
- The main window owns the `EDIT` control through the Win32 parent-child relationship. `DestroyWindow` on the main window automatically destroys the child control; no separate manual child destruction is required.
- The `EDIT` HWND is stored as a non-owning value in the main window's `GWLP_USERDATA` so the window procedure can route `WM_SIZE` and `WM_SETFOCUS` while the main window is alive. The stored value is never used after the main window is destroyed.
- `Document` contains no native handle and remains independent of Win32. The provisional `edit_handle: Option<isize>` field was removed.
- When multiple documents and tab controls are introduced, the UI layer will own the document-to-control association and native lifecycle; the domain model will not store HWNDs.

### Document — src/document.rs

Current fields:
- Optional `PathBuf`.
- Modified flag.
- `Encoding` enum: UTF-8, UTF-16 LE, UTF-16 BE.
- `EolFormat` enum: LF, CRLF, CR.

The encoding and EOL enums are metadata only. There is no byte decoding, encoding detection, EOL normalization, or serialization yet.

### AppState — src/app.rs

Current responsibilities:
- Owns `Vec<Document>`.
- Tracks the active document with `Option<usize>`.
- Adds and creates documents.
- Selects a document by index.
- Closes a document and recalculates the active index.
- Returns references to the active document.

It does not create or destroy Windows resources and does not prompt before closing modified documents. The window layer is not yet connected to `AppState`: the current `EDIT` control is a single native surface without document text binding or commands.

## Module map

| Module | Responsibility | Status |
|---|---|---|
| `main.rs` | GUI entry point, subsystem configuration, fatal error dialog | Implemented |
| `window.rs` | Win32 class registration, main window, message loop, EDIT child creation/resize/focus, handle lifecycle | Implemented for Phase 1 surface |
| `app.rs` | Application state, document collection, active-document selection | Core model implemented; UI coordination pending |
| `document.rs` | Document metadata and state | Initial model implemented; Win32-free |
| `menu.rs` | Native menus, command identifiers and command dispatch | Not implemented |
| `file.rs` | File I/O, encoding detection/serialization and EOL preservation | Not implemented |
| `find.rs` | Find/Replace dialog integration and search notifications | Not implemented |
| `settings.rs` | Font, zoom, theme, word wrap and persisted preferences | Not implemented |
| `win32.rs` | Shared Win32 helpers when a concrete shared responsibility exists | Not created; current small helpers live in `window.rs` |

Modules are introduced when a concrete responsibility exists, not as empty placeholders.

## Text editing surface

Use the native multiline Win32 `EDIT` control as the initial editing surface. Do not implement text layout, cursor movement, selection, clipboard, or undo machinery independently unless a demonstrated platform limitation requires a documented architectural change.

Current limitations of the implemented `EDIT` surface:
- One control only; no tabs or per-document controls.
- No connection to `Document`/`AppState` yet.
- No dynamic title, dirty tracking, menus, or file operations.
- Word wrap, zoom, font, and theme customization are not implemented.

## Future document and UI lifecycle

The application model supports multiple documents. When tabs are added in Phase 2, the UI layer will:

- Create and destroy each per-document `EDIT` control.
- Maintain the association between document identity/index and native control in UI-owned state.
- Synchronize the visible control and command routing when the active document changes.
- Ensure each control is destroyed exactly once when its document closes or the main window is destroyed.

Do not assume that storing a handle makes the document its owner. Keep HWND lifetime tied to the Win32 UI layer unless an explicit ADR justifies another model.

## File representation

Keep file bytes and EDIT-control text representation separate. The future file layer is responsible for:
- Detecting supported BOMs.
- Decoding bytes into Unicode text.
- Normalizing line endings for the EDIT control.
- Retaining document encoding and EOL metadata.
- Converting back to the selected encoding and original EOL convention when saving.

Any fallback for ambiguous or invalid encodings must be explicit, tested, and documented.

## Resource and safety rules

- Prefer RAII wrappers and narrow unsafe boundaries where practical.
- Every unsafe block must explain pointer/handle validity, ownership, lifetime, and other relevant invariants.
- Do not silently ignore Win32 failures. Window-procedure paths that cannot return errors (resize, focus forwarding) document why a failure is non-fatal; startup and message-loop failures are propagated and shown via `MessageBoxW`.
- No `unwrap()` or `expect()` on Win32 calls or recoverable runtime paths.
- Use correctly encoded, null-terminated UTF-16 strings for Win32 APIs (`w!` literals or the tested `to_wide_null` helper).
- UI handles and callbacks must respect Win32 lifetime and threading rules.
- All `unsafe` code is confined to `src/window.rs` and uses narrow blocks with safety comments.

## Status

The current tested implementation includes the document/application-state library, UTF-16 conversion helper, and the Phase 1 Win32 window/EDIT surface. Menus, file operations, dialogs, tabs, encoding/EOL file handling, and preferences remain planned work. Record material architectural changes as Architecture Decision Records under `docs/decisions/`.