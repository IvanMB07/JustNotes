# JustNotes — Architecture Overview

## Architectural style

JustNotes is a single-process native Windows desktop application. Rust owns application orchestration and domain state; Windows provides windowing, controls, common dialogs and the text-editing surface.

The application uses the official `windows` crate and native Win32/GDI APIs. The editor is the native multiline `EDIT` control. There is no web runtime or cross-platform UI framework.

## Current implementation

The codebase includes:
- A resizable native main window and Win32 message loop.
- A custom-painted top area for document tabs and menu navigation.
- Per-document native EDIT controls and document identity mapping.
- Native file dialogs, file I/O, encoding and line-ending handling.
- Native/application-owned dialogs, including settings and font selection paths.
- Find/Replace bar, Go To Line, date/time insertion, zoom and Word Wrap.
- Recent-file history and persistent application preferences.
- Per-user `.txt` handler registration, AppUserModelID and a menu path to Windows Default Apps settings.
- English/Spanish application strings.
- Centralized dark palette and GDI resources.
- Embedded application icon/manifest and DPI-aware layout.
- Unit and integration tests for pure logic and file behavior.

Automated tests do not establish that all Win32 interactions or visual details work correctly. See the Phase 2 and Phase 3 acceptance documents for desktop procedures.

## Components and responsibilities

### Entry point — `src/main.rs`
Uses the Windows GUI subsystem attribute, calls `justnotes::window::run()`, and reports startup errors through a native error dialog.

### Window and native UI — `src/window.rs`
- Registers and creates the main window.
- Owns the UI `WindowState`, coordinates AppState and TabsState, and creates/destroys child controls.
- Routes menu/accelerator commands, tab/menu interactions and EDIT notifications.
- Maps an EDIT HWND notification to its DocumentId.
- Coordinates active document, visible EDIT control, tab state, focus and window title.
- Handles resize, DPI changes, painting, window chrome hit testing and application shutdown.
- Sets the process's explicit AppUserModelID at startup (best effort).
- Handles the File → Set as Default App for `.txt...` flow: registers under `HKCU` via `association`, shows the result and opens Windows Default Apps settings.
- Resolves modified documents before closing tabs or the application.

All HWND operations remain on the Win32 UI thread. Message pointers must not outlive their callback.

### Custom top bar — `src/top_bar.rs`
Implements the custom-painted tab and menu presentation, layout calculations, hit testing and input routing. It includes the new-tab action and per-tab close affordance. Window non-client behavior remains coordinated with the main window procedure and DWM/Win32 hit testing.

### Document model — `src/document.rs`
A document stores logical text and metadata such as path, modified state, encoding, EOL style, zoom, Word Wrap and font profile. It does not own HWNDs or GDI resources.

### Application state — `src/app.rs`
Owns the ordered document collection, active document identity and document lifecycle operations. It contains no Win32 handles.

### Tabs state — `src/tabs.rs`
Associates each DocumentId with its EDIT HWND and supports lookup in both directions. It tracks UI associations; it does not own or destroy HWNDs.

### File and encoding — `src/file.rs`, `src/encoding.rs`, `src/eol.rs`
- File I/O is independent of window handles.
- Supported encodings: UTF-8, UTF-8 with BOM, UTF-16 LE and UTF-16 BE when BOM-detected.
- Invalid UTF-8, NUL text, truncated UTF-16 and unpaired surrogates are rejected explicitly.
- Encoding metadata is retained so saves use the document's encoding.
- CRLF, LF and CR are detected and preserved for unmodified files. Modified files use the document's selected/dominant EOL policy; mixed-EOL normalization requires confirmation.
- Writes use a temporary file in the destination directory and replace the target after writing/syncing.

### Dialogs and localization — `src/dialogs.rs`, `src/i18n.rs`
Contains native/common file dialogs and application-owned dialog flows, including settings, font selection, confirmations and errors. Application-owned strings are resolved through the English/Spanish localization layer. System-provided file dialogs and message-box button captions can still follow Windows styling/language behavior. Ownerdraw checkboxes in the Settings dialog derive their checked rendering from the dialog's draft state (ownerdraw buttons discard `BM_SETCHECK`) and only react to `BN_CLICKED` notifications.

### Menus and commands — `src/menu.rs`
Defines stable command identifiers, native menus and keyboard accelerators. Redo remains unavailable because the classic Win32 EDIT control does not provide redo. Popup menus stay native and are darkened process-wide at startup by `theme::enable_native_dark_controls()` using undocumented `uxtheme` ordinals as a best-effort request (ADR-0014); if unavailable, menus fall back to the system theme.

