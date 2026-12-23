//! Native menus, commands, and keyboard accelerators.

use windows::core::{w, PCWSTR};

use crate::i18n::{self, Text};
use crate::settings::Language;
use crate::zoom::ZoomLevel;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_0, VK_A, VK_ADD, VK_BACK, VK_C, VK_DELETE, VK_F, VK_F3, VK_F5, VK_G, VK_H, VK_N, VK_O,
    VK_OEM_MINUS, VK_OEM_PLUS, VK_S, VK_SUBTRACT, VK_V, VK_W, VK_X, VK_Y, VK_Z,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CheckMenuItem, CreateAcceleratorTableW, CreateMenu, CreatePopupMenu, DeleteMenu,
    DestroyAcceleratorTable, DestroyMenu, GetMenuItemCount, GetSubMenu, ModifyMenuW, ACCEL,
    ACCEL_VIRT_FLAGS, FCONTROL, FSHIFT, FVIRTKEY, HACCEL, HMENU, MENU_ITEM_FLAGS, MF_BYCOMMAND,
    MF_BYPOSITION, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED,
};

use crate::recent;
use crate::win32::to_wide_null;

/// User-visible application commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command {
    New,
    Open,
    Save,
    SaveAs,
    CloseTab,
    Exit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    GoToLine,
    DeleteNextWord,
    DeletePreviousWord,
    About,
    ClearRecentFiles,
    InsertDateTime,
    ZoomIn,
    ZoomOut,
    RestoreDefaultZoom,
    ToggleWordWrap,
    Find,
    FindNext,
    FindPrevious,
    Replace,
    Settings,
    ChangeFont,
    ResetFont,
    SetDefaultApp,
}

impl Command {
    /// All commands in stable order.
    pub const ALL: [Self; 30] = [
        Self::New,
        Self::Open,
        Self::Save,
        Self::SaveAs,
        Self::CloseTab,
        Self::Exit,
        Self::Undo,
        Self::Redo,
        Self::Cut,
        Self::Copy,
        Self::Paste,
        Self::SelectAll,
        Self::GoToLine,
        Self::DeleteNextWord,
        Self::DeletePreviousWord,
        Self::About,
        Self::ClearRecentFiles,
        Self::InsertDateTime,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::RestoreDefaultZoom,
        Self::ToggleWordWrap,
        Self::Find,
        Self::FindNext,
        Self::FindPrevious,
        Self::Replace,
        Self::Settings,
        Self::ChangeFont,
        Self::ResetFont,
        Self::SetDefaultApp,
    ];

    /// Win32 menu/accelerator identifier for this command.
    pub const fn id(self) -> usize {
        match self {
            Self::New => 1001,
            Self::Open => 1002,
            Self::Save => 1003,
            Self::SaveAs => 1004,
            Self::CloseTab => 1005,
            Self::Exit => 1006,
            Self::Undo => 1007,
            Self::Redo => 1008,
            Self::Cut => 1009,
            Self::Copy => 1010,
            Self::Paste => 1011,
            Self::SelectAll => 1012,
            Self::DeleteNextWord => 1013,
            Self::DeletePreviousWord => 1014,
            Self::About => 1015,
            Self::GoToLine => 1016,
            Self::ClearRecentFiles => 1017,
            Self::InsertDateTime => 1018,
            Self::ZoomIn => 1019,
            Self::ZoomOut => 1020,
            Self::RestoreDefaultZoom => 1021,
            Self::ToggleWordWrap => 1022,
            Self::Find => 1023,
            Self::FindNext => 1024,
            Self::FindPrevious => 1025,
            Self::Replace => 1026,
            Self::Settings => 1027,
            Self::ChangeFont => 1028,
            Self::ResetFont => 1029,
            Self::SetDefaultApp => 1030,
        }
    }

    /// Resolve a Win32 command identifier.
    pub fn from_id(id: usize) -> Option<Self> {
        Self::ALL.into_iter().find(|command| command.id() == id)
    }
}

#[derive(Clone, Copy)]
enum MenuItem {
    Command(Command, PCWSTR),
    Disabled(Command, PCWSTR),
    Separator,
    /// The Open Recent submenu. Its entries are filled by `refresh_recent_menu`.
    OpenRecent,
    /// The Zoom submenu under View.
    Zoom,
    /// A greyed, non-selectable line of text. Its text is refreshed by `refresh_zoom_label`.
    Caption(PCWSTR),
}

