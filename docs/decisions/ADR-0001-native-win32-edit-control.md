# ADR-0001: Use the native Win32 EDIT control

- Status: Accepted for initial implementation
- Date: 2026-12-17

## Context

JustNotes aims to be a small, native Windows text editor. Implementing a complete text editing surface would add substantial complexity: text layout, cursor movement, selection, undo, clipboard, input methods, and painting.

## Decision

Use the Windows multiline `EDIT` control as the text-editing surface, hosted as a child of the main application window. Rust code will orchestrate application state, menus, file operations, search, zoom, and customization.

Use the official Rust `windows` crate for Win32 bindings. Do not introduce a UI framework.

## Consequences

Positive:
- Delegates core editing behavior to Windows.
- Avoids maintaining a custom text editor engine.
- Keeps the application architecture focused on orchestration.

Trade-offs:
- The EDIT control has behavioral and scale limitations that must be tested.
- Some features, including word wrap changes and dark menus, may require non-trivial Win32 handling.
- A future move to RichEdit or another editing component requires a separate evidence-based decision.

## Validation

This decision is validated incrementally through functional tests, Unicode/EOL tests, large-file tests, and memory measurements. It is not a claim that all planned behavior is already supported.
