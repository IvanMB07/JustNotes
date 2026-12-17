# JustNotes — Initial Requirements

This document captures the initial product scope. Requirements are provisional until validated during implementation.

## Product scope

JustNotes is a lightweight alternative to the classic Windows Notepad workflow: plain-text editing, tabs, standard file operations, search, and modest preferences. It intentionally excludes AI features, accounts, cloud services, telemetry, and unrelated functionality.

The target is classic Notepad-style functionality, not full parity with every capability of the current Windows Notepad application.

## Functional requirements

| ID | Requirement | Planned phase |
|---|---|---|
| FR-01 | Create a new empty document. | 1 |
| FR-02 | Open a text file. | 1 |
| FR-03 | Save the active document. | 1 |
| FR-04 | Save the active document under a new path. | 1 |
| FR-05 | Prompt before discarding unsaved changes. | 1 |
| FR-06 | Display the active file name and modified state in the window title. | 1 |
| FR-07 | Accept a file path at startup and open files via drag-and-drop. | 1 |
| FR-08 | Open multiple documents and switch between them using tabs. | 2 |
| FR-09 | Close tabs with per-document unsaved-change handling. | 2 |
| FR-10 | Detect and preserve supported text encodings. | 3 |
| FR-11 | Preserve line-ending convention when saving. | 3 |
| FR-12 | Find and replace text. | 3 |
| FR-13 | Provide Go To Line, Select All, and date/time insertion. | 3 |
| FR-14 | Provide zoom controls. | 3 |
| FR-15 | Support optional word wrap and status information. | 3 |
| FR-16 | Allow font and theme customization. | 4 |
| FR-17 | Persist user preferences. | 4 |
| FR-18 | Provide a basic settings dialog. | 4 |

## Non-functional requirements

| ID | Requirement | Verification |
|---|---|---|
| NFR-01 | Use native Win32 UI; no UI framework runtime. | Dependency and binary inspection |
| NFR-02 | Target Windows 10/11 x64. | Build and runtime tests on supported versions |
| NFR-03 | Produce a standalone release executable. | Clean-machine execution test |
| NFR-04 | Minimize resource use and executable size; targets are measured, not assumed. | Repeatable comparison against Windows Notepad |
| NFR-05 | Handle Unicode text, including accented characters and emoji. | Automated and manual test corpus |
| NFR-06 | Keep operations responsive for representative text files. | Repeatable manual performance checks |
| NFR-07 | Apply test-driven development to behavior-sized changes. | Review commits/diffs and observe Red-Green-Refactor evidence |
| NFR-08 | Keep CI green for every published change. | GitHub Actions on pushes and pull requests |

## Quality and acceptance criteria

- A requirement is accepted only when its behavior is implemented and supported by relevant automated-test, manual-test, or build evidence.
- For testable logic, tests are written before implementation and the expected Red failure is observed.
- The implementation is kept minimal until the tests pass (Green), then refactored with tests remaining green.
- The Red intermediate state is not committed or pushed; published commits should pass CI.
- Native UI behavior that is not covered by automated tests has an explicit manual verification record.
- Planned requirements must not be described as completed functionality.
