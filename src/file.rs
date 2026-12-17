//! UTF-8 text file reading and writing.

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(windows)]
use windows::core::PCWSTR;

use crate::document::Encoding;

const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// Content and encoding detected while loading a text file.
#[derive(Debug, PartialEq, Eq)]
pub struct LoadedText {
    pub content: String,
    pub encoding: Encoding,
}

/// Errors that can occur while reading or writing text files.
#[derive(Debug)]
pub enum FileError {
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
    Sync {
        path: PathBuf,
        source: std::io::Error,
    },
    Replace {
        path: PathBuf,
        source: std::io::Error,
    },
    Cleanup {
        path: PathBuf,
        source: std::io::Error,
    },
    InvalidUtf8 {
        path: PathBuf,
    },
    UnsupportedEncoding {
        path: PathBuf,
        encoding: &'static str,
    },
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => {
                write!(f, "Could not read \"{}\": {source}", path.display())
            }
            Self::Write { path, source } => {
                write!(f, "Could not write temporary file for \"{}\": {source}", path.display())
            }
            Self::Sync { path, source } => {
                write!(f, "Could not sync temporary file for \"{}\": {source}", path.display())
            }
            Self::Replace { path, source } => {
                write!(f, "Could not replace \"{}\": {source}", path.display())
            }
            Self::Cleanup { path, source } => {
                write!(f, "Could not clean up temporary file for \"{}\": {source}", path.display())
            }
            Self::InvalidUtf8 { path } => write!(
                f,
                "\"{}\" is not valid UTF-8 text and was not opened. Other encodings are not supported yet.",
                path.display()
            ),
            Self::UnsupportedEncoding { path, encoding } => write!(
                f,
                "\"{}\" is encoded as {encoding}, which JustNotes does not support yet. Save it as UTF-8 and try again.",
                path.display()
            ),
        }
    }
}

