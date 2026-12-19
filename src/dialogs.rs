//! Native Win32 dialogs used by JustNotes.

use std::ffi::OsString;
use std::mem::size_of;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST,
    OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    OPEN_FILENAME_FLAGS,
};
use windows::Win32::UI::Controls::{
    CheckDlgButton, IsDlgButtonChecked, BST_CHECKED, BST_UNCHECKED,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DialogBoxIndirectParamW, EndDialog, GetDlgItemTextW, GetWindowLongPtrW, MessageBoxW,
    SetDlgItemTextW, SetWindowLongPtrW, DLGTEMPLATE, IDCANCEL, IDNO, IDOK, IDYES, MB_DEFBUTTON2,
    MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO, MB_YESNOCANCEL,
    MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, WINDOW_LONG_PTR_INDEX, WM_COMMAND, WM_INITDIALOG,
};

use crate::app::SaveChoice;
use crate::dialog_template::{
    build_dialog_template, dialog_user_data_offset, DialogItem, DialogSpec, ItemClass, DS_SETFONT,
};
use crate::win32::to_wide_null;

const APP_TITLE: PCWSTR = w!("JustNotes");
const OPEN_TITLE: PCWSTR = w!("Open");
const SAVE_TITLE: PCWSTR = w!("Save As");
const ABOUT_TITLE: PCWSTR = w!("About JustNotes");
const FILE_FILTER: PCWSTR = w!("Text documents (*.txt)\0*.txt\0All files (*.*)\0*.*\0");
const DEFAULT_EXTENSION: PCWSTR = w!("txt");
const DIALOG_FILE_BUFFER_LEN: usize = 32768;

/// Show a blocking error message.
pub fn show_error(owner: HWND, message: &str) {
    let text = to_wide_null(message);
    let style = MESSAGEBOX_STYLE(MB_OK.0 | MB_ICONERROR.0);
    // SAFETY: `owner` is a live window or null for a startup error; `text` is a live
    // null-terminated UTF-16 buffer and `APP_TITLE` is a static literal. MessageBoxW does not
    // retain the pointers. A failed dialog has no further reporting channel in a GUI executable.
    unsafe {
        let _ = MessageBoxW(owner, PCWSTR(text.as_ptr()), APP_TITLE, style);
    }
}

/// Show the About dialog with application name and version.
pub fn show_about(owner: HWND) {
    let message = format!(
        "JustNotes\nVersion {}\n\nA lightweight native Windows text editor.",
        env!("CARGO_PKG_VERSION")
    );
    show_info(owner, ABOUT_TITLE, &message);
}

fn show_info(owner: HWND, caption: PCWSTR, message: &str) {
    let text = to_wide_null(message);
    let style = MESSAGEBOX_STYLE(MB_OK.0 | MB_ICONINFORMATION.0);
    // SAFETY: `owner` is the live main window; `text` is a live null-terminated UTF-16 buffer
    // and `caption` is a static literal. MessageBoxW does not retain either pointer. Failure to
    // show an informational dialog is non-fatal and has no alternative reporting channel.
    unsafe {
        let _ = MessageBoxW(owner, PCWSTR(text.as_ptr()), caption, style);
    }
}

/// Ask whether unsaved changes should be saved, discarded, or kept.
pub fn ask_save_changes(owner: HWND, document_name: &str) -> SaveChoice {
    let message = format!("Save changes to \"{document_name}\" before continuing?");
    let text = to_wide_null(&message);
    let style = MESSAGEBOX_STYLE(MB_YESNOCANCEL.0 | MB_ICONQUESTION.0);
    // SAFETY: `owner` is the live main window; `text` is a live null-terminated UTF-16 buffer
    // and `APP_TITLE` is a static literal. MessageBoxW does not retain the pointers.
    let result = unsafe { MessageBoxW(owner, PCWSTR(text.as_ptr()), APP_TITLE, style) };
    save_choice_from_result(result)
}

