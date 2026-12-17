# JustNotes — Initial Requirements

This document distinguishes planned requirements from implemented and verified behavior. A requirement is not complete merely because related model metadata or a type exists.

## Product scope

JustNotes is a lightweight alternative to the classic Windows Notepad workflow: plain-text editing, tabs, standard file operations, search, and modest preferences. It intentionally excludes AI features, accounts, cloud services, telemetry, and unrelated functionality. The target is classic Notepad-style functionality, not full parity with every capability of the current Windows Notepad application.

## Functional requirements

| ID | Requirement | Planned phase | Current status |
|---|---|---:|---|
| FR-01 | Create a new empty document. | 1–2 | **Implemented**: File → New Tab / Ctrl+N creates an additional empty document and native tab without replacing existing documents |
| FR-02 | Open a text file. | 1 | **Implemented** (automated file tests + local UI smoke): native Open dialog, cancel/error handling, UTF-8 with optional BOM, accented/emoji text; invalid UTF-8 and UTF-16 BOM rejected with explicit dialogs |
| FR-03 | Save the active document. | 1 | **Implemented** (automated file tests + local UI smoke): writes strict UTF-8 (preserving UTF-8 BOM when present), clears modified state/title, reports write errors without marking saved; untitled Save opens Save As |
| FR-04 | Save the active document under a new path. | 1 | **Implemented** (local UI smoke): File → Save As / Ctrl+Shift+S; updates path/title only after successful write |
| FR-05 | Prompt before discarding unsaved changes. | 1 | **Implemented** (local UI smoke): Save / Don't Save / Cancel on New, Open, Exit and window close; Save continues only on success, Cancel aborts |
| FR-06 | Display the active file name and modified state in the window title. | 1 | **Implemented** (unit + local UI smoke): `Untitled - JustNotes`, `document.txt - JustNotes`, `*document.txt - JustNotes` |
| FR-07 | Accept a file path at startup and open files via drag-and-drop. | 1 | Not implemented |
| FR-08 | Open multiple documents and switch between them using tabs. | 2 | **Implemented**: native `SysTabControl32` plus one independently owned `EDIT` control per `DocumentId`; automated model tests pass, native desktop behavior pending manual verification |
| FR-09 | Close tabs with per-document unsaved-change handling. | 2 | **Implemented**: Close Tab/Ctrl+W and application-close handling use Save / Don't Save / Cancel; automated policy tests pass, native dialog behavior pending manual verification |
| FR-10 | Detect and preserve supported text encodings. | 3 | **Partially implemented**: UTF-8 and optional UTF-8 BOM read/write round-trip with strict validation; UTF-16 BOMs detected and rejected with an explicit unsupported-encoding dialog; UTF-16 decoding/legacy encodings pending |
| FR-11 | Preserve line-ending convention when saving. | 3 | EOL enum exists; detection/conversion/preservation not implemented |
| FR-12 | Find and replace text. | 3 | Not implemented |
| FR-13 | Provide Go To Line, Select All, and date/time insertion. | 3 | Not implemented |
| FR-14 | Provide zoom controls. | 3 | Not implemented |
| FR-15 | Support optional word wrap and status information. | 3 | Not implemented |
| FR-16 | Allow font and theme customization. | 4 | Fixed integrated dark theme implemented; configurable font/theme selection and light theme not implemented |
| FR-17 | Persist user preferences. | 4 | Not implemented |
| FR-18 | Provide a basic settings dialog. | 4 | Not implemented |

## Non-functional requirements

| ID | Requirement | Verification | Current status |
|---|---|---|---|
| NFR-01 | Use native Win32 UI; no UI framework runtime. | Dependency and binary inspection | **Implemented**: Native Win32 main window, EDIT control, native menu bar/accelerators and common dialogs with integrated dark theme and best-effort DWM dark title bar; no UI framework dependency |
| NFR-02 | Target Windows 10/11 x64. | Build and runtime tests on supported versions | Windows x64 CI builds; local smoke checks on one Windows 11 environment; Windows 10/dark title-bar fallback and broad compatibility not yet verified |
| NFR-03 | Produce a standalone release executable. | Clean-machine execution test | **Implemented**: Release build produces `target/release/justnotes.exe` and starts locally; clean-machine test pending |
| NFR-04 | Minimize resource use and executable size; targets are measured, not assumed. | Repeatable comparison against Windows Notepad | Not measured; earlier local smoke check observed stable GDI object count across resize/repaint cycles |
| NFR-05 | Handle Unicode text, including accented characters and emoji. | Automated and manual test corpus | Unicode title tests; UTF-16 helper tests; file round-trip automated; UI open/save smoke-tested with accents/emoji and UTF-8 BOM; UTF-16/legacy decoding not implemented |
| NFR-06 | Keep operations responsive for representative text files. | Repeatable manual performance checks | Not measured; full text is read from EDIT only on save, while typing tracks only the native modified flag |
| NFR-07 | Apply test-driven development to behavior-sized changes. | Review commits/diffs and observe Red-Green-Refactor evidence | Workflow adopted; 61 automated tests; Red-Green observed for file I/O (including safe-save), command IDs, word-delete ranges, dialog result mapping and document/app state; Win32 menu/dialog/file flows covered by local smoke checks |
| NFR-08 | Keep CI green for every published change. | GitHub Actions on pushes and pull requests | Windows x64 CI configured; check the current PR for the latest run status |

## Implemented visual baseline

The Phase 1 application uses one fixed dark theme: charcoal `#191B20` background, soft white `#ECEEF2` text, and a centrally defined orange accent `#FF7B1D` reserved for future interactive accents. Text selection, the caret, native menu bar, common dialogs and scrollbars remain native Windows behavior; the native title bar uses DWM dark mode when supported and falls back to the system title bar otherwise. Configurable theme selection (FR-16) is still pending.

## Phase 1 menu and shortcut baseline

The native menu bar provides File (New, Open, Save, Save As, Exit), Edit (Undo, Redo, Cut, Copy, Paste, Select All) and Help (About JustNotes with application name and version). Redo is disabled because the classic Win32 `EDIT` control supports only single-level undo. Keyboard accelerators cover Ctrl+N/O/S, Ctrl+Shift+S, Ctrl+Z/Y (Y no-op), Ctrl+X/C/V/A, Ctrl+Delete and Ctrl+Backspace; the latter two use UTF-16-safe word boundaries implemented in `window.rs`. Native menus may remain system-themed/light, and physical keyboard shortcuts and visual dialog rendering still require manual desktop verification.

## Quality and acceptance criteria

- A requirement is accepted only when its behavior is implemented and supported by relevant automated-test, manual-test, or build evidence.
- For testable logic, tests are written before implementation and the expected Red failure is observed.
- Keep implementation minimal until tests pass (Green), then refactor with tests remaining green.
- The Red intermediate state is not committed or pushed; published commits should pass CI.
- Native UI behavior not covered by automated tests has an explicit manual verification record.
- Planned requirements must not be described as completed functionality.