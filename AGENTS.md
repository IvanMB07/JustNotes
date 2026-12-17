# AGENTS.md — JustNotes

## Project identity

JustNotes is a lightweight, native Windows text editor written in Rust using Win32 APIs. Its product goal is a focused alternative to the classic Notepad experience: familiar text editing and file operations, including tabs, without AI, accounts, cloud services, telemetry, or unrelated features.

## Non-negotiable constraints

- Windows desktop application; target x64 initially.
- Use Rust and the official windows crate for Win32 bindings.
- Do not introduce egui, iced, Tauri, or another UI framework.
- Avoid unnecessary dependencies; justify every new runtime dependency.
- Keep the application as a single native executable unless an approved decision changes this.
- No AI features, accounts, cloud services, or telemetry.
- Prioritize low memory use, small binary size, startup time, and responsiveness; treat numeric targets as hypotheses to measure, not promises.

## Architecture constraints

- Use the native multiline Win32 EDIT control as the initial editing surface.
- Model documents as Vec<Document> plus an active-document identity/index from the first implementation.
- Keep `Document` free of Win32 handles. The Win32 UI layer (`src/window.rs`) creates and destroys native windows/EDIT controls; any document-to-control association belongs in UI-layer state. See ADR-0003.
- Keep the fixed dark palette and GDI resources centralized in `src/theme.rs`; own the background brush with RAII, do not create GDI objects per paint or inside the window procedure, and treat DWM title-bar requests as best-effort. See ADR-0004.
- Commands affecting text or files must operate on the active Document.
- Keep file bytes/encoding/EOL handling separate from the EDIT control's in-memory representation.
- Record material architectural changes as ADRs in docs/decisions/.

## Rust and Win32 safety

- Every unsafe block must have a nearby comment explaining why it is necessary and the safety invariants relied upon.
- Keep unsafe boundaries narrow.
- Do not use unwrap() or expect() on user-controlled input, file operations, Win32 calls, or other recoverable runtime paths.
- Propagate errors or present actionable user-facing errors (for example, MessageBox) where appropriate.
- Use correctly encoded, null-terminated UTF-16 strings for Win32 APIs.
- Respect HWND/HMENU/HINSTANCE ownership, callback signatures, message lifetimes, and Win32 threading rules.
- Never ignore a Win32 failure without an explicit reason.

## Test-driven development (required)

Use the Red-Green-Refactor cycle for each behavior-sized task:

1. **Red:** write the smallest relevant test(s) before implementation; run them and observe the expected failure. Confirm the failure is caused by the missing behavior or assertion, not a broken test, build setup, or unrelated error.
2. **Green:** implement only what is needed to pass those tests; run the focused tests and then the relevant full test suite.
3. **Refactor:** improve structure without changing behavior; rerun tests and checks.
4. Review the diff and report the exact commands and observed outcomes.

Additional rules:
- Do not write a large speculative test suite for the entire application in advance. Add tests incrementally with each bounded behavior.
- Prefer unit tests for pure logic (document state, encoding, EOL conversion, path/title derivation) and integration tests for file behavior.
- Win32 UI behavior that cannot reasonably be exercised in automated tests must have a documented manual test procedure. Do not pretend a unit test validates OS-level behavior.
- The Red phase is a local development step. Do not commit or push a deliberately failing intermediate state; complete Green and Refactor before publishing a change so CI remains meaningful.
- Tests must assert observable behavior, not implementation details without a reason.

## Dependencies and APIs

- Verify exact API signatures and feature gates for the selected windows crate version.
- Prefer official Microsoft documentation and current crate documentation over remembered signatures.
- Do not add a dependency merely to avoid a small, well-understood Win32 helper.
- Update Cargo.lock when dependencies change.

## Engineering workflow

- Work in small, coherent tasks. Do not implement multiple phases in one change.
- Inspect repository state and relevant docs before editing.
- For non-trivial work, write a short implementation plan and identify risks before coding.
- Run relevant checks after each change. At minimum, use cargo fmt --all -- --check, cargo check, and relevant tests when a Rust project exists.
- Run cargo clippy --all-targets -- -D warnings when the project is in a state where it can pass.
- Run cargo build --release before declaring a release build successful.
- Review the complete diff before committing.
- Never claim a command/test passed unless it was actually executed and its result observed.

## Git workflow

- main: stable baseline/releases.
- develop: integration branch.
- Use focused branches such as feature/*, fix/*, refactor/*, docs/*, and test/*, normally based on develop.
- Integrate ordinary work through pull requests to develop; promote stable releases to main.
- Do not force-push, rewrite published history, delete branches, change branch protections, or merge a PR without explicit authorization.
- Preserve pre-existing user changes. Inspect git status and diffs before any destructive or broad operation.
- Use clear Conventional Commit messages where appropriate.

## Documentation

- Keep README concise and user-facing.
- Update docs/PLAN.md when scope or phase status changes.
- Update docs/ARCHITECTURE.md and add an ADR when an architectural decision materially changes.
- Keep docs/REQUIREMENTS.md aligned with approved scope.
- Distinguish planned, implemented, tested, and verified behavior.

## Reporting

At the end of each task, report:
1. Files changed.
2. Decisions and assumptions.
3. Commands/tests actually run and their outcomes, including the observed Red failure and Green pass when applicable.
4. Known limitations or unverified behavior.
5. Git branch/commit/PR status.
6. Exact next local commands when relevant.
