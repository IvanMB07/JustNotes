//! Native Win32 main window and EDIT editing surface.

use std::ffi::c_void;
use std::mem::size_of;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, SetLastError, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WIN32_ERROR, WPARAM,
};
use windows::Win32::Graphics::Gdi::{HBRUSH, HDC};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    EM_EMPTYUNDOBUFFER, EM_GETMODIFY, EM_GETSEL, EM_REPLACESEL, EM_SETMODIFY, EM_SETSEL,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW,
    GetClassLongPtrW, GetClientRect, GetMessageW, GetWindowLongPtrW, LoadCursorW, MoveWindow,
    PostMessageW, PostQuitMessage, RegisterClassExW, SendMessageW, SetMenu, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, TranslateAcceleratorW, TranslateMessage, UnregisterClassW,
    CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, EN_CHANGE, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_LEFT,
    ES_MULTILINE, ES_WANTRETURN, GCLP_HBRBACKGROUND, GWLP_USERDATA, HICON, HMENU, IDC_ARROW, MSG,
    SW_SHOWNORMAL, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_COPY, WM_CTLCOLOREDIT,
    WM_CTLCOLORSTATIC, WM_CUT, WM_DESTROY, WM_GETTEXT, WM_GETTEXTLENGTH, WM_NCDESTROY, WM_PASTE,
    WM_SETFOCUS, WM_SETTEXT, WM_SIZE, WM_UNDO, WNDCLASSEXW, WNDCLASS_STYLES, WS_CHILD, WS_HSCROLL,
    WS_OVERLAPPEDWINDOW, WS_VISIBLE, WS_VSCROLL,
};

use crate::app::{confirm_modified_document, AppState};
use crate::dialogs;
use crate::document::Document;
use crate::file::{read_text_file, write_text_file};
use crate::menu::{self, Accelerators, Command};
use crate::theme;
use crate::win32::to_wide_null;

const WINDOW_CLASS_NAME: PCWSTR = w!("JustNotesMainWindow");
const WINDOW_TITLE: PCWSTR = w!("JustNotes");
const WINDOW_WIDTH: i32 = 800;
const WINDOW_HEIGHT: i32 = 600;
const EDIT_CONTROL_ID: usize = 100;

const EDIT_STYLE: u32 = WS_CHILD.0
    | WS_VISIBLE.0
    | WS_VSCROLL.0
    | WS_HSCROLL.0
    | ES_LEFT as u32
    | ES_MULTILINE as u32
    | ES_AUTOVSCROLL as u32
    | ES_AUTOHSCROLL as u32
    | ES_WANTRETURN as u32;

struct WindowState {
    app: AppState,
    edit_hwnd: HWND,
    suppress_change: bool,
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

    // Kept alive until after UnregisterClassW below; ThemeResources::drop deletes the brush.
    let theme = theme::ThemeResources::new()?;

