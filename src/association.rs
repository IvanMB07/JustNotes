//! Per-user Windows registration so JustNotes can be chosen as the `.txt` default app.

use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_NONE,
    REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::UI::Shell::{
    SHChangeNotify, SetCurrentProcessExplicitAppUserModelID, ShellExecuteW, SHCNE_ASSOCCHANGED,
    SHCNF_IDLIST,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::win32::to_wide_null;

/// Per-user application name used for `RegisteredApplications` and the `AppUserModelID`.
pub const APP_USER_MODEL_ID: &str = "JustNotes";
/// File-type ProgID that identifies JustNotes as a `.txt` handler.
pub const PROG_ID: &str = "JustNotes.txt";
/// File extension registered by this module.
pub const EXTENSION: &str = ".txt";

const CLASSES_ROOT: &str = r"Software\Classes";
const CAPABILITIES_KEY: &str = r"Software\JustNotes\Capabilities";
const REGISTERED_APPLICATIONS_KEY: &str = r"Software\RegisteredApplications";

/// Command line Windows runs when a `.txt` file is opened with JustNotes.
pub fn open_command(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}

/// Settings URI that opens the Windows Default apps page for JustNotes.
pub fn default_apps_uri() -> String {
    format!("ms-settings:defaultapps?registeredAppUser={APP_USER_MODEL_ID}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RegistryWrite {
    String {
        subkey: String,
        value: Option<&'static str>,
        data: String,
    },
    Flag {
        subkey: String,
        value: &'static str,
    },
}

fn registration_writes(exe: &Path) -> Vec<RegistryWrite> {
    let exe_display = exe.display().to_string();
    let exe_name = exe
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "justnotes.exe".to_string());
    let command = open_command(exe);
    let default_icon = format!("\"{exe_display}\",0");
    let open_icon = format!("\"{exe_display}\"");
    let prog_id_key = format!(r"{CLASSES_ROOT}\{PROG_ID}");
    let application_key = format!(r"{CLASSES_ROOT}\Applications\{exe_name}");

    vec![
        RegistryWrite::String {
            subkey: prog_id_key.clone(),
            value: None,
            data: "JustNotes text document".to_string(),
        },
        RegistryWrite::String {
            subkey: prog_id_key.clone(),
            value: Some("AppUserModelID"),
            data: APP_USER_MODEL_ID.to_string(),
        },
        RegistryWrite::String {
            subkey: format!(r"{prog_id_key}\DefaultIcon"),
            value: None,
            data: default_icon.clone(),
        },
        RegistryWrite::String {
            subkey: format!(r"{prog_id_key}\shell\open"),
            value: Some("Icon"),
            data: open_icon.clone(),
        },
        RegistryWrite::String {
            subkey: format!(r"{prog_id_key}\shell\open\command"),
            value: None,
            data: command.clone(),
        },
        RegistryWrite::String {
            subkey: application_key.clone(),
            value: Some("FriendlyAppName"),
            data: APP_USER_MODEL_ID.to_string(),
        },
        RegistryWrite::String {
            subkey: format!(r"{application_key}\DefaultIcon"),
            value: None,
            data: default_icon.clone(),
        },
        RegistryWrite::String {
            subkey: format!(r"{application_key}\shell\open"),
            value: Some("Icon"),
            data: open_icon,
        },
        RegistryWrite::String {
            subkey: format!(r"{application_key}\shell\open\command"),
            value: None,
            data: command,
        },
        // Offer JustNotes in the Open With list without changing the current .txt default.
        RegistryWrite::Flag {
            subkey: format!(r"{CLASSES_ROOT}\{EXTENSION}\OpenWithProgids"),
            value: PROG_ID,
        },
        RegistryWrite::String {
            subkey: CAPABILITIES_KEY.to_string(),
            value: Some("ApplicationName"),
            data: APP_USER_MODEL_ID.to_string(),
        },
        RegistryWrite::String {
            subkey: CAPABILITIES_KEY.to_string(),
            value: Some("ApplicationDescription"),
            data: "A lightweight native Windows text editor.".to_string(),
        },
        RegistryWrite::String {
            subkey: CAPABILITIES_KEY.to_string(),
            value: Some("ApplicationIcon"),
            data: default_icon,
        },
        RegistryWrite::String {
            subkey: format!(r"{CAPABILITIES_KEY}\FileAssociations"),
            value: Some(EXTENSION),
            data: PROG_ID.to_string(),
        },
        RegistryWrite::String {
            subkey: REGISTERED_APPLICATIONS_KEY.to_string(),
            value: Some(APP_USER_MODEL_ID),
            data: CAPABILITIES_KEY.to_string(),
        },
        RegistryWrite::String {
            subkey: format!(r"{CLASSES_ROOT}\AppUserModelId\{APP_USER_MODEL_ID}"),
            value: Some("DisplayName"),
            data: APP_USER_MODEL_ID.to_string(),
        },
    ]
}

/// Give the process an explicit application identity so Windows UI groups and lists it.
pub fn set_app_user_model_id() -> Result<(), String> {
    let app_id = to_wide_null(APP_USER_MODEL_ID);
    // SAFETY: `app_id` is a live null-terminated UTF-16 buffer for this synchronous call.
    unsafe { SetCurrentProcessExplicitAppUserModelID(PCWSTR(app_id.as_ptr())) }
        .map_err(|error| format!("failed to set the AppUserModelID: {error}"))
}

/// Register JustNotes as a per-user handler for `.txt` files and notify the shell.
pub fn register_txt(exe: &Path) -> Result<(), String> {
    for write in registration_writes(exe) {
        match write {
            RegistryWrite::String {
                subkey,
                value,
                data,
            } => write_registry_string(&subkey, value, &data)?,
            RegistryWrite::Flag { subkey, value } => write_registry_flag(&subkey, value)?,
        }
    }
    notify_associations_changed();
    Ok(())
}

/// Open the Windows Default apps settings page for JustNotes.
pub fn open_default_apps_settings() -> Result<(), String> {
    let uri = to_wide_null(&default_apps_uri());
    // SAFETY: `uri` is a live null-terminated UTF-16 buffer; `PCWSTR::null()` asks
    // ShellExecuteW to use the default verb and no parameters or directory. ShellExecuteW
    // returns a value greater than 32 on success and retains no pointers.
    let result = unsafe {
        ShellExecuteW(
            HWND::default(),
            PCWSTR::null(),
            PCWSTR(uri.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        return Err("could not open the Windows Default Apps settings page".to_string());
    }
    Ok(())
}

fn notify_associations_changed() {
    // SAFETY: with null item pointers, SHChangeNotify only notifies the shell that file
    // associations changed; it retains no pointers after returning.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

fn write_registry_string(subkey: &str, value: Option<&str>, data: &str) -> Result<(), String> {
    let wide = to_wide_null(data);
    let mut bytes = Vec::with_capacity(wide.len() * 2);
    for unit in wide {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    write_registry_value(subkey, value, REG_SZ, Some(&bytes))
}

fn write_registry_flag(subkey: &str, value: &str) -> Result<(), String> {
    write_registry_value(subkey, Some(value), REG_NONE, None)
}

fn write_registry_value(
    subkey: &str,
    value: Option<&str>,
    kind: REG_VALUE_TYPE,
    data: Option<&[u8]>,
) -> Result<(), String> {
    let wide_subkey = to_wide_null(subkey);
    let mut key = HKEY::default();
    // SAFETY: `wide_subkey` is a live null-terminated UTF-16 buffer; the class, security and
    // disposition pointers are intentionally null; `key` is a valid writable HKEY.
    let created = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wide_subkey.as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
    };
    if created.0 != 0 {
        return Err(format!(
            "could not open registry key HKCU\\{subkey} (Win32 error {})",
            created.0
        ));
    }
    let wide_value = to_wide_null(value.unwrap_or(""));
    // SAFETY: `key` was opened above and is live; `wide_value` and `data` remain alive for
    // this synchronous call, and the registry copies the bytes before returning.
    let written = unsafe { RegSetValueExW(key, PCWSTR(wide_value.as_ptr()), 0, kind, data) };
    // SAFETY: `key` was opened above and is closed exactly once here.
    let closed = unsafe { RegCloseKey(key) };
    if written.0 != 0 {
        return Err(format!(
            "could not write registry value under HKCU\\{subkey} (Win32 error {})",
            written.0
        ));
    }
    if closed.0 != 0 {
        return Err(format!(
            "could not close registry key HKCU\\{subkey} (Win32 error {})",
            closed.0
        ));
    }
    Ok(())
}

#[cfg(test)]
fn delete_registry_tree(subkey: &str) {
    use windows::Win32::System::Registry::RegDeleteTreeW;
    let wide = to_wide_null(subkey);
    // SAFETY: `wide` is a live null-terminated UTF-16 buffer; RegDeleteTreeW only deletes the
    // named subkey under HKCU and retains no pointers. Failures are ignored in test cleanup.
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(wide.as_ptr()));
    }
}

#[cfg(test)]
fn delete_registry_value(subkey: &str, value: &str) {
    use windows::Win32::System::Registry::{
        RegDeleteValueW, RegOpenKeyExW, KEY_SET_VALUE as KEY_WRITE_VALUE,
    };
    let wide_subkey = to_wide_null(subkey);
    let mut key = HKEY::default();
    // SAFETY: `wide_subkey` is a live null-terminated UTF-16 buffer and `key` is writable.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wide_subkey.as_ptr()),
            0,
            KEY_WRITE_VALUE,
            &mut key,
        )
    };
    if opened.0 != 0 {
        return;
    }
    let wide_value = to_wide_null(value);
    // SAFETY: `key` is live; `wide_value` is live and null-terminated; the value is ours.
    unsafe {
        let _ = RegDeleteValueW(key, PCWSTR(wide_value.as_ptr()));
        let _ = RegCloseKey(key);
    }
}

