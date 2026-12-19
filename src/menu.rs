//! Native menus, commands, and keyboard accelerators.

use windows::core::{w, PCWSTR};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_A, VK_BACK, VK_C, VK_DELETE, VK_G, VK_N, VK_O, VK_S, VK_V, VK_W, VK_X, VK_Y, VK_Z,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateAcceleratorTableW, CreateMenu, CreatePopupMenu, DestroyAcceleratorTable,
    DestroyMenu, ACCEL, ACCEL_VIRT_FLAGS, FCONTROL, FSHIFT, FVIRTKEY, HACCEL, HMENU,
    MENU_ITEM_FLAGS, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING,
};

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
}

impl Command {
    /// All commands in stable order.
    pub const ALL: [Self; 16] = [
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
}

const FILE_ITEMS: &[MenuItem] = &[
    MenuItem::Command(Command::New, w!("New &Tab\tCtrl+N")),
    MenuItem::Command(Command::Open, w!("&Open...\tCtrl+O")),
    MenuItem::Command(Command::Save, w!("&Save\tCtrl+S")),
    MenuItem::Command(Command::SaveAs, w!("Save &As...\tCtrl+Shift+S")),
    MenuItem::Command(Command::CloseTab, w!("&Close Tab\tCtrl+W")),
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
];

const HELP_ITEMS: &[MenuItem] = &[MenuItem::Command(Command::About, w!("&About JustNotes"))];

const MENUS: &[(&[MenuItem], PCWSTR)] = &[
    (FILE_ITEMS, w!("&File")),
    (EDIT_ITEMS, w!("&Edit")),
    (HELP_ITEMS, w!("&Help")),
];

struct AcceleratorSpec {
    command: Command,
    flags: ACCEL_VIRT_FLAGS,
    key: u16,
}

const CTRL: ACCEL_VIRT_FLAGS = ACCEL_VIRT_FLAGS(FCONTROL.0 | FVIRTKEY.0);
const CTRL_SHIFT: ACCEL_VIRT_FLAGS = ACCEL_VIRT_FLAGS(FCONTROL.0 | FSHIFT.0 | FVIRTKEY.0);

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
        // SAFETY: `popup` is a live owned menu; labels are static null-terminated UTF-16
        // literals (or null for separators). AppendMenuW copies the label into the menu.
        let result = unsafe {
            match *item {
                MenuItem::Command(command, label) => {
                    AppendMenuW(popup, MF_STRING, command.id(), label)
                }
                MenuItem::Disabled(command, label) => AppendMenuW(
                    popup,
                    MENU_ITEM_FLAGS(MF_STRING.0 | MF_GRAYED.0),
                    command.id(),
                    label,
                ),
                MenuItem::Separator => AppendMenuW(popup, MF_SEPARATOR, 0, PCWSTR::null()),
            }
        };
        if let Err(error) = result {
            // SAFETY: `popup` was created here and has not been attached to a parent menu.
            let _ = unsafe { DestroyMenu(popup) };
            return Err(format!("failed to add menu item: {error}"));
        }
    }

    Ok(popup)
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

#[cfg(test)]
mod tests {
    use super::{AcceleratorSpec, Command, ACCELERATOR_SPECS};
    use std::collections::HashSet;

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
            Command::DeleteNextWord,
            Command::DeletePreviousWord,
        ] {
            assert!(
                ACCELERATOR_SPECS.iter().any(|spec| spec.command == command),
                "missing accelerator for {command:?}"
            );
        }
    }
}
