//! Native Win32 main window and EDIT editing surface.

use std::ffi::c_void;
use std::mem::size_of;

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    GetLastError, SetLastError, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WIN32_ERROR, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    DrawTextW, FillRect, GetStockObject, SetBkMode, SetDCBrushColor, SetTextColor, HBRUSH,
    HDC, DC_BRUSH, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE, DT_VCENTER, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    InitCommonControlsEx, EM_EMPTYUNDOBUFFER, EM_GETMODIFY, EM_GETSEL, EM_REPLACESEL,
    EM_SCROLLCARET, EM_SETMODIFY, EM_SETSEL, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX, NMHDR,
    TAB_CONTROL_ITEM_STATE, TCIF_TEXT, TCITEMHEADERA_MASK, TCITEMW, TCM_DELETEALLITEMS,
    TCM_DELETEITEM, TCM_GETCURSEL, TCM_GETITEMCOUNT, TCM_INSERTITEMW, TCM_SETCURSEL, TCN_SELCHANGE,
    TCS_BUTTONS, TCS_FOCUSNEVER, TCS_OWNERDRAWFIXED, TCM_GETITEMW, DRAWITEMSTRUCT,
    ODS_SELECTED,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW, DrawMenuBar,
    GetClassLongPtrW, GetClientRect, GetMenu, GetMessageW, GetWindowLongPtrW, IsWindow,
    LoadCursorW, MoveWindow, PostMessageW, PostQuitMessage, RegisterClassExW, SendMessageW,
    SetMenu, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, TranslateAcceleratorW,
    TranslateMessage, UnregisterClassW, BN_CLICKED, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT,
    EN_CHANGE, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_LEFT, ES_MULTILINE, ES_NOHIDESEL, ES_WANTRETURN,
    GCLP_HBRBACKGROUND, GWLP_USERDATA, GWL_STYLE, HMENU, IDC_ARROW, MSG, SWP_NOACTIVATE,
    SWP_NOZORDER, SW_HIDE, SW_SHOWNORMAL, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND,
    WM_COPY, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_CUT, WM_DESTROY, WM_DPICHANGED, WM_DRAWITEM, WM_GETTEXT,
    WM_GETTEXTLENGTH, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONUP, WM_MOUSEWHEEL, WM_NCDESTROY, WM_NOTIFY,
    WM_ERASEBKGND, WM_PASTE, WM_SETFOCUS, WM_SETFONT, WM_SETTEXT, WM_SIZE, WM_UNDO, WNDCLASSEXW, WNDCLASS_STYLES,
    WS_CHILD, WS_HSCROLL, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use crate::app::{confirm_modified_document, AppState};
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
const NEW_TAB_BUTTON_ID: usize = 102;
const STATUS_BAR_LEFT_CONTROL_ID: usize = 103;
const STATUS_BAR_RIGHT_CONTROL_ID: usize = 104;
/// Win32 STATIC style: align the control's text to its right edge.
const SS_RIGHT_STYLE: u32 = 0x0002;
const STATUS_BAR_HEIGHT: i32 = 26;
/// `MK_CONTROL` from Winuser.h: bit set in the low word of `WM_MOUSEWHEEL` wParam.
const MK_CONTROL_WPARAM: usize = 0x0008;
/// Subclass identifier for the wheel handler installed on every EDIT control.
const EDIT_SUBCLASS_ID: usize = 1;
const TAB_HEIGHT: i32 = 34;
const NEW_TAB_BUTTON_WIDTH: i32 = 36;
const NEW_TAB_BUTTON_GAP: i32 = 6;

const EDIT_STYLE: u32 = WS_CHILD.0
    | WS_VSCROLL.0
    | WS_HSCROLL.0
    | ES_LEFT as u32
    | ES_MULTILINE as u32
    | ES_AUTOVSCROLL as u32
    | ES_AUTOHSCROLL as u32
    | ES_NOHIDESEL as u32
    | ES_WANTRETURN as u32;

struct WindowState {
    app: AppState,
    tabs: TabsState,
    new_tab_button_hwnd: HWND,
    status_bar_left_hwnd: HWND,
    status_bar_right_hwnd: HWND,
    suppress_change: bool,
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
}