/// Ask before normalizing mixed line breaks to `eol_label` on save. The default button is No.
/// Returns `true` only when the user confirms.
pub fn confirm_eol_normalization(owner: HWND, eol_label: &str) -> bool {
    let message = format!(
        "This document has mixed line endings. Saving will convert all of them to {eol_label}. Continue?"
    );
    let text = to_wide_null(&message);
    let style = MESSAGEBOX_STYLE(MB_YESNO.0 | MB_ICONQUESTION.0 | MB_DEFBUTTON2.0);
    // SAFETY: `owner` is the live main window; `text` is a live null-terminated UTF-16 buffer
    // and `APP_TITLE` is a static literal. MessageBoxW does not retain the pointers.
    let result = unsafe { MessageBoxW(owner, PCWSTR(text.as_ptr()), APP_TITLE, style) };
    eol_confirmation_from_result(result)
}

/// Only an explicit Yes confirms the normalization; any other result cancels the save.
fn eol_confirmation_from_result(result: MESSAGEBOX_RESULT) -> bool {
    result == IDYES
}

/// Convert a MessageBox result into the unsaved-changes decision.
/// Unknown results, including closing the prompt, conservatively cancel.
fn save_choice_from_result(result: MESSAGEBOX_RESULT) -> SaveChoice {
    match result {
        IDYES => SaveChoice::Save,
        IDNO => SaveChoice::DontSave,
        _ => SaveChoice::Cancel,
    }
}

/// Show the native Open dialog; `Ok(None)` means the user cancelled.
pub fn choose_open_file(owner: HWND) -> Result<Option<PathBuf>, String> {
    choose_file(owner, false)
}

/// Show the native Save As dialog; `Ok(None)` means the user cancelled.
pub fn choose_save_file(owner: HWND) -> Result<Option<PathBuf>, String> {
    choose_file(owner, true)
}

fn choose_file(owner: HWND, save: bool) -> Result<Option<PathBuf>, String> {
    let mut buffer = vec![0u16; DIALOG_FILE_BUFFER_LEN];
    let flags = if save {
        OPEN_FILENAME_FLAGS(
            OFN_EXPLORER.0
                | OFN_OVERWRITEPROMPT.0
                | OFN_PATHMUSTEXIST.0
                | OFN_HIDEREADONLY.0
                | OFN_NOCHANGEDIR.0,
        )
    } else {
        OPEN_FILENAME_FLAGS(
            OFN_EXPLORER.0
                | OFN_FILEMUSTEXIST.0
                | OFN_PATHMUSTEXIST.0
                | OFN_HIDEREADONLY.0
                | OFN_NOCHANGEDIR.0,
        )
    };
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: FILE_FILTER,
        nFilterIndex: 1,
        lpstrFile: PWSTR(buffer.as_mut_ptr()),
        nMaxFile: buffer.len() as u32,
        lpstrTitle: if save { SAVE_TITLE } else { OPEN_TITLE },
        Flags: flags,
        lpstrDefExt: if save {
            DEFAULT_EXTENSION
        } else {
            PCWSTR::null()
        },
        ..Default::default()
    };

    // SAFETY: `dialog` is fully initialized for the current x64 target and remains alive for
    // the call; its filter, title, extension, and mutable file buffer pointers reference live
    // storage that outlives the call. The common dialog does not retain these pointers.
    let success = unsafe {
        if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    };
    if !success.as_bool() {
        // Called immediately after the common dialog reported cancellation or failure.
        // SAFETY: CommDlgExtendedError takes no pointers and reports the last dialog error.
        let error = unsafe { CommDlgExtendedError() };
        if error.0 == 0 {
            return Ok(None);
        }
        return Err(format!(
            "file dialog failed (common dialog error 0x{:X})",
            error.0
        ));
    }

    let length = buffer
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(buffer.len());
    if length == 0 {
        return Ok(None);
    }
    let path = PathBuf::from(OsString::from_wide(&buffer[..length]));
    Ok(Some(path))
}

