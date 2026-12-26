use std::path::PathBuf;

use clap::Args;

use super::optimization::OptimizationArgs;

#[derive(Args, Clone, Debug)]
pub struct RunArgs {
    #[cfg(feature = "abc")]
    #[command(flatten)]
    pub abc: super::abc::Runtime,

    /// Number of ABC compiler workers.
    #[cfg(feature = "abc")]
    #[arg(long, value_name = "N", requires = "backend")]
    pub jobs: Option<std::num::NonZeroUsize>,

    #[command(flatten)]
    pub optimization: OptimizationArgs,

    #[arg(value_name = "INPUT")]
    pub input: Vec<PathBuf>,

    #[arg(long)]
    pub all: bool,

    #[arg(long)]
    pub flow: Option<String>,

    #[command(flatten)]
    pub runtime: ExecutionArgs,
}

#[derive(Args, Clone, Debug)]
pub struct TestArgs {
    #[cfg(feature = "abc")]
    #[command(flatten)]
    pub abc: super::abc::Runtime,

    #[command(flatten)]
    pub optimization: OptimizationArgs,

    #[arg(value_name = "INPUT")]
    pub input: Option<PathBuf>,

    /// Check entries and list qualified names without executing any test.
    #[arg(long)]
    pub list: bool,

    /// Select tests whose qualified name contains this string.
    #[arg(long, value_name = "NAME")]
    pub filter: Option<String>,

    #[command(flatten)]
    pub runtime: ExecutionArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ExecArgs {
    #[cfg(feature = "abc")]
    #[command(flatten)]
    pub abc: super::abc::Runtime,

    #[arg(value_name = "ARTIFACT")]
    pub artifact: PathBuf,
    /// BLAKE3 digest from a trusted publisher, for artifacts built outside this user's installation.
    #[arg(long, value_name = "HASH")]
    pub digest: Option<String>,
    #[command(flatten)]
    pub runtime: ExecutionArgs,
}

#[derive(Args, Clone, Debug)]
pub struct CompileArgs {
    /// Emit ABC and its manifest instead of an interpreter application.
    #[cfg(feature = "abc")]
    #[arg(long, value_parser = ["abc"])]
    pub target: Option<String>,
    /// Emit a training ABC artifact. A successful exec writes ARTIFACT.prof.
    #[cfg(feature = "abc")]
    #[arg(long, conflicts_with = "profile_use")]
    pub profile_generate: bool,
    /// Guide ABC optimization with a matching training run.
    #[cfg(feature = "abc")]
    #[arg(long, value_name = "PROFILE")]
    pub profile_use: Option<PathBuf>,
    /// Number of ABC compiler workers.
    #[cfg(feature = "abc")]
    #[arg(long, value_name = "N", requires = "target")]
    pub jobs: Option<std::num::NonZeroUsize>,

    #[command(flatten)]
    pub optimization: OptimizationArgs,
    #[arg(value_name = "INPUT")]
    pub input: Vec<PathBuf>,
    #[arg(long)]
    pub all: bool,
    #[arg(long)]
    pub flow: Option<String>,
    #[arg(short = 'o', long = "output", value_name = "ARTIFACT")]
    pub output: PathBuf,
}

#[derive(Args, Clone, Debug)]
pub struct ExecutionArgs {
    /// Write a startup memory snapshot with checked-program and plan table estimates.
    #[arg(long, value_name = "PATH")]
    pub memory_profile_out: Option<std::path::PathBuf>,

    #[arg(long)]
    pub dry_run: bool,

    #[arg(long)]
    pub allow_effects: bool,

    #[arg(long, value_name = "NAME")]
    pub profile: Option<String>,

    #[arg(long, value_name = "PATH")]
    pub runtime_config: Option<PathBuf>,

    #[arg(long)]
    pub print_runtime_profile: bool,

    #[arg(long, value_name = "MODE", value_parser = ["json-schema", "output-tool"], help = "Typed output encoding for the OpenAI-compatible model adapter")]
    pub model_output_encoding: Option<String>,

    #[arg(long = "allow-net", value_name = "HOST:PORT")]
    pub allow_net: Vec<String>,

    #[arg(long = "args", value_name = "ARG", num_args = 0.., allow_hyphen_values = true)]
    pub program_args: Vec<String>,

    #[arg(long, value_name = "PATH")]
    pub trace_out: Option<PathBuf>,

    /// Record raw PTY input and output in a new private file for replay.
    #[arg(long, value_name = "PATH")]
    pub pty_recording: Option<PathBuf>,

    #[arg(long, value_name = "PATH")]
    pub checkpoint_dir: Option<PathBuf>,

    #[arg(
        long,
        value_name = "PATH",
        help = "Private host-managed checkpoint replay-key directory (outside program workspaces)"
    )]
    pub checkpoint_key_dir: Option<PathBuf>,

    #[arg(
        long,
        value_name = "DEPTH",
        help = "Maximum heap-backed interpreter call depth (1..=65536)"
    )]
    pub max_call_depth: Option<u32>,

    #[arg(
        long,
        value_name = "ROUNDS",
        help = "Maximum model tool-call rounds per inference (1..=4096)"
    )]
    pub max_tool_rounds: Option<u32>,

    #[arg(
        long,
        value_name = "N|auto",
        help = "CPU worker threads for eligible pure tasks (default: 1)"
    )]
    pub cpu_threads: Option<String>,

    #[arg(long, help = "Cumulative input and output token budget for the run")]
    pub budget_tokens: Option<u64>,

    #[arg(long, help = "Maximum output tokens per model request")]
    pub max_output_tokens: Option<u64>,

    #[arg(long, help = "Maximum input plus output tokens per model request")]
    pub max_context_tokens: Option<u64>,

    #[arg(long)]
    pub budget_cost: Option<String>,

    #[arg(long)]
    pub budget_time: Option<String>,
}
