//! Recent files history (Phase 3, Open Recent).
//!
//! The list is independent of `Document`. It keeps up to [`MAX_RECENT_FILES`] paths, newest
//! first, without duplicates. It is stored as UTF-8 text in
//! `%LOCALAPPDATA%\JustNotes\recent.txt`. Invalid lines are skipped one by one, and a missing
//! or unreadable file starts an empty list, so the application always starts.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::document::Encoding;
use crate::file::{write_text_file, FileError};

/// Maximum number of entries kept.
pub const MAX_RECENT_FILES: usize = 10;

const HEADER: &str = "JustNotes recent files v1";
const APP_DIR: &str = "JustNotes";
const STORE_FILE: &str = "recent.txt";

/// Ordered, de-duplicated list of recently opened paths, newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecentFiles {
    paths: Vec<PathBuf>,
}

impl RecentFiles {
    /// An empty history.
    pub fn new() -> Self {
        Self::default()
    }

    /// Entries from newest to oldest.
    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }

    /// Put `path` first. An existing entry for the same path is moved, not duplicated.
    pub fn record(&mut self, path: &Path) {
        self.paths.retain(|existing| !same_path(existing, path));
        self.paths.insert(0, path.to_path_buf());
        self.paths.truncate(MAX_RECENT_FILES);
    }

    /// Remove the entry at `index`, returning it.
    pub fn remove(&mut self, index: usize) -> Option<PathBuf> {
        (index < self.paths.len()).then(|| self.paths.remove(index))
    }

    /// Remove every entry.
    pub fn clear(&mut self) {
        self.paths.clear();
    }

    /// Serialize as text: a header line, then one path per line. Paths that are not valid
    /// Unicode, or that contain line breaks, cannot be stored and are left out.
    pub fn to_text(&self) -> String {
        let mut text = String::from(HEADER);
        text.push('\n');
        for path in &self.paths {
            let Some(line) = path.to_str() else {
                continue;
            };
            if line.contains(['\r', '\n']) {
                continue;
            }
            text.push_str(line);
            text.push('\n');
        }
        text
    }

    /// Parse text written by [`RecentFiles::to_text`]. A missing or wrong header yields an
    /// empty history. Blank lines and duplicate paths are skipped, and the list is capped.
    pub fn from_text(text: &str) -> Self {
        let mut lines = text.lines();
        match lines.next() {
            Some(first) if first.trim() == HEADER => {}
            _ => return Self::new(),
        }
        let mut files = Self::new();
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            let path = Path::new(line);
            if files.paths.len() < MAX_RECENT_FILES
                && !files.paths.iter().any(|known| same_path(known, path))
            {
                files.paths.push(path.to_path_buf());
            }
        }
        files
    }
}

/// Paths are compared ASCII-case-insensitively, as Windows file names are.
fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .eq_ignore_ascii_case(&b.to_string_lossy())
}

/// Read the history from `path`. A missing or unreadable file gives an empty history.
/// Invalid UTF-8 is replaced, so the valid entries on other lines are kept.
pub fn load(path: &Path) -> RecentFiles {
    match fs::read(path) {
        Ok(bytes) => RecentFiles::from_text(&String::from_utf8_lossy(&bytes)),
        Err(_) => RecentFiles::new(),
    }
}

/// Write the history to `path`, creating its folder when needed. The write is atomic.
pub fn save(path: &Path, files: &RecentFiles) -> Result<(), FileError> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).map_err(|source| FileError::Write {
            path: path.to_path_buf(),
            source,
        })?;
    }
    write_text_file(path, &files.to_text(), Encoding::Utf8)
}

/// First menu command identifier used by Open Recent entries. Entry `i` uses `BASE + i`.
pub const RECENT_MENU_ID_BASE: usize = 2000;

/// Menu command identifier for the entry at `index`.
pub fn recent_menu_id(index: usize) -> usize {
    RECENT_MENU_ID_BASE + index
}

/// Entry index for a menu command identifier, or `None` when the identifier is not an entry.
pub fn recent_index_from_id(id: usize) -> Option<usize> {
    let index = id.checked_sub(RECENT_MENU_ID_BASE)?;
    (index < MAX_RECENT_FILES).then_some(index)
}

/// Menu text for the entry at `index` (zero-based). Shows a number as an access key. Ampersands
/// are doubled so they appear literally, and tabs are replaced so they do not start a shortcut.
pub fn menu_label(index: usize, path_text: &str) -> String {
    let escaped = path_text.replace('&', "&&").replace('\t', " ");
    format!("&{} {escaped}", index + 1)
}