/// Read a UTF-8 text file, accepting an optional UTF-8 BOM.
pub fn read_text_file(path: &Path) -> Result<LoadedText, FileError> {
    let bytes = fs::read(path).map_err(|source| FileError::Read {
        path: path.to_path_buf(),
        source,
    })?;

    let (data, encoding) = if bytes.starts_with(&UTF8_BOM) {
        (&bytes[UTF8_BOM.len()..], Encoding::Utf8Bom)
    } else if bytes.starts_with(&[0xFF, 0xFE]) {
        return Err(FileError::UnsupportedEncoding {
            path: path.to_path_buf(),
            encoding: "UTF-16 LE",
        });
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        return Err(FileError::UnsupportedEncoding {
            path: path.to_path_buf(),
            encoding: "UTF-16 BE",
        });
    } else {
        (bytes.as_slice(), Encoding::Utf8)
    };

    let content = std::str::from_utf8(data)
        .map_err(|_| FileError::InvalidUtf8 {
            path: path.to_path_buf(),
        })?
        .to_owned();

    Ok(LoadedText { content, encoding })
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn make_temp_path(target: &Path) -> Result<PathBuf, FileError> {
    let parent = target.parent().unwrap_or_else(|| Path::new(""));
    let stem = target.file_stem().and_then(|s| s.to_str()).unwrap_or("tmp");
    let ext = target.extension().and_then(|e| e.to_str()).unwrap_or("tmp");
    let pid = std::process::id();
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let name = format!(".{stem}.{pid}.{counter}.{ext}.tmp");
    let path = parent.join(name);
    if path.exists() {
        return Err(FileError::Write {
            path: target.to_path_buf(),
            source: io::Error::new(
                io::ErrorKind::AlreadyExists,
                "temporary file name collision",
            ),
        });
    }
    Ok(path)
}

/// RAII guard for a temporary file.
/// Attempts to delete the file on drop unless `forget` is called.
struct TempFileGuard {
    path: PathBuf,
    active: bool,
}

impl TempFileGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, active: true }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    /// Prevent automatic cleanup on drop (e.g., after successful replace).
    fn forget(mut self) {
        self.active = false;
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if self.active {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Trait for atomic write operations.
/// Allows explicit closure of the file handle before atomic replacement.
trait AtomicWriter {
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()>;
    fn flush(&mut self) -> io::Result<()>;
    fn sync_all(&mut self) -> io::Result<()>;
    /// Consumes the writer and returns the underlying file handle for explicit closure.
    fn finish(self) -> fs::File;
}

/// Production implementation using real fs::File.
struct RealAtomicWriter {
    file: fs::File,
}

impl AtomicWriter for RealAtomicWriter {
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.file.write_all(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }

    fn sync_all(&mut self) -> io::Result<()> {
        self.file.sync_all()
    }

    fn finish(self) -> fs::File {
        self.file
    }
}

/// Unified atomic write implementation.
/// Uses the AtomicWriter trait for write/flush/sync, and takes a replace function
/// to allow test injection while ensuring the file handle is closed before replace.
fn write_atomic_impl<W: AtomicWriter>(
    target: &Path,
    bytes: &[u8],
    mut writer: W,
    temp_guard: TempFileGuard,
    replace: impl FnOnce(&Path, &Path) -> Result<(), FileError>,
) -> Result<(), FileError> {
    // Write all bytes.
    writer.write_all(bytes).map_err(|source| FileError::Write {
        path: target.to_path_buf(),
        source,
    })?;

    // Flush and sync to durable storage.
    writer.flush().map_err(|source| FileError::Sync {
        path: target.to_path_buf(),
        source,
    })?;
    writer.sync_all().map_err(|source| FileError::Sync {
        path: target.to_path_buf(),
        source,
    })?;

    // Explicitly close the file handle before replacing.
    let _file = writer.finish();
    drop(_file);

    // Replace target atomically where possible.
    replace(temp_guard.path(), target)?;

    // Success: prevent guard from cleaning up the now-moved file.
    temp_guard.forget();

    Ok(())
}

/// Write text using the supported UTF-8 encoding with safe replacement.
pub fn write_text_file(path: &Path, content: &str, encoding: Encoding) -> Result<(), FileError> {
    match encoding {
        Encoding::Utf8 => write_atomic(path, content.as_bytes()),
        Encoding::Utf8Bom => {
            let mut bytes = Vec::with_capacity(UTF8_BOM.len() + content.len());
            bytes.extend_from_slice(&UTF8_BOM);
            bytes.extend_from_slice(content.as_bytes());
            write_atomic(path, &bytes)
        }
        Encoding::Utf16Le => Err(FileError::UnsupportedEncoding {
            path: path.to_path_buf(),
            encoding: "UTF-16 LE",
        }),
        Encoding::Utf16Be => Err(FileError::UnsupportedEncoding {
            path: path.to_path_buf(),
            encoding: "UTF-16 BE",
        }),
    }
}

fn write_atomic(target: &Path, bytes: &[u8]) -> Result<(), FileError> {
    let temp_path = make_temp_path(target)?;

    // Create the temp file with create_new to avoid collisions.
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp_path)
        .map_err(|source| FileError::Write {
            path: target.to_path_buf(),
            source,
        })?;

    // RAII guard for the temp file — will clean up on early return.
    let temp_guard = TempFileGuard::new(temp_path);

    let writer = RealAtomicWriter { file };
    write_atomic_impl(target, bytes, writer, temp_guard, replace_file)
}

#[cfg(windows)]
fn replace_file(src: &Path, dst: &Path) -> Result<(), FileError> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    let src_wide: Vec<u16> = src.as_os_str().encode_wide().chain(Some(0)).collect();
    let dst_wide: Vec<u16> = dst.as_os_str().encode_wide().chain(Some(0)).collect();

    // MOVEFILE_REPLACE_EXISTING replaces dst if it exists.
    // MOVEFILE_WRITE_THROUGH ensures the operation is flushed to disk.
    // SAFETY: src_wide and dst_wide are valid null-terminated UTF-16 strings.
    // MoveFileExW is called on the UI thread; no pointers are retained.
    let flags = MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH;
    let result =
        unsafe { MoveFileExW(PCWSTR(src_wide.as_ptr()), PCWSTR(dst_wide.as_ptr()), flags) };

    match result {
        Ok(()) => Ok(()),
        Err(e) => {
            // Cleanup is handled by the caller's TempFileGuard on drop.
            Err(FileError::Replace {
                path: dst.to_path_buf(),
                source: e.into(),
            })
        }
    }
}