/// Run the native JustNotes application until the main window closes.
pub fn run() -> Result<(), String> {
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
        style: WNDCLASS_STYLES(CS_HREDRAW.0 | CS_VREDRAW.0),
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

    let result = create_and_run_window(hinstance);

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

fn create_and_run_window(hinstance: HINSTANCE) -> Result<(), String> {
    let hwnd = create_main_window(hinstance)?;
    let result = setup_and_run_window(hwnd, hinstance);

    match result {
        Ok(()) => Ok(()),
        Err(error) => match destroy_window(hwnd) {
            Ok(()) => Err(error),
            Err(cleanup_error) => Err(format!("{error}; additionally {cleanup_error}")),
        },
    }
}

fn setup_and_run_window(hwnd: HWND, hinstance: HINSTANCE) -> Result<(), String> {
    let accelerators = Accelerators::create()?;
    setup_window(hwnd, hinstance)?;
    run_message_loop(hwnd, &accelerators)
}

fn create_main_window(hinstance: HINSTANCE) -> Result<HWND, String> {
    // SAFETY: Class name and title are static null-terminated UTF-16 literals; the module
    // instance is valid for the process lifetime; parent and menu handles are intentionally
    // null for a top-level window. CreateWindowExW returns a new top-level HWND on success.
    unsafe {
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
    .map_err(|error| format!("failed to create main window: {error}"))
}

fn setup_window(hwnd: HWND, hinstance: HINSTANCE) -> Result<(), String> {
    // SAFETY: `icc` is a live initialized struct; InitCommonControlsEx configures process-wide
    // common controls and is safe to call before creating the tab control.
    let icc = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_TAB_CLASSES,
    };
    if !unsafe { InitCommonControlsEx(&icc) }.as_bool() {
        return Err("failed to initialize the tab common control".to_string());
    }

    let tab_hwnd = create_tab_control(hwnd, hinstance)?;
    let settings_path = settings::default_store_path();
    let settings = settings_path
        .as_deref()
        .map(settings::load)
        .unwrap_or_default();
    let edit_hwnd = create_edit_control(hwnd, hinstance, settings.default_word_wrap)?;
    let new_tab_button_hwnd = create_new_tab_button(hwnd, hinstance)?;
    let (status_bar_left_hwnd, status_bar_right_hwnd) = create_status_bar(hwnd, hinstance)?;
    let find_bar = find_bar::create(hwnd, hinstance, settings.language)?;
    let menu_bar = menu::create_menu_bar()?;
    menu::apply_language(menu_bar, settings.language)?;
    // SAFETY: `hwnd` is the live main window and `menu_bar` is a valid owned menu handle.
    // On success the window owns the menu; on failure ownership remains with this function.
    if let Err(error) = unsafe { SetMenu(hwnd, menu_bar) } {
        // SAFETY: SetMenu failed, so the menu was not attached and is still owned here.
        let _ = unsafe { DestroyMenu(menu_bar) };
        return Err(format!("failed to attach menu bar: {error}"));
    }

    let mut app = AppState::new();
    let doc_id = app
        .try_new_document()
        .ok_or_else(|| "document ID space is exhausted".to_string())?;
    if let Some(document) = app.document_mut(doc_id) {
        settings.apply_to_new_document(document);
    }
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
            new_tab_button_hwnd,
            status_bar_left_hwnd,
            status_bar_right_hwnd,
            suppress_change: false,
            recent,
            recent_path,
            settings_path,
            settings,
            zoom_fonts: ZoomFonts::new(),
            wheel_remainder: 0,
            find_bar,
        }),
    )?;
    sync_recent_menu(hwnd);

    let initial_title = with_state(hwnd, |state| {
        crate::i18n::text(state.settings.language, crate::i18n::Text::Untitled).to_string()
    })
    .ok_or_else(|| "window state is not initialized".to_string())?;
    insert_tab_item(hwnd, 0, &initial_title)?;
    load_edit_text(hwnd, "")?;
    activate_document(hwnd, Some(doc_id), doc_id)?;
    apply_window_title(hwnd)?;
    resize_controls_to_client(hwnd)?;

    // The dark title bar is best effort: unsupported Windows versions keep the native title bar.
    let _ = theme::apply_dark_title_bar(hwnd);

    // SAFETY: `hwnd` is the live main window. ShowWindow returns the previous visibility
    // state, not success/failure, so the result is intentionally not treated as an error.
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNORMAL) };
    Ok(())
}

