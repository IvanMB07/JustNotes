# ADR-0010: Recent files storage

- Status: Accepted (Phase 3, Open Recent)
- Date: 2026-12-19
- Related: ADR-0008 (encodings; the history uses its UTF-8 write path), ADR-0009 (in-memory dialogs)

## Context

File → Open Recent needs a list of the last 10 files, kept between runs. The list is independent
of documents. It must not block start-up when it is damaged or unreadable.

## Decision

- **Location**: `%LOCALAPPDATA%\JustNotes\recent.txt`, the per-user, non-roaming data folder. If
  `LOCALAPPDATA` is not set, the history is kept in memory for the session and not saved.
- **Format**: UTF-8 text. First line is a header, `JustNotes recent files v1`. Then one path per
  line, newest first. No database and no general configuration system.
- **Writes**: through `file::write_text_file`, the same atomic replace used for documents, so a
  failed write never leaves a partial file.
- **Reads**: the file is read as bytes and decoded lossily. A missing file, a wrong header or an
  unreadable file gives an empty history. Invalid bytes or blank lines on one line only lose that
  line; the other entries are kept. Duplicates are dropped and the list is capped at 10.
- **Recording**: an entry is recorded only when a file opens successfully, or when an already open
  file is activated. A failed open is not recorded. Save As does not record (the spec asks for
  opened files).
- **Missing files**: opening a recent entry whose file no longer exists asks whether to remove the
  entry. It is not removed silently.
- **Save failures** are not shown, because the history is a convenience and must not interrupt
  editing. The in-memory list is still updated.
- **Duplicate detection** is ASCII-case-insensitive, as Windows file names are.

## Consequences

- The logic (ordering, limits, parsing, persistence) is tested on any platform. The menu and the
  confirmation dialog are Win32 code and need the Windows checks in `docs/PHASE-3-ACCEPTANCE.md`.
- Paths that are not valid Unicode, or that contain line breaks, cannot be stored. Windows does not
  allow line breaks in file names, so this only affects non-Unicode names, which are left out.
- A history file that another program or a user edited with unusual encodings may lose lines that
  do not decode. This is accepted: the history is not document data.
