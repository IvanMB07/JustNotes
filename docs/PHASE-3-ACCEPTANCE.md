# Phase 3 acceptance criteria

Status legend: **Implemented** (code exists), **Automated** (test run and observed), **Verified on Windows** (manual or Win32 check run on Windows). A block is complete only after Windows verification.

## B1 — Encodings and line endings

Policy: ADR-0008 (encodings), ADR-0007 (line endings).

### Automated (Linux harness, observed)

| ID | Criterion | Status |
|---|---|---|
| P3-B1-A01 | UTF-8, UTF-8 BOM, UTF-16 LE and BE are detected from the BOM and decoded. | Automated |
| P3-B1-A02 | UTF-16 without BOM containing NUL bytes is rejected with `ContainsNul`. | Automated |
| P3-B1-A03 | U+0000 is rejected in every encoding. | Automated |
| P3-B1-A04 | Odd-length UTF-16 is rejected with `TruncatedUtf16`. | Automated |
| P3-B1-A05 | Unpaired high or low surrogates are rejected with `UnpairedSurrogate`. | Automated |
| P3-B1-A06 | Non-BMP text (for example `A😀`) round-trips in UTF-16 LE/BE with the exact expected bytes. | Automated |
| P3-B1-A07 | Every encoding round-trips CRLF, LF, CR, empty text and emoji through files. | Automated |
| P3-B1-A08 | New documents are UTF-8 without BOM with CRLF breaks. | Automated |

### Windows (manual, not yet run)

| ID | Procedure | Expected |
|---|---|---|
| P3-B1-M01 | Open a UTF-16 LE file that contains emoji. | Text displays correctly; the emoji is not split. |
| P3-B1-M02 | Open a UTF-16 BE file that contains emoji. | Same as M01. |
| P3-B1-M03 | Edit a UTF-16 LE file, save, and inspect the raw bytes. | File starts with `FF FE` and is still UTF-16 LE. |
| P3-B1-M04 | Save a UTF-16 BE file after an edit and inspect the raw bytes. | File starts with `FE FF` and is still UTF-16 BE. |
| P3-B1-M05 | Open a file that contains U+0000 or UTF-16 without BOM. | Explicit error message; no document opens. |
| P3-B1-M06 | Open a UTF-16 file with an odd byte count. | Explicit "incomplete last character" error. |
| P3-B1-M07 | Create a new document (Ctrl+N), type `A😀`, save, and inspect bytes. | UTF-8 without BOM; CRLF line breaks. |
| P3-B1-M08 | Open a UTF-8 BOM file, edit, save, and inspect bytes. | BOM preserved. |
| P3-B1-M09 | Type emoji in a UTF-16 document, save, reopen. | Emoji preserved. |

### Known limitations (B1)

- UTF-16 without BOM whose bytes are valid UTF-8 without NUL is read as UTF-8 (ADR-0008).
- `window.rs::edit_text` converts EDIT content with `String::from_utf16`. An unpaired surrogate in EDIT returns an error to the caller. The Windows behavior on paste of such data is not verified.
- Save As keeps the document's encoding; there is no encoding selector.
- Win32 changes in B1: none. `window.rs` and `dialogs.rs` were not compiled in this environment (Windows target unavailable).

## B2 — Go to Line

Policy: ADR-0009 (in-memory dialog template). Lines are 1-based. The caret goes to the start of the requested line.

### Automated (Linux harness, observed)

| ID | Criterion | Status |
|---|---|---|
| P3-B2-A01 | Input is trimmed; leading zeros are accepted; `0`, negatives, empty and non-numeric input are rejected with distinct reasons. | Automated |
| P3-B2-A02 | Digits beyond `usize` are reported as out of range, not as a parse failure. | Automated |
| P3-B2-A03 | Empty text has one line; CRLF breaks start lines; a trailing CRLF creates an empty last line. | Automated |
| P3-B2-A04 | Line starts are UTF-16 indices; non-BMP characters count as two units. | Automated |
| P3-B2-A05 | The first line starts at 0; a line beyond the total is out of range with the total reported. | Automated |
| P3-B2-A06 | The dialog template is laid out as DLGTEMPLATE/DLGITEMTEMPLATE: header, DWORD-aligned items, font when DS_SETFONT is set, UTF-16 titles, no trailing words. | Automated (layout only) |

