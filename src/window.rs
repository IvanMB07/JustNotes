//! Native Win32 main window and EDIT editing surface.

use std::ffi::c_void;
use std::mem::size_of;
use std::path::{Path, PathBuf};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, SetLastError, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WIN32_ERROR, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmDefWindowProc, DwmExtendFrameIntoClientArea, DwmGetWindowAttribute,
    DWMWA_CAPTION_BUTTON_BOUNDS,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetDC, GetStockObject, GetTextMetricsW, ReleaseDC, SelectObject,
    DEFAULT_GUI_FONT, HBRUSH, HDC, HGDIOBJ, PAINTSTRUCT, TEXTMETRICW,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Controls::{
    ShowScrollBar, EM_CHARFROMPOS, EM_EMPTYUNDOBUFFER, EM_GETLINECOUNT, EM_GETMODIFY, EM_GETRECT,
    EM_GETSEL, EM_REPLACESEL, EM_SCROLLCARET, EM_SETMODIFY, EM_SETRECT, EM_SETSEL,
};
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetDoubleClickTime, GetFocus, SetFocus, VK_BACK, VK_RETURN,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW,
    GetClassLongPtrW, GetClientRect, GetMessageW, GetSubMenu, GetWindowLongPtrW,
    GetWindowPlacement, IsWindow, IsZoomed, LoadCursorW, MoveWindow, PostMessageW, PostQuitMessage,
    RegisterClassExW, SendMessageW, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow,
    TrackPopupMenuEx, TranslateAcceleratorW, TranslateMessage, UnregisterClassW, BN_CLICKED,
    CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, EN_CHANGE, ES_AUTOHSCROLL, ES_AUTOVSCROLL,
    ES_LEFT, ES_MULTILINE, ES_NOHIDESEL, ES_WANTRETURN, GCLP_HBRBACKGROUND, GWLP_USERDATA,
    GWL_STYLE, HMENU, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, IDC_ARROW, MSG, NCCALCSIZE_PARAMS,
    SB_VERT, SM_CXDOUBLECLK, SM_CXPADDEDBORDER, SM_CXSIZEFRAME, SM_CYDOUBLECLK, SM_CYSIZEFRAME,
    SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE, SW_SHOWMAXIMIZED, SW_SHOWNORMAL, TPM_LEFTALIGN,
    TPM_TOPALIGN, WINDOWPLACEMENT, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CHAR, WM_CLOSE, WM_COMMAND,
    WM_COPY, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_CUT, WM_DESTROY, WM_DPICHANGED, WM_GETFONT,
    WM_GETTEXT, WM_GETTEXTLENGTH, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEWHEEL, WM_NCCALCSIZE, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDOWN,
    WM_NCLBUTTONUP, WM_PAINT, WM_PASTE, WM_SETFOCUS, WM_SETFONT, WM_SETTEXT, WM_SIZE, WM_SYSCHAR,
    WM_SYSCOMMAND, WM_UNDO, WNDCLASSEXW, WNDCLASS_STYLES, WS_CHILD, WS_HSCROLL,
    WS_OVERLAPPEDWINDOW, WS_VISIBLE, WS_VSCROLL,
};

use crate::app::{confirm_modified_document, AppState};
use crate::association;
use crate::clock;
use crate::dialogs;
use crate::document::Document;
use crate::file::{read_text_file, write_text_file};
use crate::find::{self, Direction};
use crate::find_bar::{self, FindBar, SearchFields};
use crate::find_bar_input::{self, BarButton, FieldKey};
use crate::goto;
use crate::icon;
use crate::menu::{self, Accelerators, Command};
use crate::recent::{self, RecentFiles};
use crate::settings::{self, Settings};
use crate::tabs::TabsState;
use crate::theme;
use crate::top_bar;
use crate::ui_font::UiFont;
use crate::win32::to_wide_null;
use crate::wrap;
use crate::zoom::{ZoomLevel, WHEEL_DELTA};
use crate::zoom_fonts::ZoomFonts;

const WINDOW_CLASS_NAME: PCWSTR = w!("JustNotesMainWindow");
const WINDOW_TITLE: PCWSTR = w!("JustNotes");
const WINDOW_WIDTH: i32 = 960;
const WINDOW_HEIGHT: i32 = 680;
const EDIT_CONTROL_ID: usize = 100;
const TAB_CONTROL_ID: usize = 101;
const MENU_BAR_CONTROL_ID: usize = 102;
const STATUS_BAR_LEFT_CONTROL_ID: usize = 103;
const STATUS_BAR_RIGHT_CONTROL_ID: usize = 104;
/// Win32 STATIC style: align the control's text to its right edge.
const SS_RIGHT_STYLE: u32 = 0x0002;
/// Win32 STATIC style: center single-line text vertically in the control.
const SS_CENTERIMAGE_STYLE: u32 = 0x0200;
const STATUS_BAR_HEIGHT: i32 = 26;
/// Horizontal inset of the status bar text from the window edges.
const STATUS_BAR_PAD_X: i32 = 12;
/// `MK_CONTROL` from Winuser.h: bit set in the low word of `WM_MOUSEWHEEL` wParam.
const MK_CONTROL_WPARAM: usize = 0x0008;
/// Subclass identifier for the wheel handler installed on every EDIT control.
const EDIT_SUBCLASS_ID: usize = 1;

const EDIT_STYLE: u32 = WS_CHILD.0
    | WS_VSCROLL.0
    | WS_HSCROLL.0
    | ES_LEFT as u32
    | ES_MULTILINE as u32
    | ES_AUTOVSCROLL as u32
    | ES_AUTOHSCROLL as u32
    | ES_NOHIDESEL as u32
    | ES_WANTRETURN as u32;

/// Consecutive left-button clicks on one EDIT control, using the system double-click limit.
#[derive(Debug, Clone, Copy, Default)]
struct ClickSequence {
    edit: usize,
    count: u32,
    time: u32,
    x: i32,
    y: i32,
}

impl ClickSequence {
    fn record(
        &mut self,
        edit: usize,
        (x, y): (i32, i32),
        now: u32,
        double_click_ms: u32,
        (width, height): (i32, i32),
    ) -> u32 {
        let same_target = self.edit == edit;
        let in_time = self.count > 0 && now.wrapping_sub(self.time) <= double_click_ms;
        let in_place = (x - self.x).abs() <= width && (y - self.y).abs() <= height;
        self.count = if same_target && in_time && in_place {
            self.count.saturating_add(1)
        } else {
            1
        };
        self.edit = edit;
        self.time = now;
        self.x = x;
        self.y = y;
        self.count
    }
}

struct WindowState {
    app: AppState,
    tabs: TabsState,
    menu_bar_hwnd: HWND,
    menu_bar: HMENU,
    status_bar_left_hwnd: HWND,
    status_bar_right_hwnd: HWND,
    suppress_change: bool,
    click_sequence: ClickSequence,
    /// Open Recent history. Kept separate from documents (Phase 3, Open Recent).
    recent: RecentFiles,
    /// Where the history is saved; `None` when LOCALAPPDATA is unavailable.
    recent_path: Option<std::path::PathBuf>,
    /// Where the defaults for new documents are saved; `None` when LOCALAPPDATA is unavailable.
    settings_path: Option<std::path::PathBuf>,
    /// Defaults applied to documents created while the application runs.
    settings: Settings,
    /// Zoom fonts shared by every document's EDIT control (Phase 3, B4).
    zoom_fonts: ZoomFonts,
    /// Partial wheel rotation carried to the next Ctrl+wheel message.
    wheel_remainder: i32,
    /// The find bar (ADR-0011). Its fields keep the last search for the whole run, across tabs.
    find_bar: FindBar,
    /// Segoe UI for the status bar and find bar, which Windows would otherwise draw in its
    /// default dialog font.
    ui_font: UiFont,
}

impl Drop for WindowState {
    fn drop(&mut self) {
        if !self.menu_bar.0.is_null() {
            // SAFETY: `menu_bar` is owned by `WindowState` (not attached via `SetMenu`) and
            // is destroyed exactly once when the main window is destroyed.
            let _ = unsafe { DestroyMenu(self.menu_bar) };
        }
    }
}

/// Run the native JustNotes application until the main window closes.
pub fn run(initial_file: Option<PathBuf>) -> Result<(), String> {
    if let Err(error) = association::set_app_user_model_id() {
        crate::trace::log(|| format!("AppUserModelID not set: {error}"));
    }
    // Request dark native menus before any window or menu exists.
    theme::enable_native_dark_controls();
    // SAFETY: A null module name requests the handle of the current executable module; the
    // returned HMODULE remains valid for the process lifetime and is not owned by the caller.
    let hinstance: HINSTANCE = unsafe { GetModuleHandleW(None) }
        .map_err(|error| format!("failed to get module handle: {error}"))?
        .into();

    // SAFETY: IDC_ARROW is a shared system cursor identifier; LoadCursorW returns a borrowed
    // cursor handle that must not be destroyed.
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }
        .map_err(|error| format!("failed to load arrow cursor: {error}"))?;

    // The icon is embedded in the executable and remains alive while the window class uses it.
    let application_icon = icon::create()?;

    // Kept alive until after UnregisterClassW below; ThemeResources::drop deletes the brush.
    let theme = theme::ThemeResources::new()?;

    let window_class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        // CS_DBLCLKS lets the non-client caption receive double clicks (maximize/restore).
        style: WNDCLASS_STYLES(CS_DBLCLKS.0 | CS_HREDRAW.0 | CS_VREDRAW.0),
        lpfnWndProc: Some(window_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: application_icon,
        hCursor: cursor,
        hbrBackground: theme.background_brush(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: WINDOW_CLASS_NAME,
        hIconSm: application_icon,
    };

    // SAFETY: `window_class` is fully initialized and remains alive for the call; its WNDPROC,
    // class name, and cursor references are valid. Registration is undone below.
    let atom = unsafe { RegisterClassExW(&window_class) };
    if atom == 0 {
        // Called immediately after RegisterClassExW returned zero.
        let error = windows::core::Error::from_win32();
        icon::destroy(application_icon);
        return Err(format!("failed to register window class: {error}"));
    }

    if let Err(error) = top_bar::register_classes(hinstance) {
        let _ = unsafe { UnregisterClassW(WINDOW_CLASS_NAME, hinstance) };
        icon::destroy(application_icon);
        return Err(error);
    }
    if let Err(error) = find_bar::register_class(hinstance) {
        top_bar::unregister_classes(hinstance);
        let _ = unsafe { UnregisterClassW(WINDOW_CLASS_NAME, hinstance) };
        icon::destroy(application_icon);
        return Err(error);
    }

    let result = create_and_run_window(hinstance, initial_file);

    top_bar::unregister_classes(hinstance);
    find_bar::unregister_class(hinstance);

    // SAFETY: The class was registered above; the message loop has finished, so no windows of
    // this class remain and the class can be safely unregistered.
    let unregister_result = unsafe { UnregisterClassW(WINDOW_CLASS_NAME, hinstance) }
        .map_err(|error| format!("failed to unregister window class: {error}"));
    icon::destroy(application_icon);

    match (result, unregister_result) {
        (Err(error), Err(cleanup_error)) => Err(format!("{error}; additionally {cleanup_error}")),
        (Err(error), Ok(())) => Err(error),
        (Ok(()), Err(error)) => Err(error),
        (Ok(()), Ok(())) => Ok(()),
    }
}

/// Show a fatal startup error after the message loop can no longer run.
pub fn show_error_dialog(message: &str) {
    dialogs::show_error(HWND::default(), message);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WordDeleteDirection {
    Previous,
    Next,
}

/// Return the UTF-16 code-unit range removed by Ctrl+Backspace or Ctrl+Delete.
fn word_delete_range(
    units: &[u16],
    start: usize,
    end: usize,
    direction: WordDeleteDirection,
) -> Option<(usize, usize)> {
    let text_len = units.len();
    let start = start.min(text_len);
    let end = end.min(text_len);
    let (selection_start, selection_end) = if start <= end {
        (start, end)
    } else {
        (end, start)
    };
    if selection_start != selection_end {
        return Some((selection_start, selection_end));
    }

    let caret = selection_start;
    let mut range_start = caret;
    let mut range_end = caret;
    match direction {
        WordDeleteDirection::Previous => {
            while range_start > 0 && is_whitespace_unit(units[range_start - 1]) {
                range_start -= 1;
            }
            while range_start > 0 && !is_whitespace_unit(units[range_start - 1]) {
                range_start -= 1;
            }
        }
        WordDeleteDirection::Next => {
            while range_end < text_len && is_whitespace_unit(units[range_end]) {
                range_end += 1;
            }
            while range_end < text_len && !is_whitespace_unit(units[range_end]) {
                range_end += 1;
            }
        }
    }

    (range_start != range_end).then_some((range_start, range_end))
}

fn is_whitespace_unit(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(char::is_whitespace)
}

fn create_and_run_window(
    hinstance: HINSTANCE,
    initial_file: Option<PathBuf>,
) -> Result<(), String> {
    let hwnd = create_main_window(hinstance)?;
    let result = setup_and_run_window(hwnd, hinstance, initial_file.as_deref());

    match result {
        Ok(()) => Ok(()),
        Err(error) => match destroy_window(hwnd) {
            Ok(()) => Err(error),
            Err(cleanup_error) => Err(format!("{error}; additionally {cleanup_error}")),
        },
    }
}

fn setup_and_run_window(
    hwnd: HWND,
    hinstance: HINSTANCE,
    initial_file: Option<&Path>,
) -> Result<(), String> {
    let accelerators = Accelerators::create()?;
    setup_window(hwnd, hinstance, initial_file)?;
    run_message_loop(hwnd, &accelerators)
}

fn create_main_window(hinstance: HINSTANCE) -> Result<HWND, String> {
    // SAFETY: Class name and title are static null-terminated UTF-16 literals; the module
    // instance is valid for the process lifetime; parent and menu handles are intentionally
    // null for a top-level window. CreateWindowExW returns a new top-level HWND on success.
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            WINDOW_CLASS_NAME,
            WINDOW_TITLE,
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            WINDOW_WIDTH,
            WINDOW_HEIGHT,
            HWND::default(),
            HMENU::default(),
            hinstance,
            None,
        )
    }
    .map_err(|error| format!("failed to create main window: {error}"))?;
    Ok(hwnd)
}

fn save_window_placement(hwnd: HWND) {
    let Some((path, mut settings)) = with_state(hwnd, |state| {
        Some((state.settings_path.clone()?, state.settings))
    })
    .flatten() else {
        return;
    };
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..WINDOWPLACEMENT::default()
    };
    // SAFETY: `hwnd` is the live top-level window and `placement` is writable. Windows fills
    // the normal (unmaximized) rectangle even while the window is currently maximized.
    if unsafe { GetWindowPlacement(hwnd, &mut placement) }.is_err() {
        return;
    }
    let rect = placement.rcNormalPosition;
    let width = rect.right.saturating_sub(rect.left);
    let height = rect.bottom.saturating_sub(rect.top);
    if width < 320 || height < 240 {
        return;
    }
    settings.window_left = Some(rect.left);
    settings.window_top = Some(rect.top);
    settings.window_width = width;
    settings.window_height = height;
    settings.window_maximized = placement.showCmd == SW_SHOWMAXIMIZED.0 as u32;
    if let Err(error) = settings::save(&path, &settings) {
        crate::trace::log(|| format!("failed to save window placement: {error}"));
    }
}

fn apply_saved_window_placement(hwnd: HWND, settings: &Settings) {
    let (Some(left), Some(top)) = (settings.window_left, settings.window_top) else {
        return;
    };
    // SAFETY: `hwnd` is the live top-level window; the saved dimensions were validated before
    // use and SetWindowPos only changes this window's placement.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            HWND::default(),
            left,
            top,
            settings.window_width,
            settings.window_height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
    if settings.window_maximized {
        // SAFETY: `hwnd` is the live top-level window and the show command is a system command.
        let _ = unsafe { ShowWindow(hwnd, windows::Win32::UI::WindowsAndMessaging::SW_MAXIMIZE) };
    }
}

fn setup_window(
    hwnd: HWND,
    hinstance: HINSTANCE,
    initial_file: Option<&Path>,
) -> Result<(), String> {
    let tab_hwnd = top_bar::create_tab_bar(hwnd, hinstance, TAB_CONTROL_ID)?;
    let menu_bar_hwnd = top_bar::create_menu_bar(hwnd, hinstance, MENU_BAR_CONTROL_ID)?;
    let settings_path = settings::default_store_path();
    let settings = settings_path
        .as_deref()
        .map(settings::load)
        .unwrap_or_default();
    crate::trace::log(|| {
        format!(
            "settings loaded language={} word_wrap={} zoom={}",
            settings.language.code(),
            settings.default_word_wrap,
            settings.default_zoom.percent()
        )
    });
    let edit_hwnd = create_edit_control(hwnd, hinstance, settings.default_word_wrap)?;
    let (status_bar_left_hwnd, status_bar_right_hwnd) = create_status_bar(hwnd, hinstance)?;
    let find_bar = find_bar::create(hwnd, hinstance, settings.language)?;
    let menu_bar = menu::create_menu_bar()?;
    if let Err(error) = menu::apply_language(menu_bar, settings.language) {
        // SAFETY: `menu_bar` is not yet stored in `WindowState`, so destroy it on error.
        let _ = unsafe { DestroyMenu(menu_bar) };
        return Err(error);
    }
    sync_menu_bar_labels(menu_bar_hwnd, settings.language);

    // When Windows launches JustNotes for a file, load it as the initial document instead of
    // creating an empty Untitled tab and opening the file in a second tab.
    let mut initial_document = match initial_file {
        Some(path) => match read_text_file(path) {
            Ok(loaded) => {
                Document::from_loaded(path.to_path_buf(), loaded.content, loaded.encoding)
            }
            Err(error) => {
                dialogs::show_error(hwnd, &error.to_string());
                Document::new()
            }
        },
        None => Document::new(),
    };
    settings.apply_to_new_document(&mut initial_document);
    let initial_text = initial_document.text_for_edit();
    let initial_path = initial_document.path().cloned();

    let mut app = AppState::new();
    let doc_id = app
        .try_add_document(initial_document)
        .ok_or_else(|| "document ID space is exhausted".to_string())?;
    let mut tabs = TabsState::new();
    tabs.set_tab_hwnd(tab_hwnd)
        .map_err(|error| format!("failed to register tab control: {error}"))?;
    tabs.add_tab(doc_id, edit_hwnd)
        .map_err(|error| format!("failed to register initial EDIT control: {error}"))?;
    let recent_path = recent::default_store_path();
    let recent = recent_path.as_deref().map(recent::load).unwrap_or_default();
    set_window_state(
        hwnd,
        Box::new(WindowState {
            app,
            tabs,
            menu_bar_hwnd,
            menu_bar,
            status_bar_left_hwnd,
            status_bar_right_hwnd,
            suppress_change: false,
            click_sequence: ClickSequence::default(),
            recent,
            recent_path,
            settings_path,
            settings,
            zoom_fonts: ZoomFonts::new(),
            wheel_remainder: 0,
            find_bar,
            ui_font: UiFont::new(),
        }),
    )?;
    sync_recent_menu(hwnd);

    refresh_tab_items(hwnd);
    load_edit_text(hwnd, &initial_text)?;
    activate_document(hwnd, Some(doc_id), doc_id)?;
    if let Some(path) = initial_path.as_deref() {
        record_recent(hwnd, path);
    }
    apply_window_title(hwnd)?;
    resize_controls_to_client(hwnd)?;
    extend_caption_frame(hwnd);
    let saved_settings = with_state(hwnd, |state| state.settings).unwrap_or_default();
    apply_saved_window_placement(hwnd, &saved_settings);

    // The dark title bar is best effort: unsupported Windows versions keep the native title bar.
    let _ = theme::apply_dark_title_bar(hwnd);

    // SAFETY: `hwnd` is the live main window. ShowWindow returns the previous visibility
    // state, not success/failure, so the result is intentionally not treated as an error.
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNORMAL) };
    Ok(())
}