const FILE_ITEMS: &[MenuItem] = &[
    MenuItem::Command(Command::New, w!("New &Tab\tCtrl+N")),
    MenuItem::Command(Command::Open, w!("&Open...\tCtrl+O")),
    MenuItem::OpenRecent,
    MenuItem::Command(Command::Save, w!("&Save\tCtrl+S")),
    MenuItem::Command(Command::SaveAs, w!("Save &As...\tCtrl+Shift+S")),
    MenuItem::Command(Command::CloseTab, w!("&Close Tab\tCtrl+W")),
    MenuItem::Command(Command::Settings, w!("&Settings...")),
    MenuItem::Command(
        Command::SetDefaultApp,
        w!("Set as &Default App for .txt..."),
    ),
    MenuItem::Command(Command::About, w!("&About JustNotes")),
    MenuItem::Separator,
    MenuItem::Command(Command::Exit, w!("E&xit")),
];

const EDIT_ITEMS: &[MenuItem] = &[
    MenuItem::Command(Command::Undo, w!("&Undo\tCtrl+Z")),
    // The classic Win32 EDIT control supports undo only, not redo.
    MenuItem::Disabled(Command::Redo, w!("&Redo\tCtrl+Y")),
    MenuItem::Separator,
    MenuItem::Command(Command::Cut, w!("Cu&t\tCtrl+X")),
    MenuItem::Command(Command::Copy, w!("&Copy\tCtrl+C")),
    MenuItem::Command(Command::Paste, w!("&Paste\tCtrl+V")),
    MenuItem::Separator,
    MenuItem::Command(Command::SelectAll, w!("Select &All\tCtrl+A")),
    MenuItem::Separator,
    MenuItem::Command(Command::GoToLine, w!("&Go to Line...\tCtrl+G")),
    MenuItem::Command(Command::InsertDateTime, w!("Insert &Date and Time\tF5")),
    MenuItem::Separator,
    MenuItem::Command(Command::Find, w!("&Find...\tCtrl+F")),
    MenuItem::Command(Command::FindNext, w!("Find &Next\tF3")),
    MenuItem::Command(Command::FindPrevious, w!("Find &Previous\tShift+F3")),
    MenuItem::Command(Command::Replace, w!("&Replace...\tCtrl+H")),
];

const ZOOM_ITEMS: &[MenuItem] = &[
    MenuItem::Command(Command::ZoomIn, w!("Zoom &In\tCtrl++")),
    MenuItem::Command(Command::ZoomOut, w!("Zoom &Out\tCtrl+-")),
    MenuItem::Command(
        Command::RestoreDefaultZoom,
        w!("&Restore Default Zoom\tCtrl+0"),
    ),
    MenuItem::Separator,
    MenuItem::Caption(w!("Current zoom: 100%")),
];

const VIEW_ITEMS: &[MenuItem] = &[
    MenuItem::Zoom,
    MenuItem::Separator,
    MenuItem::Command(Command::ToggleWordWrap, w!("&Word Wrap")),
    MenuItem::Separator,
    MenuItem::Command(Command::ChangeFont, w!("&Font...")),
    MenuItem::Command(Command::ResetFont, w!("Restore &Default Font")),
];

const MENUS: &[(&[MenuItem], PCWSTR)] = &[
    (FILE_ITEMS, w!("&File")),
    (EDIT_ITEMS, w!("&Edit")),
    (VIEW_ITEMS, w!("&View")),
];

struct AcceleratorSpec {
    command: Command,
    flags: ACCEL_VIRT_FLAGS,
    key: u16,
}

const CTRL: ACCEL_VIRT_FLAGS = ACCEL_VIRT_FLAGS(FCONTROL.0 | FVIRTKEY.0);
const CTRL_SHIFT: ACCEL_VIRT_FLAGS = ACCEL_VIRT_FLAGS(FCONTROL.0 | FSHIFT.0 | FVIRTKEY.0);
const NO_MODIFIER: ACCEL_VIRT_FLAGS = ACCEL_VIRT_FLAGS(FVIRTKEY.0);
const SHIFT: ACCEL_VIRT_FLAGS = ACCEL_VIRT_FLAGS(FSHIFT.0 | FVIRTKEY.0);

