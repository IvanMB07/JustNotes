# JustNotes

**JustNotes** is a lightweight, native Windows text editor built with Rust and the Win32 API.

The project aims to provide a focused, classic Notepad-like experience with basic tabs, file operations, search, and modest customization—without UI frameworks, accounts, cloud services, or AI features.

## Project goals

- Native Win32 interface using the official Rust `windows` crate.
- Small, self-contained Windows executable.
- Native Windows `EDIT` controls for text editing.
- Basic multi-document/tab support.
- Explicit handling of text encodings and line endings.
- Incremental development with verifiable changes.

The single-digit-MB memory target is an optimization goal to measure, not a guaranteed result.

## Platform and toolchain

- Windows 10/11 (target platform; compatibility will be verified during development).
- Rust stable, MSVC toolchain.
- Windows SDK.
- Visual Studio Build Tools (MSVC C++ build tools).

## Build

From a Developer PowerShell or a terminal where the MSVC linker and Windows SDK are available:

```powershell
cargo check
cargo build
cargo build --release
```

The release executable will be produced at:

```
target/release/justnotes.exe
```

## Project documentation

- [Development plan](docs/PLAN.md)
- [Architecture overview](docs/ARCHITECTURE.md)
- [Requirements baseline](docs/REQUIREMENTS.md)
- [Architecture decisions](docs/decisions/)

## Development workflow

Work is organized around `main` (stable) and `develop` (integration), with focused feature/fix/docs branches and pull requests. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Scope exclusions

Session auto-restore, spell checking, syntax highlighting, plugins, advanced printing, Fluent/Mica styling, accounts, cloud synchronization, and AI features are out of scope unless explicitly reconsidered.

## Status

Project foundation and planning. Application functionality has not yet been implemented.
