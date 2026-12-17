# JustNotes — Architecture Overview

## Architectural style

A small, single-process Win32 desktop application. Rust owns application orchestration and state; Windows provides the native windowing system, common dialogs, and text-editing control.

## Main components

| Module | Responsibility |
|---|---|
| `main.rs` | GUI entry point, main window creation, message loop and window procedure coordination |
| `app.rs` | Application state, document collection, active-document selection |
| `menu.rs` | Native menus, command identifiers and command dispatch |
| `file.rs` | File I/O, encoding detection/serialization and EOL preservation |
| `find.rs` | Find/Replace dialog integration and search notifications |
| `settings.rs` | Font, zoom, theme, word wrap and persisted preferences |
| `win32.rs` | Shared Win32 helpers, UTF-16 conversion, error reporting and dialog helpers |

## Document model

The application state must support multiple documents from the beginning:

- `AppState` owns `Vec<Document>`.
- `AppState` tracks the active document index (or an equivalent safe identity).
- Each `Document` owns its EDIT child-window handle and metadata: optional path, modified state, encoding, and EOL format.
- Commands that edit, save, close, or query text operate on the active document.

The first milestone may create one document only. Do not replace this model with a singleton document as a shortcut.

## Text editing

Use a native multiline Win32 EDIT control as the editing surface. Do not implement text layout, cursor movement, selection, clipboard, or undo machinery independently unless a demonstrated platform limitation requires a documented architectural change.

## File representation

Keep file bytes and EDIT-control text representation separate. The file layer is responsible for:
- Detecting supported BOMs.
- Decoding bytes into Unicode text.
- Normalizing line endings for the EDIT control.
- Retaining document encoding and EOL metadata.
- Converting back to the selected encoding and original EOL convention when saving.

Any fallback for ambiguous or invalid encodings must be explicit, tested, and documented.

## UI and lifecycle

The main window owns the document EDIT child controls. Each document's EDIT control remains associated with that document. Tab switching should show the active control and hide inactive controls, preserving each control's selection and undo state where Windows supports it.

## Resource and safety rules

- Prefer RAII wrappers and narrow unsafe boundaries where practical.
- Every unsafe block must explain pointer/handle validity, ownership, lifetime, and other relevant invariants.
- Do not silently ignore Win32 failures.
- UI handles and callbacks must respect Win32 lifetime and threading rules.

## Status

This is the initial target architecture, not a claim that implementation exists. Record material changes as Architecture Decision Records under `docs/decisions/`.