### Settings and recent files — `src/settings.rs`, `src/recent.rs`
Persist supported preferences and recent-file history under the user's local application data. Settings include the application language and defaults such as Word Wrap/zoom for new documents, plus font-related configuration where supported by the current implementation. Recent history is bounded and ordered newest-first.

### File associations — `src/association.rs`
Builds the per-user registry write plan for JustNotes' `.txt` ProgID, `Applications` entry, `OpenWithProgids` flag, capability registration and AppUserModelID. Applies the writes under `HKCU\Software`, notifies the shell with `SHChangeNotify`, sets the process AppUserModelID and opens `ms-settings:defaultapps?registeredAppUser=JustNotes`. It never writes the `.txt` default value or `UserChoice`; Windows requires the user to confirm the default in Settings (ADR-0013).

### Theme and resources — `src/theme.rs`
Centralizes the palette and owned GDI brush resources. The palette baseline is background `#191B20`, text `#ECEEF2`, accent `#FF7B1D`. DWM/system surfaces can fall back to Windows-managed rendering. Native popup menus request the dark system theme process-wide at startup (ADR-0014).

### Other modules

| Module | Responsibility |
|---|---|
| `src/dialog_template.rs` | In-memory Win32 dialog-template layout |
| `src/find.rs` | Pure search and replacement rules |
| `src/find_bar.rs` | Custom GDI-drawn find/replace panel with native borderless EDIT fields, linear icon controls and session search-history dropdown |
| `src/find_bar_input.rs` | Find-bar keyboard and control-id rules |
| `src/font.rs` | Font profile validation and conversion |
| `src/goto.rs` | Go To Line parsing and UTF-16 position calculation |
| `src/clock.rs`, `src/stamp.rs` | Windows regional date/time insertion |
| `src/status_bar.rs` | Line/column and status calculations |
| `src/zoom.rs`, `src/zoom_fonts.rs` | Zoom levels and native font caching |
| `src/wrap.rs` | Word Wrap style rules |
| `src/icon.rs` | Application icon resource integration |
| `src/win32.rs` | Shared UTF-16/Win32 helpers |
| `src/trace.rs` | Diagnostic tracing helpers |
| `src/association.rs` | Per-user `.txt` registration, AppUserModelID and Default Apps settings launch |

## Document and tab invariants

1. Each registered DocumentId has one associated EDIT HWND.
2. Native tab order and AppState document order represent the same logical order.
3. Active DocumentId, selected tab and visible EDIT control represent the same document after a completed UI operation.
4. EDIT notifications are routed using the notifying HWND, not assumed to belong to the active document.
5. Saving a document reads from the EDIT HWND associated with that DocumentId.
6. A failed save or cancelled unsaved-change prompt leaves the affected document open and its content intact.
7. HWND creation, destruction and control mutation occur on the UI thread.
8. AppState and Document never own HWNDs.

The user-visible policy for closing the final tab must be kept aligned between code and the manual acceptance checklist; do not infer it from historical requirements.

## Text representation and encoding

The EDIT control uses a Windows-native UTF-16 representation. File bytes and in-memory text are not interchangeable.

- Decode file bytes strictly according to BOM/UTF-8 policy.
- Keep BOM and encoding metadata separate from the in-memory string.
- Load text into EDIT using the control's required line-break representation.
- Preserve the original file encoding when saving.
- Preserve original EOL bytes when an unmodified file is saved.
- For modified content, apply the stored EOL policy; mixed line endings require an explicit confirmation before normalization.
- Reject invalid text instead of silently converting it lossily.

## Resource ownership and unsafe code

- Child HWNDs are parented to the main window and managed by the UI layer.
- `WindowState` is stored/retrieved through the main window's user-data slot and released during window destruction.
- `TabsState` stores non-owning associations.
- Owned GDI resources and accelerator tables use explicit lifetime management/RAII.
- Every unsafe block must document pointer validity, handle lifetime, ownership and relevant Win32 invariants.
- Keep unsafe boundaries narrow; avoid panic-based handling on recoverable user/file/Win32 errors.

## Verification status

Automated tests cover pure application/document logic, encoding/EOL, file I/O, search, settings, tab associations, command mapping, association write planning and selected UI helpers. The real-registry association test is gated with `#[ignore]` and documented as a manual Windows check; it verifies written registry values and restores cleanup. The exact commit's Windows CI must be checked before claiming a green build. Native UI behavior—including caption buttons, double-click maximize/restore, last-tab closure, dialog controls, localization, Word Wrap, the Default Apps selection flow and DPI transitions—requires real Windows desktop acceptance. Performance claims require repeatable measurements.
