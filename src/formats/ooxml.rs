use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use quick_xml::escape::{escape, unescape};
use quick_xml::events::{BytesText, Event};
use quick_xml::{Reader, Writer};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::app::FileStats;
use crate::backup::backup_path_for;
use crate::error::{Result, io_err, msg};
use crate::i18n::locale;
use crate::rules::ReplacementEngine;
use crate::util::format_message;

use super::FormatProcessor;

const OOXML_EXTENSIONS: &[&str] = &["docx", "xlsx", "pptx"];
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(crate) struct OoxmlProcessor;

pub(crate) static OOXML: OoxmlProcessor = OoxmlProcessor;

#[derive(Clone, Copy)]
enum OoxmlKind {
    Word,
    Spreadsheet,
    Presentation,
}

impl FormatProcessor for OoxmlProcessor {
    fn matches(&self, path: &Path) -> bool {
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                OOXML_EXTENSIONS
                    .iter()
                    .any(|supported| ext.eq_ignore_ascii_case(supported))
            })
    }

    fn process(
        &self,
        path: &Path,
        engine: &ReplacementEngine,
        dry_run: bool,
    ) -> Result<Option<FileStats>> {
        process_ooxml_file(path, engine, dry_run)
    }
}

fn process_ooxml_file(
    path: &Path,
    engine: &ReplacementEngine,
    dry_run: bool,
) -> Result<Option<FileStats>> {
    let kind = kind_for_path(path)?;
    let original = fs::read(path).map_err(|source| {
        io_err(
            format_message(
                &locale().errors.unable_to_read_file,
                &[path.display().to_string()],
            ),
            source,
        )
    })?;
    let (updated, total_replacements, details) = transform_package(&original, kind, engine, path)?;

    if total_replacements == 0 {
        return Ok(None);
    }

    if !dry_run {
        let temp_path = temporary_path(path);
        let write_result = (|| -> Result<()> {
            fs::write(&temp_path, &updated).map_err(|source| {
                io_err(
                    format_message(
                        &locale().errors.unable_to_write_file,
                        &[temp_path.display().to_string()],
                    ),
                    source,
                )
            })?;
            validate_package(&updated, kind, path)?;

            let backup_path = backup_path_for(path);
            fs::copy(path, &backup_path).map_err(|source| {
                io_err(
                    format_message(
                        &locale().errors.backup_copy,
                        &[
                            path.display().to_string(),
                            backup_path.display().to_string(),
                        ],
                    ),
                    source,
                )
            })?;
            fs::copy(&temp_path, path).map_err(|source| {
                io_err(
                    format_message(
                        &locale().errors.unable_to_write_file,
                        &[path.display().to_string()],
                    ),
                    source,
                )
            })?;
            Ok(())
        })();
        let _ = fs::remove_file(&temp_path);
        write_result?;
    }

    Ok(Some(FileStats {
        total_replacements,
        per_rule_replacements: details,
    }))
}

fn kind_for_path(path: &Path) -> Result<OoxmlKind> {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("docx") => Ok(OoxmlKind::Word),
        Some("xlsx") => Ok(OoxmlKind::Spreadsheet),
        Some("pptx") => Ok(OoxmlKind::Presentation),
        _ => Err(msg(format!(
            "Unsupported OOXML extension: {}",
            path.display()
        ))),
    }
}

fn transform_package(
    original: &[u8],
    kind: OoxmlKind,
    engine: &ReplacementEngine,
    path: &Path,
) -> Result<(Vec<u8>, usize, Vec<(String, String, usize)>)> {
    let mut archive = ZipArchive::new(Cursor::new(original)).map_err(|error| {
        msg(format!(
            "Invalid OOXML ZIP package {}: {error}",
            path.display()
        ))
    })?;
    let mut output = Cursor::new(Vec::new());
    let mut writer = ZipWriter::new(&mut output);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut total = 0usize;
    let mut details = Vec::new();

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| {
            msg(format!(
                "Unable to read OOXML entry {}: {error}",
                path.display()
            ))
        })?;
        let name = entry.name().to_string();
        if entry.is_dir() {
            writer
                .add_directory(name, options)
                .map_err(|error| msg(format!("Unable to write OOXML directory: {error}")))?;
            continue;
        }

        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|error| {
            msg(format!(
                "Unable to read OOXML entry {}: {error}",
                path.display()
            ))
        })?;
        if is_visible_text_part(&name, kind) {
            let (updated, count, part_details) = transform_xml_part(&bytes, kind, engine, &name)?;
            bytes = updated;
            total += count;
            merge_details(&mut details, part_details);
        }

        writer
            .start_file(name, options)
            .map_err(|error| msg(format!("Unable to write OOXML entry: {error}")))?;
        writer
            .write_all(&bytes)
            .map_err(|error| msg(format!("Unable to write OOXML entry: {error}")))?;
    }

    writer
        .finish()
        .map_err(|error| msg(format!("Unable to finish OOXML package: {error}")))?;
    Ok((output.into_inner(), total, details))
}

