# JustNotes — Initial Requirements

This document distinguishes planned requirements from implemented and verified behavior. A requirement is not complete merely because related model metadata or a type exists.

## Product scope

JustNotes is a lightweight alternative to the classic Windows Notepad workflow: plain-text editing, tabs, standard file operations, search, and modest preferences. It intentionally excludes AI features, accounts, cloud services, telemetry, and unrelated functionality. The target is classic Notepad-style functionality, not full parity with every capability of the current Windows Notepad application.

## Functional requirements

| ID | Requirement | Planned phase | Current status |
|---|---|---:|---|
| FR-01 | Create a new empty document. | 1 | Core model only: `AppState::new_document` creates a model document; window starts with one empty EDIT surface but has no New UI command |
| FR-02 | Open a text file. | 1 | Not implemented |
| FR-03 | Save the active document. | 1 | Not implemented |
| FR-04 | Save the active document under a new path. | 1 | Not implemented |
| FR-05 | Prompt before discarding unsaved changes. | 1 | Not implemented; close model does not prompt |
| FR-06 | Display the active file name and modified state in the window title. | 1 | Main window shows static title "JustNotes"; active file name/modified state not displayed |
| FR-07 | Accept a file path at startup and open files via drag-and-drop. | 1 | Not implemented |
| FR-08 | Open multiple documents and switch between them using tabs. | 2 | Core collection and active-index model implemented; native tabs/UI not implemented |
| FR-09 | Close tabs with per-document unsaved-change handling. | 2 | Model close operations implemented; UI confirmation and native resource cleanup not implemented |
| FR-10 | Detect and preserve supported text encodings. | 3 | Encoding enum exists; detection/decoding/serialization not implemented |
| FR-11 | Preserve line-ending convention when saving. | 3 | EOL enum exists; detection/conversion/serialization not implemented |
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
| NFR-01 | Use native Win32 UI; no UI framework runtime. | Dependency and binary inspection | **Implemented**: Native Win32 main window and EDIT control with integrated dark theme and best-effort DWM dark title bar; menus/dialogs pending; no UI framework dependency |
| NFR-02 | Target Windows 10/11 x64. | Build and runtime tests on supported versions | Windows x64 CI builds; local smoke check on one Windows environment; dark title-bar fallback and broad compatibility not yet verified |
| NFR-03 | Produce a standalone release executable. | Clean-machine execution test | **Implemented**: Release build produces `target/release/justnotes.exe` and starts locally; clean-machine test pending |
| NFR-04 | Minimize resource use and executable size; targets are measured, not assumed. | Repeatable comparison against Windows Notepad | Not measured; local smoke check observed stable GDI object count across resize/repaint cycles |
| NFR-05 | Handle Unicode text, including accented characters and emoji. | Automated and manual test corpus | Unicode filename title tests; UTF-16 helper tests; EDIT text round-trip smoke-tested with accents/emoji in the dark theme; file round-trip not implemented |
| NFR-06 | Keep operations responsive for representative text files. | Repeatable manual performance checks | Not measured |
| NFR-07 | Apply test-driven development to behavior-sized changes. | Review commits/diffs and observe Red-Green-Refactor evidence | Workflow adopted; 28 unit tests; Red-Green observed for the UTF-16 conversion and theme COLORREF helpers; Win32/theme rendering behavior covered by manual/smoke checks |
| NFR-08 | Keep CI green for every published change. | GitHub Actions on pushes and pull requests | Windows x64 CI configured; PR #4 runs both jobs for current commits; check the PR for the latest run status |

## Implemented visual baseline

The Phase 1 application uses one fixed dark theme: charcoal `#191B20` background, soft white `#ECEEF2` text, and a centrally defined orange accent `#FF7B1D` reserved for future interactive accents. Text selection, the caret, and scrollbars remain native Windows behavior; the native title bar uses DWM dark mode when supported and falls back to the system title bar otherwise. Configurable theme selection (FR-16) is still pending.

## Quality and acceptance criteria

- A requirement is accepted only when its behavior is implemented and supported by relevant automated-test, manual-test, or build evidence.
- For testable logic, tests are written before implementation and the expected Red failure is observed.
- Keep implementation minimal until tests pass (Green), then refactor with tests remaining green.
- The Red intermediate state is not committed or pushed; published commits should pass CI.
- Native UI behavior not covered by automated tests has an explicit manual verification record.
- Planned requirements must not be described as completed functionality.