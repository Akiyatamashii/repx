use std::path::Path;

use crate::app::FileStats;
use crate::error::Result;
use crate::rules::ReplacementEngine;

mod ooxml;
mod text;

pub(crate) trait FormatProcessor: Sync {
    fn matches(&self, path: &Path) -> bool;
    fn process(
        &self,
        path: &Path,
        engine: &ReplacementEngine,
        dry_run: bool,
    ) -> Result<Option<FileStats>>;
}

static PROCESSORS: [&'static dyn FormatProcessor; 2] = [&text::TEXT, &ooxml::OOXML];

pub(crate) fn registry() -> &'static [&'static dyn FormatProcessor] {
    &PROCESSORS
}

pub(crate) fn supports_path(path: &Path) -> bool {
    registry().iter().any(|processor| processor.matches(path))
}

pub(crate) fn process_file(
    path: &Path,
    engine: &ReplacementEngine,
    dry_run: bool,
) -> Result<Option<FileStats>> {
    for processor in registry() {
        if processor.matches(path) {
            return processor.process(path, engine, dry_run);
        }
    }

    Ok(None)
}