fn validate_package(bytes: &[u8], kind: OoxmlKind, path: &Path) -> Result<()> {
    let _ = kind;
    ZipArchive::new(Cursor::new(bytes)).map_err(|error| {
        msg(format!(
            "Invalid rewritten OOXML ZIP package {}: {error}",
            path.display()
        ))
    })?;
    Ok(())
}

fn is_visible_text_part(name: &str, kind: OoxmlKind) -> bool {
    let lower = name.to_ascii_lowercase();
    if !lower.ends_with(".xml") {
        return false;
    }

    match kind {
        OoxmlKind::Word => {
            lower == "word/document.xml"
                || lower.starts_with("word/header")
                || lower.starts_with("word/footer")
                || lower == "word/footnotes.xml"
                || lower == "word/endnotes.xml"
                || lower == "word/comments.xml"
        }
        OoxmlKind::Spreadsheet => {
            lower == "xl/sharedstrings.xml"
                || (lower.starts_with("xl/worksheets/sheet") && lower.ends_with(".xml"))
        }
        OoxmlKind::Presentation => {
            lower.starts_with("ppt/slides/slide")
                || lower.starts_with("ppt/slidelayouts/slidelayout")
                || lower.starts_with("ppt/slidemasters/slidemaster")
        }
    }
}

fn transform_xml_part(
    bytes: &[u8],
    kind: OoxmlKind,
    engine: &ReplacementEngine,
    part_name: &str,
) -> Result<(Vec<u8>, usize, Vec<(String, String, usize)>)> {
    let mut reader = Reader::from_reader(bytes);
    let mut writer = Writer::new(Vec::with_capacity(bytes.len()));
    let mut buffer = Vec::new();
    let mut text_depth = 0usize;
    let mut total = 0usize;
    let mut details = Vec::new();

    loop {
        match reader.read_event_into(&mut buffer) {
            Ok(Event::Start(event)) => {
                if is_text_element(event.name().as_ref(), kind) {
                    text_depth += 1;
                }
                writer.write_event(Event::Start(event)).map_err(|error| {
                    msg(format!("Unable to write XML part {part_name}: {error}"))
                })?;
            }
            Ok(Event::End(event)) => {
                writer.write_event(Event::End(event)).map_err(|error| {
                    msg(format!("Unable to write XML part {part_name}: {error}"))
                })?;
                if text_depth > 0 {
                    text_depth -= 1;
                }
            }
            Ok(Event::Empty(event)) => {
                writer.write_event(Event::Empty(event)).map_err(|error| {
                    msg(format!("Unable to write XML part {part_name}: {error}"))
                })?;
            }
            Ok(Event::Text(event)) if text_depth > 0 => {
                let decoded_text = event.decode().map_err(|error| {
                    msg(format!("Unable to decode XML part {part_name}: {error}"))
                })?;
                let original_text = unescape(&decoded_text).map_err(|error| {
                    msg(format!("Unable to decode XML part {part_name}: {error}"))
                })?;
                let (updated, count, part_details) = engine.apply_with_details(&original_text);
                if count > 0 {
                    writer
                        .write_event(Event::Text(BytesText::from_escaped(escape(&updated))))
                        .map_err(|error| {
                            msg(format!("Unable to write XML part {part_name}: {error}"))
                        })?;
                    total += count;
                    merge_details(&mut details, part_details);
                } else {
                    writer.write_event(Event::Text(event)).map_err(|error| {
                        msg(format!("Unable to write XML part {part_name}: {error}"))
                    })?;
                }
            }
            Ok(Event::Eof) => break,
            Ok(event) => writer
                .write_event(event)
                .map_err(|error| msg(format!("Unable to write XML part {part_name}: {error}")))?,
            Err(error) => {
                return Err(msg(format!(
                    "Unable to parse XML part {part_name}: {error}"
                )));
            }
        }
        buffer.clear();
    }

    Ok((writer.into_inner(), total, details))
}

fn is_text_element(name: &[u8], _kind: OoxmlKind) -> bool {
    name.rsplit(|byte| *byte == b':').next() == Some(b"t")
}

fn merge_details(all: &mut Vec<(String, String, usize)>, details: Vec<(String, String, usize)>) {
    for (from, to, count) in details {
        if let Some(existing) = all
            .iter_mut()
            .find(|(old_from, old_to, _)| old_from == &from && old_to == &to)
        {
            existing.2 += count;
        } else {
            all.push((from, to, count));
        }
    }
}