// Win32 style values for the Go to Line dialog (from the Windows SDK headers).
const DLG_WS_POPUP: u32 = 0x8000_0000;
const DLG_WS_CHILD: u32 = 0x4000_0000;
const DLG_WS_VISIBLE: u32 = 0x1000_0000;
const DLG_WS_CAPTION: u32 = 0x00C0_0000;
const DLG_WS_SYSMENU: u32 = 0x0008_0000;
const DLG_WS_BORDER: u32 = 0x0080_0000;
const DLG_WS_TABSTOP: u32 = 0x0001_0000;
const DLG_DS_MODALFRAME: u32 = 0x0080;
const DLG_DS_CENTER: u32 = 0x0800;
const DLG_ES_AUTOHSCROLL: u32 = 0x0080;
const DLG_BS_DEFPUSHBUTTON: u32 = 0x0001;
/// Control id of the line number edit field. OK and Cancel use IDOK and IDCANCEL.
const GO_TO_LINE_EDIT_ID: u16 = 100;
/// Enough for any realistic line number; longer input is cut and then rejected as out of range.
const GO_TO_LINE_TEXT_CAPACITY: usize = 64;
const GO_TO_LINE_TITLE: &str = "Go to Line";

const DLG_BS_AUTOCHECKBOX: u32 = 0x0003;
const FIND_TITLE: &str = "Find";
const REPLACE_TITLE: &str = "Replace";
const FIND_EDIT_ID: u16 = 100;
const REPLACE_EDIT_ID: u16 = 101;
const MATCH_CASE_ID: u16 = 102;
const WRAP_AROUND_ID: u16 = 103;
const SEARCH_UP_ID: u16 = 104;
const REPLACE_BUTTON_ID: u16 = 105;
const REPLACE_ALL_BUTTON_ID: u16 = 106;
/// Longest search or replacement text the dialog accepts, in UTF-16 units.
const SEARCH_TEXT_CAPACITY: usize = 512;

/// Shared between the caller and the dialog procedure for one modal prompt.
struct LinePromptState {
    /// Null-terminated text shown in the edit field when the dialog opens.
    initial: Vec<u16>,
    /// The text the user confirmed with OK; `None` when cancelled.
    result: Option<String>,
}

/// Ask whether to remove a Recent Files entry whose file can no longer be found.
/// Returns `true` only for Yes.
pub fn confirm_remove_recent(owner: HWND, path: &str) -> bool {
    let text = to_wide_null(&format!(
        "\"{path}\" could not be found.\n\nRemove it from Recent Files?"
    ));
    let style = MESSAGEBOX_STYLE(MB_YESNO.0 | MB_ICONQUESTION.0);
    // SAFETY: `owner` is the live main window; `text` is a live null-terminated UTF-16 buffer
    // and `APP_TITLE` is a static literal. MessageBoxW does not retain the pointers.
    let result = unsafe { MessageBoxW(owner, PCWSTR(text.as_ptr()), APP_TITLE, style) };
    result == IDYES
}