fn sync_menu_bar_labels(menu_bar_hwnd: HWND, language: settings::Language) {
    top_bar::set_menu_labels(
        menu_bar_hwnd,
        [
            crate::i18n::text(language, crate::i18n::Text::MenuFile),
            crate::i18n::text(language, crate::i18n::Text::MenuEdit),
            crate::i18n::text(language, crate::i18n::Text::MenuView),
        ],
    );
}

fn create_edit_control(
    parent: HWND,
    hinstance: HINSTANCE,
    word_wrap: bool,
) -> Result<HWND, String> {
    // SAFETY: `parent` is the live main window; "EDIT" and the empty title are static
    // null-terminated UTF-16 literals; the module instance is valid; the child control ID is
    // passed as the menu handle; no creation data is needed.
    let edit = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            w!(""),
            WINDOW_STYLE(wrap::edit_style(EDIT_STYLE, word_wrap)),
            0,
            0,
            0,
            0,
            parent,
            HMENU(std::ptr::without_provenance_mut(EDIT_CONTROL_ID)),
            hinstance,
            None,
        )
    }
    .map_err(|error| format!("failed to create EDIT control: {error}"))?;
    // Native dark scrollbars and edit chrome for the control itself.
    theme::apply_dark_control(edit);
    set_editor_margins(parent, edit);
    // SAFETY: `edit` is a live child on this UI thread, `edit_subclass_proc` has the
    // SUBCLASSPROC signature, and the reference data is only read while the control lives.
    if !unsafe {
        SetWindowSubclass(
            edit,
            Some(edit_subclass_proc),
            EDIT_SUBCLASS_ID,
            parent.0 as usize,
        )
    }
    .as_bool()
    {
        // SAFETY: `edit` was just created and is not registered anywhere; roll it back.
        let _ = unsafe { DestroyWindow(edit) };
        return Err("failed to install mouse wheel handler on EDIT control".to_string());
    }
    Ok(edit)
}

/// Logical horizontal padding between the window edge and the text, at 96 DPI.
const EDITOR_SIDE_MARGIN: i32 = 14;
/// Logical top and bottom text inset inside the EDIT control, at 96 DPI.
const EDITOR_VERTICAL_MARGIN: i32 = 10;

/// Text formatting rectangle for an editor of `width` x `height` pixels, inset for `dpi`.
fn editor_text_rect(width: i32, height: i32, dpi: u32) -> RECT {
    let width = width.max(0);
    let height = height.max(0);
    let horizontal = scale_for_dpi(EDITOR_SIDE_MARGIN, dpi).min(width / 2);
    let vertical = scale_for_dpi(EDITOR_VERTICAL_MARGIN, dpi).min(height / 2);
    RECT {
        left: horizontal,
        top: vertical,
        right: width - horizontal,
        bottom: height - vertical,
    }
}

/// Give the text an inset on all four sides instead of touching the control edges.
fn set_editor_margins(parent: HWND, edit: HWND) {
    let mut client = RECT::default();
    // SAFETY: `edit` is a live EDIT control and `client` is a writable RECT for this call.
    if unsafe { GetClientRect(edit, &mut client) }.is_err() {
        return;
    }
    // SAFETY: `parent` is the live main window with the DPI context used by the editor.
    let dpi = unsafe { GetDpiForWindow(parent) };
    let mut rect = editor_text_rect(client.right - client.left, client.bottom - client.top, dpi);
    rect.left += client.left;
    rect.top += client.top;
    rect.right += client.left;
    rect.bottom += client.top;
    // SAFETY: `edit` is a live multiline EDIT control and `rect` is a readable RECT living for
    // the synchronous EM_SETRECT call, which only reads it while redrawing the text.
    let _ = unsafe {
        SendMessageW(
            edit,
            EM_SETRECT,
            WPARAM(0),
            LPARAM(&rect as *const RECT as isize),
        )
    };
}

/// Logical line containing `char_index`: from line start through its terminator, never into the
/// next line. CRLF counts as one terminator; a final line without a break ends at the text end.
fn logical_line_range(text: &[u16], char_index: usize) -> (usize, usize) {
    let len = text.len();
    let mut anchor = char_index.min(len);
    // A click on the LF half of CRLF belongs to the line that CRLF terminates.
    if anchor > 0
        && anchor < len
        && text[anchor] == b'\n' as u16
        && text[anchor - 1] == b'\r' as u16
    {
        anchor -= 1;
    }
    let mut start = anchor;
    while start > 0 && text[start - 1] != b'\n' as u16 && text[start - 1] != b'\r' as u16 {
        start -= 1;
    }
    let mut content_end = start;
    while content_end < len
        && text[content_end] != b'\n' as u16
        && text[content_end] != b'\r' as u16
    {
        content_end += 1;
    }
    let end = if content_end >= len {
        len
    } else if text[content_end] == b'\r' as u16
        && content_end + 1 < len
        && text[content_end + 1] == b'\n' as u16
    {
        content_end + 2
    } else {
        content_end + 1
    };
    (start, end)
}

/// Unpack client coordinates from the mouse message `lParam`.
fn mouse_client_point(lparam: LPARAM) -> (i32, i32) {
    let raw = lparam.0 as u32;
    (
        (raw & 0xFFFF) as u16 as i16 as i32,
        (raw >> 16) as u16 as i16 as i32,
    )
}

/// Count a press on `edit` and report whether it completes a triple click.
fn is_triple_click(main_hwnd: HWND, edit: HWND, lparam: LPARAM) -> bool {
    let (x, y) = mouse_client_point(lparam);
    // SAFETY: `edit` is live and GetSystemMetricsForDpi/GetDoubleClickTime/GetTickCount take no
    // pointers; the metric names are system constants.
    let (width, height, now, double_click_ms) = unsafe {
        let dpi = GetDpiForWindow(edit);
        (
            GetSystemMetricsForDpi(SM_CXDOUBLECLK, dpi),
            GetSystemMetricsForDpi(SM_CYDOUBLECLK, dpi),
            GetTickCount(),
            GetDoubleClickTime(),
        )
    };
    with_state(main_hwnd, |state| {
        state.click_sequence.record(
            edit.0 as usize,
            (x, y),
            now,
            double_click_ms,
            (width, height),
        )
    })
    .unwrap_or(0)
        >= 3
}

/// Replace the editor selection with the logical line under the click position.
fn select_clicked_line(edit: HWND, lparam: LPARAM) {
    // SAFETY: `edit` is live; EM_CHARFROMPOS takes packed client x/y in lParam and no pointers.
    let encoded = unsafe { SendMessageW(edit, EM_CHARFROMPOS, WPARAM(0), lparam) };
    let char_index = (encoded.0 as usize) & 0xFFFF;
    let Ok(text) = edit_text_units(edit) else {
        return;
    };
    let (start, end) = logical_line_range(&text, char_index);
    // SAFETY: `edit` is live and EM_SETSEL takes integer character indices synchronously.
    let _ = unsafe { SendMessageW(edit, EM_SETSEL, WPARAM(start), LPARAM(end as isize)) };
}

/// Re-apply the DPI-scaled text insets to every open editor.
fn refresh_editor_margins(hwnd: HWND) {
    let edits = with_state(hwnd, |state| {
        state
            .app
            .documents()
            .iter()
            .filter_map(|document| document.id().and_then(|id| state.tabs.get_edit_hwnd(id)))
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    for edit in edits {
        set_editor_margins(hwnd, edit);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ListMarker {
    Bullet,
    Number { value: u64, length: usize },
}

fn line_start(text: &[u16], caret: usize) -> usize {
    let mut start = caret.min(text.len());
    while start > 0 && text[start - 1] != b'\r' as u16 && text[start - 1] != b'\n' as u16 {
        start -= 1;
    }
    start
}

fn line_end(text: &[u16], start: usize) -> usize {
    let mut end = start;
    while end < text.len() && text[end] != b'\r' as u16 && text[end] != b'\n' as u16 {
        end += 1;
    }
    end
}

fn list_marker(text: &[u16], start: usize, end: usize) -> Option<ListMarker> {
    if end >= start + 2 && text[start] == b'-' as u16 && text[start + 1] == b' ' as u16 {
        return Some(ListMarker::Bullet);
    }
    let mut index = start;
    while index < end && (b'0' as u16..=b'9' as u16).contains(&text[index]) {
        index += 1;
    }
    if index > start
        && index + 1 < end
        && text[index] == b'.' as u16
        && text[index + 1] == b' ' as u16
    {
        let digits = String::from_utf16_lossy(&text[start..index]);
        let value = digits.parse().ok()?;
        return Some(ListMarker::Number {
            value,
            length: index - start + 2,
        });
    }
    None
}

fn list_key_replacement(text: &[u16], caret: usize, key: u32) -> Option<(usize, usize, String)> {
    let start = line_start(text, caret);
    let end = line_end(text, start);
    let marker = list_marker(text, start, end)?;
    let marker_end = match marker {
        ListMarker::Bullet => start + 2,
        ListMarker::Number { length, .. } => start + length,
    };
    if key == VK_BACK.0 as u32 && caret == marker_end {
        return Some((start, marker_end, String::new()));
    }
    if key != VK_RETURN.0 as u32 || caret != end {
        return None;
    }
    if end == marker_end {
        return Some((start, marker_end, String::new()));
    }
    let continuation = match marker {
        ListMarker::Bullet => "- ".to_string(),
        ListMarker::Number { value, .. } => format!("{}. ", value.checked_add(1)?),
    };
    Some((caret, caret, format!("\r\n{continuation}")))
}

fn handle_list_key(_main_hwnd: HWND, edit: HWND, key: u32) -> bool {
    let (start, end) = edit_selection(edit);
    if start != end {
        return false;
    }
    let Ok(text) = edit_text_units(edit) else {
        return false;
    };
    let Some((replace_start, replace_end, replacement)) =
        list_key_replacement(&text, start as usize, key)
    else {
        return false;
    };
    let replacement = crate::win32::to_wide_null(&replacement);
    let caret = replace_start + replacement.len().saturating_sub(1);
    // SAFETY: `edit` is live; EM_SETSEL selects the calculated UTF-16 range and EM_REPLACESEL
    // synchronously replaces it while recording one native undoable edit.
    unsafe {
        SendMessageW(
            edit,
            EM_SETSEL,
            WPARAM(replace_start),
            LPARAM(replace_end as isize),
        );
        SendMessageW(
            edit,
            EM_REPLACESEL,
            WPARAM(1),
            LPARAM(replacement.as_ptr() as isize),
        );
        SendMessageW(edit, EM_SETSEL, WPARAM(caret), LPARAM(caret as isize));
        SendMessageW(edit, EM_SETMODIFY, WPARAM(1), LPARAM(0));
    }
    true
}

unsafe extern "system" fn edit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    uid: usize,
    refdata: usize,
) -> LRESULT {
    let mut main_hwnd = None;
    let mut select_line = false;
    if uid == EDIT_SUBCLASS_ID && refdata != 0 {
        let state_hwnd = HWND(refdata as *mut c_void);
        main_hwnd = Some(state_hwnd);
        if msg == WM_CHAR
            && (wparam.0 == VK_RETURN.0 as usize || wparam.0 == VK_BACK.0 as usize)
            && handle_list_key(state_hwnd, hwnd, wparam.0 as u32)
        {
            refresh_status_bar(state_hwnd);
            return LRESULT(0);
        }
        if msg == WM_MOUSEWHEEL {
            if let Some(delta) = ctrl_wheel_delta(wparam) {
                apply_wheel_zoom(state_hwnd, delta);
                return LRESULT(0);
            }
            reset_wheel_remainder(state_hwnd);
        }
        if matches!(msg, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK) {
            select_line = is_triple_click(state_hwnd, hwnd, lparam);
        }
    }
    // SAFETY: `hwnd` is the live EDIT control Windows passed to this subclass; comctl32 owns
    // the chain and DefSubclassProc forwards the unchanged parameters to the next procedure.
    let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    if select_line {
        select_clicked_line(hwnd, lparam);
    }
    if matches!(msg, WM_KEYDOWN | WM_KEYUP | WM_LBUTTONUP | WM_SETFOCUS) {
        if let Some(state_hwnd) = main_hwnd {
            refresh_status_bar(state_hwnd);
        }
    }
    result
}

fn create_status_bar(parent: HWND, hinstance: HINSTANCE) -> Result<(HWND, HWND), String> {
    let create = |control_id: usize, style: u32| {
        // SAFETY: parent is the live main window; STATIC is a standard Win32 class and each
        // child identifier is unique. The controls are updated on the UI thread.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!(""),
                WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | style),
                0,
                0,
                0,
                STATUS_BAR_HEIGHT,
                parent,
                HMENU(std::ptr::without_provenance_mut(control_id)),
                hinstance,
                None,
            )
        }
    };
    let left = create(STATUS_BAR_LEFT_CONTROL_ID, SS_CENTERIMAGE_STYLE)
        .map_err(|error| format!("failed to create left status control: {error}"))?;
    let right = match create(
        STATUS_BAR_RIGHT_CONTROL_ID,
        SS_RIGHT_STYLE | SS_CENTERIMAGE_STYLE,
    ) {
        Ok(hwnd) => hwnd,
        Err(error) => {
            // SAFETY: left was created above and has not been published in window state.
            let _ = unsafe { DestroyWindow(left) };
            return Err(format!("failed to create right status control: {error}"));
        }
    };
    theme::apply_dark_control(left);
    theme::apply_dark_control(right);
    Ok((left, right))
}

fn set_window_state(hwnd: HWND, state: Box<WindowState>) -> Result<(), String> {
    let raw = Box::into_raw(state);
    // SAFETY: `hwnd` is a live window on this thread; GWLP_USERDATA stores the Box pointer as a
    // non-owning value until WM_NCDESTROY takes it back. SetLastError(0) distinguishes a zero
    // previous value from a failure reported by SetWindowLongPtrW.
    unsafe {
        SetLastError(WIN32_ERROR(0));
        let _previous = SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize);
        let last_error = GetLastError();
        if last_error.0 != 0 {
            // SAFETY: The pointer was created by Box::into_raw above and was not stored.
            drop(Box::from_raw(raw));
            return Err(format!(
                "failed to store window state (Win32 error {})",
                last_error.0
            ));
        }
    }
    Ok(())
}

/// Run a short state operation. Callers must not show modal dialogs or send messages that can
/// reenter the window procedure from inside `action`, because Win32 can dispatch those reentrant
/// messages while the mutable reference is alive.
fn with_state<R>(hwnd: HWND, action: impl FnOnce(&mut WindowState) -> R) -> Option<R> {
    // SAFETY: `hwnd` is the live main window; GWLP_USERDATA holds either zero or the Box pointer
    // installed by set_window_state. The pointer is valid on this UI thread until WM_NCDESTROY.
    let raw = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
    if raw == 0 {
        return None;
    }
    // SAFETY: As above, the stored pointer is a live Box<WindowState> for this window; the
    // non-reentrant caller contract above keeps this reference unique for the duration.
    let state = unsafe { &mut *(raw as *mut WindowState) };
    Some(action(state))
}

fn edit_handle(hwnd: HWND) -> Option<HWND> {
    with_state(hwnd, |state| {
        state
            .app
            .active_id()
            .and_then(|doc_id| state.tabs.get_edit_hwnd(doc_id))
    })
    .flatten()
}

/// Top of the editor in client pixels: below the tab row and, while shown, the find bar.
fn scale_for_dpi(value: i32, dpi: u32) -> i32 {
    let dpi = dpi.max(96);
    ((i64::from(value) * i64::from(dpi) + 48) / 96) as i32
}

fn dpi_scale(hwnd: HWND, value: i32) -> i32 {
    // GetDpiForWindow returns 96 for a window without a DPI context.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    scale_for_dpi(value, dpi)
}

/// Width in client pixels occupied by the native caption buttons at the top right.
fn caption_buttons_width(hwnd: HWND) -> i32 {
    let mut bounds = RECT::default();
    // SAFETY: `hwnd` is a live window and `bounds` is a writable RECT whose size is supplied.
    let measured = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_BUTTON_BOUNDS,
            &mut bounds as *mut RECT as *mut c_void,
            size_of::<RECT>() as u32,
        )
    }
    .is_ok()
        && bounds.right > bounds.left;
    if measured {
        bounds.right - bounds.left
    } else {
        dpi_scale(hwnd, 138)
    }
}

