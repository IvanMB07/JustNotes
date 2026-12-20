//! Application state for JustNotes

use crate::document::Document;
use crate::document::DocumentId;
use crate::settings::Language;
use std::path::Path;

/// User decision for a document with unsaved changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveChoice {
    Save,
    DontSave,
    Cancel,
}

/// Decide whether a flow may continue when a document has unsaved changes.
///
/// `prompt` is called only for a modified document and `save` only when the user
/// chooses to save. Continuing requires the save attempt to succeed.
pub fn confirm_modified_document<P, S>(modified: bool, prompt: P, save: S) -> bool
where
    P: FnOnce() -> SaveChoice,
    S: FnOnce() -> bool,
{
    if !modified {
        return true;
    }
    match prompt() {
        SaveChoice::Save => save(),
        SaveChoice::DontSave => true,
        SaveChoice::Cancel => false,
    }
}

/// Application state holding open documents and the active document.
///
/// Uses stable `DocumentId` for document identification, independent of
/// position in the collection. The document vector maintains tab order.
#[derive(Debug)]
pub struct AppState {
    documents: Vec<Document>,
    active_id: Option<DocumentId>,
    next_id: Option<u64>,
}

impl AppState {
    /// Create an empty application state.
    pub fn new() -> Self {
        Self {
            documents: Vec::new(),
            active_id: None,
            next_id: Some(1),
        }
    }

    /// Check whether there are no open documents.
    pub fn is_empty(&self) -> bool {
        self.documents.is_empty()
    }

    /// Get the number of open documents.
    pub fn len(&self) -> usize {
        self.documents.len()
    }

    /// Get all open documents in tab order.
    pub fn documents(&self) -> &[Document] {
        &self.documents
    }

    /// Get the identifier of the active document.
    pub fn active_id(&self) -> Option<DocumentId> {
        self.active_id
    }

    /// Get the active document.
    pub fn active_document(&self) -> Option<&Document> {
        self.active_id
            .and_then(|doc_id| self.documents.iter().find(|d| d.id() == Some(doc_id)))
    }

    /// Get the active document mutably.
    pub fn active_document_mut(&mut self) -> Option<&mut Document> {
        self.active_id
            .and_then(|doc_id| self.documents.iter_mut().find(|d| d.id() == Some(doc_id)))
    }

    /// Get a document by its stable identifier.
    pub fn document(&self, doc_id: DocumentId) -> Option<&Document> {
        self.documents
            .iter()
            .find(|document| document.id() == Some(doc_id))
    }

    /// Get a document mutably by its stable identifier.
    pub fn document_mut(&mut self, doc_id: DocumentId) -> Option<&mut Document> {
        self.documents
            .iter_mut()
            .find(|document| document.id() == Some(doc_id))
    }

    /// Find the open document whose file path matches `path`.
    ///
    /// Comparison ignores ASCII case, as Windows file names do. Untitled documents never match.
    pub fn find_by_path(&self, path: &Path) -> Option<DocumentId> {
        let wanted = path.to_string_lossy();
        self.documents
            .iter()
            .find(|document| {
                document
                    .path()
                    .is_some_and(|open| open.to_string_lossy().eq_ignore_ascii_case(&wanted))
            })
            .and_then(Document::id)
    }

    /// Find a document other than `except` whose file path matches `path`.
    /// Used to keep one open document per file when saving to a chosen path.
    pub fn other_document_with_path(&self, path: &Path, except: DocumentId) -> Option<DocumentId> {
        let wanted = path.to_string_lossy();
        self.documents
            .iter()
            .filter(|document| document.id() != Some(except))
            .find(|document| {
                document
                    .path()
                    .is_some_and(|open| open.to_string_lossy().eq_ignore_ascii_case(&wanted))
            })
            .and_then(Document::id)
    }

    /// Try to add an existing document and make it active, returning `None` if IDs are exhausted.
    pub fn try_add_document(&mut self, mut document: Document) -> Option<DocumentId> {
        let doc_id = DocumentId::allocate(&mut self.next_id)?;
        document.set_id(doc_id);
        self.documents.push(document);
        self.active_id = Some(doc_id);
        Some(doc_id)
    }

