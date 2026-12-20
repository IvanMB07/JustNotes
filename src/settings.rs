//! Persistent user preferences: the defaults for new documents (Word Wrap and zoom).
//! Stored as `key=value` lines in `%LOCALAPPDATA%\JustNotes\settings.txt` (ADR-0012).
//! Reading never fails: a missing, unreadable or invalid file gives the defaults.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::document::{Document, Encoding};
use crate::file::{write_text_file, FileError};
use crate::font::EditorFont;
use crate::zoom::{ZoomLevel, MAX_ZOOM, MIN_ZOOM};

const SETTINGS_FILE: &str = "settings.txt";
const WORD_WRAP_KEY: &str = "word_wrap";
const ZOOM_KEY: &str = "zoom";
const FONT_FAMILY_KEY: &str = "font_family";
const FONT_SIZE_KEY: &str = "font_size";
const LANGUAGE_KEY: &str = "language";
const WINDOW_LEFT_KEY: &str = "window_left";
const WINDOW_TOP_KEY: &str = "window_top";
const WINDOW_WIDTH_KEY: &str = "window_width";
const WINDOW_HEIGHT_KEY: &str = "window_height";
const WINDOW_MAXIMIZED_KEY: &str = "window_maximized";

/// Application display language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    English,
    Spanish,
}

impl Language {
    pub fn from_code(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "en" | "english" => Some(Self::English),
            "es" | "spanish" => Some(Self::Spanish),
            _ => None,
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Spanish => "es",
        }
    }
}

/// The preferences that apply to documents created in this session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub default_word_wrap: bool,
    pub default_zoom: ZoomLevel,
    pub default_font: Option<EditorFont>,
    pub language: Language,
    /// Last normal window position. `None` means use the system default placement.
    pub window_left: Option<i32>,
    pub window_top: Option<i32>,
    pub window_width: i32,
    pub window_height: i32,
    pub window_maximized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_word_wrap: false,
            default_zoom: ZoomLevel::DEFAULT,
            default_font: None,
            language: Language::default(),
            window_left: None,
            window_top: None,
            window_width: 960,
            window_height: 680,
            window_maximized: false,
        }
    }
}

impl Settings {
    /// Parse the settings file text. Unknown keys and lines without `=` are ignored. An invalid
    /// value resets that key to its default, even when an earlier line set it.
    pub fn from_text(text: &str) -> Settings {
        let defaults = Settings::default();
        let mut settings = defaults;
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                WORD_WRAP_KEY => {
                    settings.default_word_wrap =
                        parse_on_off(value).unwrap_or(defaults.default_word_wrap);
                }
                ZOOM_KEY => {
                    settings.default_zoom = parse_zoom(value).unwrap_or(defaults.default_zoom);
                }
                FONT_FAMILY_KEY => {
                    let size = settings.default_font.map_or(10, |font| font.size_pt());
                    settings.default_font = EditorFont::new(value, size).ok();
                }
                LANGUAGE_KEY => {
                    settings.language = Language::from_code(value).unwrap_or(defaults.language);
                }
                WINDOW_LEFT_KEY => {
                    settings.window_left = value.parse().ok();
                }
                WINDOW_TOP_KEY => {
                    settings.window_top = value.parse().ok();
                }
                WINDOW_WIDTH_KEY => {
                    settings.window_width = parse_window_dimension(value, defaults.window_width);
                }
                WINDOW_HEIGHT_KEY => {
                    settings.window_height = parse_window_dimension(value, defaults.window_height);
                }
                WINDOW_MAXIMIZED_KEY => {
                    settings.window_maximized =
                        parse_on_off(value).unwrap_or(defaults.window_maximized);
                }
                FONT_SIZE_KEY => {
                    if let Ok(size) = value.parse::<u8>() {
                        if let Some(font) = settings.default_font {
                            settings.default_font = EditorFont::new(&font.family(), size).ok();
                        }
                    } else {
                        settings.default_font = None;
                    }
                }
                _ => {}
            }
        }
        settings
    }

    /// The file text for these settings, one `key=value` line per preference.
    pub fn to_text(&self) -> String {
        let wrap = if self.default_word_wrap { "on" } else { "off" };
        format!(
            "{WORD_WRAP_KEY}={wrap}
{ZOOM_KEY}={}
{FONT_FAMILY_KEY}={}
{FONT_SIZE_KEY}={}
{LANGUAGE_KEY}={}
{WINDOW_LEFT_KEY}={}
{WINDOW_TOP_KEY}={}
{WINDOW_WIDTH_KEY}={}
{WINDOW_HEIGHT_KEY}={}
{WINDOW_MAXIMIZED_KEY}={}
",
            self.default_zoom.percent(),
            self.default_font
                .map_or_else(String::new, |font| font.family()),
            self.default_font.map_or(10, |font| font.size_pt()),
            self.language.code(),
            self.window_left
                .map_or_else(String::new, |value| value.to_string()),
            self.window_top
                .map_or_else(String::new, |value| value.to_string()),
            self.window_width,
            self.window_height,
            if self.window_maximized { "on" } else { "off" }
        )
    }

    /// Copy the defaults into a document that is being created. Later changes to the settings do
    /// not touch documents created earlier.
    pub fn apply_to_new_document(&self, document: &mut Document) {
        document.set_word_wrap(self.default_word_wrap);
        document.set_zoom(self.default_zoom);
        document.set_font(self.default_font);
    }
}