fn maximized_caption_hit(
    point_x: i32,
    point_y: i32,
    window: &RECT,
    buttons_width: i32,
    button_height: i32,
) -> Option<LRESULT> {
    if point_y < window.top
        || point_y >= window.top + button_height
        || point_x < window.right - buttons_width
    {
        return None;
    }
    let button_width = (buttons_width / 3).max(1);
    let index = ((point_x - (window.right - buttons_width)) / button_width).min(2);
    Some(LRESULT(match index {
        0 => HTMINBUTTON as isize,
        1 => HTMAXBUTTON as isize,
        _ => HTCLOSE as isize,
    }))
}

/// Extend the DWM frame over the tab-bar height so the native caption buttons are rendered
/// above the top-right of the client area instead of in a separate title-bar strip.
fn extend_caption_frame(hwnd: HWND) {
    let margins = windows::Win32::UI::Controls::MARGINS {
        cxLeftWidth: 0,
        cxRightWidth: 0,
        cyTopHeight: dpi_scale(hwnd, top_bar::TAB_BAR_HEIGHT),
        cyBottomHeight: 0,
    };
    // SAFETY: `hwnd` is the live main window and `margins` is a valid pointer for this call.
    let _ = unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) };
}

/// Show the vertical scrollbar only while the EDIT has content beyond its visible page.
fn update_edit_scrollbar(edit: HWND) {
    // EM_GETLINECOUNT reflects wrapped lines even while WS_VSCROLL is hidden; hiding through
    // ShowScrollBar clears the style bit, so GetScrollInfo can no longer report the range.
    // SAFETY: `edit` is a live EDIT control and the message takes no pointers.
    let line_count = unsafe { SendMessageW(edit, EM_GETLINECOUNT, WPARAM(0), LPARAM(0)) }.0 as i64;
    let mut text_rect = RECT::default();
    // SAFETY: `edit` is live and `text_rect` is writable for this message, which only reads it
    // during the synchronous call.
    unsafe {
        SendMessageW(
            edit,
            EM_GETRECT,
            WPARAM(0),
            LPARAM(&mut text_rect as *mut RECT as isize),
        );
    }
    let text_height = i64::from((text_rect.bottom - text_rect.top).max(0));
    // SAFETY: `edit` is live; WM_GETFONT returns its font handle or null for the stock font.
    let font = unsafe { SendMessageW(edit, WM_GETFONT, WPARAM(0), LPARAM(0)) };
    let line_height = i64::from(edit_line_height(edit, HGDIOBJ(font.0 as *mut c_void)));
    let visible_lines = if line_height > 0 {
        text_height / line_height
    } else {
        line_count
    };
    let needed = line_count > visible_lines;
    // SAFETY: `edit` is live; GWL_STYLE reads the control's current style bits.
    let shown = (unsafe { GetWindowLongPtrW(edit, GWL_STYLE) } as u32 & WS_VSCROLL.0) != 0;
    if needed != shown {
        // SAFETY: `edit` is live; ShowScrollBar only toggles the control's own scrollbar.
        let _ = unsafe { ShowScrollBar(edit, SB_VERT, needed) };
    }
}

/// Height in pixels of one text line for the font currently selected into an EDIT control.
fn edit_line_height(edit: HWND, font: HGDIOBJ) -> i32 {
    // SAFETY: `edit` is a live control; GetDC returns a device context that is released below.
    let hdc = unsafe { GetDC(edit) };
    if hdc.is_invalid() {
        return 0;
    }
    let mut metrics = TEXTMETRICW::default();
    // SAFETY: `hdc` is a valid device context for `edit`; `selected` is a shared stock font or
    // the control's own live font, selected only for this query and restored before release.
    let ok = unsafe {
        let selected = if font.0.is_null() {
            GetStockObject(DEFAULT_GUI_FONT)
        } else {
            font
        };
        let previous = SelectObject(hdc, selected);
        let ok = GetTextMetricsW(hdc, &mut metrics).as_bool();
        SelectObject(hdc, previous);
        ok
    };
    // SAFETY: `hdc` came from GetDC on `edit` and is released exactly once here.
    unsafe {
        ReleaseDC(edit, hdc);
    }
    if ok {
        metrics.tmHeight + metrics.tmExternalLeading
    } else {
        0
    }
}

fn editor_top(hwnd: HWND) -> i32 {
    dpi_scale(hwnd, top_bar::TAB_BAR_HEIGHT)
        + dpi_scale(hwnd, top_bar::MENU_BAR_HEIGHT)
        + with_state(hwnd, |state| state.find_bar.height()).unwrap_or(0)
}

fn resize_edit_to_client(hwnd: HWND, edit_hwnd: HWND) -> Result<(), String> {
    let mut client_rect = RECT::default();
    // SAFETY: hwnd is a live main window and client_rect is a valid writable RECT.
    unsafe { GetClientRect(hwnd, &mut client_rect) }
        .map_err(|error| format!("failed to read main window client area: {error}"))?;
    let width = client_rect.right - client_rect.left;
    let top = editor_top(hwnd);
    let height =
        (client_rect.bottom - client_rect.top - top - dpi_scale(hwnd, STATUS_BAR_HEIGHT)).max(0);
    // SAFETY: edit_hwnd is a newly created child of hwnd and the dimensions derive from the
    // successful client-rectangle query.
    unsafe { MoveWindow(edit_hwnd, 0, top, width, height, true) }
        .map_err(|error| format!("failed to size new EDIT control: {error}"))?;
    set_editor_margins(hwnd, edit_hwnd);
    Ok(())
}

fn resize_controls_to_client(hwnd: HWND) -> Result<(), String> {
    let mut client_rect = RECT::default();
    // SAFETY: `hwnd` is a live window and `client_rect` is a valid writable RECT.
    unsafe { GetClientRect(hwnd, &mut client_rect) }
        .map_err(|error| format!("failed to read main window client area: {error}"))?;

    let width = client_rect.right - client_rect.left;
    let height = client_rect.bottom - client_rect.top;

    let (tab_hwnd, menu_bar_hwnd, status_bar_left_hwnd, status_bar_right_hwnd, edit_hwnds) =
        with_state(hwnd, |state| {
            (
                state.tabs.tab_hwnd(),
                Some(state.menu_bar_hwnd),
                Some(state.status_bar_left_hwnd),
                Some(state.status_bar_right_hwnd),
                state
                    .app
                    .documents()
                    .iter()
                    .filter_map(|document| {
                        document.id().and_then(|id| state.tabs.get_edit_hwnd(id))
                    })
                    .collect::<Vec<_>>(),
            )
        })
        .unwrap_or((None, None, None, None, Vec::new()));
    let tab_height = dpi_scale(hwnd, top_bar::TAB_BAR_HEIGHT);
    let menu_height = dpi_scale(hwnd, top_bar::MENU_BAR_HEIGHT);

    if let Some(tab_hwnd) = tab_hwnd {
        // Keep the native caption buttons uncovered at the right end of the top row.
        let tab_width = (width - caption_buttons_width(hwnd)).max(0);
        // SAFETY: `tab_hwnd` is a live child control of `hwnd`; dimensions come from the
        // successful client rectangle and place the tab bar across the top.
        unsafe { MoveWindow(tab_hwnd, 0, 0, tab_width, tab_height, true) }
            .map_err(|error| format!("failed to resize tab control: {error}"))?;
    }
    if let Some(menu_bar_hwnd) = menu_bar_hwnd {
        // SAFETY: `menu_bar_hwnd` is the live child menu bar positioned below the tab bar.
        unsafe { MoveWindow(menu_bar_hwnd, 0, tab_height, width, menu_height, true) }
            .map_err(|error| format!("failed to resize menu bar: {error}"))?;
    }
    // SAFETY: `hwnd` is the live main window; GetDpiForWindow takes no pointers.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if let Some((bar, font, status_left, status_right)) = with_state(hwnd, |state| {
        state.find_bar.set_dpi(dpi);
        (
            state.find_bar,
            state.ui_font.for_dpi(dpi),
            state.status_bar_left_hwnd,
            state.status_bar_right_hwnd,
        )
    }) {
        bar.layout(width, tab_height + menu_height, font);
        for status in [status_left, status_right] {
            // SAFETY: both are live STATIC children; WM_SETFONT does not take ownership of the
            // font, which `ui_font` keeps alive until the window state is dropped.
            let _ = unsafe { SendMessageW(status, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(0)) };
        }
    }
    let status_height = dpi_scale(hwnd, STATUS_BAR_HEIGHT).min(height.max(0));
    let status_y = (height - status_height).max(0);
    // A one-pixel line at the top of the strip separates the editor from the status bar;
    // the text controls sit below it with a balanced horizontal inset on both sides.
    let separator = dpi_scale(hwnd, 1).max(1);
    let status_text_y = status_y + separator;
    let status_text_height = (status_height - separator).max(0);
    let pad = dpi_scale(hwnd, STATUS_BAR_PAD_X);
    // Keep the left information group in its own area and right-align the document
    // properties in a separate STATIC control.
    let right_width = (width / 2).max(0);
    let left_width = (width - right_width).max(0);
    if let Some(status_left) = status_bar_left_hwnd {
        // SAFETY: status_left is a live child and its bounds remain within the client area.
        unsafe {
            MoveWindow(
                status_left,
                pad,
                status_text_y,
                (left_width - pad).max(0),
                status_text_height,
                true,
            )
        }
        .map_err(|error| format!("failed to resize left status control: {error}"))?;
    }
    if let Some(status_right) = status_bar_right_hwnd {
        // SAFETY: status_right is a live child and occupies the right half of the status row.
        unsafe {
            MoveWindow(
                status_right,
                left_width,
                status_text_y,
                (right_width - pad).max(0),
                status_text_height,
                true,
            )
        }
        .map_err(|error| format!("failed to resize right status control: {error}"))?;
    }
    let top = editor_top(hwnd);
    for edit_hwnd in edit_hwnds {
        // SAFETY: each edit HWND is a live child registered to this window; the remaining
        // client height is nonnegative for a valid window and MoveWindow is synchronous.
        let edit_height = (height - top - dpi_scale(hwnd, STATUS_BAR_HEIGHT)).max(0);
        unsafe { MoveWindow(edit_hwnd, 0, top, width, edit_height, true) }
            .map_err(|error| format!("failed to resize EDIT control: {error}"))?;
        set_editor_margins(hwnd, edit_hwnd);
        update_edit_scrollbar(edit_hwnd);
    }
    Ok(())
}

fn tab_label(document: &crate::document::Document, language: settings::Language) -> String {
    format!(
        "{}{}",
        if document.is_modified() { "*" } else { "" },
        document.display_title(language)
    )
}

fn insert_tab_item(hwnd: HWND, _index: usize, _label: &str) -> Result<(), String> {
    refresh_tab_items(hwnd);
    Ok(())
}

fn refresh_tab_items(hwnd: HWND) {
    let payload = with_state(hwnd, |state| {
        let tab_hwnd = state.tabs.tab_hwnd()?;
        let active_id = state.app.active_id();
        let active_index = active_id.and_then(|id| {
            state
                .app
                .documents()
                .iter()
                .position(|document| document.id() == Some(id))
        });
        let items = state
            .app
            .documents()
            .iter()
            .map(|document| top_bar::TabItem {
                title: document.display_title(state.settings.language),
                is_modified: document.is_modified(),
            })
            .collect::<Vec<_>>();
        Some((tab_hwnd, items, active_index))
    })
    .flatten();
    if let Some((tab_hwnd, items, active_index)) = payload {
        top_bar::set_tabs(tab_hwnd, items, active_index);
    }
}

fn select_native_tab(_tab_hwnd: HWND, _index: usize) -> Result<(), String> {
    Ok(())
}

/// Whether a find-bar text field has the keyboard focus. Accelerators then stay out, so Ctrl+C,
/// Ctrl+V and Ctrl+A act on the field instead of on the document.
fn find_field_has_focus(hwnd: HWND) -> bool {
    // SAFETY: GetFocus takes no arguments and returns the focused window of this thread, or null.
    let focus = unsafe { GetFocus() };
    with_state(hwnd, |state| state.find_bar.owns_focus(focus)).unwrap_or(false)
}

fn run_message_loop(hwnd: HWND, accelerators: &Accelerators) -> Result<(), String> {
    let mut message = MSG::default();
    loop {
        // SAFETY: `message` is a valid writable MSG; a null HWND filter retrieves messages for
        // the current thread, and zero min/max filters request all message types.
        let result = unsafe { GetMessageW(&mut message, HWND::default(), 0, 0) };
        crate::trace::log(|| {
            format!(
                "GetMessageW result={} message=0x{:X}",
                result.0, message.message
            )
        });

        if result.0 == -1 {
            // Called immediately after GetMessageW reported an error.
            let error = windows::core::Error::from_win32();
            return Err(format!("failed to retrieve window message: {error}"));
        }
        if result.0 == 0 {
            return Ok(());
        }

        // WM_MOUSEWHEEL goes to the focus window (normally the EDIT, which scrolls on it),
        // not the window under the cursor. Handle Ctrl+wheel here so it zooms the active
        // document whatever child has focus; without Ctrl, pass the wheel through unchanged.
        if message.message == WM_MOUSEWHEEL {
            if let Some(delta) = ctrl_wheel_delta(message.wParam) {
                apply_wheel_zoom(hwnd, delta);
                continue;
            }
            reset_wheel_remainder(hwnd);
        }

        // SAFETY: `hwnd` is the live main window, `accelerators` owns a live accelerator table,
        // and GetMessageW populated `message`. TranslateAcceleratorW only reads the message and
        // sends WM_COMMAND on a match; otherwise TranslateMessage and DispatchMessageW process it.
        if !find_field_has_focus(hwnd) {
            let translated =
                unsafe { TranslateAcceleratorW(hwnd, accelerators.handle(), &message) };
            if translated != 0 {
                continue;
            }
        }
        // SAFETY: GetMessageW populated `message`; TranslateMessage and DispatchMessageW only
        // read it for the duration of the call. Results are not error codes.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LastDocumentCloseAction {
    PostWindowClose,
    KeepWindowOpen,
}

fn last_document_close_action(is_empty: bool) -> LastDocumentCloseAction {
    if is_empty {
        LastDocumentCloseAction::PostWindowClose
    } else {
        LastDocumentCloseAction::KeepWindowOpen
    }
}

fn destroy_window(hwnd: HWND) -> Result<(), String> {
    // SAFETY: `hwnd` is the live main window owned by this thread; DestroyWindow also destroys
    // the child EDIT control and attached menu automatically.
    unsafe { DestroyWindow(hwnd) }
        .map_err(|error| format!("failed to destroy main window: {error}"))
}

fn background_brush(hwnd: HWND) -> HBRUSH {
    // SAFETY: `hwnd` is the live main window; GCLP_HBRBACKGROUND only reads the class brush
    // registered in run(), which remains alive for the lifetime of the window class.
    let raw = unsafe { GetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND) };
    HBRUSH(raw as *mut c_void)
}

fn apply_window_title(hwnd: HWND) -> Result<(), String> {
    let title = with_state(hwnd, |state| {
        state.app.window_title(state.settings.language)
    })
    .ok_or_else(|| "window state is not initialized".to_string())?;
    let wide = to_wide_null(&title);
    // SAFETY: `hwnd` is the live main window; `wide` is a live null-terminated UTF-16 buffer.
    // SetWindowTextW copies the title and does not retain the pointer.
    unsafe { SetWindowTextW(hwnd, PCWSTR(wide.as_ptr())) }
        .map_err(|error| format!("failed to update window title: {error}"))
}

fn refresh_title(hwnd: HWND) {
    if let Err(error) = apply_window_title(hwnd) {
        dialogs::show_error(hwnd, &error);
    }
}

/// Refresh the active document metadata and caret position shown in the bottom status bar.
fn refresh_status_bar(hwnd: HWND) {
    let Some((left_hwnd, right_hwnd, language, zoom, encoding, eol, mixed)) =
        with_state(hwnd, |state| {
            let document = state.app.active_document()?;
            Some((
                state.status_bar_left_hwnd,
                state.status_bar_right_hwnd,
                state.settings.language,
                document.zoom().percent(),
                document.encoding(),
                document.eol_format(),
                document.eol_is_mixed(),
            ))
        })
        .flatten()
    else {
        return;
    };
    let Some(edit) = edit_handle(hwnd) else {
        return;
    };
    update_edit_scrollbar(edit);
    let units = match edit_text_units(edit) {
        Ok(units) => units,
        Err(_) => return,
    };
    let caret = edit_selection(edit).1 as usize;
    let (line, column) = crate::status_bar::line_column(&units, caret);
    let character_count = String::from_utf16_lossy(&units).chars().count();
    let encoding_label = match encoding {
        crate::document::Encoding::Utf8 => "UTF-8",
        crate::document::Encoding::Utf8Bom => "UTF-8 BOM",
        crate::document::Encoding::Utf16Le => "UTF-16 LE",
        crate::document::Encoding::Utf16Be => "UTF-16 BE",
    };
    let mut eol_label = crate::eol::label(eol).to_string();
    if mixed {
        eol_label.push_str(" (");
        eol_label.push_str(crate::i18n::text(
            language,
            crate::i18n::Text::MixedLineEndings,
        ));
        eol_label.push(')');
    }
    let left_text = format!(
        "{}: {}  |  {} {}, {} {}",
        crate::i18n::text(language, crate::i18n::Text::StatusCharacters),
        character_count,
        crate::i18n::text(language, crate::i18n::Text::StatusLine),
        line,
        crate::i18n::text(language, crate::i18n::Text::StatusColumn),
        column,
    );
    let right_text = format!("{}%  |  {}  |  {}", zoom, encoding_label, eol_label);
    let left_wide = to_wide_null(&left_text);
    let right_wide = to_wide_null(&right_text);
    // SAFETY: both HWNDs are live STATIC children; each UTF-16 buffer remains alive while
    // SetWindowTextW copies it synchronously.
    let _ = unsafe { SetWindowTextW(left_hwnd, PCWSTR(left_wide.as_ptr())) };
    let _ = unsafe { SetWindowTextW(right_hwnd, PCWSTR(right_wide.as_ptr())) };
}

fn set_suppress_change(hwnd: HWND, suppress: bool) -> Result<(), String> {
    with_state(hwnd, |state| state.suppress_change = suppress)
        .ok_or_else(|| "window state is not initialized".to_string())
}