/// Show the modal Go to Line prompt. Returns the confirmed text, or `None` when cancelled or
/// when the dialog cannot be shown (after reporting the failure).
pub fn prompt_line_number(owner: HWND, total_lines: usize, initial: &str) -> Option<String> {
    let words = build_dialog_template(&go_to_line_spec(total_lines));
    let template = pack_template_words(&words);
    let mut state = LinePromptState {
        initial: to_wide_null(initial),
        result: None,
    };

    // SAFETY: A null module name requests the current executable module, which stays valid for
    // the process lifetime and is not owned by this function.
    let hinstance: HINSTANCE = match unsafe { GetModuleHandleW(None) } {
        Ok(module) => module.into(),
        Err(error) => {
            show_error(
                owner,
                &format!("Could not open the Go to Line dialog: {error}"),
            );
            return None;
        }
    };
    // SAFETY: `template` holds a complete DLGTEMPLATE in 4-byte aligned memory that lives until
    // this modal call returns. `state` also lives until then, and the dialog procedure reaches
    // it only through the init parameter. `owner` is the live main window or null.
    let outcome = unsafe {
        DialogBoxIndirectParamW(
            hinstance,
            template.as_ptr().cast::<DLGTEMPLATE>(),
            owner,
            Some(line_prompt_proc),
            LPARAM(&mut state as *mut LinePromptState as isize),
        )
    };
    if outcome == -1 {
        show_error(owner, "Could not open the Go to Line dialog.");
        return None;
    }
    state.result
}

/// Which Find or Replace dialog to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchDialogMode {
    Find,
    Replace,
}

/// The text and options of the Find and Replace dialogs. The window keeps the last values, so the
/// next dialog and F3 use them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchFields {
    pub find: String,
    pub replace: String,
    pub match_case: bool,
    pub wrap_around: bool,
    /// Find dialog only: search backward instead of forward.
    pub search_up: bool,
}

impl Default for SearchFields {
    /// Wrap around is on, so a search typed at the end of the text still finds earlier matches.
    fn default() -> Self {
        Self {
            find: String::new(),
            replace: String::new(),
            match_case: false,
            wrap_around: true,
            search_up: false,
        }
    }
}

/// The button the user pressed in a Find or Replace dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchAction {
    FindNext,
    Replace,
    ReplaceAll,
}

/// The button pressed and the values in the dialog at that moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchChoice {
    pub action: SearchAction,
    pub fields: SearchFields,
}

/// Shared between the caller and the dialog procedure for one modal Find or Replace call.
struct SearchPromptState {
    mode: SearchDialogMode,
    initial: SearchFields,
    result: Option<SearchChoice>,
}

/// Show the modal Find or Replace dialog, filled with `initial`. Returns the pressed button and
/// the values in the dialog, or `None` when cancelled or when the dialog cannot be shown.
pub fn prompt_search(
    owner: HWND,
    mode: SearchDialogMode,
    initial: &SearchFields,
) -> Option<SearchChoice> {
    let words = build_dialog_template(&search_spec(mode));
    let template = pack_template_words(&words);
    let mut state = SearchPromptState {
        mode,
        initial: initial.clone(),
        result: None,
    };

    // SAFETY: A null module name requests the current executable module, which stays valid for
    // the process lifetime and is not owned by this function.
    let hinstance: HINSTANCE = match unsafe { GetModuleHandleW(None) } {
        Ok(module) => module.into(),
        Err(error) => {
            show_error(owner, &format!("Could not open the Find dialog: {error}"));
            return None;
        }
    };
    // SAFETY: `template` holds a complete DLGTEMPLATE in 4-byte aligned memory that lives until
    // this modal call returns. `state` also lives until then, and the dialog procedure reaches
    // it only through the init parameter. `owner` is the live main window or null.
    let outcome = unsafe {
        DialogBoxIndirectParamW(
            hinstance,
            template.as_ptr().cast::<DLGTEMPLATE>(),
            owner,
            Some(search_prompt_proc),
            LPARAM(&mut state as *mut SearchPromptState as isize),
        )
    };
    if outcome == -1 {
        show_error(owner, "Could not open the Find dialog.");
        return None;
    }
    state.result
}

/// Report that `query` does not occur in the document.
pub fn report_not_found(owner: HWND, query: &str) {
    show_info(owner, APP_TITLE, &format!("Cannot find \"{query}\"."));
}