/// Store location under the given `LOCALAPPDATA` value, or `None` when it is unset or empty.
pub fn store_path_from(local_app_data: Option<&OsStr>) -> Option<PathBuf> {
    local_app_data
        .filter(|base| !base.is_empty())
        .map(|base| PathBuf::from(base).join(APP_DIR).join(STORE_FILE))
}

/// The history file under the current user's `LOCALAPPDATA`, if that variable is set.
pub fn default_store_path() -> Option<PathBuf> {
    store_path_from(std::env::var_os("LOCALAPPDATA").as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::io::Write;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT_ID: AtomicU32 = AtomicU32::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir().join(format!(
                "justnotes_recent_test_{}_{}",
                std::process::id(),
                id
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp directory");
            Self(path)
        }

        fn path(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn names(files: &RecentFiles) -> Vec<String> {
        files
            .paths()
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }

    fn record_all(files: &mut RecentFiles, paths: &[&str]) {
        for path in paths {
            files.record(Path::new(path));
        }
    }

    // --- record / order / limits ---

    #[test]
    fn new_history_is_empty() {
        assert!(RecentFiles::new().paths().is_empty());
    }

    #[test]
    fn newest_file_comes_first() {
        let mut files = RecentFiles::new();
        record_all(&mut files, &["a.txt", "b.txt", "c.txt"]);
        assert_eq!(names(&files), ["c.txt", "b.txt", "a.txt"]);
    }

    #[test]
    fn reopening_a_file_moves_it_to_the_front_without_duplicating() {
        let mut files = RecentFiles::new();
        record_all(&mut files, &["a.txt", "b.txt", "c.txt", "a.txt"]);
        assert_eq!(names(&files), ["a.txt", "c.txt", "b.txt"]);
    }

    #[test]
    fn duplicate_detection_ignores_ascii_case() {
        let mut files = RecentFiles::new();
        record_all(&mut files, &["Notes/Todo.txt", "notes/todo.TXT"]);
        assert_eq!(files.paths().len(), 1);
        assert_eq!(names(&files), ["notes/todo.TXT"]);
    }

    #[test]
    fn keeps_at_most_ten_entries_and_drops_the_oldest() {
        let mut files = RecentFiles::new();
        for index in 0..12 {
            files.record(Path::new(&format!("file{index}.txt")));
        }
        assert_eq!(files.paths().len(), MAX_RECENT_FILES);
        assert_eq!(names(&files)[0], "file11.txt");
        assert_eq!(names(&files)[9], "file2.txt");
        assert!(!names(&files).contains(&"file1.txt".to_string()));
    }

    #[test]
    fn reopening_at_the_limit_does_not_drop_an_entry() {
        let mut files = RecentFiles::new();
        for index in 0..MAX_RECENT_FILES {
            files.record(Path::new(&format!("file{index}.txt")));
        }
        files.record(Path::new("file0.txt"));
        assert_eq!(files.paths().len(), MAX_RECENT_FILES);
        assert_eq!(names(&files)[0], "file0.txt");
    }

    // --- remove / clear ---

    #[test]
    fn remove_returns_the_entry_and_shifts_the_rest() {
        let mut files = RecentFiles::new();
        record_all(&mut files, &["a.txt", "b.txt", "c.txt"]);
        assert_eq!(files.remove(1), Some(PathBuf::from("b.txt")));
        assert_eq!(names(&files), ["c.txt", "a.txt"]);
    }

    #[test]
    fn remove_out_of_range_changes_nothing() {
        let mut files = RecentFiles::new();
        record_all(&mut files, &["a.txt"]);
        assert_eq!(files.remove(5), None);
        assert_eq!(names(&files), ["a.txt"]);
    }

    #[test]
    fn clear_empties_the_history() {
        let mut files = RecentFiles::new();
        record_all(&mut files, &["a.txt", "b.txt"]);
        files.clear();
        assert!(files.paths().is_empty());
    }

    // --- text format ---

    #[test]
    fn text_has_a_header_and_one_path_per_line() {
        let mut files = RecentFiles::new();
        record_all(&mut files, &["a.txt", "b.txt"]);
        assert_eq!(files.to_text(), format!("{HEADER}\nb.txt\na.txt\n"));
    }

    #[test]
    fn text_round_trips_through_from_text() {
        let mut files = RecentFiles::new();
        record_all(&mut files, &["notas ñandú.txt", "C:/docs/a.txt", "b.md"]);
        assert_eq!(RecentFiles::from_text(&files.to_text()), files);
    }

    #[test]
    fn from_text_skips_blank_lines_and_accepts_crlf() {
        let text = format!("{HEADER}\r\n\r\na.txt\r\n   \r\nb.txt\r\n");
        assert_eq!(names(&RecentFiles::from_text(&text)), ["a.txt", "b.txt"]);
    }

    #[test]
    fn from_text_without_the_header_is_empty() {
        assert!(RecentFiles::from_text("a.txt\nb.txt\n").paths().is_empty());
        assert!(RecentFiles::from_text("").paths().is_empty());
        assert!(RecentFiles::from_text("JustNotes recent files v9\na.txt\n")
            .paths()
            .is_empty());
    }

    #[test]
    fn from_text_drops_duplicates_and_caps_the_list() {
        let mut text = format!("{HEADER}\n");
        for index in 0..15 {
            text.push_str(&format!("file{index}.txt\nfile{index}.txt\n"));
        }
        let files = RecentFiles::from_text(&text);
        assert_eq!(files.paths().len(), MAX_RECENT_FILES);
        assert_eq!(names(&files)[0], "file0.txt");
        assert_eq!(names(&files)[9], "file9.txt");
    }

    // --- persistence ---

    #[test]
    fn missing_file_loads_as_empty_history() {
        let dir = TempDir::new();
        assert!(load(&dir.path("missing.txt")).paths().is_empty());
    }

    #[test]
    fn save_then_load_round_trips_and_creates_missing_folders() {
        let dir = TempDir::new();
        let path = dir.path("JustNotes").join("recent.txt");
        let mut files = RecentFiles::new();
        record_all(&mut files, &["a.txt", "b.txt"]);

        save(&path, &files).expect("save history");

        assert_eq!(load(&path), files);
    }

    #[test]
    fn invalid_bytes_on_one_line_keep_the_other_entries() {
        let dir = TempDir::new();
        let path = dir.path("recent.txt");
        let mut bytes = format!("{HEADER}\nfirst.txt\n").into_bytes();
        bytes.extend_from_slice(&[0xFF, 0xFE, b'\n']);
        bytes.extend_from_slice(b"last.txt\n");
        fs::write(&path, bytes).expect("write damaged history");

        let files = load(&path);

        assert_eq!(files.paths().len(), 3);
        assert_eq!(files.paths()[0], PathBuf::from("first.txt"));
        assert_eq!(files.paths()[2], PathBuf::from("last.txt"));
    }

    #[test]
    fn file_without_header_loads_as_empty_history() {
        let dir = TempDir::new();
        let path = dir.path("recent.txt");
        fs::write(&path, "just a path\n").expect("write file");
        assert!(load(&path).paths().is_empty());
    }

    #[test]
    fn save_fails_when_the_folder_cannot_be_created() {
        let dir = TempDir::new();
        let blocker = dir.path("blocker");
        let mut file = fs::File::create(&blocker).expect("create blocker file");
        file.write_all(b"not a folder").expect("write blocker");
        drop(file);

        let result = save(&blocker.join("recent.txt"), &RecentFiles::new());

        assert!(result.is_err());
    }

    // --- store location ---

    #[test]
    fn store_path_is_under_local_app_data() {
        let base = OsString::from(if cfg!(windows) {
            r"C:\Users\me\AppData\Local"
        } else {
            "base"
        });
        let path = store_path_from(Some(base.as_os_str())).expect("path");
        assert!(path.ends_with(Path::new(APP_DIR).join(STORE_FILE)));
        assert!(path.starts_with(Path::new(&base)));
    }

    #[test]
    fn menu_ids_map_to_entry_indices_and_back() {
        assert_eq!(recent_menu_id(0), RECENT_MENU_ID_BASE);
        assert_eq!(
            recent_menu_id(MAX_RECENT_FILES - 1),
            RECENT_MENU_ID_BASE + 9
        );
        for index in 0..MAX_RECENT_FILES {
            assert_eq!(recent_index_from_id(recent_menu_id(index)), Some(index));
        }
    }

    #[test]
    fn ids_outside_the_entry_range_are_not_entries() {
        assert_eq!(recent_index_from_id(RECENT_MENU_ID_BASE - 1), None);
        assert_eq!(
            recent_index_from_id(RECENT_MENU_ID_BASE + MAX_RECENT_FILES),
            None
        );
        assert_eq!(recent_index_from_id(1015), None);
    }

    #[test]
    fn menu_label_numbers_the_entry_and_keeps_the_path() {
        assert_eq!(menu_label(0, "C:/notes/a.txt"), "&1 C:/notes/a.txt");
        assert_eq!(menu_label(9, "b.txt"), "&10 b.txt");
    }

    #[test]
    fn menu_label_doubles_ampersands_and_replaces_tabs() {
        assert_eq!(menu_label(1, "R&D\tplan.txt"), "&2 R&&D plan.txt");
    }

    #[test]
    fn store_path_is_absent_without_local_app_data() {
        assert_eq!(store_path_from(None), None);
        assert_eq!(store_path_from(Some(OsStr::new(""))), None);
    }
}