    /// Register a document's UI association before committing it to the document collection.
    ///
    /// If `register` fails, the document is not inserted and the active selection is
    /// unchanged. The allocated ID is intentionally not reused.
    pub fn try_add_document_with_registration<E>(
        &mut self,
        mut document: Document,
        register: impl FnOnce(DocumentId) -> Result<(), E>,
    ) -> Result<Option<DocumentId>, E> {
        let Some(doc_id) = DocumentId::allocate(&mut self.next_id) else {
            return Ok(None);
        };
        document.set_id(doc_id);
        register(doc_id)?;
        self.documents.push(document);
        if self.active_id.is_none() {
            self.active_id = Some(doc_id);
        }
        Ok(Some(doc_id))
    }

    /// Add an existing document and make it active.
    pub fn add_document(&mut self, document: Document) -> DocumentId {
        self.try_add_document(document)
            .expect("document ID space exhausted")
    }

    /// Try to add a new untitled document and make it active.
    pub fn try_new_document(&mut self) -> Option<DocumentId> {
        self.try_add_document(Document::new())
    }

    /// Add a new untitled document and make it active.
    pub fn new_document(&mut self) -> DocumentId {
        self.add_document(Document::new())
    }

    /// Select the active document by ID.
    pub fn set_active(&mut self, doc_id: DocumentId) -> bool {
        if self.documents.iter().any(|d| d.id() == Some(doc_id)) {
            self.active_id = Some(doc_id);
            true
        } else {
            false
        }
    }

    /// Find the index of a document by ID.
    fn find_document_index(&self, doc_id: DocumentId) -> Option<usize> {
        self.documents.iter().position(|d| d.id() == Some(doc_id))
    }

    /// Close the document at the given index.
    pub fn close_document(&mut self, index: usize) -> Option<Document> {
        if index >= self.documents.len() {
            return None;
        }

        let removed = self.documents.remove(index);
        let new_len = self.documents.len();

        self.active_id = if new_len == 0 {
            None
        } else if self.active_id == removed.id() {
            if index < new_len {
                self.documents[index].id()
            } else {
                self.documents[new_len - 1].id()
            }
        } else {
            self.active_id.or_else(|| self.documents[0].id())
        };

        Some(removed)
    }

    /// Close the document with the given identifier.
    pub fn close_by_id(&mut self, doc_id: DocumentId) -> Option<Document> {
        let index = self.find_document_index(doc_id)?;
        self.close_document(index)
    }

    /// Close the active document.
    pub fn close_active_document(&mut self) -> Option<Document> {
        let active_id = self.active_id?;
        self.close_by_id(active_id)
    }

    /// Replace the active document, or add it when no document exists.
    pub fn replace_active_document(&mut self, mut document: Document) -> usize {
        if let Some(active_id) = self.active_id {
            if let Some(index) = self.find_document_index(active_id) {
                document.set_id(active_id);
                self.documents[index] = document;
                return index;
            }
        }
        self.add_document(document);
        self.documents.len().saturating_sub(1)
    }

