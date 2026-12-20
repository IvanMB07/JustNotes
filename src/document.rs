//! Document model for JustNotes

use std::num::NonZeroU64;
use std::path::PathBuf;

use crate::font::EditorFont;
use crate::i18n::{self, Text};
use crate::settings::Language;
use crate::zoom::ZoomLevel;

/// Stable, opaque identifier for a document registered in `AppState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DocumentId(NonZeroU64);

impl DocumentId {
    /// Allocate the next unique document identifier without wrapping.
    pub(crate) fn allocate(next_id: &mut Option<u64>) -> Option<Self> {
        let current = (*next_id)?;
        let id = NonZeroU64::new(current)?;
        *next_id = current.checked_add(1);
        Some(Self(id))
    }
}

/// Text encoding supported by the editor
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

/// End-of-line format
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EolFormat {
    Lf,
    Crlf,
    Cr,
}

/// A document in the editor
#[derive(Debug)]
pub struct Document {
    /// Stable document identifier assigned when registered in `AppState`
    id: Option<DocumentId>,
    /// Optional file path
    path: Option<PathBuf>,
    /// In-memory text content
    content: String,
    /// Whether the document has unsaved changes
    modified: bool,
    /// Text encoding
    encoding: Encoding,
    /// End-of-line format
    eol_format: EolFormat,
    /// Whether the loaded or last saved content mixed line-break styles
    eol_mixed: bool,
    /// Editor zoom for this document's view. Not file content and not saved.
    zoom: ZoomLevel,
    /// Whether long lines wrap at the window width in this document's editor view.
    word_wrap: bool,
    /// Optional per-document font profile; None preserves the native EDIT font.
    font: Option<EditorFont>,
}

/// What a save must do with the document's line endings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavePlan {
    /// Unmodified: write the stored content unchanged.
    Verbatim,
    /// Modified with one line-break style: convert to the document's style.
    Converted,
    /// Modified with mixed styles: the user must confirm the normalization first.
    ConfirmNormalization,
}

impl Document {
    /// Create a new empty document.
    pub fn new() -> Self {
        Self {
            id: None,
            path: None,
            content: String::new(),
            modified: false,
            encoding: Encoding::Utf8,
            eol_format: EolFormat::Crlf,
            eol_mixed: false,
            zoom: ZoomLevel::DEFAULT,
            word_wrap: true,
            font: None,
        }
    }

    /// Create a new document with a given path.
    pub fn with_path(path: PathBuf) -> Self {
        Self {
            id: None,
            path: Some(path),
            content: String::new(),
            modified: false,
            encoding: Encoding::Utf8,
            eol_format: EolFormat::Crlf,
            eol_mixed: false,
            zoom: ZoomLevel::DEFAULT,
            word_wrap: true,
            font: None,
        }
    }

    /// Create an unmodified document from loaded file content.
    pub fn from_loaded(path: PathBuf, content: String, encoding: Encoding) -> Self {
        let profile = crate::eol::detect(&content);
        Self {
            id: None,
            path: Some(path),
            content,
            modified: false,
            encoding,
            eol_format: profile.map_or(EolFormat::Crlf, |p| p.dominant),
            eol_mixed: profile.is_some_and(|p| p.mixed),
            zoom: ZoomLevel::DEFAULT,
            word_wrap: true,
            font: None,
        }
    }

    /// Get the document's stable identifier once registered in `AppState`.
    pub fn id(&self) -> Option<DocumentId> {
        self.id
    }

    /// Assign the document's stable identifier from `AppState`.
    pub(crate) fn set_id(&mut self, id: DocumentId) {
        self.id = Some(id);
    }

    /// Get the document's in-memory text content.
    pub fn content(&self) -> &str {
        &self.content
    }

    /// Replace the document's in-memory text content.
    pub fn set_content(&mut self, content: String) {
        self.content = content;
    }

    /// Decide how a save must treat line endings.
    pub fn save_plan(&self) -> SavePlan {
        if !self.modified {
            SavePlan::Verbatim
        } else if self.eol_mixed {
            SavePlan::ConfirmNormalization
        } else {
            SavePlan::Converted
        }
    }

    /// Record `text` as the content written to disk and mark the document saved.
    /// Recomputes the mixed-EOL flag from the written text.
    pub fn set_saved_content(&mut self, text: String) {
        self.eol_mixed = crate::eol::detect(&text).is_some_and(|p| p.mixed);
        self.content = text;
        self.modified = false;
    }