fn search_spec(mode: SearchDialogMode) -> DialogSpec {
    let is_replace = mode == SearchDialogMode::Replace;
    let edit_style = DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_BORDER | DLG_WS_TABSTOP;
    let check_style = DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP | DLG_BS_AUTOCHECKBOX;
    let button_style = DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP;
    let mut items = vec![
        DialogItem {
            style: DLG_WS_CHILD | DLG_WS_VISIBLE,
            ex_style: 0,
            x: 7,
            y: 8,
            cx: 206,
            cy: 10,
            id: u16::MAX,
            class: ItemClass::Static,
            title: "Fi&nd what:".to_string(),
        },
        DialogItem {
            style: edit_style | DLG_ES_AUTOHSCROLL,
            ex_style: 0,
            x: 7,
            y: 20,
            cx: 206,
            cy: 14,
            id: FIND_EDIT_ID,
            class: ItemClass::Edit,
            title: String::new(),
        },
    ];
    let checks_y = if is_replace { 70 } else { 40 };
    if is_replace {
        items.push(DialogItem {
            style: DLG_WS_CHILD | DLG_WS_VISIBLE,
            ex_style: 0,
            x: 7,
            y: 38,
            cx: 206,
            cy: 10,
            id: u16::MAX,
            class: ItemClass::Static,
            title: "Replace &with:".to_string(),
        });
        items.push(DialogItem {
            style: edit_style | DLG_ES_AUTOHSCROLL,
            ex_style: 0,
            x: 7,
            y: 50,
            cx: 206,
            cy: 14,
            id: REPLACE_EDIT_ID,
            class: ItemClass::Edit,
            title: String::new(),
        });
    }
    items.push(DialogItem {
        style: check_style,
        ex_style: 0,
        x: 7,
        y: checks_y,
        cx: 100,
        cy: 12,
        id: MATCH_CASE_ID,
        class: ItemClass::Button,
        title: "&Match case".to_string(),
    });
    items.push(DialogItem {
        style: check_style,
        ex_style: 0,
        x: 110,
        y: checks_y,
        cx: 100,
        cy: 12,
        id: WRAP_AROUND_ID,
        class: ItemClass::Button,
        title: "&Wrap around".to_string(),
    });
    if !is_replace {
        items.push(DialogItem {
            style: check_style,
            ex_style: 0,
            x: 7,
            y: 56,
            cx: 100,
            cy: 12,
            id: SEARCH_UP_ID,
            class: ItemClass::Button,
            title: "Search &up".to_string(),
        });
    }
    let buttons_y = if is_replace { 90 } else { 74 };
    items.push(DialogItem {
        style: DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP | DLG_BS_DEFPUSHBUTTON,
        ex_style: 0,
        x: 7,
        y: buttons_y,
        cx: 48,
        cy: 14,
        id: IDOK.0 as u16,
        class: ItemClass::Button,
        title: "Find Next".to_string(),
    });
    if is_replace {
        items.push(DialogItem {
            style: button_style,
            ex_style: 0,
            x: 59,
            y: buttons_y,
            cx: 48,
            cy: 14,
            id: REPLACE_BUTTON_ID,
            class: ItemClass::Button,
            title: "Replace".to_string(),
        });
        items.push(DialogItem {
            style: button_style,
            ex_style: 0,
            x: 111,
            y: buttons_y,
            cx: 48,
            cy: 14,
            id: REPLACE_ALL_BUTTON_ID,
            class: ItemClass::Button,
            title: "Replace All".to_string(),
        });
    }
    items.push(DialogItem {
        style: button_style,
        ex_style: 0,
        x: 163,
        y: buttons_y,
        cx: 48,
        cy: 14,
        id: IDCANCEL.0 as u16,
        class: ItemClass::Button,
        title: "Cancel".to_string(),
    });
    DialogSpec {
        style: DLG_WS_POPUP
            | DLG_WS_CAPTION
            | DLG_WS_SYSMENU
            | DLG_DS_MODALFRAME
            | DLG_DS_CENTER
            | DS_SETFONT,
        ex_style: 0,
        x: 0,
        y: 0,
        cx: 220,
        cy: if is_replace { 112 } else { 94 },
        title: if is_replace {
            REPLACE_TITLE
        } else {
            FIND_TITLE
        }
        .to_string(),
        font_size: 8,
        font_name: "MS Shell Dlg".to_string(),
        items,
    }
}