const ACCELERATOR_SPECS: &[AcceleratorSpec] = &[
    AcceleratorSpec {
        command: Command::New,
        flags: CTRL,
        key: VK_N.0,
    },
    AcceleratorSpec {
        command: Command::Open,
        flags: CTRL,
        key: VK_O.0,
    },
    AcceleratorSpec {
        command: Command::Save,
        flags: CTRL,
        key: VK_S.0,
    },
    AcceleratorSpec {
        command: Command::SaveAs,
        flags: CTRL_SHIFT,
        key: VK_S.0,
    },
    AcceleratorSpec {
        command: Command::CloseTab,
        flags: CTRL,
        key: VK_W.0,
    },
    AcceleratorSpec {
        command: Command::Undo,
        flags: CTRL,
        key: VK_Z.0,
    },
    AcceleratorSpec {
        command: Command::Redo,
        flags: CTRL,
        key: VK_Y.0,
    },
    AcceleratorSpec {
        command: Command::Cut,
        flags: CTRL,
        key: VK_X.0,
    },
    AcceleratorSpec {
        command: Command::Copy,
        flags: CTRL,
        key: VK_C.0,
    },
    AcceleratorSpec {
        command: Command::Paste,
        flags: CTRL,
        key: VK_V.0,
    },
    AcceleratorSpec {
        command: Command::SelectAll,
        flags: CTRL,
        key: VK_A.0,
    },
    AcceleratorSpec {
        command: Command::GoToLine,
        flags: CTRL,
        key: VK_G.0,
    },
    AcceleratorSpec {
        command: Command::InsertDateTime,
        flags: NO_MODIFIER,
        key: VK_F5.0,
    },
    AcceleratorSpec {
        command: Command::Find,
        flags: CTRL,
        key: VK_F.0,
    },
    AcceleratorSpec {
        command: Command::FindNext,
        flags: NO_MODIFIER,
        key: VK_F3.0,
    },
    AcceleratorSpec {
        command: Command::FindPrevious,
        flags: SHIFT,
        key: VK_F3.0,
    },
    AcceleratorSpec {
        command: Command::Replace,
        flags: CTRL,
        key: VK_H.0,
    },
    AcceleratorSpec {
        command: Command::ZoomIn,
        flags: CTRL,
        key: VK_OEM_PLUS.0,
    },
    AcceleratorSpec {
        command: Command::ZoomIn,
        flags: CTRL_SHIFT,
        key: VK_OEM_PLUS.0,
    },
    AcceleratorSpec {
        command: Command::ZoomIn,
        flags: CTRL,
        key: VK_ADD.0,
    },
    AcceleratorSpec {
        command: Command::ZoomOut,
        flags: CTRL,
        key: VK_OEM_MINUS.0,
    },
    AcceleratorSpec {
        command: Command::ZoomOut,
        flags: CTRL,
        key: VK_SUBTRACT.0,
    },
    AcceleratorSpec {
        command: Command::RestoreDefaultZoom,
        flags: CTRL,
        key: VK_0.0,
    },
    AcceleratorSpec {
        command: Command::DeleteNextWord,
        flags: CTRL,
        key: VK_DELETE.0,
    },
    AcceleratorSpec {
        command: Command::DeletePreviousWord,
        flags: CTRL,
        key: VK_BACK.0,
    },
];

/// Create the native menu bar. Ownership passes to the window after `SetMenu`.
pub fn create_menu_bar() -> Result<HMENU, String> {
    // SAFETY: CreateMenu takes no pointers and returns a new owned menu handle or an error.
    let menu_bar =
        unsafe { CreateMenu() }.map_err(|error| format!("failed to create menu: {error}"))?;

    for (items, title) in MENUS {
        let popup = match build_popup(items) {
            Ok(popup) => popup,
            Err(error) => {
                // SAFETY: `menu_bar` was created above and is not attached to a window.
                let _ = unsafe { DestroyMenu(menu_bar) };
                return Err(error);
            }
        };
        // SAFETY: Both handles are live and owned; MF_POPUP transfers `popup` ownership to
        // `menu_bar` on success, and `title` is a static null-terminated UTF-16 literal.
        if let Err(error) = unsafe { AppendMenuW(menu_bar, MF_POPUP, popup.0 as usize, *title) } {
            // SAFETY: `popup` was not attached because AppendMenuW failed; both menus are
            // still owned by this function.
            unsafe {
                let _ = DestroyMenu(popup);
                let _ = DestroyMenu(menu_bar);
            }
            return Err(format!("failed to add menu to menu bar: {error}"));
        }
    }

    Ok(menu_bar)
}

