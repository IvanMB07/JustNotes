# JustNotes — Architecture Overview

## Architectural style

JustNotes is a single-process native Win32 desktop application. Rust owns application orchestration and domain state; Windows provides windowing, common dialogs, controls and the text-editing surface.

The implementation uses the official `windows` crate and a native multiline `EDIT` control. There is no web runtime or UI framework. The architecture deliberately separates the document model from Win32 handles.

## Current implementation

The current codebase contains:
- A native resizable main window and Win32 message loop.
- A fixed dark editor palette and RAII-owned GDI background brush.
- Native File/Edit/Help menus, keyboard accelerators and common file dialogs.
- UTF-8 file read/write, optional BOM preservation and atomic replacement-based saving.
- A multi-document model, native tab strip and one EDIT child per document.
- Per-document modified state and Save / Don't Save / Cancel flows.
- Unit and integration tests for pure logic, file behavior and selected UI-routing helpers.

Phase 2's native desktop interactions still require the manual checklist in `docs/PHASE-2-ACCEPTANCE.md`.

## Components and responsibilities

### Entry point — `src/main.rs`

- Uses the Windows GUI subsystem attribute.
- Calls `justnotes::window::run()`.
- Presents a native error dialog if startup fails.

### Window and native UI — `src/window.rs`

- Registers the main window class and creates the resizable top-level window.
- Creates the native tab control, per-document EDIT controls and new-tab button.
- Owns the UI `WindowState`, including `AppState`, `TabsState`, the new-tab button HWND and change-suppression state.
- Routes menu/accelerator commands, tab notifications and EDIT notifications.
- Maps an EDIT HWND notification back to its DocumentId; changes from one control must update only its associated document.
- Activates documents by coordinating logical active identity, native tab selection, EDIT visibility and focus.
- Handles resize/layout, window title, modified markers and native dialog interactions.
- Resolves modified documents before closing tabs or the application.
- Uses the Win32 UI thread for HWND operations. Do not retain borrowed Win32 message pointers beyond the callback.

### Document model — `src/document.rs`

A document holds logical text and metadata such as:
- optional filesystem path;
- content string;
- modified state;
- encoding metadata;
- EOL metadata;
- opaque DocumentId once registered in AppState.

The model does not own HWNDs or GDI resources. During active editing, the native EDIT control is the immediate source of truth for the live text; the model's content is synchronized at load/save boundaries rather than copied in full on every keystroke. Modified state is reflected from the native control's modify flag.

### Application state — `src/app.rs`

- Owns the ordered `Vec<Document>`.
- Tracks the active document identity.
- Allocates monotonically increasing opaque DocumentIds.
- Provides add/select/replace/close operations and document lookup by identity.
- Exposes document-specific mutation and unsaved-change confirmation policy.
- Contains no Win32 handles and performs no native window operations.

The ordered document collection is the logical tab order. Native tab indices are derived from that order; a second independent order must not be introduced.

### Tabs state — `src/tabs.rs`

- Lives in the UI layer.
- Associates each DocumentId with its EDIT HWND.
- Retains the native tab-control HWND.
- Provides lookup in both directions where needed, including EDIT HWND to DocumentId notification routing.
- Does not own or destroy HWNDs; it tracks associations to UI-owned resources.
- Must remain consistent with AppState document order and native tab items.

### File and dialog layers — `src/file.rs`, `src/dialogs.rs`

- File I/O is independent of window handles.
- Supported on-disk encodings: UTF-8, UTF-8 with BOM, UTF-16 LE and UTF-16 BE (BOM-detected). Policy: ADR-0008.
- Rejected input is reported explicitly (invalid UTF-8, NUL text, truncated or unpaired UTF-16); lossy decoding is not used.
- Writes use a temporary file in the destination directory and replace the target after writing/syncing, so failures before replacement do not partially overwrite the existing target.
- Native common dialogs handle Open and Save As; message boxes handle errors, About and unsaved-change choices.
- UTF-16 is implemented in Phase 3 B1 (`src/encoding.rs`). Saving keeps the document's encoding. Encoding selection for Save As is not in Phase 3.

### Menu and commands — `src/menu.rs`

