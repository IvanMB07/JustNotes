# Contributing to JustNotes

JustNotes is maintained as a personal project. These conventions keep changes small, testable, and reviewable.

## Branch model

- `main`: stable baseline and releases.
- `develop`: integration branch.
- `feature/<name>`: new functionality.
- `fix/<name>`: bug fixes.
- `refactor/<name>`: internal restructuring.
- `docs/<name>`: documentation-only changes.
- `test/<name>`: test-focused changes.

Create ordinary work branches from `develop`. Open pull requests into `develop`. Promote a tested release from `develop` to `main`.

Do not merge or delete branches without reviewing the diff and validation results.

## Change process — Red, Green, Refactor

For each small behavior-sized task:

1. Read `AGENTS.md` and relevant project documentation.
2. Inspect Git status, current branch, and existing code/tests.
3. State the task boundary and a short implementation plan.
4. **Red:** write focused test(s) before implementation; run them and inspect the failure. It must fail for the intended missing behavior, not due to a broken build or test.
5. **Green:** implement the minimum needed to pass the new tests; run focused tests and the relevant full suite.
6. **Refactor:** improve the code without changing behavior; rerun tests.
7. Run formatting, Clippy, checks, and builds relevant to the task.
8. Review the complete diff and report evidence and limitations.
9. Commit with a clear Conventional Commit message and open a PR into `develop`.

The Red intermediate state is local and must not be committed or pushed. Keep CI green on published commits.

## Testing guidance

- Unit-test pure logic such as document-state transitions, title/path derivation, encoding, and EOL conversion.
- Add integration tests for file behavior and error cases where useful.
- Use documented manual checks for native Win32 UI behavior that cannot reasonably be tested in automation.
- Do not overbuild a speculative test suite for future functionality.
- A passing build is not proof of correct runtime UI behavior.

## Rust commands

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo check
cargo build --release
```

Run relevant commands and report only commands actually executed. CI should validate published changes on Windows x64.