### Windows (manual, not yet run)

| ID | Procedure | Expected |
|---|---|---|
| P3-B2-M01 | Press Ctrl+G, and also use Edit → Go to Line... | The prompt opens centred over the main window with the title "Go to Line". |
| P3-B2-M02 | Empty document, enter `1`, OK. | No error; caret at position 0; typing inserts at the start. |
| P3-B2-M03 | Multi-line LF, CRLF and CR files (opened from disk), go to first, middle and last line. | Caret on the start of the requested line each time. |
| P3-B2-M04 | Enter `0`, `-1`, `abc`, and leave the field empty. | A specific message for each; the prompt reopens with the entry still in the field. |
| P3-B2-M05 | Enter a number greater than the line count. | Message names the requested line and the total. The prompt reopens. |
| P3-B2-M06 | Cancel, Esc, and the close button. | Nothing changes; the caret stays where it was. |
| P3-B2-M07 | A long document, go to a line far below the visible area. | The line is scrolled into view and the EDIT has focus (typing works at once). |
| P3-B2-M08 | Enter (default button) confirms the prompt. | Same as OK. |
| P3-B2-M09 | Document with emoji on earlier lines, go to a later line. | Caret lands on the correct line (no offset from surrogate pairs). |
| P3-B2-M10 | Two tabs, go to a line in the second tab. | Only the active document moves; the other tab's caret is unchanged. |
| P3-B2-M11 | Go to a line, then Undo. | Undo still works on the text; the caret move is not an edit. |
| P3-B2-M12 | Dialog appearance: font, spacing, and tab order (edit → OK → Cancel). | Looks like a native Windows dialog; Tab moves between controls as expected. |

### Known limitations (B2)

- The dialog's Win32 calls (`DialogBoxIndirectParamW`, dialog procedure, `SetFocus`) were written without a Windows compiler in this environment. The first Windows build is the first compile of this code.
- The prompt starts empty. It does not pre-fill the current line.
- The number is not restricted to digits while typing (ES_NUMBER is not set), so invalid characters are reported after OK instead of being blocked.

## Open Recent (separate block, after B2)

Policy: ADR-0010 (storage and format). Keeps at most 10 entries, newest first, without duplicates.

### Automated (Linux harness, observed)

| ID | Criterion | Status |
|---|---|---|
| P3-R-A01 | Recording adds to the front; reopening moves an entry without duplicating it; duplicates ignore ASCII case. | Automated |
| P3-R-A02 | The list keeps 10 entries and drops the oldest; reopening at the limit does not drop one. | Automated |
| P3-R-A03 | Remove returns the entry and shifts the rest; out-of-range remove changes nothing; clear empties the list. | Automated |
| P3-R-A04 | The text format round-trips; blank lines and CRLF are accepted; a missing or wrong header gives an empty list; duplicates are dropped; the list is capped. | Automated |
| P3-R-A05 | A missing file loads as empty; save creates the folder and round-trips; invalid bytes on one line keep the other entries; a failed folder creation is reported. | Automated |
| P3-R-A06 | Menu identifiers map to indices and back; identifiers outside the entry range are not entries; menu labels number the entry, double `&` and replace tabs. | Automated |
| P3-R-A07 | `LOCALAPPDATA` gives `JustNotes\recent.txt`; an unset or empty value gives no location. | Automated |

### Windows (manual, not yet run)

