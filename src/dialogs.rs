//! Native Win32 dialogs used by JustNotes.

use std::ffi::OsString;
use std::mem::size_of;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr::null_mut;

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, DeleteObject, DEFAULT_CHARSET, HFONT, HGDIOBJ, LOGFONTW,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{
    ChooseFontW, CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, CF_FORCEFONTEXIST,
    CF_INITTOLOGFONTSTRUCT, CF_LIMITSIZE, CF_NOSTYLESEL, CF_SCREENFONTS, CHOOSEFONTW,
    CHOOSEFONT_FLAGS, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW, OPEN_FILENAME_FLAGS,
};
use windows::Win32::UI::Controls::{
    CheckDlgButton, IsDlgButtonChecked, BST_CHECKED, BST_UNCHECKED,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetDlgItemTextW, GetWindowLongPtrW,
    MessageBoxW, SendMessageW, SetDlgItemTextW, SetWindowLongPtrW, DLGTEMPLATE, IDCANCEL, IDNO,
    IDOK, IDYES, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO,
    MB_YESNOCANCEL, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, WINDOW_LONG_PTR_INDEX, WM_COMMAND,
    WM_INITDIALOG, WM_SETFONT,
};

use crate::app::SaveChoice;
use crate::dialog_template::{
    build_dialog_template, dialog_user_data_offset, DialogItem, DialogSpec, ItemClass, DS_SETFONT,
};
use crate::font::EditorFont;
use crate::i18n::{self, Text};
use crate::settings::{self, Language, Settings};
use crate::win32::to_wide_null;

const APP_TITLE: PCWSTR = w!("JustNotes");
const DEFAULT_EXTENSION: PCWSTR = w!("txt");
const DIALOG_FILE_BUFFER_LEN: usize = 32768;

/// Display the native Windows font picker. Only the family and integer point size are retained;
/// style and effects are deliberately fixed to normal text.
pub fn choose_editor_font(owner: HWND, current: Option<EditorFont>) -> Option<EditorFont> {
    let mut logfont = LOGFONTW {
        lfWeight: 400,
        lfCharSet: DEFAULT_CHARSET,
        ..LOGFONTW::default()
    };
    let initial = current.unwrap_or_else(|| EditorFont::new("Arial", 10).expect("valid fallback"));
    for (slot, unit) in logfont
        .lfFaceName
        .iter_mut()
        .zip(initial.family().encode_utf16())
    {
        *slot = unit;
    }
    logfont.lfHeight = initial.font_height(96);
    let mut dialog = CHOOSEFONTW {
        lStructSize: size_of::<CHOOSEFONTW>() as u32,
        hwndOwner: owner,
        lpLogFont: &mut logfont,
        iPointSize: i32::from(initial.size_pt()) * 10,
        Flags: CHOOSEFONT_FLAGS(
            CF_SCREENFONTS.0
                | CF_INITTOLOGFONTSTRUCT.0
                | CF_FORCEFONTEXIST.0
                | CF_LIMITSIZE.0
                | CF_NOSTYLESEL.0,
        ),
        nSizeMin: 6,
        nSizeMax: 72,
        ..Default::default()
    };

    // SAFETY: dialog and logfont remain alive for the synchronous common-dialog call. The
    // structure points only to the live LOGFONTW buffer and the owner is the active main window.
    if !unsafe { ChooseFontW(&mut dialog) }.as_bool() {
        return None;
    }

    let family_end = logfont
        .lfFaceName
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(logfont.lfFaceName.len());
    let family = String::from_utf16_lossy(&logfont.lfFaceName[..family_end]);
    let size_pt = ((dialog.iPointSize + 5) / 10).clamp(6, 72) as u8;
    match EditorFont::new(&family, size_pt) {
        Ok(font) => Some(font),
        Err(error) => {
            show_error(
                owner,
                &format!("The selected font is not supported: {error}"),
            );
            None
        }
    }
}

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
pub fn show_about(owner: HWND, language: Language) {
    let title = i18n::text(language, Text::About).replace('&', "");
    let message = format!(
        "JustNotes\nVersion {}\n\n{}",
        env!("CARGO_PKG_VERSION"),
        i18n::text(language, Text::AboutMessage)
    );
    show_info(owner, &title, &message);
}

