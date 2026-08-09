use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "repx",
    version,
    about = "Batch string replacement tool for common text files"
)]
pub struct Cli {
    #[arg(value_name = "target-folder")]
    pub target_dir: Option<PathBuf>,

    #[arg(short, long)]
    pub debug: bool,

    #[arg(short = 'n', long = "dry-run")]
    pub dry_run: bool,

    #[arg(long)]
    pub bench: bool,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    Config(ConfigArgs),
}

#[derive(Args, Debug)]
pub struct ConfigArgs {
    #[command(subcommand)]
    pub command: Option<ConfigCommand>,
}

#[derive(Subcommand, Debug)]
pub enum ConfigCommand {
    Path { target_folder: PathBuf },
    Lang { lang: String },
}
