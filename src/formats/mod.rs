use std::path::Path;

use crate::app::FileStats;
use crate::error::Result;
use crate::logging::Logger;
use crate::rules::ReplaceRule;

pub mod csv;

pub(crate) trait FormatProcessor: Sync {
    fn matches(&self, path: &Path) -> bool;
    fn process(
        &self,
        path: &Path,
        rules: &[ReplaceRule],
        debug: bool,
        dry_run: bool,
        logger: &mut Logger,
    ) -> Result<Option<FileStats>>;
}

static PROCESSORS: [&'static dyn FormatProcessor; 1] = [&csv::CSV];

pub(crate) fn registry() -> &'static [&'static dyn FormatProcessor] {
    &PROCESSORS
}

pub(crate) fn supports_path(path: &Path) -> bool {
    registry().iter().any(|processor| processor.matches(path))
}

pub(crate) fn process_file(
    path: &Path,
    rules: &[ReplaceRule],
    debug: bool,
    dry_run: bool,
    logger: &mut Logger,
) -> Result<Option<FileStats>> {
    for processor in registry() {
        if processor.matches(path) {
            return processor.process(path, rules, debug, dry_run, logger);
        }
    }

    Ok(None)
}
