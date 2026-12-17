use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use justnotes::document::Encoding;
use justnotes::file::{read_text_file, write_text_file, FileError};

static NEXT_ID: AtomicU32 = AtomicU32::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("justnotes_file_test_{}_{}", std::process::id(), id));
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

#[test]
fn read_and_write_utf8_round_trip() {
    let dir = TempDir::new();
    let path = dir.path("round-trip.txt");
    let content = "First line\r\nNotas: ñandú 😀\nLast line";

    write_text_file(&path, content, Encoding::Utf8).expect("write UTF-8 file");
    let loaded = read_text_file(&path).expect("read UTF-8 file");

    assert_eq!(loaded.content, content);
    assert_eq!(loaded.encoding, Encoding::Utf8);
}

#[test]
fn read_empty_file_returns_empty_content() {
    let dir = TempDir::new();
    let path = dir.path("empty.txt");
    fs::write(&path, b"").expect("create empty file");

    let loaded = read_text_file(&path).expect("read empty file");

    assert_eq!(loaded.content, "");
    assert_eq!(loaded.encoding, Encoding::Utf8);
}

#[test]
fn read_utf8_bom_strips_bom_and_records_encoding() {
    let dir = TempDir::new();
    let path = dir.path("bom.txt");
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice("hola 😀".as_bytes());
    fs::write(&path, bytes).expect("create BOM file");

    let loaded = read_text_file(&path).expect("read BOM file");

    assert_eq!(loaded.content, "hola 😀");
    assert_eq!(loaded.encoding, Encoding::Utf8Bom);
}

#[test]
fn write_utf8_bom_preserves_bom_on_save() {
    let dir = TempDir::new();
    let path = dir.path("bom-save.txt");

    write_text_file(&path, "contenido", Encoding::Utf8Bom).expect("write BOM file");

    let bytes = fs::read(&path).expect("read raw bytes");
    assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
    assert_eq!(&bytes[3..], "contenido".as_bytes());
}

#[test]
fn rejects_invalid_utf8_without_lossy_conversion() {
    let dir = TempDir::new();
    let path = dir.path("invalid.txt");
    fs::write(&path, [b'f', 0xC3, 0x28, b'f']).expect("create invalid UTF-8 file");

    let error = read_text_file(&path).expect_err("invalid UTF-8 must be rejected");

    assert!(matches!(error, FileError::InvalidUtf8 { .. }));
}

#[test]
fn rejects_utf16_bom_as_unsupported_encoding() {
    let dir = TempDir::new();
    let le = dir.path("utf16le.txt");
    let be = dir.path("utf16be.txt");
    fs::write(&le, [0xFF, 0xFE, b'A', 0x00]).expect("create UTF-16 LE file");
    fs::write(&be, [0xFE, 0xFF, 0x00, b'A']).expect("create UTF-16 BE file");

    let le_error = read_text_file(&le).expect_err("UTF-16 LE must be rejected");
    let be_error = read_text_file(&be).expect_err("UTF-16 BE must be rejected");

    match le_error {
        FileError::UnsupportedEncoding { encoding, .. } => assert_eq!(encoding, "UTF-16 LE"),
        other => panic!("unexpected error: {other:?}"),
    }
    match be_error {
        FileError::UnsupportedEncoding { encoding, .. } => assert_eq!(encoding, "UTF-16 BE"),
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn missing_file_returns_read_error() {
    let dir = TempDir::new();
    let path = dir.path("missing.txt");

    let error = read_text_file(&path).expect_err("missing file must fail");

    match error {
        FileError::Read { source, .. } => assert_eq!(source.kind(), std::io::ErrorKind::NotFound),
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn write_to_directory_returns_write_error() {
    let dir = TempDir::new();
    let target = dir.path("folder");
    fs::create_dir(&target).expect("create target directory");

    let error = write_text_file(&target, "data", Encoding::Utf8).expect_err("write must fail");

    assert!(matches!(
        error,
        FileError::Write { .. } | FileError::Replace { .. } | FileError::Sync { .. }
    ));
}

#[test]
fn write_rejects_unsupported_encoding() {
    let dir = TempDir::new();
    let path = dir.path("unsupported.txt");

    let error =
        write_text_file(&path, "data", Encoding::Utf16Le).expect_err("UTF-16 LE not supported");

    assert!(matches!(error, FileError::UnsupportedEncoding { .. }));
    assert!(!Path::new(&path).exists());
}
