# JustNotes — Initial Requirements

This document captures the initial product scope. Requirements are provisional until validated during implementation.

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
| FR-08 | Detect and preserve supported text encodings. | 2 |
| FR-09 | Preserve line-ending convention when saving. | 2 |
| FR-10 | Find and replace text. | 2 |
| FR-11 | Provide Go To Line, Select All, and date/time insertion. | 2 |
| FR-12 | Provide zoom controls. | 2 |
| FR-13 | Support optional word wrap and status information. | 2 |
| FR-14 | Allow font and theme customization. | 3 |
| FR-15 | Persist user preferences. | 3 |
| FR-16 | Support multiple open documents through tabs. | 4 |
| FR-17 | Provide a basic settings dialog. | 4 |

## Non-functional requirements

| ID | Requirement | Verification |
|---|---|---|
| NFR-01 | Use native Win32 UI; no UI framework runtime. | Dependency and binary inspection |
| NFR-02 | Target Windows 10/11 x64. | Build and runtime tests on supported versions |
| NFR-03 | Produce a standalone release executable. | Clean-machine execution test |
| NFR-04 | Keep resource usage low; target under 10 MB as an aspiration. | Repeatable process-memory comparison |
| NFR-05 | Handle Unicode text, including accented characters and emoji. | Manual/automated test corpus |
| NFR-06 | Keep operations responsive for representative text files. | Manual performance checks |

## Scope exclusions

No AI features, accounts, cloud synchronization, session auto-restore, spell checking, syntax highlighting, plugins, advanced printing, or Fluent/Mica styling in the initial scope.

## Acceptance approach

A requirement is accepted only when its behavior is implemented and supported by relevant build, automated-test, or manual-test evidence. Planned requirements must not be described as completed functionality.
