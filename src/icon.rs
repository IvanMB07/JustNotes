//! Embedded application icon loaded from the ICO image payload.

use windows::Win32::Foundation::BOOL;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, DestroyIcon, HICON, IMAGE_FLAGS, LR_DEFAULTCOLOR,
};

const ICON_FILE: &[u8] = include_bytes!("../assets/notepad.ico");

/// Create an owned HICON from the first image in the embedded ICO file.
pub fn create() -> Result<HICON, String> {
    if ICON_FILE.len() < 22 || ICON_FILE[0..4] != [0, 0, 1, 0] {
        return Err("the embedded application icon is not a valid ICO file".to_string());
    }
    let image_size = u32::from_le_bytes(ICON_FILE[14..18].try_into().unwrap());
    let image_offset = u32::from_le_bytes(ICON_FILE[18..22].try_into().unwrap()) as usize;
    let image_end = image_offset
        .checked_add(image_size as usize)
        .filter(|end| *end <= ICON_FILE.len())
        .ok_or_else(|| "the embedded application icon has an invalid image range".to_string())?;
    // SAFETY: the ICO directory has been checked and the image slice remains valid for the
    // synchronous call. The payload is the PNG image stored in the ICO entry.
    unsafe {
        CreateIconFromResourceEx(
            ICON_FILE[image_offset..image_end].as_ptr(),
            image_size,
            BOOL(1),
            0x0003_0000,
            32,
            32,
            IMAGE_FLAGS(LR_DEFAULTCOLOR.0),
        )
    }
    .map_err(|error| format!("failed to create application icon: {error}"))
}

/// Destroy an icon returned by create().
pub fn destroy(icon: HICON) {
    // SAFETY: icon is the owned handle returned by CreateIconFromResourceEx.
    let _ = unsafe { DestroyIcon(icon) };
}