fn edit_text_units(edit: HWND) -> Result<Vec<u16>, String> {
    // SAFETY: `edit` is the live child EDIT control; WM_GETTEXTLENGTH takes no pointers and
    // returns the length in UTF-16 code units.
    let length_result = unsafe { SendMessageW(edit, WM_GETTEXTLENGTH, WPARAM(0), LPARAM(0)) };
    let length = usize::try_from(length_result.0)
        .map_err(|_| "editor returned an invalid text length".to_string())?;
    let capacity = length
        .checked_add(1)
        .ok_or_else(|| "editor text is too large to read".to_string())?;
    let mut buffer = vec![0u16; capacity];
    // SAFETY: `edit` is live; `buffer` has `length + 1` writable UTF-16 units, and WM_GETTEXT
    // writes at most wParam units including the terminating null. SendMessageW is synchronous.
    let copied = unsafe {
        SendMessageW(
            edit,
            WM_GETTEXT,
            WPARAM(buffer.len()),
            LPARAM(buffer.as_mut_ptr() as isize),
        )
    };
    let copied = usize::try_from(copied.0).unwrap_or(0).min(length);
    buffer.truncate(copied);
    Ok(buffer)
}

fn edit_text(edit: HWND) -> Result<String, String> {
    let units = edit_text_units(edit)?;
    String::from_utf16(&units)
        .map_err(|_| "document text contains invalid Unicode and cannot be saved".to_string())
}

fn load_edit_text(hwnd: HWND, text: &str) -> Result<(), String> {
    let edit = edit_handle(hwnd).ok_or_else(|| "editor control is not initialized".to_string())?;
    load_edit_control_text(hwnd, edit, text)
}

fn load_edit_control_text(hwnd: HWND, edit: HWND, text: &str) -> Result<(), String> {
    let wide = to_wide_null(text);
    set_suppress_change(hwnd, true)?;
    // SAFETY: `edit` is the live EDIT control; `wide` is a live null-terminated UTF-16 buffer.
    // WM_SETTEXT copies the text. The reset messages take no pointers and synchronously update
    // the control's modify flag, undo stack, and selection.
    let set_result = unsafe {
        let result = SendMessageW(edit, WM_SETTEXT, WPARAM(0), LPARAM(wide.as_ptr() as isize));
        let _ = SendMessageW(edit, EM_SETMODIFY, WPARAM(0), LPARAM(0));
        let _ = SendMessageW(edit, EM_EMPTYUNDOBUFFER, WPARAM(0), LPARAM(0));
        let _ = SendMessageW(edit, EM_SETSEL, WPARAM(0), LPARAM(0));
        result
    };
    set_suppress_change(hwnd, false)?;
    if set_result.0 == 0 {
        return Err("failed to load text into the editor".to_string());
    }
    Ok(())
}

fn apply_edit_change(
    app: &mut AppState,
    tabs: &TabsState,
    edit_hwnd: HWND,
    modified: bool,
) -> Option<(bool, bool)> {
    let doc_id = tabs.document_for_edit(edit_hwnd)?;
    let is_active = app.active_id() == Some(doc_id);
    let document = app.document_mut(doc_id)?;
    let changed = document.is_modified() != modified;
    document.set_modified(modified);
    Some((changed, is_active))
}

fn handle_edit_change(hwnd: HWND, edit: HWND) {
    let Some((suppress, registered)) = with_state(hwnd, |state| {
        (
            state.suppress_change,
            state.tabs.document_for_edit(edit).is_some(),
        )
    }) else {
        return;
    };
    if suppress || !registered {
        return;
    }
    // SAFETY: `edit` has been matched to a live EDIT control in TabsState for this window;
    // EM_GETMODIFY takes no pointers and returns its native modified flag.
    let modified = unsafe { SendMessageW(edit, EM_GETMODIFY, WPARAM(0), LPARAM(0)) }.0 != 0;
    let change = with_state(hwnd, |state| {
        apply_edit_change(&mut state.app, &state.tabs, edit, modified)
    })
    .flatten();
    if let Some((true, is_active)) = change {
        refresh_tab_items(hwnd);
        if is_active {
            refresh_title(hwnd);
        }
    }
    refresh_status_bar(hwnd);
}

fn edit_styles_are_exclusive(edit_styles: &[(HWND, isize)], active_edit: HWND) -> bool {
    edit_styles
        .iter()
        .all(|(edit, style)| ((*style & WS_VISIBLE.0 as isize) != 0) == (*edit == active_edit))
}

fn choose_file_path(hwnd: HWND, save: bool) -> Option<std::path::PathBuf> {
    let language = with_state(hwnd, |state| state.settings.language).unwrap_or_default();
    let result = if save {
        dialogs::choose_save_file(hwnd, language, None)
    } else {
        dialogs::choose_open_file(hwnd, language)
    };
    match result {
        Ok(Some(path)) => Some(path),
        Ok(None) => None,
        Err(error) => {
            dialogs::show_error(hwnd, &format!("Could not show file dialog: {error}"));
            None
        }
    }
}

fn suggested_save_name(text: &str, fallback: &str) -> String {
    let first_line = text.split(['\r', '\n']).next().unwrap_or("").trim();
    let mut name = first_line
        .chars()
        .map(|character| {
            if matches!(
                character,
                '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
            ) {
                ' '
            } else {
                character
            }
        })
        .collect::<String>();
    name = name
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches(['.', ' '])
        .to_string();
    if name.is_empty() {
        name = fallback.to_string();
    }
    name = name.chars().take(120).collect();
    if !name.to_ascii_lowercase().ends_with(".txt") {
        name.push_str(".txt");
    }
    name
}

fn save_active_document(hwnd: HWND, save_as: bool) -> bool {
    let Some(doc_id) = with_state(hwnd, |state| state.app.active_id()).flatten() else {
        dialogs::show_error(hwnd, "There is no active document to save.");
        return false;
    };
    save_document(hwnd, doc_id, save_as)
}

fn save_document(hwnd: HWND, doc_id: crate::document::DocumentId, save_as: bool) -> bool {
    let info = with_state(hwnd, |state| {
        state.app.document(doc_id).map(|document| {
            (
                document.path().cloned(),
                document.encoding(),
                state.tabs.get_edit_hwnd(doc_id),
            )
        })
    })
    .flatten();
    let Some((existing_path, encoding, Some(edit))) = info else {
        dialogs::show_error(hwnd, "The document or its editor could not be found.");
        return false;
    };

    let control_text = match edit_text(edit) {
        Ok(text) => text,
        Err(error) => {
            dialogs::show_error(hwnd, &error);
            return false;
        }
    };
    let suggested_name = if existing_path.is_none() {
        let language = with_state(hwnd, |state| state.settings.language).unwrap_or_default();
        Some(suggested_save_name(
            &control_text,
            crate::i18n::text(language, crate::i18n::Text::Untitled),
        ))
    } else {
        None
    };
    let path = match existing_path {
        Some(path) if !save_as => Some(path),
        _ => match dialogs::choose_save_file(
            hwnd,
            with_state(hwnd, |state| state.settings.language).unwrap_or_default(),
            suggested_name.as_deref(),
        ) {
            Ok(Some(path)) => Some(path),
            Ok(None) => None,
            Err(error) => {
                dialogs::show_error(hwnd, &format!("Could not show file dialog: {error}"));
                None
            }
        },
    };
    let Some(path) = path else {
        return false;
    };

    // One open document per file: a path open in another tab is never written from here.
    if let Some(owner_id) = with_state(hwnd, |state| {
        state.app.other_document_with_path(&path, doc_id)
    })
    .flatten()
    {
        let previous_id = with_state(hwnd, |state| state.app.active_id()).flatten();
        if let Err(error) = activate_document(hwnd, previous_id, owner_id) {
            dialogs::show_error(hwnd, &error);
        }
        dialogs::show_error(
            hwnd,
            "That file is already open in another tab. Its tab has been activated; save from there or choose another name.",
        );
        return false;
    }

    // Mixed line breaks are only normalized after the user confirms (ADR-0007).
    let plan = with_state(hwnd, |state| {
        state
            .app
            .document(doc_id)
            .map(|document| (document.save_plan(), document.eol_format()))
    })
    .flatten();
    let Some((plan, eol_format)) = plan else {
        dialogs::show_error(hwnd, "The document could not be found before saving.");
        return false;
    };
    if plan == crate::document::SavePlan::ConfirmNormalization
        && !dialogs::confirm_eol_normalization(
            hwnd,
            crate::eol::label(eol_format),
            with_state(hwnd, |state| state.settings.language).unwrap_or_default(),
        )
    {
        return false;
    }
    // Unmodified documents keep their loaded bytes; modified ones use the document's EOL.
    let Some(text) = with_state(hwnd, |state| {
        state
            .app
            .document(doc_id)
            .map(|document| document.text_for_save(&control_text))
    })
    .flatten() else {
        dialogs::show_error(hwnd, "The document could not be found before saving.");
        return false;
    };
    if let Err(error) = write_text_file(&path, &text, encoding) {
        dialogs::show_error(hwnd, &error.to_string());
        return false;
    }

    let updated = with_state(hwnd, |state| {
        let Some(document) = state.app.document_mut(doc_id) else {
            return false;
        };
        document.set_saved_content(text);
        document.set_path(path);
        document.set_modified(false);
        true
    })
    .unwrap_or(false);
    if !updated {
        dialogs::show_error(
            hwnd,
            "The active document could not be updated after saving.",
        );
        return false;
    }

    // SAFETY: `edit` is the live EDIT control; EM_SETMODIFY takes no pointers. The document is
    // already marked unmodified; clearing the native flag keeps subsequent edits tracked.
    let _ = unsafe { SendMessageW(edit, EM_SETMODIFY, WPARAM(0), LPARAM(0)) };
    refresh_tab_items(hwnd);
    refresh_title(hwnd);
    refresh_status_bar(hwnd);
    true
}

fn activate_document(
    hwnd: HWND,
    previous_id: Option<crate::document::DocumentId>,
    doc_id: crate::document::DocumentId,
) -> Result<(), String> {
    let target = with_state(hwnd, |state| {
        let index = state
            .app
            .documents()
            .iter()
            .position(|document| document.id() == Some(doc_id))?;
        let edit = state.tabs.get_edit_hwnd(doc_id)?;
        let previous_index = previous_id.and_then(|previous| {
            state
                .app
                .documents()
                .iter()
                .position(|document| document.id() == Some(previous))
        });
        let edits = state
            .app
            .documents()
            .iter()
            .filter_map(|document| {
                let id = document.id()?;
                Some((id, state.tabs.get_edit_hwnd(id)?))
            })
            .collect::<Vec<_>>();
        Some((state.tabs.tab_hwnd()?, edit, index, previous_index, edits))
    })
    .flatten()
    .ok_or_else(|| "the selected document or its native controls could not be found".to_string())?;
    let (tab_hwnd, new_edit, index, previous_index, edits) = target;

    // SAFETY: IsWindow only inspects the supplied HWND values; they are obtained from the
    // current UI-owned state and must remain live for the following synchronous operations.
    if !unsafe { IsWindow(tab_hwnd) }.as_bool()
        || edits
            .iter()
            .any(|(_, edit)| !unsafe { IsWindow(*edit) }.as_bool())
    {
        return Err("the selected tab or EDIT control is no longer a valid window".to_string());
    }

    if let Err(selection_error) = select_native_tab(tab_hwnd, index) {
        if let Some(previous_index) = previous_index {
            if let Err(restore_error) = select_native_tab(tab_hwnd, previous_index) {
                return Err(format!(
                    "{selection_error}; additionally failed to restore prior selection: {restore_error}"
                ));
            }
        }
        return Err(selection_error);
    }

    let activated = with_state(hwnd, |state| state.app.set_active(doc_id)).unwrap_or(false);
    if !activated {
        if let Some(previous_index) = previous_index {
            select_native_tab(tab_hwnd, previous_index)?;
        }
        return Err("the selected document is no longer available".to_string());
    }

    for (_, edit) in &edits {
        // SAFETY: each HWND is a live EDIT control verified above.
        let _ = unsafe {
            ShowWindow(
                *edit,
                if *edit == new_edit {
                    SW_SHOWNORMAL
                } else {
                    SW_HIDE
                },
            )
        };
    }
    let edit_styles = edits
        .iter()
        .map(|(_, edit)| {
            // SAFETY: each HWND is a live EDIT control verified above; GWL_STYLE reads the
            // control's own style bits and does not depend on parent-window visibility.
            (*edit, unsafe { GetWindowLongPtrW(*edit, GWL_STYLE) })
        })
        .collect::<Vec<_>>();
    let exclusive_visibility = edit_styles_are_exclusive(&edit_styles, new_edit);
    if !exclusive_visibility {
        // Restore the prior visible control and model/visual selection when possible.
        for (id, edit) in &edits {
            // SAFETY: each HWND is a live EDIT control verified above.
            let _ = unsafe {
                ShowWindow(
                    *edit,
                    if Some(*id) == previous_id {
                        SW_SHOWNORMAL
                    } else {
                        SW_HIDE
                    },
                )
            };
        }
        if let Some(previous_id) = previous_id {
            let _ = with_state(hwnd, |state| state.app.set_active(previous_id));
        }
        if let Some(previous_index) = previous_index {
            select_native_tab(tab_hwnd, previous_index)?;
        }
        return Err("the selected EDIT control could not be made exclusively visible".to_string());
    }

    apply_document_zoom(hwnd, doc_id);
    sync_word_wrap_menu(hwnd, doc_id);
    refresh_tab_items(hwnd);
    // SAFETY: new_edit is a live child control on the current UI thread.
    let _ = unsafe { SetFocus(new_edit) };
    refresh_title(hwnd);
    refresh_status_bar(hwnd);
    Ok(())
}

fn remove_destroyed_document(
    hwnd: HWND,
    doc_id: crate::document::DocumentId,
    edit: HWND,
) -> Result<(), String> {
    with_state(hwnd, |state| {
        if state.tabs.get_edit_hwnd(doc_id) != Some(edit) || state.app.document(doc_id).is_none() {
            return Err("document/control association changed during rollback".to_string());
        }
        state
            .tabs
            .remove_tab(doc_id)
            .map_err(|error| format!("failed to remove EDIT association: {error}"))?;
        state
            .app
            .close_by_id(doc_id)
            .ok_or_else(|| "failed to remove staged document from AppState".to_string())?;
        Ok(())
    })
    .ok_or_else(|| "window state is not initialized".to_string())?
}

fn destroy_unregistered_edit(edit: HWND) -> Result<(), String> {
    // SAFETY: edit is the new child control being rolled back and is not owned elsewhere.
    unsafe { DestroyWindow(edit) }
        .map_err(|error| format!("failed to destroy staged EDIT control: {error}"))
}

fn add_document_tab(hwnd: HWND, hinstance: HINSTANCE, document: Document) -> bool {
    let document = apply_new_document_defaults(hwnd, document);
    let previous_id = with_state(hwnd, |state| state.app.active_id()).flatten();
    let edit = match create_edit_control(hwnd, hinstance, document.word_wrap()) {
        Ok(edit) => edit,
        Err(error) => {
            dialogs::show_error(hwnd, &error);
            return false;
        }
    };
    // EDIT needs CRLF breaks; the document keeps its original content for saving.
    if let Err(error) = load_edit_control_text(hwnd, edit, &document.text_for_edit()) {
        match destroy_unregistered_edit(edit) {
            Ok(()) => dialogs::show_error(hwnd, &error),
            Err(cleanup_error) => {
                dialogs::show_error(hwnd, &format!("{error}; additionally {cleanup_error}"))
            }
        }
        return false;
    }
    if let Err(error) = resize_edit_to_client(hwnd, edit) {
        match destroy_unregistered_edit(edit) {
            Ok(()) => dialogs::show_error(hwnd, &error),
            Err(cleanup_error) => {
                dialogs::show_error(hwnd, &format!("{error}; additionally {cleanup_error}"))
            }
        }
        return false;
    }
    let registration = with_state(hwnd, |state| {
        let WindowState { app, tabs, .. } = state;
        app.try_add_document_with_registration(document, |doc_id| {
            tabs.add_tab(doc_id, edit)
                .map_err(|error| error.to_string())
        })
    });
    let doc_id = match registration {
        Some(Ok(Some(doc_id))) => doc_id,
        Some(Ok(None)) => {
            if let Err(error) = destroy_unregistered_edit(edit) {
                dialogs::show_error(
                    hwnd,
                    &format!("document ID space is exhausted; additionally {error}"),
                );
            } else {
                dialogs::show_error(hwnd, "The document ID space is exhausted.");
            }
            return false;
        }
        Some(Err(error)) => {
            if let Err(cleanup_error) = destroy_unregistered_edit(edit) {
                dialogs::show_error(
                    hwnd,
                    &format!("failed to register the new EDIT control: {error}; additionally {cleanup_error}"),
                );
            } else {
                dialogs::show_error(
                    hwnd,
                    &format!("failed to register the new EDIT control: {error}"),
                );
            }
            return false;
        }
        None => {
            if let Err(error) = destroy_unregistered_edit(edit) {
                dialogs::show_error(
                    hwnd,
                    &format!("window state is not initialized; additionally {error}"),
                );
            } else {
                dialogs::show_error(hwnd, "Window state is not initialized.");
            }
            return false;
        }
    };
    let index = with_state(hwnd, |state| {
        state
            .app
            .documents()
            .iter()
            .position(|document| document.id() == Some(doc_id))
    })
    .flatten();
    let Some(index) = index else {
        if let Err(error) = destroy_unregistered_edit(edit)
            .and_then(|()| remove_destroyed_document(hwnd, doc_id, edit))
        {
            dialogs::show_error(hwnd, &error);
        }
        return false;
    };
    let label = with_state(hwnd, |state| {
        state
            .app
            .document(doc_id)
            .map(|document| tab_label(document, state.settings.language))
    })
    .flatten();
    let Some(label) = label else {
        if let Err(error) = destroy_unregistered_edit(edit)
            .and_then(|()| remove_destroyed_document(hwnd, doc_id, edit))
        {
            dialogs::show_error(hwnd, &error);
        }
        return false;
    };
    if let Err(insert_error) = insert_tab_item(hwnd, index, &label) {
        match destroy_unregistered_edit(edit) {
            Ok(()) => {
                if let Err(error) = remove_destroyed_document(hwnd, doc_id, edit) {
                    dialogs::show_error(hwnd, &format!("{insert_error}; additionally {error}"));
                    return false;
                }
                dialogs::show_error(hwnd, &insert_error);
                return false;
            }
            Err(destroy_error) => {
                let retry = insert_tab_item(hwnd, index, &label);
                match retry {
                    Ok(()) => {
                        if let Err(activation_error) =
                            activate_document(hwnd, previous_id, doc_id)
                        {
                            dialogs::show_error(
                                hwnd,
                                &format!("{insert_error}; {destroy_error}; {activation_error}"),
                            );
                        } else {
                            dialogs::show_error(
                                hwnd,
                                &format!("{insert_error}; {destroy_error}"),
                            );
                        }
                    }
                    Err(retry_error) => match rebuild_native_tabs(hwnd) {
                        Ok(()) => {
                            match activate_document(hwnd, previous_id, doc_id) {
                                Ok(()) => dialogs::show_error(
                                    hwnd,
                                    &format!(
                                        "{insert_error}; {destroy_error}; retrying tab insertion failed: {retry_error}"
                                    ),
                                ),
                                Err(activation_error) => dialogs::show_error(
                                    hwnd,
                                    &format!(
                                        "{insert_error}; {destroy_error}; retrying tab insertion failed: {retry_error}; activation recovery failed: {activation_error}"
                                    ),
                                ),
                            }
                        }
                        Err(rebuild_error) => dialogs::show_error(
                            hwnd,
                            &format!(
                                "{insert_error}; {destroy_error}; retrying tab insertion failed: {retry_error}; rebuilding native tabs failed: {rebuild_error}"
                            ),
                        ),
                    },
                }
                return false;
            }
        }
    }
    if let Err(error) = activate_document(hwnd, previous_id, doc_id) {
        let outcome = match previous_id {
            Some(previous_id) => roll_back_new_document(hwnd, previous_id, doc_id, edit)
                .map(|()| "the new document was closed"),
            // Without a previous document the new one is kept as the only editor.
            None => rebuild_native_tabs(hwnd)
                .and_then(|()| activate_document(hwnd, Some(doc_id), doc_id))
                .map(|()| "the new document remains open"),
        };
        let message = match outcome {
            Ok(effect) => format!("could not activate the new document; {effect}: {error}"),
            Err(recovery_error) => format!(
                "could not activate the new document: {error}; recovery failed: {recovery_error}"
            ),
        };
        dialogs::show_error(hwnd, &message);
        return false;
    }
    true
}

