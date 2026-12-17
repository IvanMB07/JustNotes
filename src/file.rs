//! UTF-8 text file reading and writing.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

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
                write!(f, "Could not save \"{}\": {source}", path.display())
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

/// Write text using the supported UTF-8 encoding.
pub fn write_text_file(path: &Path, content: &str, encoding: Encoding) -> Result<(), FileError> {
    match encoding {
        Encoding::Utf8 => fs::write(path, content.as_bytes()).map_err(|source| FileError::Write {
            path: path.to_path_buf(),
            source,
        }),
        Encoding::Utf8Bom => {
            let mut bytes = Vec::with_capacity(UTF8_BOM.len() + content.len());
            bytes.extend_from_slice(&UTF8_BOM);
            bytes.extend_from_slice(content.as_bytes());
            fs::write(path, bytes).map_err(|source| FileError::Write {
                path: path.to_path_buf(),
                source,
            })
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