fn build_popup(items: &[MenuItem]) -> Result<HMENU, String> {
    // SAFETY: CreatePopupMenu takes no pointers and returns a new owned menu handle or an error.
    let popup = unsafe { CreatePopupMenu() }
        .map_err(|error| format!("failed to create popup menu: {error}"))?;

    for item in items {
        if let Err(error) = append_item(popup, item) {
            // SAFETY: `popup` was created here and has not been attached to a parent menu.
            let _ = unsafe { DestroyMenu(popup) };
            return Err(format!("failed to add menu item: {error}"));
        }
    }

    Ok(popup)
}

/// Append one item to `popup`. Submenus are created here and transferred to `popup` on success.
fn append_item(popup: HMENU, item: &MenuItem) -> windows::core::Result<()> {
    // SAFETY: `popup` is a live owned menu; labels are static null-terminated UTF-16 literals
    // (or null for separators). AppendMenuW copies the label into the menu.
    unsafe {
        match *item {
            MenuItem::Command(command, label) => AppendMenuW(popup, MF_STRING, command.id(), label),
            MenuItem::Disabled(command, label) => AppendMenuW(
                popup,
                MENU_ITEM_FLAGS(MF_STRING.0 | MF_GRAYED.0),
                command.id(),
                label,
            ),
            MenuItem::Caption(label) => {
                AppendMenuW(popup, MENU_ITEM_FLAGS(MF_STRING.0 | MF_GRAYED.0), 0, label)
            }
            MenuItem::Separator => AppendMenuW(popup, MF_SEPARATOR, 0, PCWSTR::null()),
            MenuItem::OpenRecent => append_recent_submenu(popup),
            MenuItem::Zoom => append_zoom_submenu(popup),
        }
    }
}

/// Owned Win32 accelerator table, destroyed when dropped.
pub struct Accelerators {
    handle: HACCEL,
}

impl Accelerators {
    /// Create the application keyboard accelerator table.
    pub fn create() -> Result<Self, String> {
        let entries: Vec<ACCEL> = ACCELERATOR_SPECS
            .iter()
            .map(|spec| ACCEL {
                fVirt: spec.flags,
                key: spec.key,
                cmd: spec.command.id() as u16,
            })
            .collect();
        // SAFETY: `entries` is a live slice of initialized ACCEL structs for the duration of
        // the call; CreateAcceleratorTableW copies the table and returns an owned handle.
        let handle = unsafe { CreateAcceleratorTableW(&entries) }
            .map_err(|error| format!("failed to create accelerators: {error}"))?;
        Ok(Self { handle })
    }

    /// Borrow the native accelerator handle for the message loop.
    pub fn handle(&self) -> HACCEL {
        self.handle
    }
}

impl Drop for Accelerators {
    fn drop(&mut self) {
        // SAFETY: `handle` was created by CreateAcceleratorTableW and is owned only by this
        // struct. Drop has no error channel; DestroyAcceleratorTable returns a BOOL result that
        // is intentionally ignored after the message loop has finished.
        let _ = unsafe { DestroyAcceleratorTable(self.handle) };
    }
}

/// Zero-based position of the File menu on the menu bar, and of Open Recent inside it.
/// Both follow from the order of `FILE_ITEMS`.
const FILE_MENU_POSITION: i32 = 0;
const OPEN_RECENT_POSITION: i32 = 2;
/// Zero-based position of the View menu on the menu bar, of Zoom inside it, and of the zoom
/// caption inside the Zoom submenu. They follow from the order of `MENUS`, `VIEW_ITEMS` and
/// `ZOOM_ITEMS`.
const VIEW_MENU_POSITION: i32 = 2;
const ZOOM_MENU_POSITION: i32 = 0;
const ZOOM_LABEL_POSITION: u32 = 4;

/// Append the empty Open Recent submenu to `popup`. Ownership of the submenu passes to `popup`.
/// Append the View → Zoom submenu. Its items come from `ZOOM_ITEMS`.
fn append_zoom_submenu(popup: HMENU) -> windows::core::Result<()> {
    // SAFETY: CreatePopupMenu takes no pointers and returns a new owned menu or an error.
    let submenu = unsafe { CreatePopupMenu()? };
    for item in ZOOM_ITEMS {
        if let Err(error) = append_item(submenu, item) {
            // SAFETY: `submenu` is not attached to any menu yet, so this function still owns it.
            let _ = unsafe { DestroyMenu(submenu) };
            return Err(error);
        }
    }
    // SAFETY: `popup` and `submenu` are live owned menus; MF_POPUP transfers `submenu` to
    // `popup` on success, and the label is a static null-terminated UTF-16 literal.
    if let Err(error) = unsafe { AppendMenuW(popup, MF_POPUP, submenu.0 as usize, w!("&Zoom")) } {
        // SAFETY: AppendMenuW failed, so `submenu` is not attached and is still owned here.
        let _ = unsafe { DestroyMenu(submenu) };
        return Err(error);
    }
    Ok(())
}