- Defines stable command identifiers and command-to-ID resolution.
- Builds native File/Edit/Help menus.
- Owns the accelerator table through RAII.
- Redo remains disabled because the classic Win32 EDIT control does not provide redo.

### Theme resources — `src/theme.rs`

- Defines the fixed palette: background `#191B20`, text `#ECEEF2`, accent `#FF7B1D`.
- Owns one solid GDI background brush through `ThemeResources`.
- Applies EDIT text/background colors during the control's color request.
- Requests DWM dark title-bar mode, with an older attribute fallback; failure is non-fatal.
- Native selection colors, caret, menus and scrollbars remain OS-controlled and may not all appear dark.

### Other modules

| Module | Responsibility |
|---|---|
| `src/win32.rs` | Shared null-terminated UTF-16 helper |
| `src/lib.rs` | Library module exports |
| `src/main.rs` | GUI executable entry point |
| `src/window.rs` | Win32 orchestration and UI lifecycle |
| `src/document.rs` | Win32-free document model |
| `src/app.rs` | Ordered multi-document state |
| `src/tabs.rs` | UI-layer document/EDIT associations |
| `src/encoding.rs` | Pure encoding rules: BOM detection, decode and encode (ADR-0008) |
| `src/file.rs` | File read/write through `encoding`, and safe atomic save operations |
| `src/dialogs.rs` | Native common dialogs, message boxes and the Go to Line prompt |
| `src/dialog_template.rs` | Pure layout of the in-memory dialog template (ADR-0009) |
| `src/goto.rs` | Pure Go to Line rules: input parsing, line counting and line starts |
| `src/stamp.rs` | Pure F5 stamp rules: joining the date and time, reading Win32 format results |
| `src/clock.rs` | Win32 local date and time in the user's short formats (F5) |
| `src/zoom.rs` | Pure zoom rules: 50% to 300% in 10-point steps, default 100%, font height scaling |
| `src/zoom_fonts.rs` | Win32 Tahoma Bold font cache for zoomed levels; 100% restores the stock EDIT font; freed when the window closes |
| `src/wrap.rs` | Pure EDIT style rule for word wrap (removes horizontal scrolling when wrap is on) |
| `src/find.rs` | Pure search rules: forward/backward find from the selection, match case, wrap around, exact-selection check, Replace All span. |
| `src/settings.rs` | Persistent defaults for new documents (Word Wrap, zoom): `key=value` file in LocalAppData, lenient reading, atomic save (ADR-0012) |
| `src/find_bar_input.rs` | Pure find-bar rules: control ids, key meanings (Enter, F3, Esc, Ctrl+F/H), button meanings |
| `src/find_bar.rs` | Win32 find bar (ADR-0011): child controls of the main window, strip layout, keyboard handling in the fields |
| `src/recent.rs` | Open Recent history: ordering, limits, text format, load and save (ADR-0010) |
| `src/menu.rs` | Menus, commands and accelerators |
| `src/theme.rs` | Palette, brush lifetime and DWM title-bar request |

## Phase 2 lifecycle invariants

The following invariants are central to the multi-document implementation:

1. Each registered DocumentId has exactly one associated EDIT HWND.
2. Each open document has one corresponding native tab item in the same order as AppState.
3. The active DocumentId, selected native tab and visible EDIT control represent the same document after a completed UI operation.
4. An EDIT notification is routed by the notifying HWND, not assumed to belong to the active document.
5. Inactive EDIT controls are hidden; the active EDIT control is visible.
6. Closing a modified document requires a successful Save, explicit Don't Save, or cancellation.
7. A failed save or cancelled prompt leaves the document open and its contents intact.
8. Closing the final tab creates a fresh empty document rather than leaving the application with no editor.
9. HWND creation/destruction and tab mutations occur on the UI thread.
10. AppState and Document never own HWNDs.

These invariants should be preserved by all future features and covered by automated tests where the behavior is independent of the OS. Native control behavior also requires manual verification.

## Activation and edit synchronization