unsafe extern "system" fn tab_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    _refdata: usize,
) -> LRESULT {
    if msg == WM_ERASEBKGND {
        let mut rect = RECT::default();
        // SAFETY: hwnd is the live tab control and rect is a valid writable RECT.
        let _ = unsafe { GetClientRect(hwnd, &mut rect) };
        let hdc = HDC(wparam.0 as *mut c_void);
        let brush = HBRUSH(unsafe { GetStockObject(DC_BRUSH) }.0);
        // SAFETY: WM_ERASEBKGND supplies a live HDC for this call; DC_BRUSH is a shared stock
        // brush and the rectangle was obtained from the same live control.
        unsafe {
            let _ = SetDCBrushColor(hdc, theme::BACKGROUND_COLOR);
            let _ = FillRect(hdc, &rect, brush);
        }
        return LRESULT(1);
    }

    // SAFETY: hwnd is the live tab control and comctl32 owns the subclass chain.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

fn create_tab_control(parent: HWND, hinstance: HINSTANCE) -> Result<HWND, String> {
    const TAB_STYLE: u32 = WS_CHILD.0 | WS_VISIBLE.0 | TCS_BUTTONS | TCS_OWNERDRAWFIXED | TCS_FOCUSNEVER;
    // SAFETY: `parent` is the live main window; "SysTabControl32" and empty title are valid
    // Win32 class/title strings; the module instance is valid; TAB_CONTROL_ID identifies the
    // control and no creation data is needed.
    let tab = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("SysTabControl32"),
            w!(""),
            WINDOW_STYLE(TAB_STYLE),
            0,
            0,
            0,
            TAB_HEIGHT,
            parent,
            HMENU(std::ptr::without_provenance_mut(TAB_CONTROL_ID)),
            hinstance,
            None,
        )
    }
    .map_err(|error| format!("failed to create native tab control: {error}"))?;
    theme::apply_dark_control(tab);
    // SAFETY: tab is the live common control and tab_subclass_proc has the required SUBCLASSPROC
    // signature. The subclass has no borrowed reference data and is removed with the control.
    if !unsafe { SetWindowSubclass(tab, Some(tab_subclass_proc), 2, 0) }.as_bool() {
        // SAFETY: tab was created above and has not been published in window state.
        let _ = unsafe { DestroyWindow(tab) };
        return Err("failed to install dark tab-strip painting".to_string());
    }
    Ok(tab)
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

