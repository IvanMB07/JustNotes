# ADR-0014: Native popup menus with native dark-mode request

- Status: Accepted (approved by product owner on 2026-12-24; implemented on `feature/ui-ux-refinement`)
- Date: 2026-12-24
- Related: ADR-0004 (dark theme and GDI resources), ADR-0002 (multi-document state), ADR-0009 (in-memory dialog templates)

## Context

The File, Edit and View menus are native Win32 popup menus (`HMENU` built in `src/menu.rs`, shown with `TrackPopupMenuEx` from the custom-painted `JustNotesMenuBar`). With the app's fixed dark theme, the popup panels rendered with the default light Windows menu surface on Windows 11 build 26300 (system dark mode enabled), clashing with the charcoal chrome. The product owner asked to audit the real appearance before deciding between keeping native menus, enabling native dark menus, or drawing custom GDI menus.

Constraints carried over: native Win32 only, no new dependencies, key mnemonics, accelerators, hover/pressed/disabled/checked states, separators, submenus, focus, per-monitor DPI and accessibility must keep working, and the work must remain separate from the find-bar redesign.

## Options considered

1. **Keep native menus unchanged.** Smallest change, but the light popups break the dark identity. Rejected.
2. **Keep native menus and request the native dark app mode at startup.** Uses the process-wide `uxtheme` entry points before any window or menu exists. Minimal code, keeps native behavior and accessibility. The entry points are undocumented and version-dependent.
3. **Replace the popups with custom GDI menus.** Gives exact palette control, but requires reimplementing keyboard navigation, mnemonics, accelerator display, check/disabled/separator states, submenus, hover and scroll arrows, focus and accessibility for every menu. Rejected as disproportionate.

## Decision

Option 2.

- `src/menu.rs` stays the single source of command identifiers, `HMENU` structure, checks and accelerators; `src/top_bar.rs` keeps the painted menu bar and anchoring; popups remain native.
- `theme::enable_native_dark_controls()` runs once in `window::run()` before the main window or menus exist. It resolves `uxtheme.dll` ordinals 135 (`SetPreferredAppMode`, called with ForceDark = 2) and 136 (`FlushMenuThemes`) at runtime. `uxtheme.dll` is already loaded because the process imports `SetWindowTheme`.
- Missing exports or call failures are ignored and leave the system menu theme, so the menus keep working on systems where the undocumented entry points are unavailable.
- Visual evidence on Windows 11 build 26300: without the call the File popup is white with dark text; with the call the popups use the native dark surface with light text, separators, accelerator column and submenu arrow. The change is not mixed with the find-bar work.

## Consequences

- Native menus keep their standard keyboard/mnemonic behavior, checks, submenus, DPI handling and accessibility without new custom controls or GDI resources.
- Popup styling is Windows-managed dark chrome: its surface tone is close to but not identical to `#191B20`, and hover/selection colors, rounded corners and shadows follow the OS theme instead of `src/theme.rs`. This is accepted for native integration.
- The dark popup depends on undocumented `uxtheme` ordinals and must be re-checked on Windows updates and on Windows 10 if that target is kept. If the entry points disappear, the fallback is light but fully functional menus.
- The Settings dialog checkbox fix is separate: ownerdraw buttons discard `BM_SETCHECK`, so their checked state is now rendered from the dialog's draft values and only `BN_CLICKED` notifications toggle them (see `docs/ARCHITECTURE.md`).
