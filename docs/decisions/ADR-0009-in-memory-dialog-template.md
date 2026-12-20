# ADR-0009: In-memory dialog template for Go to Line

- Status: Accepted (Phase 3, block B2)
- Date: 2026-12-19
- Related: ADR-0001 (native Win32 EDIT), ADR-0005 (command routing)

## Context

Go to Line needs a small modal prompt with a numeric text field, OK and Cancel. Options considered:

1. A dialog resource compiled from a `.rc` file. This needs a resource compiler step in the build (`build.rs` or a manual `rc.exe` step) and a generated resource embedded in the executable. It adds build tooling for a single dialog.
2. A dialog template built in memory and passed to `DialogBoxIndirectParamW`. No build step, no resources, no new dependency.
3. A custom modal window class with an EDIT and buttons, implemented by hand. More window-procedure code, with its own focus, keyboard and paint behavior to get right.

## Decision

Use option 2:

- `src/dialog_template.rs` builds the DLGTEMPLATE word layout as pure data. It has no Win32 calls and is tested on any platform by reading the template back.
- `src/dialogs.rs` packs the words into a 4-byte aligned buffer, calls `DialogBoxIndirectParamW`, and handles the dialog procedure (initial text, OK, Cancel).
- The dialog is modal to the main window. Its state is passed through the init parameter and kept in the dialog's `DWL_USER` slot for the duration of the call.

## Consequences

- The binary layout is verified by tests on Linux. The Win32 call and the dialog behavior are not, and need the Windows checks in `docs/PHASE-3-ACCEPTANCE.md` (P3-B2-M01 and onward).
- Changing the dialog means changing the spec in `go_to_line_spec`; there is no visual designer.
- Dialog font is "MS Shell Dlg" 8 pt, the classic dialog font on Windows.
- Packing assumes little-endian x64 Windows, the only target (ADR-0001 and the project constraints).
