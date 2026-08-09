use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Result, io_err, msg};
use crate::i18n::{locale, locale_file_path};
use crate::util::format_message;

const CONFIG_FILE_NAME: &str = "repx.toml";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AppConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
    #[serde(default)]
    pub first_backup_done: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
}

impl AppConfig {
    pub(crate) fn is_empty(&self) -> bool {
        self.path.is_none() && self.lang.is_none() && !self.first_backup_done
    }
}

pub(crate) fn repx_config_path() -> Result<PathBuf> {
    Ok(executable_dir()?.join(CONFIG_FILE_NAME))
}

pub(crate) fn executable_dir() -> Result<PathBuf> {
    let exe = env::current_exe()
        .map_err(|source| io_err(locale().errors.executable_dir.clone(), source))?;
    exe.parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| msg(locale().errors.executable_dir.clone()))
}

pub(crate) fn resolve_target_dir(config_path: &Path) -> Result<PathBuf> {
    if let Some(path) = read_target_dir_config(config_path)? {
        return validate_target_dir(path);
    }

    validate_target_dir(executable_dir()?)
}

pub(crate) fn validate_target_dir(path: PathBuf) -> Result<PathBuf> {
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

pub(crate) fn read_target_dir_config(config_path: &Path) -> Result<Option<PathBuf>> {
    let Some(state) = read_config_state_if_exists(config_path)? else {
        return Ok(None);
    };

    Ok(state.path)
}

pub(crate) fn read_config_state_if_exists(config_path: &Path) -> Result<Option<AppConfig>> {
    if !config_path.exists() {
        return Ok(None);
    }

    read_config_state(config_path)
}

pub(crate) fn read_config_state(config_path: &Path) -> Result<Option<AppConfig>> {
    let content = crate::encoding::read_utf8_text(config_path)?;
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
            config.lang = Some(crate::i18n::normalize_locale_tag(trimmed));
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

pub(crate) fn write_target_config(target_dir: &Path) -> Result<()> {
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

pub(crate) fn write_target_lang(lang: &str) -> Result<()> {
    let config_path = repx_config_path()?;
    let executable_dir = executable_dir()?;
    write_target_lang_at(&config_path, &executable_dir, lang)
}

pub(crate) fn write_target_lang_at(
    config_path: &Path,
    executable_dir: &Path,
    lang: &str,
) -> Result<()> {
    let normalized = normalize_lang_override(lang)?;
    let Some(lang) = normalized else {
        let mut config = read_config_state_if_exists(config_path)?.unwrap_or_default();
        config.lang = None;
        write_config_state(config_path, &config)?;

        println!("{}", locale().config.lang_cleared);
        return Ok(());
    };

    if crate::i18n::find_locale_file(executable_dir, &lang).is_none() {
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

    println!("{}", format_message(&locale().config.lang_saved, &[lang]));
    Ok(())
}

pub(crate) fn write_config_state(config_path: &Path, config: &AppConfig) -> Result<()> {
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

pub(crate) fn normalize_target_dir_for_config(target_dir: &Path) -> Result<PathBuf> {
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

pub(crate) fn normalize_lang_override(lang: &str) -> Result<Option<String>> {
    let trimmed = lang.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    Ok(Some(crate::i18n::normalize_locale_tag(trimmed)))
}