/// Undo a document registration whose activation failed: destroy its EDIT, remove its
/// association and AppState entry, rebuild the native tabs and restore the previous document.
fn roll_back_new_document(
    hwnd: HWND,
    previous_id: crate::document::DocumentId,
    doc_id: crate::document::DocumentId,
    edit: HWND,
) -> Result<(), String> {
    destroy_unregistered_edit(edit)?;
    remove_destroyed_document(hwnd, doc_id, edit)?;
    rebuild_native_tabs(hwnd)?;
    activate_document(hwnd, Some(previous_id), previous_id)
}

fn new_document(hwnd: HWND) {
    // SAFETY: a null module name requests the current process module; the handle is borrowed
    // and remains valid for the process lifetime.
    let hinstance = match unsafe { GetModuleHandleW(None) } {
        Ok(instance) => HINSTANCE(instance.0),
        Err(error) => {
            dialogs::show_error(hwnd, &format!("failed to get module handle: {error}"));
            return;
        }
    };
    let _ = add_document_tab(hwnd, hinstance, Document::new());
}

fn open_document(hwnd: HWND) {
    let Some(path) = choose_file_path(hwnd, false) else {
        return;
    };
    open_path(hwnd, path);
}

/// Open `path` in a tab, or focus its tab when it is already open. A successful open is recorded
/// in Open Recent. A failed open is reported and not recorded.
fn open_path(hwnd: HWND, path: std::path::PathBuf) {
    // A file that is already open is focused instead of opening a second document for it.
    if let Some(existing_id) = with_state(hwnd, |state| state.app.find_by_path(&path)).flatten() {
        let previous_id = with_state(hwnd, |state| state.app.active_id()).flatten();
        match activate_document(hwnd, previous_id, existing_id) {
            Ok(()) => record_recent(hwnd, &path),
            Err(error) => dialogs::show_error(hwnd, &error),
        }
        return;
    }
    let loaded = match read_text_file(&path) {
        Ok(loaded) => loaded,
        Err(error) => {
            dialogs::show_error(hwnd, &error.to_string());
            return;
        }
    };
    let recorded = path.clone();
    let document = Document::from_loaded(path, loaded.content, loaded.encoding);
    // SAFETY: a null module name requests the current process module; the handle is borrowed
    // and remains valid for the process lifetime.
    let hinstance = match unsafe { GetModuleHandleW(None) } {
        Ok(instance) => HINSTANCE(instance.0),
        Err(error) => {
            dialogs::show_error(hwnd, &format!("failed to get module handle: {error}"));
            return;
        }
    };
    if add_document_tab(hwnd, hinstance, document) {
        record_recent(hwnd, &recorded);
    }
}

/// Open the Recent entry at `index`. A file that no longer exists is reported, and the user can
/// remove its entry.
fn open_recent(hwnd: HWND, index: usize) {
    let Some(path) = with_state(hwnd, |state| state.recent.paths().get(index).cloned()).flatten()
    else {
        return;
    };
    if !path.exists() {
        let language = with_state(hwnd, |state| state.settings.language).unwrap_or_default();
        if dialogs::confirm_remove_recent(hwnd, &path.display().to_string(), language) {
            remove_recent_entry(hwnd, index);
        }
        return;
    }
    open_path(hwnd, path);
}

/// Put `path` at the top of the Open Recent history, save it and refresh the menu.
fn record_recent(hwnd: HWND, path: &std::path::Path) {
    with_state(hwnd, |state| {
        state.recent.record(path);
        save_recent_files(state);
    });
    sync_recent_menu(hwnd);
}

fn remove_recent_entry(hwnd: HWND, index: usize) {
    with_state(hwnd, |state| {
        state.recent.remove(index);
        save_recent_files(state);
    });
    sync_recent_menu(hwnd);
}

fn clear_recent_files(hwnd: HWND) {
    with_state(hwnd, |state| {
        state.recent.clear();
        save_recent_files(state);
    });
    sync_recent_menu(hwnd);
}

/// Save the history when a location is known. The history is a convenience, so a failed write
/// is not reported: it must never interrupt editing.
fn save_recent_files(state: &WindowState) {
    if let Some(path) = &state.recent_path {
        let _ = recent::save(path, &state.recent);
    }
}

/// Rebuild the Open Recent submenu from the current history.
fn sync_recent_menu(hwnd: HWND) {
    let (labels, language, menu_bar) = with_state(hwnd, |state| {
        let labels = state
            .recent
            .paths()
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        (labels, state.settings.language, state.menu_bar)
    })
    .unwrap_or((Vec::new(), settings::Language::default(), HMENU::default()));
    if menu_bar.0.is_null() {
        return;
    }
    if let Err(error) = menu::refresh_recent_menu(menu_bar, &labels, language) {
        dialogs::show_error(hwnd, &error);
    }
}

fn send_to_edit(hwnd: HWND, message: u32) {
    let Some(edit) = edit_handle(hwnd) else {
        return;
    };
    // SAFETY: `edit` is the live EDIT control and these editing messages (undo, cut, copy,
    // paste) take no pointers. The native control performs the operation.
    let _ = unsafe { SendMessageW(edit, message, WPARAM(0), LPARAM(0)) };
    refresh_status_bar(hwnd);
}

fn select_all(hwnd: HWND) {
    let Some(edit) = edit_handle(hwnd) else {
        return;
    };
    // SAFETY: `edit` is the live EDIT control. EM_SETSEL takes integer positions and no
    // pointers; 0..-1 selects the entire control text.
    let _ = unsafe { SendMessageW(edit, EM_SETSEL, WPARAM(0), LPARAM(-1)) };
    refresh_status_bar(hwnd);
}

/// Ask for a 1-based line number and move the caret to the start of that line.
/// Invalid input and out-of-range numbers are reported, and the prompt reopens with the entry.
fn go_to_line(hwnd: HWND) {
    let Some(edit) = edit_handle(hwnd) else {
        return;
    };
    let units = match edit_text_units(edit) {
        Ok(units) => units,
        Err(error) => {
            dialogs::show_error(hwnd, &error);
            return;
        }
    };
    let total_lines = goto::line_count(&units);
    let mut input = String::new();
    loop {
        let language = with_state(hwnd, |state| state.settings.language).unwrap_or_default();
        let Some(text) = dialogs::prompt_line_number(hwnd, total_lines, &input, language) else {
            return;
        };
        match goto::resolve_line(&text, &units) {
            Ok(index) => {
                select_caret_at(edit, index);
                refresh_status_bar(hwnd);
                return;
            }
            Err(error) => {
                dialogs::show_error(hwnd, &error.to_string());
                input = text;
            }
        }
    }
}

/// Ctrl+wheel rotation from a `WM_MOUSEWHEEL` wParam, or `None` when Ctrl is not held. The
/// low word carries `MK_CONTROL`; the high word is a signed 16-bit delta in wheel units.
fn ctrl_wheel_delta(wparam: WPARAM) -> Option<i32> {
    if wparam.0 & MK_CONTROL_WPARAM == 0 {
        return None;
    }
    Some(i32::from((wparam.0 >> 16) as i16))
}

/// Apply complete wheel detents from `delta` to the active document's zoom level.
/// Apply complete wheel detents from `delta` to the active document's zoom level.
fn apply_wheel_zoom(hwnd: HWND, delta: i32) {
    let steps = delta / WHEEL_DELTA;
    if steps > 0 {
        for _ in 0..steps.unsigned_abs() {
            change_zoom(hwnd, ZoomLevel::zoom_in);
        }
    } else if steps < 0 {
        for _ in 0..(-steps).unsigned_abs() {
            change_zoom(hwnd, ZoomLevel::zoom_out);
        }
    }
}

fn reset_wheel_remainder(hwnd: HWND) {
    let _ = with_state(hwnd, |state| state.wheel_remainder = 0);
}

/// Change the active document's zoom one step, or back to the default. The level is stored on
/// the document, so each tab keeps its own zoom; the text and the modified state are untouched.
fn change_zoom(hwnd: HWND, step: fn(ZoomLevel) -> ZoomLevel) {
    let Some(doc_id) = with_state(hwnd, |state| state.app.active_id()).flatten() else {
        return;
    };
    let changed = with_state(hwnd, |state| {
        let document = state.app.document_mut(doc_id)?;
        let current = document.zoom();
        let next = step(current);
        if next == current {
            return None;
        }
        document.set_zoom(next);
        Some(())
    })
    .flatten()
    .is_some();
    if changed {
        apply_document_zoom(hwnd, doc_id);
    }
}

/// Give the EDIT control of `doc_id` the font for its zoom level, and show that level in the
/// View → Zoom caption. Used when a document becomes active and after its zoom changes.
fn apply_document_zoom(hwnd: HWND, doc_id: crate::document::DocumentId) {
    let Some((edit, percent, profile)) = with_state(hwnd, |state| {
        let edit = state.tabs.get_edit_hwnd(doc_id)?;
        let document = state.app.document(doc_id)?;
        let percent = document.zoom().percent();
        let profile = document.font();
        Some((edit, percent, profile))
    })
    .flatten() else {
        return;
    };
    let font = match with_state(hwnd, |state| state.zoom_fonts.font_for(percent, profile)) {
        Some(Ok(font)) => font,
        Some(Err(error)) => {
            dialogs::show_error(hwnd, &error);
            return;
        }
        None => return,
    };
    // SAFETY: `edit` is the live EDIT control of this document. WM_SETFONT takes the font handle
    // in wParam (null restores the EDIT control's stock font); the font belongs to the window's
    // ZoomFonts cache, which outlives the control. LPARAM TRUE redraws the control.
    let _ = unsafe { SendMessageW(edit, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1)) };
    // WM_SETFONT resets the multiline formatting rectangle, so reapply the text insets.
    set_editor_margins(hwnd, edit);
    sync_zoom_menu(hwnd, percent);
    refresh_status_bar(hwnd);
}

/// Refresh the zoom caption in View → Zoom. Errors are ignored: the menu text is informational.
fn sync_zoom_menu(hwnd: HWND, percent: u16) {
    let Some(menu_bar) = with_state(hwnd, |state| state.menu_bar) else {
        return;
    };
    if menu_bar.0.is_null() {
        return;
    }
    let _ = menu::refresh_zoom_label(menu_bar, percent);
}

/// Turn word wrap on or off for the active document. Its EDIT control is created again, because
/// the wrap style is only read when a control is created. The text, selection, caret and modified
/// state move to the new control. Undo history and the vertical scroll position do not move.
fn toggle_word_wrap(hwnd: HWND) {
    let Some((doc_id, wrap)) = with_state(hwnd, |state| {
        let doc_id = state.app.active_id()?;
        let wrap = state.app.document(doc_id)?.word_wrap();
        Some((doc_id, wrap))
    })
    .flatten() else {
        return;
    };
    if let Err(error) = recreate_edit_with_wrap(hwnd, doc_id, !wrap) {
        dialogs::show_error(hwnd, &error);
    }
    sync_word_wrap_menu(hwnd, doc_id);
}

fn recreate_edit_with_wrap(
    hwnd: HWND,
    doc_id: crate::document::DocumentId,
    wrap: bool,
) -> Result<(), String> {
    let old_edit = with_state(hwnd, |state| state.tabs.get_edit_hwnd(doc_id))
        .flatten()
        .ok_or_else(|| "editor control is not initialized".to_string())?;
    let units = edit_text_units(old_edit)?;
    let (selection_start, selection_end) = edit_selection(old_edit);
    let modified = edit_is_modified(old_edit);

    // SAFETY: A null module name requests the handle of the current executable module, which
    // stays valid for the process lifetime; it is the same handle used when the window was made.
    let hinstance: HINSTANCE = unsafe { GetModuleHandleW(None) }
        .map_err(|error| format!("failed to get module handle: {error}"))?
        .into();
    let new_edit = create_edit_control(hwnd, hinstance, wrap)?;
    if let Err(error) = copy_text_to_edit(
        hwnd,
        new_edit,
        &units,
        (selection_start, selection_end),
        modified,
    ) {
        discard_new_edit(new_edit);
        return Err(error);
    }
    if let Err(error) = associate_replacement(hwnd, doc_id, old_edit, new_edit, wrap) {
        discard_new_edit(new_edit);
        return Err(error);
    }

    // SAFETY: `new_edit` is the live replacement control; ShowWindow changes only its visibility.
    let _ = unsafe { ShowWindow(new_edit, SW_SHOWNORMAL) };
    apply_document_zoom(hwnd, doc_id);
    // SAFETY: `old_edit` is no longer associated with any document, so it is destroyed exactly once.
    let _ = unsafe { DestroyWindow(old_edit) };
    // SAFETY: `new_edit` is live; SetFocus takes no pointers and keeps typing in the editor.
    let _ = unsafe { SetFocus(new_edit) };
    Ok(())
}

/// Size the new control and copy the text, selection and modified flag into it. Change
/// notifications are suppressed, because the copy is not an edit by the user.
fn copy_text_to_edit(
    hwnd: HWND,
    edit: HWND,
    units: &[u16],
    selection: (u32, u32),
    modified: bool,
) -> Result<(), String> {
    resize_edit_to_client(hwnd, edit)?;
    let mut text = units.to_vec();
    text.push(0);
    set_suppress_change(hwnd, true)?;
    // SAFETY: `edit` is the live new EDIT control; `text` is a live null-terminated UTF-16
    // buffer that WM_SETTEXT copies. The other messages take integers only and run synchronously.
    let set_result = unsafe {
        let result = SendMessageW(edit, WM_SETTEXT, WPARAM(0), LPARAM(text.as_ptr() as isize));
        let _ = SendMessageW(
            edit,
            EM_SETSEL,
            WPARAM(selection.0 as usize),
            LPARAM(selection.1 as isize),
        );
        let _ = SendMessageW(edit, EM_SETMODIFY, WPARAM(usize::from(modified)), LPARAM(0));
        result
    };
    let _ = set_suppress_change(hwnd, false);
    if set_result.0 == 0 {
        return Err("failed to copy text into the new editor".to_string());
    }
    Ok(())
}

/// Make `new_edit` the control of `doc_id` and retire `old_edit` from the tab map. Only the map is
/// changed here; the old control is destroyed by the caller once the new one is in place.
fn associate_replacement(
    hwnd: HWND,
    doc_id: crate::document::DocumentId,
    old_edit: HWND,
    new_edit: HWND,
    wrap: bool,
) -> Result<(), String> {
    with_state(hwnd, |state| {
        state
            .tabs
            .remove_tab(doc_id)
            .map_err(|error| format!("failed to replace EDIT association: {error}"))?;
        if let Err(error) = state.tabs.add_tab(doc_id, new_edit) {
            let _ = state.tabs.add_tab(doc_id, old_edit);
            return Err(format!("failed to register the new EDIT control: {error}"));
        }
        let document = state
            .app
            .document_mut(doc_id)
            .ok_or_else(|| "the document is no longer open".to_string())?;
        document.set_word_wrap(wrap);
        Ok(())
    })
    .unwrap_or_else(|| Err("window state is not initialized".to_string()))
}

/// Destroy a control that was created for a replacement and is not associated with a document.
fn discard_new_edit(edit: HWND) {
    // SAFETY: `edit` was created by the failed replacement and is not referenced by any document.
    let _ = unsafe { DestroyWindow(edit) };
}

fn edit_selection(edit: HWND) -> (u32, u32) {
    let mut start: u32 = 0;
    let mut end: u32 = 0;
    // SAFETY: `edit` is the live EDIT control; both pointers are valid writable DWORDs for the
    // duration of the synchronous EM_GETSEL call.
    let _ = unsafe {
        SendMessageW(
            edit,
            EM_GETSEL,
            WPARAM(&mut start as *mut u32 as usize),
            LPARAM(&mut end as *mut u32 as isize),
        )
    };
    (start, end)
}

fn edit_is_modified(edit: HWND) -> bool {
    // SAFETY: `edit` is the live EDIT control; EM_GETMODIFY takes no pointers.
    unsafe { SendMessageW(edit, EM_GETMODIFY, WPARAM(0), LPARAM(0)) }.0 != 0
}

