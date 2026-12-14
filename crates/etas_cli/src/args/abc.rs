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

    /// Persistent procedure store (default WORKSPACE/.etas/abc-runtime).
    #[arg(long, value_name = "PATH", requires = "backend")]
    pub data_dir: Option<PathBuf>,

    /// Execute in memory without a procedure journal or recovery.
    #[arg(long, requires = "backend", conflicts_with = "data_dir")]
    pub volatile: bool,

    /// Host policy for this ABC execution or resumption.
    /// Console access requires both "console": true and "retain_console_io": true.
    /// Input and output may be persisted in the procedure store.
    #[arg(long, value_name = "PATH", requires = "backend")]
    pub policy: Option<PathBuf>,
}
