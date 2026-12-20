//! Tab infrastructure for JustNotes.

use std::collections::HashMap;
use std::fmt;
use windows::Win32::Foundation::HWND;

use crate::document::DocumentId;

/// Errors returned by `TabsState` operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabsError {
    /// The provided `HWND` is null or `INVALID_HANDLE_VALUE`.
    InvalidHandle,
    /// The `DocumentId` is already associated with an EDIT control.
    DuplicateDocument(DocumentId),
    /// The `HWND` is already associated with another document.
    DuplicateHandle,
    /// The `DocumentId` has no associated EDIT control.
    DocumentNotFound(DocumentId),
}

impl fmt::Display for TabsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHandle => write!(f, "invalid Win32 window handle"),
            Self::DuplicateDocument(doc_id) => {
                write!(f, "document {doc_id:?} is already associated with a tab")
            }
            Self::DuplicateHandle => {
                write!(f, "EDIT handle is already associated with another document")
            }
            Self::DocumentNotFound(doc_id) => {
                write!(f, "document {doc_id:?} has no associated tab")
            }
        }
    }
}

impl std::error::Error for TabsError {}

/// UI-layer mapping between open documents (`DocumentId`) and their native
/// per-document `EDIT` control handles, plus the native tab control handle.
///
/// Tab order is owned exclusively by `AppState::documents()`. `TabsState` tracks
/// handle associations without owning or destroying Win32 handles.
#[derive(Debug)]
pub struct TabsState {
    doc_to_edit: HashMap<DocumentId, HWND>,
    tab_hwnd: Option<HWND>,
}

impl TabsState {
    /// Create an empty `TabsState` with no tab control handle yet.
    pub fn new() -> Self {
        Self {
            doc_to_edit: HashMap::new(),
            tab_hwnd: None,
        }
    }

    /// Return the native `SysTabControl32` handle, if initialized.
    pub fn tab_hwnd(&self) -> Option<HWND> {
        self.tab_hwnd
    }

    /// Store the native `SysTabControl32` handle after creation.
    pub fn set_tab_hwnd(&mut self, hwnd: HWND) -> Result<(), TabsError> {
        if is_invalid_hwnd(hwnd) {
            return Err(TabsError::InvalidHandle);
        }

        if self
            .doc_to_edit
            .values()
            .any(|&edit_hwnd| edit_hwnd == hwnd)
        {
            return Err(TabsError::DuplicateHandle);
        }

        self.tab_hwnd = Some(hwnd);
        Ok(())
    }

    /// Clear the stored `SysTabControl32` handle without destroying it.
    pub fn clear_tab_hwnd(&mut self) {
        self.tab_hwnd = None;
    }

    /// Associate a `DocumentId` with its valid, unique `EDIT` control handle.
    pub fn add_tab(&mut self, doc_id: DocumentId, edit_hwnd: HWND) -> Result<(), TabsError> {
        if is_invalid_hwnd(edit_hwnd) {
            return Err(TabsError::InvalidHandle);
        }
        if self.tab_hwnd == Some(edit_hwnd) {
            return Err(TabsError::DuplicateHandle);
        }
        if self.doc_to_edit.contains_key(&doc_id) {
            return Err(TabsError::DuplicateDocument(doc_id));
        }
        if self.doc_to_edit.values().any(|&hwnd| hwnd == edit_hwnd) {
            return Err(TabsError::DuplicateHandle);
        }

        self.doc_to_edit.insert(doc_id, edit_hwnd);
        Ok(())
    }

    /// Remove and return the `EDIT` handle associated with `doc_id`.
    ///
    /// Does not destroy the Win32 control; destruction belongs to the UI layer.
    pub fn remove_tab(&mut self, doc_id: DocumentId) -> Result<HWND, TabsError> {
        self.doc_to_edit
            .remove(&doc_id)
            .ok_or(TabsError::DocumentNotFound(doc_id))
    }

    /// Return the `EDIT` handle associated with `doc_id`, if any.
    pub fn get_edit_hwnd(&self, doc_id: DocumentId) -> Option<HWND> {
        self.doc_to_edit.get(&doc_id).copied()
    }

    /// Return the document associated with an EDIT control notification handle.
    pub fn document_for_edit(&self, edit_hwnd: HWND) -> Option<DocumentId> {
        self.doc_to_edit
            .iter()
            .find_map(|(&doc_id, &hwnd)| (hwnd == edit_hwnd).then_some(doc_id))
    }

    /// Return whether `doc_id` currently has an associated `EDIT` handle.
    pub fn contains(&self, doc_id: DocumentId) -> bool {
        self.doc_to_edit.contains_key(&doc_id)
    }

    /// Return the number of associated document/EDIT pairs.
    pub fn len(&self) -> usize {
        self.doc_to_edit.len()
    }

    /// Return `true` when no document/EDIT associations exist.
    pub fn is_empty(&self) -> bool {
        self.doc_to_edit.is_empty()
    }
}

fn is_invalid_hwnd(hwnd: HWND) -> bool {
    hwnd.is_invalid() || hwnd.0 == (-1isize as *mut std::ffi::c_void)
}