fn temporary_path(path: &Path) -> PathBuf {
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("document");
    path.with_file_name(format!(".{file_name}.repx-{counter}.tmp"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::ReplaceRule;
    use std::io::Cursor;

    fn rules() -> Vec<ReplaceRule> {
        vec![ReplaceRule {
            from: "old".into(),
            to: "new & value".into(),
        }]
    }

    fn engine() -> ReplacementEngine {
        ReplacementEngine::new(&rules()).unwrap()
    }

    fn package(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut output = Cursor::new(Vec::new());
        let mut writer = ZipWriter::new(&mut output);
        for (entry_name, content) in entries {
            writer
                .start_file(*entry_name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(content).unwrap();
        }
        writer.finish().unwrap();
        output.into_inner()
    }

    #[test]
    fn transforms_single_word_text_node_and_escapes_output() {
        let xml = br#"<w:document xmlns:w="urn"><w:p><w:r><w:t>old</w:t></w:r></w:p></w:document>"#;
        let (updated, count, _) = transform_package(
            &package(&[("word/document.xml", xml)]),
            OoxmlKind::Word,
            &engine(),
            Path::new("a.docx"),
        )
        .unwrap();
        let mut archive = ZipArchive::new(Cursor::new(updated)).unwrap();
        let mut document = String::new();
        archive
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut document)
            .unwrap();
        assert_eq!(count, 1);
        assert!(document.contains("new &amp; value"));
    }

    #[test]
    fn does_not_replace_across_text_nodes() {
        let xml = br#"<w:document xmlns:w="urn"><w:p><w:r><w:t>o</w:t></w:r><w:r><w:t>ld</w:t></w:r></w:p></w:document>"#;
        let (_, count, _) = transform_package(
            &package(&[("word/document.xml", xml)]),
            OoxmlKind::Word,
            &ReplacementEngine::new(&[ReplaceRule {
                from: "old".into(),
                to: "new".into(),
            }])
            .unwrap(),
            Path::new("a.docx"),
        )
        .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn preserves_unprocessed_package_entries() {
        let xml = br#"<w:document xmlns:w="urn"><w:t>old</w:t></w:document>"#;
        let original = package(&[
            ("word/document.xml", xml),
            ("word/media/image.bin", b"binary"),
        ]);
        let (updated, count, _) =
            transform_package(&original, OoxmlKind::Word, &engine(), Path::new("a.docx")).unwrap();
        let mut archive = ZipArchive::new(Cursor::new(updated)).unwrap();
        let mut binary = Vec::new();
        archive
            .by_name("word/media/image.bin")
            .unwrap()
            .read_to_end(&mut binary)
            .unwrap();
        assert_eq!(count, 1);
        assert_eq!(binary, b"binary");
    }

    #[test]
    fn rejects_invalid_zip_package() {
        let error = transform_package(
            b"not a zip",
            OoxmlKind::Word,
            &engine(),
            Path::new("a.docx"),
        )
        .unwrap_err();
        assert!(error.to_string().contains("Invalid OOXML ZIP package"));
    }

    #[test]
    fn dry_run_does_not_write_or_create_backup() {
        let path = unique_test_path("dry-run.docx");
        let original = package(&[(
            "word/document.xml",
            br#"<w:document xmlns:w="urn"><w:t>old</w:t></w:document>"#,
        )]);
        fs::write(&path, &original).unwrap();

        let result = process_ooxml_file(&path, &engine(), true).unwrap();

        assert_eq!(result.unwrap().total_replacements, 1);
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(!backup_path_for(&path).exists());
        cleanup_test_files(&path);
    }

    #[test]
    fn normal_run_creates_backup_and_writes_valid_package() {
        let path = unique_test_path("normal.docx");
        let original = package(&[(
            "word/document.xml",
            br#"<w:document xmlns:w="urn"><w:t>old</w:t></w:document>"#,
        )]);
        fs::write(&path, &original).unwrap();

        let result = process_ooxml_file(&path, &engine(), false).unwrap();

        assert_eq!(result.unwrap().total_replacements, 1);
        assert_eq!(fs::read(backup_path_for(&path)).unwrap(), original);
        let written = fs::read(&path).unwrap();
        let mut archive = ZipArchive::new(Cursor::new(written)).unwrap();
        let mut document = String::new();
        archive
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut document)
            .unwrap();
        assert!(document.contains("new &amp; value"));
        cleanup_test_files(&path);
    }

    fn unique_test_path(file_name: &str) -> PathBuf {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("repx-ooxml-{id}-{file_name}"))
    }

    fn cleanup_test_files(path: &Path) {
        let _ = fs::remove_file(path);
        let _ = fs::remove_file(backup_path_for(path));
    }

    #[test]
    fn recognizes_only_supported_ooxml_extensions() {
        let processor = OoxmlProcessor;
        assert!(processor.matches(Path::new("a.DOCX")));
        assert!(processor.matches(Path::new("a.xlsx")));
        assert!(processor.matches(Path::new("a.pptx")));
        assert!(!processor.matches(Path::new("a.docm")));
        assert!(!processor.matches(Path::new("a.pdf")));
    }
}
