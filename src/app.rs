//! Application state for JustNotes

use crate::document::Document;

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
#[derive(Debug)]
pub struct AppState {
    documents: Vec<Document>,
    active_index: Option<usize>,
}

impl AppState {
    /// Create an empty application state.
    pub fn new() -> Self {
        Self {
            documents: Vec::new(),
            active_index: None,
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

    /// Get the index of the active document.
    pub fn active_index(&self) -> Option<usize> {
        self.active_index
    }

    /// Get the active document.
    pub fn active_document(&self) -> Option<&Document> {
        self.active_index
            .and_then(|index| self.documents.get(index))
    }

    /// Get the active document mutably.
    pub fn active_document_mut(&mut self) -> Option<&mut Document> {
        match self.active_index {
            Some(index) => self.documents.get_mut(index),
            None => None,
        }
    }

    /// Add an existing document and make it active.
    pub fn add_document(&mut self, document: Document) -> usize {
        self.documents.push(document);
        let index = self.documents.len() - 1;
        self.active_index = Some(index);
        index
    }

    /// Add a new untitled document and make it active.
    pub fn new_document(&mut self) -> usize {
        self.add_document(Document::new())
    }

    /// Select the active document by index.
    pub fn set_active(&mut self, index: usize) -> bool {
        if index < self.documents.len() {
            self.active_index = Some(index);
            true
        } else {
            false
        }
    }

    /// Close the document at the given index.
    pub fn close_document(&mut self, index: usize) -> Option<Document> {
        if index >= self.documents.len() {
            return None;
        }

        let removed = self.documents.remove(index);
        let new_len = self.documents.len();

        self.active_index = if new_len == 0 {
            None
        } else {
            match self.active_index {
                Some(active) if active == index => {
                    if index < new_len {
                        Some(index)
                    } else {
                        Some(new_len - 1)
                    }
                }
                Some(active) if index < active => Some(active - 1),
                Some(active) => Some(active),
                None => None,
            }
        };

        Some(removed)
    }

    /// Close the active document.
    pub fn close_active_document(&mut self) -> Option<Document> {
        let index = self.active_index?;
        self.close_document(index)
    }

    /// Replace the active document, or add it when no document exists.
    pub fn replace_active_document(&mut self, document: Document) -> usize {
        if let Some(index) = self.active_index {
            self.documents[index] = document;
            index
        } else {
            self.add_document(document)
        }
    }

    /// Display title for the active document, or a fallback application title.
    pub fn window_title(&self) -> String {
        self.active_document()
            .map(Document::window_title)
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
        match state.active_index() {
            Some(index) => {
                assert!(!state.is_empty());
                assert!(index < state.len());
                assert!(state.active_document().is_some());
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
        assert_eq!(state.active_index(), None);
        assert!(state.active_document().is_none());
        assert!(state.active_document_mut().is_none());
        assert_invariants(&state);
    }

    #[test]
    fn add_document_to_empty_activates_it() {
        let mut state = AppState::new();
        let index = state.add_document(doc_named("uno.txt"));

        assert_eq!(index, 0);
        assert_eq!(state.len(), 1);
        assert!(!state.is_empty());
        assert_eq!(state.active_index(), Some(0));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("uno.txt".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn add_document_appends_and_activates_new_document() {
        let mut state = AppState::new();
        assert_eq!(state.add_document(doc_named("a.txt")), 0);
        assert_eq!(state.add_document(doc_named("b.txt")), 1);
        assert_eq!(state.add_document(doc_named("c.txt")), 2);

        assert_eq!(state.len(), 3);
        assert_eq!(titles(&state), vec!["a.txt", "b.txt", "c.txt"]);
        assert_eq!(state.active_index(), Some(2));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("c.txt".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn new_document_creates_untitled_document() {
        let mut state = AppState::new();
        state.add_document(doc_named("existing.txt"));

        let index = state.new_document();

        assert_eq!(index, 1);
        assert_eq!(state.len(), 2);
        assert_eq!(state.active_index(), Some(1));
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
    fn set_active_changes_active_document() {
        let mut state = AppState::new();
        state.add_document(doc_named("a.txt"));
        state.add_document(doc_named("b.txt"));
        assert_eq!(state.active_index(), Some(1));

        assert!(state.set_active(0));
        assert_eq!(state.active_index(), Some(0));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("a.txt".to_string())
        );

        assert!(state.set_active(1));
        assert_eq!(state.active_index(), Some(1));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("b.txt".to_string())
        );

        assert!(state.set_active(1));
        assert_eq!(state.active_index(), Some(1));
        assert_invariants(&state);
    }

    #[test]
    fn set_active_with_invalid_index_does_not_change_state() {
        let mut empty = AppState::new();
        assert!(!empty.set_active(0));
        assert_eq!(empty.active_index(), None);
        assert!(empty.is_empty());
        assert_invariants(&empty);

        let mut state = AppState::new();
        state.add_document(doc_named("a.txt"));
        state.add_document(doc_named("b.txt"));
        assert!(state.set_active(0));

        assert!(!state.set_active(2));
        assert!(!state.set_active(usize::MAX));
        assert_eq!(state.len(), 2);
        assert_eq!(titles(&state), vec!["a.txt", "b.txt"]);
        assert_eq!(state.active_index(), Some(0));
        assert_invariants(&state);
    }

    #[test]
    fn active_document_mut_mutates_only_active_document() {
        let mut state = AppState::new();
        state.add_document(doc_named("a.txt"));
        state.add_document(doc_named("b.txt"));
        assert!(state.set_active(0));

        if let Some(document) = state.active_document_mut() {
            document.set_modified(true);
        }

        assert_eq!(state.active_index(), Some(0));
        assert!(state.documents()[0].is_modified());
        assert!(!state.documents()[1].is_modified());
        assert_eq!(titles(&state), vec!["a.txt", "b.txt"]);
        assert_invariants(&state);
    }

    #[test]
    fn close_inactive_document_before_active_keeps_same_active() {
        let mut state = AppState::new();
        state.add_document(doc_named("a.txt"));
        state.add_document(doc_named("b.txt"));
        state.add_document(doc_named("c.txt"));

        let removed = state.close_document(0);

        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("a.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["b.txt", "c.txt"]);
        assert_eq!(state.active_index(), Some(1));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("c.txt".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn close_inactive_document_after_active_keeps_active_index() {
        let mut state = AppState::new();
        state.add_document(doc_named("a.txt"));
        state.add_document(doc_named("b.txt"));
        state.add_document(doc_named("c.txt"));
        assert!(state.set_active(1));

        let removed = state.close_document(2);

        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("c.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["a.txt", "b.txt"]);
        assert_eq!(state.active_index(), Some(1));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("b.txt".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn close_active_document_selects_next_document() {
        let mut state = AppState::new();
        state.add_document(doc_named("a.txt"));
        state.add_document(doc_named("b.txt"));
        state.add_document(doc_named("c.txt"));
        assert!(state.set_active(1));

        let removed = state.close_active_document();

        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("b.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["a.txt", "c.txt"]);
        assert_eq!(state.active_index(), Some(1));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("c.txt".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn close_active_last_document_selects_previous() {
        let mut state = AppState::new();
        state.add_document(doc_named("a.txt"));
        state.add_document(doc_named("b.txt"));
        state.add_document(doc_named("c.txt"));

        let removed = state.close_active_document();

        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("c.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["a.txt", "b.txt"]);
        assert_eq!(state.active_index(), Some(1));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("b.txt".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn close_only_document_leaves_state_empty() {
        let mut state = AppState::new();
        state.add_document(doc_named("only.txt"));

        let removed = state.close_document(0);

        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("only.txt".to_string())
        );
        assert!(state.is_empty());
        assert_eq!(state.len(), 0);
        assert_eq!(state.active_index(), None);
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
        assert_eq!(empty.active_index(), None);
        assert_invariants(&empty);

        let mut state = AppState::new();
        state.add_document(doc_named("a.txt"));
        state.add_document(doc_named("b.txt"));
        assert!(state.set_active(0));

        assert!(state.close_document(2).is_none());
        assert!(state.close_document(usize::MAX).is_none());
        assert_eq!(state.len(), 2);
        assert_eq!(titles(&state), vec!["a.txt", "b.txt"]);
        assert_eq!(state.active_index(), Some(0));
        assert_invariants(&state);
    }

    #[test]
    fn close_document_preserves_order_of_remaining_documents() {
        let mut state = AppState::new();
        state.add_document(doc_named("a.txt"));
        state.add_document(doc_named("b.txt"));
        state.add_document(doc_named("c.txt"));
        state.add_document(doc_named("d.txt"));

        let removed = state.close_document(1);

        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("b.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["a.txt", "c.txt", "d.txt"]);
        assert_eq!(state.active_index(), Some(2));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("d.txt".to_string())
        );
        assert_invariants(&state);
    }

    #[test]
    fn repeated_close_operations_keep_invariants() {
        let mut state = AppState::new();
        state.add_document(doc_named("a.txt"));
        state.add_document(doc_named("b.txt"));
        state.add_document(doc_named("c.txt"));
        state.add_document(doc_named("d.txt"));
        assert_eq!(state.active_index(), Some(3));
        assert_invariants(&state);

        let removed = state.close_document(3);
        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("d.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["a.txt", "b.txt", "c.txt"]);
        assert_eq!(state.active_index(), Some(2));
        assert_invariants(&state);

        let removed = state.close_active_document();
        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("c.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["a.txt", "b.txt"]);
        assert_eq!(state.active_index(), Some(1));
        assert_eq!(
            state.active_document().map(Document::title),
            Some("b.txt".to_string())
        );
        assert_invariants(&state);

        let removed = state.close_document(0);
        assert_eq!(
            removed.as_ref().map(Document::title),
            Some("a.txt".to_string())
        );
        assert_eq!(titles(&state), vec!["b.txt"]);
        assert_eq!(state.active_index(), Some(0));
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
        assert!(state.is_empty());
        assert_eq!(state.active_index(), None);
        assert!(state.close_active_document().is_none());
        assert_invariants(&state);
    }

    #[test]
    fn replace_active_document_replaces_only_active_and_adds_when_empty() {
        let mut state = AppState::new();
        assert_eq!(state.replace_active_document(doc_named("first.txt")), 0);
        assert_eq!(state.len(), 1);
        assert_eq!(
            state.active_document().map(Document::title),
            Some("first.txt".to_string())
        );

        state.add_document(doc_named("second.txt"));
        assert!(state.set_active(0));
        let index = state.replace_active_document(doc_named("replacement.txt"));

        assert_eq!(index, 0);
        assert_eq!(titles(&state), vec!["replacement.txt", "second.txt"]);
        assert_eq!(state.active_index(), Some(0));
        assert_invariants(&state);
    }

    #[test]
    fn window_title_tracks_active_document_state() {
        let mut state = AppState::new();
        state.new_document();
        assert_eq!(state.window_title(), "Untitled - JustNotes");

        state
            .active_document_mut()
            .expect("active document")
            .set_modified(true);
        assert_eq!(state.window_title(), "*Untitled - JustNotes");

        state.replace_active_document(Document::from_loaded(
            PathBuf::from(r"C:\notes\document.txt"),
            "text".to_string(),
            crate::document::Encoding::Utf8,
        ));
        assert_eq!(state.window_title(), "document.txt - JustNotes");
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
}