/// Keyboard hints shown at the right side of native menu items.
/// Keep this presentation mapping aligned with the accelerator table and initial menu labels.
fn command_shortcut(command: Command) -> Option<&'static str> {
    Some(match command {
        Command::New => "Ctrl+N",
        Command::Open => "Ctrl+O",
        Command::Save => "Ctrl+S",
        Command::SaveAs => "Ctrl+Shift+S",
        Command::CloseTab => "Ctrl+W",
        Command::Undo => "Ctrl+Z",
        Command::Redo => "Ctrl+Y",
        Command::Cut => "Ctrl+X",
        Command::Copy => "Ctrl+C",
        Command::Paste => "Ctrl+V",
        Command::SelectAll => "Ctrl+A",
        Command::GoToLine => "Ctrl+G",
        Command::InsertDateTime => "F5",
        Command::Find => "Ctrl+F",
        Command::FindNext => "F3",
        Command::FindPrevious => "Shift+F3",
        Command::Replace => "Ctrl+H",
        Command::ZoomIn => "Ctrl++",
        Command::ZoomOut => "Ctrl+-",
        Command::RestoreDefaultZoom => "Ctrl+0",
        _ => return None,
    })
}

/// Translate the labels of the existing native menus without rebuilding their handles.
pub fn apply_language(menu_bar: HMENU, language: Language) -> Result<(), String> {
    let top = [
        (0u32, Text::MenuFile),
        (1, Text::MenuEdit),
        (2, Text::MenuView),
    ];
    for (position, key) in top {
        let popup = unsafe { GetSubMenu(menu_bar, position as i32) };
        if popup.0.is_null() {
            return Err("a main menu is missing".to_string());
        }
        let label = to_wide_null(i18n::text(language, key));
        unsafe {
            ModifyMenuW(
                menu_bar,
                position,
                MENU_ITEM_FLAGS(MF_BYPOSITION.0 | MF_STRING.0 | MF_POPUP.0),
                popup.0 as usize,
                PCWSTR(label.as_ptr()),
            )
        }
        .map_err(|error| format!("failed to translate menu: {error}"))?;
    }
    let file = unsafe { GetSubMenu(menu_bar, 0) };
    let edit = unsafe { GetSubMenu(menu_bar, 1) };
    let view = unsafe { GetSubMenu(menu_bar, 2) };
    let zoom = unsafe { GetSubMenu(view, 0) };
    let recent = unsafe { GetSubMenu(file, OPEN_RECENT_POSITION) };
    let commands = [
        (file, Command::New, Text::NewTab),
        (file, Command::Open, Text::Open),
        (file, Command::Save, Text::Save),
        (file, Command::SaveAs, Text::SaveAs),
        (file, Command::CloseTab, Text::CloseTab),
        (file, Command::Settings, Text::Settings),
        (file, Command::SetDefaultApp, Text::SetDefaultApp),
        (file, Command::About, Text::About),
        (file, Command::Exit, Text::Exit),
        (edit, Command::Undo, Text::Undo),
        (edit, Command::Redo, Text::Redo),
        (edit, Command::Cut, Text::Cut),
        (edit, Command::Copy, Text::Copy),
        (edit, Command::Paste, Text::Paste),
        (edit, Command::SelectAll, Text::SelectAll),
        (edit, Command::GoToLine, Text::GoToLine),
        (edit, Command::InsertDateTime, Text::InsertDateTime),
        (edit, Command::Find, Text::Find),
        (edit, Command::FindNext, Text::FindNext),
        (edit, Command::FindPrevious, Text::FindPrevious),
        (edit, Command::Replace, Text::Replace),
        (zoom, Command::ZoomIn, Text::ZoomIn),
        (zoom, Command::ZoomOut, Text::ZoomOut),
        (zoom, Command::RestoreDefaultZoom, Text::RestoreDefaultZoom),
        (view, Command::ToggleWordWrap, Text::WordWrap),
        (view, Command::ChangeFont, Text::Font),
        (view, Command::ResetFont, Text::RestoreDefaultFont),
    ];
    for (menu, command, key) in commands {
        let translated = i18n::text(language, key);
        let label = match command_shortcut(command) {
            Some(shortcut) => format!("{translated}\t{shortcut}"),
            None => translated.to_string(),
        };
        let label = to_wide_null(&label);
        unsafe {
            ModifyMenuW(
                menu,
                command.id() as u32,
                MENU_ITEM_FLAGS(MF_BYCOMMAND.0 | MF_STRING.0),
                command.id(),
                PCWSTR(label.as_ptr()),
            )
        }
        .map_err(|error| format!("failed to translate menu item: {error}"))?;
    }
    for (menu, position, key, submenu) in [
        (file, OPEN_RECENT_POSITION as u32, Text::OpenRecent, recent),
        (view, ZOOM_MENU_POSITION as u32, Text::Zoom, zoom),
    ] {
        let label = to_wide_null(i18n::text(language, key));
        unsafe {
            ModifyMenuW(
                menu,
                position,
                MENU_ITEM_FLAGS(MF_BYPOSITION.0 | MF_STRING.0 | MF_POPUP.0),
                submenu.0 as usize,
                PCWSTR(label.as_ptr()),
            )
        }
        .map_err(|error| format!("failed to translate submenu: {error}"))?;
    }
    Ok(())
}