| ID | Procedure | Expected |
|---|---|---|
| P3-R-M01 | Start with no history. Open File → Open Recent. | Shows "No recent files" (greyed). |
| P3-R-M02 | Open three files with File → Open, then open the submenu. | Newest first, numbered 1 to 3, with full paths. |
| P3-R-M03 | Click an entry. | File opens (or its tab is focused if already open) and moves to the top. |
| P3-R-M04 | Open a file that is already open in another tab, through Open Recent. | Its tab is focused; the entry moves to the top; no second tab. |
| P3-R-M05 | Open 12 different files. | The submenu lists 10; the two oldest are gone. |
| P3-R-M06 | Close JustNotes and start it again. | The same entries appear, in the same order. |
| P3-R-M07 | Open the file at a path, rename or delete the file, then choose its entry. | A message says the file could not be found and asks whether to remove the entry. Yes removes it; No keeps it. |
| P3-R-M08 | Try to open a file that exists but cannot be read (for example, an invalid encoding). | The open error is shown; the file is not added to the history. |
| P3-R-M09 | Choose Clear Recent Files, then restart JustNotes. | The submenu shows "No recent files" both before and after the restart. |
| P3-R-M10 | Corrupt `%LOCALAPPDATA%\JustNotes\recent.txt` (for example, delete its first line), then start JustNotes. | JustNotes starts with an empty history and no error dialog. |
| P3-R-M11 | Save As a new file. | It is not added to Open Recent (only opened files are). |
| P3-R-M12 | Make `%LOCALAPPDATA%\JustNotes\recent.txt` read-only, open a file. | The file opens normally; no error interrupts editing. The history is kept for the session. |

### Known limitations (Open Recent)

- The Win32 menu code and the confirmation dialog were written without a Windows compiler in this environment. The first Windows build is the first compile of this code.
- A file that cannot be found is reported through "does not exist" logic (`Path::exists`). Access-denied files can show the same message.
- The submenu is rebuilt on each change. Windows refreshes an open menu only when it is shown again, so a change made while a menu is open is visible the next time it opens.

### Commands to run on Windows

```
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```


## B3 — Insert date and time (F5)

Policy: the stamp uses the Windows regional short date and short time (`DATE_SHORTDATE` and `TIME_NOSECONDS`, user locale). No format is hard-coded. The text is inserted with `EM_REPLACESEL` (undoable, replaces the selection), so the native undo history is kept.

### Automated (Linux harness, observed)

| ID | Criterion | Status |
|---|---|---|
| P3-B3-A01 | The date and time are joined with one space. | Automated |
| P3-B3-A02 | An empty date or time is left out; both empty gives an empty stamp. | Automated |
| P3-B3-A03 | Non-ASCII regional text is kept unchanged. | Automated |
| P3-B3-A04 | A Win32 format result drops its terminating NUL; a zero or negative result means failure. | Automated |

### Automated (Windows only, not run in the Linux harness)

| ID | Criterion | Status |
|---|---|---|
| P3-B3-A05 | `clock::local_stamp` returns a non-empty date and time from the operating system. | Written; runs on Windows |
| P3-B3-A06 | F5 maps to Insert Date and Time with no modifier; the command identifier 1018 is unique. | Written; runs on Windows |

### Windows (manual, not yet run)

| ID | Procedure | Expected |
|---|---|---|
| P3-B3-M01 | Open an empty document and press F5. | The short date and short time appear at the caret. |
| P3-B3-M02 | Put the caret in the middle of a text and press F5. | The stamp is inserted at the caret; the text before and after is unchanged. |
| P3-B3-M03 | Put the caret at the start of the document and press F5. | The stamp is inserted at the start. |
| P3-B3-M04 | Put the caret at the end of the document and press F5. | The stamp is inserted at the end. |
| P3-B3-M05 | Select a word and press F5. | The selection is replaced by the stamp. |
| P3-B3-M06 | Press Ctrl+Z after F5. | The stamp is removed in one step; the earlier text is unchanged. |
| P3-B3-M07 | Press F5 on an unmodified document. | The title shows the modified marker (`*`) and the document is marked modified. |
| P3-B3-M08 | Open two tabs; press F5 in the second tab after switching to it. | The stamp goes into the active tab only. |
| P3-B3-M09 | After F5, keep typing without moving the caret. | Focus stays in the editor; typing continues at the caret. |
| P3-B3-M10 | Save the document, close it and open it again. | The stamp is saved as plain text in the document's encoding, and reopens unchanged. |
| P3-B3-M11 | Set Windows to another short date format (Settings → Time & language → Region), press F5 in JustNotes again. | The stamp follows the new format. Restore the original setting afterwards. |
| P3-B3-M12 | Use F5 on a document that is UTF-16 LE with BOM. | The stamp is inserted; saving keeps UTF-16 LE with BOM. |

### Known limitations (B3)

