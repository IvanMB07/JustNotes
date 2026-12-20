# Phase 2 — Native Tabs and Document Lifecycle Acceptance

## Purpose

This checklist verifies native Windows behavior that automated tests cannot fully establish. Run it against the current Release executable on a real Windows desktop. Do not mark scenarios passed without executing them.

## Test environment

Record:
- Date:
- Windows edition/version/build:
- Architecture:
- Display scaling:
- Rust toolchain:
- Commit SHA:
- Build command/result:
- Executable path:

## Build gate

Run from the repository root in PowerShell:

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo check
cargo build --release
```

Record actual output and exit status. Check GitHub Actions for the exact tested commit separately.

## Manual scenarios

Record Pass / Fail / Not tested and notes for every scenario.

| ID | Scenario | Expected result | Result / notes |
|---|---|---|---|
| P2-M01 | Launch application | One empty document is selected and editable. | |
| P2-M02 | Create 3 tabs and type different content in each | Each tab retains only its own text. | |
| P2-M03 | Switch tabs repeatedly | Correct document is visible and selected; no content is mixed. | |
| P2-M04 | Move caret and selection in each document, then switch away/back | Caret and selection are retained by the existing EDIT control. | |
| P2-M05 | Scroll long documents, switch away/back | Each document retains its own scroll position. | |
| P2-M06 | Type, undo, switch tabs, undo again | Undo behavior remains associated with the correct EDIT control. | |
| P2-M07 | Open several text files | Each file opens in a separate tab; existing tabs remain open. | |
| P2-M08 | Save active and inactive documents | The requested document is saved, not whichever tab happens to be active. | |
| P2-M09 | Save As from multiple tabs | Each document receives its own path/title after successful save. | |
| P2-M10 | Close an unmodified active tab | The tab closes and another document becomes active. | |
| P2-M11 | Close an unmodified inactive tab | The intended tab closes; active document remains correct. | |
| P2-M12 | Close modified tab and choose Save | Tab closes only after a successful save. | |
| P2-M13 | Close modified tab and choose Don't Save | Changes are discarded and the tab closes. | |
| P2-M14 | Close modified tab and choose Cancel | Tab remains open with content and modified marker intact. | |
| P2-M15 | Close the final tab using its X | The application window closes after the tab's unsaved-change decision is resolved. | |
| P2-M16 | Close application with several modified tabs and choose Cancel | Application stays open; unresolved documents remain intact. | |
| P2-M17 | Close application with several modified tabs and save/discard | Each modified document is resolved; application closes only when all choices permit it. | |
| P2-M18 | Repeat create/switch/close cycles | No crash, stale tab, incorrect focus or obvious resource growth. | |
| P2-M19 | Resize, minimize, maximize and restore with multiple tabs | Top bar, editor and status area remain correctly laid out. | |
| P2-M20 | Use Ctrl+N, Ctrl+O and Ctrl+W plus menu and + button | Keyboard, menu and button paths trigger the same expected commands. | |
| P2-M21 | Open a file, then open the same file again | The existing tab is activated; no duplicate tab is created. | |
| P2-M22 | Open LF, CRLF and CR files; save each without editing; compare bytes | Original bytes and line endings are preserved. | |
| P2-M23 | Open a LF file, edit it and save | Saved file retains LF line endings. | |
| P2-M24 | Open a file with mixed line endings, save without editing; compare bytes | Original bytes remain unchanged. | |
| P2-M25 | Edit a file with mixed line endings and save | A confirmation appears before normalization; declining writes nothing. | |
| P2-M26 | Save As to a path already open in another tab | No overwrite occurs; the existing tab is activated and an explanatory message appears. | |
| P2-M27 | Open files containing CR-only and mixed line endings | Lines display separately and correctly. | |
| P2-M28 | Open an LF file, insert a character and save | Only the intended text changes; line endings remain LF. | |
| P2-M29 | Double-click the empty top-bar area | Window maximizes; a second double-click restores it. | |
| P2-M30 | Use minimize/maximize/restore/close controls, including while maximized | Each control responds correctly and remains clickable after state transitions. | |

## Failure handling

If any scenario fails:
1. Record exact reproduction steps and expected/actual behavior.
2. Capture relevant console/log output and screenshot if useful.
3. Create a focused fix branch from the appropriate integration point.
4. Add a regression test for behavior that can be isolated from Win32.
5. Retest the affected scenario and the relevant checklist subset.

## Sign-off

- [ ] All required scenarios pass on the target Windows environment.
- [ ] Automated build/test gate passes on the exact commit.
- [ ] Exact commit's CI result checked.
- [ ] Known platform limitations documented.
- [ ] Reviewer/date:

## Verification note

This document is a procedure, not a record of successful execution. Leave result cells blank until the corresponding test has actually been run.
