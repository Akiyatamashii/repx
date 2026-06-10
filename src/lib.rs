mod app;
mod cli;
pub mod backup;
pub mod config;
pub mod formats;
pub mod message;
pub mod processing;
pub mod util;

pub use app::run;
pub use cli::{Cli, Command, ConfigArgs, ConfigCommand};
pub use message::{error, i18n, logging};
pub use processing::{encoding, rules, scanner};
pub use rules::{apply_replacements, benchmark_load_rules, ReplaceRule};
pub use scanner::benchmark_collect_csv_files;
