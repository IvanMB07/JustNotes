# ADR-0003: Win32 EDIT control handle ownership

- Status: Accepted
- Date: 2026-12-17

## Context

The `Document` model initially contained a provisional `edit_handle: Option<isize>` field intended to associate a document with its native EDIT control. This field was untyped, did not establish ownership, and was not connected to a live control.

Before integrating native Win32 controls, an explicit ownership decision is required to avoid:
- Ambiguous lifetime of HWNDs stored in the domain model.
- Double-destruction or leaks of native resources.
- Tight coupling between the pure application model and Win32 implementation details.

## Decision

The Win32 UI layer (`src/window.rs`) owns the main window HWND and the EDIT child control HWND. The `Document` model stores **no** Win32 handle. The UI layer:

1. Creates the main window and the EDIT control during initialization.
2. Stores the EDIT HWND in the main window's `GWLP_USERDATA` slot as a non-owning association.
3. Retrieves the EDIT HWND from `GWLP_USERDATA` inside the window procedure when handling `WM_SIZE`, `WM_SETFOCUS`, and other messages.
4. Destroys the main window (which automatically destroys child controls) during shutdown.
5. Unregisters the window class after the message loop ends.

Any future multi-document mapping (e.g., per-tab EDIT controls) will be managed entirely within the UI layer via a dedicated window/tab management module. The `Document` model remains pure application state.

## Consequences

Positive:
- Clear ownership: the UI layer creates and destroys HWNDs; the domain model is unaffected.
- No unsafe `isize` handle stored in `Document`; no risk of dangling handles or type confusion.
- Easier testing of `Document` and `AppState` without Win32 dependencies.
- Window procedure has direct access to the correct EDIT control for the current window.

Trade-offs:
- The UI layer must maintain the mapping between window/tab identity and EDIT HWND. This is expected to be a small, well-scoped structure (e.g., a `Vec<HWND>` or `HashMap<usize, HWND>` for tab indices).
- The domain model cannot directly manipulate the EDIT control; text operations must go through the UI layer.

## Validation

- The current single-window implementation compiles, passes all tests, and produces a working GUI executable.
- `Document` no longer contains `edit_handle` or its accessors.
- `src/window.rs` demonstrates the GWLP_USERDATA pattern with proper error handling.
- Future PRs that introduce tabs will extend the UI-layer mapping without modifying `Document`.