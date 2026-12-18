//! Native Win32 dialogs used by JustNotes.

use std::ffi::OsString;
use std::mem::size_of;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST,
    OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    OPEN_FILENAME_FLAGS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDNO, IDYES, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION,
    MB_OK, MB_YESNO, MB_YESNOCANCEL, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE,
};

use crate::app::SaveChoice;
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
