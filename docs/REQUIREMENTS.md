# JustNotes — Requirements and Verification Status

This document separates implementation status from automated and manual evidence. A feature present in source code is not automatically considered verified on a Windows desktop.

## Product scope

JustNotes is a native Windows plain-text editor focused on a familiar Notepad workflow: multiple documents, file operations, search, navigation and modest preferences.

Out of scope: AI, accounts, cloud synchronization, telemetry, plugins, syntax highlighting, spell checking and advanced printing.

## Functional requirements

| ID | Requirement | Status |
|---|---|---|
| FR-01 | Create a new empty document in a new tab. | Implemented; automated model coverage. Manual interaction remains part of desktop acceptance. |
| FR-02 | Open a text file. | Implemented for UTF-8, UTF-8 BOM, UTF-16 LE and UTF-16 BE with BOM. Malformed input is rejected. |
| FR-03 | Save a document. | Implemented; document-specific EDIT content is serialized using its encoding/EOL metadata. |
| FR-04 | Save As. | Implemented through the native Windows file picker. |
| FR-05 | Resolve unsaved changes before destructive actions. | Implemented with Save / Don't Save / Cancel flows. Dialog behavior requires desktop acceptance. |
| FR-06 | Display active document name and modified state. | Implemented in tab/window presentation. |
| FR-07 | Accept a file path at startup and support drag-and-drop. | Not implemented. |
| FR-08 | Open multiple documents and switch between tabs. | Implemented; manual desktop acceptance required. |
| FR-09 | Preserve per-document editing state across tab switches. | Implemented by retaining each native EDIT control; caret/selection/scroll/undo require manual confirmation. |
| FR-10 | Close a tab with per-document unsaved-change handling. | Implemented through tab close, Ctrl+W and menu command; manual acceptance required. |
| FR-11 | Define behavior when the final tab is closed. | Implemented in the current branch; verify the exact user-visible behavior against the current code and acceptance checklist before release. |
| FR-12 | Detect, decode and preserve supported encodings. | Implemented: UTF-8, UTF-8 BOM, UTF-16 LE/BE with BOM. Automated tests exist; Windows file round-trip acceptance remains required. |
| FR-13 | Preserve CRLF, LF and CR line endings. | Implemented, including mixed-EOL confirmation policy; Windows file round-trip acceptance remains required. |
| FR-14 | Find and replace text. | Implemented: Find, Find Next/Previous, Replace, Match case, Wrap around and Replace All. |
| FR-15 | Go To Line. | Implemented with Ctrl+G and the Edit menu. |
| FR-16 | Insert current date/time using F5. | Implemented using Windows regional short date/time formats. |
| FR-17 | Provide zoom controls. | Implemented per document, 50%–300% in 10% steps. |
| FR-18 | Support optional Word Wrap. | Implemented per document. |
| FR-19 | Provide status information. | Status information and line/column calculations are implemented; visual layout is part of desktop acceptance. |
| FR-20 | Allow font customization. | Font selection and reset paths are implemented; verify native dialog appearance and behavior on Windows. |
| FR-21 | Persist user preferences. | Application language and supported defaults are persisted in LocalAppData. Window geometry persistence is not claimed. |
| FR-22 | Provide application icon, manifest and DPI awareness. | Implemented in source/build configuration; multi-monitor and scaling acceptance remains required. |
| FR-23 | Apply rounded corners where supported. | Not a release requirement; no guarantee of custom corner rendering. |
| FR-24 | Open Recent history. | Implemented with a bounded recent-file list and clear-history command. |
| FR-25 | Provide English and Spanish application language. | Implemented in the localization layer and settings flow; persistence and live UI update require manual acceptance. |
| FR-26 | Let the user select JustNotes as the default `.txt` app. | Implemented via per-user registration, AppUserModelID and a menu action that opens Windows Default Apps settings; final selection is confirmed by the user in Windows. |

## Non-functional requirements

| ID | Requirement | Verification status |
|---|---|---|
| NFR-01 | Use native Win32 UI without a UI framework runtime. | Implemented in architecture. |
| NFR-02 | Target Windows x64. | Windows MSVC build and CI are configured; Windows 10/11 compatibility across versions is not broadly demonstrated. |
| NFR-03 | Produce a standalone GUI executable. | Release profile/build is configured; clean-machine execution of the final release remains pending. |
| NFR-04 | Minimize memory use and executable size. | Not measured comparatively. Numeric targets are aspirations, not guarantees. |
| NFR-05 | Preserve Unicode correctly. | Automated encoding/file tests exist; complete manual UI corpus remains required. |
| NFR-06 | Keep common operations responsive. | No systematic benchmark has been recorded. |
| NFR-07 | Use test-driven development. | Required engineering workflow is documented; task-level evidence should be reported. |
| NFR-08 | Validate published changes. | Check the exact commit's GitHub Actions run; workflow configuration alone is not evidence. |
| NFR-09 | Maintain native resource/handle correctness. | Ownership rules and automated invariants exist; repeated desktop lifecycle testing remains required. |

## Visual baseline

The project palette is:
- Background: `#191B20`.
- Text: `#ECEEF2`.
- Accent: `#FF7B1D`.

The application has a custom-painted tab/menu top area and themed application-owned dialogs. Windows-managed surfaces (for example, common file pickers and parts of window chrome) may retain system rendering. The exact visual result is platform-dependent and must be checked on the target Windows environment.

## Command baseline

- File: New Tab (Ctrl+N), Open (Ctrl+O), Save (Ctrl+S), Save As (Ctrl+Shift+S), Close Tab (Ctrl+W), Settings, Set as Default App for `.txt`, About and Exit.
- Edit: Undo (Ctrl+Z), Cut (Ctrl+X), Copy (Ctrl+C), Paste (Ctrl+V), Select All (Ctrl+A), Go To Line (Ctrl+G), Find (Ctrl+F), Find Next (F3), Find Previous (Shift+F3), Replace (Ctrl+H), Insert Date/Time (F5).
- View: Zoom In, Zoom Out, Restore Default Zoom (Ctrl+0), Word Wrap, Font and Restore Default Font.
- Redo is unavailable because the classic Win32 EDIT control does not provide redo.

## Acceptance boundary

Before a v1.0.0 release, execute and record desktop checks for:
- tab creation, switching, closing and final-tab behavior;
- unsaved prompts and application close;
- file open/save/Save As and encoding/EOL round-trips;
- Find/Replace, Go To Line, F5, zoom and Word Wrap;
- language switching and persistence;
- settings and font selection;
- minimize, maximize, restore, close, title-area double-click and window dragging;
- DPI scaling and monitor transitions;
- repeated document/tab lifecycle;
- selecting JustNotes as the default `.txt` app through Windows Default Apps settings.

See `docs/PHASE-2-ACCEPTANCE.md` and `docs/PHASE-3-ACCEPTANCE.md`.

## Evidence rules

- **Implemented** means code for the behavior exists.
- **Automated verified** means relevant automated tests passed on the commit being described.
- **Manual verified** means the documented scenario was actually executed on Windows.
- Do not infer CI success from a workflow file.
- Do not claim performance characteristics without measurements.
- Keep unresolved platform behavior and known limitations explicit.
