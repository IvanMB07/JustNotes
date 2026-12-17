//! Document model for JustNotes

use std::path::PathBuf;

/// Text encoding supported by the editor
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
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
    /// Optional file path
    path: Option<PathBuf>,
    /// Whether the document has unsaved changes
    modified: bool,
    /// Text encoding
    encoding: Encoding,
    /// End-of-line format
    eol_format: EolFormat,
    /// Future EDIT control handle (placeholder for now)
    edit_handle: Option<isize>,
}

impl Document {
    /// Create a new empty document
    pub fn new() -> Self {
        Self {
            path: None,
            modified: false,
            encoding: Encoding::Utf8,
            eol_format: EolFormat::Crlf,
            edit_handle: None,
        }
    }

    /// Create a new document with a given path
    pub fn with_path(path: PathBuf) -> Self {
        Self {
            path: Some(path),
            modified: false,
            encoding: Encoding::Utf8,
            eol_format: EolFormat::Crlf,
            edit_handle: None,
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

    /// Get the EDIT control handle
    pub fn edit_handle(&self) -> Option<isize> {
        self.edit_handle
    }

    /// Set the EDIT control handle
    pub fn set_edit_handle(&mut self, handle: isize) {
        self.edit_handle = Some(handle);
    }

    /// Clear the EDIT control handle
    pub fn clear_edit_handle(&mut self) {
        self.edit_handle = None;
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
        assert_eq!(doc.edit_handle(), None);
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
        let doc = Document::with_path(PathBuf::from(name));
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
    fn document_edit_handle_can_be_set_and_cleared() {
        let mut doc = Document::new();
        assert_eq!(doc.edit_handle(), None);
        doc.set_edit_handle(0x1234);
        assert_eq!(doc.edit_handle(), Some(0x1234));
        doc.clear_edit_handle();
        assert_eq!(doc.edit_handle(), None);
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
}