#[cfg(test)]
fn registry_key_exists(subkey: &str) -> bool {
    use windows::Win32::System::Registry::{RegOpenKeyExW, KEY_READ};
    let wide = to_wide_null(subkey);
    let mut key = HKEY::default();
    // SAFETY: `wide` is a live null-terminated UTF-16 buffer and `key` is writable.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wide.as_ptr()),
            0,
            KEY_READ,
            &mut key,
        )
    };
    if opened.0 != 0 {
        return false;
    }
    // SAFETY: `key` was opened above and is closed exactly once.
    let _ = unsafe { RegCloseKey(key) };
    true
}

#[cfg(test)]
fn registry_value_exists(subkey: &str, value: Option<&str>) -> bool {
    use windows::Win32::System::Registry::{RegOpenKeyExW, RegQueryValueExW, KEY_READ};
    let wide_subkey = to_wide_null(subkey);
    let mut key = HKEY::default();
    // SAFETY: `wide_subkey` is a live null-terminated UTF-16 buffer and `key` is writable.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wide_subkey.as_ptr()),
            0,
            KEY_READ,
            &mut key,
        )
    };
    if opened.0 != 0 {
        return false;
    }
    let wide_value = to_wide_null(value.unwrap_or(""));
    let mut size = 0u32;
    // SAFETY: `key` is live; `wide_value` is live and null-terminated; `size` is writable.
    let queried = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(wide_value.as_ptr()),
            None,
            None,
            None,
            Some(&mut size),
        )
    };
    // SAFETY: `key` was opened above and is closed exactly once.
    let _ = unsafe { RegCloseKey(key) };
    queried.0 == 0
}