impl Default for TabsState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::AppState;

    fn fake_hwnd(id: usize) -> HWND {
        HWND(std::ptr::without_provenance_mut(id))
    }

    #[test]
    fn tabs_state_is_empty_by_default() {
        let state = TabsState::new();
        assert!(state.is_empty());
        assert_eq!(state.len(), 0);
        assert_eq!(state.tab_hwnd(), None);
    }

    #[test]
    fn add_tab_registers_and_queries_association() {
        let mut state = TabsState::new();
        let mut app = AppState::new();
        let doc_id = app.new_document();
        let edit_hwnd = fake_hwnd(101);

        assert_eq!(state.add_tab(doc_id, edit_hwnd), Ok(()));
        assert_eq!(state.len(), 1);
        assert!(!state.is_empty());
        assert!(state.contains(doc_id));
        assert_eq!(state.get_edit_hwnd(doc_id), Some(edit_hwnd));
    }

    #[test]
    fn remove_tab_returns_handle_and_leaves_empty() {
        let mut state = TabsState::new();
        let mut app = AppState::new();
        let doc_id = app.new_document();
        let edit_hwnd = fake_hwnd(101);

        state.add_tab(doc_id, edit_hwnd).unwrap();
        let removed = state.remove_tab(doc_id);
        assert_eq!(removed, Ok(edit_hwnd));
        assert_eq!(state.len(), 0);
        assert!(state.is_empty());
        assert!(!state.contains(doc_id));
        assert_eq!(state.get_edit_hwnd(doc_id), None);
    }

    #[test]
    fn remove_missing_tab_returns_error_without_changing_state() {
        let mut state = TabsState::new();
        let mut app = AppState::new();
        let doc1 = app.new_document();
        let doc2 = app.new_document();
        let hwnd1 = fake_hwnd(101);

        state.add_tab(doc1, hwnd1).unwrap();
        assert_eq!(
            state.remove_tab(doc2),
            Err(TabsError::DocumentNotFound(doc2))
        );
        assert_eq!(state.len(), 1);
        assert_eq!(state.get_edit_hwnd(doc1), Some(hwnd1));
    }

    #[test]
    fn add_tab_rejects_duplicate_document_id_without_changing_state() {
        let mut state = TabsState::new();
        let mut app = AppState::new();
        let doc_id = app.new_document();
        let hwnd1 = fake_hwnd(101);
        let hwnd2 = fake_hwnd(102);

        state.add_tab(doc_id, hwnd1).unwrap();
        assert_eq!(
            state.add_tab(doc_id, hwnd2),
            Err(TabsError::DuplicateDocument(doc_id))
        );
        assert_eq!(state.len(), 1);
        assert_eq!(state.get_edit_hwnd(doc_id), Some(hwnd1));
    }

    #[test]
    fn add_tab_rejects_duplicate_hwnd_without_changing_state() {
        let mut state = TabsState::new();
        let mut app = AppState::new();
        let doc1 = app.new_document();
        let doc2 = app.new_document();
        let shared_hwnd = fake_hwnd(101);

        state.add_tab(doc1, shared_hwnd).unwrap();
        assert_eq!(
            state.add_tab(doc2, shared_hwnd),
            Err(TabsError::DuplicateHandle)
        );
        assert_eq!(state.len(), 1);
        assert!(!state.contains(doc2));
        assert_eq!(state.get_edit_hwnd(doc1), Some(shared_hwnd));
    }

    #[test]
    fn add_tab_rejects_invalid_hwnd_without_changing_state() {
        let mut state = TabsState::new();
        let mut app = AppState::new();
        let doc_id = app.new_document();
        let invalid_handle_value = HWND(-1isize as *mut std::ffi::c_void);

        assert_eq!(
            state.add_tab(doc_id, HWND::default()),
            Err(TabsError::InvalidHandle)
        );
        assert_eq!(
            state.add_tab(doc_id, invalid_handle_value),
            Err(TabsError::InvalidHandle)
        );
        assert!(state.is_empty());
        assert!(!state.contains(doc_id));
    }

    #[test]
    fn tab_hwnd_management_rejects_invalid_and_stores_valid_handles() {
        let mut state = TabsState::new();
        assert_eq!(state.tab_hwnd(), None);

        assert_eq!(
            state.set_tab_hwnd(HWND::default()),
            Err(TabsError::InvalidHandle)
        );
        assert_eq!(state.tab_hwnd(), None);

        let valid_tab = fake_hwnd(200);
        assert_eq!(state.set_tab_hwnd(valid_tab), Ok(()));
        assert_eq!(state.tab_hwnd(), Some(valid_tab));

        assert_eq!(
            state.set_tab_hwnd(HWND::default()),
            Err(TabsError::InvalidHandle)
        );
        assert_eq!(state.tab_hwnd(), Some(valid_tab));
    }

    #[test]
    fn set_tab_hwnd_rejects_handle_already_used_by_edit_without_changing_state() {
        let mut state = TabsState::new();
        let mut app = AppState::new();
        let doc_id = app.new_document();
        let edit_hwnd = fake_hwnd(101);

        state.add_tab(doc_id, edit_hwnd).unwrap();
        assert_eq!(
            state.set_tab_hwnd(edit_hwnd),
            Err(TabsError::DuplicateHandle)
        );
        assert_eq!(state.tab_hwnd(), None);
    }

    #[test]
    fn add_tab_rejects_handle_already_used_by_tab_control_without_changing_state() {
        let mut state = TabsState::new();
        let mut app = AppState::new();
        let doc_id = app.new_document();
        let tab_hwnd = fake_hwnd(200);

        state.set_tab_hwnd(tab_hwnd).unwrap();
        assert_eq!(
            state.add_tab(doc_id, tab_hwnd),
            Err(TabsError::DuplicateHandle)
        );
        assert_eq!(state.len(), 0);
        assert!(!state.contains(doc_id));
        assert_eq!(state.get_edit_hwnd(doc_id), None);
    }
}
