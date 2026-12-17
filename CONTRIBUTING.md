# Contributing to JustNotes

This repository is currently maintained as a personal project. These conventions keep changes small and reviewable.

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

## Change process

1. Read `AGENTS.md` and the relevant project documentation.
2. Inspect Git status and current branch.
3. Keep the task bounded; write a short plan for non-trivial changes.
4. Implement and test the change.
5. Run formatting, checks, and relevant tests.
6. Review the complete diff.
7. Commit with a clear Conventional Commit message.
8. Open a pull request with scope, validation evidence, and known limitations.

## Rust commands

```powershell
cargo fmt --check
cargo check
cargo test
cargo build --release
```

Run commands relevant to the change; do not report commands that were not executed.