fn show_info(owner: HWND, caption: &str, message: &str) {
    let text = to_wide_null(message);
    let caption = to_wide_null(caption);
    let style = MESSAGEBOX_STYLE(MB_OK.0 | MB_ICONINFORMATION.0);
    // SAFETY: owner is the live main window; both strings are live null-terminated UTF-16
    // buffers. MessageBoxW does not retain either pointer.
    unsafe {
        let _ = MessageBoxW(
            owner,
            PCWSTR(text.as_ptr()),
            PCWSTR(caption.as_ptr()),
            style,
        );
    }
}
/// Build the unsaved-changes prompt in the selected application language.
fn save_changes_prompt(document_name: &str, language: Language) -> String {
    format!(
        "{} \"{document_name}\" {}",
        i18n::text(language, Text::SaveChanges),
        i18n::text(language, Text::SaveChangesBeforeContinue)
    )
}

/// Ask whether unsaved changes should be saved, discarded, or kept.
pub fn ask_save_changes(owner: HWND, document_name: &str, language: Language) -> SaveChoice {
    let message = save_changes_prompt(document_name, language);
    let text = to_wide_null(&message);
    let style = MESSAGEBOX_STYLE(MB_YESNOCANCEL.0 | MB_ICONQUESTION.0);
    // SAFETY: `owner` is the live main window; `text` is a live null-terminated UTF-16 buffer
    // and `APP_TITLE` is a static literal. MessageBoxW does not retain the pointers.
    let result = unsafe { MessageBoxW(owner, PCWSTR(text.as_ptr()), APP_TITLE, style) };
    save_choice_from_result(result)
}

