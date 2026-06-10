use std::fs::OpenOptions;
use std::io::{self, IsTerminal};
use std::path::Path;
use std::time::Duration;

use indicatif::{ProgressBar, ProgressStyle};
use tracing::{error, info, warn};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use crate::error::{io_err, msg, Result};
use crate::i18n::locale;
use crate::util::format_message;

pub(crate) fn init_tracing(log_path: &Path, debug: bool) -> Result<WorkerGuard> {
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

    let log_time = time::macros::format_description!(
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

#[derive(Debug, Default)]
pub(crate) struct Logger {
    progress_bar: Option<ProgressBar>,
    silent: bool,
}

impl Logger {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn silent() -> Self {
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

    pub(crate) fn log(&mut self, message: impl Into<String>) {
        let message = message.into();
        self.emit(move || {
            info!("{message}");
        });
    }

    pub(crate) fn warn(&mut self, message: impl Into<String>) {
        let message = message.into();
        self.emit(move || {
            warn!("{message}");
        });
    }

    pub(crate) fn error(&mut self, message: impl Into<String>) {
        let message = message.into();
        self.emit(move || {
            error!("{message}");
        });
    }

    pub(crate) fn start_scan_progress(&mut self) {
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

    pub(crate) fn start_replace_progress(&mut self, total: usize) {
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

    pub(crate) fn update_scan_progress(
        &mut self,
        visited_dirs: usize,
        discovered_csvs: usize,
        path: &Path,
    ) {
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

    pub(crate) fn update_replace_progress(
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

    pub(crate) fn finish_progress(&mut self) {
        if self.silent {
            return;
        }

        if let Some(bar) = self.progress_bar.take() {
            bar.finish_and_clear();
        }
    }
}