// SAFETY NOTE for the procedure below: it runs only inside DialogBoxIndirectParamW, on the UI
// thread, while `search_prompt_proc`'s caller keeps `SearchPromptState` alive.
unsafe extern "system" fn search_prompt_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    match message {
        WM_INITDIALOG => {
            // SAFETY: `lparam` is the `&mut SearchPromptState` from `prompt_search`, alive for this
            // modal call. A failure leaves the slot unset, and the button path then reports nothing.
            let _ = unsafe {
                SetWindowLongPtrW(
                    hwnd,
                    WINDOW_LONG_PTR_INDEX(dialog_user_data_offset() as i32),
                    lparam.0,
                )
            };
            // SAFETY: same state pointer as above; it is read only, during initialization.
            if let Some(state) = unsafe { (lparam.0 as *const SearchPromptState).as_ref() } {
                set_dialog_text(hwnd, FIND_EDIT_ID, &state.initial.find);
                set_dialog_check(hwnd, MATCH_CASE_ID, state.initial.match_case);
                set_dialog_check(hwnd, WRAP_AROUND_ID, state.initial.wrap_around);
                if state.mode == SearchDialogMode::Replace {
                    set_dialog_text(hwnd, REPLACE_EDIT_ID, &state.initial.replace);
                } else {
                    set_dialog_check(hwnd, SEARCH_UP_ID, state.initial.search_up);
                }
            }
            1
        }
        WM_COMMAND => {
            // The control id is the low word of wParam; the notification code is the high word.
            let id = (wparam.0 & 0xFFFF) as i32;
            let action = if id == IDOK.0 {
                SearchAction::FindNext
            } else if id == i32::from(REPLACE_BUTTON_ID) {
                SearchAction::Replace
            } else if id == i32::from(REPLACE_ALL_BUTTON_ID) {
                SearchAction::ReplaceAll
            } else if id == IDCANCEL.0 {
                // SAFETY: `hwnd` is the dialog that is running. EndDialog only marks it to close.
                let _ = unsafe { EndDialog(hwnd, 0) };
                return 1;
            } else {
                return 0;
            };
            // SAFETY: the user data holds the state pointer stored in WM_INITDIALOG, or 0.
            let raw = unsafe {
                GetWindowLongPtrW(
                    hwnd,
                    WINDOW_LONG_PTR_INDEX(dialog_user_data_offset() as i32),
                )
            } as *mut SearchPromptState;
            // SAFETY: a non-null pointer refers to the live state for this modal call, and nothing
            // else accesses it while the dialog procedure runs on this thread.
            if let Some(state) = unsafe { raw.as_mut() } {
                let mut fields = SearchFields {
                    find: read_dialog_text(hwnd, FIND_EDIT_ID),
                    replace: String::new(),
                    match_case: is_dialog_checked(hwnd, MATCH_CASE_ID),
                    wrap_around: is_dialog_checked(hwnd, WRAP_AROUND_ID),
                    search_up: false,
                };
                if state.mode == SearchDialogMode::Replace {
                    fields.replace = read_dialog_text(hwnd, REPLACE_EDIT_ID);
                } else {
                    fields.search_up = is_dialog_checked(hwnd, SEARCH_UP_ID);
                }
                state.result = Some(SearchChoice { action, fields });
            }
            // SAFETY: as above.
            let _ = unsafe { EndDialog(hwnd, 1) };
            1
        }
        _ => 0,
    }
}

