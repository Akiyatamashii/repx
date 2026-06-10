use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use time::macros::format_description;
use time::OffsetDateTime;
use walkdir::WalkDir;
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

use crate::error::{io_err, msg, Result};
use crate::i18n::locale;
use crate::util::{current_timestamp, format_message};

const INITIAL_BACKUP_FILE_NAME: &str = "repx.backup.zip";

pub(crate) fn backup_archive_path(current_dir: &Path) -> PathBuf {
    current_dir.join(INITIAL_BACKUP_FILE_NAME)
}

pub(crate) fn backup_path_for(path: &Path) -> PathBuf {
    let mut backup = path.as_os_str().to_owned();
    backup.push(".bak");
    PathBuf::from(backup)
}

pub(crate) fn save_crash_log(current_dir: &Path, log_path: &Path) -> Result<PathBuf> {
    let crash_dir = current_dir.join("crash");
    fs::create_dir_all(&crash_dir).map_err(|source| {
        io_err(
            format!("無法建立 crash 資料夾 {}", crash_dir.display()),
            source,
        )
    })?;

    let crash_path = crash_dir.join(crash_log_file_name(current_timestamp()));
    fs::copy(log_path, &crash_path).map_err(|source| {
        io_err(
            format!(
                "無法儲存 crash log {} -> {}",
                log_path.display(),
                crash_path.display()
            ),
            source,
        )
    })?;

    Ok(crash_path)
}

pub(crate) fn crash_log_file_name(timestamp: OffsetDateTime) -> String {
    let stamp = timestamp
        .format(&format_description!(
            "[year]-[month]-[day]_[hour]-[minute]-[second]-[subsecond digits:3]"
        ))
        .unwrap_or_else(|_| format!("{}", timestamp.unix_timestamp()));
    format!("crash_{stamp}.log")
}

pub(crate) fn create_initial_backup_zip(root: &Path, archive_path: &Path) -> Result<()> {
    let archive_root = fs::canonicalize(root).map_err(|source| {
        io_err(
            format_message(
                &locale().errors.backup_source,
                &[root.display().to_string()],
            ),
            source,
        )
    })?;

    let archive_file = fs::File::create(archive_path).map_err(|source| {
        io_err(
            format_message(
                &locale().errors.create_backup,
                &[archive_path.display().to_string()],
            ),
            source,
        )
    })?;

    let mut writer = ZipWriter::new(archive_file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let root_name = archive_root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("backup-root")
        .to_string();

    for entry in WalkDir::new(&archive_root).follow_links(false) {
        let entry = entry.map_err(|err| {
            msg(format_message(
                &locale().errors.backup_scan,
                &[err.to_string()],
            ))
        })?;
        let path = entry.path();

        if path == archive_path {
            continue;
        }

        if entry.file_type().is_symlink() {
            continue;
        }

        let rel = path.strip_prefix(&archive_root).map_err(|_| {
            msg(format_message(
                &locale().errors.backup_path,
                &[
                    path.display().to_string(),
                    archive_root.display().to_string(),
                ],
            ))
        })?;
        let name = zip_entry_name(&root_name, rel, entry.file_type().is_dir());

        if entry.file_type().is_dir() {
            writer.add_directory(name, options).map_err(|err| {
                msg(format_message(
                    &locale().errors.backup_write_dir,
                    &[path.display().to_string(), err.to_string()],
                ))
            })?;
        } else if entry.file_type().is_file() {
            writer.start_file(name, options).map_err(|err| {
                msg(format_message(
                    &locale().errors.backup_write_file,
                    &[path.display().to_string(), err.to_string()],
                ))
            })?;

            let mut file = fs::File::open(path).map_err(|source| {
                io_err(
                    format_message(
                        &locale().errors.unable_to_read_file,
                        &[path.display().to_string()],
                    ),
                    source,
                )
            })?;
            io::copy(&mut file, &mut writer).map_err(|source| {
                io_err(
                    format_message(
                        &locale().errors.backup_write_content,
                        &[path.display().to_string(), source.to_string()],
                    ),
                    source,
                )
            })?;
        }
    }

    writer.finish().map_err(|err| {
        msg(format_message(
            &locale().errors.finish_backup,
            &[err.to_string()],
        ))
    })?;

    Ok(())
}

fn zip_entry_name(root_name: &str, relative_path: &Path, is_dir: bool) -> String {
    let mut path = PathBuf::from(root_name);
    if !relative_path.as_os_str().is_empty() {
        path.push(relative_path);
    }

    let mut entry_name = path.to_string_lossy().replace('\\', "/");
    if is_dir && !entry_name.ends_with('/') {
        entry_name.push('/');
    }

    entry_name
}
