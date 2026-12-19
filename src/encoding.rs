//! Pure text encoding rules: detection, decoding and encoding of supported text files.
//!
//! No Win32 types here. Policy: docs/decisions/ADR-0008-text-encodings.md.

use crate::document::Encoding;

const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
const UTF16_LE_BOM: [u8; 2] = [0xFF, 0xFE];
const UTF16_BE_BOM: [u8; 2] = [0xFE, 0xFF];

/// Reasons a byte sequence is rejected instead of being opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// Bytes without a BOM are not valid UTF-8.
    InvalidUtf8,
    /// The text contains U+0000, which EDIT cannot hold. Also used for UTF-16 without BOM
    /// (NUL bytes make it look like UTF-16).
    ContainsNul,
    /// UTF-16 data has an odd number of bytes.
    TruncatedUtf16,
    /// UTF-16 data has a high surrogate without a low one, or a low surrogate alone.
    UnpairedSurrogate,
}

/// Decoded content and the encoding detected from the byte-order mark.
#[derive(Debug, PartialEq, Eq)]
pub struct Decoded {
    pub content: String,
    pub encoding: Encoding,
}

/// Detect the encoding from the BOM and decode the bytes.
pub fn decode(bytes: &[u8]) -> Result<Decoded, DecodeError> {
    if let Some(rest) = bytes.strip_prefix(&UTF8_BOM) {
        return Ok(Decoded {
            content: decode_utf8(rest)?,
            encoding: Encoding::Utf8Bom,
        });
    }
    if let Some(rest) = bytes.strip_prefix(&UTF16_LE_BOM) {
        return Ok(Decoded {
            content: decode_utf16(rest, u16::from_le_bytes)?,
            encoding: Encoding::Utf16Le,
        });
    }
    if let Some(rest) = bytes.strip_prefix(&UTF16_BE_BOM) {
        return Ok(Decoded {
            content: decode_utf16(rest, u16::from_be_bytes)?,
            encoding: Encoding::Utf16Be,
        });
    }
    Ok(Decoded {
        content: decode_utf8(bytes)?,
        encoding: Encoding::Utf8,
    })
}

fn decode_utf8(data: &[u8]) -> Result<String, DecodeError> {
    // NUL bytes are checked first: UTF-16 text without a BOM is mostly NUL bytes and should
    // report that cause rather than a generic UTF-8 error.
    if data.contains(&0) {
        return Err(DecodeError::ContainsNul);
    }
    std::str::from_utf8(data)
        .map(str::to_owned)
        .map_err(|_| DecodeError::InvalidUtf8)
}

fn decode_utf16(data: &[u8], to_unit: fn([u8; 2]) -> u16) -> Result<String, DecodeError> {
    if !data.len().is_multiple_of(2) {
        return Err(DecodeError::TruncatedUtf16);
    }
    let units: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| to_unit([pair[0], pair[1]]))
        .collect();
    if units.contains(&0) {
        return Err(DecodeError::ContainsNul);
    }
    char::decode_utf16(units)
        .map(|unit| unit.map_err(|_| DecodeError::UnpairedSurrogate))
        .collect()
}

/// Encode content in the given encoding, including the BOM for BOM-bearing encodings.
pub fn encode(content: &str, encoding: Encoding) -> Vec<u8> {
    match encoding {
        Encoding::Utf8 => content.as_bytes().to_vec(),
        Encoding::Utf8Bom => {
            let mut bytes = UTF8_BOM.to_vec();
            bytes.extend_from_slice(content.as_bytes());
            bytes
        }
        Encoding::Utf16Le => encode_utf16(content, &UTF16_LE_BOM, u16::to_le_bytes),
        Encoding::Utf16Be => encode_utf16(content, &UTF16_BE_BOM, u16::to_be_bytes),
    }
}