#[cfg(test)]
fn read_registry_string(subkey: &str, value: Option<&str>) -> Option<String> {
    use windows::Win32::System::Registry::{RegOpenKeyExW, RegQueryValueExW, KEY_READ};
    let wide_subkey = to_wide_null(subkey);
    let mut key = HKEY::default();
    // SAFETY: `wide_subkey` is a live null-terminated UTF-16 buffer and `key` is writable.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wide_subkey.as_ptr()),
            0,
            KEY_READ,
            &mut key,
        )
    };
    if opened.0 != 0 {
        return None;
    }
    let wide_value = to_wide_null(value.unwrap_or(""));
    let mut kind = REG_SZ;
    let mut size = 0u32;
    // SAFETY: `key` is live; `wide_value` is live and null-terminated; `kind` and `size` are
    // writable; the size query passes a null data pointer.
    let sized = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(wide_value.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut size),
        )
    };
    if sized.0 != 0 || kind != REG_SZ || size == 0 {
        // SAFETY: `key` was opened above and is closed exactly once.
        let _ = unsafe { RegCloseKey(key) };
        return None;
    }
    let mut bytes = vec![0u8; size as usize];
    // SAFETY: `key` is live; `bytes` has `size` writable bytes; `wide_value` is null-terminated.
    let queried = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(wide_value.as_ptr()),
            None,
            Some(&mut kind),
            Some(bytes.as_mut_ptr()),
            Some(&mut size),
        )
    };
    // SAFETY: `key` was opened above and is closed exactly once.
    let _ = unsafe { RegCloseKey(key) };
    if queried.0 != 0 || kind != REG_SZ {
        return None;
    }
    let (pairs, _) = bytes.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    let end = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    String::from_utf16(&units[..end]).ok()
}

