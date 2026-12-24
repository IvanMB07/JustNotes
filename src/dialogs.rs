//! Native Win32 dialogs used by JustNotes.

use std::ffi::{c_void, OsString};
use std::mem::size_of;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr::null_mut;

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, DeleteObject, DrawTextW, GetStockObject, GetWindowDC, InvalidateRect,
    LineTo, MoveToEx, ReleaseDC, RoundRect, SelectObject, SetBkMode, SetDCBrushColor,
    SetDCPenColor, SetTextColor, DC_BRUSH, DC_PEN, DEFAULT_CHARSET, DRAW_TEXT_FORMAT, DT_CENTER,
    DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, HDC, HFONT, HGDIOBJ, LOGFONTW, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{
    ChooseFontW, CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, CF_ENABLEHOOK,
    CF_FORCEFONTEXIST, CF_INITTOLOGFONTSTRUCT, CF_LIMITSIZE, CF_NOSTYLESEL, CF_SCREENFONTS,
    CHOOSEFONTW, CHOOSEFONT_FLAGS, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW, OPEN_FILENAME_FLAGS,
};
use windows::Win32::UI::Controls::{
    CheckDlgButton, IsDlgButtonChecked, BST_CHECKED, BST_UNCHECKED, DRAWITEMSTRUCT, ODS_FOCUS,
    ODS_SELECTED, ODT_BUTTON, WM_MOUSELEAVE,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    DialogBoxIndirectParamW, EndDialog, GetClassNameW, GetDlgCtrlID, GetDlgItem, GetDlgItemTextW,
    GetParent, GetPropW, GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextW, MessageBoxW,
    RemovePropW, SendMessageW, SetDlgItemTextW, SetPropW, SetWindowLongPtrW, DLGTEMPLATE,
    DM_SETDEFID, GWL_STYLE, GW_CHILD, GW_HWNDNEXT, IDCANCEL, IDNO, IDOK, IDYES, MB_ICONERROR,
    MB_OK, MESSAGEBOX_STYLE, WINDOW_LONG_PTR_INDEX, WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLORDLG,
    WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DRAWITEM, WM_GETFONT, WM_INITDIALOG, WM_NCDESTROY,
    WM_NCPAINT, WM_SETFONT,
};

use crate::app::SaveChoice;
use crate::dialog_template::{
    build_dialog_template, dialog_user_data_offset, DialogItem, DialogSpec, ItemClass, DS_SETFONT,
};
use crate::font::EditorFont;
use crate::i18n::{self, Text};
use crate::settings::{self, Language, Settings};
use crate::theme;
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
                | CF_NOSTYLESEL.0
                | CF_ENABLEHOOK.0,
        ),
        lpfnHook: Some(font_dialog_hook),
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

/// Request a dark title bar for the native font picker; its control surface stays OS-drawn.
///
/// # Safety
/// Windows calls this hook only while `ChooseFontW` owns the live dialog handle `hwnd`.
unsafe extern "system" fn font_dialog_hook(
    hwnd: HWND,
    message: u32,
    _wparam: WPARAM,
    _lparam: LPARAM,
) -> usize {
    if message == WM_INITDIALOG {
        // SAFETY: `hwnd` is the font dialog being initialized on this UI thread.
        let _ = theme::apply_dark_title_bar(hwnd);
    }
    0
}

/// Show a blocking error message.
pub fn show_error(owner: HWND, message: &str) {
    show_error_in(owner, message, Language::English);
}

/// Show a blocking error message with the button label in `language`.
pub fn show_error_in(owner: HWND, message: &str, language: Language) {
    if show_message_dialog(
        owner,
        "JustNotes",
        message,
        MessageButtons::Ok,
        MessageButton::Ok,
        language,
    )
    .is_some()
    {
        return;
    }
    let text = to_wide_null(message);
    let style = MESSAGEBOX_STYLE(MB_OK.0 | MB_ICONERROR.0);
    // SAFETY: fallback when the dark dialog could not be created; `owner` is a live window or
    // null and `text` is a live null-terminated UTF-16 buffer. MessageBoxW retains no pointers.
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
    show_info(owner, &title, &message, language);
}

pub fn show_info(owner: HWND, caption: &str, message: &str, language: Language) {
    let _ = show_message_dialog(
        owner,
        caption,
        message,
        MessageButtons::Ok,
        MessageButton::Ok,
        language,
    );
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
    let answer = show_message_dialog(
        owner,
        "JustNotes",
        &message,
        MessageButtons::YesNoCancel,
        MessageButton::Yes,
        language,
    );
    save_choice_from_answer(answer)
}

/// Ask before normalizing mixed line breaks to `eol_label` on save. The default button is No.
/// Returns `true` only when the user confirms.
pub fn confirm_eol_normalization(owner: HWND, eol_label: &str, language: Language) -> bool {
    let message = format!(
        "{} {eol_label}. {}",
        i18n::text(language, Text::ConfirmMixedLineEndings),
        i18n::text(language, Text::Continue)
    );
    let answer = show_message_dialog(
        owner,
        "JustNotes",
        &message,
        MessageButtons::YesNo,
        MessageButton::No,
        language,
    );
    eol_confirmation_from_answer(answer)
}