/// Parse a zoom percentage such as `150` or `150%`. Only values within the supported range are
/// accepted.
pub fn parse_zoom(text: &str) -> Option<ZoomLevel> {
    let digits = text.trim().strip_suffix('%').unwrap_or(text.trim()).trim();
    let percent: u16 = digits.parse().ok()?;
    (MIN_ZOOM..=MAX_ZOOM)
        .contains(&percent)
        .then(|| ZoomLevel::from_percent(percent))
}

/// The word-wrap value: `on` or `off`. Anything else is `None`.
fn parse_on_off(value: &str) -> Option<bool> {
    if value.eq_ignore_ascii_case("on") {
        Some(true)
    } else if value.eq_ignore_ascii_case("off") {
        Some(false)
    } else {
        None
    }
}

fn parse_window_dimension(value: &str, default: i32) -> i32 {
    match value.parse::<i32>() {
        Ok(value) if value >= 320 => value,
        _ => default,
    }
}

/// Read the settings from `path`. A missing, unreadable or invalid file gives the defaults.
pub fn load(path: &Path) -> Settings {
    match fs::read(path) {
        Ok(bytes) => Settings::from_text(&String::from_utf8_lossy(&bytes)),
        Err(_) => Settings::default(),
    }
}

/// Write the settings to `path`, creating its folder when needed. The write is atomic.
pub fn save(path: &Path, settings: &Settings) -> Result<(), FileError> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).map_err(|source| FileError::Write {
            path: path.to_path_buf(),
            source,
        })?;
    }
    write_text_file(path, &settings.to_text(), Encoding::Utf8)
}

/// Settings location under the given `LOCALAPPDATA` value, or `None` when it is unset or empty.
pub fn store_path_from(local_app_data: Option<&OsStr>) -> Option<PathBuf> {
    // The folder rule is shared with the recent-files store; only the file name differs.
    crate::recent::store_path_from(local_app_data).map(|path| path.with_file_name(SETTINGS_FILE))
}