#[cfg(not(windows))]
fn replace_file(src: &Path, dst: &Path) -> Result<(), FileError> {
    // On non-Windows, use rename which is atomic within the same filesystem.
    fs::rename(src, dst).map_err(|source| FileError::Replace {
        path: dst.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Encoding;
    use std::fs;
    use std::path::PathBuf;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir().join(format!(
                "justnotes_file_test_{}_{}",
                std::process::id(),
                id
            ));
            fs::create_dir_all(&path).expect("create temp test directory");
            Self(path)
        }

        fn path(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    /// Test implementation that injects failures at specific operations.
    struct TestAtomicWriter {
        file: fs::File,
        temp_path: PathBuf,
        fail_write: bool,
        fail_flush: bool,
        fail_sync: bool,
        fail_replace: bool,
    }

    impl TestAtomicWriter {
        fn new(target: &Path) -> Result<Self, FileError> {
            let temp_path = make_temp_path(target)?;
            let file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp_path)
                .map_err(|source| FileError::Write {
                    path: target.to_path_buf(),
                    source,
                })?;
            Ok(Self {
                file,
                temp_path,
                fail_write: false,
                fail_flush: false,
                fail_sync: false,
                fail_replace: false,
            })
        }

        fn temp_path(&self) -> &Path {
            &self.temp_path
        }

        fn set_fail_write(&mut self, fail: bool) {
            self.fail_write = fail;
        }

        fn set_fail_flush(&mut self, fail: bool) {
            self.fail_flush = fail;
        }

        fn set_fail_sync(&mut self, fail: bool) {
            self.fail_sync = fail;
        }

        fn set_fail_replace(&mut self, fail: bool) {
            self.fail_replace = fail;
        }
    }

    impl AtomicWriter for TestAtomicWriter {
        fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
            if self.fail_write {
                return Err(io::Error::other("injected write failure"));
            }
            self.file.write_all(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            if self.fail_flush {
                return Err(io::Error::other("injected flush failure"));
            }
            self.file.flush()
        }

        fn sync_all(&mut self) -> io::Result<()> {
            if self.fail_sync {
                return Err(io::Error::other("injected sync failure"));
            }
            self.file.sync_all()
        }

        fn finish(self) -> fs::File {
            self.file
        }
    }

    // --- Basic tests using production code path ---

    #[test]
    fn write_new_file_creates_target() {
        let dir = TempDir::new();
        let path = dir.path("new.txt");
        write_text_file(&path, "hello", Encoding::Utf8).expect("write new file");
        assert!(path.exists());
        let content = fs::read_to_string(&path).expect("read back");
        assert_eq!(content, "hello");
        // No leftover temp files
        let entries: Vec<_> = fs::read_dir(&dir.0).expect("read dir").collect();
        let temp_files: Vec<_> = entries
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(
            temp_files.is_empty(),
            "no temp files should remain after successful write"
        );
    }

    #[test]
    fn write_existing_file_replaces_content() {
        let dir = TempDir::new();
        let path = dir.path("existing.txt");
        fs::write(&path, "old content").expect("create existing file");
        write_text_file(&path, "new content", Encoding::Utf8).expect("replace file");
        let content = fs::read_to_string(&path).expect("read back");
        assert_eq!(content, "new content");
        let entries: Vec<_> = fs::read_dir(&dir.0).expect("read dir").collect();
        let temp_files: Vec<_> = entries
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(
            temp_files.is_empty(),
            "no temp files should remain after successful replace"
        );
    }

    #[test]
    fn write_utf8_bom_round_trip() {
        let dir = TempDir::new();
        let path = dir.path("bom.txt");
        write_text_file(&path, "contenido", Encoding::Utf8Bom).expect("write BOM file");
        let bytes = fs::read(&path).expect("read raw bytes");
        assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
        assert_eq!(&bytes[3..], "contenido".as_bytes());
        let entries: Vec<_> = fs::read_dir(&dir.0).expect("read dir").collect();
        let temp_files: Vec<_> = entries
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(
            temp_files.is_empty(),
            "no temp files should remain after successful BOM write"
        );
    }

    // --- Error injection tests using the SAME unified implementation ---

    /// Helper to run write_atomic_impl with injected failures.
    fn write_atomic_with_injection(
        target: &Path,
        bytes: &[u8],
        fail_write: bool,
        fail_flush: bool,
        fail_sync: bool,
        fail_replace: bool,
    ) -> Result<(), FileError> {
        let mut writer = TestAtomicWriter::new(target)?;
        let temp_guard = TempFileGuard::new(writer.temp_path().to_path_buf());
        let fail_replace_flag = fail_replace;

        writer.set_fail_write(fail_write);
        writer.set_fail_flush(fail_flush);
        writer.set_fail_sync(fail_sync);
        writer.set_fail_replace(fail_replace);

        write_atomic_impl(target, bytes, writer, temp_guard, move |src, dst| {
            if fail_replace_flag {
                Err(FileError::Replace {
                    path: dst.to_path_buf(),
                    source: io::Error::other("injected replace failure"),
                })
            } else {
                replace_file(src, dst)
            }
        })
    }

    #[test]
    fn temp_file_cleaned_up_on_write_failure() {
        let dir = TempDir::new();
        let path = dir.path("fail_write.txt");

        let err = write_atomic_with_injection(&path, b"data", true, false, false, false)
            .expect_err("should fail");

        assert!(matches!(err, FileError::Write { .. }));

        // Original should not exist (new file)
        assert!(!path.exists(), "target should not exist on write failure");

        // Temp file should have been cleaned up
        let entries: Vec<_> = fs::read_dir(&dir.0).expect("read dir").collect();
        let temp_files: Vec<_> = entries
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(
            temp_files.is_empty(),
            "temp file should be cleaned up on write failure"
        );
    }

    #[test]
    fn temp_file_cleaned_up_on_flush_failure() {
        let dir = TempDir::new();
        let path = dir.path("fail_flush.txt");

        let err = write_atomic_with_injection(&path, b"data", false, true, false, false)
            .expect_err("should fail");

        assert!(matches!(err, FileError::Sync { .. }));

        assert!(!path.exists(), "target should not exist on flush failure");

        let entries: Vec<_> = fs::read_dir(&dir.0).expect("read dir").collect();
        let temp_files: Vec<_> = entries
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(
            temp_files.is_empty(),
            "temp file should be cleaned up on flush failure"
        );
    }

    #[test]
    fn temp_file_cleaned_up_on_sync_failure() {
        let dir = TempDir::new();
        let path = dir.path("fail_sync.txt");

        let err = write_atomic_with_injection(&path, b"data", false, false, true, false)
            .expect_err("should fail");

        assert!(matches!(err, FileError::Sync { .. }));

        assert!(!path.exists(), "target should not exist on sync failure");

        let entries: Vec<_> = fs::read_dir(&dir.0).expect("read dir").collect();
        let temp_files: Vec<_> = entries
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(
            temp_files.is_empty(),
            "temp file should be cleaned up on sync failure"
        );
    }

    #[test]
    fn temp_file_cleaned_up_on_replace_failure() {
        let dir = TempDir::new();
        let path = dir.path("fail_replace.txt");
        fs::write(&path, "original content").expect("create original file");

        let err = write_atomic_with_injection(&path, b"new content", false, false, false, true)
            .expect_err("should fail");

        assert!(matches!(err, FileError::Replace { .. }));

        // Original file should still exist
        assert!(
            path.exists(),
            "original file should still exist on replace failure"
        );

        // Temp file should have been cleaned up
        let entries: Vec<_> = fs::read_dir(&dir.0).expect("read dir").collect();
        let temp_files: Vec<_> = entries
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(
            temp_files.is_empty(),
            "temp file should be cleaned up on replace failure"
        );

        // Original content preserved
        let content = fs::read_to_string(&path).expect("read original");
        assert_eq!(content, "original content");
    }

    #[test]
    fn original_content_preserved_on_write_failure() {
        let dir = TempDir::new();
        let path = dir.path("preserve.txt");
        fs::write(&path, "original content").expect("create original file");

        let _ = write_atomic_with_injection(&path, b"new content", true, false, false, false);

        assert!(path.exists(), "original file should still exist");
        let content = fs::read_to_string(&path).expect("read original");
        assert_eq!(content, "original content");
    }

    #[test]
    fn original_content_preserved_on_flush_failure() {
        let dir = TempDir::new();
        let path = dir.path("preserve_flush.txt");
        fs::write(&path, "original content").expect("create original file");

        let _ = write_atomic_with_injection(&path, b"new content", false, true, false, false);

        assert!(path.exists(), "original file should still exist");
        let content = fs::read_to_string(&path).expect("read original");
        assert_eq!(content, "original content");
    }

    #[test]
    fn original_content_preserved_on_sync_failure() {
        let dir = TempDir::new();
        let path = dir.path("preserve_sync.txt");
        fs::write(&path, "original content").expect("create original file");

        let _ = write_atomic_with_injection(&path, b"new content", false, false, true, false);

        assert!(path.exists(), "original file should still exist");
        let content = fs::read_to_string(&path).expect("read original");
        assert_eq!(content, "original content");
    }

    #[test]
    fn original_content_preserved_on_replace_failure() {
        let dir = TempDir::new();
        let path = dir.path("preserve_replace.txt");
        fs::write(&path, "original content").expect("create original file");

        let _ = write_atomic_with_injection(&path, b"new content", false, false, false, true);

        assert!(path.exists(), "original file should still exist");
        let content = fs::read_to_string(&path).expect("read original");
        assert_eq!(content, "original content");
    }
}
