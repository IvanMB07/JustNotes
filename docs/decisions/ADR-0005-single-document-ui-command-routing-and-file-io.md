# ADR-0005: Single-document UI state, native command routing and file I/O boundary

- Status: Accepted
- Date: 2026-12-17

## Context

Phase 1 tasks 4–6 add native menus and shortcuts, New/Open/Save/Save As, unsaved-change confirmation, modified-state tracking and a dynamic window title. These features must integrate the existing Win32 `EDIT` control with `Document`/`AppState` while preserving ADR-0003 (no Win32 handles in domain models) and ADR-0004 (centralized fixed dark theme and GDI ownership).

Win32 modal dialogs and common dialogs pump messages and can reenter the window procedure. The implementation must also avoid copying the full EDIT text on every keystroke and avoid marking documents saved when file I/O fails. Full UTF-16/legacy encoding support and EOL preservation are deferred to a later phase, but files must never be decoded lossily.

## Decision

- Keep `Document` and `AppState` Win32-free. `src/window.rs` owns a boxed `WindowState` stored in the main window's `GWLP_USERDATA` and freed exactly once in `WM_NCDESTROY`. It contains `AppState`, the child EDIT `HWND` and a change-suppression flag. Borrows of this state are short and never span modal dialogs or reentrant send operations.
- Track dirty state from the native `EDIT` modify flag: loading text sets text with `EN_CHANGE` suppressed and calls `EM_SETMODIFY(0)`; `EN_CHANGE` reads `EM_GETMODIFY` and updates only the active document's modified flag/title. Full EDIT text is read from the control only when saving, then stored on the `Document` after a successful write.
- `src/menu.rs` owns native menu creation, `Command` IDs 1001–1014, and an RAII accelerator table (`CreateAcceleratorTableW`/`DestroyAcceleratorTable`). The message loop calls `TranslateAcceleratorW` before `TranslateMessage`/`DispatchMessageW`. `WM_COMMAND` handles menu notification code 0 and accelerator code 1. Redo is grayed/disabled and its accelerator is a no-op because the classic Win32 `EDIT` control has no redo.
- `src/dialogs.rs` wraps native common dialogs and message boxes. `src/file.rs` handles strict UTF-8 with optional UTF-8 BOM; UTF-16 LE/BE BOMs produce a clear unsupported-encoding error and invalid UTF-8 is rejected without `from_utf8_lossy`. **Safe save**: `write_text_file` creates a uniquely named temporary file in the same directory using `create_new`, writes all bytes, calls `flush` and `sync_all`, drops the handle, then atomically replaces the target using `MoveFileExW` with `MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH` on Windows (which replaces an existing destination or creates it if absent) or `fs::rename` on other platforms. If any step fails before the replacement, the original file is untouched and the temporary file is cleaned up. Errors are reported as distinct `FileError` variants (`Write`, `Sync`, `Replace`, `Cleanup`) with the target path and underlying OS error.
- Save As and untitled Save obtain a path through the native Save As dialog; a document's path, content and modified state are updated only after the write succeeds. Open reads and decodes before replacing the active document. New/Open/Exit/window-close use `AppState::confirm_modified_document` for reusable Save/Don't Save/Cancel handling; choosing Save continues only when saving succeeds, and Cancel aborts.
- Word deletion for Ctrl+Delete and Ctrl+Backspace computes UTF-16-safe code-unit ranges and applies the deletion through `EM_SETSEL`/`EM_REPLACESEL` so undo remains available in the native control.

## Consequences

- The window remains a single visible document with one EDIT control; Phase 2 tabs will extend `WindowState` with a per-document control mapping without adding Win32 fields to domain models.
- Typing does not copy full text or rebuild UI state per keystroke; save is the synchronization point for `Document::content`.
- Native menus, scrollbars and common dialogs follow the system theme and may appear light; the fixed dark theme continues to apply to the main window/EDIT.
- Encoding support is intentionally limited to UTF-8 and optional UTF-8 BOM. UTF-16 decoding, legacy encodings and EOL preservation require a future ADR/implementation.
- Undo is limited to the native EDIT control's single-level undo; Redo and multi-level undo remain unavailable unless the editing surface changes.

## Validation

- Automated tests cover document/app state, file read/write and error cases (`tests/file_io.rs`), command IDs/accelerators, dialog result mapping, UTF-16 conversion, word-delete ranges and `WM_COMMAND` classification.
- Local release smoke checks exercise the native menus, message boxes, Open/Save As dialogs, title/modified updates, unsaved-change flows, UTF-8/BOM round-trips, error paths and synthetic accelerator routing.
