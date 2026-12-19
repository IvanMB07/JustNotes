# ADR-0012: Persistent settings file and Settings dialog

- Status: Accepted (implements the persistent-settings specification of 2026-12-19)
- Date: 2026-12-19
- Related: ADR-0010 (recent files storage), ADR-0009 (in-memory dialog template), ADR-0008 (text encodings)

## Context

JustNotes needs to remember two preferences between runs: Word Wrap and zoom for new documents. Both already exist per document (B4, B5). Persisted defaults must not change documents that are already open, must not stop the editor from starting when the file is missing, corrupt or unwritable, and must not add dependencies.

## Decision

- **Location and writes.** `%LOCALAPPDATA%\JustNotes\settings.txt`. The folder rule is the one used by the recent-files store (`recent::store_path_from`); only the file name differs. Writes go through `file::write_text_file`, which is atomic (temporary file, then replace), so an interrupted write cannot leave a partial file.
- **Format.** One `key=value` line per setting: `word_wrap=on|off` and `zoom=50..300`. Unknown keys and lines without `=` are ignored, and a UTF-8 byte order mark is skipped. Reading never fails.
- **Invalid values.** An invalid value resets that key to its default, even when an earlier line set it. A missing or unreadable file gives the defaults.
- **Pure module.** `src/settings.rs` holds the format, the validation and the file read and write. It has no Win32 calls and is tested on Linux.
- **Application.** The settings are loaded before the first editor is created. The initial EDIT uses the saved Word Wrap value, so the menu, the EDIT and the document agree. Every document that gets a tab (New, Open, Open Recent and the first one) copies the defaults when it is created. After that, the document keeps its own Word Wrap and zoom.
- **Dialog.** Settings... in the File menu opens a modal dialog built from an in-memory template (ADR-0009). It has a Word wrap check box, a zoom field and OK and Cancel. An out-of-range zoom keeps the dialog open with a message. OK applies the defaults to new documents and saves them, and Cancel changes nothing.
- **Save failures.** If the file cannot be written, the dialog reports it, but the new defaults still apply to this session. The editor keeps working.

## Consequences

- No new dependency and no new Win32 resources beyond the dialog.
- The first document now starts with the saved Word Wrap value. Before this change the first EDIT was created with word wrap on while its document was off; that mismatch is fixed.
- Only two values are persisted. Window geometry, fonts and themes remain for later tasks (FR-20, FR-21).
- The settings file is plain text and can be edited by hand; invalid edits fall back to defaults.
