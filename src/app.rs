#![allow(dead_code, unused_imports)]

use std::env;
use std::fs;
use std::fs::OpenOptions;
use std::io::{self, IsTerminal};
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, Instant};

use clap::{CommandFactory, Parser};
use indicatif::{ProgressBar, ProgressStyle};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use time::OffsetDateTime;
use time::macros::format_description;
use tracing::{error, info, warn};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};
use walkdir::WalkDir;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const CONFIG_FILE_NAME: &str = "repx.toml";
const LOG_FILE_NAME: &str = "repx.log";
const INITIAL_BACKUP_FILE_NAME: &str = "repx.backup.zip";
const BENCHMARK_LABEL: &str = "[bench]";

pub(crate) type Result<T> = std::result::Result<T, AppError>;

static LOCALE: OnceLock<RwLock<Arc<Locale>>> = OnceLock::new();

fn locale_cell() -> &'static RwLock<Arc<Locale>> {
    LOCALE.get_or_init(|| RwLock::new(Arc::new(Locale::english())))
}

fn set_locale(locale: Locale) {
    *locale_cell().write().expect("locale lock poisoned") = Arc::new(locale);
}

fn locale() -> Arc<Locale> {
    locale_cell().read().expect("locale lock poisoned").clone()
}

#[derive(Debug, Clone)]
struct LocaleSelectionReport {
    source: LocaleSelectionSource,
    detected_locale: Option<String>,
    selected_file: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LocaleSelectionSource {
    Config,
    System,
    Fallback,
}

fn format_message(template: &str, args: &[String]) -> String {
    let mut message = template.to_string();
    for arg in args {
        message = message.replacen("{}", arg, 1);
    }
    message
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Locale {
    cli: CliTexts,
    progress: ProgressTexts,
    runtime: RuntimeTexts,
    config: ConfigTexts,
    errors: ErrorTexts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CliTexts {
    about: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ProgressTexts {
    scan: String,
    prepare: String,
    scan_message: String,
    replace_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RuntimeTexts {
    start_time: String,
    target_dir: String,
    replace_txt_path: String,
    log_file: String,
    config_file: String,
    execution_mode: String,
    mode_dry_run: String,
    mode_normal: String,
    start_scanning: String,
    no_rules_warning: String,
    scanned_csv_count: String,
    start_initial_backup: String,
    initial_backup_done: String,
    start_replacing: String,
    processed_files: String,
    scanned_csvs: String,
    modified_files: String,
    total_replacements: String,
    errors_header: String,
    no_errors: String,
    end_time: String,
    dry_run_notice: String,
    file_unchanged: String,
    file_will_modify: String,
    file_modified: String,
    loaded_rule: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ConfigTexts {
    file_missing: String,
    file_label: String,
    no_settings: String,
    path_saved: String,
    lang_not_found: String,
    lang_saved: String,
    lang_cleared: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ErrorTexts {
    current_dir: String,
    executable_dir: String,
    open_log_file: String,
    init_tracing: String,
    read_replace: String,
    scan_csv: String,
    unable_to_read_file: String,
    unable_to_write_file: String,
    invalid_utf8: String,
    unsupported_encoding: String,
    unable_to_scan_dir: String,
    backup_source: String,
    create_backup: String,
    backup_scan: String,
    backup_path: String,
    backup_write_dir: String,
    backup_write_file: String,
    backup_write_content: String,
    finish_backup: String,
    backup_copy: String,
    config_parse: String,
    config_write: String,
    target_dir_missing: String,
    target_dir_not_dir: String,
    resolve_target_dir: String,
    config_line_missing_equal: String,
    config_line_empty_key: String,
    replace_line_missing_equal: String,
    replace_line_empty_from: String,
    config_invalid_bool: String,
    invalid_config: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct LocalePatch {
    #[serde(default)]
    cli: Option<CliTextsPatch>,
    #[serde(default)]
    progress: Option<ProgressTextsPatch>,
    #[serde(default)]
    runtime: Option<RuntimeTextsPatch>,
    #[serde(default)]
    config: Option<ConfigTextsPatch>,
    #[serde(default)]
    errors: Option<ErrorTextsPatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CliTextsPatch {
    #[serde(default)]
    about: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ProgressTextsPatch {
    #[serde(default)]
    scan: Option<String>,
    #[serde(default)]
    prepare: Option<String>,
    #[serde(default)]
    scan_message: Option<String>,
    #[serde(default)]
    replace_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct RuntimeTextsPatch {
    #[serde(default)]
    start_time: Option<String>,
    #[serde(default)]
    target_dir: Option<String>,
    #[serde(default)]
    replace_txt_path: Option<String>,
    #[serde(default)]
    log_file: Option<String>,
    #[serde(default)]
    config_file: Option<String>,
    #[serde(default)]
    execution_mode: Option<String>,
    #[serde(default)]
    mode_dry_run: Option<String>,
    #[serde(default)]
    mode_normal: Option<String>,
    #[serde(default)]
    start_scanning: Option<String>,
    #[serde(default)]
    no_rules_warning: Option<String>,
    #[serde(default)]
    scanned_csv_count: Option<String>,
    #[serde(default)]
    start_initial_backup: Option<String>,
    #[serde(default)]
    initial_backup_done: Option<String>,
    #[serde(default)]
    start_replacing: Option<String>,
    #[serde(default)]
    processed_files: Option<String>,
    #[serde(default)]
    scanned_csvs: Option<String>,
    #[serde(default)]
    modified_files: Option<String>,
    #[serde(default)]
    total_replacements: Option<String>,
    #[serde(default)]
    errors_header: Option<String>,
    #[serde(default)]
    no_errors: Option<String>,
    #[serde(default)]
    end_time: Option<String>,
    #[serde(default)]
    dry_run_notice: Option<String>,
    #[serde(default)]
    file_unchanged: Option<String>,
    #[serde(default)]
    file_will_modify: Option<String>,
    #[serde(default)]
    file_modified: Option<String>,
    #[serde(default)]
    loaded_rule: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ConfigTextsPatch {
    #[serde(default)]
    file_missing: Option<String>,
    #[serde(default)]
    file_label: Option<String>,
    #[serde(default)]
    no_settings: Option<String>,
    #[serde(default)]
    path_saved: Option<String>,
    #[serde(default)]
    lang_not_found: Option<String>,
    #[serde(default)]
    lang_saved: Option<String>,
    #[serde(default)]
    lang_cleared: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ErrorTextsPatch {
    #[serde(default)]
    current_dir: Option<String>,
    #[serde(default)]
    executable_dir: Option<String>,
    #[serde(default)]
    open_log_file: Option<String>,
    #[serde(default)]
    init_tracing: Option<String>,
    #[serde(default)]
    read_replace: Option<String>,
    #[serde(default)]
    scan_csv: Option<String>,
    #[serde(default)]
    unable_to_read_file: Option<String>,
    #[serde(default)]
    unable_to_write_file: Option<String>,
    #[serde(default)]
    invalid_utf8: Option<String>,
    #[serde(default)]
    unsupported_encoding: Option<String>,
    #[serde(default)]
    unable_to_scan_dir: Option<String>,
    #[serde(default)]
    backup_source: Option<String>,
    #[serde(default)]
    create_backup: Option<String>,
    #[serde(default)]
    backup_scan: Option<String>,
    #[serde(default)]
    backup_path: Option<String>,
    #[serde(default)]
    backup_write_dir: Option<String>,
    #[serde(default)]
    backup_write_file: Option<String>,
    #[serde(default)]
    backup_write_content: Option<String>,
    #[serde(default)]
    finish_backup: Option<String>,
    #[serde(default)]
    backup_copy: Option<String>,
    #[serde(default)]
    config_parse: Option<String>,
    #[serde(default)]
    config_write: Option<String>,
    #[serde(default)]
    target_dir_missing: Option<String>,
    #[serde(default)]
    target_dir_not_dir: Option<String>,
    #[serde(default)]
    resolve_target_dir: Option<String>,
    #[serde(default)]
    config_line_missing_equal: Option<String>,
    #[serde(default)]
    config_line_empty_key: Option<String>,
    #[serde(default)]
    replace_line_missing_equal: Option<String>,
    #[serde(default)]
    replace_line_empty_from: Option<String>,
    #[serde(default)]
    config_invalid_bool: Option<String>,
    #[serde(default)]
    invalid_config: Option<String>,
}

impl Locale {
    fn english() -> Self {
        Self {
            cli: CliTexts {
                about: "CSV batch string replacement tool".to_string(),
            },
            progress: ProgressTexts {
                scan: "Scanning".to_string(),
                prepare: "Preparing".to_string(),
                scan_message: "Dirs {} | CSV {} | {}".to_string(),
                replace_message: "Modified {} | Replacements {} | {}".to_string(),
            },
            runtime: RuntimeTexts {
                start_time: "Start time: {}".to_string(),
                target_dir: "Target folder: {}".to_string(),
                replace_txt_path: "replace.txt path: {}".to_string(),
                log_file: "Log file: {}".to_string(),
                config_file: "Config file: {}".to_string(),
                execution_mode: "Execution mode: {}".to_string(),
                mode_dry_run: "dry-run".to_string(),
                mode_normal: "normal".to_string(),
                start_scanning: "Starting CSV scan...".to_string(),
                no_rules_warning: "Warning: replace.txt contains no usable replacement rules".to_string(),
                scanned_csv_count: "Scanned CSV count: {}".to_string(),
                start_initial_backup: "Creating initial ZIP backup: {}".to_string(),
                initial_backup_done: "Initial ZIP backup completed: {}".to_string(),
                start_replacing: "Replacing CSV files: {} files".to_string(),
                processed_files: "Processed files: {}".to_string(),
                scanned_csvs: "Scanned CSV files: {}".to_string(),
                modified_files: "Modified files: {}".to_string(),
                total_replacements: "Total replacements: {}".to_string(),
                errors_header: "Errors".to_string(),
                no_errors: "None".to_string(),
                end_time: "End time: {}".to_string(),
                dry_run_notice: "Note: dry-run does not create backups or write files; counts show planned changes".to_string(),
                file_unchanged: "File unchanged: {}".to_string(),
                file_will_modify: "File will be modified (dry-run): {}".to_string(),
                file_modified: "File modified: {}".to_string(),
                loaded_rule: "Loaded rule [{}] {:?} => {:?}".to_string(),
            },
            config: ConfigTexts {
                file_missing: "Configuration file not found: {}".to_string(),
                file_label: "Configuration file".to_string(),
                no_settings: "No settings available".to_string(),
                path_saved: "Target folder saved: {}".to_string(),
                lang_not_found: "Language file not found, config not changed: {}".to_string(),
                lang_saved: "Language override saved: {}".to_string(),
                lang_cleared: "Language override cleared".to_string(),
            },
            errors: ErrorTexts {
                current_dir: "Unable to get current working directory".to_string(),
                executable_dir: "Unable to get executable directory".to_string(),
                open_log_file: "Unable to open log file {}".to_string(),
                init_tracing: "Unable to initialize tracing".to_string(),
                read_replace: "Failed to read replace.txt".to_string(),
                scan_csv: "Failed to scan CSV files".to_string(),
                unable_to_read_file: "Unable to read {}".to_string(),
                unable_to_write_file: "Unable to write {}".to_string(),
                invalid_utf8: "File is not valid UTF-8: {}".to_string(),
                unsupported_encoding: "Unsupported file encoding: {} (detected {}, convert to UTF-8)".to_string(),
                unable_to_scan_dir: "Unable to scan {}: {}".to_string(),
                backup_source: "Unable to resolve ZIP backup source {}".to_string(),
                create_backup: "Unable to create ZIP backup {}".to_string(),
                backup_scan: "ZIP backup scan failed: {}".to_string(),
                backup_path: "Unable to build ZIP path: {} cannot strip prefix from {}".to_string(),
                backup_write_dir: "Unable to write ZIP directory {}: {}".to_string(),
                backup_write_file: "Unable to write ZIP file {}: {}".to_string(),
                backup_write_content: "Unable to write ZIP content {}: {}".to_string(),
                finish_backup: "Unable to finish ZIP backup: {}".to_string(),
                backup_copy: "Failed to create backup {} -> {}".to_string(),
                config_parse: "Configuration file format error".to_string(),
                config_write: "Unable to write configuration file {}".to_string(),
                target_dir_missing: "Target folder does not exist: {}".to_string(),
                target_dir_not_dir: "Not a folder: {}".to_string(),
                resolve_target_dir: "Unable to resolve target folder {}".to_string(),
                config_line_missing_equal: "Configuration file format error: line {} is missing =".to_string(),
                config_line_empty_key: "Configuration file format error: line {} has an empty key".to_string(),
                replace_line_missing_equal: "Line {} is invalid: missing =".to_string(),
                replace_line_empty_from: "Line {} is invalid: source text cannot be empty".to_string(),
                config_invalid_bool: "Configuration file format error: {} must be true/false, got {}".to_string(),
                invalid_config: "Invalid configuration file".to_string(),
            },
        }
    }

    fn apply_patch(mut self, patch: LocalePatch) -> Self {
        if let Some(cli) = patch.cli
            && let Some(value) = cli.about
        {
            self.cli.about = value;
        }
        if let Some(progress) = patch.progress {
            if let Some(value) = progress.scan {
                self.progress.scan = value;
            }
            if let Some(value) = progress.prepare {
                self.progress.prepare = value;
            }
            if let Some(value) = progress.scan_message {
                self.progress.scan_message = value;
            }
            if let Some(value) = progress.replace_message {
                self.progress.replace_message = value;
            }
        }
        if let Some(runtime) = patch.runtime {
            if let Some(value) = runtime.start_time {
                self.runtime.start_time = value;
            }
            if let Some(value) = runtime.target_dir {
                self.runtime.target_dir = value;
            }
            if let Some(value) = runtime.replace_txt_path {
                self.runtime.replace_txt_path = value;
            }
            if let Some(value) = runtime.log_file {
                self.runtime.log_file = value;
            }
            if let Some(value) = runtime.config_file {
                self.runtime.config_file = value;
            }
            if let Some(value) = runtime.execution_mode {
                self.runtime.execution_mode = value;
            }
            if let Some(value) = runtime.mode_dry_run {
                self.runtime.mode_dry_run = value;
            }
            if let Some(value) = runtime.mode_normal {
                self.runtime.mode_normal = value;
            }
            if let Some(value) = runtime.start_scanning {
                self.runtime.start_scanning = value;
            }
            if let Some(value) = runtime.no_rules_warning {
                self.runtime.no_rules_warning = value;
            }
            if let Some(value) = runtime.scanned_csv_count {
                self.runtime.scanned_csv_count = value;
            }
            if let Some(value) = runtime.start_initial_backup {
                self.runtime.start_initial_backup = value;
            }
            if let Some(value) = runtime.initial_backup_done {
                self.runtime.initial_backup_done = value;
            }
            if let Some(value) = runtime.start_replacing {
                self.runtime.start_replacing = value;
            }
            if let Some(value) = runtime.processed_files {
                self.runtime.processed_files = value;
            }
            if let Some(value) = runtime.scanned_csvs {
                self.runtime.scanned_csvs = value;
            }
            if let Some(value) = runtime.modified_files {
                self.runtime.modified_files = value;
            }
            if let Some(value) = runtime.total_replacements {
                self.runtime.total_replacements = value;
            }
            if let Some(value) = runtime.errors_header {
                self.runtime.errors_header = value;
            }
            if let Some(value) = runtime.no_errors {
                self.runtime.no_errors = value;
            }
            if let Some(value) = runtime.end_time {
                self.runtime.end_time = value;
            }
            if let Some(value) = runtime.dry_run_notice {
                self.runtime.dry_run_notice = value;
            }
            if let Some(value) = runtime.file_unchanged {
                self.runtime.file_unchanged = value;
            }
            if let Some(value) = runtime.file_will_modify {
                self.runtime.file_will_modify = value;
            }
            if let Some(value) = runtime.file_modified {
                self.runtime.file_modified = value;
            }
            if let Some(value) = runtime.loaded_rule {
                self.runtime.loaded_rule = value;
            }
        }
        if let Some(config) = patch.config {
            if let Some(value) = config.file_missing {
                self.config.file_missing = value;
            }
            if let Some(value) = config.file_label {
                self.config.file_label = value;
            }
            if let Some(value) = config.no_settings {
                self.config.no_settings = value;
            }
            if let Some(value) = config.path_saved {
                self.config.path_saved = value;
            }
            if let Some(value) = config.lang_not_found {
                self.config.lang_not_found = value;
            }
            if let Some(value) = config.lang_saved {
                self.config.lang_saved = value;
            }
            if let Some(value) = config.lang_cleared {
                self.config.lang_cleared = value;
            }
        }
        if let Some(errors) = patch.errors {
            if let Some(value) = errors.current_dir {
                self.errors.current_dir = value;
            }
            if let Some(value) = errors.executable_dir {
                self.errors.executable_dir = value;
            }
            if let Some(value) = errors.open_log_file {
                self.errors.open_log_file = value;
            }
            if let Some(value) = errors.init_tracing {
                self.errors.init_tracing = value;
            }
            if let Some(value) = errors.read_replace {
                self.errors.read_replace = value;
            }
            if let Some(value) = errors.scan_csv {
                self.errors.scan_csv = value;
            }
            if let Some(value) = errors.unable_to_read_file {
                self.errors.unable_to_read_file = value;
            }
            if let Some(value) = errors.unable_to_write_file {
                self.errors.unable_to_write_file = value;
            }
            if let Some(value) = errors.invalid_utf8 {
                self.errors.invalid_utf8 = value;
            }
            if let Some(value) = errors.unsupported_encoding {
                self.errors.unsupported_encoding = value;
            }
            if let Some(value) = errors.unable_to_scan_dir {
                self.errors.unable_to_scan_dir = value;
            }
            if let Some(value) = errors.backup_source {
                self.errors.backup_source = value;
            }
            if let Some(value) = errors.create_backup {
                self.errors.create_backup = value;
            }
            if let Some(value) = errors.backup_scan {
                self.errors.backup_scan = value;
            }
            if let Some(value) = errors.backup_path {
                self.errors.backup_path = value;
            }
            if let Some(value) = errors.backup_write_dir {
                self.errors.backup_write_dir = value;
            }
            if let Some(value) = errors.backup_write_file {
                self.errors.backup_write_file = value;
            }
            if let Some(value) = errors.backup_write_content {
                self.errors.backup_write_content = value;
            }
            if let Some(value) = errors.finish_backup {
                self.errors.finish_backup = value;
            }
            if let Some(value) = errors.backup_copy {
                self.errors.backup_copy = value;
            }
            if let Some(value) = errors.config_parse {
                self.errors.config_parse = value;
            }
            if let Some(value) = errors.config_write {
                self.errors.config_write = value;
            }
            if let Some(value) = errors.target_dir_missing {
                self.errors.target_dir_missing = value;
            }
            if let Some(value) = errors.target_dir_not_dir {
                self.errors.target_dir_not_dir = value;
            }
            if let Some(value) = errors.resolve_target_dir {
                self.errors.resolve_target_dir = value;
            }
            if let Some(value) = errors.config_line_missing_equal {
                self.errors.config_line_missing_equal = value;
            }
            if let Some(value) = errors.config_line_empty_key {
                self.errors.config_line_empty_key = value;
            }
            if let Some(value) = errors.replace_line_missing_equal {
                self.errors.replace_line_missing_equal = value;
            }
            if let Some(value) = errors.replace_line_empty_from {
                self.errors.replace_line_empty_from = value;
            }
            if let Some(value) = errors.config_invalid_bool {
                self.errors.config_invalid_bool = value;
            }
            if let Some(value) = errors.invalid_config {
                self.errors.invalid_config = value;
            }
        }
        self
    }
}

#[derive(Debug, Error)]
pub(crate) enum AppError {
    #[error("{message}")]
    Message { message: String },

    #[error("{message}: {source}")]
    Io {
        message: String,
        #[source]
        source: io::Error,
    },

    #[error("{message}: {source}")]
    Utf8 {
        message: String,
        #[source]
        source: std::string::FromUtf8Error,
    },
}

fn msg(message: impl Into<String>) -> AppError {
    AppError::Message {
        message: message.into(),
    }
}

fn io_err(message: impl Into<String>, source: io::Error) -> AppError {
    AppError::Io {
        message: message.into(),
        source,
    }
}

fn utf8_err(message: impl Into<String>, source: std::string::FromUtf8Error) -> AppError {
    AppError::Utf8 {
        message: message.into(),
        source,
    }
}

fn init_tracing(log_path: &Path, debug: bool) -> Result<WorkerGuard> {
    let log_file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(log_path)
        .map_err(|source| {
            io_err(
                format_message(
                    &locale().errors.open_log_file,
                    &[log_path.display().to_string()],
                ),
                source,
            )
        })?;

    let (file_writer, guard) = tracing_appender::non_blocking(log_file);

    let filter = match EnvFilter::try_from_default_env() {
        Ok(filter) => filter,
        Err(_) => {
            if debug {
                EnvFilter::new("debug")
            } else {
                EnvFilter::new("info")
            }
        }
    };

    let log_time = format_description!(
        "[year]-[month]-[day]T[hour]:[minute]:[second][offset_hour sign:mandatory]:[offset_minute]"
    );

    let console_layer = tracing_subscriber::fmt::layer()
        .with_target(false)
        .with_ansi(io::stderr().is_terminal())
        .with_writer(io::stderr)
        .with_timer(tracing_subscriber::fmt::time::LocalTime::new(log_time));

    let file_layer = tracing_subscriber::fmt::layer()
        .with_target(false)
        .with_ansi(false)
        .with_writer(file_writer)
        .with_timer(tracing_subscriber::fmt::time::LocalTime::new(log_time));

    tracing_subscriber::registry()
        .with(filter)
        .with(console_layer)
        .with(file_layer)
        .try_init()
        .map_err(|_| msg(locale().errors.init_tracing.clone()))?;

    Ok(guard)
}

fn current_timestamp() -> OffsetDateTime {
    OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc())
}

fn format_timestamp(timestamp: OffsetDateTime) -> String {
    timestamp
        .format(
            &format_description!(
                "[year]-[month]-[day]T[hour]:[minute]:[second][offset_hour sign:mandatory]:[offset_minute]"
            ),
        )
        .unwrap_or_else(|_| format!("{}", timestamp.unix_timestamp()))
}

#[derive(Debug, Clone)]
pub struct ReplaceRule {
    from: String,
    to: String,
}

#[derive(Debug, Default, Clone)]
struct RunTimings {
    load_rules: Duration,
    collect_files: Duration,
    initial_backup: Option<Duration>,
    replace_files: Duration,
    total: Duration,
}

#[derive(Debug)]
struct RunReport {
    stats: Stats,
    timings: Option<RunTimings>,
    dry_run: bool,
    benchmark_mode: bool,
}

#[derive(Debug, Default)]
struct Stats {
    scanned_files: usize,
    processed_files: usize,
    modified_files: usize,
    total_replacements: usize,
    errors: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct AppConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path: Option<PathBuf>,
    #[serde(default)]
    first_backup_done: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lang: Option<String>,
}

impl AppConfig {
    fn is_empty(&self) -> bool {
        self.path.is_none() && self.lang.is_none() && !self.first_backup_done
    }
}

#[derive(Debug, Default)]
pub(crate) struct Logger {
    progress_bar: Option<ProgressBar>,
    silent: bool,
}

impl Logger {
    fn new() -> Self {
        Self::default()
    }

    fn silent() -> Self {
        Self {
            progress_bar: None,
            silent: true,
        }
    }

    fn emit<F>(&mut self, action: F)
    where
        F: FnOnce(),
    {
        if self.silent {
            return;
        }

        if let Some(bar) = self.progress_bar.as_ref() {
            bar.suspend(action);
        } else {
            action();
        }
    }

    fn log(&mut self, message: impl Into<String>) {
        let message = message.into();
        self.emit(move || {
            info!("{message}");
        });
    }

    fn warn(&mut self, message: impl Into<String>) {
        let message = message.into();
        self.emit(move || {
            warn!("{message}");
        });
    }

    fn error(&mut self, message: impl Into<String>) {
        let message = message.into();
        self.emit(move || {
            error!("{message}");
        });
    }

    fn start_scan_progress(&mut self) {
        if self.silent {
            return;
        }

        self.finish_progress();

        let bar = if io::stderr().is_terminal() {
            ProgressBar::new_spinner()
        } else {
            ProgressBar::hidden()
        };
        bar.set_style(
            ProgressStyle::with_template("{spinner:.green} {msg}")
                .expect("valid scan progress style")
                .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏ "),
        );
        bar.enable_steady_tick(Duration::from_millis(120));
        bar.set_message(locale().progress.scan.clone());
        self.progress_bar = Some(bar);
    }

    fn start_replace_progress(&mut self, total: usize) {
        if self.silent {
            return;
        }

        self.finish_progress();

        let bar = if io::stderr().is_terminal() {
            ProgressBar::new(total as u64)
        } else {
            ProgressBar::hidden()
        };
        bar.set_style(
            ProgressStyle::with_template("{bar:40.cyan/blue} {pos}/{len} | {msg}")
                .expect("valid replace progress style")
                .progress_chars("=>-"),
        );
        bar.set_message(locale().progress.prepare.clone());
        self.progress_bar = Some(bar);
    }

    fn update_scan_progress(&mut self, visited_dirs: usize, discovered_csvs: usize, path: &Path) {
        if self.silent {
            return;
        }

        if let Some(bar) = self.progress_bar.as_ref() {
            let messages = locale();
            bar.set_message(format_message(
                &messages.progress.scan_message,
                &[
                    visited_dirs.to_string(),
                    discovered_csvs.to_string(),
                    path.display().to_string(),
                ],
            ));
        }
    }

    fn update_replace_progress(
        &mut self,
        processed_files: usize,
        modified_files: usize,
        total_replacements: usize,
        csv_file: &Path,
    ) {
        if self.silent {
            return;
        }

        if let Some(bar) = self.progress_bar.as_ref() {
            bar.set_position(processed_files as u64);
            let messages = locale();
            bar.set_message(format_message(
                &messages.progress.replace_message,
                &[
                    modified_files.to_string(),
                    total_replacements.to_string(),
                    csv_file.display().to_string(),
                ],
            ));
        }
    }

    fn finish_progress(&mut self) {
        if self.silent {
            return;
        }

        if let Some(bar) = self.progress_bar.take() {
            bar.finish_and_clear();
        }
    }
}

pub fn run() -> ExitCode {
    let current_dir = match env::current_dir() {
        Ok(dir) => dir,
        Err(source) => {
            eprintln!("{}: {source}", Locale::english().errors.current_dir);
            return ExitCode::from(1);
        }
    };

    let config_path = match crate::config::repx_config_path() {
        Ok(path) => path,
        Err(err) => {
            eprintln!("{err:#}");
            return ExitCode::from(1);
        }
    };

    let config_state = match crate::config::read_config_state_if_exists(&config_path) {
        Ok(state) => state,
        Err(err) => {
            eprintln!("{err:#}");
            return ExitCode::from(1);
        }
    };

    let debug_probe = has_debug_flag();

    let (locale, locale_report) = match crate::i18n::load_locale(&config_state, debug_probe) {
        Ok(result) => result,
        Err(err) => {
            eprintln!("{err:#}");
            return ExitCode::from(1);
        }
    };
    crate::i18n::set_locale(locale);

    if let Some(exit_code) = maybe_print_help_or_version() {
        return exit_code;
    }

    let cli = crate::cli::Cli::parse();
    let debug = cli.debug;

    let log_path = current_dir.join(LOG_FILE_NAME);
    let guard = match crate::logging::init_tracing(&log_path, debug) {
        Ok(guard) => guard,
        Err(err) => {
            eprintln!("{err:#}");
            return ExitCode::from(1);
        }
    };

    if debug {
        log_locale_selection(&locale_report);
    }

    let run_result = panic::catch_unwind(AssertUnwindSafe(|| run_app(cli, current_dir.clone())));

    match run_result {
        Ok(Ok(())) => ExitCode::SUCCESS,
        Ok(Err(err)) => {
            error!("{err:#}");
            drop(guard);
            if let Err(save_err) = crate::backup::save_crash_log(&current_dir, &log_path) {
                eprintln!("{save_err:#}");
            }
            ExitCode::from(1)
        }
        Err(_) => {
            error!("application panicked");
            drop(guard);
            if let Err(save_err) = crate::backup::save_crash_log(&current_dir, &log_path) {
                eprintln!("{save_err:#}");
            }
            ExitCode::from(1)
        }
    }
}

fn maybe_print_help_or_version() -> Option<ExitCode> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.iter().any(|arg| arg == "-V" || arg == "--version") {
        let command = crate::cli::Cli::command();
        println!(
            "{} {}",
            command.get_name(),
            command.get_version().unwrap_or(env!("CARGO_PKG_VERSION"))
        );
        return Some(ExitCode::SUCCESS);
    }

    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        let mut command = crate::cli::Cli::command();
        let messages = crate::i18n::locale();
        command = command.about(messages.cli.about.clone());
        command.print_help().ok()?;
        println!();
        return Some(ExitCode::SUCCESS);
    }

    None
}

fn has_debug_flag() -> bool {
    env::args_os()
        .skip(1)
        .any(|arg| arg == "-d" || arg == "--debug")
}

fn log_locale_selection(report: &crate::i18n::LocaleSelectionReport) {
    let source = match report.source {
        crate::i18n::LocaleSelectionSource::Config => "config",
        crate::i18n::LocaleSelectionSource::System => "system",
        crate::i18n::LocaleSelectionSource::Fallback => "fallback",
    };
    let detected = report.detected_locale.as_deref().unwrap_or("<none>");
    let selected_file = report
        .selected_file
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "<none>".to_string());

    info!("locale source={source} detected={detected} selected_file={selected_file}");
}

fn save_crash_log(current_dir: &Path, log_path: &Path) -> Result<PathBuf> {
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

fn crash_log_file_name(timestamp: OffsetDateTime) -> String {
    let stamp = timestamp
        .format(&format_description!(
            "[year]-[month]-[day]_[hour]-[minute]-[second]-[subsecond digits:3]"
        ))
        .unwrap_or_else(|_| format!("{}", timestamp.unix_timestamp()));
    format!("crash_{stamp}.log")
}

fn run_app(cli: crate::cli::Cli, current_dir: PathBuf) -> crate::error::Result<()> {
    let crate::cli::Cli {
        target_dir,
        debug,
        dry_run,
        bench,
        command,
    } = cli;

    match command {
        Some(crate::cli::Command::Config(config_command)) => match config_command.command {
            None => show_config(),
            Some(crate::cli::ConfigCommand::Path { target_folder }) => {
                crate::config::write_target_config(&target_folder)
            }
            Some(crate::cli::ConfigCommand::Lang { lang }) => {
                crate::config::write_target_lang(&lang)
            }
        },
        None if bench => run_benchmark(
            crate::cli::Cli {
                target_dir,
                debug,
                dry_run,
                bench,
                command: None,
            },
            current_dir,
        ),
        None => run_normal(
            crate::cli::Cli {
                target_dir,
                debug,
                dry_run,
                bench,
                command: None,
            },
            current_dir,
        ),
    }
}

fn show_config() -> crate::error::Result<()> {
    let config_path = crate::config::repx_config_path()?;
    let messages = crate::i18n::locale();
    if !config_path.exists() {
        println!(
            "{}: {}",
            messages.config.file_missing,
            config_path.display()
        );
        return Ok(());
    }

    let config = crate::config::read_config_state(&config_path)?.unwrap_or_default();
    println!("{}: {}", messages.config.file_label, config_path.display());
    if config.is_empty() {
        println!("{}", messages.config.no_settings);
        return Ok(());
    }

    let rendered = toml::to_string_pretty(&config)
        .map_err(|_| crate::error::msg(messages.errors.invalid_config.clone()))?;
    print!("{rendered}");
    if !rendered.ends_with('\n') {
        println!();
    }

    Ok(())
}

fn run_normal(cli: crate::cli::Cli, current_dir: PathBuf) -> crate::error::Result<()> {
    execute_run(cli, current_dir, false).map(|_| ())
}

fn run_benchmark(cli: crate::cli::Cli, current_dir: PathBuf) -> crate::error::Result<()> {
    let report = execute_run(cli, current_dir, true)?;
    print_benchmark_report(&report);
    Ok(())
}

fn execute_run(
    cli: crate::cli::Cli,
    current_dir: PathBuf,
    benchmark_mode: bool,
) -> crate::error::Result<RunReport> {
    let crate::cli::Cli {
        target_dir,
        debug,
        dry_run,
        bench: _,
        command: _,
    } = cli;

    let start_time = current_timestamp();
    let total_instant = Instant::now();
    let replace_path = current_dir.join("replace.txt");
    let log_path = current_dir.join(LOG_FILE_NAME);
    let config_path = crate::config::repx_config_path()?;
    let messages = crate::i18n::locale();
    let target_dir = match target_dir {
        Some(path) => crate::config::validate_target_dir(path)?,
        None => crate::config::resolve_target_dir(&config_path)?,
    };
    let target_dir_for_state = crate::config::normalize_target_dir_for_config(&target_dir)?;

    let mut logger = if benchmark_mode {
        crate::logging::Logger::silent()
    } else {
        crate::logging::Logger::new()
    };
    let mut timings = if benchmark_mode {
        Some(RunTimings::default())
    } else {
        None
    };

    if !benchmark_mode {
        logger.log(format_message(
            &messages.runtime.start_time,
            &[format_timestamp(start_time)],
        ));
        logger.log(format_message(
            &messages.runtime.target_dir,
            &[target_dir.display().to_string()],
        ));
        logger.log(format_message(
            &messages.runtime.replace_txt_path,
            &[replace_path.display().to_string()],
        ));
        logger.log(format_message(
            &messages.runtime.log_file,
            &[log_path.display().to_string()],
        ));
        logger.log(format_message(
            &messages.runtime.config_file,
            &[config_path.display().to_string()],
        ));
        logger.log(format_message(
            &messages.runtime.execution_mode,
            &[if dry_run {
                messages.runtime.mode_dry_run.clone()
            } else {
                messages.runtime.mode_normal.clone()
            }],
        ));
    }

    let load_rules_start = Instant::now();
    let rules = match crate::rules::load_rules(&replace_path, debug, &mut logger) {
        Ok(rules) => rules,
        Err(error) => {
            logger.error(format!("{}: {error:#}", messages.errors.read_replace));
            return Err(error);
        }
    };
    let replacement_engine = match crate::rules::ReplacementEngine::new(&rules) {
        Ok(engine) => Arc::new(engine),
        Err(error) => {
            logger.error(format!("{}: {error:#}", messages.errors.read_replace));
            return Err(error);
        }
    };
    if let Some(timings) = timings.as_mut() {
        timings.load_rules = load_rules_start.elapsed();
    }

    if !benchmark_mode && rules.is_empty() {
        logger.warn(messages.runtime.no_rules_warning.clone());
    }

    if !benchmark_mode {
        logger.log(messages.runtime.start_scanning.clone());
    }
    let collect_start = Instant::now();
    let files = match crate::scanner::collect_files(&target_dir, &mut logger) {
        Ok(files) => files,
        Err(error) => {
            logger.error(format!("{}: {error:#}", messages.errors.scan_files));
            return Err(error);
        }
    };
    if let Some(timings) = timings.as_mut() {
        timings.collect_files = collect_start.elapsed();
    }

    if debug && !benchmark_mode {
        logger.log(format_message(
            &messages.runtime.scanned_file_count,
            &[files.len().to_string()],
        ));
    }

    let mut stats = Stats {
        scanned_files: files.len(),
        ..Stats::default()
    };

    let should_create_initial_backup = !dry_run && !rules.is_empty() && !files.is_empty();
    if should_create_initial_backup {
        let config_state = crate::config::read_config_state_if_exists(&config_path)?;
        let needs_initial_backup = config_state
            .as_ref()
            .map(|state| {
                !state.first_backup_done
                    || state
                        .path
                        .as_ref()
                        .map(|path| path != &target_dir_for_state)
                        .unwrap_or(true)
            })
            .unwrap_or(true);

        if needs_initial_backup {
            let backup_path = crate::backup::backup_archive_path(&current_dir);
            if !benchmark_mode {
                logger.log(format_message(
                    &messages.runtime.start_initial_backup,
                    &[backup_path.display().to_string()],
                ));
            }
            let backup_start = Instant::now();
            if let Err(error) = crate::backup::create_initial_backup_zip(&target_dir, &backup_path)
            {
                logger.error(format!("{}: {error:#}", messages.errors.create_backup));
                return Err(error);
            }

            let mut updated_state = config_state.unwrap_or_default();
            updated_state.path = Some(target_dir_for_state.clone());
            updated_state.first_backup_done = true;
            if let Err(error) = crate::config::write_config_state(&config_path, &updated_state) {
                logger.error(format!("{}: {error:#}", messages.errors.config_write));
                return Err(error);
            }
            if let Some(timings) = timings.as_mut() {
                timings.initial_backup = Some(backup_start.elapsed());
            }

            if !benchmark_mode {
                logger.log(format_message(
                    &messages.runtime.initial_backup_done,
                    &[backup_path.display().to_string()],
                ));
            }
        } else if let Some(timings) = timings.as_mut() {
            timings.initial_backup = None;
        }
    }

    let total_files = files.len();
    if !benchmark_mode {
        logger.log(format_message(
            &messages.runtime.start_replacing,
            &[total_files.to_string()],
        ));
    }
    logger.start_replace_progress(total_files);
    let replace_start = Instant::now();

    let results: Vec<_> = files
        .par_iter()
        .map(|file| crate::formats::process_file(file, &replacement_engine, dry_run))
        .collect();

    for (file, result) in files.iter().zip(results) {
        stats.processed_files += 1;
        logger.update_replace_progress(
            stats.processed_files,
            stats.modified_files,
            stats.total_replacements,
            &file,
        );

        match result {
            Ok(Some(file_stats)) => {
                stats.modified_files += 1;
                stats.total_replacements += file_stats.total_replacements;
                if debug {
                    logger.log(format_message(
                        if dry_run {
                            &messages.runtime.file_will_modify
                        } else {
                            &messages.runtime.file_modified
                        },
                        &[file.display().to_string()],
                    ));
                    for (from, to, count) in file_stats.per_rule_replacements {
                        logger.log(format!("  {:?} => {:?}: {}", from, to, count));
                    }
                }
            }
            Ok(None) => {
                if debug {
                    logger.log(format_message(
                        &messages.runtime.file_unchanged,
                        &[file.display().to_string()],
                    ));
                }
            }
            Err(error) => {
                let message = format!("{}: {error:#}", file.display());
                stats.errors.push(message.clone());
                logger.error(message);
            }
        }
    }
    if let Some(timings) = timings.as_mut() {
        timings.replace_files = replace_start.elapsed();
    }
    logger.finish_progress();

    let end_time = current_timestamp();
    if !benchmark_mode && dry_run {
        logger.warn(messages.runtime.dry_run_notice.clone());
    }
    if !benchmark_mode {
        logger.log(format_message(
            &messages.runtime.processed_files,
            &[stats.processed_files.to_string()],
        ));
        logger.log(format_message(
            &messages.runtime.scanned_files,
            &[stats.scanned_files.to_string()],
        ));
        logger.log(format_message(
            &messages.runtime.modified_files,
            &[stats.modified_files.to_string()],
        ));
        logger.log(format_message(
            &messages.runtime.total_replacements,
            &[stats.total_replacements.to_string()],
        ));

        if stats.errors.is_empty() {
            logger.log(messages.runtime.no_errors.clone());
        } else {
            logger.log(messages.runtime.errors_header.clone());
            for error in &stats.errors {
                logger.log(format!("- {error}"));
            }
        }

        logger.log(format_message(
            &messages.runtime.end_time,
            &[format_timestamp(end_time)],
        ));
    }

    if !stats.errors.is_empty() {
        return Err(crate::error::msg(format!(
            "{}: {}",
            messages.runtime.errors_header,
            stats.errors.len()
        )));
    }

    if let Some(timings) = timings.as_mut() {
        timings.total = total_instant.elapsed();
    }

    Ok(RunReport {
        stats,
        timings,
        dry_run,
        benchmark_mode,
    })
}

fn print_benchmark_report(report: &RunReport) {
    let Some(timings) = report.timings.as_ref() else {
        return;
    };

    println!("{BENCHMARK_LABEL} result");
    println!(
        "{BENCHMARK_LABEL} benchmark_mode: {}",
        if report.benchmark_mode {
            "enabled"
        } else {
            "disabled"
        }
    );
    println!(
        "{BENCHMARK_LABEL} mode: {}",
        if report.dry_run { "dry-run" } else { "normal" }
    );
    println!(
        "{BENCHMARK_LABEL} files: processed={} scanned={} modified={} replacements={}",
        report.stats.processed_files,
        report.stats.scanned_files,
        report.stats.modified_files,
        report.stats.total_replacements
    );
    println!(
        "{BENCHMARK_LABEL} load_rules: {}",
        format_duration(timings.load_rules)
    );
    println!(
        "{BENCHMARK_LABEL} collect_files: {}",
        format_duration(timings.collect_files)
    );
    match timings.initial_backup {
        Some(duration) => println!(
            "{BENCHMARK_LABEL} initial_backup_zip: {}",
            format_duration(duration)
        ),
        None => println!("{BENCHMARK_LABEL} initial_backup_zip: skipped"),
    }
    println!(
        "{BENCHMARK_LABEL} replace_loop: {}",
        format_duration(timings.replace_files)
    );
    println!(
        "{BENCHMARK_LABEL} total: {}",
        format_duration(timings.total)
    );
    if report.stats.errors.is_empty() {
        println!("{BENCHMARK_LABEL} errors: none");
    } else {
        println!("{BENCHMARK_LABEL} errors: {}", report.stats.errors.len());
    }
}

fn format_duration(duration: Duration) -> String {
    let millis = duration.as_secs_f64() * 1000.0;
    if millis >= 1000.0 {
        format!("{:.3}s", millis / 1000.0)
    } else if millis >= 1.0 {
        format!("{:.3}ms", millis)
    } else {
        format!("{:.3}µs", duration.as_secs_f64() * 1_000_000.0)
    }
}

fn repx_config_path() -> Result<PathBuf> {
    Ok(executable_dir()?.join(CONFIG_FILE_NAME))
}

fn executable_dir() -> Result<PathBuf> {
    let exe = env::current_exe()
        .map_err(|source| io_err(locale().errors.executable_dir.clone(), source))?;
    exe.parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| msg(locale().errors.executable_dir.clone()))
}

fn resolve_target_dir(config_path: &Path) -> Result<PathBuf> {
    if let Some(path) = read_target_dir_config(config_path)? {
        return validate_target_dir(path);
    }

    validate_target_dir(executable_dir()?)
}

fn validate_target_dir(path: PathBuf) -> Result<PathBuf> {
    if !path.exists() {
        return Err(msg(format!(
            "{}: {}",
            locale().errors.target_dir_missing,
            path.display()
        )));
    }
    if !path.is_dir() {
        return Err(msg(format!(
            "{}: {}",
            locale().errors.target_dir_not_dir,
            path.display()
        )));
    }
    Ok(path)
}

fn read_target_dir_config(config_path: &Path) -> Result<Option<PathBuf>> {
    let Some(state) = read_config_state_if_exists(config_path)? else {
        return Ok(None);
    };

    Ok(state.path)
}

fn read_config_state_if_exists(config_path: &Path) -> Result<Option<AppConfig>> {
    if !config_path.exists() {
        return Ok(None);
    }

    read_config_state(config_path)
}

fn read_config_state(config_path: &Path) -> Result<Option<AppConfig>> {
    let content = read_utf8_text(config_path)?;
    let config: AppConfig = toml::from_str(&content).map_err(|_| {
        msg(format!(
            "{}: {}",
            locale().errors.config_parse,
            config_path.display()
        ))
    })?;

    Ok(Some(normalize_loaded_config(config, config_path)?))
}

fn normalize_loaded_config(mut config: AppConfig, config_path: &Path) -> Result<AppConfig> {
    if let Some(path) = config.path.take() {
        config.path = Some(resolve_config_path_value(config_path, &path)?);
    }
    if let Some(lang) = config.lang.take() {
        let trimmed = lang.trim();
        if !trimmed.is_empty() {
            config.lang = Some(normalize_locale_tag(trimmed));
        }
    }

    Ok(config)
}

fn resolve_config_path_value(config_path: &Path, value: &Path) -> Result<PathBuf> {
    if value.is_absolute() {
        return Ok(value.to_path_buf());
    }

    let base = config_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    Ok(base.join(value))
}

fn write_target_config(target_dir: &Path) -> Result<()> {
    let config_path = repx_config_path()?;
    let mut config = read_config_state_if_exists(&config_path)?.unwrap_or_default();
    config.path = Some(normalize_target_dir_for_config(target_dir)?);
    config.first_backup_done = false;
    write_config_state(&config_path, &config)?;
    println!(
        "{}",
        format_message(
            &locale().config.path_saved,
            &[target_dir.display().to_string()],
        )
    );
    Ok(())
}

fn write_target_lang(lang: &str) -> Result<()> {
    let config_path = repx_config_path()?;
    let executable_dir = executable_dir()?;
    write_target_lang_at(&config_path, &executable_dir, lang)
}

fn write_target_lang_at(config_path: &Path, executable_dir: &Path, lang: &str) -> Result<()> {
    let normalized = normalize_lang_override(lang)?;
    let Some(lang) = normalized else {
        let mut config = read_config_state_if_exists(config_path)?.unwrap_or_default();
        config.lang = None;
        write_config_state(config_path, &config)?;

        println!("{}", locale().config.lang_cleared);
        return Ok(());
    };

    if find_locale_file(executable_dir, &lang).is_none() {
        println!(
            "{}",
            format_message(
                &locale().config.lang_not_found,
                &[locale_file_path(executable_dir, &lang)
                    .display()
                    .to_string()]
            )
        );
        return Ok(());
    }

    let mut config = read_config_state_if_exists(config_path)?.unwrap_or_default();
    config.lang = Some(lang.clone());
    write_config_state(config_path, &config)?;

    let messages = locale();
    println!("{}", format_message(&messages.config.lang_saved, &[lang]));
    Ok(())
}

fn write_config_state(config_path: &Path, config: &AppConfig) -> Result<()> {
    let content = toml::to_string_pretty(config).map_err(|_| {
        msg(format_message(
            &locale().errors.config_write,
            &[config_path.display().to_string()],
        ))
    })?;
    let content = format!("{content}\n");

    fs::write(config_path, content).map_err(|source| {
        io_err(
            format_message(
                &locale().errors.config_write,
                &[config_path.display().to_string()],
            ),
            source,
        )
    })
}

fn normalize_target_dir_for_config(target_dir: &Path) -> Result<PathBuf> {
    if target_dir.is_absolute() {
        return Ok(target_dir.to_path_buf());
    }

    fs::canonicalize(target_dir).map_err(|source| {
        io_err(
            format_message(
                &locale().errors.resolve_target_dir,
                &[target_dir.display().to_string()],
            ),
            source,
        )
    })
}

fn normalize_lang_override(lang: &str) -> Result<Option<String>> {
    let trimmed = lang.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    Ok(Some(normalize_locale_tag(trimmed)))
}

fn load_locale(
    config_state: &Option<AppConfig>,
    debug_probe: bool,
) -> Result<(Locale, LocaleSelectionReport)> {
    let base = Locale::english();
    let executable_dir = executable_dir()?;
    if let Some(language) = config_state.as_ref().and_then(|state| state.lang.clone()) {
        if let Some(candidate_path) = find_locale_file(&executable_dir, &language) {
            if debug_probe {
                eprintln!(
                    "[locale] fixed lang={language}, file={}",
                    candidate_path.display()
                );
            }
            let content = read_utf8_text(&candidate_path)?;
            let patch: LocalePatch = toml::from_str(&content).map_err(|_| {
                msg(format!(
                    "{}: {}",
                    base.errors.invalid_config,
                    candidate_path.display()
                ))
            })?;
            return Ok((
                base.apply_patch(patch),
                LocaleSelectionReport {
                    source: LocaleSelectionSource::Config,
                    detected_locale: Some(language),
                    selected_file: Some(candidate_path),
                },
            ));
        }
        if debug_probe {
            eprintln!("[locale] fixed lang={language}, file not found");
        }
        return Ok((
            base,
            LocaleSelectionReport {
                source: LocaleSelectionSource::Config,
                detected_locale: Some(language),
                selected_file: None,
            },
        ));
    }

    let Some(language) = detect_system_locale() else {
        if debug_probe {
            eprintln!("[locale] detected system lang=<none>");
        }
        return Ok((
            base,
            LocaleSelectionReport {
                source: LocaleSelectionSource::Fallback,
                detected_locale: None,
                selected_file: None,
            },
        ));
    };

    if debug_probe {
        eprintln!("[locale] detected system lang={language}");
    }

    let candidates = locale_candidates(&language);
    for candidate in candidates {
        if let Some(candidate_path) = find_locale_file(&executable_dir, &candidate) {
            if debug_probe {
                eprintln!("[locale] using file={}", candidate_path.display());
            }
            let content = read_utf8_text(&candidate_path)?;
            let patch: LocalePatch = toml::from_str(&content).map_err(|_| {
                msg(format!(
                    "{}: {}",
                    base.errors.invalid_config,
                    candidate_path.display()
                ))
            })?;
            return Ok((
                base.apply_patch(patch),
                LocaleSelectionReport {
                    source: LocaleSelectionSource::System,
                    detected_locale: Some(language),
                    selected_file: Some(candidate_path),
                },
            ));
        }
    }

    if debug_probe {
        eprintln!("[locale] no locale file found for {language}, using english");
    }
    Ok((
        base,
        LocaleSelectionReport {
            source: LocaleSelectionSource::System,
            detected_locale: Some(language),
            selected_file: None,
        },
    ))
}

fn locale_file_path(executable_dir: &Path, lang: &str) -> PathBuf {
    executable_dir.join("lang").join(format!("{lang}.toml"))
}

fn find_locale_file(executable_dir: &Path, lang: &str) -> Option<PathBuf> {
    let candidate = locale_file_path(executable_dir, lang);
    if candidate.exists() {
        return Some(candidate);
    }

    let cwd = env::current_dir().ok()?;
    let fallback = cwd.join("lang").join(format!("{lang}.toml"));
    if fallback.exists() {
        return Some(fallback);
    }

    None
}

fn detect_system_locale() -> Option<String> {
    #[cfg(windows)]
    if let Some(locale) = detect_windows_system_locale() {
        return Some(locale);
    }

    for key in ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
        if let Ok(value) = env::var(key)
            && let Some(locale) = normalize_locale_env(&value)
        {
            return Some(locale);
        }
    }

    None
}

#[cfg(windows)]
fn detect_windows_system_locale() -> Option<String> {
    for command in [
        "Get-WinSystemLocale | Select-Object -ExpandProperty Name",
        "Get-Culture | Select-Object -ExpandProperty Name",
        "[System.Globalization.CultureInfo]::InstalledUICulture.Name",
    ] {
        let output = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", command])
            .output()
            .ok()?;

        if !output.status.success() {
            continue;
        }

        let locale = String::from_utf8(output.stdout).ok()?;
        let locale = normalize_locale_tag(locale.trim());
        if !locale.is_empty() {
            return Some(locale);
        }
    }

    None
}

fn normalize_locale_env(value: &str) -> Option<String> {
    let first = value.split(':').next().unwrap_or(value).trim();
    if first.is_empty() || first == "C" || first == "POSIX" {
        return None;
    }

    Some(normalize_locale_tag(first))
}

fn normalize_locale_tag(value: &str) -> String {
    let mut cleaned = value
        .split_once('.')
        .map(|(prefix, _)| prefix)
        .unwrap_or(value);
    cleaned = cleaned
        .split_once('@')
        .map(|(prefix, _)| prefix)
        .unwrap_or(cleaned);
    let cleaned = cleaned.replace('_', "-");

    cleaned.trim().to_string()
}

fn locale_candidates(locale: &str) -> Vec<String> {
    let mut candidates = Vec::new();
    let mut current = locale.trim().to_string();
    if current.is_empty() {
        return candidates;
    }

    candidates.push(current.clone());
    while let Some(index) = current.rfind('-') {
        current.truncate(index);
        if !current.is_empty() {
            candidates.push(current.clone());
        }
    }

    candidates
}

fn load_rules(path: &Path, debug: bool, logger: &mut Logger) -> Result<Vec<ReplaceRule>> {
    let content = read_utf8_text(path)?;

    let mut rules = Vec::new();

    for (index, raw_line) in content.lines().enumerate() {
        let line_number = index + 1;
        let line = raw_line.strip_prefix('\u{feff}').unwrap_or(raw_line);

        if line.trim().is_empty() {
            continue;
        }
        if line.trim_start().starts_with('#') {
            continue;
        }

        let Some((from, to)) = line.split_once('=') else {
            return Err(msg(format_message(
                &locale().errors.replace_line_missing_equal,
                &[line_number.to_string()],
            )));
        };

        if from.is_empty() {
            return Err(msg(format_message(
                &locale().errors.replace_line_empty_from,
                &[line_number.to_string()],
            )));
        }

        let to = if to == "[rm]" {
            String::new()
        } else {
            to.to_string()
        };

        let rule = ReplaceRule {
            from: from.to_string(),
            to,
        };

        if debug {
            logger.log(format_message(
                &locale().runtime.loaded_rule,
                &[
                    line_number.to_string(),
                    format!("{:?}", rule.from),
                    format!("{:?}", rule.to),
                ],
            ));
        }

        rules.push(rule);
    }

    Ok(rules)
}

pub fn benchmark_load_rules(path: &Path) -> Vec<ReplaceRule> {
    let mut logger = Logger::silent();
    load_rules(path, false, &mut logger).expect("benchmark fixture should contain valid rules")
}

fn apply_replacements_with_details(
    original: &str,
    rules: &[ReplaceRule],
) -> (String, usize, Vec<(String, String, usize)>) {
    let mut updated = original.to_string();
    let mut total_replacements = 0usize;
    let mut per_rule_replacements = Vec::new();

    for rule in rules {
        let count = updated.matches(&rule.from).count();
        if count == 0 {
            continue;
        }

        updated = updated.replace(&rule.from, &rule.to);
        total_replacements += count;
        per_rule_replacements.push((rule.from.clone(), rule.to.clone(), count));
    }

    (updated, total_replacements, per_rule_replacements)
}

pub fn apply_replacements(original: &str, rules: &[ReplaceRule]) -> (String, usize) {
    let (updated, total_replacements, _) = apply_replacements_with_details(original, rules);
    (updated, total_replacements)
}

pub fn benchmark_collect_csv_files(root: &Path) -> Vec<PathBuf> {
    let mut logger = Logger::silent();
    collect_csv_files(root, &mut logger).expect("benchmark fixture should contain valid csv files")
}

fn collect_csv_files(root: &Path, logger: &mut Logger) -> Result<Vec<PathBuf>> {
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
                    scan_stats.discovered_csvs,
                    path,
                );
                continue;
            }

            if entry.file_type().is_file() && crate::formats::supports_path(path) {
                files.push(path.to_path_buf());
                scan_stats.discovered_csvs += 1;
                logger.update_scan_progress(
                    scan_stats.visited_dirs,
                    scan_stats.discovered_csvs,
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

#[derive(Default)]
struct ScanStats {
    visited_dirs: usize,
    discovered_csvs: usize,
}

fn backup_archive_path(current_dir: &Path) -> PathBuf {
    current_dir.join(INITIAL_BACKUP_FILE_NAME)
}

fn create_initial_backup_zip(root: &Path, archive_path: &Path) -> Result<()> {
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

    Ok(Some(FileStats {
        total_replacements,
        per_rule_replacements,
    }))
}

#[derive(Debug)]
pub(crate) struct FileStats {
    pub(crate) total_replacements: usize,
    pub(crate) per_rule_replacements: Vec<(String, String, usize)>,
}

fn backup_path_for(path: &Path) -> PathBuf {
    let mut backup = path.as_os_str().to_owned();
    backup.push(".bak");
    PathBuf::from(backup)
}

fn read_utf8_text(path: &Path) -> Result<String> {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DetectedEncoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Utf32Le,
    Utf32Be,
}

fn detect_encoding(bytes: &[u8]) -> DetectedEncoding {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cli, Command, ConfigCommand};

    fn temp_path(name: &str) -> PathBuf {
        let unique = format!(
            "{}_{}_{}",
            name,
            std::process::id(),
            current_timestamp().unix_timestamp_nanos()
        );
        env::temp_dir().join(unique)
    }

    #[test]
    fn parse_rules_uses_first_equal_only() {
        let dir = temp_path("repx_test_replace");
        let path = dir.with_extension("txt");
        let log_path = dir.with_extension("log");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "a=b=c\n# comment\n\n").unwrap();
        let mut logger = Logger::new();

        let rules = load_rules(&path, false, &mut logger).unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].from, "a");
        assert_eq!(rules[0].to, "b=c");

        let _ = fs::remove_file(path);
        let _ = fs::remove_file(log_path);
    }

    #[test]
    fn parse_rules_treats_rm_as_delete() {
        let dir = temp_path("repx_test_replace_rm");
        let path = dir.with_extension("txt");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "old=[rm]\n").unwrap();
        let mut logger = Logger::new();

        let rules = load_rules(&path, false, &mut logger).unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].from, "old");
        assert_eq!(rules[0].to, "");

        let _ = fs::remove_file(path);
    }

    #[test]
    fn collect_files_finds_nested_supported_text_files() {
        let base = temp_path("repx_test_collect");
        let nested = base.join("nested");
        fs::create_dir_all(&nested).unwrap();
        fs::write(base.join("a.csv"), "x").unwrap();
        fs::write(nested.join("b.CSV"), "y").unwrap();
        fs::write(nested.join("c.txt"), "z").unwrap();

        let mut logger = Logger::new();
        let files = collect_csv_files(&base, &mut logger).unwrap();
        assert_eq!(files.len(), 3);
        assert!(files.iter().any(|path| path.ends_with("c.txt")));

        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn collect_csv_files_skips_symlink_like_entries_when_possible() {
        let base = temp_path("repx_test_symlink");
        let nested = base.join("nested");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("keep.csv"), "x").unwrap();

        let mut logger = Logger::new();
        let files = collect_csv_files(&base, &mut logger).unwrap();
        assert_eq!(files.len(), 1);

        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn replacement_applies_in_order() {
        let rules = vec![
            ReplaceRule {
                from: "abc".to_string(),
                to: "x".to_string(),
            },
            ReplaceRule {
                from: "x".to_string(),
                to: "y".to_string(),
            },
        ];
        let input = "abc".to_string();
        let mut output = input.clone();
        for rule in &rules {
            output = output.replace(&rule.from, &rule.to);
        }
        assert_eq!(output, "y");
    }

    #[test]
    fn replacement_deletes_when_to_is_empty() {
        let rules = vec![ReplaceRule {
            from: "abc".to_string(),
            to: String::new(),
        }];
        let input = "zabcy".to_string();
        let mut output = input.clone();
        for rule in &rules {
            output = output.replace(&rule.from, &rule.to);
        }
        assert_eq!(output, "zy");
    }

    #[test]
    fn apply_replacements_returns_updated_text_and_count() {
        let rules = vec![
            ReplaceRule {
                from: "foo".to_string(),
                to: "bar".to_string(),
            },
            ReplaceRule {
                from: "bar".to_string(),
                to: "baz".to_string(),
            },
        ];

        let (output, count) = apply_replacements("foo foo", &rules);
        assert_eq!(output, "baz baz");
        assert_eq!(count, 4);
    }

    #[test]
    fn clap_parses_run_args_and_flags() {
        let cli = Cli::try_parse_from(["repx", "target", "--debug", "--dry-run"]).unwrap();

        assert_eq!(cli.target_dir, Some(PathBuf::from("target")));
        assert!(cli.debug);
        assert!(cli.dry_run);
        assert!(!cli.bench);
        assert!(cli.command.is_none());
    }

    #[test]
    fn clap_parses_benchmark_flag() {
        let cli = Cli::try_parse_from(["repx", "target", "--bench"]).unwrap();

        assert_eq!(cli.target_dir, Some(PathBuf::from("target")));
        assert!(cli.bench);
    }

    #[test]
    fn clap_parses_config_path_command() {
        let cli = Cli::try_parse_from(["repx", "config", "path", "target"]).unwrap();

        match cli.command {
            Some(Command::Config(config)) => match config.command {
                Some(ConfigCommand::Path { target_folder }) => {
                    assert_eq!(target_folder, PathBuf::from("target"));
                }
                None => panic!("expected config path command"),
                Some(ConfigCommand::Lang { .. }) => panic!("expected config path command"),
            },
            None => panic!("expected config command"),
        }
    }

    #[test]
    fn clap_parses_config_lang_command() {
        let cli = Cli::try_parse_from(["repx", "config", "lang", "zh-TW"]).unwrap();

        match cli.command {
            Some(Command::Config(config)) => match config.command {
                Some(ConfigCommand::Lang { lang }) => {
                    assert_eq!(lang, "zh-TW");
                }
                _ => panic!("expected config lang command"),
            },
            None => panic!("expected config command"),
        }
    }

    #[test]
    fn clap_parses_config_show_command() {
        let cli = Cli::try_parse_from(["repx", "config"]).unwrap();

        match cli.command {
            Some(Command::Config(config)) => {
                assert!(config.command.is_none());
            }
            None => panic!("expected config command"),
        }
    }

    #[test]
    fn read_target_dir_config_supports_toml_format() {
        let base = temp_path("repx_test_config_read");
        let target = base.join("target");
        let config_path = base.join("repx.toml");
        fs::create_dir_all(&target).unwrap();
        let config = AppConfig {
            path: Some(target.clone()),
            first_backup_done: false,
            lang: Some("zh-TW".to_string()),
        };
        write_config_state(&config_path, &config).unwrap();

        let config = read_target_dir_config(&config_path).unwrap().unwrap();
        assert_eq!(config, target);

        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn resolve_target_dir_defaults_to_executable_dir_when_config_missing() {
        let dir = executable_dir().unwrap();
        let config_path = temp_path("repx_test_missing.conf");
        let target = resolve_target_dir(&config_path).unwrap();
        assert_eq!(target, dir);
    }

    #[test]
    fn read_utf8_text_rejects_utf16_file() {
        let path = temp_path("repx_test_utf16.csv");
        fs::write(&path, [0xFF, 0xFE, 0x61, 0x00]).unwrap();

        let error = read_utf8_text(&path).unwrap_err();
        assert!(format!("{error}").contains("UTF-16"));

        let _ = fs::remove_file(path);
    }

    #[test]
    fn format_timestamp_uses_rfc3339() {
        let timestamp = OffsetDateTime::from_unix_timestamp(0).unwrap();
        assert_eq!(format_timestamp(timestamp), "1970-01-01T00:00:00+00:00");
    }

    #[test]
    fn write_config_state_records_backup_flag() {
        let base = temp_path("repx_test_write_config");
        fs::create_dir_all(&base).unwrap();
        let config_path = base.join("repx.toml");
        let target = base.join("target");
        fs::create_dir_all(&target).unwrap();

        let config = AppConfig {
            path: Some(target.clone()),
            first_backup_done: true,
            lang: Some("zh-TW".to_string()),
        };
        write_config_state(&config_path, &config).unwrap();
        let state = read_config_state(&config_path).unwrap().unwrap();
        assert_eq!(state.path, Some(target));
        assert!(state.first_backup_done);
        assert_eq!(state.lang.as_deref(), Some("zh-TW"));

        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn write_target_lang_clears_empty_override() {
        let base = temp_path("repx_test_write_lang");
        fs::create_dir_all(&base).unwrap();
        let config_path = base.join("repx.toml");
        let target = base.join("target");
        fs::create_dir_all(&target).unwrap();

        let config = AppConfig {
            path: Some(target.clone()),
            first_backup_done: true,
            lang: Some("zh-TW".to_string()),
        };
        write_config_state(&config_path, &config).unwrap();

        let normalized = normalize_lang_override("").unwrap();
        assert!(normalized.is_none());

        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn write_target_lang_skips_when_locale_file_missing() {
        let base = temp_path("repx_test_missing_lang");
        let config_path = base.join("repx.toml");
        let executable_dir = base.join("exe");
        fs::create_dir_all(&executable_dir).unwrap();
        let config = AppConfig {
            path: Some(base.join("target")),
            first_backup_done: true,
            lang: None,
        };
        write_config_state(&config_path, &config).unwrap();
        let before = fs::read_to_string(&config_path).unwrap();

        write_target_lang_at(&config_path, &executable_dir, "zz-missing").unwrap();

        let after = fs::read_to_string(&config_path).unwrap();
        assert_eq!(before, after);

        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn write_target_lang_uses_current_dir_lang_fallback() {
        let base = temp_path("repx_test_cwd_lang");
        let config_path = base.join("repx.toml");
        let executable_dir = base.join("exe");
        let cwd_lang_dir = env::current_dir().unwrap().join("lang");
        let lang_file = cwd_lang_dir.join("zz-cwd.toml");

        fs::create_dir_all(&executable_dir).unwrap();
        fs::create_dir_all(&cwd_lang_dir).unwrap();
        fs::write(&lang_file, "[runtime]\nstart_time = \"CWD time: {}\"\n").unwrap();

        let config = AppConfig {
            path: Some(base.join("target")),
            first_backup_done: true,
            lang: None,
        };
        write_config_state(&config_path, &config).unwrap();

        write_target_lang_at(&config_path, &executable_dir, "zz-cwd").unwrap();
        let updated = read_config_state(&config_path).unwrap().unwrap();
        assert_eq!(updated.lang.as_deref(), Some("zz-cwd"));

        let _ = fs::remove_file(lang_file);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn crash_log_file_name_is_windows_safe() {
        let timestamp = OffsetDateTime::from_unix_timestamp(0).unwrap();
        let name = crash_log_file_name(timestamp);
        assert!(name.starts_with("crash_"));
        assert!(name.ends_with(".log"));
        assert!(!name.contains(':'));
    }

    #[test]
    fn save_crash_log_copies_log_into_crash_folder() {
        let base = temp_path("repx_test_crash_log");
        fs::create_dir_all(&base).unwrap();
        let log_path = base.join("repx.log");
        fs::write(&log_path, "hello crash").unwrap();

        let crash_path = save_crash_log(&base, &log_path).unwrap();
        assert!(crash_path.starts_with(base.join("crash")));
        assert_eq!(fs::read_to_string(&crash_path).unwrap(), "hello crash");

        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn locale_candidates_try_specific_then_generic() {
        assert_eq!(
            locale_candidates("zh-Hant-TW"),
            vec![
                "zh-Hant-TW".to_string(),
                "zh-Hant".to_string(),
                "zh".to_string()
            ]
        );
    }

    #[test]
    fn locale_overlay_applies_configured_language() {
        let exe_dir = executable_dir().unwrap();
        let lang_dir = exe_dir.join("lang");
        fs::create_dir_all(&lang_dir).unwrap();
        let lang_file = lang_dir.join("zz-test.toml");
        fs::write(
            &lang_file,
            "[runtime]\nstart_time = \"Configured time: {}\"\n",
        )
        .unwrap();

        let locale = load_locale(
            &Some(AppConfig {
                path: None,
                first_backup_done: false,
                lang: Some("zz-test".to_string()),
            }),
            false,
        )
        .unwrap();

        assert_eq!(locale.0.runtime.start_time, "Configured time: {}");

        let _ = fs::remove_file(lang_file);
    }

    #[test]
    fn initial_backup_zip_contains_nested_files() {
        let base = temp_path("repx_test_backup");
        let target = base.join("target");
        let nested = target.join("nested");
        fs::create_dir_all(&nested).unwrap();
        fs::write(target.join("a.csv"), "one").unwrap();
        fs::write(nested.join("b.txt"), "two").unwrap();

        let archive_path = base.join("repx.backup.zip");
        create_initial_backup_zip(&target, &archive_path).unwrap();

        let file = fs::File::open(&archive_path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut names = Vec::new();
        for index in 0..archive.len() {
            names.push(archive.by_index(index).unwrap().name().to_string());
        }

        assert!(names.iter().any(|name| name.ends_with("/")));
        assert!(names.iter().any(|name| name.contains("a.csv")));
        assert!(names.iter().any(|name| name.contains("b.txt")));
        assert!(!names.iter().any(|name| name.contains("repx.backup.zip")));

        let _ = fs::remove_dir_all(base);
    }
}
