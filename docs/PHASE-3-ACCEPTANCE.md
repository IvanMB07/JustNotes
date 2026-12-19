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

### Commands to run on Windows

```
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```
