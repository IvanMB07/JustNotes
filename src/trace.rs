//! Opt-in diagnostic trace for Win32 behavior that unit tests cannot check.
//!
//! Nothing is written unless the environment variable `JUSTNOTES_TRACE` is set when the app
//! starts. Then each event is appended to `%LOCALAPPDATA%\JustNotes\trace.log` with the time in
//! seconds since the Unix epoch. The message is built only when tracing is enabled.

use std::fs::{create_dir_all, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

const ENABLE_VARIABLE: &str = "JUSTNOTES_TRACE";
const FILE_NAME: &str = "trace.log";

/// One trace line: the time in seconds, then the message, ending with a newline.
pub fn format_line(seconds: u64, message: &str) -> String {
    format!("[{seconds}] {message}\n")
}

/// Append one event to the trace file when tracing is enabled. Failures are ignored on purpose:
/// tracing must never change how the application behaves.
pub fn log(build: impl FnOnce() -> String) {
    if !enabled() {
        return;
    }
    let Some(path) = trace_path() else {
        return;
    };
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    if let Some(directory) = path.parent() {
        let _ = create_dir_all(directory);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = file.write_all(format_line(seconds, &build()).as_bytes());
    }
}

fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os(ENABLE_VARIABLE).is_some())
}

fn trace_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|value| !value.is_empty())
        .map(|directory| PathBuf::from(directory).join("JustNotes").join(FILE_NAME))
}

#[cfg(test)]
mod tests {
    use super::format_line;

    #[test]
    fn line_has_time_then_message_and_newline() {
        assert_eq!(
            format_line(5, "WM_SIZE zoomed=false"),
            "[5] WM_SIZE zoomed=false\n"
        );
    }

    #[test]
    fn empty_message_still_makes_a_complete_line() {
        assert_eq!(format_line(0, ""), "[0] \n");
    }
}
