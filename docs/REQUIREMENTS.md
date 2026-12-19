# JustNotes — Requirements and Verification Status

This document distinguishes implemented code, automated verification and manual desktop acceptance. A requirement is not complete merely because related metadata or a helper exists.

## Product scope

JustNotes is a lightweight native Windows plain-text editor focused on the classic Notepad workflow: documents, tabs, standard file operations, search and modest preferences.

Out of scope: AI, accounts, cloud synchronization, telemetry, plugins, syntax highlighting, spell checking, advanced printing and unrelated productivity features.

## Functional requirements

| ID | Requirement | Phase | Status |
|---|---|---:|---|
| FR-01 | Create a new empty document in a new tab. | 1–2 | Implemented; automated model coverage. Manual tab interaction pending. |
| FR-02 | Open a text file. | 1–2 | Implemented for UTF-8 (optional BOM) and UTF-16 LE/BE (BOM). Malformed input is explicitly rejected. |
| FR-03 | Save a document. | 1–2 | Implemented; reads from the EDIT associated with the requested DocumentId and uses safe replacement-based file writing. |
| FR-04 | Save a document under a new path. | 1–2 | Implemented through the native Save As dialog. |
| FR-05 | Resolve unsaved changes before destructive actions. | 1–2 | Implemented with Save / Don't Save / Cancel for tab closure and application closure. Manual dialog acceptance pending. |
| FR-06 | Display active document name and modified state. | 1–2 | Implemented through tab labels and window title. |
| FR-07 | Accept a file path at startup and support drag-and-drop. | 1 | Not implemented. |
| FR-08 | Open multiple documents and switch between tabs. | 2 | Implemented in code using SysTabControl32 and one EDIT control per DocumentId; manual desktop acceptance pending. |
| FR-09 | Preserve per-document editing state across tab switches. | 2 | Implemented by retaining each native EDIT control; selection, caret, scroll and undo behavior require manual confirmation. |
| FR-10 | Close a tab with per-document unsaved-change handling. | 2 | Implemented: Ctrl+W/menu, Save / Don't Save / Cancel; manual desktop acceptance pending. |
| FR-11 | Keep at least one editable document open. | 2 | Implemented: closing the last tab creates a fresh empty document. |
| FR-12 | Detect, decode and preserve supported encodings. | 3 | Implemented in B1 (ADR-0008): UTF-8, UTF-8 BOM, UTF-16 LE/BE. Windows validation pending. |
| FR-13 | Preserve CRLF, LF and CR line-ending conventions. | 3 | Not implemented; EOL metadata types do not imply round-trip support. |
| FR-14 | Find and replace text. | 3 | Not implemented. |
| FR-15 | Go To Line. | 3 | Implemented in B2 (Edit menu, Ctrl+G, native prompt). Windows validation pending. |
| FR-24 | Open Recent: last 10 opened files, newest first, kept between runs, with Clear Recent Files. | 3 | Implemented (File → Open Recent, ADR-0010). Windows validation pending. |
| FR-16 | Insert current date/time using F5. | 3 | Implemented in B3 (Edit menu, F5, Windows short formats). Windows validation pending. |
| FR-17 | Provide zoom controls. | 3 | Implemented in B4 (View → Zoom, Ctrl+plus, Ctrl+minus, Ctrl+0; per-document). Validated on Windows. |
| FR-18 | Support optional word wrap. | 3 | Implemented in B5 (View → Word Wrap, off by default, per document). Windows validation pending. |
| FR-19 | Evaluate a compact status bar. | 3 | Not implemented; subject to product value and layout review. |
| FR-20 | Allow font and theme customization. | 4 | Partial: fixed dark editor theme exists; configurable font/theme is not implemented. |
| FR-21 | Persist user preferences and window geometry. | 4 | Partial: default Word Wrap and zoom for new documents are persisted in `%LOCALAPPDATA%\JustNotes\settings.txt` through Settings... (ADR-0012). Window geometry is not implemented. |
| FR-22 | Provide application icon, manifest and DPI awareness. | 4 | Not implemented. |
| FR-23 | Apply rounded corners where supported. | 4 | Not implemented; optional and platform-dependent. |
| FR-25 | Find and replace text in the active document. | 3 | Implemented in B6 (Edit → Find/Replace, Ctrl+F, Ctrl+H, F3, Shift+F3; Match case, Wrap around, Replace All as one undo step). Windows validation pending. |

