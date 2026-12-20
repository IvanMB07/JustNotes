# JustNotes — Development Plan

## Product objective

Build a lightweight, native Windows alternative to the classic Notepad workflow: plain-text editing, tabs, standard file operations, search and modest preferences.

Constraints:
- Rust stable, edition 2021, official `windows` crate and native Win32 APIs.
- Windows x64 initially; Windows 10/11 compatibility is a validation target.
- No UI framework, web runtime, AI, accounts, cloud services or telemetry.
- Keep dependencies and background work minimal.
- Measure binary size, memory, startup and responsiveness; do not infer performance from implementation language.
- Keep the native multiline EDIT control as the current editing surface unless a documented technical evaluation justifies a change.

## Status snapshot — 18 December 2026

| Area | Status | Notes |
|---|---|---|
| Rust/Cargo foundation and Windows x64 CI | Implemented | CI workflow exists; check the exact commit's Actions result before claiming a run passed. |
| Document and application models | Implemented | Win32-free document model; AppState manages multiple documents and active identity. |
| Native main window and message loop | Implemented | Resizable Win32 window and child controls. |
| Native editing surface and fixed dark theme | Implemented | Multiline EDIT, charcoal background and soft-white text; DWM title bar is best-effort. |
| Menus, accelerators, dialogs and file operations | Implemented | UTF-8 and optional UTF-8 BOM; atomic save path. Redo unavailable in classic EDIT. |
| Multi-document tabs | Implemented in code | SysTabControl32, one EDIT per DocumentId, native + button, per-document save/close handling. Manual desktop acceptance remains pending. |
| Text encoding and EOL compatibility | Partial | UTF-8 (+ optional BOM) and UTF-16 LE/BE (BOM) supported (Phase 3 B1, ADR-0008; Windows validation pending). EOL preservation per ADR-0007. |
| Daily-use editing features | Not implemented | Find/Replace, Go To Line, date/time, zoom, word wrap and status bar. |
| Configurable appearance and preferences | Not implemented | Current dark palette is fixed. |
| Performance evaluation | Not started | No comparative measurements accepted yet. |

## Architecture decisions

- Use the native Win32 multiline EDIT control as the initial editor; do not build a text engine from scratch.
- Use Rust and the official `windows` crate. No egui, iced, Tauri or other UI framework.
- One native executable; no installer requirement for the current milestone.
- `AppState` owns the logical document collection and active document identity.
- `Document` contains no HWND or other Win32 resource.
- `TabsState` in the UI layer maps DocumentId to EDIT HWND and stores the native tab-control handle. HWND lifetime remains a Win32 UI responsibility.
- Each open document has its own EDIT control so Windows retains its native selection, caret, scroll and undo state while switching tabs.
- File bytes and encoding/EOL metadata remain separate from the EDIT control's in-memory text representation.
- The palette and GDI brush ownership are centralized in `src/theme.rs`.
- Record material architectural changes as ADRs in `docs/decisions/`.

## Development method

Every behavior-sized task follows Red-Green-Refactor:

1. **Red:** write focused tests first and run them. The failure must be caused by the missing behavior/assertion, not by compilation/setup problems.
2. **Green:** implement the minimum behavior and run focused tests plus the relevant full suite.
3. **Refactor:** improve structure without changing behavior; rerun tests and checks.
4. Inspect the complete diff and report exact commands and observed outcomes.

Add tests incrementally, not speculatively for all future functionality. Use automated tests for pure logic and file behavior. Native UI behavior that cannot reasonably be automated must have a manual test procedure and an honest result record. Do not publish deliberately failing Red states.

## Delivery sequence

### Phase 0 — Project and quality foundation

**Status: implemented.**
- [x] Cargo project, library and GUI executable foundation.
- [x] Document and application state models.
- [x] Windows x64 GitHub Actions workflow.
- [x] Repository engineering and documentation conventions.

### Phase 1 — Core single-window editor

**Status: core implementation present; some planned startup integration and compatibility work remains.**
- [x] Native Win32 main window and message loop.
- [x] Native multiline EDIT control and resizing.
- [x] Fixed integrated dark editor palette and DWM dark title-bar request.
- [x] Native File/Edit/Help menus, command routing and accelerators.
- [x] New/Open/Save/Save As for UTF-8 text files.
- [x] Unsaved-change prompts and dynamic window title.
- [ ] Accept a file path at startup.
- [ ] Support file drag-and-drop.
- [ ] Perform physical keyboard/focus and clean-machine compatibility checks.

### Phase 2 — Tabs and document lifecycle

**Status: implemented in code; manual desktop acceptance pending.**

- [x] Native SysTabControl32 tab strip.
- [x] One independent EDIT child control per DocumentId.
- [x] New tab through Ctrl+N and native + button.
- [x] Open a file in a new tab.
- [x] Switch tabs without recreating the EDIT control.
- [x] Preserve per-document native selection, caret, scroll and undo state by retaining controls.
- [x] Close tab through Ctrl+W and menu command.
- [x] Route save and close actions by DocumentId.
- [x] Save / Don't Save / Cancel for modified tab closure.
- [x] Sequential unsaved-document resolution during application close.
- [x] Create a fresh empty tab when the final tab is closed.
- [x] UI-layer HWND mapping and lifecycle handling.
- [x] Automated tests for document identity, tab associations, message routing and selected lifecycle helpers.
- [ ] Execute and record the manual acceptance checklist in `docs/PHASE-2-ACCEPTANCE.md`.
- [ ] Verify repeated tab creation/closure and resource behavior in a real desktop session.

### Phase 3 — Text compatibility and daily-use editing

Implement each item as a separate bounded change. Do not batch the entire phase into one unreviewable patch.

