# ADR-0007: Line-ending preservation on save

- Status: Accepted (mixed-EOL policy decided by the project owner, 2026-12-18)
- Date: 2026-12-18

## Context

The classic multiline EDIT control treats only CRLF as a hard line break. A bare LF or CR is not
displayed as a new line. Loading a file with LF or CR breaks therefore joins its lines on screen, and
saving the edited control text would write the joined text (data loss). An earlier version of this
ADR assumed the control normalized breaks on load; that assumption was wrong and was found by
manual testing on Windows.

Microsoft documents CRLF as the hard line break ("A hard line break consists of one carriage return
and a line feed", EM_FMTLINES). The EDIT control's own behaviour for bare LF and CR is confirmed by
manual testing, not by documentation.

## Decision

- Two representations are kept apart:
  - The EDIT control's representation: every break as CRLF. `Document::text_for_edit` produces it
    when a document is loaded into a control.
  - The document's content: the text as loaded, with its original breaks. It is what unmodified
    saves write and what the document's EOL style refers to.
- Converting to CRLF at load is a temporary representation for the control. It does not change
  `Document::content`.
- On load, detect the file's line-break profile in `src/eol.rs`: the dominant break (CRLF, LF or CR)
  and whether more than one style appears. The dominant break is stored in `Document::eol_format`.
- Keep the content the document was loaded with (or last saved with) in `Document::content`, unconverted.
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