/// Show whether word wrap is on for the active document, with a check mark on View → Word Wrap.
pub fn refresh_word_wrap_check(menu_bar: HMENU, wrap: bool) -> Result<(), String> {
    // SAFETY: GetSubMenu takes no pointers and returns a handle owned by `menu_bar`, or null.
    let view_menu = unsafe { GetSubMenu(menu_bar, VIEW_MENU_POSITION) };
    if view_menu.0.is_null() {
        return Err("the View menu is missing".to_string());
    }
    let check = if wrap { MF_CHECKED } else { MF_UNCHECKED };
    // SAFETY: `view_menu` is a live submenu; the item is found by command identifier. CheckMenuItem
    // takes no pointers and returns (DWORD)-1 when the item does not exist.
    let previous = unsafe {
        CheckMenuItem(
            view_menu,
            Command::ToggleWordWrap.id() as u32,
            MF_BYCOMMAND.0 | check.0,
        )
    };
    if previous == u32::MAX {
        return Err("the View menu has no Word Wrap entry".to_string());
    }
    Ok(())
}

/// Show the zoom percentage of the active document in the caption of View → Zoom.
pub fn refresh_zoom_label(menu_bar: HMENU, percent: u16) -> Result<(), String> {
    // SAFETY: GetSubMenu takes no pointers and returns a handle owned by `menu_bar`, or null.
    let view_menu = unsafe { GetSubMenu(menu_bar, VIEW_MENU_POSITION) };
    // SAFETY: as above, for the Zoom submenu inside the View menu.
    let zoom_menu = unsafe { GetSubMenu(view_menu, ZOOM_MENU_POSITION) };
    if view_menu.0.is_null() || zoom_menu.0.is_null() {
        return Err("the View menu has no Zoom entry".to_string());
    }

    let label = to_wide_null(&ZoomLevel::from_percent(percent).label());
    // SAFETY: `zoom_menu` is a live submenu and `label` is a live null-terminated buffer that
    // ModifyMenuW copies. The caption has identifier 0 and stays greyed.
    unsafe {
        ModifyMenuW(
            zoom_menu,
            ZOOM_LABEL_POSITION,
            MENU_ITEM_FLAGS(MF_BYPOSITION.0 | MF_STRING.0 | MF_GRAYED.0),
            0,
            PCWSTR(label.as_ptr()),
        )
    }
    .map_err(|error| format!("failed to update zoom label: {error}"))
}

fn append_recent_submenu(popup: HMENU) -> windows::core::Result<()> {
    // SAFETY: CreatePopupMenu takes no pointers and returns a new owned menu or an error.
    let submenu = unsafe { CreatePopupMenu()? };
    // SAFETY: `popup` and `submenu` are live owned menus; MF_POPUP transfers `submenu` to
    // `popup` on success, and the label is a static null-terminated UTF-16 literal.
    if let Err(error) =
        unsafe { AppendMenuW(popup, MF_POPUP, submenu.0 as usize, w!("Open &Recent")) }
    {
        // SAFETY: AppendMenuW failed, so `submenu` is not attached and is still owned here.
        let _ = unsafe { DestroyMenu(submenu) };
        return Err(error);
    }
    Ok(())
}

