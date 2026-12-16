use std::path::PathBuf;

use clap::{Args, Subcommand};

#[cfg(any(feature = "cli-dump-hir", feature = "cli-dump-air"))]
use super::optimization::OptimizationArgs;

#[derive(Args, Clone, Debug)]
pub struct DumpArgs {
    #[command(subcommand)]
    pub command: DumpCommand,
}

#[derive(Clone, Debug, Subcommand)]
pub enum DumpCommand {
    /// Print an ABC source map as JSON without executing its program.
    #[cfg(feature = "abc")]
    AbcMap {
        #[arg(value_name = "FILE")]
        file: PathBuf,
    },
    /// Show typed SSA before or after optional FIR optimizations.
    #[cfg(feature = "abc")]
    Fir(DumpFirArgs),
    #[cfg(feature = "cli-dump-ast")]
    Ast(DumpAstArgs),
    #[cfg(feature = "cli-dump-hir")]
    Hir(DumpHirArgs),
    #[cfg(feature = "cli-dump-air")]
    Air(DumpAirArgs),
}

#[cfg(feature = "cli-dump-ast")]
#[derive(Args, Clone, Debug)]
pub struct DumpAstArgs {
    #[arg(value_name = "FILE")]
    pub file: PathBuf,

    #[arg(long)]
    pub tokens: bool,

    #[arg(long)]
    pub spans: bool,

    #[arg(long)]
    pub diagnostics: bool,
}

#[cfg(feature = "cli-dump-hir")]
#[derive(Args, Clone, Debug)]
pub struct DumpHirArgs {
    #[command(flatten)]
    pub optimization: OptimizationArgs,

    #[arg(value_name = "INPUT")]
    pub input: Vec<PathBuf>,

    #[arg(long)]
    pub all: bool,

    #[arg(long)]
    pub symbols: bool,

    #[arg(long)]
    pub scopes: bool,

    #[arg(long = "source-map")]
    pub source_map: bool,

    #[arg(long)]
    pub spans: bool,

    #[arg(long)]
    pub diagnostics: bool,
}

#[cfg(feature = "cli-dump-air")]
#[derive(Args, Clone, Debug)]
pub struct DumpAirArgs {
    #[command(flatten)]
    pub optimization: OptimizationArgs,

    #[arg(value_name = "FILE")]
    pub file: PathBuf,

    #[arg(long)]
    pub flow: Option<String>,

    #[arg(long, value_name = "PATH")]
    pub output: Option<PathBuf>,
}

#[cfg(feature = "abc")]
#[derive(Args, Clone, Debug)]
pub struct DumpFirArgs {
    #[command(flatten)]
    pub optimization: OptimizationArgs,
    #[arg(value_name = "INPUT")]
    pub input: Vec<PathBuf>,
    #[arg(long)]
    pub all: bool,
    #[arg(long)]
    pub flow: Option<String>,
    /// Show optimized FIR before target expansion.
    #[arg(long)]
    pub optimized: bool,
    /// Number of ABC compiler workers.
    #[arg(long, value_name = "N")]
    pub jobs: Option<std::num::NonZeroUsize>,
}
