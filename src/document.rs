//! Document model for JustNotes

use std::num::NonZeroU64;
use std::path::PathBuf;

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
        }
    }

    /// Create an unmodified document from loaded file content.
    pub fn from_loaded(path: PathBuf, content: String, encoding: Encoding) -> Self {
        Self {
            id: None,
            path: Some(path),
            content,
            modified: false,
            encoding,
            eol_format: EolFormat::Crlf,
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

    /// Get the window title for this document, including its modified marker.
    pub fn window_title(&self) -> String {
        let marker = if self.modified { "*" } else { "" };
        format!("{marker}{} - JustNotes", self.title())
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
        assert_eq!(doc.window_title(), "Untitled - JustNotes");

        doc.set_modified(true);
        assert_eq!(doc.window_title(), "*Untitled - JustNotes");

        let mut loaded = Document::from_loaded(
            PathBuf::from(r"C:\docs\document.txt"),
            String::new(),
            Encoding::Utf8,
        );
        assert_eq!(loaded.window_title(), "document.txt - JustNotes");
        loaded.set_modified(true);
        assert_eq!(loaded.window_title(), "*document.txt - JustNotes");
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
}
