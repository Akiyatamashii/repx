use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::error::{Result, msg};
use crate::i18n::locale;
use crate::logging::Logger;
use crate::util::format_message;

#[derive(Default)]
struct ScanStats {
    visited_dirs: usize,
    discovered_files: usize,
}

pub(crate) fn collect_files(root: &Path, logger: &mut Logger) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut scan_stats = ScanStats::default();
    logger.start_scan_progress();

    let result = (|| -> Result<()> {
        for entry in WalkDir::new(root).follow_links(false) {
            let entry = entry.map_err(|err| {
                msg(format_message(
                    &locale().errors.unable_to_scan_dir,
                    &[root.display().to_string(), err.to_string()],
                ))
            })?;
            let path = entry.path();

            if entry.file_type().is_symlink() {
                continue;
            }

            if entry.file_type().is_dir() {
                scan_stats.visited_dirs += 1;
                logger.update_scan_progress(
                    scan_stats.visited_dirs,
                    scan_stats.discovered_files,
                    path,
                );
                continue;
            }

            if entry.file_type().is_file() && crate::formats::supports_path(path) {
                files.push(path.to_path_buf());
                scan_stats.discovered_files += 1;
                logger.update_scan_progress(
                    scan_stats.visited_dirs,
                    scan_stats.discovered_files,
                    path,
                );
            }
        }

        Ok(())
    })();

    logger.finish_progress();
    result?;

    files.sort();
    Ok(files)
}

pub fn benchmark_collect_files(root: &Path) -> Vec<PathBuf> {
    let mut logger = Logger::silent();
    collect_files(root, &mut logger).expect("benchmark fixture should contain valid text files")
}

pub fn benchmark_collect_csv_files(root: &Path) -> Vec<PathBuf> {
    benchmark_collect_files(root)
}
