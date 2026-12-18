# Phase 2 — Native Tabs and Document Lifecycle Acceptance

## Purpose

This checklist verifies native Windows behavior that unit and integration tests cannot fully establish. Phase 2 is implemented in code; do not mark this checklist complete until each applicable scenario has been run against the release executable on a real Windows desktop.

## Test environment

Record before testing:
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

Record the actual output and exit status. Check GitHub Actions for the exact tested commit separately.

## Manual scenarios

For each scenario record Pass / Fail / Not tested and notes.

| ID | Scenario | Expected result | Result / notes |
|---|---|---|---|
| P2-M01 | Launch application | One empty Untitled tab is selected and editable. | |
| P2-M02 | Create 3 tabs and type different content in each | Each tab retains only its own text. | |
| P2-M03 | Switch tabs repeatedly | Correct document is visible and selected; no content is mixed. | |
| P2-M04 | Move caret and selection in each document, then switch away/back | Caret and selection are retained by the existing EDIT control. | |
| P2-M05 | Scroll long documents, switch away/back | Each document retains its own scroll position. | |
| P2-M06 | Type, undo, switch tabs, undo again | Undo behavior remains associated with the correct EDIT control. | |
| P2-M07 | Open several UTF-8 files | Each file opens in a separate tab; existing tabs remain open. | |
| P2-M08 | Save active and inactive documents | The requested document is saved, not whichever tab happens to be active. | |
| P2-M09 | Save As from multiple tabs | Each document receives its own path/title after successful save. | |
| P2-M10 | Close an unmodified active tab | The tab closes and another document becomes active. | |
| P2-M11 | Close an unmodified inactive tab | The intended tab closes; active document remains correct. | |
| P2-M12 | Close modified tab and choose Save | Tab closes only after a successful save. | |
| P2-M13 | Close modified tab and choose Don't Save | Changes are discarded and the tab closes. | |
| P2-M14 | Close modified tab and choose Cancel | Tab remains open with content and modified marker intact. | |
| P2-M15 | Close the final tab | A new empty Untitled tab is created. | |
| P2-M16 | Close application with several modified tabs and choose Cancel | Application stays open; documents not yet resolved remain intact. | |
| P2-M17 | Close application with several modified tabs and save/discard | Each modified document is resolved; application closes only when all choices permit it. | |
| P2-M18 | Repeat create/switch/close cycles | No crash, stale tab, incorrect focus or obvious resource growth. | |
| P2-M19 | Resize, minimize, maximize and restore with multiple tabs | Tab strip, + button and active EDIT layout remain correct. | |
| P2-M20 | Use Ctrl+N, Ctrl+O and Ctrl+W plus menu and + button | Keyboard, menu and button paths trigger the same expected commands. | |
| P2-M21 | Open a file, then open the same file again (also with different letter case in the path) | The existing tab is activated; no second tab is created. | |
| P2-M22 | Open a LF file, a CRLF file and a CR file; save each without editing; compare bytes with the originals | Bytes are unchanged. | |
| P2-M23 | Open a LF file, edit it, save | Saved file uses LF line breaks only. | |
| P2-M24 | Open a file with mixed line breaks, save without editing; compare bytes | Bytes are unchanged. | |
| P2-M25 | Open a file with mixed line breaks, edit it, save | A confirmation names the target line-break style; the default button is No. Choosing No or closing the prompt writes nothing. Choosing Yes normalizes to the dominant style. | |
| P2-M27 | Same as P2-M25, choose No; then close the tab with Cancel at the unsaved prompt | The document stays open with its changes intact and modified marker set; the file on disk is unchanged. | |
| P2-M28 | Open A.txt, open B.txt, then Save As from B to A.txt (or Save As from an untitled tab to an open path) | Nothing is written; the tab for A.txt is activated and an explanatory message is shown; B keeps its content and its modified marker. | |
| P2-M26 | Force a document activation failure (for example, a fault-injected build) | The new document is closed, the previous one is active, and an error is shown. Not reachable by normal use; record as Not tested unless a fault-injected build exists. | |
| P2-M29 | Open a file with LF breaks only | Each line appears on its own line; no lines are joined. | |
| P2-M30 | Open a file with CR breaks only | Each line appears on its own line; no lines are joined. | |
| P2-M31 | Open a file with CRLF, LF and CR breaks (one of each, in that order, four lines) | Four lines are displayed separately. | |
| P2-M32 | Open an LF file, type a character in the middle, save, compare the file | Only the inserted character differs; all line breaks remain LF. | |

## Failure handling

If any scenario fails:
1. Record exact reproduction steps and expected/actual behavior.
2. Capture relevant console/log output and screenshot if useful.
3. Create a focused fix branch from the appropriate integration point.
4. Add a regression test for behavior that can be isolated from Win32.
5. Retest the affected scenario and the full checklist subset.

## Sign-off

- [ ] All required scenarios pass on the target Windows environment.
- [ ] Automated build/test gate passes on the exact commit.
- [ ] Exact commit's CI result checked.
- [ ] Known platform limitations documented.
- [ ] Reviewer/date:

## Known open items (not verified)

- F2-03: whether `TCM_DELETEITEM` sends `TCN_SELCHANGE` while the closed document is still in `AppState`. The Microsoft documentation for `TCM_DELETEITEM` does not state it. Not reproduced; left unchanged. Test by closing the active tab in a 3-tab session and watching focus and content.
