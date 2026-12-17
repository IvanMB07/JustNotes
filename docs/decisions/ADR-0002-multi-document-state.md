# ADR-0002: Model documents as a collection from day one

- Status: Accepted
- Date: 2026-12-17

## Context

Tabs are planned for Phase 4, but file operations, modified-state tracking, and command dispatch will all depend on the document model. Starting with one global document and retrofitting tabs later would create avoidable cross-cutting changes.

## Decision

Represent open documents as `Vec<Document>` in application state and track the active document from the beginning. Each Document owns its EDIT control handle and document metadata (path, modified state, encoding, and line-ending format). The initial UI may expose only one document.

## Consequences

- File and editing commands are designed around the active Document.
- The first milestone remains simple while preserving the future tab model.
- Document lifecycle and Win32 handle ownership must be explicitly managed.