#[cfg(test)]
mod tests {
    use super::{
        default_apps_uri, delete_registry_tree, delete_registry_value, open_command,
        read_registry_string, register_txt, registration_writes, registry_key_exists,
        registry_value_exists, RegistryWrite, APP_USER_MODEL_ID, EXTENSION, PROG_ID,
    };
    use std::path::Path;

    #[test]
    fn open_command_quotes_the_executable_and_keeps_the_file_placeholder() {
        let exe = Path::new(r"C:\Program Files\JustNotes\justnotes.exe");
        assert_eq!(
            open_command(exe),
            r#""C:\Program Files\JustNotes\justnotes.exe" "%1""#
        );
    }

    #[test]
    fn default_apps_uri_targets_the_registered_app_user() {
        assert_eq!(
            default_apps_uri(),
            "ms-settings:defaultapps?registeredAppUser=JustNotes"
        );
    }

    #[test]
    fn registration_writes_expose_justnotes_for_txt_without_changing_the_default() {
        let exe = Path::new(r"C:\Program Files\JustNotes\justnotes.exe");
        let writes = registration_writes(exe);

        let command = r#""C:\Program Files\JustNotes\justnotes.exe" "%1""#;
        assert!(writes.contains(&RegistryWrite::String {
            subkey: format!(r"Software\Classes\{PROG_ID}\shell\open\command"),
            value: None,
            data: command.to_string(),
        }));
        assert!(writes.contains(&RegistryWrite::String {
            subkey: format!(r"Software\Classes\{PROG_ID}"),
            value: Some("AppUserModelID"),
            data: APP_USER_MODEL_ID.to_string(),
        }));
        assert!(writes.contains(&RegistryWrite::String {
            subkey: r"Software\Classes\Applications\justnotes.exe\shell\open\command".to_string(),
            value: None,
            data: command.to_string(),
        }));
        assert!(writes.contains(&RegistryWrite::Flag {
            subkey: format!(r"Software\Classes\{EXTENSION}\OpenWithProgids"),
            value: PROG_ID,
        }));
        assert!(writes.contains(&RegistryWrite::String {
            subkey: r"Software\JustNotes\Capabilities\FileAssociations".to_string(),
            value: Some(EXTENSION),
            data: PROG_ID.to_string(),
        }));
        assert!(writes.contains(&RegistryWrite::String {
            subkey: r"Software\RegisteredApplications".to_string(),
            value: Some(APP_USER_MODEL_ID),
            data: r"Software\JustNotes\Capabilities".to_string(),
        }));

        // Registering must never overwrite the current `.txt` default value.
        assert!(
            !writes.iter().any(|write| matches!(
                write,
                RegistryWrite::String { subkey, value: None, .. }
                    if subkey == r"Software\Classes\.txt"
            )),
            "registration must not change the .txt default value"
        );
    }