- Insertion behaviour (positions, selection, undo, modified state, focus) is EDIT control behaviour. It is checked manually, not automated, because it cannot be reproduced without the Win32 control.
- The stamp uses the local time when F5 is pressed. A document is not refreshed when it is saved again.
- The Win32 code (`clock.rs`, the command handler and the menu entry) was written without a Windows compiler in this environment. The first Windows build is the first compile of this code.
- The `windows` crate features `Win32_Globalization` and `Win32_System_SystemInformation` were added to `Cargo.toml`. No new crate was added.
- If Windows cannot format the date or the time, JustNotes shows "Could not read the system date and time." and inserts nothing.

### Commands to run on Windows

```
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo check
cargo build --release
```


## B4 — Editor zoom (View → Zoom)

Policy: the zoom is a percentage from 50% to 300%, moved in steps of 10 points from the default 100%. The level is stored on each `Document` (view state, not content, not saved). At 100% the EDIT control uses its stock `SYSTEM_FONT` and no custom font is created. Other levels use a scalable Tahoma Bold font (base `lfHeight = -13`, with metrics matched to the stock control font) scaled by height, cached per zoom level in `ZoomFonts` and deleted when the window closes. The stock `SYSTEM_FONT` is not used for zoomed levels because it can be a raster font that GDI does not scale by height. Changing the zoom never changes the text, the undo history or the modified state. The zoom is kept for the session only.

### Automated (Linux harness, observed)

| ID | Criterion | Status |
|---|---|---|
| P3-B4-A01 | The default is 100%; zoom in and out move by exactly one step (10 points). | Automated |
| P3-B4-A02 | Zoom in stops at 300% and zoom out stops at 50%, and repeated steps never leave that range. | Automated |
| P3-B4-A03 | Restore Default returns 100% from any level. Out-of-range values are clamped. | Automated |
| P3-B4-A04 | The font height is scaled with rounding away from zero, keeps its sign, and is unchanged at 100%. | Automated |
| P3-B4-A05 | Every document constructor starts at 100%; changing the zoom does not mark the document modified or change its text; each document keeps its own zoom. | Automated |

### Automated (Windows, observed)

| ID | Criterion | Status |
|---|---|---|
| P3-B4-A06 | Ctrl+plus (and Ctrl+Shift+plus where plus requires Shift), Ctrl+minus and Ctrl+0 map to Zoom In, Zoom Out and Restore Default Zoom; the command identifiers are unique. | Automated on Windows |
| P3-B4-A07 | The View → Zoom caption position matches the caption inside the Zoom items. | Runs on Windows |

### Windows (manual)

Live Win32 automation on the debug build exercised M01–M09 and M11–M12 (real shortcuts, menu commands, tab switching, font metrics and screenshots, GDI counts and close prompts). M10 (saving and reopening a real file at a non-default zoom) remains a manual check; zoom non-persistence is covered by tests.

| ID | Procedure | Expected |
|---|---|---|
| P3-B4-M01 | Press Ctrl+plus several times. | The text grows one step at a time, up to 300%. |
| P3-B4-M02 | Press Ctrl+minus several times. | The text shrinks one step at a time, down to 50%. |
| P3-B4-M03 | Keep pressing Ctrl+plus at 300% and Ctrl+minus at 50%. | Nothing changes beyond the limits and nothing errors. |
| P3-B4-M04 | Press Ctrl+0. | The text returns to 100%. |
| P3-B4-M05 | Use View → Zoom → Zoom In, Zoom Out and Restore Default Zoom. | Each item does the same as its shortcut. |
| P3-B4-M06 | Type before a zoom change, change the zoom, then type again. | All text is intact and in order; Ctrl+Z still undoes the typing as before. |
| P3-B4-M07 | Open two documents and set a different zoom in each. | Each document shows its own size. |
| P3-B4-M08 | Switch repeatedly between the two tabs. | Each tab keeps its zoom; the caption in View → Zoom shows the active tab's level. |
| P3-B4-M09 | Create a new tab after changing the zoom of another tab. | The new tab starts at 100%. |
| P3-B4-M10 | Save, close and open the documents again. | The text is unchanged; the zoom is not saved in the file. |
| P3-B4-M11 | Close tabs and then the application. | No error dialog and no unexpected behaviour. |
| P3-B4-M12 | Open View → Zoom after changing the level. | The caption reads "Current zoom: N%" with the active document's level. |

