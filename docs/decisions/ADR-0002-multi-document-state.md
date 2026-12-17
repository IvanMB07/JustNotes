# ADR-0002: Model documents as a collection from day one

- Status: Accepted (document collection and active-document model; native handle ownership resolved by ADR-0003)
- Date: 2026-12-17

## Context

Tabs are planned for Phase 2. File operations, modified-state tracking, and command dispatch all depend on the document model. Starting with one global document and retrofitting tabs later would create avoidable cross-cutting changes.

## Decision

Represent open documents as Vec<Document> in application state and track the active document from the beginning. The initial UI may expose only one document, while the core model already supports multiple documents.

The implemented AppState follows this decision: it owns a vector of documents, tracks the active index, and provides add/select/close operations.

## Native control association and ownership

The initial design proposed associating each `Document` with its EDIT control handle. That provisional field (`Document.edit_handle: Option<isize>`) has been removed. ADR-0003 defines the implemented decision: the Win32 UI layer owns HWND creation/destruction and keeps `Document` Win32-free. Any future document-to-control mapping for tabs belongs in UI-layer state, not in `Document`.

## Consequences

- File and editing commands are designed around the active Document.
- The first UI milestone can remain simple while preserving the future tab model.
- The model's close operation updates application state but does not prompt for unsaved changes or destroy native controls.
- UI/controller code coordinates user confirmation and native resource cleanup before removing a document from application state; the native ownership model is documented in ADR-0003.