fn encode_utf16(content: &str, bom: &[u8; 2], to_bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(bom.len() + content.len() * 2);
    bytes.extend_from_slice(bom);
    for unit in content.encode_utf16() {
        bytes.extend_from_slice(&to_bytes(unit));
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf8(content: &str) -> Decoded {
        Decoded {
            content: content.to_string(),
            encoding: Encoding::Utf8,
        }
    }

    // --- Detection and decoding ---

    #[test]
    fn empty_bytes_decode_to_empty_utf8() {
        assert_eq!(decode(b""), Ok(utf8("")));
    }

    #[test]
    fn plain_utf8_without_bom_is_utf8() {
        assert_eq!(decode("hola ñandú".as_bytes()), Ok(utf8("hola ñandú")));
    }

    #[test]
    fn utf8_bom_is_stripped_and_recorded() {
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice("hola".as_bytes());
        assert_eq!(
            decode(&bytes),
            Ok(Decoded {
                content: "hola".to_string(),
                encoding: Encoding::Utf8Bom,
            })
        );
    }

    #[test]
    fn utf8_bom_only_decodes_to_empty_utf8_bom() {
        assert_eq!(
            decode(&[0xEF, 0xBB, 0xBF]),
            Ok(Decoded {
                content: String::new(),
                encoding: Encoding::Utf8Bom,
            })
        );
    }

    #[test]
    fn utf16le_bom_decodes_bmp_text() {
        // "AB" in UTF-16 LE with BOM.
        let bytes = [0xFF, 0xFE, 0x41, 0x00, 0x42, 0x00];
        assert_eq!(
            decode(&bytes),
            Ok(Decoded {
                content: "AB".to_string(),
                encoding: Encoding::Utf16Le,
            })
        );
    }

    #[test]
    fn utf16be_bom_decodes_bmp_text() {
        // "AB" in UTF-16 BE with BOM.
        let bytes = [0xFE, 0xFF, 0x00, 0x41, 0x00, 0x42];
        assert_eq!(
            decode(&bytes),
            Ok(Decoded {
                content: "AB".to_string(),
                encoding: Encoding::Utf16Be,
            })
        );
    }

    #[test]
    fn utf16le_non_bmp_emoji_decodes_from_surrogate_pair() {
        // "A😀" (U+1F600 = D83D DE00) in UTF-16 LE with BOM.
        let bytes = [0xFF, 0xFE, 0x41, 0x00, 0x3D, 0xD8, 0x00, 0xDE];
        assert_eq!(
            decode(&bytes),
            Ok(Decoded {
                content: "A😀".to_string(),
                encoding: Encoding::Utf16Le,
            })
        );
    }

    #[test]
    fn utf16be_non_bmp_emoji_decodes_from_surrogate_pair() {
        // "A😀" in UTF-16 BE with BOM.
        let bytes = [0xFE, 0xFF, 0x00, 0x41, 0xD8, 0x3D, 0xDE, 0x00];
        assert_eq!(
            decode(&bytes),
            Ok(Decoded {
                content: "A😀".to_string(),
                encoding: Encoding::Utf16Be,
            })
        );
    }

    #[test]
    fn utf16_bom_only_decodes_to_empty_text() {
        assert_eq!(
            decode(&[0xFF, 0xFE]),
            Ok(Decoded {
                content: String::new(),
                encoding: Encoding::Utf16Le,
            })
        );
    }

    #[test]
    fn utf8_with_emoji_and_crlf_round_trips_through_decode() {
        let text = "línea 1\r\nlínea 2 😀\nfin\rfin";
        assert_eq!(decode(text.as_bytes()), Ok(utf8(text)));
    }

    // --- Rejections ---

    #[test]
    fn invalid_utf8_without_bom_is_rejected() {
        assert_eq!(
            decode(&[b'f', 0xC3, 0x28, b'f']),
            Err(DecodeError::InvalidUtf8)
        );
    }

    #[test]
    fn utf16_without_bom_containing_nul_is_rejected() {
        // "A" as UTF-16 LE without BOM: 41 00 has a NUL byte.
        assert_eq!(decode(&[0x41, 0x00]), Err(DecodeError::ContainsNul));
    }

    #[test]
    fn nul_inside_utf8_is_rejected() {
        assert_eq!(decode(b"a\0b"), Err(DecodeError::ContainsNul));
    }

    #[test]
    fn nul_after_utf8_bom_is_rejected() {
        assert_eq!(
            decode(&[0xEF, 0xBB, 0xBF, b'a', 0x00]),
            Err(DecodeError::ContainsNul)
        );
    }

    #[test]
    fn utf16le_nul_code_unit_is_rejected() {
        assert_eq!(
            decode(&[0xFF, 0xFE, 0x41, 0x00, 0x00, 0x00]),
            Err(DecodeError::ContainsNul)
        );
    }

    #[test]
    fn utf16be_nul_code_unit_is_rejected() {
        assert_eq!(
            decode(&[0xFE, 0xFF, 0x00, 0x00]),
            Err(DecodeError::ContainsNul)
        );
    }

    #[test]
    fn utf16le_odd_byte_count_is_truncated() {
        assert_eq!(
            decode(&[0xFF, 0xFE, 0x41, 0x00, 0x42]),
            Err(DecodeError::TruncatedUtf16)
        );
    }

    #[test]
    fn utf16be_odd_byte_count_is_truncated() {
        assert_eq!(
            decode(&[0xFE, 0xFF, 0x00, 0x41, 0x00]),
            Err(DecodeError::TruncatedUtf16)
        );
    }

    #[test]
    fn utf16le_unpaired_high_surrogate_is_rejected() {
        // High surrogate D83D followed by 'A'.
        assert_eq!(
            decode(&[0xFF, 0xFE, 0x3D, 0xD8, 0x41, 0x00]),
            Err(DecodeError::UnpairedSurrogate)
        );
    }

    #[test]
    fn utf16le_unpaired_low_surrogate_is_rejected() {
        assert_eq!(
            decode(&[0xFF, 0xFE, 0x00, 0xDE]),
            Err(DecodeError::UnpairedSurrogate)
        );
    }

    #[test]
    fn utf16be_unpaired_high_surrogate_at_end_is_rejected() {
        assert_eq!(
            decode(&[0xFE, 0xFF, 0xD8, 0x3D]),
            Err(DecodeError::UnpairedSurrogate)
        );
    }

    // --- Encoding ---

    #[test]
    fn encode_utf8_writes_plain_bytes_without_bom() {
        assert_eq!(encode("hola", Encoding::Utf8), b"hola".to_vec());
    }

    #[test]
    fn encode_utf8_bom_prefixes_bom() {
        assert_eq!(
            encode("hola", Encoding::Utf8Bom),
            vec![0xEF, 0xBB, 0xBF, b'h', b'o', b'l', b'a']
        );
    }

    #[test]
    fn encode_utf16le_writes_bom_and_code_units_for_non_bmp() {
        assert_eq!(
            encode("A😀", Encoding::Utf16Le),
            vec![0xFF, 0xFE, 0x41, 0x00, 0x3D, 0xD8, 0x00, 0xDE]
        );
    }

    #[test]
    fn encode_utf16be_writes_bom_and_code_units_for_non_bmp() {
        assert_eq!(
            encode("A😀", Encoding::Utf16Be),
            vec![0xFE, 0xFF, 0x00, 0x41, 0xD8, 0x3D, 0xDE, 0x00]
        );
    }

    // --- Round trips ---

    #[test]
    fn every_encoding_round_trips_mixed_text() {
        let samples = [
            "",
            "ASCII only",
            "ñandú 😀 中文",
            "CRLF\r\nLF\nCR\rend",
            "emojis 😀😀 and 𝄞 (musical symbol)",
        ];
        for encoding in [
            Encoding::Utf8,
            Encoding::Utf8Bom,
            Encoding::Utf16Le,
            Encoding::Utf16Be,
        ] {
            for text in samples {
                let bytes = encode(text, encoding);
                let decoded = decode(&bytes)
                    .unwrap_or_else(|e| panic!("{encoding:?} {text:?} failed: {e:?}"));
                assert_eq!(decoded.content, text, "content for {encoding:?}");
                // Empty UTF-8 without BOM has no bytes to detect; it decodes as Utf8.
                if !(text.is_empty() && encoding == Encoding::Utf8) {
                    assert_eq!(decoded.encoding, encoding, "encoding for {text:?}");
                }
            }
        }
    }

    #[test]
    fn non_bmp_text_is_one_scalar_value_in_content() {
        let decoded = decode(&encode("😀", Encoding::Utf16Le)).expect("decode emoji");
        assert_eq!(decoded.content.chars().count(), 1);
        assert_eq!(decoded.content.len(), 4);
    }

    #[test]
    fn utf16_without_bom_ascii_only_is_read_as_utf8_documented_limitation() {
        // Without BOM and without NUL, bytes are read as UTF-8 (ADR-0008).
        assert_eq!(decode(b"abc"), Ok(utf8("abc")));
    }
}