### Known limitations (B4)

- The zoom is not remembered between sessions. New documents always start at 100%.
- Ctrl plus the numeric keypad plus and minus are not bound. Only the main keyboard shortcuts in the specification are.
- Zoomed levels render in Tahoma Bold; at 100% the EDIT control returns to its stock `SYSTEM_FONT`.
- Both Ctrl++ and Ctrl+Shift++ are bound to Zoom In for layouts where plus requires Shift. Keyboard layouts that place plus elsewhere must still be checked manually (M01).

### Commands to run on Windows

```
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo check
cargo build --release
```


## B5 — Word wrap (View → Word Wrap)

Policy: off by default. The setting is kept per document, so each tab has its own. The wrap style of the EDIT control is only read when the control is created, so toggling creates the active tab's EDIT control again. The text, the selection, the caret and the modified state are copied to it. Undo history and the vertical scroll position are not copied (see limitations). The View menu shows a check mark for the active document.

### Automated (Linux harness, observed)

| ID | Criterion | Status |
|---|---|---|
| P3-W-A01 | With wrap on, the EDIT style loses `ES_AUTOHSCROLL` and `WS_HSCROLL` and keeps every other bit; applying wrap on twice gives the same style. | Automated |
| P3-W-A02 | Every document constructor starts with wrap off; changing wrap does not mark the document modified or change its text; each document keeps its own setting. | Automated |

### Windows (manual, not yet run)

| ID | Procedure | Expected |
|---|---|---|
| P3-W-M01 | Start JustNotes, type a line longer than the window and open View → Word Wrap. | Wrap starts off: the line scrolls horizontally and the item has no check mark. |
| P3-W-M02 | Choose View → Word Wrap. | A check mark appears; the long line wraps at the window width; no horizontal scroll bar. |
| P3-W-M03 | Choose View → Word Wrap again. | The check mark goes; horizontal scrolling returns. |
| P3-W-M04 | With wrap on, resize the window wider and narrower. | The lines rewrap to the new width. |
| P3-W-M05 | Open two tabs. Turn wrap on in one only. | The other tab stays unwrapped; the check mark follows the active tab. |
| P3-W-M06 | Switch between the two tabs several times. | Each tab keeps its own setting and its text. |
| P3-W-M07 | Toggle wrap ten times in a row. | No text is lost or duplicated. |
| P3-W-M08 | Select a word in the middle of a line, then toggle wrap. | The same text stays selected and the caret stays at the same character. |
| P3-W-M09 | Toggle wrap on an unmodified document. | The title shows no `*`. On a modified document, the `*` stays. |
| P3-W-M10 | Save, close and open the document again, with wrap on and off. | The text is unchanged and the wrap setting is not saved in the file. |
| P3-W-M11 | Set a zoom level, then toggle wrap. | The zoom stays for that document. |
| P3-W-M12 | Toggle wrap, then type. | The text goes to the editor at the caret; focus stays in the editor. |

### Known limitations (B5)

- Toggling wrap creates a new EDIT control, so the undo history of that tab is reset. Ctrl+Z only undoes changes made after the toggle.
- The vertical scroll position is not kept. The caret stays at the same character and is scrolled into view by Windows.
- The setting is per document. Notepad applies wrap to the whole window; this was chosen so that each tab keeps its own view, as zoom does.
- No keyboard shortcut is defined, because the specification does not name one.
- The Win32 code was written without a Windows compiler in this environment. The first Windows build is the first compile of this code.

### Commands to run on Windows

```
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo check
cargo build --release
```


## B6 — Find and replace (Edit → Find / Replace)

Commands: Edit → Find... (Ctrl+F), Find Next (F3), Find Previous (Shift+F3), Replace... (Ctrl+H). The find bar (ADR-0011) appears above the editor with the search field, previous and next buttons, Match case, Wrap around and a close button; Replace opens the replace row too. The last search text and options are kept for the run of the application, across tabs. Searches work on the active document and never change its text or its modified state.

### Automated (Linux harness, observed)

