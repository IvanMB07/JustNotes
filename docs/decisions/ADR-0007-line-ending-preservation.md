# ADR-0007: Line-ending preservation on save

- Status: Accepted (mixed-EOL policy decided by the project owner, 2026-12-18)
- Date: 2026-12-18

## Context

The EDIT control normalizes every line break in the text it returns (CRLF in practice), so the
text read from the control does not reflect the bytes of the file. Writing the control text
therefore rewrites line endings even when the user made no edits, which is a silent conversion.

## Decision

- On load, detect the file's line-break profile in `src/eol.rs`: the dominant break (CRLF, LF or CR)
  and whether more than one style appears. The dominant break is stored in `Document::eol_format`.
- Keep the content the document was loaded with (or last saved with) in `Document::content`.
- On save, `Document::text_for_save` applies this rule:
  - Unmodified document: write the stored content unchanged. No conversion takes place.
  - Modified document: convert the control text to `eol_format` with `eol::convert`.
- After a successful save, the stored content is the text that was written.
- `eol::convert` normalizes CRLF, LF and CR before emitting the target, so its result does not depend
  on the form in which the control returns line breaks.

## Consequences

- Saving without edits never changes a file's bytes, including files with mixed line breaks.
- Edited files with a single line-break style keep that style.
## Mixed line breaks (decided)

- Per-line metadata is not kept. The architecture stays as it is.
- A document with mixed line breaks that is modified is normalized to its dominant style, and only
  after the user confirms. The confirmation names the target style; the default button is No.
- Cancelling the confirmation aborts the save. The document stays open, keeps its changes and
  keeps its modified state. Nothing is written.
- An unmodified document with mixed breaks is saved verbatim, with no prompt.
- After a successful save, the document's stored content is the normalized text, so the mixed flag
  is recomputed and the next save needs no confirmation.
- Preserving individual line breaks would require per-line metadata outside the EDIT control. It is
  not planned.
- Verifying the control's actual returned form (CRLF or LF or CR) requires Windows; the conversion
  is correct for any of them.