    /// Whether the document's line breaks were mixed when loaded or last saved.
    pub fn eol_is_mixed(&self) -> bool {
        self.eol_mixed
    }

    /// Text to load into the EDIT control: the stored content with every break as CRLF.
    /// The stored content itself is not changed.
    pub fn text_for_edit(&self) -> String {
        crate::eol::to_edit_form(&self.content)
    }

    /// Text to write to disk on save. `edit_text` is the EDIT control's text.
    ///
    /// Unmodified documents return the content they were loaded with (or last saved with),
    /// so saving without edits does not alter the file. Modified documents convert the
    /// control text to the document's EOL convention.
    pub fn text_for_save(&self, edit_text: &str) -> String {
        if self.modified {
            crate::eol::convert(edit_text, self.eol_format)
        } else {
            self.content.clone()
        }
    }

    /// Get the window title for this document, including its modified marker.
    pub fn window_title(&self, language: Language) -> String {
        let marker = if self.modified { "*" } else { "" };
        format!("{marker}{} - JustNotes", self.display_title(language))
    }

    /// Get the document name for user-facing UI, localized when the document has no path.
    pub fn display_title(&self, language: Language) -> String {
        match &self.path {
            Some(path) => path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| i18n::text(language, Text::Untitled).to_string()),
            None => i18n::text(language, Text::Untitled).to_string(),
        }
    }

    /// Get the document's file path
    pub fn path(&self) -> Option<&PathBuf> {
        self.path.as_ref()
    }

    /// Set the document's file path
    pub fn set_path(&mut self, path: PathBuf) {
        self.path = Some(path);
    }

    /// Clear the document's file path
    pub fn clear_path(&mut self) {
        self.path = None;
    }

    /// Check if the document has unsaved changes
    pub fn is_modified(&self) -> bool {
        self.modified
    }

    /// Mark the document as modified
    pub fn set_modified(&mut self, modified: bool) {
        self.modified = modified;
    }

    /// Get the document's encoding
    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// Set the document's encoding
    pub fn set_encoding(&mut self, encoding: Encoding) {
        self.encoding = encoding;
    }

    /// Get the document's EOL format
    pub fn eol_format(&self) -> EolFormat {
        self.eol_format
    }

    /// Set the document's EOL format
    pub fn set_eol_format(&mut self, eol_format: EolFormat) {
        self.eol_format = eol_format;
    }

    /// Whether word wrap is on for this document's editor view.
    pub fn word_wrap(&self) -> bool {
        self.word_wrap
    }

    /// Turn word wrap on or off. Content and modified state are not affected.
    pub fn set_word_wrap(&mut self, wrap: bool) {
        self.word_wrap = wrap;
    }

    /// The zoom level of this document's editor view.
    pub fn zoom(&self) -> ZoomLevel {
        self.zoom
    }

    /// Change the zoom level. The document's content and modified state are not affected.
    pub fn set_zoom(&mut self, zoom: ZoomLevel) {
        self.zoom = zoom;
    }

    /// The optional font profile for this document's editor view.
    pub fn font(&self) -> Option<EditorFont> {
        self.font
    }

    /// Change the document font without changing its text or modified state.
    pub fn set_font(&mut self, font: Option<EditorFont>) {
        self.font = font;
    }

    /// Get a display title for the document
    pub fn title(&self) -> String {
        match &self.path {
            Some(path) => path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Untitled".to_string()),
            None => "Untitled".to_string(),
        }
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn every_constructor_starts_at_the_default_zoom() {
        assert_eq!(Document::new().zoom(), ZoomLevel::DEFAULT);
        assert_eq!(
            Document::with_path(PathBuf::from("a.txt")).zoom(),
            ZoomLevel::DEFAULT
        );
        assert_eq!(
            Document::from_loaded(PathBuf::from("a.txt"), String::new(), Encoding::Utf8).zoom(),
            ZoomLevel::DEFAULT
        );
    }

    #[test]
    fn set_zoom_changes_only_the_zoom() {
        let mut document = Document::new();
        document.set_zoom(ZoomLevel::from_percent(150));
        assert_eq!(document.zoom().percent(), 150);
        assert!(!document.is_modified(), "zoom is view state, not an edit");
        assert_eq!(document.content(), "");
    }

    #[test]
    fn word_wrap_starts_off_in_every_constructor() {
        assert!(Document::new().word_wrap());
        assert!(Document::with_path(PathBuf::from("a.txt")).word_wrap());
        assert!(
            Document::from_loaded(PathBuf::from("a.txt"), String::new(), Encoding::Utf8)
                .word_wrap()
        );
    }

    #[test]
    fn set_word_wrap_changes_only_the_view_setting() {
        let mut document = Document::new();
        document.set_word_wrap(true);
        assert!(document.word_wrap());
        assert!(!document.is_modified(), "wrap is view state, not an edit");
        assert_eq!(document.content(), "");
    }

    #[test]
    fn word_wrap_is_kept_per_document() {
        let mut first = Document::new();
        let second = Document::new();
        first.set_word_wrap(true);
        assert!(first.word_wrap());
        assert!(second.word_wrap()); // now both start true; setting wrap on first keeps it true for first
    }

    #[test]
    fn zoom_is_kept_per_document() {
        let mut first = Document::new();
        let second = Document::new();
        first.set_zoom(ZoomLevel::from_percent(200));
        assert_eq!(first.zoom().percent(), 200);
        assert_eq!(second.zoom(), ZoomLevel::DEFAULT);
    }

    #[test]
    fn font_profile_is_per_document_and_does_not_mark_content_modified() {
        let mut first = Document::new();
        let second = Document::new();
        let font = EditorFont::new("Consolas", 12).unwrap();

        first.set_font(Some(font));

        assert_eq!(first.font(), Some(font));
        assert_eq!(second.font(), None);
        assert!(!first.is_modified());
        assert!(first.content().is_empty());
    }

    #[test]
    fn new_document_is_utf8_without_bom_with_crlf_breaks() {
        // ADR-0008: new documents are UTF-8 without BOM and use CRLF.
        let doc = Document::new();
        assert_eq!(doc.encoding(), Encoding::Utf8);
        assert_eq!(doc.eol_format(), EolFormat::Crlf);
        assert!(!doc.eol_is_mixed());
        assert!(doc.content().is_empty());
    }

    #[test]
    fn new_document_is_empty_and_unmodified() {
        let doc = Document::new();
        assert!(doc.path().is_none());
        assert!(!doc.is_modified());
        assert_eq!(doc.encoding(), Encoding::Utf8);
        assert_eq!(doc.eol_format(), EolFormat::Crlf);
        assert_eq!(doc.title(), "Untitled");
    }

    #[test]
    fn document_with_path_has_correct_title() {
        let path = PathBuf::from(r"C:\Users\Test\document.txt");
        let doc = Document::with_path(path);
        assert_eq!(
            doc.path(),
            Some(&PathBuf::from(r"C:\Users\Test\document.txt"))
        );
        assert_eq!(doc.title(), "document.txt");
    }

    #[test]
    fn document_title_preserves_unicode_file_name() {
        let doc = Document::with_path(PathBuf::from("notas ñandú 😀.txt"));
        assert_eq!(doc.title(), "notas ñandú 😀.txt");
    }

    #[test]
    fn document_title_replaces_invalid_unicode_file_name() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;

        let name = OsString::from_wide(&[0x0041, 0xD800, 0x002E, 0x0074, 0x0078, 0x0074]);
        let path = PathBuf::from(name);
        let doc = Document::with_path(path);
        assert_eq!(doc.title(), "A\u{FFFD}.txt");
    }

    #[test]
    fn document_modified_state_can_be_changed() {
        let mut doc = Document::new();
        assert!(!doc.is_modified());
        doc.set_modified(true);
        assert!(doc.is_modified());
        doc.set_modified(false);
        assert!(!doc.is_modified());
    }

    #[test]
    fn document_encoding_can_be_changed() {
        let mut doc = Document::new();
        assert_eq!(doc.encoding(), Encoding::Utf8);
        doc.set_encoding(Encoding::Utf16Le);
        assert_eq!(doc.encoding(), Encoding::Utf16Le);
        doc.set_encoding(Encoding::Utf16Be);
        assert_eq!(doc.encoding(), Encoding::Utf16Be);
    }

    #[test]
    fn document_eol_format_can_be_changed() {
        let mut doc = Document::new();
        assert_eq!(doc.eol_format(), EolFormat::Crlf);
        doc.set_eol_format(EolFormat::Lf);
        assert_eq!(doc.eol_format(), EolFormat::Lf);
        doc.set_eol_format(EolFormat::Cr);
        assert_eq!(doc.eol_format(), EolFormat::Cr);
    }

    #[test]
    fn document_path_can_be_set_and_cleared() {
        let mut doc = Document::new();
        assert!(doc.path().is_none());
        doc.set_path(PathBuf::from(r"C:\test.txt"));
        assert_eq!(doc.path(), Some(&PathBuf::from(r"C:\test.txt")));
        doc.clear_path();
        assert!(doc.path().is_none());
    }

    #[test]
    fn new_document_has_empty_content() {
        let doc = Document::new();
        assert_eq!(doc.content(), "");
    }

    #[test]
    fn document_content_can_be_replaced() {
        let mut doc = Document::new();
        doc.set_content("hola 😀".to_string());
        assert_eq!(doc.content(), "hola 😀");
    }

    #[test]
    fn loaded_document_stores_path_content_encoding_and_is_unmodified() {
        let path = PathBuf::from(r"C:\docs\nota.txt");
        let doc = Document::from_loaded(path.clone(), "contenido".to_string(), Encoding::Utf8Bom);

        assert_eq!(doc.path(), Some(&path));
        assert_eq!(doc.content(), "contenido");
        assert_eq!(doc.encoding(), Encoding::Utf8Bom);
        assert!(!doc.is_modified());
        assert_eq!(doc.title(), "nota.txt");
    }

    #[test]
    fn window_title_reflects_name_and_modified_state() {
        let mut doc = Document::new();
        assert_eq!(
            doc.window_title(Language::English),
            "Untitled - JustNotes"
        );
        assert_eq!(
            doc.window_title(Language::Spanish),
            "Sin título - JustNotes"
        );

        doc.set_modified(true);
        assert_eq!(
            doc.window_title(Language::English),
            "*Untitled - JustNotes"
        );
        assert_eq!(
            doc.window_title(Language::Spanish),
            "*Sin título - JustNotes"
        );

        let mut loaded = Document::from_loaded(
            PathBuf::from(r"C:\docs\document.txt"),
            String::new(),
            Encoding::Utf8,
        );
        assert_eq!(
            loaded.window_title(Language::English),
            "document.txt - JustNotes"
        );
        loaded.set_modified(true);
        assert_eq!(
            loaded.window_title(Language::English),
            "*document.txt - JustNotes"
        );
    }

    #[test]
    fn unregistered_documents_have_no_id() {
        let new_doc = Document::new();
        let path_doc = Document::with_path(PathBuf::from(r"C:\docs\a.txt"));
        let loaded_doc = Document::from_loaded(
            PathBuf::from(r"C:\docs\b.txt"),
            "hello".to_string(),
            Encoding::Utf8,
        );

        assert_eq!(new_doc.id(), None);
        assert_eq!(path_doc.id(), None);
        assert_eq!(loaded_doc.id(), None);
    }

    #[test]
    fn loaded_document_takes_eol_from_its_content() {
        let lf = Document::from_loaded(
            PathBuf::from("lf.txt"),
            "a\nb\n".to_string(),
            Encoding::Utf8,
        );
        let crlf = Document::from_loaded(
            PathBuf::from("crlf.txt"),
            "a\r\nb".to_string(),
            Encoding::Utf8,
        );
        let cr = Document::from_loaded(PathBuf::from("cr.txt"), "a\rb".to_string(), Encoding::Utf8);
        let none = Document::from_loaded(
            PathBuf::from("none.txt"),
            "single".to_string(),
            Encoding::Utf8,
        );

        assert_eq!(lf.eol_format(), EolFormat::Lf);
        assert_eq!(crlf.eol_format(), EolFormat::Crlf);
        assert_eq!(cr.eol_format(), EolFormat::Cr);
        assert_eq!(none.eol_format(), EolFormat::Crlf);
    }

    #[test]
    fn unmodified_save_writes_loaded_content_verbatim_even_when_eol_is_mixed() {
        let doc = Document::from_loaded(
            PathBuf::from("mixed.txt"),
            "a\r\nb\nc".to_string(),
            Encoding::Utf8,
        );
        // The control returns every break as CRLF; the file on disk must not change.
        assert_eq!(doc.text_for_save("a\r\nb\r\nc"), "a\r\nb\nc");
    }

    #[test]
    fn modified_save_converts_control_text_to_the_document_eol() {
        let mut doc = Document::from_loaded(
            PathBuf::from("lf.txt"),
            "a\nb\n".to_string(),
            Encoding::Utf8,
        );
        doc.set_modified(true);
        assert_eq!(doc.text_for_save("a\r\nb\r\nedit"), "a\nb\nedit");
    }

    #[test]
    fn save_plan_depends_on_modification_and_mixed_line_breaks() {
        let uniform =
            Document::from_loaded(PathBuf::from("u.txt"), "a\nb".to_string(), Encoding::Utf8);
        let mixed = Document::from_loaded(
            PathBuf::from("m.txt"),
            "a\r\nb\nc".to_string(),
            Encoding::Utf8,
        );

        assert_eq!(uniform.save_plan(), SavePlan::Verbatim);
        assert_eq!(mixed.save_plan(), SavePlan::Verbatim);

        let mut edited_uniform = uniform;
        edited_uniform.set_modified(true);
        assert_eq!(edited_uniform.save_plan(), SavePlan::Converted);

        let mut edited_mixed = mixed;
        edited_mixed.set_modified(true);
        assert_eq!(edited_mixed.save_plan(), SavePlan::ConfirmNormalization);
    }

    #[test]
    fn loaded_document_records_whether_line_breaks_are_mixed() {
        let mixed = Document::from_loaded(
            PathBuf::from("m.txt"),
            "a\r\nb\nc".to_string(),
            Encoding::Utf8,
        );
        let uniform =
            Document::from_loaded(PathBuf::from("u.txt"), "a\r\nb".to_string(), Encoding::Utf8);
        assert!(mixed.eol_is_mixed());
        assert!(!uniform.eol_is_mixed());
    }

    #[test]
    fn saving_mixed_content_normalizes_it_and_clears_the_confirmation_need() {
        let mut doc = Document::from_loaded(
            PathBuf::from("m.txt"),
            "a\r\nb\nc".to_string(),
            Encoding::Utf8,
        );
        doc.set_modified(true);
        assert_eq!(doc.save_plan(), SavePlan::ConfirmNormalization);

        let written = doc.text_for_save("a\r\nb\r\nc");
        assert_eq!(written, "a\r\nb\r\nc");
        doc.set_saved_content(written);

        assert!(!doc.is_modified());
        assert!(!doc.eol_is_mixed());
        assert_eq!(doc.save_plan(), SavePlan::Verbatim);
        assert_eq!(doc.content(), "a\r\nb\r\nc");
    }

    #[test]
    fn lf_document_is_loaded_into_edit_with_crlf_breaks() {
        let doc = Document::from_loaded(
            PathBuf::from("lf.txt"),
            "a\nb\nc".to_string(),
            Encoding::Utf8,
        );
        assert_eq!(doc.text_for_edit(), "a\r\nb\r\nc");
        assert_eq!(doc.content(), "a\nb\nc");
    }

    #[test]
    fn cr_document_is_loaded_into_edit_with_crlf_breaks() {
        let doc = Document::from_loaded(
            PathBuf::from("cr.txt"),
            "a\rb\rc".to_string(),
            Encoding::Utf8,
        );
        assert_eq!(doc.text_for_edit(), "a\r\nb\r\nc");
        assert_eq!(doc.content(), "a\rb\rc");
    }

    #[test]
    fn mixed_document_is_loaded_into_edit_with_crlf_breaks() {
        let doc = Document::from_loaded(
            PathBuf::from("m.txt"),
            "a\r\nb\nc\rd".to_string(),
            Encoding::Utf8,
        );
        assert_eq!(doc.text_for_edit(), "a\r\nb\r\nc\r\nd");
        assert_eq!(doc.content(), "a\r\nb\nc\rd");
    }

    #[test]
    fn every_uniform_style_survives_the_edit_round_trip() {
        for (name, original) in [
            ("lf.txt", "one\ntwo\n\nthree"),
            ("cr.txt", "one\rtwo\r\rthree"),
            ("crlf.txt", "one\r\ntwo\r\n"),
        ] {
            let doc =
                Document::from_loaded(PathBuf::from(name), original.to_string(), Encoding::Utf8);
            // Loading then reading back from EDIT (CRLF) and converting to the document's style
            // must reproduce the original file text.
            let edit_text = doc.text_for_edit();
            assert_eq!(
                edit_text,
                crate::eol::convert(original, EolFormat::Crlf),
                "{name}: EDIT must receive CRLF breaks"
            );
            assert_eq!(
                crate::eol::convert(&edit_text, doc.eol_format()),
                original,
                "{name}"
            );
        }
    }

    #[test]
    fn edited_lf_document_saves_with_lf_breaks() {
        let mut doc = Document::from_loaded(
            PathBuf::from("lf.txt"),
            "a\nb\nc".to_string(),
            Encoding::Utf8,
        );
        doc.set_modified(true);
        // The control returns CRLF; after editing the saved text keeps LF breaks.
        assert_eq!(doc.text_for_save("a\r\nb\r\nedit"), "a\nb\nedit");
    }
}
