//! Native Win32 main window and EDIT editing surface.

use std::ffi::c_void;
use std::mem::size_of;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, SetLastError, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WIN32_ERROR, WPARAM,
};
use windows::Win32::Graphics::Gdi::{HBRUSH, HDC};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClassLongPtrW,
    GetClientRect, GetMessageW, GetWindowLongPtrW, LoadCursorW, MessageBoxW, MoveWindow,
    PostQuitMessage, RegisterClassExW, SetWindowLongPtrW, ShowWindow, TranslateMessage,
    UnregisterClassW, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, ES_AUTOHSCROLL, ES_AUTOVSCROLL,
    ES_LEFT, ES_MULTILINE, ES_WANTRETURN, GCLP_HBRBACKGROUND, GWLP_USERDATA, HICON, HMENU,
    IDC_ARROW, MB_ICONERROR, MB_OK, MESSAGEBOX_STYLE, MSG, SW_SHOWNORMAL, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DESTROY, WM_SETFOCUS, WM_SIZE,
    WNDCLASSEXW, WNDCLASS_STYLES, WS_CHILD, WS_HSCROLL, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    WS_VSCROLL,
};

use crate::theme;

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
    let text = to_wide_null(message);
    let caption = w!("JustNotes");
    let style = MESSAGEBOX_STYLE(MB_OK.0 | MB_ICONERROR.0);
    // SAFETY: `text` is a live null-terminated UTF-16 buffer for the duration of the call,
    // `caption` is a static null-terminated UTF-16 literal, and MessageBoxW does not retain
    // either pointer. This is the last-resort error path, so a failed dialog has no further
    // reporting channel in a GUI-subsystem executable.
    unsafe {
        let _ = MessageBoxW(HWND::default(), PCWSTR(text.as_ptr()), caption, style);
    }
}

/// Convert a Rust string to a null-terminated UTF-16 buffer for Win32 APIs.
fn to_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn create_and_run_window(hinstance: HINSTANCE) -> Result<(), String> {
    let hwnd = create_main_window(hinstance)?;
    let result = setup_window(hwnd, hinstance).and_then(|()| run_message_loop());

    match result {
        Ok(()) => Ok(()),
        Err(error) => match destroy_window(hwnd) {
            Ok(()) => Err(error),
            Err(cleanup_error) => Err(format!("{error}; additionally {cleanup_error}")),
        },
    }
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
    resize_edit_to_client(hwnd, edit_hwnd)?;
    set_edit_handle(hwnd, edit_hwnd)?;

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

fn set_edit_handle(hwnd: HWND, edit_hwnd: HWND) -> Result<(), String> {
    // SAFETY: Both handles are valid windows on this thread. GWLP_USERDATA stores a non-owning
    // child HWND value (not a Rust pointer). SetLastError(0) distinguishes a zero previous value
    // from a failure reported by SetWindowLongPtrW.
    unsafe {
        SetLastError(WIN32_ERROR(0));
        let _previous = SetWindowLongPtrW(hwnd, GWLP_USERDATA, edit_hwnd.0 as isize);
        let last_error = GetLastError();
        if last_error.0 != 0 {
            return Err(format!(
                "failed to store EDIT handle (Win32 error {})",
                last_error.0
            ));
        }
    }
    Ok(())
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

fn run_message_loop() -> Result<(), String> {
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

        // SAFETY: GetMessageW populated `message`; TranslateMessage and DispatchMessageW only
        // read it for the duration of the call. TranslateMessage's result only reports whether
        // a key message was translated, and DispatchMessageW's result is the window's return.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn destroy_window(hwnd: HWND) -> Result<(), String> {
    // SAFETY: `hwnd` is the live main window owned by this thread; DestroyWindow also destroys
    // the child EDIT control automatically.
    unsafe { DestroyWindow(hwnd) }
        .map_err(|error| format!("failed to destroy main window: {error}"))
}

fn edit_handle(hwnd: HWND) -> HWND {
    // SAFETY: `hwnd` is the live main window supplied by Windows to the window procedure;
    // GetWindowLongPtrW only reads the stored non-owning handle value.
    let raw = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
    HWND(raw as *mut c_void)
}

fn background_brush(hwnd: HWND) -> HBRUSH {
    // SAFETY: `hwnd` is the live main window; GCLP_HBRBACKGROUND only reads the class brush
    // registered in run(), which remains alive for the lifetime of the window class.
    let raw = unsafe { GetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND) };
    HBRUSH(raw as *mut c_void)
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
            let edit_hwnd = edit_handle(hwnd);
            if !edit_hwnd.is_invalid() {
                // A resize failure inside the window procedure cannot be returned to a caller;
                // keep running with the EDIT control at its previous bounds.
                let _ = resize_edit_to_client(hwnd, edit_hwnd);
            }
            LRESULT(0)
        }
        WM_SETFOCUS => {
            let edit_hwnd = edit_handle(hwnd);
            if !edit_hwnd.is_invalid() {
                // Focus transfer is best effort: a failure still leaves the control clickable,
                // and SetFocus reports a null previous-focus handle as an error.
                let _ = unsafe { SetFocus(edit_hwnd) };
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: No arguments or pointers are needed; PostQuitMessage only posts WM_QUIT
            // to the current UI thread's message queue. Windows destroys the child EDIT
            // control automatically as part of destroying its parent window.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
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
    use super::to_wide_null;

    #[test]
    fn to_wide_null_encodes_ascii_with_terminator() {
        assert_eq!(
            to_wide_null("JustNotes"),
            vec![0x4A, 0x75, 0x73, 0x74, 0x4E, 0x6F, 0x74, 0x65, 0x73, 0]
        );
    }

    #[test]
    fn to_wide_null_encodes_bmp_and_supplementary_characters() {
        assert_eq!(to_wide_null("ñ😀"), vec![0x00F1, 0xD83D, 0xDE00, 0]);
    }

    #[test]
    fn to_wide_null_encodes_empty_string_as_single_terminator() {
        assert_eq!(to_wide_null(""), vec![0]);
    }
}
