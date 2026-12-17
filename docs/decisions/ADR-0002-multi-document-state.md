# ADR-0002: Model documents as a collection from day one

- Status: Accepted (document collection and active-document model)
- Date: 2026-12-17

## Context

Tabs are planned for Phase 2. File operations, modified-state tracking, and command dispatch all depend on the document model. Starting with one global document and retrofitting tabs later would create avoidable cross-cutting changes.

## Decision

Represent open documents as Vec<Document> in application state and track the active document from the beginning. The initial UI may expose only one document, while the core model already supports multiple documents.

The implemented AppState follows this decision: it owns a vector of documents, tracks the active index, and provides add/select/close operations.

## Native control association and ownership

The initial design proposed associating each Document with its EDIT control handle. The current Document.edit_handle: Option<isize> is only a placeholder; no native control exists yet.

**Ownership is intentionally unresolved by this ADR.** Before Win32 integration, define whether the UI layer owns EDIT HWND creation/destruction and maintains a document-to-control association, or whether another explicit owner is justified. A raw handle stored in Document must not imply ownership by itself. Update this ADR or add a new ADR once the lifecycle decision is made.

## Consequences

- File and editing commands are designed around the active Document.
- The first UI milestone can remain simple while preserving the future tab model.
- The model's close operation updates application state but does not prompt for unsaved changes or destroy native controls.
- UI/controller code must coordinate user confirmation and native resource cleanup before removing a document from application state.
