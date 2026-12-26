#[cfg(feature = "abc")]
pub mod abc;
#[cfg(feature = "cli-check")]
pub mod check;
#[cfg(any(
    feature = "cli-dump-ast",
    feature = "cli-dump-hir",
    feature = "cli-dump-air"
))]
pub mod dump;
pub mod global;
#[cfg(feature = "cli-graph")]
pub mod graph;
#[cfg(feature = "cli-lsp")]
pub mod lsp;
#[cfg(any(
    feature = "cli-check",
    feature = "cli-run",
    feature = "cli-dump-hir",
    feature = "cli-dump-air"
))]
pub mod optimization;
#[cfg(feature = "cli-pkg")]
pub mod pkg;
#[cfg(feature = "cli-repl")]
pub mod repl;
#[cfg(feature = "cli-run")]
pub mod run;
#[cfg(feature = "cli-pkg")]
pub mod std_library;
#[cfg(feature = "cli-watch")]
pub mod watch;

use clap::{Parser, Subcommand};

use self::global::GlobalOptions;

#[cfg(feature = "cli-check")]
use self::check::CheckArgs;
#[cfg(any(
    feature = "cli-dump-ast",
    feature = "cli-dump-hir",
    feature = "cli-dump-air"
))]
use self::dump::DumpArgs;
#[cfg(feature = "cli-graph")]
use self::graph::GraphArgs;
#[cfg(feature = "cli-lsp")]
use self::lsp::LspArgs;
#[cfg(feature = "cli-pkg")]
use self::pkg::PkgArgs;
#[cfg(feature = "cli-repl")]
use self::repl::ReplArgs;
#[cfg(feature = "cli-run")]
use self::run::RunArgs;
#[cfg(feature = "cli-watch")]
use self::watch::WatchArgs;

#[derive(Parser, Clone, Debug)]
#[command(name = "etas", version, about = "Etas language command line interface")]
pub struct CliArgs {
    #[command(flatten)]
    pub global: GlobalOptions,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Clone, Debug, Subcommand)]
pub enum Command {
    /// Show the live scheduler tasks, wait reasons, and ready queue of an Etas process.
    #[cfg(all(unix, any(feature = "cli-run", feature = "cli-resume")))]
    Debug {
        pid: u32,
        /// Print current OS mappings, RSS, and PSS from Linux procfs.
        #[cfg(target_os = "linux")]
        #[arg(long)]
        memory: bool,
    },
    #[cfg(feature = "cli-check")]
    Check(CheckArgs),
    #[cfg(any(
        feature = "cli-dump-ast",
        feature = "cli-dump-hir",
        feature = "cli-dump-air"
    ))]
    Dump(DumpArgs),
    #[cfg(feature = "cli-graph")]
    Graph(GraphArgs),
    #[cfg(feature = "cli-effects")]
    Effects(EffectsArgs),
    #[cfg(feature = "cli-policy")]
    Policy(PolicyArgs),
    #[cfg(feature = "cli-pkg")]
    Pkg(PkgArgs),
    #[cfg(feature = "cli-pkg")]
    Std(std_library::StdArgs),
    #[cfg(feature = "cli-run")]
    Run(RunArgs),
    /// Check and run each selected @test flow in a separate scope.
    #[cfg(feature = "cli-run")]
    Test(run::TestArgs),
    /// Check an application and save its prepared interpreter entry.
    #[cfg(feature = "cli-run")]
    Compile(run::CompileArgs),
    /// Launch a compiled application with the current workspace's runtime profile.
    #[cfg(feature = "cli-run")]
    Exec(run::ExecArgs),
    #[cfg(feature = "cli-replay")]
    Replay(ReplayArgs),
    #[cfg(feature = "cli-resume")]
    Resume(ResumeArgs),
    #[cfg(feature = "cli-watch")]
    Watch(WatchArgs),
    #[cfg(feature = "cli-repl")]
    Repl(ReplArgs),
    #[cfg(feature = "cli-lsp")]
    Lsp(LspArgs),
}

#[cfg(feature = "cli-effects")]
#[derive(clap::Args, Clone, Debug)]
pub struct EffectsArgs {
    #[arg(value_name = "FILE")]
    pub file: std::path::PathBuf,

    #[arg(long)]
    pub flow: Option<String>,
}

#[cfg(feature = "cli-policy")]
#[derive(clap::Args, Clone, Debug)]
pub struct PolicyArgs {
    #[arg(value_name = "FILE")]
    pub file: std::path::PathBuf,

    #[arg(long)]
    pub flow: Option<String>,
}

#[cfg(feature = "cli-replay")]
#[derive(clap::Args, Clone, Debug)]
pub struct ReplayArgs {
    #[arg(value_name = "TRACE")]
    pub trace: std::path::PathBuf,

    /// Read PTY bytes from the matching private recording.
    #[arg(long, value_name = "PATH")]
    pub pty_recording: Option<std::path::PathBuf>,

    #[arg(long)]
    pub until: Option<String>,
}

#[cfg(feature = "cli-resume")]
#[derive(clap::Args, Clone, Debug)]
pub struct ResumeArgs {
    #[cfg(feature = "abc")]
    #[command(flatten)]
    pub abc: abc::Runtime,

    /// Write a startup memory snapshot with checked-program and plan table estimates.
    #[arg(long, value_name = "PATH")]
    pub memory_profile_out: Option<std::path::PathBuf>,

    #[arg(long, value_name = "PATH")]
    pub trace_out: Option<std::path::PathBuf>,
    /// Checkpoint ID, or a procedure ID for --backend abc.
    #[arg(value_name = "CHECKPOINT_ID")]
    pub checkpoint_id: String,

    #[arg(long, value_name = "NAME")]
    pub profile: Option<String>,

    #[arg(long, value_name = "MODE", value_parser = ["json-schema", "output-tool"], help = "Typed output encoding for the OpenAI-compatible model adapter")]
    pub model_output_encoding: Option<String>,

    #[arg(long, value_name = "PATH")]
    pub runtime_config: Option<std::path::PathBuf>,

    #[arg(long, value_name = "PATH")]
    pub checkpoint_dir: Option<std::path::PathBuf>,

    #[arg(
        long,
        value_name = "PATH",
        help = "Private host-managed checkpoint replay-key directory (outside program workspaces)"
    )]
    pub checkpoint_key_dir: Option<std::path::PathBuf>,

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
}