/// The settings file under the current user's `LOCALAPPDATA`, if that variable is set.
pub fn default_store_path() -> Option<PathBuf> {
    store_path_from(std::env::var_os("LOCALAPPDATA").as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "justnotes-settings-{name}-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp directory");
        dir
    }

    fn settings(wrap: bool, zoom: u16) -> Settings {
        Settings {
            default_word_wrap: wrap,
            default_zoom: ZoomLevel::from_percent(zoom),
            default_font: None,
            language: Language::default(),
            ..Settings::default()
        }
    }

    #[test]
    fn defaults_are_word_wrap_off_and_one_hundred_percent() {
        assert_eq!(Settings::default(), settings(false, 100));
    }

    #[test]
    fn empty_text_gives_defaults() {
        assert_eq!(Settings::from_text(""), Settings::default());
    }

    #[test]
    fn reads_word_wrap_on_and_off() {
        assert!(Settings::from_text("word_wrap=on").default_word_wrap);
        assert!(!Settings::from_text("word_wrap=off").default_word_wrap);
    }

    #[test]
    fn invalid_word_wrap_value_falls_back_to_default_even_after_a_valid_line() {
        assert!(!Settings::from_text("word_wrap=maybe").default_word_wrap);
        assert!(!Settings::from_text("word_wrap=on\\nword_wrap=maybe").default_word_wrap);
    }

    #[test]
    fn reads_zoom_within_the_supported_range_including_its_limits() {
        assert_eq!(Settings::from_text("zoom=150").default_zoom.percent(), 150);
        assert_eq!(
            Settings::from_text("zoom=50").default_zoom.percent(),
            MIN_ZOOM
        );
        assert_eq!(
            Settings::from_text("zoom=300").default_zoom.percent(),
            MAX_ZOOM
        );
    }

    #[test]
    fn out_of_range_or_non_numeric_zoom_falls_back_to_default() {
        for text in [
            "zoom=49",
            "zoom=301",
            "zoom=abc",
            "zoom=",
            "zoom=1e2",
            "zoom=-100",
        ] {
            assert_eq!(
                Settings::from_text(text).default_zoom,
                ZoomLevel::DEFAULT,
                "{text}"
            );
        }
    }

    #[test]
    fn unknown_keys_and_garbage_lines_are_ignored() {
        let text = "theme=dark
garbage

  word_wrap = on  
zoom=120";
        assert_eq!(Settings::from_text(text), settings(true, 120));
    }

    #[test]
    fn utf8_byte_order_mark_at_the_start_is_skipped() {
        assert!(Settings::from_text("\u{feff}word_wrap=on").default_word_wrap);
    }

    #[test]
    fn language_round_trips_and_invalid_values_use_default() {
        let spanish = Settings {
            language: Language::Spanish,
            ..Settings::default()
        };
        assert_eq!(
            Settings::from_text(&spanish.to_text()).language,
            Language::Spanish
        );
        assert_eq!(
            Settings::from_text("language=unknown").language,
            Language::English
        );
    }

    #[test]
    fn text_round_trips() {
        for s in [
            settings(false, 100),
            settings(true, 50),
            settings(false, 300),
        ] {
            assert_eq!(Settings::from_text(&s.to_text()), s);
        }
    }

    #[test]
    fn custom_default_font_round_trips_and_is_inherited_only_by_new_documents() {
        let font = EditorFont::new("Consolas", 14).unwrap();
        let configured = Settings {
            default_font: Some(font),
            ..Settings::default()
        };

        let parsed = Settings::from_text(&configured.to_text());
        assert_eq!(parsed.default_font, Some(font));

        let mut first = Document::new();
        parsed.apply_to_new_document(&mut first);
        assert_eq!(first.font(), Some(font));

        let mut second = Document::new();
        Settings::default().apply_to_new_document(&mut second);
        assert_eq!(second.font(), None);
        assert_eq!(first.font(), Some(font));
    }

    #[test]
    fn old_settings_without_font_keys_keep_the_native_font_default() {
        let parsed = Settings::from_text(
            "word_wrap=on
zoom=125",
        );
        assert_eq!(parsed.default_font, None);
        assert!(parsed.default_word_wrap);
        assert_eq!(parsed.default_zoom.percent(), 125);
    }

    #[test]
    fn window_placement_round_trips_and_invalid_dimensions_use_defaults() {
        let configured = Settings {
            window_left: Some(120),
            window_top: Some(80),
            window_width: 1280,
            window_height: 720,
            window_maximized: true,
            ..Settings::default()
        };
        assert_eq!(Settings::from_text(&configured.to_text()), configured);

        let parsed = Settings::from_text(
            "window_left=120\nwindow_top=80\nwindow_width=100\nwindow_height=bad\nwindow_maximized=on",
        );
        assert_eq!(parsed.window_left, Some(120));
        assert_eq!(parsed.window_top, Some(80));
        assert_eq!(parsed.window_width, Settings::default().window_width);
        assert_eq!(parsed.window_height, Settings::default().window_height);
        assert!(parsed.window_maximized);
    }

    #[test]
    fn parse_zoom_accepts_plain_and_percent_values_and_rejects_others() {
        assert_eq!(parse_zoom("150").map(ZoomLevel::percent), Some(150));
        assert_eq!(parse_zoom(" 150% ").map(ZoomLevel::percent), Some(150));
        for text in ["", "49", "301", "10.5", "abc"] {
            assert_eq!(parse_zoom(text), None, "{text}");
        }
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = temp_dir("missing");
        assert_eq!(load(&dir.join("settings.txt")), Settings::default());
    }

    #[test]
    fn corrupt_bytes_give_defaults_without_panicking() {
        let dir = temp_dir("corrupt");
        let path = dir.join("settings.txt");
        fs::write(&path, [0xff, 0xfe, 0x00, 0x80, 0x00]).expect("write corrupt file");
        assert_eq!(load(&path), Settings::default());
    }

    #[test]
    fn save_then_load_persists_between_runs() {
        let dir = temp_dir("persist");
        let path = dir.join("settings.txt");
        save(&path, &settings(true, 175)).expect("save settings");
        assert_eq!(load(&path), settings(true, 175));
    }

    #[test]
    fn save_creates_a_missing_folder() {
        let dir = temp_dir("folder");
        let path = dir.join("nested").join("JustNotes").join("settings.txt");
        save(&path, &settings(false, 100)).expect("save into a new folder");
        assert!(path.is_file());
    }

    #[test]
    fn save_reports_failure_when_the_folder_cannot_be_created() {
        let dir = temp_dir("blocked");
        let blocker = dir.join("blocker");
        fs::write(&blocker, b"not a folder").expect("write blocker file");
        assert!(save(&blocker.join("settings.txt"), &settings(false, 100)).is_err());
    }

    #[test]
    fn new_documents_get_the_defaults_and_existing_documents_keep_theirs() {
        let mut first = Document::new();
        settings(true, 150).apply_to_new_document(&mut first);
        assert!(first.word_wrap());
        assert_eq!(first.zoom().percent(), 150);

        settings(false, 80).apply_to_new_document(&mut Document::new());
        assert!(
            first.word_wrap(),
            "a later default must not change an open document"
        );
        assert_eq!(first.zoom().percent(), 150);
    }

    #[test]
    fn store_path_is_the_settings_file_in_the_app_folder() {
        assert_eq!(store_path_from(None), None);
        assert_eq!(store_path_from(Some(OsStr::new(""))), None);
        let path = store_path_from(Some(OsStr::new("C:\\Users\\me\\AppData\\Local")))
            .expect("path when LOCALAPPDATA is set");
        assert_eq!(
            path,
            PathBuf::from("C:\\Users\\me\\AppData\\Local")
                .join("JustNotes")
                .join("settings.txt")
        );
    }
}