1. [ ] (B1, implemented and automated on Linux; pending Windows validation, see docs/PHASE-3-ACCEPTANCE.md) UTF-8/UTF-8 BOM and UTF-16 LE/BE detection, decoding and serialization. Policy in ADR-0008; no silent lossy conversion.
2. [ ] EOL detection and preservation for CRLF, LF and CR. Define the EDIT control's normalized in-memory representation and test round-trips.
3. [ ] (B6, implemented and automated on Linux for the search rules; pending Windows validation, see docs/PHASE-3-ACCEPTANCE.md) Find and Replace: Edit → Find (Ctrl+F), Find Next (F3), Find Previous (Shift+F3) and Replace (Ctrl+H) with an inline find bar (ADR-0011). Operations target the active document, and Replace All is one undoable EDIT change. Search rules are pure (`find.rs`).
4. [ ] (B2, implemented and automated on Linux where possible; pending Windows validation, see docs/PHASE-3-ACCEPTANCE.md) Go To Line: Edit menu item and Ctrl+G, native modal prompt, caret at the start of the requested line. Decision in ADR-0009.
4b. [ ] (Open Recent, implemented as a separate block; pending Windows validation) File → Open Recent with the last 10 files, persisted in LocalAppData. Decision in ADR-0010.
5. [ ] (B3, implemented and automated on Linux where possible; pending Windows validation, see docs/PHASE-3-ACCEPTANCE.md) F5 inserts the Windows regional short date and time at the caret. Select All already exists and is retained.
6. [ ] (B4, implemented and validated on Windows; see docs/PHASE-3-ACCEPTANCE.md) View → Zoom with Zoom In, Zoom Out and Restore Default Zoom, 50% to 300% in 10-point steps, kept per document through the EDIT control's font.
7. [ ] (B5, implemented and automated on Linux where possible; pending Windows validation, see docs/PHASE-3-ACCEPTANCE.md) Word wrap in View → Word Wrap, off by default and kept per document. The EDIT control is recreated on toggle because its wrap style is fixed at creation; undo history is not kept (documented limitation).
8. [ ] Evaluate a compact status bar for line/column, encoding and EOL. Implement only if it adds clear value without crowding the editing surface.

9. [ ] (Persistent settings, implemented and automated on Linux for the file rules; pending Windows validation, see docs/PHASE-3-ACCEPTANCE.md, ADR-0012) Default Word Wrap and zoom for new documents, saved in LocalAppData through File → Settings....

Technical gate: before adding functionality the EDIT control may not support adequately, document the limitation and compare the smallest native Win32 alternatives. Do not introduce a UI framework or a heavy editor dependency without explicit product approval and a documented ADR.

### Phase 4 — Appearance, preferences and Windows integration

**Visual direction must be approved by the product owner before implementation.** Do not invent a visual redesign.

1. [ ] Define and approve the visual brief: layout, tab strip, menus/toolbars, typography, palette, spacing, iconography and interaction states.
2. [ ] Font selection through the native Choose Font dialog, with safe ownership/lifetime of HFONT and per-document/application behavior defined.
3. [ ] Configurable theme and accent selection. Keep the existing dark palette as the baseline unless the approved brief changes it.
4. [ ] Persist preferences and window geometry under `%APPDATA%\JustNotes\`; define defaults, versioning, malformed-file behavior and atomic writes.
5. [x] Application icon and embedded Windows application manifest (standard-user execution, Common Controls v6, Windows compatibility metadata and Per-Monitor V2 DPI awareness).
6. [x] Per-Monitor V2 process awareness, suggested-window-rectangle handling on `WM_DPICHANGED`, and DPI-scaled core layout metrics. [ ] Manual verification at multiple scale factors and across monitors.
7. [ ] Rounded corners only where supported, with graceful fallback and no custom window-frame rewrite unless approved.
8. [ ] Verify contrast, keyboard focus, high-DPI rendering, native dialogs, menus and fallback behavior.

### Final quality and release readiness

- [ ] Complete Phase 2 manual acceptance.
- [ ] Complete all approved Phase 3 and Phase 4 requirements.
- [ ] Run formatting, Clippy, tests, check and release build on Windows x64.
- [ ] Verify the exact final commit's CI status.
- [ ] Test clean launch and core file flows on a clean Windows environment.
- [ ] Measure executable size, process memory, startup and responsiveness against Windows Notepad under equivalent conditions.
- [ ] Update documentation and produce a release artifact only after evidence is collected.

## CI quality gate

The Windows x64 workflow is expected to run:
- `cargo fmt --all -- --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test --all-targets`
- `cargo check`
- `cargo build --release`

Never infer that CI passed from workflow configuration alone. Check the run associated with the exact commit.

## Performance methodology

Compare release JustNotes and Windows Notepad under the same Windows version and equivalent conditions. Record:
- executable size;
- process memory (including private bytes/private working set where available);
- cold and warm startup observations;
- idle state with one document;
- representative document sizes;
- increasing open-tab counts;
- responsiveness during load, edit, switch and save.

Repeat measurements and publish methodology and raw observations. Treat single-digit-MB memory use as an aspirational target, not a promise.

## Manual test corpus

- Empty document and empty file.
- Accented characters and emoji.
- UTF-8 with and without BOM.
- UTF-16 LE/BE fixtures: now decoded and saved (Phase 3 B1). Former expectations of explicit unsupported-encoding errors are obsolete.
- LF, CRLF and CR fixtures.
- Representative large text file.
- Read-only path, missing path and permission-denied save.
- Multiple modified and unmodified tabs.
- Repeated create/switch/close cycles.
- Window resize, minimize, maximize, restore and close.
- Windows 10/11 and multiple display scaling settings.