/// Ask before normalizing mixed line breaks to `eol_label` on save. The default button is No.
/// Returns `true` only when the user confirms.
pub fn confirm_eol_normalization(owner: HWND, eol_label: &str, language: Language) -> bool {
    let message = format!(
        "{} {eol_label}. {}",
        i18n::text(language, Text::ConfirmMixedLineEndings),
        i18n::text(language, Text::Continue)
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

/// Show the native Open dialog; Ok(None) means the user cancelled.
pub fn choose_open_file(owner: HWND, language: Language) -> Result<Option<PathBuf>, String> {
    choose_file(owner, false, language)
}

/// Show the native Save As dialog; Ok(None) means the user cancelled.
pub fn choose_save_file(owner: HWND, language: Language) -> Result<Option<PathBuf>, String> {
    choose_file(owner, true, language)
}

fn file_dialog_title(save: bool, language: Language) -> String {
    i18n::text(language, if save { Text::SaveAs } else { Text::Open })
        .replace('&', "")
        .trim_end_matches("...")
        .to_string()
}

fn file_dialog_filter(language: Language) -> String {
    format!(
        "{}\0*.txt\0{}\0*.*\0",
        i18n::text(language, Text::TextDocumentsFilter),
        i18n::text(language, Text::AllFilesFilter)
    )
}

fn choose_file(owner: HWND, save: bool, language: Language) -> Result<Option<PathBuf>, String> {
    let mut buffer = vec![0u16; DIALOG_FILE_BUFFER_LEN];
    let filter = file_dialog_filter(language);
    let filter_wide = filter
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect::<Vec<_>>();
    let title = to_wide_null(&file_dialog_title(save, language));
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
        lpstrFilter: PCWSTR(filter_wide.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: PWSTR(buffer.as_mut_ptr()),
        nMaxFile: buffer.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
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

const DLG_BS_AUTOCHECKBOX: u32 = 0x0003;
const SETTINGS_WRAP_ID: u16 = 100;
const SETTINGS_ZOOM_ID: u16 = 101;
const SETTINGS_FONT_BUTTON_ID: u16 = 102;
const SETTINGS_FONT_PREVIEW_ID: u16 = 103;
const SETTINGS_FONT_RESET_ID: u16 = 104;
const SETTINGS_LANGUAGE_EN_ID: u16 = 105;
const SETTINGS_LANGUAGE_ES_ID: u16 = 106;
/// Longest zoom text the settings dialog reads, in UTF-16 units including the terminator.
const SETTINGS_ZOOM_CAPACITY: usize = 16;

/// Values shared between the caller and the settings dialog procedure for one modal call.
struct SettingsState {
    initial: Settings,
    draft_font: Option<EditorFont>,
    preview_font: HFONT,
    result: Option<Settings>,
}

/// Show the modal Settings dialog, filled with `current`. Returns the values confirmed with OK, or
/// `None` when cancelled or when the dialog cannot be shown (after reporting the failure).
pub fn prompt_settings(owner: HWND, current: &Settings) -> Option<Settings> {
    let words = build_dialog_template(&settings_spec(current.language));
    let template = pack_template_words(&words);
    let mut state = SettingsState {
        initial: *current,
        draft_font: current.default_font,
        preview_font: HFONT(null_mut()),
        result: None,
    };

    // SAFETY: A null module name requests the current executable module, which stays valid for
    // the process lifetime and is not owned by this function.
    let hinstance: HINSTANCE = match unsafe { GetModuleHandleW(None) } {
        Ok(module) => module.into(),
        Err(error) => {
            show_error(
                owner,
                &format!("Could not open the Settings dialog: {error}"),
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
            Some(settings_prompt_proc),
            LPARAM(&mut state as *mut SettingsState as isize),
        )
    };
    if outcome == -1 {
        show_error(owner, "Could not open the Settings dialog.");
        return None;
    }
    state.result
}

fn settings_spec(language: crate::settings::Language) -> DialogSpec {
    let t = |key| i18n::text(language, key).to_string();
    let check_style = DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP | DLG_BS_AUTOCHECKBOX;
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
        cx: 250,
        cy: 164,
        title: t(Text::SettingsTitle),
        font_size: 8,
        font_name: "MS Shell Dlg".to_string(),
        items: vec![
            DialogItem {
                style: check_style,
                ex_style: 0,
                x: 8,
                y: 8,
                cx: 214,
                cy: 12,
                id: SETTINGS_WRAP_ID,
                class: ItemClass::Button,
                title: t(Text::WordWrapNewDocuments),
            },
            DialogItem {
                style: DLG_WS_CHILD | DLG_WS_VISIBLE,
                ex_style: 0,
                x: 8,
                y: 30,
                cx: 214,
                cy: 10,
                id: u16::MAX,
                class: ItemClass::Static,
                title: t(Text::ZoomNewDocuments),
            },
            DialogItem {
                style: DLG_WS_CHILD
                    | DLG_WS_VISIBLE
                    | DLG_WS_BORDER
                    | DLG_WS_TABSTOP
                    | DLG_ES_AUTOHSCROLL,
                ex_style: 0,
                x: 8,
                y: 42,
                cx: 60,
                cy: 14,
                id: SETTINGS_ZOOM_ID,
                class: ItemClass::Edit,
                title: String::new(),
            },
            DialogItem {
                style: DLG_WS_CHILD | DLG_WS_VISIBLE,
                ex_style: 0,
                x: 8,
                y: 66,
                cx: 214,
                cy: 10,
                id: u16::MAX,
                class: ItemClass::Static,
                title: t(Text::FontNewDocuments),
            },
            DialogItem {
                style: DLG_WS_CHILD | DLG_WS_VISIBLE,
                ex_style: 0,
                x: 8,
                y: 80,
                cx: 130,
                cy: 12,
                id: SETTINGS_FONT_PREVIEW_ID,
                class: ItemClass::Static,
                title: t(Text::SystemDefault),
            },
            DialogItem {
                style: DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP,
                ex_style: 0,
                x: 144,
                y: 78,
                cx: 58,
                cy: 16,
                id: SETTINGS_FONT_BUTTON_ID,
                class: ItemClass::Button,
                title: t(Text::ChooseFont),
            },
            DialogItem {
                style: DLG_WS_CHILD | DLG_WS_VISIBLE,
                ex_style: 0,
                x: 8,
                y: 104,
                cx: 120,
                cy: 10,
                id: u16::MAX,
                class: ItemClass::Static,
                title: t(Text::ApplicationLanguage),
            },
            DialogItem {
                style: check_style,
                ex_style: 0,
                x: 8,
                y: 116,
                cx: 70,
                cy: 12,
                id: SETTINGS_LANGUAGE_EN_ID,
                class: ItemClass::Button,
                title: "English".to_string(),
            },
            DialogItem {
                style: check_style,
                ex_style: 0,
                x: 84,
                y: 116,
                cx: 70,
                cy: 12,
                id: SETTINGS_LANGUAGE_ES_ID,
                class: ItemClass::Button,
                title: "Español".to_string(),
            },
            DialogItem {
                style: DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP,
                ex_style: 0,
                x: 8,
                y: 138,
                cx: 72,
                cy: 14,
                id: SETTINGS_FONT_RESET_ID,
                class: ItemClass::Button,
                title: t(Text::SystemFont),
            },
            DialogItem {
                style: DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP | DLG_BS_DEFPUSHBUTTON,
                ex_style: 0,
                x: 140,
                y: 138,
                cx: 50,
                cy: 14,
                id: IDOK.0 as u16,
                class: ItemClass::Button,
                title: t(Text::Ok),
            },
            DialogItem {
                style: DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP,
                ex_style: 0,
                x: 194,
                y: 138,
                cx: 50,
                cy: 14,
                id: IDCANCEL.0 as u16,
                class: ItemClass::Button,
                title: t(Text::Cancel),
            },
        ],
    }
}

// SAFETY NOTE: runs only inside DialogBoxIndirectParamW on the UI thread, while the caller keeps
// the SettingsState alive; the state pointer is read back from the dialog's user data slot.
unsafe extern "system" fn settings_prompt_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    match message {
        WM_INITDIALOG => {
            // SAFETY: `lparam` is the &mut SettingsState from prompt_settings, alive for this call.
            let _ = unsafe {
                SetWindowLongPtrW(
                    hwnd,
                    WINDOW_LONG_PTR_INDEX(dialog_user_data_offset() as i32),
                    lparam.0,
                )
            };
            // SAFETY: the same pointer, read during initialization only.
            if let Some(state) = unsafe { (lparam.0 as *mut SettingsState).as_mut() } {
                set_dialog_checked(hwnd, SETTINGS_WRAP_ID, state.initial.default_word_wrap);
                set_dialog_text(
                    hwnd,
                    SETTINGS_ZOOM_ID,
                    &state.initial.default_zoom.percent().to_string(),
                );
                set_dialog_checked(
                    hwnd,
                    SETTINGS_LANGUAGE_EN_ID,
                    state.initial.language == Language::English,
                );
                set_dialog_checked(
                    hwnd,
                    SETTINGS_LANGUAGE_ES_ID,
                    state.initial.language == Language::Spanish,
                );
                set_font_preview(hwnd, state);
            }
            1
        }
        WM_COMMAND => {
            // The control id is the low word of wParam; the notification code is the high word.
            let id = (wparam.0 & 0xFFFF) as i32;
            if id == i32::from(SETTINGS_LANGUAGE_EN_ID) {
                set_dialog_checked(hwnd, SETTINGS_LANGUAGE_EN_ID, true);
                set_dialog_checked(hwnd, SETTINGS_LANGUAGE_ES_ID, false);
                return 1;
            }
            if id == i32::from(SETTINGS_LANGUAGE_ES_ID) {
                set_dialog_checked(hwnd, SETTINGS_LANGUAGE_EN_ID, false);
                set_dialog_checked(hwnd, SETTINGS_LANGUAGE_ES_ID, true);
                return 1;
            }
            if id == i32::from(SETTINGS_FONT_RESET_ID) {
                let raw = unsafe {
                    GetWindowLongPtrW(
                        hwnd,
                        WINDOW_LONG_PTR_INDEX(dialog_user_data_offset() as i32),
                    )
                } as *mut SettingsState;
                if let Some(state) = unsafe { raw.as_mut() } {
                    state.draft_font = None;
                    set_font_preview(hwnd, state);
                }
                return 1;
            }
            if id == i32::from(SETTINGS_FONT_BUTTON_ID) {
                let raw = unsafe {
                    GetWindowLongPtrW(
                        hwnd,
                        WINDOW_LONG_PTR_INDEX(dialog_user_data_offset() as i32),
                    )
                } as *mut SettingsState;
                if let Some(state) = unsafe { raw.as_mut() } {
                    if let Some(font) = choose_editor_font(hwnd, state.draft_font) {
                        state.draft_font = Some(font);
                        set_font_preview(hwnd, state);
                    }
                }
                return 1;
            }
            if id == IDOK.0 {
                let zoom_text = read_dialog_text(hwnd, SETTINGS_ZOOM_ID);
                let Some(zoom) = settings::parse_zoom(&zoom_text) else {
                    show_error(hwnd, "Enter a zoom from 50 to 300 percent.");
                    return 1;
                };
                let wrap = is_dialog_checked(hwnd, SETTINGS_WRAP_ID);
                let language = if is_dialog_checked(hwnd, SETTINGS_LANGUAGE_ES_ID) {
                    Language::Spanish
                } else {
                    Language::English
                };
                // SAFETY: the user data holds the state pointer stored in WM_INITDIALOG.
                let raw = unsafe {
                    GetWindowLongPtrW(
                        hwnd,
                        WINDOW_LONG_PTR_INDEX(dialog_user_data_offset() as i32),
                    )
                } as *mut SettingsState;
                // SAFETY: a non-null pointer refers to the live state of this modal call.
                if let Some(state) = unsafe { raw.as_mut() } {
                    state.result = Some(Settings {
                        default_word_wrap: wrap,
                        default_zoom: zoom,
                        default_font: state.draft_font,
                        language,
                    });
                }
                // SAFETY: `hwnd` is the running dialog; EndDialog only marks it to close.
                let _ = unsafe { EndDialog(hwnd, 1) };
                return 1;
            }
            if id == IDCANCEL.0 {
                // SAFETY: as above.
                let _ = unsafe { EndDialog(hwnd, 0) };
                return 1;
            }
            0
        }
        _ => 0,
    }
}

fn set_font_preview(hwnd: HWND, state: &mut SettingsState) {
    let text = state.draft_font.map_or_else(
        || "System default".to_string(),
        |font| format!("{} — {} pt", font.family(), font.size_pt()),
    );
    set_dialog_text(hwnd, SETTINGS_FONT_PREVIEW_ID, &text);

    let Ok(preview) = (unsafe { GetDlgItem(hwnd, i32::from(SETTINGS_FONT_PREVIEW_ID)) }) else {
        return;
    };
    let next = if let Some(profile) = state.draft_font {
        let mut logfont = LOGFONTW {
            lfHeight: profile.font_height(96),
            lfWeight: 400,
            lfCharSet: DEFAULT_CHARSET,
            ..LOGFONTW::default()
        };
        for (slot, unit) in logfont
            .lfFaceName
            .iter_mut()
            .zip(profile.family().encode_utf16())
        {
            *slot = unit;
        }
        // SAFETY: logfont is fully initialized and lives through this synchronous GDI call.
        unsafe { CreateFontIndirectW(&logfont) }
    } else {
        HFONT(null_mut())
    };
    // SAFETY: preview is a child control of this live dialog; next remains owned by state.
    // Passing a null handle restores the control's system font.
    let _ = unsafe { SendMessageW(preview, WM_SETFONT, WPARAM(next.0 as usize), LPARAM(1)) };
    let previous = std::mem::replace(&mut state.preview_font, next);
    if !previous.0.is_null() {
        // SAFETY: the preview control has already been switched to next, or uses its system font.
        let _ = unsafe { DeleteObject(HGDIOBJ(previous.0)) };
    }
}

impl Drop for SettingsState {
    fn drop(&mut self) {
        if !self.preview_font.0.is_null() {
            // SAFETY: DialogBoxIndirectParamW has returned, so the preview control is destroyed.
            let _ = unsafe { DeleteObject(HGDIOBJ(self.preview_font.0)) };
        }
    }
}

fn set_dialog_text(hwnd: HWND, id: u16, text: &str) {
    let wide = to_wide_null(text);
    // SAFETY: `hwnd` is the dialog being initialized; `wide` is a live null-terminated buffer.
    let _ = unsafe { SetDlgItemTextW(hwnd, i32::from(id), PCWSTR(wide.as_ptr())) };
}

fn read_dialog_text(hwnd: HWND, id: u16) -> String {
    let mut buffer = [0u16; SETTINGS_ZOOM_CAPACITY];
    // SAFETY: `buffer` is live; GetDlgItemTextW writes at most its length including the terminator.
    let copied = unsafe { GetDlgItemTextW(hwnd, i32::from(id), &mut buffer[..]) } as usize;
    String::from_utf16_lossy(&buffer[..copied.min(buffer.len())])
}

fn set_dialog_checked(hwnd: HWND, id: u16, checked: bool) {
    let state = if checked { BST_CHECKED } else { BST_UNCHECKED };
    // SAFETY: `hwnd` is the dialog being initialized and `id` names one of its check boxes.
    let _ = unsafe { CheckDlgButton(hwnd, i32::from(id), state) };
}

fn is_dialog_checked(hwnd: HWND, id: u16) -> bool {
    // SAFETY: `hwnd` is the running dialog; IsDlgButtonChecked takes no pointers.
    let checked = unsafe { IsDlgButtonChecked(hwnd, i32::from(id)) };
    checked != 0
}

#[cfg(test)]
mod tests {
    use super::{
        eol_confirmation_from_result, file_dialog_filter, file_dialog_title, save_changes_prompt,
        save_choice_from_result,
    };
    use crate::app::SaveChoice;
    use crate::settings::Language;
    use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDNO, IDYES, MESSAGEBOX_RESULT};

    #[test]
    fn file_dialog_titles_and_filters_follow_the_selected_language() {
        assert_eq!(file_dialog_title(false, Language::Spanish), "Abrir");
        assert_eq!(file_dialog_title(true, Language::Spanish), "Guardar como");
        assert_eq!(
            file_dialog_filter(Language::Spanish),
            "Documentos de texto (*.txt)\0*.txt\0Todos los archivos (*.*)\0*.*\0"
        );
        assert_eq!(file_dialog_title(false, Language::English), "Open");
        assert_eq!(file_dialog_title(true, Language::English), "Save As");
    }
    #[test]
    fn save_changes_prompt_uses_the_selected_language_and_document_name() {
        assert_eq!(
            save_changes_prompt("Sin título", Language::Spanish),
            "¿Guardar los cambios de \"Sin título\" antes de continuar?"
        );
        assert_eq!(
            save_changes_prompt("notes.txt", Language::English),
            "Save changes to \"notes.txt\" before continuing?"
        );
    }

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
