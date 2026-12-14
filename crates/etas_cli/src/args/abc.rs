use clap::{Args, ValueEnum};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Engine {
    Interp,
    Auto,
    Jit,
}

#[derive(Args, Clone, Debug)]
pub struct Runtime {
    /// Use the ABC runtime. Omitting the backend selects the Etas interpreter.
    #[arg(long, value_parser = ["abc"])]
    pub backend: Option<String>,

    /// ABC execution engine (default auto).
    #[arg(long, value_enum, requires = "backend")]
    pub engine: Option<Engine>,

    /// Directory for SQLite Memory (default WORKSPACE/.etas/abc-runtime).
    #[arg(long, value_name = "PATH", requires = "backend")]
    pub data_dir: Option<PathBuf>,

    /// Require in-memory Memory. All ABC procedures now run in memory.
    #[arg(long, requires = "backend", conflicts_with = "data_dir")]
    pub volatile: bool,

    /// Write the final ABC execution result to a JSON file, even with --quiet.
    #[arg(long, value_name = "PATH", requires = "backend")]
    pub abc_report_out: Option<PathBuf>,

    /// Host policy for ABC. Console and Terminal require explicit grants.
    #[arg(long, value_name = "PATH", requires = "backend")]
    pub policy: Option<PathBuf>,
}
