# ADR-0011: Inline find bar for Find and Replace

- Status: Accepted (option 2, approved by the product owner on 2026-12-19; implemented in block B6)
- Date: 2026-12-19
- Related: ADR-0009 (in-memory dialog template), ADR-0001 (native Win32 EDIT), ADR-0004 (dark theme and GDI resources), ADR-0006 (per-document EDIT controls)

## Context

Find and Replace (block B6) currently uses a modal dialog built from an in-memory template (ADR-0009). The product owner asked for a search experience that looks like the find bar of Windows Notepad: a compact panel at the top of the editor with a search field, Find Next and Find Previous arrows, an options toggle, a close button, and a second row for Replace and Replace All when expanded. The current dialog is a separate window with a standard frame and cannot be placed over the editor the same way.

Requirements carried over from the B6 spec still apply: native Win32 only, EDIT stays the editing surface, the bar does not hold an HWND in `Document` or `AppState`, the search rules stay in `find.rs`, and a search never marks a document modified.

## Options considered

1. **Keep the modal dialog and restyle it.** Change colors and fonts through the template and `WM_CTLCOLORDLG`. Still a separate framed window, so the Notepad look is not reached. Smallest change.
2. **Child window bar inside the main window.** A custom window class with a child EDIT for the query, buttons and an options toggle, placed above the editor area and shown with Ctrl+F or Ctrl+H. It is a child of the main window, so it moves and closes with it. Matches the requested look. Needs more window-procedure code: focus moves between the bar and the document EDIT, Esc closes the bar, Enter runs Find Next, Shift+Enter runs Find Previous, and the bar is laid out again on resize and zoom.
3. **Modeless dialog placed over the editor.** A real dialog that stays open and is positioned over the top of the editor. It keeps dialog keyboard handling (Tab, Enter, Esc) but still has a frame and a title bar, so the look is only partly the same, and it needs `IsDialogMessage` in the message loop.

## Recommendation

Option 2. It is the only option that gives the requested look, and it keeps everything inside the main window. Icons use the Segoe MDL2 Assets glyph font, present on Windows 10 and 11, with plain text labels as the fallback. Colors follow the existing dark theme (ADR-0004).

## Consequences

- A new window class, RegisterClassExW, DestroyWindow and a theme-aware background brush. Brushes and fonts are freed with the window, as in ADR-0004.
- The bar handle is kept in `WindowState` only, never in `Document` or `AppState`. Replace and Find use the same `find.rs` rules, and the bar sends the same actions as the dialog does now.
- The main message loop needs a check so Enter, Shift+Enter and Esc go to the bar while it has focus, and to the EDIT otherwise. This must not break Ctrl+F, F3 or the existing accelerators.
- The modal dialog code in `dialogs.rs` (SearchDialogMode, prompt_search and its template) would be removed once the bar works, so there is one search UI, not two.
- Layout depends on the editor's client area and the tab bar. The bar must not cover text the user is editing when the window is narrow; the design needs to say what happens below a minimum width.
- Testing: the layout and key-routing rules can be made pure and tested on Linux. The window behavior needs manual checks on Windows, added as P3-F-B# entries in `docs/PHASE-3-ACCEPTANCE.md`.
- Estimated size: noticeably larger than the dialog version, roughly one more module and a message-loop change.

## Decision

Option 2, approved. Implementation decisions made while building it:

- The bar takes a strip of the client area between the tab row and the editor (height 42 px, or 78 px with the replace row). It does not paint over the text while idle, so the editor is shorter while the bar is shown. The session search-history dropdown temporarily extends the panel over the editor and clips it with a window region to the bar plus dropdown, raising the panel above document EDIT siblings.
- The bar is a purpose-built `JustNotesFindBar` child panel with its own double-buffered GDI painting (stock `DC_BRUSH`/`DC_PEN`, cached interface font from `WM_SETFONT`), so it adds no GDI objects per paint. It paints the unified surface, bottom separator, field surfaces and subtle borders, linear icons (magnifier, chevrons, close X) and hover/pressed/focus states. The two text fields remain native borderless `EDIT` children with cue banners, subclassed for keys; the non-text controls are lightweight custom hit-tested regions that forward `BN_CLICKED` to the main window so `handle_find_bar_button` is reused unchanged. Focus stays explicit and virtual across custom controls (Tab/Shift+Tab, Space/Enter, Esc) while keyboard focus on the panel keeps accelerators out.
- Field surface uses the raised dark tone (#292C32), borders use #3A3F49 and checked options use the orange accent, keeping the existing dark identity instead of default Win32 push-button/checkbox chrome.
- The search text remembers executed queries for the run of the application only (no settings or disk persistence), newest first, deduplicated, capped at 8 entries, shown through the chevron below the field and navigable with Up/Down/Enter/Esc or the mouse; an empty list shows the localized "No recent searches" message.
- The document EDIT gets `ES_NOHIDESEL`, so the selected match stays highlighted while focus is in the bar.
- While a bar field or the bar panel has focus, accelerators are not translated, so Ctrl+C, Ctrl+V and Ctrl+A act on the field. Enter, Shift+Enter, F3, Shift+F3, Esc, Ctrl+F and Ctrl+H are handled by the field itself.
- Results are shown as a painted status message (`Not found`, replaced count) instead of a message box.
- The modal dialog and its template code were removed, so there is one search interface.
- Control ids 3001 to 3012 are used; recent-file menu ids are 2000 to 2009.
- Icons use cached `Segoe Fluent Icons` glyphs (search, chevrons, close and check) sized with DPI, with the GDI line drawings kept only as a fallback if the icon font cannot be created. This avoids extra font files or graphical frameworks.