    let window_class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: WNDCLASS_STYLES(CS_HREDRAW.0 | CS_VREDRAW.0),
        lpfnWndProc: Some(window_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: HICON::default(),
        hCursor: cursor,
        hbrBackground: theme.background_brush(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: WINDOW_CLASS_NAME,
        hIconSm: HICON::default(),
    };

    // SAFETY: `window_class` is fully initialized and remains alive for the call; its WNDPROC,
    // class name, and cursor references are valid. Registration is undone below.
    let atom = unsafe { RegisterClassExW(&window_class) };
    if atom == 0 {
        // Called immediately after RegisterClassExW returned zero.
        let error = windows::core::Error::from_win32();
        return Err(format!("failed to register window class: {error}"));
    }

    let result = create_and_run_window(hinstance);

    // SAFETY: The class was registered above; the message loop has finished, so no windows of
    // this class remain and the class can be safely unregistered.
    let unregister_result = unsafe { UnregisterClassW(WINDOW_CLASS_NAME, hinstance) }
        .map_err(|error| format!("failed to unregister window class: {error}"));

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
    let edit_hwnd = create_edit_control(hwnd, hinstance)?;
    let menu_bar = menu::create_menu_bar()?;
    // SAFETY: `hwnd` is the live main window and `menu_bar` is a valid owned menu handle.
    // On success the window owns the menu; on failure ownership remains with this function.
    if let Err(error) = unsafe { SetMenu(hwnd, menu_bar) } {
        // SAFETY: SetMenu failed, so the menu was not attached and is still owned here.
        let _ = unsafe { DestroyMenu(menu_bar) };
        return Err(format!("failed to attach menu bar: {error}"));
    }

    let mut app = AppState::new();
    app.new_document();
    set_window_state(
        hwnd,
        Box::new(WindowState {
            app,
            edit_hwnd,
            suppress_change: false,
        }),
    )?;

    load_edit_text(hwnd, "")?;
    apply_window_title(hwnd)?;
    resize_edit_to_client(hwnd, edit_hwnd)?;

    // The dark title bar is best effort: unsupported Windows versions keep the native title bar.
    let _ = theme::apply_dark_title_bar(hwnd);

    // SAFETY: `hwnd` is the live main window. ShowWindow returns the previous visibility
    // state, not success/failure, so the result is intentionally not treated as an error.
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNORMAL) };
    Ok(())
}

fn create_edit_control(parent: HWND, hinstance: HINSTANCE) -> Result<HWND, String> {
    // SAFETY: `parent` is the live main window; "EDIT" and the empty title are static
    // null-terminated UTF-16 literals; the module instance is valid; the child control ID is
    // passed as the menu handle; no creation data is needed.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            w!(""),
            WINDOW_STYLE(EDIT_STYLE),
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
    .map_err(|error| format!("failed to create EDIT control: {error}"))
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
    with_state(hwnd, |state| state.edit_hwnd)
}

