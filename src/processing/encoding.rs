use std::fs;
use std::path::Path;

use crate::error::{Result, io_err, msg, utf8_err};
use crate::i18n::locale;
use crate::util::format_message;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DetectedEncoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Utf32Le,
    Utf32Be,
}

pub(crate) fn detect_encoding(bytes: &[u8]) -> DetectedEncoding {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return DetectedEncoding::Utf8Bom;
    }
    if bytes.starts_with(&[0xFF, 0xFE, 0x00, 0x00]) {
        return DetectedEncoding::Utf32Le;
    }
    if bytes.starts_with(&[0x00, 0x00, 0xFE, 0xFF]) {
        return DetectedEncoding::Utf32Be;
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return DetectedEncoding::Utf16Le;
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return DetectedEncoding::Utf16Be;
    }
    DetectedEncoding::Utf8
}

pub(crate) fn read_utf8_text(path: &Path) -> Result<String> {
    let bytes = fs::read(path).map_err(|source| {
        io_err(
            format_message(
                &locale().errors.unable_to_read_file,
                &[path.display().to_string()],
            ),
            source,
        )
    })?;

    match detect_encoding(&bytes) {
        DetectedEncoding::Utf8 | DetectedEncoding::Utf8Bom => {
            String::from_utf8(bytes).map_err(|source| {
                utf8_err(
                    format_message(&locale().errors.invalid_utf8, &[path.display().to_string()]),
                    source,
                )
            })
        }
        DetectedEncoding::Utf16Le => Err(msg(format_message(
            &locale().errors.unsupported_encoding,
            &[path.display().to_string(), "UTF-16 LE".to_string()],
        ))),
        DetectedEncoding::Utf16Be => Err(msg(format_message(
            &locale().errors.unsupported_encoding,
            &[path.display().to_string(), "UTF-16 BE".to_string()],
        ))),
        DetectedEncoding::Utf32Le => Err(msg(format_message(
            &locale().errors.unsupported_encoding,
            &[path.display().to_string(), "UTF-32 LE".to_string()],
        ))),
        DetectedEncoding::Utf32Be => Err(msg(format_message(
            &locale().errors.unsupported_encoding,
            &[path.display().to_string(), "UTF-32 BE".to_string()],
        ))),
    }
}