    /// Display title for the active document, or a fallback application title.
    pub fn window_title(&self, language: Language) -> String {
        self.active_document()
            .map(|document| document.window_title(language))
            .unwrap_or_else(|| "JustNotes".to_string())
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn doc_named(name: &str) -> Document {
        Document::with_path(PathBuf::from(format!(r"C:\{}", name)))
    }

    fn titles(state: &AppState) -> Vec<String> {
        state.documents().iter().map(Document::title).collect()
    }

    fn assert_invariants(state: &AppState) {
        assert_eq!(state.is_empty(), state.documents().is_empty());
        assert_eq!(state.len(), state.documents().len());
        match state.active_id() {
            Some(doc_id) => {
                assert!(!state.is_empty());
                assert!(state.active_document().is_some());
                assert!(
                    state.documents().iter().any(|d| d.id() == Some(doc_id)),
                    "active_id {:?} not found in documents",
                    doc_id
                );
            }
            None => {
                assert!(state.is_empty());
                assert!(state.active_document().is_none());
            }
        }
    }

    #[test]
    fn new_state_is_empty() {
        let mut state = AppState::new();
        assert_eq!(state.len(), 0);
        assert!(state.is_empty());
        assert!(state.documents().is_empty());
        assert_eq!(state.active_id(), None);
        assert!(state.active_document().is_none());
        assert!(state.active_document_mut().is_none());
        assert_invariants(&state);
    }

    #[test]
    fn add_document_generates_id_and_activates() {
        let mut state = AppState::new();
        let doc_id1 = state.add_document(doc_named("uno.txt"));

        assert_eq!(state.len(), 1);
        assert!(!state.is_empty());
        assert_eq!(state.active_id(), Some(doc_id1));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("uno.txt".to_string())
        );
        assert_eq!(
            state.active_document().and_then(Document::id),
            Some(doc_id1)
        );
        assert_invariants(&state);
    }

    #[test]
    fn add_document_appends_and_activates_new_document() {
        let mut state = AppState::new();
        let _id_a = state.add_document(doc_named("a.txt"));
        let _id_b = state.add_document(doc_named("b.txt"));
        let id_c = state.add_document(doc_named("c.txt"));

        assert_eq!(state.len(), 3);
        assert_eq!(titles(&state), vec!["a.txt", "b.txt", "c.txt"]);
        assert_eq!(state.active_id(), Some(id_c));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("c.txt".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn adding_document_without_activation_preserves_previous_active_and_tab_order() {
        let mut state = AppState::new();
        let first = state.add_document(doc_named("first.txt"));
        let second = state
            .try_add_document_with_registration(doc_named("second.txt"), |_| Ok::<(), ()>(()))
            .expect("registration should succeed")
            .expect("document ID allocation should succeed");

        assert_eq!(state.active_id(), Some(first));
        assert_eq!(titles(&state), vec!["first.txt", "second.txt"]);
        assert!(state.set_active(second));
        assert_eq!(state.active_id(), Some(second));
        assert_invariants(&state);
    }

    #[test]
    fn rolling_back_staged_document_keeps_existing_active_document_and_order() {
        let mut state = AppState::new();
        let first = state.add_document(doc_named("first.txt"));
        let second = state
            .try_add_document_with_registration(doc_named("staged.txt"), |_| Ok::<(), ()>(()))
            .expect("registration should succeed")
            .expect("document ID allocation should succeed");

        assert!(state.close_by_id(second).is_some());
        assert_eq!(titles(&state), vec!["first.txt"]);
        assert_eq!(state.active_id(), Some(first));
        assert_invariants(&state);
    }

    #[test]
    fn failed_tab_registration_does_not_add_or_activate_document() {
        let mut state = AppState::new();
        let active = state.add_document(doc_named("active.txt"));

        let result = state.try_add_document_with_registration(doc_named("not-added.txt"), |_| {
            Err::<(), _>("tab registration failed")
        });

        assert_eq!(result, Err("tab registration failed"));
        assert_eq!(state.active_id(), Some(active));
        assert_eq!(titles(&state), vec!["active.txt"]);
        assert_invariants(&state);
    }

    #[test]
    fn new_document_creates_untitled_document() {
        let mut state = AppState::new();
        state.add_document(doc_named("existing.txt"));

        let doc_id = state.new_document();

        assert_eq!(state.len(), 2);
        assert_eq!(state.active_id(), Some(doc_id));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("Untitled".to_string())
        );
        assert!(matches!(
            state.active_document(),
            Some(document) if document.path().is_none() && !document.is_modified()
        ));
        assert_eq!(state.documents()[0].title(), "existing.txt");
        assert_invariants(&state);
    }

    #[test]
    fn set_active_changes_active_document_by_id() {
        let mut state = AppState::new();
        let id_a = state.add_document(doc_named("a.txt"));
        let id_b = state.add_document(doc_named("b.txt"));

        assert_eq!(state.active_id(), Some(id_b));

        assert!(state.set_active(id_a));
        assert_eq!(state.active_id(), Some(id_a));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("a.txt".to_string())
        );

        assert!(state.set_active(id_b));
        assert_eq!(state.active_id(), Some(id_b));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("b.txt".to_string())
        );

