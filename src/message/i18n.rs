use std::env;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};

use serde::{Deserialize, Serialize};

use crate::config::{AppConfig, executable_dir};
use crate::encoding::read_utf8_text;
use crate::error::{Result, msg};

static LOCALE: OnceLock<RwLock<Arc<Locale>>> = OnceLock::new();

pub(crate) fn locale_cell() -> &'static RwLock<Arc<Locale>> {
    LOCALE.get_or_init(|| RwLock::new(Arc::new(Locale::english())))
}

pub(crate) fn set_locale(locale: Locale) {
    *locale_cell().write().expect("locale lock poisoned") = Arc::new(locale);
}

pub(crate) fn locale() -> Arc<Locale> {
    locale_cell().read().expect("locale lock poisoned").clone()
}

#[derive(Debug, Clone)]
pub(crate) struct LocaleSelectionReport {
    pub source: LocaleSelectionSource,
    pub detected_locale: Option<String>,
    pub selected_file: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LocaleSelectionSource {
    Config,
    System,
    Fallback,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Locale {
    pub cli: CliTexts,
    pub progress: ProgressTexts,
    pub runtime: RuntimeTexts,
    pub config: ConfigTexts,
    pub errors: ErrorTexts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CliTexts {
    pub about: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ProgressTexts {
    pub scan: String,
    pub prepare: String,
    pub scan_message: String,
    pub replace_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct RuntimeTexts {
    pub start_time: String,
    pub target_dir: String,
    pub replace_txt_path: String,
    pub log_file: String,
    pub config_file: String,
    pub execution_mode: String,
    pub mode_dry_run: String,
    pub mode_normal: String,
    pub start_scanning: String,
    pub no_rules_warning: String,
    pub scanned_file_count: String,
    pub start_initial_backup: String,
    pub initial_backup_done: String,
    pub start_replacing: String,
    pub processed_files: String,
    pub scanned_files: String,
    pub modified_files: String,
    pub total_replacements: String,
    pub errors_header: String,
    pub no_errors: String,
    pub end_time: String,
    pub dry_run_notice: String,
    pub file_unchanged: String,
    pub file_will_modify: String,
    pub file_modified: String,
    pub loaded_rule: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ConfigTexts {
    pub file_missing: String,
    pub file_label: String,
    pub no_settings: String,
    pub path_saved: String,
    pub lang_not_found: String,
    pub lang_saved: String,
    pub lang_cleared: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ErrorTexts {
    pub current_dir: String,
    pub executable_dir: String,
    pub open_log_file: String,
    pub init_tracing: String,
    pub read_replace: String,
    pub scan_files: String,
    pub unable_to_read_file: String,
    pub unable_to_write_file: String,
    pub invalid_utf8: String,
    pub unsupported_encoding: String,
    pub unable_to_scan_dir: String,
    pub backup_source: String,
    pub create_backup: String,
    pub backup_scan: String,
    pub backup_path: String,
    pub backup_write_dir: String,
    pub backup_write_file: String,
    pub backup_write_content: String,
    pub finish_backup: String,
    pub backup_copy: String,
    pub config_parse: String,
    pub config_write: String,
    pub target_dir_missing: String,
    pub target_dir_not_dir: String,
    pub resolve_target_dir: String,
    pub config_line_missing_equal: String,
    pub config_line_empty_key: String,
    pub replace_line_missing_equal: String,
    pub replace_line_empty_from: String,
    pub config_invalid_bool: String,
    pub invalid_config: String,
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
    scanned_file_count: Option<String>,
    #[serde(default)]
    start_initial_backup: Option<String>,
    #[serde(default)]
    initial_backup_done: Option<String>,
    #[serde(default)]
    start_replacing: Option<String>,
    #[serde(default)]
    processed_files: Option<String>,
    #[serde(default)]
    scanned_files: Option<String>,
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
    scan_files: Option<String>,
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
    pub(crate) fn english() -> Self {
        Self {
            cli: CliTexts {
                about: "Batch string replacement tool for common text files".to_string(),
            },
            progress: ProgressTexts {
                scan: "Scanning".to_string(),
                prepare: "Preparing".to_string(),
                scan_message: "Dirs {} | Files {} | {}".to_string(),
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
                start_scanning: "Starting text file scan...".to_string(),
                no_rules_warning: "Warning: replace.txt contains no usable replacement rules".to_string(),
                scanned_file_count: "Scanned file count: {}".to_string(),
                start_initial_backup: "Creating initial ZIP backup: {}".to_string(),
                initial_backup_done: "Initial ZIP backup completed: {}".to_string(),
                start_replacing: "Replacing text files: {} files".to_string(),
                processed_files: "Processed files: {}".to_string(),
                scanned_files: "Scanned files: {}".to_string(),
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
                scan_files: "Failed to scan text files".to_string(),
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
            if let Some(value) = runtime.scanned_file_count {
                self.runtime.scanned_file_count = value;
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
            if let Some(value) = runtime.scanned_files {
                self.runtime.scanned_files = value;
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
            if let Some(value) = errors.scan_files {
                self.errors.scan_files = value;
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

pub(crate) fn load_locale(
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

pub(crate) fn locale_file_path(executable_dir: &std::path::Path, lang: &str) -> PathBuf {
    executable_dir.join("lang").join(format!("{lang}.toml"))
}

pub(crate) fn find_locale_file(executable_dir: &std::path::Path, lang: &str) -> Option<PathBuf> {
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

pub(crate) fn normalize_locale_tag(value: &str) -> String {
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

pub(crate) fn locale_candidates(locale: &str) -> Vec<String> {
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
