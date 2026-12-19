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

### Commands to run on Windows

```
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```