unsafe extern "system" fn edit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    uid: usize,
    refdata: usize,
) -> LRESULT {
    if msg == WM_MOUSEWHEEL && uid == EDIT_SUBCLASS_ID && refdata != 0 {
        let main_hwnd = HWND(refdata as *mut c_void);
        if let Some(delta) = ctrl_wheel_delta(wparam) {
            apply_wheel_zoom(main_hwnd, delta);
            return LRESULT(0);
        }
        reset_wheel_remainder(main_hwnd);
    }
    // SAFETY: `hwnd` is the live EDIT control Windows passed to this subclass; comctl32 owns
    // the chain and DefSubclassProc forwards the unchanged parameters to the next procedure.
    let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    if matches!(msg, WM_KEYDOWN | WM_KEYUP | WM_LBUTTONUP | WM_SETFOCUS)
        && uid == EDIT_SUBCLASS_ID
        && refdata != 0
    {
        refresh_status_bar(HWND(refdata as *mut c_void));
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
    let left = create(STATUS_BAR_LEFT_CONTROL_ID, 0)
        .map_err(|error| format!("failed to create left status control: {error}"))?;
    let right = match create(STATUS_BAR_RIGHT_CONTROL_ID, SS_RIGHT_STYLE) {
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

fn create_new_tab_button(parent: HWND, hinstance: HINSTANCE) -> Result<HWND, String> {
    const BS_OWNERDRAW_STYLE: u32 = 0x000B;
    const BUTTON_STYLE: u32 = WS_CHILD.0 | WS_VISIBLE.0 | WS_TABSTOP.0 | BS_OWNERDRAW_STYLE;
    // SAFETY: `parent` is the live main window; "BUTTON" and "+" are static, null-terminated
    // UTF-16 literals; the module instance and unique child-control ID are valid.
    let button = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            w!("+"),
            WINDOW_STYLE(BUTTON_STYLE),
            0,
            0,
            NEW_TAB_BUTTON_WIDTH,
            TAB_HEIGHT,
            parent,
            HMENU(std::ptr::without_provenance_mut(NEW_TAB_BUTTON_ID)),
            hinstance,
            None,
        )
    }
    .map_err(|error| format!("failed to create new-tab button: {error}"))?;
    theme::apply_dark_control(button);
    Ok(button)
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

fn editor_top(hwnd: HWND) -> i32 {
    dpi_scale(hwnd, TAB_HEIGHT) + with_state(hwnd, |state| state.find_bar.height()).unwrap_or(0)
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
        .map_err(|error| format!("failed to size new EDIT control: {error}"))
}

fn resize_controls_to_client(hwnd: HWND) -> Result<(), String> {
    let mut client_rect = RECT::default();
    // SAFETY: `hwnd` is a live window and `client_rect` is a valid writable RECT.
    unsafe { GetClientRect(hwnd, &mut client_rect) }
        .map_err(|error| format!("failed to read main window client area: {error}"))?;

    let width = client_rect.right - client_rect.left;
    let height = client_rect.bottom - client_rect.top;

    let (tab_hwnd, new_tab_button_hwnd, status_bar_left_hwnd, status_bar_right_hwnd, edit_hwnds) =
        with_state(hwnd, |state| {
            (
                state.tabs.tab_hwnd(),
                Some(state.new_tab_button_hwnd),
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
    let (tab_width, _, _) =
        new_tab_bar_layout(width - dpi_scale(hwnd, NEW_TAB_BUTTON_GAP).min(width));
    let tab_height = dpi_scale(hwnd, TAB_HEIGHT);
    let button_width = dpi_scale(hwnd, NEW_TAB_BUTTON_WIDTH).min(width);
    let button_x = (width - button_width).max(0);

    if let Some(tab_hwnd) = tab_hwnd {
        // SAFETY: `tab_hwnd` is a live child control of `hwnd`; dimensions come from the
        // successful client rectangle and place the tab bar across the top.
        unsafe { MoveWindow(tab_hwnd, 0, 0, tab_width, tab_height, true) }
            .map_err(|error| format!("failed to resize tab control: {error}"))?;
    }
    if let Some(button_hwnd) = new_tab_button_hwnd {
        // SAFETY: `button_hwnd` is the live child button of `hwnd`; its position and width are
        // calculated within the client width and align it at the right edge of the tab row.
        unsafe { MoveWindow(button_hwnd, button_x, 0, button_width, tab_height, true) }
            .map_err(|error| format!("failed to resize new-tab button: {error}"))?;
    }
    if let Some(bar) = with_state(hwnd, |state| state.find_bar) {
        bar.layout(width, tab_height);
    }
    let status_height = dpi_scale(hwnd, STATUS_BAR_HEIGHT).min(height.max(0));
    let status_y = (height - status_height).max(0);
    // Keep the left information group in its own area and right-align the document
    // properties in a separate STATIC control. A small inset prevents edge clipping.
    let right_width = (width / 2).max(0);
    let left_width = (width - right_width).max(0);
    if let Some(status_left) = status_bar_left_hwnd {
        // SAFETY: status_left is a live child and its bounds remain within the client area.
        unsafe { MoveWindow(status_left, 0, status_y, left_width, status_height, true) }
            .map_err(|error| format!("failed to resize left status control: {error}"))?;
    }
    if let Some(status_right) = status_bar_right_hwnd {
        // SAFETY: status_right is a live child and occupies the right half of the status row.
        unsafe {
            MoveWindow(
                status_right,
                left_width,
                status_y,
                right_width,
                status_height,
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
    }
    Ok(())
}

fn new_tab_bar_layout(client_width: i32) -> (i32, i32, i32) {
    let width = client_width.max(0);
    let button_width = NEW_TAB_BUTTON_WIDTH.min(width);
    let gap = NEW_TAB_BUTTON_GAP.min(width - button_width);
    let tab_width = width - button_width - gap;
    (tab_width, tab_width + gap, button_width)
}

fn tab_label(document: &crate::document::Document, language: settings::Language) -> String {
    format!(
        "{}{}",
        if document.is_modified() { "*" } else { "" },
        document.display_title(language)
    )
}

fn insert_tab_item(hwnd: HWND, index: usize, label: &str) -> Result<(), String> {
    let tab_hwnd = with_state(hwnd, |state| state.tabs.tab_hwnd())
        .flatten()
        .ok_or_else(|| "tab control is not initialized".to_string())?;
    let native_index = i32::try_from(index).map_err(|_| "too many tabs to insert".to_string())?;
    let mut wide = to_wide_null(label);
    let mut item = TCITEMW {
        mask: TCITEMHEADERA_MASK(TCIF_TEXT.0),
        dwState: TAB_CONTROL_ITEM_STATE(0),
        dwStateMask: TAB_CONTROL_ITEM_STATE(0),
        pszText: PWSTR(wide.as_mut_ptr()),
        cchTextMax: -1,
        iImage: -1,
        lParam: LPARAM(0),
    };
    // SAFETY: `tab_hwnd` is live, `item` and `wide` remain alive for the synchronous call,
    // and TCM_INSERTITEMW copies the tab text.
    let result = unsafe {
        SendMessageW(
            tab_hwnd,
            TCM_INSERTITEMW,
            WPARAM(native_index as usize),
            LPARAM(&mut item as *mut TCITEMW as isize),
        )
    };
    if result.0 < 0 {
        return Err("failed to insert native tab item".to_string());
    }
    Ok(())
}

fn update_tab_item(hwnd: HWND, index: usize, label: &str) -> Result<(), String> {
    let tab_hwnd = with_state(hwnd, |state| state.tabs.tab_hwnd())
        .flatten()
        .ok_or_else(|| "tab control is not initialized".to_string())?;
    let mut wide = to_wide_null(label);
    let mut item = TCITEMW {
        mask: TCITEMHEADERA_MASK(TCIF_TEXT.0),
        dwState: TAB_CONTROL_ITEM_STATE(0),
        dwStateMask: TAB_CONTROL_ITEM_STATE(0),
        pszText: PWSTR(wide.as_mut_ptr()),
        cchTextMax: -1,
        iImage: -1,
        lParam: LPARAM(0),
    };
    // SAFETY: `tab_hwnd` is live and both item/wide buffers remain live for this call.
    let result = unsafe {
        SendMessageW(
            tab_hwnd,
            windows::Win32::UI::Controls::TCM_SETITEMW,
            WPARAM(index),
            LPARAM(&mut item as *mut TCITEMW as isize),
        )
    };
    if result.0 == 0 {
        return Err("failed to update native tab item".to_string());
    }
    Ok(())
}

fn refresh_tab_items(hwnd: HWND) {
    let labels = with_state(hwnd, |state| {
        state
            .app
            .documents()
            .iter()
            .map(|document| tab_label(document, state.settings.language))
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    for (index, label) in labels.iter().enumerate() {
        if let Err(error) = update_tab_item(hwnd, index, label) {
            dialogs::show_error(hwnd, &error);
            break;
        }
    }
}

fn select_native_tab(tab_hwnd: HWND, index: usize) -> Result<(), String> {
    // SAFETY: IsWindow only inspects the HWND obtained from UI-owned state.
    if !unsafe { IsWindow(tab_hwnd) }.as_bool() {
        return Err("tab control is no longer a valid window".to_string());
    }
    // SAFETY: tab_hwnd is live and TCM_SETCURSEL takes no pointer arguments.
    let _ = unsafe { SendMessageW(tab_hwnd, TCM_SETCURSEL, WPARAM(index), LPARAM(0)) };
    // SAFETY: tab_hwnd remains live and TCM_GETCURSEL takes no pointers.
    if unsafe { SendMessageW(tab_hwnd, TCM_GETCURSEL, WPARAM(0), LPARAM(0)) }.0 != index as isize {
        return Err("native tab control rejected the requested selection".to_string());
    }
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
        "{}: {}     {} {}, {} {}",
        crate::i18n::text(language, crate::i18n::Text::StatusCharacters),
        character_count,
        crate::i18n::text(language, crate::i18n::Text::StatusLine),
        line,
        crate::i18n::text(language, crate::i18n::Text::StatusColumn),
        column,
    );
    let right_text = format!("{}%     {}     {}", zoom, encoding_label, eol_label);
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
        dialogs::choose_save_file(hwnd, language)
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

    let path = match existing_path {
        Some(path) if !save_as => path,
        _ => match choose_file_path(hwnd, true) {
            Some(path) => path,
            None => return false,
        },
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
    let control_text = match edit_text(edit) {
        Ok(text) => text,
        Err(error) => {
            dialogs::show_error(hwnd, &error);
            return false;
        }
    };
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
        let restore_error = previous_index.and_then(|previous_index| {
            // SAFETY: the tab handle was obtained from this window's UI state; even if an EDIT
            // handle is invalid, this selection restoration is independently guarded below.
            if !unsafe { IsWindow(tab_hwnd) }.as_bool() {
                return Some("tab control is no longer a valid window".to_string());
            }
            // SAFETY: previous_index comes from the unchanged AppState document order.
            let _ =
                unsafe { SendMessageW(tab_hwnd, TCM_SETCURSEL, WPARAM(previous_index), LPARAM(0)) };
            // SAFETY: TCM_GETCURSEL takes no pointer arguments.
            (unsafe { SendMessageW(tab_hwnd, TCM_GETCURSEL, WPARAM(0), LPARAM(0)) }.0
                != previous_index as isize)
                .then(|| "native tab selection could not be restored".to_string())
        });
        if let Some(restore_error) = restore_error {
            return Err(format!(
                "the selected tab or EDIT control is no longer a valid window; {restore_error}"
            ));
        }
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
        if dialogs::confirm_remove_recent(hwnd, &path.display().to_string()) {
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
    let (labels, language): (Vec<String>, settings::Language) = with_state(hwnd, |state| {
        let labels = state
            .recent
            .paths()
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        (labels, state.settings.language)
    })
    .unwrap_or_default();
    // SAFETY: `hwnd` is the live main window. GetMenu takes no pointers and returns the menu bar
    // that the window owns, or null.
    let menu_bar = unsafe { GetMenu(hwnd) };
    if menu_bar.0.is_null() {
        return;
    }
    if let Err(error) = menu::refresh_recent_menu(menu_bar, &labels, language) {
        dialogs::show_error(hwnd, &error);
    }
    let _ = unsafe { DrawMenuBar(hwnd) };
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
        let Some(text) = dialogs::prompt_line_number(hwnd, total_lines, &input) else {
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
    sync_zoom_menu(hwnd, percent);
    refresh_status_bar(hwnd);
}

/// Refresh the zoom caption in View → Zoom. Errors are ignored: the menu text is informational.
fn sync_zoom_menu(hwnd: HWND, percent: u16) {
    // SAFETY: GetMenu takes no pointers and returns the menu bar owned by the window, or null.
    let menu_bar = unsafe { GetMenu(hwnd) };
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
    let Some(wrap) = with_state(hwnd, |state| {
        state
            .app
            .document(doc_id)
            .map(|document| document.word_wrap())
    })
    .flatten() else {
        return;
    };
    // SAFETY: GetMenu takes no pointers and returns the menu bar owned by the window, or null.
    let menu_bar = unsafe { GetMenu(hwnd) };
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
        dialogs::show_error(hwnd, "Could not read the system date and time.");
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

fn set_find_status(hwnd: HWND, text: &str) {
    let _ = with_state(hwnd, |state| state.find_bar.set_status(text));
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
        None => set_find_status(hwnd, "Not found"),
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
        set_find_status(hwnd, "Not found");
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
    set_find_status(hwnd, "");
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
    let (tab_hwnd, labels, active_index) = with_state(hwnd, |state| {
        let labels = state
            .app
            .documents()
            .iter()
            .map(|document| tab_label(document, state.settings.language))
            .collect::<Vec<_>>();
        let active_index = state.app.active_id().and_then(|active_id| {
            state
                .app
                .documents()
                .iter()
                .position(|document| document.id() == Some(active_id))
        });
        (state.tabs.tab_hwnd(), labels, active_index)
    })
    .ok_or_else(|| "window state is not initialized".to_string())?;
    let tab_hwnd = tab_hwnd.ok_or_else(|| "tab control is not initialized".to_string())?;

    // SAFETY: tab_hwnd is the live tab control; TCM_GETITEMCOUNT takes no pointers.
    let item_count = unsafe { SendMessageW(tab_hwnd, TCM_GETITEMCOUNT, WPARAM(0), LPARAM(0)) };
    // SAFETY: tab_hwnd is live and TCM_DELETEALLITEMS takes no pointers. An already-empty
    // control needs no clearing and some implementations report FALSE for that no-op.
    if item_count.0 > 0
        && unsafe { SendMessageW(tab_hwnd, TCM_DELETEALLITEMS, WPARAM(0), LPARAM(0)) }.0 == 0
    {
        return Err("failed to clear native tabs during recovery".to_string());
    }
    for (index, label) in labels.iter().enumerate() {
        insert_tab_item(hwnd, index, label)?;
    }
    if let Some(active_index) = active_index {
        // SAFETY: tab_hwnd is live and active_index is derived from AppState order.
        let _ = unsafe { SendMessageW(tab_hwnd, TCM_SETCURSEL, WPARAM(active_index), LPARAM(0)) };
        // SAFETY: TCM_GETCURSEL takes no pointer arguments.
        if unsafe { SendMessageW(tab_hwnd, TCM_GETCURSEL, WPARAM(0), LPARAM(0)) }.0
            != active_index as isize
        {
            return Err("failed to restore the active native tab".to_string());
        }
    }
    Ok(())
}

fn restore_document_after_close_failure(
    hwnd: HWND,
    index: usize,
    active_id: Option<crate::document::DocumentId>,
) -> Result<(), String> {
    let restore = match with_state(hwnd, |state| {
        state
            .app
            .documents()
            .get(index)
            .map(|document| tab_label(document, state.settings.language))
    })
    .flatten()
    {
        Some(label) => insert_tab_item(hwnd, index, &label),
        None => rebuild_native_tabs(hwnd),
    };
    if let Err(insert_error) = restore {
        rebuild_native_tabs(hwnd).map_err(|rebuild_error| {
            format!("{insert_error}; additionally failed to rebuild tabs: {rebuild_error}")
        })?;
    }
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

    // TCM_DELETEITEM returns FALSE on failure. Keep the model and HWND mapping untouched
    // unless the native tab item was removed successfully.
    // SAFETY: tab_hwnd is live and index is derived from the current AppState order.
    if unsafe { SendMessageW(tab_hwnd, TCM_DELETEITEM, WPARAM(index), LPARAM(0)) }.0 == 0 {
        dialogs::show_error(hwnd, "The native tab control refused to remove the tab.");
        return;
    }

    // Destroy only after the native item is gone. If this fails, restore the item and retain
    // the document/control association so the user can retry without losing the document.
    // SAFETY: edit is the registered child control whose native tab was just removed.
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
    if is_empty {
        let hinstance = match unsafe { GetModuleHandleW(None) } {
            Ok(instance) => HINSTANCE(instance.0),
            Err(error) => {
                dialogs::show_error(hwnd, &format!("failed to get module handle: {error}"));
                return;
            }
        };
        let _ = add_document_tab(hwnd, hinstance, Document::new());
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

fn handle_tab_selection(hwnd: HWND) {
    let Some(tab_hwnd) = with_state(hwnd, |state| state.tabs.tab_hwnd()).flatten() else {
        return;
    };
    // SAFETY: tab_hwnd is live and TCM_GETCURSEL takes no pointers.
    let result = unsafe { SendMessageW(tab_hwnd, TCM_GETCURSEL, WPARAM(0), LPARAM(0)) };
    if result.0 < 0 {
        return;
    }
    let doc_id = with_state(hwnd, |state| {
        state
            .app
            .documents()
            .get(result.0 as usize)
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
    let Some((path, find_bar)) = with_state(hwnd, |state| {
        state.settings = updated;
        (state.settings_path.clone(), state.find_bar)
    }) else {
        return;
    };
    find_bar.set_language(updated.language);
    refresh_tab_items(hwnd);
    refresh_title(hwnd);
    refresh_status_bar(hwnd);
    let menu_bar = unsafe { GetMenu(hwnd) };
    if !menu_bar.0.is_null() {
        if let Err(error) = menu::apply_language(menu_bar, updated.language) {
            dialogs::show_error(hwnd, &error);
        }
        let _ = unsafe { DrawMenuBar(hwnd) };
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
    if id == NEW_TAB_BUTTON_ID && notification == BN_CLICKED && lparam.0 != 0 {
        return WindowCommand::Command(Command::New);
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

fn draw_owner_draw_item(hwnd: HWND, draw: &DRAWITEMSTRUCT) -> bool {
    if draw.CtlID != TAB_CONTROL_ID as u32 && draw.CtlID != NEW_TAB_BUTTON_ID as u32 {
        return false;
    }

    let hdc = draw.hDC;
    let rect = draw.rcItem;
    let brush = HBRUSH(unsafe { GetStockObject(DC_BRUSH) }.0);
    let is_tab = draw.CtlID == TAB_CONTROL_ID as u32;
    let selected = draw.itemState.0 & ODS_SELECTED.0 != 0;

    let background = if is_tab && selected {
        theme::colorref(0x25, 0x28, 0x30)
    } else if is_tab {
        theme::colorref(0x19, 0x1B, 0x20)
    } else {
        theme::colorref(0x2B, 0x2E, 0x35)
    };

    // SAFETY: DRAWITEMSTRUCT is supplied by Windows for this synchronous owner-draw message.
    // Its HDC and RECT remain valid until the handler returns; DC_BRUSH is a shared stock object.
    unsafe {
        let _ = SetDCBrushColor(hdc, background);
        let _ = FillRect(hdc, &rect, brush);
        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextColor(
            hdc,
            if is_tab && !selected {
                theme::MUTED_TEXT_COLOR
            } else {
                theme::TEXT_COLOR
            },
        );
    }

    if is_tab {
        let tab_hwnd = with_state(hwnd, |state| state.tabs.tab_hwnd()).flatten();
        let Some(tab_hwnd) = tab_hwnd else {
            return true;
        };
        let mut label = [0u16; 256];
        let mut item = TCITEMW {
            mask: TCITEMHEADERA_MASK(TCIF_TEXT.0),
            dwState: TAB_CONTROL_ITEM_STATE(0),
            dwStateMask: TAB_CONTROL_ITEM_STATE(0),
            pszText: PWSTR(label.as_mut_ptr()),
            cchTextMax: label.len() as i32,
            iImage: -1,
            lParam: LPARAM(0),
        };
        // SAFETY: tab_hwnd is the live tab control; item and label are writable and remain alive
        // for the synchronous TCM_GETITEMW call.
        let result = unsafe {
            SendMessageW(
                tab_hwnd,
                TCM_GETITEMW,
                WPARAM(draw.itemID as usize),
                LPARAM(&mut item as *mut TCITEMW as isize),
            )
        };
        if result.0 != 0 {
            let mut text_rect = rect;
            text_rect.left += 12;
            text_rect.right -= 12;
            let text_len = label.iter().position(|unit| *unit == 0).unwrap_or(label.len());
            // SAFETY: label is a writable UTF-16 slice populated by TCM_GETITEMW and text_rect
            // is a local RECT; DrawTextW borrows both only for this synchronous call.
            unsafe {
                let _ = DrawTextW(
                    hdc,
                    &mut label[..text_len],
                    &mut text_rect,
                    DT_SINGLELINE | DT_VCENTER | DT_LEFT | DT_END_ELLIPSIS,
                );
            }
        }

        if selected {
            let accent = HBRUSH(unsafe { GetStockObject(DC_BRUSH) }.0);
            let underline = RECT {
                left: rect.left,
                top: rect.bottom - 2,
                right: rect.right,
                bottom: rect.bottom,
            };
            // SAFETY: same owner-draw HDC/RECT lifetime as above; DC_BRUSH is a stock brush.
            unsafe {
                let _ = SetDCBrushColor(hdc, theme::ACCENT_COLOR);
                let _ = FillRect(hdc, &underline, accent);
            }
        }
    } else {
        let mut text_rect = rect;
        let mut plus = [b'+' as u16];
        // SAFETY: plus and text_rect are writable local buffers valid for this synchronous call.
        unsafe {
            let _ = DrawTextW(
                hdc,
                &mut plus,
                &mut text_rect,
                DT_SINGLELINE | DT_VCENTER | DT_CENTER,
            );
        }
    }
    true
}

fn handle_window_message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_DRAWITEM if lparam.0 != 0 => {
            // SAFETY: WM_DRAWITEM supplies a pointer to a DRAWITEMSTRUCT valid for this message.
            let draw = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
            if draw_owner_draw_item(hwnd, draw) { LRESULT(1) } else { LRESULT(0) }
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
                    theme::color_status_control(HDC(wparam.0 as *mut c_void));
                } else {
                    theme::color_edit_control(HDC(wparam.0 as *mut c_void));
                }
                return LRESULT(brush.0 as isize);
            }
            // SAFETY: `hwnd` is the live window receiving this message; if the class brush is
            // unexpectedly unavailable, let the default procedure provide fallback colors.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_SIZE => {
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
        WM_NOTIFY if lparam.0 != 0 => {
            // SAFETY: non-null lparam points to the NMHDR supplied by the control for WM_NOTIFY.
            let notification = unsafe { &*(lparam.0 as *const NMHDR) };
            let tab_hwnd = with_state(hwnd, |state| state.tabs.tab_hwnd()).flatten();
            if tab_hwnd == Some(notification.hwndFrom)
                && notification.idFrom == TAB_CONTROL_ID
                && notification.code == TCN_SELCHANGE
            {
                handle_tab_selection(hwnd);
                LRESULT(0)
            } else {
                // SAFETY: this notification does not belong to the tab control; preserve normal
                // default handling for any other current or future child notification.
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
        WM_CLOSE => {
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
            // SAFETY: No arguments or pointers are needed; PostQuitMessage only posts WM_QUIT
            // to the current UI thread's message queue. Windows destroys the child EDIT
            // control and attached menu automatically as part of destroying the parent window.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        WM_NCDESTROY => {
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
        new_tab_bar_layout, scale_for_dpi, word_delete_range, WindowCommand, WordDeleteDirection,
        EDIT_CONTROL_ID, NEW_TAB_BUTTON_ID,
    };
    use crate::app::AppState;
    use crate::document::Document;
    use crate::menu::Command;
    use crate::tabs::TabsState;
    use std::path::PathBuf;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::EN_CHANGE;

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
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
    fn new_tab_button_click_routes_to_existing_new_command() {
        assert_eq!(
            classify_command_message(WPARAM(NEW_TAB_BUTTON_ID), LPARAM(201)),
            WindowCommand::Command(Command::New)
        );
        assert_eq!(
            classify_command_message(WPARAM(NEW_TAB_BUTTON_ID | (1 << 16)), LPARAM(201)),
            WindowCommand::Unhandled
        );
        assert_eq!(
            classify_command_message(WPARAM(NEW_TAB_BUTTON_ID), LPARAM(0)),
            WindowCommand::Unhandled
        );
    }

    #[test]
    fn new_tab_bar_layout_reserves_button_space_at_right_edge() {
        assert_eq!(new_tab_bar_layout(800), (758, 764, 36));
        assert_eq!(new_tab_bar_layout(34), (0, 0, 34));
        assert_eq!(new_tab_bar_layout(20), (0, 0, 20));
        assert_eq!(new_tab_bar_layout(0), (0, 0, 0));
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
