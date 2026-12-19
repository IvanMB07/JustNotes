use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use justnotes::document::Encoding;
use justnotes::encoding::DecodeError;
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

    assert!(matches!(
        error,
        FileError::Decode {
            reason: DecodeError::InvalidUtf8,
            ..
        }
    ));
}

#[test]
fn reads_utf16_files_with_bom_and_records_encoding() {
    let dir = TempDir::new();
    let le = dir.path("utf16le.txt");
    let be = dir.path("utf16be.txt");
    // "A😀" in each byte order, with BOM.
    fs::write(&le, [0xFF, 0xFE, 0x41, 0x00, 0x3D, 0xD8, 0x00, 0xDE]).expect("create LE file");
    fs::write(&be, [0xFE, 0xFF, 0x00, 0x41, 0xD8, 0x3D, 0xDE, 0x00]).expect("create BE file");

    let le_loaded = read_text_file(&le).expect("read UTF-16 LE");
    let be_loaded = read_text_file(&be).expect("read UTF-16 BE");

    assert_eq!(le_loaded.content, "A😀");
    assert_eq!(le_loaded.encoding, Encoding::Utf16Le);
    assert_eq!(be_loaded.content, "A😀");
    assert_eq!(be_loaded.encoding, Encoding::Utf16Be);
}

#[test]
fn rejects_truncated_utf16_with_explicit_reason() {
    let dir = TempDir::new();
    let path = dir.path("truncated.txt");
    fs::write(&path, [0xFF, 0xFE, 0x41, 0x00, 0x42]).expect("create truncated file");

    let error = read_text_file(&path).expect_err("truncated UTF-16 must be rejected");

    assert!(matches!(
        error,
        FileError::Decode {
            reason: DecodeError::TruncatedUtf16,
            ..
        }
    ));
}

#[test]
fn rejects_nul_text_without_bom_with_explicit_reason() {
    let dir = TempDir::new();
    let path = dir.path("utf16-no-bom.txt");
    // UTF-16 LE "A" without BOM.
    fs::write(&path, [0x41, 0x00]).expect("create file without BOM");

    let error = read_text_file(&path).expect_err("NUL text must be rejected");

    assert!(matches!(
        error,
        FileError::Decode {
            reason: DecodeError::ContainsNul,
            ..
        }
    ));
}

#[test]
fn write_utf16_files_with_bom_round_trip_non_bmp_text() {
    let dir = TempDir::new();
    let le = dir.path("out-le.txt");
    let be = dir.path("out-be.txt");

    write_text_file(&le, "A😀", Encoding::Utf16Le).expect("write UTF-16 LE");
    write_text_file(&be, "A😀", Encoding::Utf16Be).expect("write UTF-16 BE");

    assert_eq!(
        fs::read(&le).expect("raw LE bytes"),
        vec![0xFF, 0xFE, 0x41, 0x00, 0x3D, 0xD8, 0x00, 0xDE]
    );
    assert_eq!(
        fs::read(&be).expect("raw BE bytes"),
        vec![0xFE, 0xFF, 0x00, 0x41, 0xD8, 0x3D, 0xDE, 0x00]
    );
    let le_loaded = read_text_file(&le).expect("read back LE");
    let be_loaded = read_text_file(&be).expect("read back BE");
    assert_eq!(
        (le_loaded.content.as_str(), le_loaded.encoding),
        ("A😀", Encoding::Utf16Le)
    );
    assert_eq!(
        (be_loaded.content.as_str(), be_loaded.encoding),
        ("A😀", Encoding::Utf16Be)
    );
}

#[test]
fn every_encoding_and_line_ending_style_round_trips_through_files() {
    let dir = TempDir::new();
    let samples = [
        ("crlf", "uno\r\ndos\r\n😀"),
        ("lf", "uno\ndos\n😀"),
        ("cr", "uno\rdos\r😀"),
    ];
    let encodings = [
        Encoding::Utf8,
        Encoding::Utf8Bom,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
    ];
    for encoding in encodings {
        for (name, text) in samples {
            let path = dir.path(&format!("{encoding:?}-{name}.txt"));
            write_text_file(&path, text, encoding).expect("write sample");
            let loaded = read_text_file(&path).expect("read sample");
            assert_eq!(loaded.content, text, "{encoding:?} {name}");
            assert_eq!(loaded.encoding, encoding, "{encoding:?} {name}");
        }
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
fn write_does_not_leave_a_file_when_content_cannot_be_written() {
    let dir = TempDir::new();
    let path = dir.path("folder-target");
    fs::create_dir(&path).expect("create directory at target");

    let error = write_text_file(&path, "data", Encoding::Utf16Le).expect_err("directory target");

    assert!(matches!(
        error,
        FileError::Write { .. } | FileError::Replace { .. } | FileError::Sync { .. }
    ));
    assert!(path.is_dir(), "directory target must not be replaced");
}