- `find.rs` has 17 tests: forward and backward search from the selection, wrap around on and off, case-sensitive and case-insensitive matching, exact-selection check, consecutive matches, empty and special-character queries, and Replace All with empty replacement and with a span that keeps text outside the matches.
- `find_bar_input.rs` has 6 tests: key meanings, Esc and Ctrl+F/H, plain text keys left to the field, swallowed Enter/Esc characters, button ids, and id uniqueness.
- Harness result: 195 passed, 23 failed. The 23 failures are the pre-existing Windows-path baseline and are unrelated to this block.
- `cargo clippy` on the harness: 0 warnings. `rustfmt --check` on the changed files: clean.
- The Win32 code (`find_bar.rs`, `window.rs`, `dialogs.rs`, `menu.rs`) was not compiled against the Windows target in this environment; only the Linux target is installed here. Only rustfmt and the signature checks ran on it. A Windows build is the first real check.

### Windows (manual, not yet run)

- P3-F-M01: Ctrl+F shows the find bar with the last search selected in the field; typing replaces it, and Enter selects the next match.
- P3-F-M02: F3 selects the next match without opening the dialog; Shift+F3 selects the previous one.
- P3-F-M03: With Wrap around off, the last match shows `Not found` in the bar instead of wrapping.
- P3-F-M04: Match case on finds only exact case; off finds any case.
- P3-F-M05: Ctrl+H opens the replace row. The Replace button with a match selected replaces it and selects the next match.
- P3-F-M06: Replace with no match selected only selects the next match and does not change text.
- P3-F-M07: Replace All replaces every match in one step; a single Ctrl+Z restores the original text.
- P3-F-M08: Searching, selecting matches and cancelling the dialog do not mark the document modified (title has no `*`).
- P3-F-M09: With several tabs, a search after switching tabs works on the newly active document only.
- P3-F-M10: Searching with Word Wrap on and zoom at 200% selects and scrolls to the match correctly.
- P3-F-M11: An empty search field does nothing on F3; the bar opens with the field focused instead.
- P3-F-M12: Esc in a bar field closes the bar and returns focus to the document; the editor text is not changed.
- P3-F-M13: While focus is in a bar field, Ctrl+C, Ctrl+V and Ctrl+A act on the field, not on the document.
- P3-F-M14: The bar keeps the match highlighted (ES_NOHIDESEL) while focus is in the bar.
- P3-F-M15: The bar uses the custom dark chrome: raised `#292C32` fields with subtle borders, magnifier and history chevron inside the search field, linear previous/next/expand/close icons, integrated custom check boxes and Replace buttons, and hover/pressed/focus states. Record screenshots at 600 px, 960 px and 150% DPI.
- P3-F-M16: Tab and Shift+Tab move focus through the visible custom controls and fields with a visible focus indicator; Space or Enter activates the focused control; Esc closes the bar. When the replace row is collapsed, focus skips its controls.
- P3-F-M17: The history chevron opens a dropdown with executed searches newest first (deduplicated, up to 8); Up/Down/Enter/Esc and mouse clicks select or dismiss; an empty list shows `No hay búsquedas recientes` / `No recent searches`. New tabs created after startup leave the dropdown visible when opened.
- P3-F-M18: In Spanish and English the custom labels and placeholders fit without clipping at 600 px and 150% DPI.

### Known limitations (B6)

- The EDIT control keeps only one undo step, so Replace All is undone as a whole, but any later edit replaces that undo step.
- Search text and the search-history dropdown are kept in memory only for the run of the application and are not saved between sessions; the history list has no persisted settings.

### Commands to run on Windows

```powershell
git fetch origin
git switch feature/find-replace
git pull --ff-only
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo check
cargo build --release
cargo run
```

## Persistent settings (Settings... in the File menu, ADR-0012)

Two defaults are saved in `%LOCALAPPDATA%\JustNotes\settings.txt`: Word Wrap and zoom for new documents. Documents that are already open are not changed, and each document keeps its own Word Wrap and zoom after it is created.

### Automated (Linux harness, observed)

