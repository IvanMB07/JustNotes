//! Reads the local date and time in the short formats configured for the user in Windows.
//!
//! No format string is hard-coded: a null locale selects the user's locale, and the
//! `DATE_SHORTDATE` and `TIME_NOSECONDS` flags select the regional short date and short time.

use windows::core::PCWSTR;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{
    GetDateFormatEx, GetTimeFormatEx, DATE_SHORTDATE, TIME_NOSECONDS,
};
use windows::Win32::System::SystemInformation::GetLocalTime;

use crate::stamp::{compose, formatted_text};

/// Room for any regional short date or time, including the terminating NUL.
const FORMAT_CAPACITY: usize = 128;

/// Return the current local date and time as one stamp, or `None` when Windows formats neither part.
pub fn local_stamp() -> Option<String> {
    // SAFETY: GetLocalTime takes no arguments and returns the local time by value.
    let now: SYSTEMTIME = unsafe { GetLocalTime() };
    let mut date_buffer = [0u16; FORMAT_CAPACITY];
    // SAFETY: `now` outlives the call and the pointer is valid to read. A null locale name and a
    // null format select the user's locale and its short date for DATE_SHORTDATE. The buffer is
    // writable for its whole length, and the returned count includes the terminating NUL.
    let date_written = unsafe {
        GetDateFormatEx(
            PCWSTR::null(),
            DATE_SHORTDATE,
            Some(&now as *const SYSTEMTIME),
            PCWSTR::null(),
            Some(&mut date_buffer[..]),
            PCWSTR::null(),
        )
    };
    let mut time_buffer = [0u16; FORMAT_CAPACITY];
    // SAFETY: as above. TIME_NOSECONDS selects the user's short time, without seconds.
    let time_written = unsafe {
        GetTimeFormatEx(
            PCWSTR::null(),
            TIME_NOSECONDS,
            Some(&now as *const SYSTEMTIME),
            PCWSTR::null(),
            Some(&mut time_buffer[..]),
        )
    };
    let date = formatted_text(&date_buffer, date_written).unwrap_or_default();
    let time = formatted_text(&time_buffer, time_written).unwrap_or_default();
    let stamp = compose(&date, &time);
    (!stamp.is_empty()).then_some(stamp)
}

#[cfg(test)]
mod tests {
    use super::local_stamp;

    #[test]
    fn local_stamp_reads_a_non_empty_date_and_time() {
        assert!(local_stamp().is_some_and(|stamp| !stamp.is_empty()));
    }
}
