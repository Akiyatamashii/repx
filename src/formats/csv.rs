use std::fs;
use std::path::Path;

use crate::app::FileStats;
use crate::backup::backup_path_for;
use crate::encoding::read_utf8_text;
use crate::error::{io_err, Result};
use crate::i18n::locale;
use crate::logging::Logger;
use crate::rules::{apply_replacements_with_details, ReplaceRule};
use crate::util::format_message;

use super::FormatProcessor;

pub(crate) struct CsvProcessor;

pub(crate) static CSV: CsvProcessor = CsvProcessor;

impl FormatProcessor for CsvProcessor {
    fn matches(&self, path: &Path) -> bool {
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.eq_ignore_ascii_case("csv"))
            .unwrap_or(false)
    }

    fn process(
        &self,
        path: &Path,
        rules: &[ReplaceRule],
        debug: bool,
        dry_run: bool,
        logger: &mut Logger,
    ) -> Result<Option<FileStats>> {
        process_csv_file(path, rules, debug, dry_run, logger)
    }
}

pub(crate) fn process_csv_file(
    path: &Path,
    rules: &[ReplaceRule],
    debug: bool,
    dry_run: bool,
    logger: &mut Logger,
) -> Result<Option<FileStats>> {
    let original = read_utf8_text(path)?;
    let (updated, total_replacements, per_rule_replacements) =
        apply_replacements_with_details(&original, rules);

    if total_replacements == 0 {
        if debug {
            logger.log(format_message(
                &locale().runtime.file_unchanged,
                &[path.display().to_string()],
            ));
        }
        return Ok(None);
    }

    if !dry_run {
        let backup_path = backup_path_for(path);
        fs::copy(path, &backup_path).map_err(|source| {
            io_err(
                format_message(
                    &locale().errors.backup_copy,
                    &[path.display().to_string(), backup_path.display().to_string()],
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

    if debug {
        if dry_run {
            logger.log(format_message(
                &locale().runtime.file_will_modify,
                &[path.display().to_string()],
            ));
        } else {
            logger.log(format_message(
                &locale().runtime.file_modified,
                &[path.display().to_string()],
            ));
        }
        for (from, to, count) in &per_rule_replacements {
            logger.log(format!("  {:?} => {:?}: {}", from, to, count));
        }
    }

    Ok(Some(FileStats { total_replacements }))
}