- The active EDIT control is the source of truth for current text while the user is editing.
- Do not copy the full editor text on every EN_CHANGE notification.
- Use the EDIT control's native modified flag to update the owning Document's modified state.
- Suppress EN_CHANGE effects during programmatic text loading and reset the native modified flag after successful load/save.
- Resolve an EN_CHANGE notification to its document using the HWND in the notification's lParam and the TabsState mapping.
- Save reads text from the EDIT HWND associated with the requested DocumentId. It must not silently save whichever document happens to be active.
- Switching tabs hides the old EDIT and shows/focuses the target EDIT without recreating it.
- Opening a path that is already open activates the existing document instead of creating a second one.
- A file path belongs to at most one open document. Save As to a path open in another tab writes nothing, activates that tab and shows a message.
- If activating a newly created document fails, its EDIT, tab item and AppState entry are removed and the previous document is restored.

## Resource ownership and unsafe code

- The main window owns child controls through Win32 parent-child relationships.
- `WindowState` stores non-owning HWND references and is freed once during `WM_NCDESTROY`.
- `TabsState` stores associations; it is not an HWND owner.
- The menu is transferred to the main window after successful `SetMenu`.
- The accelerator table and GDI brush use RAII wrappers.
- Every unsafe block must document pointer validity, handle lifetime, ownership and relevant Win32 invariants.
- Keep unsafe blocks narrow and avoid recoverable-path `unwrap()`/ `expect()`.
- Do not ignore a Win32 error without an explicit documented reason.

## Text representation and encoding

The EDIT control uses a Windows-native text representation. File bytes must not be treated as identical to the control's internal representation.

Current behavior (Phase 3 B1, ADR-0008):
- `encoding::decode` detects UTF-8, UTF-8 with BOM, UTF-16 LE and UTF-16 BE from the BOM. Without a BOM, bytes must be strict UTF-8.
- The BOM is removed from in-memory text and kept as encoding metadata. `encoding::encode` restores it when saving.
- Rejected with explicit errors: invalid UTF-8, U+0000 in any encoding (including UTF-16 without BOM), truncated UTF-16 and unpaired surrogates.
- New documents are UTF-8 without BOM with CRLF breaks.
- Non-BMP characters (for example emoji) are one scalar value in `content` and a surrogate pair in UTF-16 files and in EDIT.
- The EDIT control needs CRLF breaks. Documents are loaded into it as CRLF (`Document::text_for_edit`); the stored content keeps its original breaks.
- Detect the dominant line-break style (CRLF, LF or CR) on load. An unmodified document is saved with its stored content unchanged; a modified one is converted to the dominant style. Mixed line breaks are normalized only after the user confirms the save (ADR-0007); cancelling keeps the document open and unchanged.

Phase 3 B1 implements the policy above. Known limitation: UTF-16 without BOM is read as UTF-8 when it has no NUL bytes and valid UTF-8 content; no heuristic detection is added.

### Line navigation (Phase 3 B2)

- Go to Line counts lines in the EDIT text, where a hard break is CRLF (`Document::text_for_edit`). The EDIT control does not wrap lines (`ES_AUTOHSCROLL`), so these are the visible lines. Word wrap (B7) would change this and must revisit it.
- Positions are UTF-16 indices into the EDIT text, as EDIT messages expect. `goto.rs` computes them from the text that `edit_text_units` reads.

### Open Recent (Phase 3)

- The history lives in `WindowState`, not in `Document`. It is saved to `%LOCALAPPDATA%\JustNotes\recent.txt` (ADR-0010).
- `open_path` is the single place that opens a file for both File → Open and Open Recent. It records the file only on success.
- The submenu is rebuilt from the history after every change (`sync_recent_menu`). Menu identifiers are `2000 + index`, mapped back by `recent::recent_index_from_id`.

## UI evolution constraints

- The existing EDIT control is the baseline. Before adding zoom, font customization, word wrap or richer search behavior, inspect actual Win32 capabilities and document limitations.
- If a feature requires recreating controls, preserve text, selection, modified state, active document identity and mapping consistency. Document what happens to native undo history.
- Do not add a framework or large editor dependency without explicit product approval and an ADR.
- Visual redesign belongs to Phase 4 and must follow an approved visual brief. Keep document/file logic independent of theme and layout.

## Verification status

Automated tests cover pure document/application logic, file I/O, tab associations, command mapping and selected helper behavior. They do not prove all native UI interactions.

Pending manual verification is tracked in `docs/PHASE-2-ACCEPTANCE.md`. Performance claims remain unverified until repeatable measurements are recorded.