- `settings.rs` has 17 tests: defaults, valid and invalid Word Wrap and zoom values, zoom limits, unknown and garbage lines, byte order mark, round trip, zoom input rule, missing file, corrupt bytes, save and load between runs, folder creation, save failure, defaults applied to new documents only, and the storage path.
- Harness result: 212 passed, 23 failed. The 23 failures are the pre-existing Windows-path baseline.
- The Win32 code (`dialogs.rs`, `window.rs`, `menu.rs`) was not compiled against the Windows target here. Only rustfmt and the signature checks ran on it.

### Windows (manual, not yet run)

- P3-S-M01: With no settings file, File → Settings shows Word wrap off and zoom 100.
- P3-S-M02: Set Word wrap on and zoom 150, press OK. A new tab (Ctrl+N) starts with word wrap on and zoom 150; tabs that were already open do not change.
- P3-S-M03: `%LOCALAPPDATA%\JustNotes\settings.txt` contains `word_wrap=on` and `zoom=150`.
- P3-S-M04: Close and reopen JustNotes. The first tab and a new tab use the saved defaults.
- P3-S-M05: Press Cancel after changing values. The dialog closes, the current defaults stay the same, and the file keeps its previous content.
- P3-S-M06: Enter zoom 49, 301 or `abc` and press OK. A message appears, the dialog stays open, and nothing is saved until a valid value is entered.
- P3-S-M07: Replace the file with random bytes and start the application. It starts with word wrap off and zoom 100.
- P3-S-M08: Make the folder read-only and press OK with a change. The dialog reports that the defaults could not be saved, but new tabs use the new values for this session.
- P3-S-M09: Word wrap and zoom changed in one tab do not affect another tab.
- P3-S-M10: Open Settings with `word_wrap=on` and `language=es` saved. Word wrap and Español show checked and English unchecked; clicking Word wrap and Español updates the check marks immediately, and OK saves `word_wrap=off` and `language=es` (or the clicked values). Verified on Windows 11 build 26300 with real mouse clicks and screenshots on 2026-12-24; `settings_checkbox_checked` covers the state mapping.

### Known limitations (settings)

- Only Word Wrap and zoom are saved. Fonts, themes and window geometry are later tasks.
- Opened files also take the defaults when they get a tab, because they are new tabs in the session.

### Commands to run on Windows

```powershell
git pull --ff-only
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo check
cargo build --release
cargo run
```

## Native popup menus (File, Edit, View; ADR-0014)

### Windows manual checks

- P3-N-M01: With the app in the Windows dark theme, open File, Edit and View from the custom menu bar. The popup panels use the native dark surface with light labels, separators, accelerator column and submenu arrows instead of a white panel. Verified on Windows 11 build 26300 (A/B capture: white without `uxtheme` dark-mode request, dark with it) on 2026-12-24.
- P3-N-M02: Keyboard mnemonics (`Alt`), arrow navigation, `Enter`, `Esc`, checked entries (Word Wrap/zoom), disabled entries and the Open Recent submenu still work on the native popups.
- P3-N-M03: If the OS ignores the undocumented `uxtheme` entry points, menus stay usable with the system (light) theme; this fallback has not been exercised on an older Windows build here.

### Commands to run on Windows

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --release
```

## Localization — document names and confirmation prompts

The application language applies to application-owned document labels and confirmation text. The document model keeps its internal fallback name unchanged; the UI resolves an untitled document to the selected language.

### Windows manual checks

| ID | Procedure | Expected |
|---|---|---|
| LOC-M01 | Set the application language to Spanish and create a new tab. | The tab label is `Sin título`; the window title is `Sin título - JustNotes`. |
| LOC-M02 | Type text in that tab and close it. | The confirmation asks `¿Guardar los cambios de "Sin título" antes de continuar?`. |
| LOC-M03 | Choose No, then repeat and choose Cancel. | No discards the tab; Cancel leaves the tab open. |
| LOC-M04 | Change the application language while an untitled tab is open. | The existing tab label and window title update immediately. |
| LOC-M05 | Save the untitled document under a file name. | The tab and window title use the actual file name, not the localized untitled label. |
| LOC-M06 | Change the language to English and create a new tab. | The tab and window title use `Untitled`. |
| LOC-M07 | Save a document with mixed line endings. | The normalization confirmation is displayed in the selected application language. |

The Yes/No/Cancel button captions of the native Win32 message box follow the Windows display language; the prompt text follows the JustNotes application language.
