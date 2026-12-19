# ADR-0008: Text encodings

- Status: Accepted (Phase 3, block B1)
- Date: 2026-12-18
- Related: ADR-0007 (line endings), ADR-0006 (per-document EDIT controls)

## Context

JustNotes must open and save UTF-8, UTF-8 with BOM, UTF-16 LE and UTF-16 BE files without silent
conversion. The classic EDIT control stores text as UTF-16 and cannot hold U+0000, so the document
model and the control need an explicit, documented boundary.

## Decision

### Supported encodings and detection

- Detection uses byte-order marks only:
  - `EF BB BF`: UTF-8 with BOM.
  - `FF FE`: UTF-16 LE.
  - `FE FF`: UTF-16 BE.
- Without a BOM the file is read as UTF-8 and the bytes must be valid UTF-8. There are no
  heuristics for other encodings.

### Rejected input (explicit errors, nothing is converted or replaced)

- Invalid UTF-8 without a BOM.
- UTF-16 with an odd number of bytes after the BOM (truncated).
- UTF-16 with an unpaired surrogate (high without low, or low without high).
- Any text that contains U+0000, in any encoding. Two reasons:
  - The EDIT control truncates text at U+0000 when loading it.
  - Without a BOM, a file containing NUL bytes is almost always UTF-16 without a BOM. It is rejected
    with an explicit message instead of being opened as corrupted text.
- UTF-16 without a BOM is therefore rejected when it contains NUL bytes or invalid UTF-8. A
  UTF-16 file without BOM whose bytes happen to be valid UTF-8 without NUL is read as UTF-8. This
  is a known limitation: without a BOM no reliable detection exists, and this ADR adds no heuristic.

### Representation

- `Document::content` is UTF-8 `String`. Line breaks are the file's own breaks (ADR-0007).
- The EDIT control receives UTF-16 by way of `Document::text_for_edit` (CRLF breaks).
- Non-BMP characters (for example emoji) are stored as one UTF-8 scalar value in `content`, and as a
  surrogate pair in the EDIT control and in UTF-16 files. Conversions must round-trip exactly.

### Saving

- Save writes the document's encoding. A UTF-16 document stays UTF-16 with the same endianness and
  BOM. A BOM-bearing document keeps its BOM.
- Save As keeps the document's encoding. Phase 3 has no encoding selector.

### New (untitled) documents

- Encoding: UTF-8 without BOM.
- Line breaks: CRLF (`EolFormat::Crlf`), the Windows default.
- Saved with those settings. Nothing else is inferred.

## Consequences

- Round-trip tests cover every encoding, every EOL style, empty files, BMP and non-BMP text, and
  rejected inputs.
- Files that open in older JustNotes builds as "unsupported" now open. UTF-16 files saved by
  JustNotes are written with a BOM.
- The rejection rules are deliberately narrow. Files outside them (for example UTF-16 without BOM
  that is valid UTF-8 and has no NUL) are read as UTF-8 and may show garbage characters. That
  limitation must be documented for users.
- Error messages are explicit and name the file and the reason.
