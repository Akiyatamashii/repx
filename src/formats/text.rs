use std::fs;
use std::path::Path;

use crate::app::FileStats;
use crate::backup::backup_path_for;
use crate::encoding::read_utf8_text;
use crate::error::{Result, io_err};
use crate::i18n::locale;
use crate::rules::ReplacementEngine;
use crate::util::format_message;

use super::FormatProcessor;

const TEXT_EXTENSIONS: &[&str] = &[
    "csv",
    "tsv",
    "txt",
    "md",
    "json",
    "xml",
    "yaml",
    "yml",
    "toml",
    "ini",
    "html",
    "css",
    "js",
    "ts",
    "sql",
    "log",
    "jsx",
    "tsx",
    "vue",
    "svelte",
    "scss",
    "less",
    "properties",
    "env",
    "sh",
    "bat",
    "ps1",
];

pub(crate) struct TextProcessor;

pub(crate) static TEXT: TextProcessor = TextProcessor;

impl FormatProcessor for TextProcessor {
    fn matches(&self, path: &Path) -> bool {
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                TEXT_EXTENSIONS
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
        process_text_file(path, engine, dry_run)
    }
}

pub(crate) fn process_text_file(
    path: &Path,
    engine: &ReplacementEngine,
    dry_run: bool,
) -> Result<Option<FileStats>> {
    let original = read_utf8_text(path)?;
    let (updated, total_replacements, per_rule_replacements) = engine.apply_with_details(&original);

    if total_replacements == 0 {
        return Ok(None);
    }

    if !dry_run {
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

        fs::write(path, updated).map_err(|source| {
            io_err(
                format_message(
                    &locale().errors.unable_to_write_file,
                    &[path.display().to_string()],
                ),
                source,
            )
        })?;
    }

    Ok(Some(FileStats {
        total_replacements,
        per_rule_replacements,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_supported_text_extensions_case_insensitively() {
        let processor = TextProcessor;
        assert!(processor.matches(Path::new("data.CSV")));
        assert!(processor.matches(Path::new("component.TSX")));
        assert!(!processor.matches(Path::new("image.png")));
        assert!(!processor.matches(Path::new("README")));
    }
}
