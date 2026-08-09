mod app;
pub mod backup;
mod cli;
pub mod config;
pub mod formats;
pub mod message;
pub mod processing;
pub mod util;

pub use app::run;
pub use cli::{Cli, Command, ConfigArgs, ConfigCommand};
pub use message::{error, i18n, logging};
pub use processing::{encoding, rules, scanner};
pub use rules::{
    ReplaceRule, ReplacementEngine, apply_replacements, benchmark_load_rules,
    try_apply_replacements,
};
pub use scanner::{benchmark_collect_csv_files, benchmark_collect_files};