/// Only an explicit Yes confirms the normalization; any other result cancels the save.
fn eol_confirmation_from_answer(answer: Option<MessageButton>) -> bool {
    answer == Some(MessageButton::Yes)
}

/// Convert a dialog answer into the unsaved-changes decision.
/// Unknown answers, including closing the prompt, conservatively cancel.
fn save_choice_from_answer(answer: Option<MessageButton>) -> SaveChoice {
    match answer {
        Some(MessageButton::Yes) => SaveChoice::Save,
        Some(MessageButton::No) => SaveChoice::DontSave,
        _ => SaveChoice::Cancel,
    }
}

/// Shared dialog font for application-drawn dialogs.
const DLG_FONT_NAME: &str = "Segoe UI";
const DLG_FONT_SIZE: u16 = 9;
/// Owner-draw button style bit from the Win32 button control styles.
const DLG_BS_OWNERDRAW: u32 = 0x000B;
/// Prevents ampersands in dialog messages from becoming mnemonics.
const DLG_SS_NOPREFIX: u32 = 0x0080;

/// Dialog property holding the id of the ownerdraw button under the pointer.
const HOVER_BUTTON_PROP: PCWSTR = w!("JustNotes.HoveredButton");
const BUTTON_SUBCLASS_ID: usize = 0x4A4E;
const EDIT_SUBCLASS_ID: usize = 0x4A4F;

/// Visual variant for an owner-drawn dialog button.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DialogButtonKind {
    Primary,
    Secondary,
    Check,
}

/// Button choices offered by the dark message dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MessageButton {
    Ok,
    Yes,
    No,
    Cancel,
}

/// Button combinations corresponding to the message prompts used by the application.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MessageButtons {
    Ok,
    YesNo,
    YesNoCancel,
}

impl MessageButton {
    fn id(self) -> i32 {
        match self {
            Self::Ok => IDOK.0,
            Self::Yes => IDYES.0,
            Self::No => IDNO.0,
            Self::Cancel => IDCANCEL.0,
        }
    }

    fn from_id(id: i32) -> Option<Self> {
        if id == IDOK.0 {
            Some(Self::Ok)
        } else if id == IDYES.0 {
            Some(Self::Yes)
        } else if id == IDNO.0 {
            Some(Self::No)
        } else if id == IDCANCEL.0 {
            Some(Self::Cancel)
        } else {
            None
        }
    }
}

/// Values shared between the caller and one modal message dialog call.
struct MessageDialogState {
    default_id: i32,
    answer: Option<MessageButton>,
}

fn message_button_label(language: Language, button: MessageButton) -> &'static str {
    match (language, button) {
        (_, MessageButton::Ok) => i18n::text(language, Text::Ok),
        (_, MessageButton::Cancel) => i18n::text(language, Text::Cancel),
        (Language::Spanish, MessageButton::Yes) => "Sí",
        (Language::English, MessageButton::Yes) => "Yes",
        (_, MessageButton::No) => "No",
    }
}