    struct RegistryCleanup;

    impl Drop for RegistryCleanup {
        fn drop(&mut self) {
            delete_registry_value(
                &format!(r"Software\Classes\{EXTENSION}\OpenWithProgids"),
                PROG_ID,
            );
            delete_registry_tree(&format!(r"Software\Classes\{PROG_ID}"));
            delete_registry_tree(r"Software\Classes\Applications\justnotes-registry-test.exe");
            delete_registry_tree(r"Software\JustNotes");
            delete_registry_value(r"Software\RegisteredApplications", APP_USER_MODEL_ID);
            delete_registry_tree(&format!(
                r"Software\Classes\AppUserModelId\{APP_USER_MODEL_ID}"
            ));
        }
    }

    #[test]
    #[ignore = "writes to the current user's registry; run manually on Windows"]
    fn registers_the_txt_handler_in_the_real_registry() {
        use std::path::PathBuf;

        let prog_id = format!(r"Software\Classes\{PROG_ID}");
        let open_with = format!(r"Software\Classes\{EXTENSION}\OpenWithProgids");
        let application = r"Software\Classes\Applications\justnotes-registry-test.exe";
        let capabilities = r"Software\JustNotes";
        let registered = r"Software\RegisteredApplications";
        let app_model = format!(r"Software\Classes\AppUserModelId\{APP_USER_MODEL_ID}");

        let preexisting = registry_key_exists(&prog_id)
            || registry_key_exists(application)
            || registry_key_exists(capabilities)
            || registry_key_exists(&app_model)
            || registry_value_exists(registered, Some(APP_USER_MODEL_ID))
            || registry_value_exists(&open_with, Some(PROG_ID));
        assert!(
            !preexisting,
            "JustNotes registry entries already exist; remove them before running this destructive test"
        );
        let other_value_existed = registry_value_exists(&open_with, Some("VSCode.txt"));
        let default_before = read_registry_string(r"Software\Classes\.txt", None);

        let _cleanup = RegistryCleanup;
        let exe = PathBuf::from(r"C:\JustNotes-Registry-Test\justnotes-registry-test.exe");
        register_txt(&exe).expect("registration should succeed");

        assert!(registry_value_exists(&open_with, Some(PROG_ID)));
        if other_value_existed {
            assert!(registry_value_exists(&open_with, Some("VSCode.txt")));
        }
        let expected_command = format!("\"{}\" \"%1\"", exe.display());
        assert_eq!(
            read_registry_string(
                &format!(r"Software\Classes\{PROG_ID}\shell\open\command"),
                None
            )
            .as_deref(),
            Some(expected_command.as_str())
        );
        assert_eq!(
            read_registry_string(&prog_id, Some("AppUserModelID")).as_deref(),
            Some(APP_USER_MODEL_ID)
        );
        assert_eq!(
            read_registry_string(r"Software\JustNotes\Capabilities", Some("ApplicationName"))
                .as_deref(),
            Some(APP_USER_MODEL_ID)
        );
        assert_eq!(
            read_registry_string(
                r"Software\JustNotes\Capabilities\FileAssociations",
                Some(EXTENSION)
            )
            .as_deref(),
            Some(PROG_ID)
        );
        assert_eq!(
            read_registry_string(registered, Some(APP_USER_MODEL_ID)).as_deref(),
            Some(r"Software\JustNotes\Capabilities")
        );
        assert_eq!(
            read_registry_string(r"Software\Classes\.txt", None),
            default_before
        );
    }
}