        assert!(state.set_active(id_b));
        assert_eq!(state.active_id(), Some(id_b));
        assert_invariants(&state);
    }

    #[test]
    fn set_active_with_invalid_id_does_not_change_state() {
        let missing_id = AppState::new().new_document();
        let mut empty = AppState::new();
        assert!(!empty.set_active(missing_id));
        assert_eq!(empty.active_id(), None);
        assert!(empty.is_empty());
        assert_invariants(&empty);

        let mut state = AppState::new();
        let id_a = state.add_document(doc_named("a.txt"));
        let id_b = state.add_document(doc_named("b.txt"));
        state.close_by_id(id_b);
        assert!(!state.set_active(id_b));
        assert_eq!(state.active_id(), Some(id_a));
        assert_invariants(&state);
    }

    #[test]
    fn active_document_mut_mutates_only_active_document() {
        let mut state = AppState::new();
        let id_a = state.add_document(doc_named("a.txt"));
        let _id_b = state.add_document(doc_named("b.txt"));
        state.set_active(id_a);

        if let Some(document) = state.active_document_mut() {
            document.set_modified(true);
        }

        assert_eq!(state.active_id(), Some(id_a));
        assert!(state.documents()[0].is_modified());
        assert!(!state.documents()[1].is_modified());
        assert_eq!(titles(&state), vec!["a.txt", "b.txt"]);
        assert_invariants(&state);
    }

    #[test]
    fn close_inactive_document_before_active_keeps_same_active_id() {
        let mut state = AppState::new();
        let _id_a = state.add_document(doc_named("a.txt"));
        let id_b = state.add_document(doc_named("b.txt"));
        let _id_c = state.add_document(doc_named("c.txt"));

        state.set_active(id_b);

        let removed = state.close_document(0);

        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("a.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["b.txt", "c.txt"]);
        assert_eq!(state.active_id(), Some(id_b));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("b.txt".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn close_inactive_document_after_active_keeps_active_id() {
        let mut state = AppState::new();
        let _id_a = state.add_document(doc_named("a.txt"));
        let id_b = state.add_document(doc_named("b.txt"));
        let _id_c = state.add_document(doc_named("c.txt"));
        state.set_active(id_b);

        let removed = state.close_document(2);

        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("c.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["a.txt", "b.txt"]);
        assert_eq!(state.active_id(), Some(id_b));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("b.txt".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn close_active_document_selects_next_by_id() {
        let mut state = AppState::new();
        let _id_a = state.add_document(doc_named("a.txt"));
        let id_b = state.add_document(doc_named("b.txt"));
        let id_c = state.add_document(doc_named("c.txt"));
        state.set_active(id_b);

        let removed = state.close_active_document();

        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("b.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["a.txt", "c.txt"]);
        assert_eq!(state.active_id(), Some(id_c));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("c.txt".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn close_active_last_document_selects_previous() {
        let mut state = AppState::new();
        let _id_a = state.add_document(doc_named("a.txt"));
        let id_b = state.add_document(doc_named("b.txt"));
        let _id_c = state.add_document(doc_named("c.txt"));

        let removed = state.close_active_document();

        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("c.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["a.txt", "b.txt"]);
        assert_eq!(state.active_id(), Some(id_b));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("b.txt".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn close_only_document_leaves_state_empty() {
        let mut state = AppState::new();
        let _id_only = state.add_document(doc_named("only.txt"));

        let removed = state.close_document(0);

        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("only.txt".to_string())
        );
        assert!(state.is_empty());
        assert_eq!(state.len(), 0);
        assert_eq!(state.active_id(), None);
        assert!(state.active_document().is_none());
        assert!(state.active_document_mut().is_none());
        assert!(state.documents().is_empty());
        assert_invariants(&state);
    }

    #[test]
    fn close_document_with_invalid_index_returns_none_and_keeps_state() {
        let mut empty = AppState::new();
        assert!(empty.close_document(0).is_none());
        assert!(empty.close_active_document().is_none());
        assert!(empty.is_empty());
        assert_eq!(empty.active_id(), None);
        assert_invariants(&empty);

        let mut state = AppState::new();
        let id_a = state.add_document(doc_named("a.txt"));
        state.add_document(doc_named("b.txt"));
        assert!(state.set_active(id_a));

        assert!(state.close_document(2).is_none());
        assert!(state.close_document(usize::MAX).is_none());
        assert_eq!(state.len(), 2);
        assert_eq!(titles(&state), vec!["a.txt", "b.txt"]);
        assert_eq!(state.active_id(), Some(id_a));
        assert_invariants(&state);
    }

    #[test]
    fn close_document_preserves_order_of_remaining_documents() {
        let mut state = AppState::new();
        let _id_a = state.add_document(doc_named("a.txt"));
        let _id_b = state.add_document(doc_named("b.txt"));
        let _id_c = state.add_document(doc_named("c.txt"));
        let id_d = state.add_document(doc_named("d.txt"));

        let removed = state.close_document(1);

        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("b.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["a.txt", "c.txt", "d.txt"]);
        assert_eq!(state.active_id(), Some(id_d));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("d.txt".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn repeated_close_operations_keep_invariants() {
        let mut state = AppState::new();
        let id_a = state.add_document(doc_named("a.txt"));
        let id_b = state.add_document(doc_named("b.txt"));
        let id_c = state.add_document(doc_named("c.txt"));
        let id_d = state.add_document(doc_named("d.txt"));
        state.set_active(id_d);

        assert_eq!(state.active_id(), Some(id_d));
        assert_invariants(&state);

        let removed = state.close_active_document();
        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("d.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["a.txt", "b.txt", "c.txt"]);
        assert_eq!(state.active_id(), Some(id_c));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("c.txt".to_string())
        );
        assert_invariants(&state);

        let removed = state.close_active_document();
        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("c.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["a.txt", "b.txt"]);
        assert_eq!(state.active_id(), Some(id_b));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("b.txt".to_string())
        );
        assert_invariants(&state);

        let removed = state.close_active_document();
        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("b.txt".to_string())
        );
        assert!(!state.is_empty());
        assert_eq!(state.active_id(), Some(id_a));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("a.txt".to_string())
        );
        assert_invariants(&state);

        let removed = state.close_active_document();
        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("a.txt".to_string())
        );
        assert!(state.is_empty());
        assert_eq!(state.active_id(), None);
        assert!(state.close_active_document().is_none());
        assert_invariants(&state);
    }

    #[test]
    fn replace_active_document_replaces_only_active_and_adds_when_empty() {
        let mut state = AppState::new();
        assert_eq!(state.replace_active_document(doc_named("first.txt")), 0);
        let id_first = state.active_id().expect("active id");

        assert_eq!(state.len(), 1);
        assert_eq!(
            state.active_document().map(Document::title),
            Some("first.txt".to_string())
        );

        state.add_document(doc_named("second.txt"));
        assert!(state.set_active(id_first));
        let index = state.replace_active_document(doc_named("replacement.txt"));

        assert_eq!(index, 0);
        assert_eq!(titles(&state), vec!["replacement.txt", "second.txt"]);
        assert_eq!(state.active_id(), Some(id_first));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("replacement.txt".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn window_title_tracks_active_document_state() {
        let mut state = AppState::new();
        state.new_document();
        assert_eq!(
            state.window_title(Language::English),
            "Untitled - JustNotes"
        );
        assert_eq!(
            state.window_title(Language::Spanish),
            "Sin título - JustNotes"
        );

        state
            .active_document_mut()
            .expect("active document")
            .set_modified(true);
        assert_eq!(
            state.window_title(Language::English),
            "*Untitled - JustNotes"
        );

        state.replace_active_document(Document::from_loaded(
            PathBuf::from(r"C:\notes\document.txt"),
            "text".to_string(),
            crate::document::Encoding::Utf8,
        ));
        assert_eq!(
            state.window_title(Language::English),
            "document.txt - JustNotes"
        );
    }

    #[test]
    fn confirm_modified_document_skips_prompt_when_unmodified() {
        use std::cell::Cell;
        let prompted = Cell::new(0);
        let saved = Cell::new(0);

        let proceed = confirm_modified_document(
            false,
            || {
                prompted.set(prompted.get() + 1);
                SaveChoice::Cancel
            },
            || {
                saved.set(saved.get() + 1);
                false
            },
        );

        assert!(proceed);
        assert_eq!(prompted.get(), 0);
        assert_eq!(saved.get(), 0);
    }

    #[test]
    fn confirm_modified_document_save_requires_success() {
        use std::cell::Cell;
        for (save_succeeds, expected) in [(true, true), (false, false)] {
            let prompted = Cell::new(0);
            let saved = Cell::new(0);

            let proceed = confirm_modified_document(
                true,
                || {
                    prompted.set(prompted.get() + 1);
                    SaveChoice::Save
                },
                || {
                    saved.set(saved.get() + 1);
                    save_succeeds
                },
            );

            assert_eq!(proceed, expected);
            assert_eq!(prompted.get(), 1);
            assert_eq!(saved.get(), 1);
        }
    }

    #[test]
    fn confirm_modified_document_dont_save_and_cancel() {
        use std::cell::Cell;
        let saved = Cell::new(0);
        let proceed = confirm_modified_document(
            true,
            || SaveChoice::DontSave,
            || {
                saved.set(saved.get() + 1);
                false
            },
        );
        assert!(proceed);
        assert_eq!(saved.get(), 0);

        let saved = Cell::new(0);
        let proceed = confirm_modified_document(
            true,
            || SaveChoice::Cancel,
            || {
                saved.set(saved.get() + 1);
                true
            },
        );
        assert!(!proceed);
        assert_eq!(saved.get(), 0);
    }

    #[test]
    fn document_ids_are_stable_and_not_reused() {
        let mut state = AppState::new();
        let id1 = state.add_document(doc_named("first.txt"));
        let id2 = state.add_document(doc_named("second.txt"));

        state.close_document(0);

        let id3 = state.new_document();

        assert_ne!(id1, id2);
        assert_ne!(id1, id3);
        assert_ne!(id2, id3);

        assert_eq!(state.len(), 2);
        assert_eq!(state.documents()[0].title(), "second.txt");
        assert_eq!(state.documents()[1].title(), "Untitled");
        assert_invariants(&state);
    }

    #[test]
    fn app_set_active_on_new_document() {
        let mut state = AppState::new();
        let _id_a = state.add_document(doc_named("a.txt"));
        let id_b = state.new_document();

        assert!(state.set_active(id_b));
        assert_eq!(state.active_id(), Some(id_b));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("Untitled".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn add_document_assigns_id_accessible_via_document_getter() {
        let mut state = AppState::new();
        let doc = doc_named("assigned.txt");
        assert_eq!(doc.id(), None);

        let id = state.add_document(doc);
        assert_eq!(state.active_document().and_then(Document::id), Some(id));
        assert_invariants(&state);
    }

    #[test]
    fn close_by_id_closes_target_and_updates_active() {
        let mut state = AppState::new();
        let id_a = state.add_document(doc_named("a.txt"));
        let id_b = state.add_document(doc_named("b.txt"));
        let id_c = state.add_document(doc_named("c.txt"));
        state.set_active(id_b);

        let closed_a = state.close_by_id(id_a);
        assert_eq!(
            closed_a.as_ref().map(Document::title),
            Some("a.txt".to_string())
        );
        assert_eq!(state.active_id(), Some(id_b));

        assert!(state.close_by_id(id_a).is_none());

        let closed_b = state.close_by_id(id_b);
        assert_eq!(
            closed_b.as_ref().map(Document::title),
            Some("b.txt".to_string())
        );
        assert_eq!(state.active_id(), Some(id_c));

        let closed_c = state.close_by_id(id_c);
        assert_eq!(
            closed_c.as_ref().map(Document::title),
            Some("c.txt".to_string())
        );
        assert_eq!(state.active_id(), None);
        assert!(state.is_empty());
        assert_invariants(&state);
    }

    #[test]
    fn try_add_document_rejects_id_overflow_without_reusing_ids() {
        let mut state = AppState::new();
        state.next_id = Some(u64::MAX);

        let max_id = state.try_add_document(doc_named("max.txt"));
        assert!(max_id.is_some());
        assert_eq!(state.len(), 1);

        let overflow = state.try_add_document(doc_named("overflow.txt"));
        assert!(overflow.is_none());
        assert_eq!(state.len(), 1);
        assert_eq!(state.active_id(), max_id);
        assert_invariants(&state);
    }

    #[test]
    fn replace_active_document_preserves_id_on_document_struct() {
        let mut state = AppState::new();
        let id_a = state.add_document(doc_named("a.txt"));
        state.add_document(doc_named("b.txt"));
        state.set_active(id_a);

        state.replace_active_document(doc_named("replaced.txt"));
        assert_eq!(state.active_id(), Some(id_a));
        assert_eq!(state.active_document().and_then(Document::id), Some(id_a));
        assert_invariants(&state);
    }

    #[test]
    fn find_by_path_returns_the_open_document_ignoring_ascii_case() {
        let mut state = AppState::new();
        let id_a = state.add_document(Document::with_path(PathBuf::from("notes.txt")));
        let id_b = state.add_document(Document::with_path(PathBuf::from("other.txt")));

        assert_eq!(state.find_by_path(Path::new("notes.txt")), Some(id_a));
        assert_eq!(state.find_by_path(Path::new("NOTES.TXT")), Some(id_a));
        assert_eq!(state.find_by_path(Path::new("other.txt")), Some(id_b));
    }

    #[test]
    fn find_by_path_ignores_untitled_documents_and_unknown_paths() {
        let mut state = AppState::new();
        state.new_document();
        assert_eq!(state.find_by_path(Path::new("untitled.txt")), None);

        state.add_document(Document::with_path(PathBuf::from("notes.txt")));
        assert_eq!(state.find_by_path(Path::new("notes-copy.txt")), None);
    }

    #[test]
    fn find_by_path_forgets_documents_once_closed() {
        let mut state = AppState::new();
        let id = state.add_document(Document::with_path(PathBuf::from("notes.txt")));
        assert_eq!(state.find_by_path(Path::new("notes.txt")), Some(id));

        state.close_by_id(id);
        assert_eq!(state.find_by_path(Path::new("notes.txt")), None);
    }

    #[test]
    fn rolling_back_an_active_staged_document_restores_the_previous_active_document() {
        // Regression guard for F2-02: the rollback path closes the staged document by id.
        let mut state = AppState::new();
        let previous = state.add_document(doc_named("previous.txt"));
        let staged = state
            .try_add_document_with_registration(doc_named("staged.txt"), |_| Ok::<(), ()>(()))
            .expect("registration should succeed")
            .expect("document ID allocation should succeed");
        assert!(state.set_active(staged));

        assert!(state.close_by_id(staged).is_some());
        assert_eq!(state.active_id(), Some(previous));
        assert_eq!(state.len(), 1);
        assert_invariants(&state);
    }

    #[test]
    fn other_document_with_path_excludes_the_saving_document() {
        let mut state = AppState::new();
        let saving = state.add_document(Document::with_path(PathBuf::from("draft.txt")));
        let other = state.add_document(Document::with_path(PathBuf::from("notes.txt")));

        assert_eq!(
            state.other_document_with_path(Path::new("notes.txt"), saving),
            Some(other)
        );
        assert_eq!(
            state.other_document_with_path(Path::new("NOTES.TXT"), saving),
            Some(other)
        );
        // A document may keep its own path.
        assert_eq!(
            state.other_document_with_path(Path::new("draft.txt"), saving),
            None
        );
        assert_eq!(
            state.other_document_with_path(Path::new("free.txt"), saving),
            None
        );
    }
}
