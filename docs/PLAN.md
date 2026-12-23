# JustNotes — Development Plan

## Product objective

Build a lightweight native Windows plain-text editor with a familiar Notepad workflow: multiple documents, standard file operations, search, navigation and modest preferences.

## Technical constraints

- Rust stable, edition 2021, official Microsoft `windows` crate.
- Windows x64 and native Win32 APIs.
- Native multiline `EDIT` controls as the editing surface.
- No UI framework, web runtime, AI, accounts, cloud services or telemetry.
- One native executable; no installer requirement for the initial release.
- Keep dependencies and background work minimal.
- Measure binary size, memory, startup and responsiveness; do not infer performance from implementation language.

## Status snapshot — 23 December 2026

| Area | Implementation status | Verification status |
|---|---|---|
| Rust/Cargo foundation and Windows CI | Implemented | CI workflow is configured; inspect the run for the exact commit before claiming it passed. |
| Document/application state | Implemented | Unit tests are present; current Windows validation must be tied to the exact commit. |
| Native Win32 window and editor | Implemented | Manual window and editing behavior must be checked on Windows. |
| Tabs and document lifecycle | Implemented | Automated model/UI helper tests exist; desktop acceptance remains a separate evidence item. |
| File operations and encodings | Implemented | UTF-8, UTF-8 BOM, UTF-16 LE/BE; malformed input is rejected. |
| Line-ending handling | Implemented | CRLF, LF, CR and mixed-line-ending policy are covered by automated tests; verify file round-trips on Windows. |
| Editing commands | Implemented | Find/Replace, Go To Line, F5, zoom and Word Wrap are present. |
| Recent files and preferences | Implemented | Recent files, language, and defaults for new-document Word Wrap/zoom are persisted. |
| Visual interface | Implemented in code | Custom top bar, tab/menu painting and themed dialogs exist; visual and interaction acceptance is manual. |
| Font selection | Implemented in code | Native font selection path exists; inspect on Windows for correct rendering and persistence behavior. |
| Icon, manifest and DPI | Implemented | Embedded manifest and DPI handling exist; multi-monitor and scaling acceptance remains manual. |
| Default `.txt` app registration | Implemented in code | Per-user registry writes and AppUserModelID are covered by unit tests; the ignored real-registry test passed on 2026-12-23 with cleanup. Selecting JustNotes in Windows Default Apps remains a manual check. |
| Performance evaluation | Not measured | No comparative performance claims are made. |
| Packaging/release | Not yet published | Release build and clean-machine execution must be verified for the final release commit. |

## Architecture baseline

- `AppState` owns the ordered logical document collection and active document identity.
- `Document` contains text and metadata, not HWNDs.
- The Win32 UI layer owns native windows and EDIT controls.
- `TabsState` maps document identities to their EDIT HWNDs.
- Each open document retains its own EDIT control to preserve native caret, selection, scroll and undo state while switching.
- File bytes and encoding/EOL metadata are kept separate from the EDIT control's in-memory representation.
- Theme resources and GDI brush lifetime are centralized in `src/theme.rs`.
- Material architectural changes are recorded as ADRs.

## Delivery history and current work

### Foundation and core editor
- [x] Cargo project and GUI executable.
- [x] Native Win32 main window and multiline EDIT control.
- [x] Native file dialogs and standard file operations.
- [x] Document/application state model.
- [x] Windows x64 CI workflow and repository engineering documentation.

### Tabs and document lifecycle
- [x] Multi-document model and tab strip.
- [x] Separate EDIT control per document.
- [x] New/open/switch/save/close flows.
- [x] Modified-document confirmation flow.
- [x] Automated tests for document identity, tab associations and lifecycle helpers.
- [ ] Complete/record all applicable scenarios in `docs/PHASE-2-ACCEPTANCE.md` on Windows.

### Text compatibility and daily-use editing
- [x] UTF-8, UTF-8 BOM, UTF-16 LE and UTF-16 BE.
- [x] CRLF, LF, CR detection and save policy, including mixed EOL confirmation.
- [x] Find and Replace, Find Next and Find Previous.
- [x] Go To Line.
- [x] Open Recent.
- [x] Insert date/time with F5.
- [x] Per-document zoom.
- [x] Per-document Word Wrap.
- [x] Persistent defaults for new documents.
- [ ] Complete/record the Windows scenarios in `docs/PHASE-3-ACCEPTANCE.md`.

### Visual interface and Windows integration
- [x] Custom tab strip and menu-area presentation.
- [x] Dark palette and themed application-owned dialogs.
- [x] Font selection and reset path.
- [x] English/Spanish application language.
- [x] Application icon and embedded manifest.
- [x] Per-Monitor V2 DPI awareness and DPI-change handling.
- [x] Per-user `.txt` registration and menu flow for choosing JustNotes as the default app (ADR-0013).
- [ ] Complete visual, accessibility, window-chrome and multi-monitor manual acceptance.
- [ ] Resolve any remaining defects found by manual acceptance before release.

## Quality gates

For Windows x64, run:

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo check
cargo build --release
```

The repository also provides `.\\scripts\\validate.ps1` for the combined local validation sequence.

A configured workflow is not evidence of a successful run. Check GitHub Actions for the exact PR head commit. Do not mark native UI scenarios verified based only on unit tests.

## Release readiness

Before publishing v1.0.0:

1. Finish manual acceptance for tabs, file flows, dialogs, language, Word Wrap, fonts, top-bar controls, minimize/maximize/restore/close and DPI.
2. Run the full Windows validation sequence on the exact candidate commit.
3. Confirm the associated GitHub Actions run is green.
4. Review the complete diff and known limitations.
5. Build the optimized executable from the tagged release commit.
6. Test the executable outside the build workflow and record its size and basic runtime observations.
7. Publish the release notes and attach the executable only after those checks pass.

Performance comparison with Windows Notepad is a follow-up measurement task, not a prerequisite claim for the first release. Record actual data before making quantitative performance claims.