/// Replace the entries of the Open Recent submenu with `paths` (newest first). Each entry gets
/// the identifier from `recent::recent_menu_id`, so the caller maps clicks back to indices.
/// Also appends the "Clear Recent Files" command.
pub fn refresh_recent_menu(
    menu_bar: HMENU,
    paths: &[String],
    language: Language,
) -> Result<(), String> {
    // SAFETY: GetSubMenu takes no pointers and returns a handle owned by `menu_bar`, or null.
    let file_menu = unsafe { GetSubMenu(menu_bar, FILE_MENU_POSITION) };
    // SAFETY: as above, for the Open Recent item inside the File menu.
    let recent_menu = unsafe { GetSubMenu(file_menu, OPEN_RECENT_POSITION) };
    if file_menu.0.is_null() || recent_menu.0.is_null() {
        return Err("the File menu has no Open Recent entry".to_string());
    }

    // SAFETY: `recent_menu` is a live submenu; GetMenuItemCount takes no pointers.
    while unsafe { GetMenuItemCount(recent_menu) } > 0 {
        // SAFETY: `recent_menu` is live; deleting by position takes no pointers.
        unsafe { DeleteMenu(recent_menu, 0, MF_BYPOSITION) }
            .map_err(|error| format!("failed to clear recent files menu: {error}"))?;
    }

    if paths.is_empty() {
        let label = to_wide_null(i18n::text(language, Text::NoRecentFiles));
        // SAFETY: `label` is a live null-terminated buffer that AppendMenuW copies.
        unsafe {
            AppendMenuW(
                recent_menu,
                MENU_ITEM_FLAGS(MF_STRING.0 | MF_GRAYED.0),
                0,
                PCWSTR(label.as_ptr()),
            )
        }
        .map_err(|error| format!("failed to add recent files menu item: {error}"))?;
        return Ok(());
    }

    for (index, path) in paths.iter().enumerate().take(recent::MAX_RECENT_FILES) {
        let label = to_wide_null(&recent::menu_label(index, path));
        // SAFETY: `label` is a live null-terminated buffer that AppendMenuW copies.
        unsafe {
            AppendMenuW(
                recent_menu,
                MF_STRING,
                recent::recent_menu_id(index),
                PCWSTR(label.as_ptr()),
            )
        }
        .map_err(|error| format!("failed to add recent file menu item: {error}"))?;
    }

    // SAFETY: a separator has no label; PCWSTR::null() is the documented value for it.
    unsafe { AppendMenuW(recent_menu, MF_SEPARATOR, 0, PCWSTR::null()) }
        .map_err(|error| format!("failed to add separator: {error}"))?;
    let clear_id = Command::ClearRecentFiles.id();
    // SAFETY: the label is a static null-terminated UTF-16 literal.
    let clear_label = to_wide_null(i18n::text(language, Text::ClearRecentFiles));
    unsafe {
        AppendMenuW(
            recent_menu,
            MF_STRING,
            clear_id,
            PCWSTR(clear_label.as_ptr()),
        )
    }
    .map_err(|error| format!("failed to add clear recent files item: {error}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        AcceleratorSpec, Command, MenuItem, ACCELERATOR_SPECS, FCONTROL, FSHIFT, FVIRTKEY, VK_0,
        VK_F5, VK_OEM_MINUS, VK_OEM_PLUS, ZOOM_ITEMS, ZOOM_LABEL_POSITION,
    };
    use std::collections::HashSet;
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ADD, VK_F, VK_F3, VK_H, VK_SUBTRACT};

    #[test]
    fn find_and_replace_shortcuts_are_bound_to_the_standard_keys() {
        let bound = |command: Command| {
            ACCELERATOR_SPECS
                .iter()
                .filter(|spec| spec.command == command)
                .map(|spec| (spec.flags.0, spec.key))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            bound(Command::Find),
            vec![(FCONTROL.0 | FVIRTKEY.0, VK_F.0)]
        );
        assert_eq!(bound(Command::FindNext), vec![(FVIRTKEY.0, VK_F3.0)]);
        assert_eq!(
            bound(Command::FindPrevious),
            vec![(FSHIFT.0 | FVIRTKEY.0, VK_F3.0)]
        );
        assert_eq!(
            bound(Command::Replace),
            vec![(FCONTROL.0 | FVIRTKEY.0, VK_H.0)]
        );
    }

    #[test]
    fn translated_menu_labels_keep_their_keyboard_shortcuts() {
        assert_eq!(super::command_shortcut(Command::Save), Some("Ctrl+S"));
        assert_eq!(super::command_shortcut(Command::Find), Some("Ctrl+F"));
        assert_eq!(super::command_shortcut(Command::FindNext), Some("F3"));
        assert_eq!(
            super::command_shortcut(Command::FindPrevious),
            Some("Shift+F3")
        );
        assert_eq!(super::command_shortcut(Command::InsertDateTime), Some("F5"));
        assert_eq!(super::command_shortcut(Command::Settings), None);
    }

    #[test]
    fn command_ids_are_unique_and_round_trip() {
        let mut ids = HashSet::new();
        for command in Command::ALL {
            let id = command.id();
            assert!(id != 0, "command {command:?} must have a non-zero id");
            assert!(id <= u16::MAX as usize, "command id must fit ACCEL.cmd");
            assert!(ids.insert(id), "duplicate command id {id}");
            assert_eq!(Command::from_id(id), Some(command));
        }
    }

    #[test]
    fn unknown_command_ids_are_rejected() {
        assert_eq!(Command::from_id(0), None);
        assert_eq!(Command::from_id(9999), None);
    }

    #[test]
    fn insert_date_time_is_bound_to_plain_f5() {
        let spec = ACCELERATOR_SPECS
            .iter()
            .find(|spec| spec.command == Command::InsertDateTime)
            .expect("Insert Date and Time needs an accelerator");
        assert_eq!(spec.key, VK_F5.0);
        assert_eq!(spec.flags.0, FVIRTKEY.0, "F5 must not require a modifier");
    }

    #[test]
    fn zoom_shortcuts_are_control_plus_plus_minus_and_zero() {
        let find = |command: Command| {
            ACCELERATOR_SPECS
                .iter()
                .filter(|spec| spec.command == command)
                .map(|spec| (spec.flags.0, spec.key))
                .collect::<Vec<_>>()
        };
        let ctrl = FCONTROL.0 | FVIRTKEY.0;
        let zoom_in = find(Command::ZoomIn);
        assert!(
            zoom_in.contains(&(ctrl, VK_OEM_PLUS.0)),
            "Zoom In must work where the plus key needs no Shift"
        );
        assert!(
            zoom_in.contains(&(ctrl | FSHIFT.0, VK_OEM_PLUS.0)),
            "Zoom In must also work where plus is typed with Shift"
        );
        assert_eq!(
            find(Command::ZoomOut),
            vec![(ctrl, VK_OEM_MINUS.0), (ctrl, VK_SUBTRACT.0)]
        );
        assert_eq!(find(Command::RestoreDefaultZoom), vec![(ctrl, VK_0.0)]);
    }

    #[test]
    fn zoom_includes_numpad_add_and_subtract_with_control() {
        let has_spec = |command: Command, key: u16| {
            ACCELERATOR_SPECS.iter().any(|spec| {
                spec.command == command
                    && spec.flags.0 == (FCONTROL.0 | FVIRTKEY.0)
                    && spec.key == key
            })
        };
        assert!(
            has_spec(Command::ZoomIn, VK_ADD.0),
            "Ctrl+numpad + must zoom in"
        );
        assert!(
            has_spec(Command::ZoomOut, VK_SUBTRACT.0),
            "Ctrl+numpad - must zoom out"
        );
    }

    #[test]
    fn zoom_label_position_is_the_caption_inside_the_zoom_items() {
        let caption = ZOOM_ITEMS
            .iter()
            .position(|item| matches!(item, MenuItem::Caption(_)))
            .expect("the Zoom submenu needs a caption for the current level");
        assert_eq!(caption as u32, ZOOM_LABEL_POSITION);
    }

    #[test]
    fn accelerator_shortcuts_are_unique_and_include_required_commands() {
        let mut keys = HashSet::new();
        for spec in ACCELERATOR_SPECS {
            let AcceleratorSpec {
                command,
                flags,
                key,
            } = *spec;
            assert!(
                keys.insert((flags.0, key)),
                "duplicate accelerator for {command:?}"
            );
            assert!(command.id() <= u16::MAX as usize);
        }
        for command in [
            Command::New,
            Command::Open,
            Command::Save,
            Command::SaveAs,
            Command::CloseTab,
            Command::Undo,
            Command::Redo,
            Command::Cut,
            Command::Copy,
            Command::Paste,
            Command::SelectAll,
            Command::GoToLine,
            Command::InsertDateTime,
            Command::ZoomIn,
            Command::ZoomOut,
            Command::RestoreDefaultZoom,
            Command::DeleteNextWord,
            Command::DeletePreviousWord,
            Command::Find,
            Command::FindNext,
            Command::FindPrevious,
            Command::Replace,
        ] {
            assert!(
                ACCELERATOR_SPECS.iter().any(|spec| spec.command == command),
                "missing accelerator for {command:?}"
            );
        }
    }
}
