# ADR-0004: Integrated dark theme and GDI resource ownership

- Status: Accepted
- Date: 2026-12-17

## Context

JustNotes adopts a sober, native dark visual identity: charcoal background `#191B20`, soft white text `#ECEEF2`, and an orange accent `#FF7B1D`. The first graphical surface uses a native Win32 main window and multiline `EDIT` control, so the theme must work through supported Win32 coloring mechanisms without replacing the native editor or title bar.

Two constraints shape the implementation:

- GDI brushes must not be created or leaked per paint or inside the window procedure; their ownership and lifetime must be explicit.
- Dark title-bar support through DWM differs across Windows 10 and Windows 11 versions, and the application must keep working when an attribute is unavailable.

## Decision

- Centralize the fixed palette, Win32 `COLORREF` conversion, GDI brush ownership, EDIT coloring, and DWM title-bar request in `src/theme.rs`.
- Use a single solid charcoal brush owned by `ThemeResources` (RAII). It is created in `run()` before window class registration, borrowed as the class background brush and returned from `WM_CTLCOLOREDIT`/`WM_CTLCOLORSTATIC`, and deleted when `ThemeResources` drops after `UnregisterClassW`. The window procedure never creates GDI objects.
- Handle `WM_CTLCOLOREDIT` and `WM_CTLCOLORSTATIC` in the main window procedure: set the EDIT device context's text color to `#ECEEF2`, background color to `#191B20`, and return the owned brush.
- Leave text selection colors, caret rendering, and native scrollbars to Windows. The native EDIT control uses system highlight colors for selection; body text and selection are not orange to preserve legibility. The orange accent is defined centrally and reserved for future interactive accents.
- Request the native dark title bar with `DwmSetWindowAttribute(DWMWA_USE_IMMERSIVE_DARK_MODE)` (attribute 20), falling back to attribute 19 for Windows 10 version 1809. A DWM failure is non-fatal: the application keeps running with the native system title bar, and native minimize, maximize, and close controls remain intact.
- There is one fixed integrated dark theme. Configurable theme selection and a light theme remain future work.

## Consequences

- GDI brush lifetime is deterministic and independent of repaint frequency; repeated resize/repaint smoke checks show a stable GDI object count.
- The document/application models remain Win32-free; visual concerns stay in the UI/theme layer.
- Selection contrast follows the user's Windows highlight colors rather than a JustNotes-specific palette; on the development environment white on `#0078D4` was observed.
- Native scrollbars may remain system-themed and appear light in some Windows configurations; custom scrollbar drawing was rejected as disproportionate and contrary to the native-control approach.
- Dark title-bar availability depends on the Windows version and DWM; it is best-effort and not guaranteed on every supported system. The attribute-19 fallback has not been runtime-verified on Windows 10 1809 in this workspace.
- Future themed controls or menus must use the centralized palette and document any additional GDI resource ownership.
