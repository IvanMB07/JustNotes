# JustNotes — Initial Requirements

This document distinguishes planned requirements from implemented and verified behavior. A requirement is not complete merely because related model metadata or a type exists.

## Product scope

JustNotes is a lightweight alternative to the classic Windows Notepad workflow: plain-text editing, tabs, standard file operations, search, and modest preferences. It intentionally excludes AI features, accounts, cloud services, telemetry, and unrelated functionality. The target is classic Notepad-style functionality, not full parity with every capability of the current Windows Notepad application.

## Functional requirements

| ID | Requirement | Planned phase | Current status |
|---|---|---:|---|
| FR-01 | Create a new empty document. | 1 | Core model only: AppState::new_document creates a model document; no UI command |
| FR-02 | Open a text file. | 1 | Not implemented |
| FR-03 | Save the active document. | 1 | Not implemented |
| FR-04 | Save the active document under a new path. | 1 | Not implemented |
| FR-05 | Prompt before discarding unsaved changes. | 1 | Not implemented; close model does not prompt |
| FR-06 | Display the active file name and modified state in the window title. | 1 | Model title/modified metadata exist; no window title |
| FR-07 | Accept a file path at startup and open files via drag-and-drop. | 1 | Not implemented |
| FR-08 | Open multiple documents and switch between them using tabs. | 2 | Core collection and active-index model implemented; native tabs/UI not implemented |
| FR-09 | Close tabs with per-document unsaved-change handling. | 2 | Model close operations implemented; UI confirmation and native resource cleanup not implemented |
| FR-10 | Detect and preserve supported text encodings. | 3 | Encoding enum exists; detection/decoding/serialization not implemented |
| FR-11 | Preserve line-ending convention when saving. | 3 | EOL enum exists; detection/conversion/serialization not implemented |
| FR-12 | Find and replace text. | 3 | Not implemented |
| FR-13 | Provide Go To Line, Select All, and date/time insertion. | 3 | Not implemented |
| FR-14 | Provide zoom controls. | 3 | Not implemented |
| FR-15 | Support optional word wrap and status information. | 3 | Not implemented |
| FR-16 | Allow font and theme customization. | 4 | Not implemented |
| FR-17 | Persist user preferences. | 4 | Not implemented |
| FR-18 | Provide a basic settings dialog. | 4 | Not implemented |

## Non-functional requirements

| ID | Requirement | Verification | Current status |
|---|---|---|---|
| NFR-01 | Use native Win32 UI; no UI framework runtime. | Dependency and binary inspection | Design decision accepted; UI not implemented |
| NFR-02 | Target Windows 10/11 x64. | Build and runtime tests on supported versions | Windows x64 CI builds; runtime compatibility not yet verified |
| NFR-03 | Produce a standalone release executable. | Clean-machine execution test | Not met yet; current release build is a library target |
| NFR-04 | Minimize resource use and executable size; targets are measured, not assumed. | Repeatable comparison against Windows Notepad | Not measured |
| NFR-05 | Handle Unicode text, including accented characters and emoji. | Automated and manual test corpus | Unicode filename title behavior has unit tests; editor text/file round-trip not implemented |
| NFR-06 | Keep operations responsive for representative text files. | Repeatable manual performance checks | Not measured |
| NFR-07 | Apply test-driven development to behavior-sized changes. | Review commits/diffs and observe Red-Green-Refactor evidence | Workflow adopted; core model has unit tests |
| NFR-08 | Keep CI green for every published change. | GitHub Actions on pushes and pull requests | Windows x64 CI configured; PR #2 verified all jobs green |

## Quality and acceptance criteria

- A requirement is accepted only when its behavior is implemented and supported by relevant automated-test, manual-test, or build evidence.
- For testable logic, tests are written before implementation and the expected Red failure is observed.
- Keep implementation minimal until tests pass (Green), then refactor with tests remaining green.
- The Red intermediate state is not committed or pushed; published commits should pass CI.
- Native UI behavior not covered by automated tests has an explicit manual verification record.
- Planned requirements must not be described as completed functionality.