fn set_dialog_text(hwnd: HWND, id: u16, text: &str) {
    let wide = to_wide_null(text);
    // SAFETY: `hwnd` is the dialog being initialized; `wide` is a live null-terminated buffer.
    // A failure only leaves the field empty.
    let _ = unsafe { SetDlgItemTextW(hwnd, i32::from(id), PCWSTR(wide.as_ptr())) };
}

fn read_dialog_text(hwnd: HWND, id: u16) -> String {
    let mut buffer = [0u16; SEARCH_TEXT_CAPACITY];
    // SAFETY: `buffer` is live and GetDlgItemTextW writes at most its length, including the
    // terminator. A failure yields an empty text.
    let copied = unsafe { GetDlgItemTextW(hwnd, i32::from(id), &mut buffer[..]) } as usize;
    String::from_utf16_lossy(&buffer[..copied.min(buffer.len())])
}

fn set_dialog_check(hwnd: HWND, id: u16, checked: bool) {
    let state = if checked { BST_CHECKED } else { BST_UNCHECKED };
    // SAFETY: `hwnd` is the dialog being initialized and `id` names one of its check boxes.
    let _ = unsafe { CheckDlgButton(hwnd, i32::from(id), state) };
}

fn is_dialog_checked(hwnd: HWND, id: u16) -> bool {
    // SAFETY: `hwnd` is the running dialog; IsDlgButtonChecked takes no pointers.
    let checked = unsafe { IsDlgButtonChecked(hwnd, i32::from(id)) };
    checked != 0
}

fn go_to_line_spec(total_lines: usize) -> DialogSpec {
    let edit_style = DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_BORDER | DLG_WS_TABSTOP;
    DialogSpec {
        style: DLG_WS_POPUP
            | DLG_WS_CAPTION
            | DLG_WS_SYSMENU
            | DLG_DS_MODALFRAME
            | DLG_DS_CENTER
            | DS_SETFONT,
        ex_style: 0,
        x: 0,
        y: 0,
        cx: 190,
        cy: 62,
        title: GO_TO_LINE_TITLE.to_string(),
        font_size: 8,
        font_name: "MS Shell Dlg".to_string(),
        items: vec![
            DialogItem {
                style: DLG_WS_CHILD | DLG_WS_VISIBLE,
                ex_style: 0,
                x: 7,
                y: 8,
                cx: 176,
                cy: 10,
                id: u16::MAX,
                class: ItemClass::Static,
                title: format!("Line number (1 to {total_lines}):"),
            },
            DialogItem {
                style: edit_style | DLG_ES_AUTOHSCROLL,
                ex_style: 0,
                x: 7,
                y: 22,
                cx: 176,
                cy: 14,
                id: GO_TO_LINE_EDIT_ID,
                class: ItemClass::Edit,
                title: String::new(),
            },
            DialogItem {
                style: DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP | DLG_BS_DEFPUSHBUTTON,
                ex_style: 0,
                x: 80,
                y: 44,
                cx: 50,
                cy: 14,
                id: IDOK.0 as u16,
                class: ItemClass::Button,
                title: "OK".to_string(),
            },
            DialogItem {
                style: DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP,
                ex_style: 0,
                x: 134,
                y: 44,
                cx: 50,
                cy: 14,
                id: IDCANCEL.0 as u16,
                class: ItemClass::Button,
                title: "Cancel".to_string(),
            },
        ],
    }
}

/// Pack 16-bit template words into 32-bit units so the buffer is 4-byte aligned.
/// Words are stored low first, which matches the in-memory layout of little-endian Windows
/// on x64 that DLGTEMPLATE expects.
fn pack_template_words(words: &[u16]) -> Vec<u32> {
    words
        .chunks(2)
        .map(|pair| {
            let low = u32::from(pair[0]);
            let high = pair.get(1).copied().map_or(0, u32::from);
            low | (high << 16)
        })
        .collect()
}