fn resize_edit_to_client(hwnd: HWND, edit_hwnd: HWND) -> Result<(), String> {
    let mut client_rect = RECT::default();
    // SAFETY: `hwnd` is a live window and `client_rect` is a valid writable RECT.
    unsafe { GetClientRect(hwnd, &mut client_rect) }
        .map_err(|error| format!("failed to read main window client area: {error}"))?;

    let width = client_rect.right - client_rect.left;
    let height = client_rect.bottom - client_rect.top;

    // SAFETY: `edit_hwnd` is the live child control of `hwnd`; dimensions come from a
    // successful GetClientRect and place the control over the full client area.
    unsafe { MoveWindow(edit_hwnd, 0, 0, width, height, true) }
        .map_err(|error| format!("failed to resize EDIT control: {error}"))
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

        // SAFETY: `hwnd` is the live main window, `accelerators` owns a live accelerator table,
        // and GetMessageW populated `message`. TranslateAcceleratorW only reads the message and
        // sends WM_COMMAND on a match; otherwise TranslateMessage and DispatchMessageW process it.
        let translated = unsafe { TranslateAcceleratorW(hwnd, accelerators.handle(), &message) };
        if translated != 0 {
            continue;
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
    let title = with_state(hwnd, |state| state.app.window_title())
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

fn handle_edit_change(hwnd: HWND) {
    let Some((edit, suppress)) = with_state(hwnd, |state| (state.edit_hwnd, state.suppress_change))
    else {
        return;
    };
    if suppress {
        return;
    }
    // SAFETY: `edit` is the live EDIT control; EM_GETMODIFY takes no pointers and returns
    // nonzero when the control's text has changed since the modify flag was cleared.
    let modified = unsafe { SendMessageW(edit, EM_GETMODIFY, WPARAM(0), LPARAM(0)) }.0 != 0;
    let changed = with_state(hwnd, |state| match state.app.active_document_mut() {
        Some(document) if document.is_modified() != modified => {
            document.set_modified(modified);
            true
        }
        _ => false,
    })
    .unwrap_or(false);
    if changed {
        refresh_title(hwnd);
    }
}

fn active_document_modified_and_title(hwnd: HWND) -> Option<(bool, String)> {
    with_state(hwnd, |state| {
        state
            .app
            .active_document()
            .map(|document| (document.is_modified(), document.title()))
    })
    .flatten()
}

/// Confirm whether the active document may be discarded or replaced. If the user chooses Save,
/// continuing requires the save to succeed.
fn confirm_can_replace_active(hwnd: HWND) -> bool {
    let Some((modified, title)) = active_document_modified_and_title(hwnd) else {
        return true;
    };
    confirm_modified_document(
        modified,
        || dialogs::ask_save_changes(hwnd, &title),
        || save_active_document(hwnd, false),
    )
}

fn choose_file_path(hwnd: HWND, save: bool) -> Option<std::path::PathBuf> {
    let result = if save {
        dialogs::choose_save_file(hwnd)
    } else {
        dialogs::choose_open_file(hwnd)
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
    let info = with_state(hwnd, |state| {
        state
            .app
            .active_document()
            .map(|document| (document.path().cloned(), document.encoding()))
    })
    .flatten();
    let Some((existing_path, encoding)) = info else {
        dialogs::show_error(hwnd, "There is no active document to save.");
        return false;
    };

    let path = match existing_path {
        Some(path) if !save_as => path,
        _ => match choose_file_path(hwnd, true) {
            Some(path) => path,
            None => return false,
        },
    };

    let Some(edit) = edit_handle(hwnd) else {
        dialogs::show_error(hwnd, "The editor is not initialized.");
        return false;
    };
    let text = match edit_text(edit) {
        Ok(text) => text,
        Err(error) => {
            dialogs::show_error(hwnd, &error);
            return false;
        }
    };
    if let Err(error) = write_text_file(&path, &text, encoding) {
        dialogs::show_error(hwnd, &error.to_string());
        return false;
    }

    let updated = with_state(hwnd, |state| {
        let Some(document) = state.app.active_document_mut() else {
            return false;
        };
        document.set_content(text);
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
    refresh_title(hwnd);
    true
}

fn new_document(hwnd: HWND) {
    if !confirm_can_replace_active(hwnd) {
        return;
    }
    if let Err(error) = load_edit_text(hwnd, "") {
        dialogs::show_error(hwnd, &error);
        return;
    }
    if with_state(hwnd, |state| {
        state.app.replace_active_document(Document::new());
    })
    .is_none()
    {
        dialogs::show_error(hwnd, "The active document could not be created.");
        return;
    }
    refresh_title(hwnd);
}

fn open_document(hwnd: HWND) {
    if !confirm_can_replace_active(hwnd) {
        return;
    }
    let Some(path) = choose_file_path(hwnd, false) else {
        return;
    };
    let loaded = match read_text_file(&path) {
        Ok(loaded) => loaded,
        Err(error) => {
            dialogs::show_error(hwnd, &error.to_string());
            return;
        }
    };
    if let Err(error) = load_edit_text(hwnd, &loaded.content) {
        dialogs::show_error(hwnd, &error);
        return;
    }
    let document = Document::from_loaded(path, loaded.content, loaded.encoding);
    if with_state(hwnd, |state| {
        state.app.replace_active_document(document);
    })
    .is_none()
    {
        dialogs::show_error(hwnd, "The opened document could not be activated.");
        return;
    }
    refresh_title(hwnd);
}

fn send_to_edit(hwnd: HWND, message: u32) {
    let Some(edit) = edit_handle(hwnd) else {
        return;
    };
    // SAFETY: `edit` is the live EDIT control and these editing messages (undo, cut, copy,
    // paste) take no pointers. The native control performs the operation.
    let _ = unsafe { SendMessageW(edit, message, WPARAM(0), LPARAM(0)) };
}

fn select_all(hwnd: HWND) {
    let Some(edit) = edit_handle(hwnd) else {
        return;
    };
    // SAFETY: `edit` is the live EDIT control. EM_SETSEL takes integer positions and no
    // pointers; 0..-1 selects the entire control text.
    let _ = unsafe { SendMessageW(edit, EM_SETSEL, WPARAM(0), LPARAM(-1)) };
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

fn handle_command(hwnd: HWND, command: Command) {
    match command {
        Command::New => new_document(hwnd),
        Command::Open => open_document(hwnd),
        Command::Save => {
            let _ = save_active_document(hwnd, false);
        }
        Command::SaveAs => {
            let _ = save_active_document(hwnd, true);
        }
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
        Command::About => dialogs::show_about(hwnd),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowCommand {
    EditChanged,
    Command(Command),
    Unhandled,
}

fn classify_command_message(wparam: WPARAM) -> WindowCommand {
    let id = wparam.0 & 0xFFFF;
    let notification = ((wparam.0 >> 16) & 0xFFFF) as u32;
    if notification == EN_CHANGE && id == EDIT_CONTROL_ID {
        return WindowCommand::EditChanged;
    }
    // Menu commands carry notification code 0; TranslateAcceleratorW uses code 1.
    if matches!(notification, 0 | 1) {
        if let Some(command) = Command::from_id(id) {
            return WindowCommand::Command(command);
        }
    }
    WindowCommand::Unhandled
}

fn handle_command_message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match classify_command_message(wparam) {
        WindowCommand::EditChanged => {
            handle_edit_change(hwnd);
            LRESULT(0)
        }
        WindowCommand::Command(command) => {
            handle_command(hwnd, command);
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

fn handle_window_message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // EDIT controls (and the static/disabled variant) ask their parent for text and
        // background colors here. Return the owned class brush, never a temporary GDI object.
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let brush = background_brush(hwnd);
            if !brush.is_invalid() {
                theme::color_edit_control(HDC(wparam.0 as *mut c_void));
                return LRESULT(brush.0 as isize);
            }
            // SAFETY: `hwnd` is the live window receiving this message; if the class brush is
            // unexpectedly unavailable, let the default procedure provide fallback colors.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_SIZE => {
            if let Some(edit_hwnd) = edit_handle(hwnd) {
                if !edit_hwnd.is_invalid() {
                    // A resize failure inside the window procedure cannot be returned to a
                    // caller; keep running with the EDIT control at its previous bounds.
                    let _ = resize_edit_to_client(hwnd, edit_hwnd);
                }
            }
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
        WM_COMMAND => handle_command_message(hwnd, msg, wparam, lparam),
        WM_CLOSE => {
            if confirm_can_replace_active(hwnd) {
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
        classify_command_message, word_delete_range, WindowCommand, WordDeleteDirection,
        EDIT_CONTROL_ID,
    };
    use crate::menu::Command;
    use windows::Win32::Foundation::WPARAM;
    use windows::Win32::UI::WindowsAndMessaging::EN_CHANGE;

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn command_message_classification_handles_menu_accelerator_and_edit_notifications() {
        let command_param =
            |command: Command, notification: usize| WPARAM(command.id() | (notification << 16));
        assert_eq!(
            classify_command_message(command_param(Command::Save, 0)),
            WindowCommand::Command(Command::Save)
        );
        assert_eq!(
            classify_command_message(command_param(Command::New, 1)),
            WindowCommand::Command(Command::New)
        );
        assert_eq!(
            classify_command_message(WPARAM(EDIT_CONTROL_ID | ((EN_CHANGE as usize) << 16))),
            WindowCommand::EditChanged
        );
        assert_eq!(
            classify_command_message(WPARAM(EDIT_CONTROL_ID | (1 << 16))),
            WindowCommand::Unhandled
        );
        assert_eq!(
            classify_command_message(WPARAM(9999)),
            WindowCommand::Unhandled
        );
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