/// Build a compact dark message dialog sized to the message text.
fn message_dialog_spec(
    title: &str,
    message: &str,
    buttons: &[(MessageButton, &'static str)],
) -> DialogSpec {
    const WIDTH: i16 = 236;
    const PAD: i16 = 12;
    const BUTTON_W: i16 = 52;
    const BUTTON_H: i16 = 16;
    const GAP: i16 = 8;
    // Rough estimate of wrapped lines in a 212-DLU-wide label at the dialog font size.
    let lines = message
        .lines()
        .map(|line| line.chars().count().max(1).div_ceil(44))
        .sum::<usize>()
        .max(1);
    let message_height = (lines as i16 * 8 + 4).clamp(12, 180);
    let button_y = PAD + message_height + 10;
    let height = button_y + BUTTON_H + PAD;
    let mut items = vec![DialogItem {
        style: DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_SS_NOPREFIX,
        ex_style: 0,
        x: PAD,
        y: PAD,
        cx: WIDTH - 2 * PAD,
        cy: message_height,
        id: u16::MAX,
        class: ItemClass::Static,
        title: message.to_string(),
    }];
    let button_style = DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP | DLG_BS_OWNERDRAW;
    let mut x = WIDTH - PAD - BUTTON_W;
    for &(button, label) in buttons.iter().rev() {
        items.push(DialogItem {
            style: button_style,
            ex_style: 0,
            x,
            y: button_y,
            cx: BUTTON_W,
            cy: BUTTON_H,
            id: button.id() as u16,
            class: ItemClass::Button,
            title: label.to_string(),
        });
        x -= BUTTON_W + GAP;
    }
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
        cx: WIDTH,
        cy: height,
        title: title.to_string(),
        font_size: DLG_FONT_SIZE,
        font_name: DLG_FONT_NAME.to_string(),
        items,
    }
}

/// Run one modal dark message dialog with the requested buttons and default action.
fn show_message_dialog(
    owner: HWND,
    title: &str,
    message: &str,
    buttons: MessageButtons,
    default: MessageButton,
    language: Language,
) -> Option<MessageButton> {
    let choices: Vec<MessageButton> = match buttons {
        MessageButtons::Ok => vec![MessageButton::Ok],
        MessageButtons::YesNo => vec![MessageButton::Yes, MessageButton::No],
        MessageButtons::YesNoCancel => {
            vec![MessageButton::Yes, MessageButton::No, MessageButton::Cancel]
        }
    };
    let entries = choices
        .into_iter()
        .map(|button| (button, message_button_label(language, button)))
        .collect::<Vec<_>>();
    let words = build_dialog_template(&message_dialog_spec(title, message, &entries));
    let template = pack_template_words(&words);
    // SAFETY: A null module name requests the current executable module, which stays valid
    // for the process lifetime and is not owned by this function.
    let hinstance: HINSTANCE = unsafe { GetModuleHandleW(None) }.ok()?.into();
    let mut state = MessageDialogState {
        default_id: default.id(),
        answer: None,
    };
    // SAFETY: `template` holds a complete aligned DLGTEMPLATE alive until this modal call
    // returns. `state` also lives until then, and the dialog procedure reaches it only through
    // the init parameter. `owner` is the live main window or null.
    let outcome = unsafe {
        DialogBoxIndirectParamW(
            hinstance,
            template.as_ptr().cast::<DLGTEMPLATE>(),
            owner,
            Some(message_dialog_proc),
            LPARAM(&mut state as *mut MessageDialogState as isize),
        )
    };
    if outcome == -1 {
        return None;
    }
    state.answer
}

/// Return the state pointer stored in DWLP_USER by a dialog procedure's WM_INITDIALOG.
fn dialog_state_ptr<T>(hwnd: HWND) -> *mut T {
    // SAFETY: `hwnd` is the live dialog; the slot holds zero or the pointer stored during init.
    let raw = unsafe {
        GetWindowLongPtrW(
            hwnd,
            WINDOW_LONG_PTR_INDEX(dialog_user_data_offset() as i32),
        )
    };
    raw as *mut T
}

/// Apply the dialog palette to the paint device context for dialog-managed colors.
fn dialog_color_message(message: u32, wparam: WPARAM) -> Option<isize> {
    let hdc = HDC(wparam.0 as *mut c_void);
    match message {
        // SAFETY: Windows supplies a live DC as wParam for these color messages; the stock
        // DC_BRUSH is colored on that DC and returned for the control manager to use.
        WM_CTLCOLORDLG => Some(theme::solid_brush(hdc, theme::BACKGROUND_COLOR).0 as isize),
        WM_CTLCOLORBTN => Some(theme::solid_brush(hdc, theme::BACKGROUND_COLOR).0 as isize),
        WM_CTLCOLORSTATIC => {
            theme::color_dialog_label(hdc);
            Some(theme::solid_brush(hdc, theme::BACKGROUND_COLOR).0 as isize)
        }
        WM_CTLCOLOREDIT => {
            theme::color_field_control(hdc);
            Some(theme::solid_brush(hdc, theme::FIELD_BACKGROUND_COLOR).0 as isize)
        }
        _ => None,
    }
}

/// Put the dark dialog chrome, ownerdraw subclasses, and default button in place.
fn init_dark_dialog(hwnd: HWND, default_id: i32) {
    // SAFETY: `hwnd` is the dialog being initialized on this UI thread; the property name is a
    // static literal and DM_SETDEFID only stores the default control id on the dialog.
    unsafe {
        let _ = theme::apply_dark_title_bar(hwnd);
        let _ = RemovePropW(hwnd, HOVER_BUTTON_PROP);
        let _ = SendMessageW(hwnd, DM_SETDEFID, WPARAM(default_id as usize), LPARAM(0));
    }
    // SAFETY: `hwnd` is live; GetWindow walks direct children and returns null in the HANDLE
    // once the list ends (Err is ignored by the loop guard).
    let mut child = unsafe { GetWindow(hwnd, GW_CHILD) };
    while let Ok(current) = child {
        if current.0.is_null() {
            break;
        }
        // SAFETY: `current` is a live child control of the dialog on this UI thread.
        let style = unsafe { GetWindowLongPtrW(current, GWL_STYLE) } as u32;
        if style & 0x000F == DLG_BS_OWNERDRAW {
            // SAFETY: `current` is an ownerdraw button child; its control id is nonnegative.
            let id = unsafe { GetDlgCtrlID(current) }.max(0) as usize;
            // SAFETY: `current` is a live child on this thread; the subclass proc has the
            // expected signature and its reference data is the button's control id.
            let _ = unsafe {
                SetWindowSubclass(
                    current,
                    Some(dialog_button_subclass_proc),
                    BUTTON_SUBCLASS_ID,
                    id,
                )
            };
        } else {
            let mut class_name = [0u16; 32];
            // SAFETY: `current` is live and the buffer is writable for the call.
            let length = unsafe { GetClassNameW(current, &mut class_name) }.max(0) as usize;
            if class_name[..length.min(class_name.len())]
                .iter()
                .copied()
                .eq("Edit".encode_utf16())
            {
                theme::apply_dark_control(current);
                // SAFETY: `current` is a live EDIT child; the subclass proc has the expected
                // signature and keeps no per-control reference data.
                let _ = unsafe {
                    SetWindowSubclass(
                        current,
                        Some(dialog_edit_subclass_proc),
                        EDIT_SUBCLASS_ID,
                        0,
                    )
                };
            }
        }
        // SAFETY: `current` is live; the next sibling query is safe and may return Err at end.
        child = unsafe { GetWindow(current, GW_HWNDNEXT) };
    }
}

/// Read the ownerdraw button id currently hovered in `hwnd`, or zero.
fn hovered_button(hwnd: HWND) -> u32 {
    // SAFETY: `hwnd` is the live dialog; GetPropW returns null when the property is absent.
    unsafe { GetPropW(hwnd, HOVER_BUTTON_PROP).0 as usize as u32 }
}

fn set_hovered_button(hwnd: HWND, id: u32) {
    // SAFETY: `hwnd` is the live dialog; the property name is static and the stored handle
    // value is an opaque control id never dereferenced by the application.
    unsafe {
        if id == 0 {
            let _ = RemovePropW(hwnd, HOVER_BUTTON_PROP);
        } else {
            let _ = SetPropW(hwnd, HOVER_BUTTON_PROP, HANDLE(id as usize as *mut c_void));
        }
    }
}

/// Track pointer hover on an owner-drawn dialog button so it can repaint on enter/leave.
///
/// # Safety
/// Windows invokes this subclass procedure only for the live button identified by `uid`,
/// while its parent dialog is alive; `refdata` is the button's control id.
unsafe extern "system" fn dialog_button_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    uid: usize,
    refdata: usize,
) -> LRESULT {
    let id = refdata as u32;
    match msg {
        windows::Win32::UI::WindowsAndMessaging::WM_MOUSEMOVE => {
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            // SAFETY: `track` is fully initialized and `hwnd` is the live button.
            let _ = unsafe { TrackMouseEvent(&mut track) };
            // SAFETY: `hwnd` is a live child control; GetParent returns its live dialog.
            if let Ok(parent) = unsafe { GetParent(hwnd) } {
                if hovered_button(parent) != id {
                    set_hovered_button(parent, id);
                    // SAFETY: `hwnd` is live; invalidating asks for a repaint only.
                    let _ = unsafe { InvalidateRect(hwnd, None, false) };
                }
            }
        }
        WM_MOUSELEAVE => {
            // SAFETY: `hwnd` is a live child control; GetParent returns its live dialog.
            if let Ok(parent) = unsafe { GetParent(hwnd) } {
                if hovered_button(parent) == id {
                    set_hovered_button(parent, 0);
                }
            }
            // SAFETY: `hwnd` is live; invalidating asks for a repaint only.
            let _ = unsafe { InvalidateRect(hwnd, None, false) };
        }
        WM_NCDESTROY => {
            // SAFETY: `hwnd` is the live control being destroyed and `uid` is the id used to
            // install this subclass above.
            let _ = unsafe { RemoveWindowSubclass(hwnd, Some(dialog_button_subclass_proc), uid) };
        }
        _ => {}
    }
    // SAFETY: `hwnd` is live; forward the unchanged message to the next procedure in the chain.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

/// Replace the default light EDIT frame with the dialog border color.
///
/// # Safety
/// Windows invokes this subclass procedure only for the live EDIT child identified by `uid`
/// while it exists; `refdata` is unused.
unsafe extern "system" fn dialog_edit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    uid: usize,
    _refdata: usize,
) -> LRESULT {
    match msg {
        WM_NCPAINT => {
            let mut bounds = RECT::default();
            // SAFETY: `hwnd` is the live EDIT child and `bounds` is writable.
            if unsafe { GetWindowRect(hwnd, &mut bounds) }.is_ok() {
                // SAFETY: `hwnd` is live; GetWindowDC returns the full-window DC released below.
                let dc = unsafe { GetWindowDC(hwnd) };
                if !dc.is_invalid() {
                    // SAFETY: `hwnd` is live; GetDpiForWindow reports its DPI or 96.
                    let dpi = unsafe { GetDpiForWindow(hwnd) } as i32;
                    let mut thickness = (dpi as i32 + 95) / 96;
                    if thickness < 1 {
                        thickness = 1
                    }
                    let width = bounds.right - bounds.left;
                    let height = bounds.bottom - bounds.top;
                    let edges = [
                        RECT {
                            left: 0,
                            top: 0,
                            right: width,
                            bottom: thickness,
                        },
                        RECT {
                            left: 0,
                            top: height - thickness,
                            right: width,
                            bottom: height,
                        },
                        RECT {
                            left: 0,
                            top: 0,
                            right: thickness,
                            bottom: height,
                        },
                        RECT {
                            left: width - thickness,
                            top: 0,
                            right: width,
                            bottom: height,
                        },
                    ];
                    for edge in &edges {
                        theme::fill_solid_rect(dc, edge, theme::BORDER_COLOR);
                    }
                    // SAFETY: `dc` came from GetWindowDC on `hwnd` and is released once here.
                    let _ = unsafe { ReleaseDC(hwnd, dc) };
                }
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            // SAFETY: `hwnd` is the live control being destroyed and `uid` is the id used to
            // install this subclass above.
            let _ = unsafe { RemoveWindowSubclass(hwnd, Some(dialog_edit_subclass_proc), uid) };
            // SAFETY: forward the destruction message to the default EDIT procedure.
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        _ => {
            // SAFETY: `hwnd` is live; forward the unchanged message to the next procedure.
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
    }
}

/// Fill a rounded rectangle with the shared stock brush and pen, without allocating GDI objects.
fn paint_rounded_rect(hdc: HDC, rect: &RECT, radius: i32, fill: COLORREF, outline: COLORREF) {
    // SAFETY: `hdc` is the live paint DC; DC_BRUSH and DC_PEN are shared stock objects whose
    // per-DC colors are set here, and the previously selected objects are restored afterwards.
    unsafe {
        let old_brush = SelectObject(hdc, GetStockObject(DC_BRUSH));
        let old_pen = SelectObject(hdc, GetStockObject(DC_PEN));
        let _ = SetDCBrushColor(hdc, fill);
        let _ = SetDCPenColor(hdc, outline);
        let _ = RoundRect(
            hdc,
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
            radius,
            radius,
        );
        let _ = SelectObject(hdc, old_brush);
        let _ = SelectObject(hdc, old_pen);
    }
}

/// Draw one line of a control's text using the control's own font.
fn draw_ownerdraw_text(
    hdc: HDC,
    control: HWND,
    rect: &RECT,
    color: COLORREF,
    format: DRAW_TEXT_FORMAT,
) {
    let mut buffer = [0u16; 128];
    // SAFETY: `control` is the live ownerdraw button; the buffer is writable for this call.
    let length = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    let length = length.min(buffer.len());
    // SAFETY: `hdc` is the live paint DC and `rect` is read through a local copy. The control's
    // font is selected only for this draw and the previous object is restored before returning.
    unsafe {
        let font = SendMessageW(control, WM_GETFONT, WPARAM(0), LPARAM(0));
        let old_font = if font.0 != 0 {
            Some(SelectObject(hdc, HGDIOBJ(font.0 as *mut c_void)))
        } else {
            None
        };
        let _ = SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, color);
        let mut bounds = *rect;
        DrawTextW(hdc, &mut buffer[..length], &mut bounds, format);
        if let Some(old_font) = old_font {
            SelectObject(hdc, old_font);
        }
    }
}

/// Paint an ownerdraw checkbox with an accent check mark and light label.
fn paint_dialog_checkbox(
    hwnd: HWND,
    draw: &DRAWITEMSTRUCT,
    dpi: u32,
    hovered: bool,
    focused: bool,
) {
    let hdc = draw.hDC;
    theme::fill_solid_rect(hdc, &draw.rcItem, theme::BACKGROUND_COLOR);
    // SAFETY: `hwnd` is the live dialog and the control id belongs to this checkbox child.
    let checked = unsafe { IsDlgButtonChecked(hwnd, draw.CtlID as i32) } != 0;
    let scale = |value: i32| ((value * dpi as i32) / 96).max(1);
    let size = scale(14);
    let top = draw.rcItem.top + (draw.rcItem.bottom - draw.rcItem.top - size).max(0) / 2;
    let box_rect = RECT {
        left: draw.rcItem.left,
        top,
        right: draw.rcItem.left + size,
        bottom: top + size,
    };
    let fill = if checked {
        theme::ACCENT_COLOR
    } else {
        theme::FIELD_BACKGROUND_COLOR
    };
    let outline = if focused || hovered {
        theme::ACCENT_COLOR
    } else {
        theme::BORDER_COLOR
    };
    paint_rounded_rect(hdc, &box_rect, scale(3), fill, outline);
    if checked {
        // SAFETY: `hdc` is the live paint DC; DC_PEN is a shared stock pen whose per-DC color
        // is set for the check mark and the previously selected pen is restored afterwards.
        unsafe {
            let old_pen = SelectObject(hdc, GetStockObject(DC_PEN));
            let _ = SetDCPenColor(hdc, theme::BACKGROUND_COLOR);
            let left = box_rect.left;
            let x1 = left + size * 28 / 100;
            let y1 = top + size * 50 / 100;
            let x2 = left + size * 44 / 100;
            let y2 = top + size * 68 / 100;
            let x3 = left + size * 74 / 100;
            let y3 = top + size * 32 / 100;
            for offset in 0..scale(2) {
                let _ = MoveToEx(hdc, x1 + offset, y1, None);
                let _ = LineTo(hdc, x2 + offset, y2);
                let _ = LineTo(hdc, x3 + offset, y3);
            }
            SelectObject(hdc, old_pen);
        }
    }
    let label_rect = RECT {
        left: box_rect.right + scale(7),
        right: draw.rcItem.right,
        ..draw.rcItem
    };
    draw_ownerdraw_text(
        hdc,
        draw.hwndItem,
        &label_rect,
        theme::TEXT_COLOR,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
}

/// Paint one ownerdraw dialog button according to its role, hover, press, and focus state.
fn paint_dialog_button(hwnd: HWND, draw: &DRAWITEMSTRUCT, kind: DialogButtonKind) {
    // SAFETY: `hwnd` is the live dialog; GetDpiForWindow reports its DPI or 96.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let hovered = hovered_button(hwnd) == draw.CtlID;
    let pressed = (draw.itemState.0 & ODS_SELECTED.0) != 0;
    let focused = (draw.itemState.0 & ODS_FOCUS.0) != 0;
    if kind == DialogButtonKind::Check {
        paint_dialog_checkbox(hwnd, draw, dpi, hovered, focused);
        return;
    }
    let (fill, outline, text_color) = if kind == DialogButtonKind::Primary {
        (
            if pressed {
                theme::ACCENT_PRESSED_COLOR
            } else if hovered {
                theme::ACCENT_HOVER_COLOR
            } else {
                theme::ACCENT_COLOR
            },
            if focused {
                theme::TEXT_COLOR
            } else {
                theme::ACCENT_COLOR
            },
            theme::BACKGROUND_COLOR,
        )
    } else {
        (
            if pressed {
                theme::BUTTON_PRESSED_COLOR
            } else if hovered {
                theme::HOVER_SURFACE_COLOR
            } else {
                theme::BUTTON_COLOR
            },
            if focused {
                theme::ACCENT_COLOR
            } else {
                theme::BORDER_COLOR
            },
            theme::TEXT_COLOR,
        )
    };
    let radius = ((4 * dpi) / 96).max(2) as i32;
    theme::fill_solid_rect(draw.hDC, &draw.rcItem, theme::BACKGROUND_COLOR);
    paint_rounded_rect(draw.hDC, &draw.rcItem, radius, fill, outline);
    let text_rect = RECT {
        left: draw.rcItem.left + 2,
        right: draw.rcItem.right - 2,
        ..draw.rcItem
    };
    draw_ownerdraw_text(
        draw.hDC,
        draw.hwndItem,
        &text_rect,
        text_color,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
}

/// Handle WM_DRAWITEM for an ownerdraw dialog button and return the dialog result.
fn handle_draw_item(
    hwnd: HWND,
    lparam: LPARAM,
    kind_for: impl Fn(i32) -> DialogButtonKind,
) -> isize {
    // SAFETY: For WM_DRAWITEM the system supplies a live DRAWITEMSTRUCT in lParam for the
    // duration of the message.
    let draw = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
    if draw.CtlType != ODT_BUTTON {
        return 0;
    }
    paint_dialog_button(hwnd, draw, kind_for(draw.CtlID as i32));
    1
}

/// Dialog procedure for the dark message dialog.
///
/// # Safety
/// Called by the system only while `show_message_dialog` runs `DialogBoxIndirectParamW`; the
/// state pointer passed as the init parameter lives for the whole modal call.
unsafe extern "system" fn message_dialog_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    if let Some(color) = dialog_color_message(message, wparam) {
        return color;
    }
    match message {
        WM_INITDIALOG => {
            // SAFETY: `lparam` is the `&mut MessageDialogState` from `show_message_dialog`,
            // alive for this modal call, and the slot receives it for later messages.
            let _ = unsafe {
                SetWindowLongPtrW(
                    hwnd,
                    WINDOW_LONG_PTR_INDEX(dialog_user_data_offset() as i32),
                    lparam.0,
                )
            };
            let raw = dialog_state_ptr::<MessageDialogState>(hwnd);
            // SAFETY: the pointer was just stored from `lparam` and refers to live state.
            let default_id = unsafe { raw.as_ref() }.map_or(IDOK.0, |state| state.default_id);
            init_dark_dialog(hwnd, default_id);
            1
        }
        WM_DRAWITEM => {
            let raw = dialog_state_ptr::<MessageDialogState>(hwnd);
            // SAFETY: non-null points to the live state passed during this modal call.
            let default_id = unsafe { raw.as_ref() }.map_or(IDOK.0, |state| state.default_id);
            handle_draw_item(hwnd, lparam, |id| {
                if id == default_id {
                    DialogButtonKind::Primary
                } else {
                    DialogButtonKind::Secondary
                }
            })
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            if let Some(button) = MessageButton::from_id(id) {
                let raw = dialog_state_ptr::<MessageDialogState>(hwnd);
                // SAFETY: non-null points to the live state for this modal call on this thread.
                if let Some(state) = unsafe { raw.as_mut() } {
                    state.answer = Some(button);
                }
                // SAFETY: `hwnd` is the running dialog; EndDialog only marks it to close.
                let _ = unsafe { EndDialog(hwnd, id as isize) };
                1
            } else {
                0
            }
        }
        _ => 0,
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
/// Control id of the line number edit field. OK and Cancel use IDOK and IDCANCEL.
const GO_TO_LINE_EDIT_ID: u16 = 100;
/// Enough for any realistic line number; longer input is cut and then rejected as out of range.
const GO_TO_LINE_TEXT_CAPACITY: usize = 64;

/// Shared between the caller and the dialog procedure for one modal prompt.
struct LinePromptState {
    /// Null-terminated text shown in the edit field when the dialog opens.
    initial: Vec<u16>,
    /// The text the user confirmed with OK; `None` when cancelled.
    result: Option<String>,
}

/// Ask whether to remove a Recent Files entry whose file can no longer be found.
/// Returns `true` only for Yes.
pub fn confirm_remove_recent(owner: HWND, path: &str, language: Language) -> bool {
    let message = format!(
        "\"{path}\" {}",
        i18n::text(language, Text::RemoveRecentFile)
    );
    show_message_dialog(
        owner,
        "JustNotes",
        &message,
        MessageButtons::YesNo,
        MessageButton::Yes,
        language,
    ) == Some(MessageButton::Yes)
}

/// Show the modal Go to Line prompt. Returns the confirmed text, or `None` when cancelled or
/// when the dialog cannot be shown (after reporting the failure).
pub fn prompt_line_number(
    owner: HWND,
    total_lines: usize,
    initial: &str,
    language: Language,
) -> Option<String> {
    let words = build_dialog_template(&go_to_line_spec(total_lines, language));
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

fn go_to_line_spec(total_lines: usize, language: Language) -> DialogSpec {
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
        title: i18n::text(language, Text::GoToLineTitle).replace('&', ""),
        font_size: DLG_FONT_SIZE,
        font_name: DLG_FONT_NAME.to_string(),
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
                title: format!(
                    "{} (1 – {total_lines}):",
                    i18n::text(language, Text::GoToLinePrompt)
                ),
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
                style: DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP | DLG_BS_OWNERDRAW,
                ex_style: 0,
                x: 80,
                y: 44,
                cx: 50,
                cy: 14,
                id: IDOK.0 as u16,
                class: ItemClass::Button,
                title: i18n::text(language, Text::Ok).to_string(),
            },
            DialogItem {
                style: DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP | DLG_BS_OWNERDRAW,
                ex_style: 0,
                x: 134,
                y: 44,
                cx: 50,
                cy: 14,
                id: IDCANCEL.0 as u16,
                class: ItemClass::Button,
                title: i18n::text(language, Text::Cancel).to_string(),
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
    if let Some(color) = dialog_color_message(message, wparam) {
        return color;
    }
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
            init_dark_dialog(hwnd, IDOK.0);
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
        WM_DRAWITEM => handle_draw_item(hwnd, lparam, |id| {
            if id == IDOK.0 {
                DialogButtonKind::Primary
            } else {
                DialogButtonKind::Secondary
            }
        }),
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
    draft_word_wrap: bool,
    draft_language: Language,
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
        draft_word_wrap: current.default_word_wrap,
        draft_language: current.language,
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
    let check_style = DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP | DLG_BS_OWNERDRAW;
    let button_style = DLG_WS_CHILD | DLG_WS_VISIBLE | DLG_WS_TABSTOP | DLG_BS_OWNERDRAW;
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
        font_size: DLG_FONT_SIZE,
        font_name: DLG_FONT_NAME.to_string(),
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
                style: button_style,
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
                style: button_style,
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
                style: button_style,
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
                style: button_style,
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
    if let Some(color) = dialog_color_message(message, wparam) {
        return color;
    }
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
            init_dark_dialog(hwnd, IDOK.0);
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
        WM_DRAWITEM => handle_draw_item(hwnd, lparam, |id| {
            if id == IDOK.0 {
                DialogButtonKind::Primary
            } else if [
                i32::from(SETTINGS_WRAP_ID),
                i32::from(SETTINGS_LANGUAGE_EN_ID),
                i32::from(SETTINGS_LANGUAGE_ES_ID),
            ]
            .contains(&id)
            {
                DialogButtonKind::Check
            } else {
                DialogButtonKind::Secondary
            }
        }),
        WM_COMMAND => {
            // The control id is the low word of wParam; the notification code is the high word.
            let id = (wparam.0 & 0xFFFF) as i32;
            if id == i32::from(SETTINGS_WRAP_ID) {
                let raw = unsafe {
                    GetWindowLongPtrW(
                        hwnd,
                        WINDOW_LONG_PTR_INDEX(dialog_user_data_offset() as i32),
                    )
                } as *mut SettingsState;
                if let Some(state) = unsafe { raw.as_mut() } {
                    state.draft_word_wrap = !state.draft_word_wrap;
                    set_dialog_checked(hwnd, SETTINGS_WRAP_ID, state.draft_word_wrap);
                }
                invalidate_dialog_control(hwnd, SETTINGS_WRAP_ID);
                return 1;
            }
            if id == i32::from(SETTINGS_LANGUAGE_EN_ID) {
                let raw = unsafe {
                    GetWindowLongPtrW(
                        hwnd,
                        WINDOW_LONG_PTR_INDEX(dialog_user_data_offset() as i32),
                    )
                } as *mut SettingsState;
                if let Some(state) = unsafe { raw.as_mut() } {
                    state.draft_language = Language::English;
                }
                set_dialog_checked(hwnd, SETTINGS_LANGUAGE_EN_ID, true);
                set_dialog_checked(hwnd, SETTINGS_LANGUAGE_ES_ID, false);
                invalidate_dialog_control(hwnd, SETTINGS_LANGUAGE_EN_ID);
                invalidate_dialog_control(hwnd, SETTINGS_LANGUAGE_ES_ID);
                return 1;
            }
            if id == i32::from(SETTINGS_LANGUAGE_ES_ID) {
                let raw = unsafe {
                    GetWindowLongPtrW(
                        hwnd,
                        WINDOW_LONG_PTR_INDEX(dialog_user_data_offset() as i32),
                    )
                } as *mut SettingsState;
                if let Some(state) = unsafe { raw.as_mut() } {
                    state.draft_language = Language::Spanish;
                }
                set_dialog_checked(hwnd, SETTINGS_LANGUAGE_EN_ID, false);
                set_dialog_checked(hwnd, SETTINGS_LANGUAGE_ES_ID, true);
                invalidate_dialog_control(hwnd, SETTINGS_LANGUAGE_EN_ID);
                invalidate_dialog_control(hwnd, SETTINGS_LANGUAGE_ES_ID);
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
                    let language = dialog_language(hwnd);
                    show_error_in(hwnd, i18n::text(language, Text::InvalidZoom), language);
                    return 1;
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
                        default_word_wrap: state.draft_word_wrap,
                        default_zoom: zoom,
                        default_font: state.draft_font,
                        language: state.draft_language,
                        ..state.initial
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

/// Language currently chosen in the open Settings dialog (English if its state is missing).
fn dialog_language(hwnd: HWND) -> Language {
    // SAFETY: the user data holds the state pointer stored in WM_INITDIALOG, or null.
    let raw = unsafe {
        GetWindowLongPtrW(
            hwnd,
            WINDOW_LONG_PTR_INDEX(dialog_user_data_offset() as i32),
        )
    } as *const SettingsState;
    // SAFETY: a non-null pointer refers to the live state of this modal call.
    unsafe { raw.as_ref() }.map_or(Language::English, |state| state.draft_language)
}

fn set_font_preview(hwnd: HWND, state: &mut SettingsState) {
    let text = state.draft_font.map_or_else(
        || i18n::text(state.draft_language, Text::SystemDefault).to_string(),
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

/// Repaint one ownerdraw checkbox after its checked state is changed in code.
fn invalidate_dialog_control(hwnd: HWND, id: u16) {
    // SAFETY: `hwnd` is the running dialog; a successful lookup returns a live child control.
    if let Ok(control) = unsafe { GetDlgItem(hwnd, i32::from(id)) } {
        // SAFETY: `control` is live; invalidating only requests a repaint.
        let _ = unsafe { InvalidateRect(control, None, false) };
    }
}

#[cfg(test)]
mod tests {
    use super::{
        eol_confirmation_from_answer, file_dialog_filter, file_dialog_title, message_dialog_spec,
        save_changes_prompt, save_choice_from_answer, MessageButton,
    };
    use crate::app::SaveChoice;
    use crate::settings::Language;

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
    fn message_dialog_uses_compact_height_for_short_messages() {
        let spec = message_dialog_spec(
            "Title",
            "First line\nSecond line",
            &[(MessageButton::Ok, "OK")],
        );
        let message = &spec.items[0];
        let button = &spec.items[1];
        assert_eq!(message.cy, 20);
        assert!(button.y >= message.y + message.cy);
        assert!(spec.cy < 85);

        let long = message_dialog_spec("Title", &"word ".repeat(120), &[(MessageButton::Ok, "OK")]);
        assert!(long.cy > spec.cy);
        assert!(long.items[1].y >= long.items[0].y + long.items[0].cy);
    }

    #[test]
    fn eol_confirmation_requires_an_explicit_yes() {
        assert!(eol_confirmation_from_answer(Some(MessageButton::Yes)));
        assert!(!eol_confirmation_from_answer(Some(MessageButton::No)));
        assert!(!eol_confirmation_from_answer(Some(MessageButton::Cancel)));
        assert!(!eol_confirmation_from_answer(None));
    }

    #[test]
    fn save_choice_maps_yes_no_cancel_and_unknown_answers() {
        assert_eq!(
            save_choice_from_answer(Some(MessageButton::Yes)),
            SaveChoice::Save
        );
        assert_eq!(
            save_choice_from_answer(Some(MessageButton::No)),
            SaveChoice::DontSave
        );
        assert_eq!(
            save_choice_from_answer(Some(MessageButton::Cancel)),
            SaveChoice::Cancel
        );
        assert_eq!(save_choice_from_answer(None), SaveChoice::Cancel);
    }
}
