# JustNotes — Architecture Overview

## Architectural style

The intended application is a small, single-process Win32 desktop application. Rust will own application orchestration and state; Windows will provide the native windowing system, common dialogs, and text-editing control.

**Implementation status:** the repository currently contains a Rust library and pure application/document models. No Win32 window, message loop, EDIT control, menu, dialog, or executable entry point has been implemented.

## Implemented core

### Document — src/document.rs

Current fields:
- Optional PathBuf.
- Modified flag.
- Encoding enum: UTF-8, UTF-16 LE, UTF-16 BE.
- EolFormat enum: LF, CRLF, CR.
- edit_handle: Option<isize>, currently a placeholder.

The encoding and EOL enums are metadata only. There is no byte decoding, encoding detection, EOL normalization, or serialization yet.

The EDIT handle field is provisional. It is not a typed HWND, does not establish ownership, and is not connected to a live control. Before Win32 integration, decide whether Document owns the native control or whether the UI layer owns HWND creation/destruction and stores only an association. Avoid putting a raw handle in the domain model without a clear lifetime contract.

### AppState — src/app.rs

Current responsibilities:
- Owns Vec<Document>.
- Tracks the active document with Option<usize>.
- Adds and creates documents.
- Selects a document by index.
- Closes a document and recalculates the active index.
- Returns references to the active document.

It does not create or destroy Windows resources and does not prompt before closing modified documents. The UI/controller layer must handle confirmation and native resource lifecycle before calling close operations.

## Target components

| Module | Intended responsibility | Status |
|---|---|---|
| main.rs | GUI entry point, main window creation, message loop | Not implemented |
| app.rs | Application state, document collection, active-document selection | Core model implemented; UI coordination pending |
| document.rs | Document metadata and state | Initial model implemented; handle field provisional |
| menu.rs | Native menus, command identifiers and command dispatch | Not implemented |
| file.rs | File I/O, encoding detection/serialization and EOL preservation | Not implemented |
| find.rs | Find/Replace dialog integration and search notifications | Not implemented |
| settings.rs | Font, zoom, theme, word wrap and persisted preferences | Not implemented |
| win32.rs | Shared Win32 helpers, UTF-16 conversion, error reporting and dialog helpers | Not implemented |

Modules should be introduced when a concrete responsibility exists, not as empty placeholders.

## Target text editing surface

Use a native multiline Win32 EDIT control as the initial editing surface. Do not implement text layout, cursor movement, selection, clipboard, or undo machinery independently unless a demonstrated platform limitation requires a documented architectural change.

## Target document and UI lifecycle

The application model supports multiple documents. The target UI will associate each open document with an EDIT control and expose them through tabs in Phase 2.

Before creating native controls, define explicitly:
- Which component creates and destroys each EDIT HWND.
- Whether a document stores a typed, non-owning HWND reference or the UI layer maps document identity to HWND.
- How document closure destroys the control exactly once.
- How active-document changes synchronize the visible control and command routing.
- How HWND validity is maintained across window destruction/recreation.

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
- Do not silently ignore Win32 failures.
- UI handles and callbacks must respect Win32 lifetime and threading rules.

## Status

The current tested implementation is the document/application-state library only. All native GUI and file features described above remain planned work. Record material architectural changes as Architecture Decision Records under docs/decisions/.