/// Show whether word wrap is on for `doc_id` in the View menu.
fn sync_word_wrap_menu(hwnd: HWND, doc_id: crate::document::DocumentId) {
    let Some((wrap, menu_bar)) = with_state(hwnd, |state| {
        state
            .app
            .document(doc_id)
            .map(|document| (document.word_wrap(), state.menu_bar))
    })
    .flatten() else {
        return;
    };
    if menu_bar.0.is_null() {
        return;
    }
    let _ = menu::refresh_word_wrap_check(menu_bar, wrap);
}

/// Insert the local short date and time at the caret, replacing any selection.
/// The insertion is one undoable change, marks the document modified and keeps focus on the EDIT.
fn insert_date_time(hwnd: HWND) {
    let Some(edit) = edit_handle(hwnd) else {
        return;
    };
    let Some(stamp) = clock::local_stamp() else {
        let language = with_state(hwnd, |state| state.settings.language).unwrap_or_default();
        dialogs::show_error_in(
            hwnd,
            crate::i18n::text(language, crate::i18n::Text::CannotReadDateTime),
            language,
        );
        return;
    };
    let text = to_wide_null(&stamp);
    // SAFETY: `edit` is the live EDIT control. EM_REPLACESEL with TRUE in wParam replaces the
    // current selection, or inserts at the caret, and records the change as undoable. lParam
    // points to `text`, a null-terminated UTF-16 buffer that outlives this synchronous call.
    let _ = unsafe {
        SendMessageW(
            edit,
            EM_REPLACESEL,
            WPARAM(1),
            LPARAM(text.as_ptr() as isize),
        )
    };
    // SAFETY: `edit` is live; EM_SETMODIFY takes a boolean in wParam and no pointers. An
    // insertion always changes the document, so the native flag is set explicitly.
    let _ = unsafe { SendMessageW(edit, EM_SETMODIFY, WPARAM(1), LPARAM(0)) };
    handle_edit_change(hwnd, edit);
    // SAFETY: `edit` is a live child window. SetFocus takes no pointers. A failure leaves focus
    // where it is.
    let _ = unsafe { SetFocus(edit) };
}

/// Place the caret at `index` (a UTF-16 position), scroll it into view and focus the EDIT.
fn select_caret_at(edit: HWND, index: usize) {
    // SAFETY: `edit` is the live EDIT control. EM_SETSEL takes integer positions and no pointers;
    // equal start and end place the caret without selecting text.
    let _ = unsafe { SendMessageW(edit, EM_SETSEL, WPARAM(index), LPARAM(index as isize)) };
    // SAFETY: `edit` is live; EM_SCROLLCARET takes no pointers and only scrolls the view.
    let _ = unsafe { SendMessageW(edit, EM_SCROLLCARET, WPARAM(0), LPARAM(0)) };
    // SAFETY: `edit` is a live child window. SetFocus takes no pointers. A failure leaves focus
    // where it is, which is not worth interrupting the user for.
    let _ = unsafe { SetFocus(edit) };
}

/// Select the range `span` in the EDIT and scroll it into view. Focus is not moved, so the find
/// bar keeps the keyboard while the user presses Enter again and again.
fn select_range(edit: HWND, span: find::Span) {
    // SAFETY: `edit` is the live EDIT control. EM_SETSEL takes integer positions and no pointers.
    let _ = unsafe {
        SendMessageW(
            edit,
            EM_SETSEL,
            WPARAM(span.start),
            LPARAM(span.end as isize),
        )
    };
    // SAFETY: `edit` is live; EM_SCROLLCARET takes no pointers and only scrolls the view.
    let _ = unsafe { SendMessageW(edit, EM_SCROLLCARET, WPARAM(0), LPARAM(0)) };
}

fn current_search(hwnd: HWND) -> Option<SearchFields> {
    with_state(hwnd, |state| state.find_bar.fields())
}

fn not_found_text(hwnd: HWND) -> String {
    let language = with_state(hwnd, |state| state.settings.language).unwrap_or_default();
    crate::i18n::text(language, crate::i18n::Text::NotFound).to_string()
}

fn set_find_status(hwnd: HWND, text: &str) {
    let _ = with_state(hwnd, |state| state.find_bar.set_status(text));
}

fn remember_search_in_bar(hwnd: HWND, query: &str) {
    let _ = with_state(hwnd, |state| state.find_bar.remember_search(query));
}

fn search_options(search: &SearchFields) -> find::Options {
    find::Options {
        match_case: search.match_case,
        wrap_around: search.wrap_around,
    }
}

fn utf16_units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Re-place the controls after the bar appeared, disappeared or changed height.
fn relayout(hwnd: HWND) {
    let _ = resize_controls_to_client(hwnd);
}

/// Show the find bar, with the replace row when `expanded`, and focus its search field.
fn show_find_bar(hwnd: HWND, expanded: bool) {
    let Some(bar) = with_state(hwnd, |state| {
        state.find_bar.show(expanded);
        state.find_bar
    }) else {
        return;
    };
    set_find_status(hwnd, "");
    relayout(hwnd);
    bar.focus_query();
}

/// Hide the find bar and give the keyboard back to the document.
fn hide_find_bar(hwnd: HWND) {
    let _ = with_state(hwnd, |state| state.find_bar.hide());
    relayout(hwnd);
    if let Some(edit) = edit_handle(hwnd) {
        // SAFETY: `edit` is a live child window; SetFocus takes no pointers.
        let _ = unsafe { SetFocus(edit) };
    }
}

fn toggle_replace_row(hwnd: HWND) {
    let Some(bar) = with_state(hwnd, |state| {
        state.find_bar.toggle_expanded();
        state.find_bar
    }) else {
        return;
    };
    relayout(hwnd);
    bar.focus_query();
}

/// Keys typed in a find-bar field (see `find_bar_input::field_key`).
pub(crate) fn handle_field_key(hwnd: HWND, key: FieldKey) {
    match key {
        FieldKey::Next => repeat_find(hwnd, Direction::Forward),
        FieldKey::Previous => repeat_find(hwnd, Direction::Backward),
        FieldKey::Close => hide_find_bar(hwnd),
        FieldKey::ShowFind => show_find_bar(hwnd, false),
        FieldKey::ShowReplace => show_find_bar(hwnd, true),
    }
    refresh_status_bar(hwnd);
}

/// Clicks on the find bar's buttons.
fn handle_find_bar_button(hwnd: HWND, button: BarButton) {
    match button {
        BarButton::Next => repeat_find(hwnd, Direction::Forward),
        BarButton::Previous => repeat_find(hwnd, Direction::Backward),
        BarButton::Replace => replace_and_find_next(hwnd),
        BarButton::ReplaceAll => replace_all_in_active(hwnd),
        BarButton::Expand => toggle_replace_row(hwnd),
        BarButton::Close => hide_find_bar(hwnd),
    }
}

/// Find Next, Find Previous, F3 and Shift+F3. With an empty search field the bar opens instead.
fn repeat_find(hwnd: HWND, direction: Direction) {
    let Some(search) = current_search(hwnd) else {
        return;
    };
    if search.find.is_empty() {
        let expanded = with_state(hwnd, |state| state.find_bar.is_expanded()).unwrap_or(false);
        show_find_bar(hwnd, expanded);
    } else {
        find_in_active(hwnd, direction);
    }
}

/// Select the next match of the search from the caret or selection. Shows "Not found" when none is left.
fn find_in_active(hwnd: HWND, direction: Direction) {
    let Some(edit) = edit_handle(hwnd) else {
        return;
    };
    let Some(search) = current_search(hwnd) else {
        return;
    };
    if search.find.is_empty() {
        return;
    }
    remember_search_in_bar(hwnd, &search.find);
    let units = match edit_text_units(edit) {
        Ok(units) => units,
        Err(error) => {
            dialogs::show_error(hwnd, &error);
            return;
        }
    };
    let query = utf16_units(&search.find);
    let (start, end) = edit_selection(edit);
    let anchor = find::Span {
        start: start as usize,
        end: end as usize,
    };
    match find::find(&units, &query, anchor, direction, search_options(&search)) {
        Some(span) => {
            set_find_status(hwnd, "");
            select_range(edit, span);
            refresh_status_bar(hwnd);
        }
        None => set_find_status(hwnd, &not_found_text(hwnd)),
    }
}

/// Replace the selection when it is a match of the search, then select the next match.
fn replace_and_find_next(hwnd: HWND) {
    let Some(edit) = edit_handle(hwnd) else {
        return;
    };
    let Some(search) = current_search(hwnd) else {
        return;
    };
    if search.find.is_empty() {
        return;
    }
    let units = match edit_text_units(edit) {
        Ok(units) => units,
        Err(error) => {
            dialogs::show_error(hwnd, &error);
            return;
        }
    };
    let query = utf16_units(&search.find);
    let replacement = utf16_units(&search.replace);
    let (start, end) = edit_selection(edit);
    let selection = find::Span {
        start: start as usize,
        end: end as usize,
    };
    if find::selection_matches(&units, &query, selection, search_options(&search)) {
        // A match replaced by identical text is not a change, so the document stays unmodified.
        if units[selection.start..selection.end] != replacement[..] {
            replace_text_at_selection(hwnd, edit, &replacement);
        }
    }
    find_in_active(hwnd, Direction::Forward);
}

/// Replace every match of the search in the active document with one undoable edit.
fn replace_all_in_active(hwnd: HWND) {
    let Some(edit) = edit_handle(hwnd) else {
        return;
    };
    let Some(search) = current_search(hwnd) else {
        return;
    };
    if search.find.is_empty() {
        return;
    }
    remember_search_in_bar(hwnd, &search.find);
    let units = match edit_text_units(edit) {
        Ok(units) => units,
        Err(error) => {
            dialogs::show_error(hwnd, &error);
            return;
        }
    };
    let query = utf16_units(&search.find);
    let replacement = utf16_units(&search.replace);
    let Some(result) = find::replace_all(&units, &query, &replacement, search_options(&search))
    else {
        set_find_status(hwnd, &not_found_text(hwnd));
        return;
    };
    let Some(original) = units.get(result.span.start..result.span.end) else {
        return;
    };
    if original == result.text.as_slice() {
        set_find_status(hwnd, "");
        return;
    }
    select_range(edit, result.span);
    replace_text_at_selection(hwnd, edit, &result.text);
    let language = with_state(hwnd, |state| state.settings.language).unwrap_or_default();
    set_find_status(hwnd, &find_bar::replaced_status(result.count, language));
}

/// Replace the EDIT selection with `text` as one undoable change that marks the document modified.
/// Focus is not moved: the replacement is made from the find bar.
fn replace_text_at_selection(hwnd: HWND, edit: HWND, text: &[u16]) {
    let mut buffer = Vec::with_capacity(text.len() + 1);
    buffer.extend_from_slice(text);
    buffer.push(0);
    // SAFETY: `edit` is the live EDIT control. EM_REPLACESEL with TRUE in wParam replaces the
    // current selection and records the change as undoable. lParam points to `buffer`, a
    // null-terminated UTF-16 buffer that outlives this synchronous call.
    let _ = unsafe {
        SendMessageW(
            edit,
            EM_REPLACESEL,
            WPARAM(1),
            LPARAM(buffer.as_ptr() as isize),
        )
    };
    // SAFETY: `edit` is live; EM_SETMODIFY takes a boolean in wParam and no pointers.
    let _ = unsafe { SendMessageW(edit, EM_SETMODIFY, WPARAM(1), LPARAM(0)) };
    handle_edit_change(hwnd, edit);
}

fn delete_word(hwnd: HWND, direction: WordDeleteDirection) {
    let Some(edit) = edit_handle(hwnd) else {
        return;
    };
    let units = match edit_text_units(edit) {
        Ok(units) => units,
        Err(error) => {
            dialogs::show_error(hwnd, &error);
            return;
        }
    };
    let mut start: u32 = 0;
    let mut end: u32 = 0;
    // SAFETY: `edit` is the live EDIT control; both pointer arguments are valid writable DWORDs
    // for the duration of the synchronous EM_GETSEL call.
    let _ = unsafe {
        SendMessageW(
            edit,
            EM_GETSEL,
            WPARAM(&mut start as *mut u32 as usize),
            LPARAM(&mut end as *mut u32 as isize),
        )
    };
    let Some((range_start, range_end)) =
        word_delete_range(&units, start as usize, end as usize, direction)
    else {
        return;
    };
    let empty = [0u16; 1];
    // SAFETY: `edit` is the live EDIT control. EM_SETSEL selects the computed UTF-16 range;
    // EM_REPLACESEL replaces that selection with the live null-terminated empty string `empty`,
    // with wParam TRUE so the native control records the deletion as undoable.
    unsafe {
        let _ = SendMessageW(
            edit,
            EM_SETSEL,
            WPARAM(range_start),
            LPARAM(range_end as isize),
        );
        let _ = SendMessageW(
            edit,
            EM_REPLACESEL,
            WPARAM(1),
            LPARAM(empty.as_ptr() as isize),
        );
    }
}

fn rebuild_native_tabs(hwnd: HWND) -> Result<(), String> {
    refresh_tab_items(hwnd);
    Ok(())
}

fn restore_document_after_close_failure(
    hwnd: HWND,
    _index: usize,
    active_id: Option<crate::document::DocumentId>,
) -> Result<(), String> {
    refresh_tab_items(hwnd);
    if let Some(active_id) = active_id {
        activate_document(hwnd, Some(active_id), active_id)?;
    }
    Ok(())
}

fn close_document_by_id(hwnd: HWND, doc_id: crate::document::DocumentId) {
    let Some((modified, title, language)) = with_state(hwnd, |state| {
        state.app.document(doc_id).map(|document| {
            (
                document.is_modified(),
                document.display_title(state.settings.language),
                state.settings.language,
            )
        })
    })
    .flatten() else {
        return;
    };
    if !confirm_modified_document(
        modified,
        || dialogs::ask_save_changes(hwnd, &title, language),
        || save_document(hwnd, doc_id, false),
    ) {
        return;
    }

    let Some((index, edit, tab_hwnd, active_id)) = with_state(hwnd, |state| {
        let index = state
            .app
            .documents()
            .iter()
            .position(|document| document.id() == Some(doc_id))?;
        Some((
            index,
            state.tabs.get_edit_hwnd(doc_id)?,
            state.tabs.tab_hwnd()?,
            state.app.active_id(),
        ))
    })
    .flatten() else {
        dialogs::show_error(
            hwnd,
            "The document is missing its native tab or EDIT control.",
        );
        return;
    };
    // SAFETY: the tab and EDIT HWNDs are read from live UI-owned state; IsWindow does not
    // mutate either handle and guards the following native operations.
    if !unsafe { IsWindow(tab_hwnd) }.as_bool() || !unsafe { IsWindow(edit) }.as_bool() {
        dialogs::show_error(
            hwnd,
            "The document's tab or EDIT control is no longer a valid window.",
        );
        return;
    }

    // SAFETY: edit is the registered child control for this document.
    if let Err(destroy_error) = unsafe { DestroyWindow(edit) } {
        let restore_result = restore_document_after_close_failure(hwnd, index, active_id);
        match restore_result {
            Ok(()) => dialogs::show_error(
                hwnd,
                &format!("failed to destroy EDIT control; the tab was restored: {destroy_error}"),
            ),
            Err(restore_error) => dialogs::show_error(
                hwnd,
                &format!(
                    "failed to destroy EDIT control: {destroy_error}; tab recovery failed: {restore_error}"
                ),
            ),
        }
        return;
    }

    let close_result = with_state(hwnd, |state| {
        if state.tabs.get_edit_hwnd(doc_id) != Some(edit) || state.app.document(doc_id).is_none() {
            return Err("document/control association changed during close".to_string());
        }
        state
            .tabs
            .remove_tab(doc_id)
            .map_err(|error| format!("failed to remove EDIT association: {error}"))?;
        state
            .app
            .close_by_id(doc_id)
            .ok_or_else(|| "failed to remove document from AppState".to_string())?;
        Ok((state.app.active_id(), state.app.is_empty()))
    });
    let close_result = match close_result {
        Some(Ok(result)) => result,
        Some(Err(error)) => {
            dialogs::show_error(hwnd, &error);
            return;
        }
        None => {
            dialogs::show_error(
                hwnd,
                "Window state is not initialized after closing the EDIT.",
            );
            return;
        }
    };

    let (new_active, is_empty) = close_result;
    if last_document_close_action(is_empty) == LastDocumentCloseAction::PostWindowClose {
        // Closing the last tab closes the window, as Windows Notepad does. The document's own
        // save/discard/cancel answer was already taken above, and no document remains.
        // SAFETY: `hwnd` is the live main window; PostMessageW only queues the message.
        if let Err(error) = unsafe { PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)) } {
            dialogs::show_error(
                hwnd,
                &format!("failed to request the window close: {error}"),
            );
        }
    } else if let Some(active_id) = new_active {
        if let Err(error) = activate_document(hwnd, Some(active_id), active_id) {
            match rebuild_native_tabs(hwnd)
                .and_then(|()| activate_document(hwnd, Some(active_id), active_id))
            {
                Ok(()) => dialogs::show_error(
                    hwnd,
                    &format!("failed to activate the remaining document; selection restored: {error}"),
                ),
                Err(recovery_error) => dialogs::show_error(
                    hwnd,
                    &format!(
                        "failed to activate the remaining document: {error}; recovery failed: {recovery_error}"
                    ),
                ),
            }
        }
    } else {
        dialogs::show_error(hwnd, "No active document remains after closing a tab.");
    }
}

fn close_active_tab(hwnd: HWND) {
    if let Some(doc_id) = with_state(hwnd, |state| state.app.active_id()).flatten() {
        close_document_by_id(hwnd, doc_id);
    }
}

fn select_tab_by_index(hwnd: HWND, index: usize) {
    let doc_id = with_state(hwnd, |state| {
        state
            .app
            .documents()
            .get(index)
            .and_then(|document| document.id())
    })
    .flatten();
    if let Some(doc_id) = doc_id {
        let previous_id = with_state(hwnd, |state| state.app.active_id()).flatten();
        if let Err(error) = activate_document(hwnd, previous_id, doc_id) {
            let recovery = previous_id.map(|previous_id| {
                rebuild_native_tabs(hwnd)
                    .and_then(|()| activate_document(hwnd, Some(previous_id), previous_id))
            });
            match recovery {
                Some(Ok(())) => dialogs::show_error(
                    hwnd,
                    &format!("failed to switch tabs; prior selection restored: {error}"),
                ),
                Some(Err(recovery_error)) => dialogs::show_error(
                    hwnd,
                    &format!("failed to switch tabs: {error}; recovery failed: {recovery_error}"),
                ),
                None => dialogs::show_error(hwnd, &error),
            }
        }
    }
}