/// Dialog procedure for the Go to Line prompt.
///
/// # Safety
/// Called by the system only while `prompt_line_number` runs `DialogBoxIndirectParamW`, which
/// is the sole caller and keeps the state alive for that call.
unsafe extern "system" fn line_prompt_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    match message {
        WM_INITDIALOG => {
            // SAFETY: `lparam` is the `&mut LinePromptState` from `prompt_line_number`, alive for
            // this modal call. Storing it in the dialog's user data lets later messages find it.
            // A failure leaves the slot unset, and the OK path then reports no result.
            let _ = unsafe {
                SetWindowLongPtrW(
                    hwnd,
                    WINDOW_LONG_PTR_INDEX(dialog_user_data_offset() as i32),
                    lparam.0,
                )
            };
            // SAFETY: same state pointer as above; `initial` is null-terminated and owned by it.
            if let Some(state) = unsafe { (lparam.0 as *const LinePromptState).as_ref() } {
                // SAFETY: `hwnd` is the dialog being initialized and `initial` stays alive.
                // A failure here only leaves the field empty.
                let _ = unsafe {
                    SetDlgItemTextW(
                        hwnd,
                        i32::from(GO_TO_LINE_EDIT_ID),
                        PCWSTR(state.initial.as_ptr()),
                    )
                };
            }
            1
        }
        WM_COMMAND => {
            // The control id is the low word of wParam; the notification code is the high word.
            let id = (wparam.0 & 0xFFFF) as i32;
            if id == IDOK.0 {
                // SAFETY: the user data holds the state pointer stored in WM_INITDIALOG, or 0.
                let raw = unsafe {
                    GetWindowLongPtrW(
                        hwnd,
                        WINDOW_LONG_PTR_INDEX(dialog_user_data_offset() as i32),
                    )
                } as *mut LinePromptState;
                // SAFETY: a non-null pointer refers to the live state for this modal call, and
                // nothing else accesses it while the dialog procedure runs on this thread.
                if let Some(state) = unsafe { raw.as_mut() } {
                    let mut buffer = [0u16; GO_TO_LINE_TEXT_CAPACITY];
                    // SAFETY: `buffer` is live and GetDlgItemTextW writes at most its length,
                    // including the terminator. A failure yields an empty result.
                    let copied = unsafe {
                        GetDlgItemTextW(hwnd, i32::from(GO_TO_LINE_EDIT_ID), &mut buffer[..])
                    } as usize;
                    state.result = Some(String::from_utf16_lossy(
                        &buffer[..copied.min(buffer.len())],
                    ));
                }
                // SAFETY: `hwnd` is the dialog that is running. EndDialog only marks it to close.
                let _ = unsafe { EndDialog(hwnd, 1) };
                1
            } else if id == IDCANCEL.0 {
                // SAFETY: as above.
                let _ = unsafe { EndDialog(hwnd, 0) };
                1
            } else {
                0
            }
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{eol_confirmation_from_result, save_choice_from_result};
    use crate::app::SaveChoice;
    use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDNO, IDYES, MESSAGEBOX_RESULT};

    #[test]
    fn eol_confirmation_requires_an_explicit_yes() {
        assert!(eol_confirmation_from_result(IDYES));
        assert!(!eol_confirmation_from_result(IDNO));
        assert!(!eol_confirmation_from_result(IDCANCEL));
        assert!(!eol_confirmation_from_result(MESSAGEBOX_RESULT(0)));
    }

    #[test]
    fn save_choice_maps_yes_no_cancel_and_unknown_results() {
        assert_eq!(save_choice_from_result(IDYES), SaveChoice::Save);
        assert_eq!(save_choice_from_result(IDNO), SaveChoice::DontSave);
        assert_eq!(save_choice_from_result(IDCANCEL), SaveChoice::Cancel);
        assert_eq!(
            save_choice_from_result(MESSAGEBOX_RESULT(0)),
            SaveChoice::Cancel
        );
    }
}
