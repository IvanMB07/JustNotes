# ADR-0006: Native tabs and per-document EDIT controls

- Status: Accepted
- Date: 2026-12-18

## Context

Phase 2 requires multiple independent documents while preserving native editing behavior.
Each visible document needs to retain its own text, cursor, selection, scroll position and undo state.

## Decision

- Use the native `SysTabControl32` common control for tab presentation and selection.
- Create one native multiline `EDIT` child for each registered `DocumentId`.
- Keep `DocumentId -> EDIT HWND` associations in UI-owned `TabsState`.
- Keep tab order exclusively in `AppState.documents()` and derive visual tab indices from that order.
- Hide the previous EDIT and show/focus the newly selected EDIT during `TCN_SELCHANGE`; do not recreate controls.
- Route Save and Close Tab operations by `DocumentId`, not by the active document index.
- Destroy a document's EDIT only after unsaved-change resolution and remove its tab and association only as part of that document's close lifecycle.
- Closing the application resolves every modified document by `DocumentId` before allowing Win32 destruction.

## Consequences

- Native controls preserve per-document editing state.
- The domain model remains independent of HWND values.
- Tab/resource operations require UI-thread synchronization and reentry-safe modal-dialog handling.
- Native switching and resource cleanup still require manual Win32 verification.