/// Copy the current defaults into a document that is about to get a tab.
fn apply_new_document_defaults(hwnd: HWND, mut document: Document) -> Document {
    let _ = with_state(hwnd, |state| {
        state.settings.apply_to_new_document(&mut document)
    });
    document
}

/// Show the Settings dialog. OK applies the new defaults to documents created from now on and
/// saves them; a failed save is reported, but the defaults still apply to this session.
fn open_settings(hwnd: HWND) {
    let Some(current) = with_state(hwnd, |state| state.settings) else {
        return;
    };
    let Some(updated) = dialogs::prompt_settings(hwnd, &current) else {
        return;
    };
    if updated == current {
        return;
    }
    let Some((path, find_bar, menu_bar, menu_bar_hwnd)) = with_state(hwnd, |state| {
        state.settings = updated;
        (
            state.settings_path.clone(),
            state.find_bar,
            state.menu_bar,
            state.menu_bar_hwnd,
        )
    }) else {
        return;
    };
    find_bar.set_language(updated.language);
    // Button labels changed width, so the find bar must be measured again.
    let _ = resize_controls_to_client(hwnd);
    refresh_tab_items(hwnd);
    refresh_title(hwnd);
    refresh_status_bar(hwnd);
    sync_menu_bar_labels(menu_bar_hwnd, updated.language);
    if !menu_bar.0.is_null() {
        if let Err(error) = menu::apply_language(menu_bar, updated.language) {
            dialogs::show_error(hwnd, &error);
        }
    }
    if let Some(path) = path {
        if let Err(error) = settings::save(&path, &updated) {
            dialogs::show_error(
                hwnd,
                &format!("The new defaults apply to this session, but could not be saved: {error}"),
            );
        }
    }
}

/// Register JustNotes as a per-user `.txt` handler, then open the Windows Default Apps page.
/// Windows protects `.txt` defaults, so the user makes the final selection in Settings.
fn set_default_app_for_txt(hwnd: HWND) {
    let exe = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => {
            dialogs::show_error(
                hwnd,
                &format!("Could not locate the JustNotes executable: {error}"),
            );
            return;
        }
    };
    if let Err(error) = association::register_txt(&exe) {
        dialogs::show_error(hwnd, &error);
        return;
    }
    let language = with_state(hwnd, |state| state.settings.language).unwrap_or_default();
    dialogs::show_info(
        hwnd,
        "JustNotes",
        crate::i18n::text(language, crate::i18n::Text::DefaultAppRegistered),
        language,
    );
    if let Err(error) = association::open_default_apps_settings() {
        dialogs::show_error(hwnd, &error);
    }
}

/// Change only the active document's font profile; the saved defaults for future tabs
/// remain untouched.
fn change_active_font(hwnd: HWND) {
    let Some((doc_id, current)) = with_state(hwnd, |state| {
        let doc_id = state.app.active_id()?;
        let current = state.app.document(doc_id)?.font();
        Some((doc_id, current))
    })
    .flatten() else {
        return;
    };
    let Some(font) = dialogs::choose_editor_font(hwnd, current) else {
        return;
    };
    let _ = with_state(hwnd, |state| {
        if let Some(document) = state.app.document_mut(doc_id) {
            document.set_font(Some(font));
        }
    });
    apply_document_zoom(hwnd, doc_id);
}

/// Restore the active document's native EDIT font without changing its content.
fn reset_active_font(hwnd: HWND) {
    let Some(doc_id) = with_state(hwnd, |state| state.app.active_id()).flatten() else {
        return;
    };
    let _ = with_state(hwnd, |state| {
        if let Some(document) = state.app.document_mut(doc_id) {
            document.set_font(None);
        }
    });
    apply_document_zoom(hwnd, doc_id);
}