## Non-functional requirements

| ID | Requirement | Verification | Status |
|---|---|---|---|
| NFR-01 | Use native Win32 UI without a UI framework runtime. | Dependency and binary inspection | Implemented in current architecture. |
| NFR-02 | Target Windows x64, with Windows 10/11 compatibility. | Build and runtime testing across supported versions | Windows x64 build/CI configured; broad OS compatibility not yet demonstrated. |
| NFR-03 | Produce a standalone GUI executable. | Release build and clean-machine execution | Release build is configured; clean-machine validation pending for the current commit. |
| NFR-04 | Minimize memory use and executable size. | Repeatable comparison against Windows Notepad | Not measured. Single-digit-MB memory is an aspirational target, not a guarantee. |
| NFR-05 | Preserve Unicode text correctly. | Automated round-trip tests and manual UI corpus | Automated tests cover UTF-8 and UTF-16 (non-BMP included) on Linux; manual UI corpus on Windows pending. |
| NFR-06 | Keep common operations responsive. | Representative file/tab workload | Not measured systematically. |
| NFR-07 | Use test-driven development. | Review focused Red-Green-Refactor evidence | Required workflow documented; report actual evidence per task. |
| NFR-08 | Keep published changes validated. | Exact commit's GitHub Actions run | Workflow exists; inspect the run for each exact commit. |
| NFR-09 | Preserve native resource and handle correctness. | Automated invariants, manual repeated lifecycle tests and code review | Ownership model documented; repeated native UI/resource checks pending. |

## Implemented visual baseline

The current editor uses a fixed palette:
- Background: `#191B20`.
- Text: `#ECEEF2`.
- Accent: `#FF7B1D`.

The EDIT surface is dark. DWM dark title-bar mode is requested where supported. Selection colors, caret, common dialogs, menu bar and scrollbars remain native Windows behavior and may use system colors. This is a technical baseline, not the final Phase 4 visual specification.

## Current command baseline

- File: New Tab (Ctrl+N), Open (Ctrl+O), Save (Ctrl+S), Save As (Ctrl+Shift+S), Close Tab (Ctrl+W), Exit.
- Edit: Undo (Ctrl+Z), Cut (Ctrl+X), Copy (Ctrl+C), Paste (Ctrl+V), Select All (Ctrl+A), Ctrl+Delete and Ctrl+Backspace word deletion.
- Help: About JustNotes.
- Redo is disabled because the classic Win32 EDIT control does not provide redo.

## Phase 2 acceptance boundary

Phase 2 is implemented in code, but the following desktop checks must be completed before claiming full manual acceptance:
- create multiple tabs and type distinct text;
- switch repeatedly and verify text, caret, selection, scroll and undo state;
- open multiple files and verify they appear in separate tabs;
- save and Save As from active and inactive documents;
- close unmodified and modified tabs with each prompt choice;
- close an inactive tab and the final tab;
- close the application with multiple modified documents, including cancellation and successful saves;
- repeat create/switch/close cycles and inspect for crashes or resource growth.

See `docs/PHASE-2-ACCEPTANCE.md` for the executable checklist and evidence template.

## Acceptance and evidence rules

- Use **implemented** for behavior present in code.
- Use **automated verified** only when relevant tests have actually passed on the commit being described.
- Use **manual verified** only after the desktop scenario has actually been executed.
- A configured CI workflow is not evidence that a specific commit passed.
- A type or metadata field is not evidence of full behavior (particularly encoding/EOL support).
- Keep unverified behavior explicitly marked as pending.