fn handle_command(hwnd: HWND, command: Command) {
    match command {
        Command::New => new_document(hwnd),
        Command::Settings => open_settings(hwnd),
        Command::SetDefaultApp => set_default_app_for_txt(hwnd),
        Command::ChangeFont => change_active_font(hwnd),
        Command::ResetFont => reset_active_font(hwnd),
        Command::Open => open_document(hwnd),
        Command::Save => {
            let _ = save_active_document(hwnd, false);
        }
        Command::SaveAs => {
            let _ = save_active_document(hwnd, true);
        }
        Command::CloseTab => close_active_tab(hwnd),
        Command::Exit => {
            // SAFETY: `hwnd` is the live main window; PostMessageW queues WM_CLOSE without
            // destroying the window from inside this message handler.
            if let Err(error) = unsafe { PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)) } {
                dialogs::show_error(hwnd, &format!("failed to request window close: {error}"));
            }
        }
        Command::Undo => send_to_edit(hwnd, WM_UNDO),
        // The classic Win32 EDIT control has no redo operation; the menu item is disabled and
        // the Ctrl+Y accelerator is intentionally a no-op.
        Command::Redo => {}
        Command::Cut => send_to_edit(hwnd, WM_CUT),
        Command::Copy => send_to_edit(hwnd, WM_COPY),
        Command::Paste => send_to_edit(hwnd, WM_PASTE),
        Command::SelectAll => select_all(hwnd),
        Command::DeleteNextWord => delete_word(hwnd, WordDeleteDirection::Next),
        Command::DeletePreviousWord => delete_word(hwnd, WordDeleteDirection::Previous),
        Command::GoToLine => go_to_line(hwnd),
        Command::InsertDateTime => insert_date_time(hwnd),
        Command::ZoomIn => change_zoom(hwnd, ZoomLevel::zoom_in),
        Command::ZoomOut => change_zoom(hwnd, ZoomLevel::zoom_out),
        Command::RestoreDefaultZoom => change_zoom(hwnd, ZoomLevel::restore_default),
        Command::ToggleWordWrap => toggle_word_wrap(hwnd),
        Command::Find => show_find_bar(hwnd, false),
        Command::Replace => show_find_bar(hwnd, true),
        Command::FindNext => repeat_find(hwnd, Direction::Forward),
        Command::FindPrevious => repeat_find(hwnd, Direction::Backward),
        Command::ClearRecentFiles => clear_recent_files(hwnd),
        Command::About => {
            let language = with_state(hwnd, |state| state.settings.language).unwrap_or_default();
            dialogs::show_about(hwnd, language);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowCommand {
    EditChanged(HWND),
    Command(Command),
    /// An Open Recent entry, by its index in the history.
    OpenRecent(usize),
    /// A push button of the find bar.
    FindBar(BarButton),
    Unhandled,
}

fn classify_command_message(wparam: WPARAM, lparam: LPARAM) -> WindowCommand {
    let id = wparam.0 & 0xFFFF;
    let notification = ((wparam.0 >> 16) & 0xFFFF) as u32;
    if notification == BN_CLICKED {
        if let Some(button) = find_bar_input::button_for_id(id) {
            return WindowCommand::FindBar(button);
        }
    }
    if notification == EN_CHANGE && id == EDIT_CONTROL_ID && lparam.0 != 0 {
        return WindowCommand::EditChanged(HWND(lparam.0 as *mut c_void));
    }
    // Menu commands carry notification code 0; TranslateAcceleratorW uses code 1.
    if matches!(notification, 0 | 1) {
        if let Some(command) = Command::from_id(id) {
            return WindowCommand::Command(command);
        }
        if let Some(index) = recent::recent_index_from_id(id) {
            return WindowCommand::OpenRecent(index);
        }
    }
    WindowCommand::Unhandled
}

fn handle_command_message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match classify_command_message(wparam, lparam) {
        WindowCommand::EditChanged(edit_hwnd) => {
            handle_edit_change(hwnd, edit_hwnd);
            LRESULT(0)
        }
        WindowCommand::Command(command) => {
            handle_command(hwnd, command);
            refresh_status_bar(hwnd);
            LRESULT(0)
        }
        WindowCommand::OpenRecent(index) => {
            open_recent(hwnd, index);
            LRESULT(0)
        }
        WindowCommand::FindBar(button) => {
            handle_find_bar_button(hwnd, button);
            refresh_status_bar(hwnd);
            LRESULT(0)
        }
        WindowCommand::Unhandled => {
            // SAFETY: `hwnd` is the live window receiving this message; unhandled command
            // notifications are forwarded unchanged to the default window procedure.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Windows supplies the live main-window HWND and message parameters on the UI thread.
    handle_window_message(hwnd, msg, wparam, lparam)
}

fn open_top_menu(hwnd: HWND, index: usize) {
    let Some((menu_bar, menu_bar_hwnd)) =
        with_state(hwnd, |state| (state.menu_bar, state.menu_bar_hwnd))
    else {
        return;
    };
    if menu_bar.0.is_null() {
        return;
    }
    // SAFETY: `menu_bar` is owned by `WindowState` and `index` is 0..=2.
    let submenu = unsafe { GetSubMenu(menu_bar, index as i32) };
    if submenu.0.is_null() {
        return;
    }
    let Some(anchor) = top_bar::menu_popup_anchor(menu_bar_hwnd, index) else {
        return;
    };
    top_bar::set_active_menu_item(menu_bar_hwnd, Some(index));
    // SAFETY: `submenu` is live, `hwnd` receives WM_COMMAND from TrackPopupMenuEx, and
    // `anchor` is in screen coordinates.
    let _ = unsafe {
        TrackPopupMenuEx(
            submenu,
            (TPM_LEFTALIGN | TPM_TOPALIGN).0,
            anchor.x,
            anchor.y,
            hwnd,
            None,
        )
    };
    top_bar::set_active_menu_item(menu_bar_hwnd, None);
}

#[allow(unreachable_patterns, unused_variables, non_snake_case)]
fn handle_window_message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        top_bar::WM_APP_TAB_SELECT => {
            select_tab_by_index(hwnd, wparam.0);
            LRESULT(0)
        }
        top_bar::WM_APP_TAB_CLOSE => {
            let doc_id = with_state(hwnd, |state| {
                state
                    .app
                    .documents()
                    .get(wparam.0)
                    .and_then(|document| document.id())
            })
            .flatten();
            if let Some(doc_id) = doc_id {
                close_document_by_id(hwnd, doc_id);
            }
            LRESULT(0)
        }
        top_bar::WM_APP_NEW_TAB => {
            handle_command(hwnd, Command::New);
            refresh_status_bar(hwnd);
            LRESULT(0)
        }
        top_bar::WM_APP_MENU_OPEN => {
            open_top_menu(hwnd, wparam.0);
            LRESULT(0)
        }
        WM_SYSCHAR => {
            let pressed = char::from_u32(wparam.0 as u32).and_then(|ch| ch.to_uppercase().next());
            let matched = pressed.and_then(|ch| {
                let language =
                    with_state(hwnd, |state| state.settings.language).unwrap_or_default();
                [
                    crate::i18n::Text::MenuFile,
                    crate::i18n::Text::MenuEdit,
                    crate::i18n::Text::MenuView,
                ]
                .into_iter()
                .position(|key| {
                    top_bar::mnemonic_char(crate::i18n::text(language, key)) == Some(ch)
                })
            });
            if let Some(index) = matched {
                open_top_menu(hwnd, index);
                LRESULT(0)
            } else {
                // SAFETY: forward unhandled Alt+key combinations to DefWindowProcW.
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
        // EDIT controls (and the static/disabled variant) ask their parent for text and
        // background colors here. Return the owned class brush, never a temporary GDI object.
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let brush = background_brush(hwnd);
            if !brush.is_invalid() {
                let control = HWND(lparam.0 as *mut c_void);
                let is_status_bar = with_state(hwnd, |state| {
                    state.status_bar_left_hwnd == control || state.status_bar_right_hwnd == control
                })
                .unwrap_or(false);
                if is_status_bar {
                    let hdc = HDC(wparam.0 as *mut c_void);
                    theme::color_status_control(hdc);
                    return LRESULT(theme::solid_brush(hdc, theme::STATUS_BAR_COLOR).0 as isize);
                }
                theme::color_edit_control(HDC(wparam.0 as *mut c_void));
                return LRESULT(brush.0 as isize);
            }
            // SAFETY: `hwnd` is the live window receiving this message; if the class brush is
            // unexpectedly unavailable, let the default procedure provide fallback colors.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_NCHITTEST => {
            // The frame is extended into the client area, so DWM draws the native minimize,
            // maximize and close buttons over the tab row and hit-tests them. DWM only does
            // that when it sees this message first; otherwise every click on the buttons is
            // reported as client area and the buttons never act.
            let mut dwm_result = LRESULT(0);
            // SAFETY: `hwnd`, `wparam` and `lparam` are the values this message was delivered
            // with, and `dwm_result` is a writable LRESULT that DWM fills only when it returns TRUE.
            let handled =
                unsafe { DwmDefWindowProc(hwnd, msg, wparam, lparam, &mut dwm_result) }.as_bool();
            crate::trace::log(|| {
                format!(
                    "WM_NCHITTEST point=({},{}) dwm_handled={handled} dwm_result={} maximized={}",
                    (lparam.0 & 0xFFFF) as i16,
                    ((lparam.0 >> 16) & 0xFFFF) as i16,
                    dwm_result.0,
                    // SAFETY: `hwnd` is the live main window.
                    unsafe { IsZoomed(hwnd) }.as_bool()
                )
            });
            if unsafe { IsZoomed(hwnd) }.as_bool() {
                let mut window = RECT::default();
                // SAFETY: `hwnd` is the live top-level window and `window` is writable.
                let _ = unsafe {
                    windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut window)
                };
                let point_x = (lparam.0 & 0xFFFF) as i16 as i32;
                let point_y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                if let Some(hit) = maximized_caption_hit(
                    point_x,
                    point_y,
                    &window,
                    caption_buttons_width(hwnd),
                    dpi_scale(hwnd, top_bar::TAB_BAR_HEIGHT),
                ) {
                    return hit;
                }
            }
            if handled {
                return dwm_result;
            }
            // SAFETY: `hwnd` is the live window receiving this message; the default procedure
            // classifies the remaining points (borders, caption, client area).
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONUP => {
            crate::trace::log(|| {
                format!(
                    "{} hit=0x{:X}",
                    if msg == WM_NCLBUTTONDOWN {
                        "WM_NCLBUTTONDOWN"
                    } else {
                        "WM_NCLBUTTONUP"
                    },
                    wparam.0
                )
            });
            // SAFETY: `hwnd` is the live window receiving this message; the default procedure
            // performs the caption button action (minimize, maximize/restore, close).
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_NCCALCSIZE => {
            if lparam.0 == 0 {
                return LRESULT(0);
            }
            let dpi = unsafe { GetDpiForWindow(hwnd) };
            let frame_x = unsafe { GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) }
                + unsafe { GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) };
            let frame_y = unsafe { GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) }
                + unsafe { GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) };
            let maximized = unsafe { IsZoomed(hwnd) }.as_bool();
            let adjust = |rect: &mut RECT| {
                // Keep the native resizable frame on the sides and bottom. The top edge
                // becomes client area so the tab row occupies the caption strip below the
                // native buttons; maximized windows are inset on top to stay on-screen.
                rect.left += frame_x;
                rect.right -= frame_x;
                rect.bottom -= frame_y;
                if maximized {
                    // A maximized window's proposed rect extends past the monitor; inset the
                    // top so the extended client area stays on-screen.
                    rect.top += frame_y;
                }
            };
            if wparam.0 != 0 {
                // SAFETY: wParam TRUE means lParam is a live NCCALCSIZE_PARAMS for this
                // message; rgrc[0] receives the adjusted client rectangle.
                let params = unsafe { &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS) };
                adjust(&mut params.rgrc[0]);
            } else {
                // SAFETY: wParam FALSE means lParam is a live RECT for this message, updated
                // in place and returned to the system as the new client rectangle.
                let rect = unsafe { &mut *(lparam.0 as *mut RECT) };
                adjust(rect);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            // SAFETY: `hwnd` is live and `paint` is a writable PAINTSTRUCT; EndPaint matches.
            let hdc = unsafe { BeginPaint(hwnd, &mut paint) };
            if !hdc.is_invalid() {
                let mut client = RECT::default();
                let _ = unsafe { GetClientRect(hwnd, &mut client) };
                let status_height = dpi_scale(hwnd, STATUS_BAR_HEIGHT);
                let separator = dpi_scale(hwnd, 1).max(1);
                let strip = RECT {
                    left: client.left,
                    top: (client.bottom - status_height).max(client.top),
                    right: client.right,
                    bottom: client.bottom,
                };
                theme::fill_solid_rect(hdc, &strip, theme::STATUS_BAR_COLOR);
                let line = RECT {
                    bottom: (strip.top + separator).min(strip.bottom),
                    ..strip
                };
                theme::fill_solid_rect(hdc, &line, theme::BORDER_COLOR);
                // SAFETY: `hdc` came from BeginPaint for `hwnd` and `paint`.
                let _ = unsafe { EndPaint(hwnd, &paint) };
            }
            LRESULT(0)
        }
        WM_SIZE => {
            crate::trace::log(|| {
                format!(
                    "WM_SIZE client={}x{} maximized={}",
                    lparam.0 & 0xFFFF,
                    (lparam.0 >> 16) & 0xFFFF,
                    // SAFETY: `hwnd` is the live main window.
                    unsafe { IsZoomed(hwnd) }.as_bool()
                )
            });
            // A resize failure inside the window procedure cannot be returned to a caller;
            // keep running with the controls at their previous bounds.
            let _ = resize_controls_to_client(hwnd);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            // SAFETY: WM_DPICHANGED supplies a pointer to a suggested RECT valid for the
            // duration of this message. SetWindowPos applies that monitor-adjusted outer rect.
            let suggested = unsafe { &*(lparam.0 as *const RECT) };
            let width = suggested.right - suggested.left;
            let height = suggested.bottom - suggested.top;
            let _ = unsafe {
                SetWindowPos(
                    hwnd,
                    HWND::default(),
                    suggested.left,
                    suggested.top,
                    width,
                    height,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )
            };
            let _ = resize_controls_to_client(hwnd);
            refresh_editor_margins(hwnd);
            extend_caption_frame(hwnd);
            LRESULT(0)
        }
        WM_SETFOCUS => {
            if let Some(edit_hwnd) = edit_handle(hwnd) {
                // SAFETY: `edit_hwnd` is the live child control; SetFocus changes focus on the
                // current UI thread. Failure is non-fatal because the control remains clickable.
                let _ = unsafe { SetFocus(edit_hwnd) };
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if let Some(delta) = ctrl_wheel_delta(wparam) {
                apply_wheel_zoom(hwnd, delta);
                LRESULT(0)
            } else {
                reset_wheel_remainder(hwnd);
                // SAFETY: `hwnd` is the live window receiving this message; without Ctrl the
                // wheel keeps its default handling (propagation/scrolling).
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
        WM_COMMAND => handle_command_message(hwnd, msg, wparam, lparam),
        WM_SYSCOMMAND => {
            crate::trace::log(|| {
                format!(
                    "WM_SYSCOMMAND cmd=0x{:X} maximized={}",
                    wparam.0 & 0xFFF0,
                    // SAFETY: `hwnd` is the live main window.
                    unsafe { IsZoomed(hwnd) }.as_bool()
                )
            });
            // Let DefWindowProcW handle minimize/maximize/close properly;
            // the existing WM_CLOSE handler will run its modified-document check when SC_CLOSE is used.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_CLOSE => {
            crate::trace::log(|| format!("WM_CLOSE hwnd=0x{:X}", hwnd.0 as usize));
            let modified_ids = with_state(hwnd, |state| {
                state
                    .app
                    .documents()
                    .iter()
                    .filter(|document| document.is_modified())
                    .filter_map(|document| document.id())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
            let mut can_close = true;
            for doc_id in modified_ids {
                let (title, language) = with_state(hwnd, |state| {
                    state.app.document(doc_id).map(|document| {
                        (
                            document.display_title(state.settings.language),
                            state.settings.language,
                        )
                    })
                })
                .flatten()
                .unwrap_or_else(|| {
                    let language =
                        with_state(hwnd, |state| state.settings.language).unwrap_or_default();
                    (
                        crate::i18n::text(language, crate::i18n::Text::Untitled).to_string(),
                        language,
                    )
                });
                if !confirm_modified_document(
                    true,
                    || dialogs::ask_save_changes(hwnd, &title, language),
                    || save_document(hwnd, doc_id, false),
                ) {
                    can_close = false;
                    break;
                }
            }
            if can_close {
                // SAFETY: `hwnd` is the live main window; the default WM_CLOSE handling
                // destroys it, which sends WM_DESTROY and posts WM_QUIT.
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            } else {
                LRESULT(0)
            }
        }
        WM_DESTROY => {
            crate::trace::log(|| {
                format!("WM_DESTROY hwnd=0x{:X} PostQuitMessage=0", hwnd.0 as usize)
            });
            save_window_placement(hwnd);
            // SAFETY: No arguments or pointers are needed; PostQuitMessage only posts WM_QUIT
            // to the current UI thread's message queue. Windows destroys the child EDIT
            // control and attached menu automatically as part of destroying the parent window.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        WM_NCDESTROY => {
            crate::trace::log(|| format!("WM_NCDESTROY hwnd=0x{:X}", hwnd.0 as usize));
            // SAFETY: `hwnd` is being destroyed; retrieve and clear the Box pointer stored in
            // GWLP_USERDATA so it is freed exactly once and never used after destruction.
            let raw = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            if raw != 0 {
                // SAFETY: The non-zero value was created by Box::into_raw in set_window_state
                // and is taken back exactly once here.
                drop(unsafe { Box::from_raw(raw as *mut WindowState) });
            }
            // SAFETY: `hwnd` is the live window finishing destruction; default processing
            // completes WM_NCDESTROY.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        _ => {
            // SAFETY: `hwnd` is the live window receiving this message; unhandled messages and
            // parameters are forwarded unchanged to the default window procedure.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        apply_edit_change, classify_command_message, ctrl_wheel_delta, edit_styles_are_exclusive,
        editor_text_rect, last_document_close_action, list_key_replacement, logical_line_range,
        maximized_caption_hit, scale_for_dpi, suggested_save_name, word_delete_range,
        ClickSequence, LastDocumentCloseAction, WindowCommand, WordDeleteDirection,
        EDIT_CONTROL_ID,
    };
    use crate::app::AppState;
    use crate::document::Document;
    use crate::menu::Command;
    use crate::tabs::TabsState;
    use std::path::PathBuf;
    use windows::Win32::Foundation::{LPARAM, RECT, WPARAM};
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_RETURN};
    use windows::Win32::UI::WindowsAndMessaging::EN_CHANGE;

    #[test]
    fn last_document_close_posts_window_close_only_when_empty() {
        assert_eq!(
            last_document_close_action(true),
            LastDocumentCloseAction::PostWindowClose
        );
        assert_eq!(
            last_document_close_action(false),
            LastDocumentCloseAction::KeepWindowOpen
        );
    }

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn list_key_replacement_continues_and_exits_lists() {
        assert_eq!(
            list_key_replacement(&units("- texto\r\n"), 7, VK_RETURN.0 as u32),
            Some((7, 7, "\r\n- ".to_string()))
        );
        assert_eq!(
            list_key_replacement(&units("- "), 2, VK_RETURN.0 as u32),
            Some((0, 2, String::new()))
        );
        assert_eq!(
            list_key_replacement(&units("9. texto"), 8, VK_RETURN.0 as u32),
            Some((8, 8, "\r\n10. ".to_string()))
        );
        assert_eq!(
            list_key_replacement(&units("10. "), 4, VK_RETURN.0 as u32),
            Some((0, 4, String::new()))
        );
    }

    #[test]
    fn list_key_replacement_removes_only_marker_on_backspace() {
        assert_eq!(
            list_key_replacement(&units("- "), 2, VK_BACK.0 as u32),
            Some((0, 2, String::new()))
        );
        assert_eq!(
            list_key_replacement(&units("10. texto"), 4, VK_BACK.0 as u32),
            Some((0, 4, String::new()))
        );
        assert_eq!(
            list_key_replacement(&units("- texto"), 3, VK_BACK.0 as u32),
            None
        );
        assert_eq!(
            list_key_replacement(&units("- texto"), 2, VK_RETURN.0 as u32),
            None
        );
    }

    #[test]
    fn maximized_caption_hit_maps_the_three_buttons() {
        let window = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert_eq!(
            maximized_caption_hit(1785, 10, &window, 138, 38).map(|hit| hit.0),
            Some(8)
        );
        assert_eq!(
            maximized_caption_hit(1831, 10, &window, 138, 38).map(|hit| hit.0),
            Some(9)
        );
        assert_eq!(
            maximized_caption_hit(1900, 10, &window, 138, 38).map(|hit| hit.0),
            Some(20)
        );
        assert!(maximized_caption_hit(1700, 10, &window, 138, 38).is_none());
    }

    fn fake_hwnd(id: usize) -> windows::Win32::Foundation::HWND {
        windows::Win32::Foundation::HWND(std::ptr::without_provenance_mut(id))
    }

    #[test]
    fn edit_change_updates_only_the_document_mapped_to_its_hwnd() {
        let mut app = AppState::new();
        let first = app.add_document(Document::with_path(PathBuf::from("first.txt")));
        let second = app.add_document(Document::with_path(PathBuf::from("second.txt")));
        let first_edit = fake_hwnd(201);
        let second_edit = fake_hwnd(202);
        let mut tabs = TabsState::new();
        tabs.add_tab(first, first_edit).unwrap();
        tabs.add_tab(second, second_edit).unwrap();

        assert_eq!(
            apply_edit_change(&mut app, &tabs, first_edit, true),
            Some((true, false))
        );
        assert!(app.document(first).unwrap().is_modified());
        assert!(!app.document(second).unwrap().is_modified());
        assert_eq!(app.active_id(), Some(second));
    }

    #[test]
    fn edit_change_from_unknown_hwnd_does_not_update_any_document() {
        let mut app = AppState::new();
        let doc = app.add_document(Document::with_path(PathBuf::from("note.txt")));
        let mut tabs = TabsState::new();
        tabs.add_tab(doc, fake_hwnd(201)).unwrap();

        assert_eq!(
            apply_edit_change(&mut app, &tabs, fake_hwnd(999), true),
            None
        );
        assert!(!app.document(doc).unwrap().is_modified());
    }

    #[test]
    fn exclusive_edit_visibility_uses_each_controls_own_visible_style() {
        let active_edit = fake_hwnd(201);
        let inactive_edit = fake_hwnd(202);
        let visible_style = super::WS_VISIBLE.0 as isize;
        let hidden_style = super::WS_CHILD.0 as isize;

        assert!(edit_styles_are_exclusive(
            &[(active_edit, visible_style), (inactive_edit, hidden_style)],
            active_edit
        ));
        assert!(!edit_styles_are_exclusive(
            &[(active_edit, hidden_style), (inactive_edit, visible_style)],
            active_edit
        ));
        assert!(!edit_styles_are_exclusive(
            &[(active_edit, visible_style), (inactive_edit, visible_style)],
            active_edit
        ));
    }

    #[test]
    fn command_message_classification_handles_menu_accelerator_and_edit_notifications() {
        let command_param =
            |command: Command, notification: usize| WPARAM(command.id() | (notification << 16));
        assert_eq!(
            classify_command_message(command_param(Command::Save, 0), LPARAM(0)),
            WindowCommand::Command(Command::Save)
        );
        assert_eq!(
            classify_command_message(command_param(Command::New, 1), LPARAM(0)),
            WindowCommand::Command(Command::New)
        );
        assert_eq!(
            classify_command_message(
                WPARAM(EDIT_CONTROL_ID | ((EN_CHANGE as usize) << 16)),
                LPARAM(201),
            ),
            WindowCommand::EditChanged(fake_hwnd(201))
        );
        assert_eq!(
            classify_command_message(
                WPARAM(EDIT_CONTROL_ID | ((EN_CHANGE as usize) << 16)),
                LPARAM(0),
            ),
            WindowCommand::Unhandled
        );
        assert_eq!(
            classify_command_message(WPARAM(999 | ((EN_CHANGE as usize) << 16)), LPARAM(201)),
            WindowCommand::Unhandled
        );
        assert_eq!(
            classify_command_message(WPARAM(EDIT_CONTROL_ID | (1 << 16)), LPARAM(0)),
            WindowCommand::Unhandled
        );
        assert_eq!(
            classify_command_message(WPARAM(9999), LPARAM(0)),
            WindowCommand::Unhandled
        );
    }

    #[test]
    fn dpi_scaling_uses_96_dpi_as_the_logical_baseline() {
        assert_eq!(scale_for_dpi(34, 96), 34);
        assert_eq!(scale_for_dpi(34, 120), 43);
        assert_eq!(scale_for_dpi(34, 144), 51);
        assert_eq!(scale_for_dpi(26, 192), 52);
        assert_eq!(scale_for_dpi(34, 0), 34);
    }

    #[test]
    fn editor_text_rect_insets_scaled_content_area() {
        let rect = editor_text_rect(800, 600, 96);
        assert_eq!(
            (rect.left, rect.top, rect.right, rect.bottom),
            (14, 10, 786, 590)
        );

        let scaled = editor_text_rect(1000, 750, 120);
        assert_eq!(
            (scaled.left, scaled.top, scaled.right, scaled.bottom),
            (18, 13, 982, 737)
        );

        let tiny = editor_text_rect(8, 4, 96);
        assert_eq!((tiny.left, tiny.top, tiny.right, tiny.bottom), (4, 2, 4, 2));
    }

    #[test]
    fn logical_line_range_selects_full_line_with_its_terminator() {
        let text = units("uno\r\ndos\r\ntres");
        assert_eq!(logical_line_range(&text, 1), (0, 5));
        assert_eq!(logical_line_range(&text, 3), (0, 5));
        assert_eq!(logical_line_range(&text, 4), (0, 5));
        assert_eq!(logical_line_range(&text, 7), (5, 10));
        assert_eq!(logical_line_range(&text, 10), (10, 14));
        assert_eq!(logical_line_range(&text, 14), (10, 14));
        assert_eq!(logical_line_range(&text, 999), (10, 14));
    }

    #[test]
    fn logical_line_range_handles_empty_lines_and_bare_breaks() {
        let text = units("a\r\n\r\nb");
        assert_eq!(logical_line_range(&text, 0), (0, 3));
        assert_eq!(logical_line_range(&text, 3), (3, 5));
        assert_eq!(logical_line_range(&text, 4), (3, 5));
        assert_eq!(logical_line_range(&text, 5), (5, 6));

        let lf = units("a\nb\n");
        assert_eq!(logical_line_range(&lf, 0), (0, 2));
        assert_eq!(logical_line_range(&lf, 1), (0, 2));
        assert_eq!(logical_line_range(&lf, 2), (2, 4));
        assert_eq!(logical_line_range(&lf, 4), (4, 4));
        assert_eq!(logical_line_range(&[], 0), (0, 0));
    }

    #[test]
    fn click_sequence_counts_only_matching_clicks_for_line_selection() {
        let mut sequence = ClickSequence::default();
        assert_eq!(sequence.record(1, (10, 20), 1_000, 500, (4, 4)), 1);
        assert_eq!(sequence.record(1, (12, 22), 1_300, 500, (4, 4)), 2);
        assert_eq!(sequence.record(1, (14, 24), 1_700, 500, (4, 4)), 3);
        assert_eq!(sequence.record(1, (14, 24), 1_800, 500, (4, 4)), 4);
        assert_eq!(sequence.record(1, (30, 24), 1_900, 500, (4, 4)), 1);
        assert_eq!(sequence.record(2, (30, 24), 2_000, 500, (4, 4)), 1);
        assert_eq!(sequence.record(2, (30, 24), 2_600, 500, (4, 4)), 1);
    }

    #[test]
    fn suggested_save_name_cleans_and_adds_extension() {
        assert_eq!(
            suggested_save_name("  Apuntes de seguridad  \r\nresto", "Sin título"),
            "Apuntes de seguridad.txt"
        );
        assert_eq!(
            suggested_save_name("Proyecto: JustNotes", "Sin título"),
            "Proyecto JustNotes.txt"
        );
        assert_eq!(
            suggested_save_name("Documento / pruebas", "Sin título"),
            "Documento pruebas.txt"
        );
        assert_eq!(
            suggested_save_name("Mi documento.txt", "Sin título"),
            "Mi documento.txt"
        );
        assert_eq!(suggested_save_name("", "Sin título"), "Sin título.txt");
        assert_eq!(suggested_save_name("   ", "Sin título"), "Sin título.txt");
        assert_eq!(suggested_save_name("::::", "Sin título"), "Sin título.txt");
        assert_eq!(
            suggested_save_name("Título Español — 日本語", "Sin título"),
            "Título Español — 日本語.txt"
        );
    }

    #[test]
    fn suggested_save_name_limits_long_first_lines() {
        let name = suggested_save_name(&"a".repeat(500), "Sin título");
        assert_eq!(name, format!("{}.txt", "a".repeat(120)));
    }

    #[test]
    fn ctrl_wheel_wparam_identifies_ctrl_and_signed_delta() {
        const CTRL: usize = 0x0008;
        let wheel_param = |ctrl: bool, delta: i16| {
            let flags = if ctrl { CTRL } else { 0 };
            WPARAM(flags | ((delta as u16 as usize) << 16))
        };
        assert_eq!(ctrl_wheel_delta(wheel_param(true, 120)), Some(120));
        assert_eq!(ctrl_wheel_delta(wheel_param(true, -120)), Some(-120));
        assert_eq!(ctrl_wheel_delta(wheel_param(true, 30)), Some(30));
        assert_eq!(ctrl_wheel_delta(wheel_param(false, 120)), None);
        assert_eq!(ctrl_wheel_delta(WPARAM(0)), None);
    }

    #[test]
    fn ctrl_backspace_deletes_previous_word() {
        let text = units("hola mundo");
        assert_eq!(
            word_delete_range(&text, 10, 10, WordDeleteDirection::Previous),
            Some((5, 10))
        );
    }

    #[test]
    fn ctrl_backspace_consumes_trailing_whitespace_and_word() {
        let text = units("hola   ");
        assert_eq!(
            word_delete_range(&text, 7, 7, WordDeleteDirection::Previous),
            Some((0, 7))
        );

        let text = units("uno\tdos\n");
        assert_eq!(
            word_delete_range(&text, text.len(), text.len(), WordDeleteDirection::Previous),
            Some((4, text.len()))
        );
    }

    #[test]
    fn ctrl_delete_deletes_next_word_and_leading_space() {
        let text = units("hola mundo");
        assert_eq!(
            word_delete_range(&text, 4, 4, WordDeleteDirection::Next),
            Some((4, 10))
        );

        let text = units("hola   mundo");
        assert_eq!(
            word_delete_range(&text, 4, 4, WordDeleteDirection::Next),
            Some((4, 12))
        );
    }

    #[test]
    fn word_delete_handles_surrogate_pairs_without_splitting_them() {
        let text = units("hola 😀 mundo");
        assert_eq!(
            word_delete_range(&text, 13, 13, WordDeleteDirection::Previous),
            Some((8, 13))
        );
        assert_eq!(
            word_delete_range(&text, 4, 4, WordDeleteDirection::Next),
            Some((4, 7))
        );
        assert_eq!(
            word_delete_range(&text, 7, 7, WordDeleteDirection::Previous),
            Some((5, 7))
        );
    }

    #[test]
    fn word_delete_at_text_boundaries_does_nothing() {
        let text = units("hola");
        assert_eq!(
            word_delete_range(&text, 0, 0, WordDeleteDirection::Previous),
            None
        );
        assert_eq!(
            word_delete_range(&text, 4, 4, WordDeleteDirection::Next),
            None
        );
        assert_eq!(
            word_delete_range(&text, 0, 0, WordDeleteDirection::Next),
            Some((0, 4))
        );
    }

    #[test]
    fn word_delete_removes_existing_selection_in_either_direction() {
        let text = units("hola mundo");
        assert_eq!(
            word_delete_range(&text, 1, 4, WordDeleteDirection::Next),
            Some((1, 4))
        );
        assert_eq!(
            word_delete_range(&text, 1, 4, WordDeleteDirection::Previous),
            Some((1, 4))
        );
    }
}
