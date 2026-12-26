#[cfg(feature = "abc")]
mod abc;
#[cfg(feature = "cli-check")]
pub mod check;
#[cfg(all(unix, any(feature = "cli-run", feature = "cli-resume")))]
mod debug;
#[cfg(feature = "cli-dump-air")]
pub mod dump_air;
#[cfg(feature = "cli-dump-ast")]
pub mod dump_ast;
#[cfg(feature = "cli-dump-hir")]
pub mod dump_hir;
#[cfg(feature = "cli-effects")]
pub mod effects;
#[cfg(feature = "component-frontend")]
mod frontend;
#[cfg(feature = "cli-graph")]
pub mod graph;
#[cfg(any(feature = "cli-run", feature = "cli-resume"))]
pub mod interpreter;
#[cfg(feature = "cli-lsp")]
pub mod lsp;
#[cfg(all(target_os = "linux", any(feature = "cli-run", feature = "cli-resume")))]
mod memory_map;
#[cfg(any(feature = "cli-run", feature = "cli-resume"))]
mod memory_profile;
#[cfg(feature = "cli-pkg")]
pub mod pkg;
#[cfg(feature = "cli-policy")]
pub mod policy;
#[cfg(feature = "cli-repl")]
pub mod repl;
#[cfg(feature = "cli-replay")]
pub mod replay;
#[cfg(feature = "cli-resume")]
pub mod resume;
#[cfg(feature = "cli-run")]
pub mod run;
#[cfg(feature = "cli-pkg")]
pub mod std_library;
#[cfg(feature = "cli-run")]
mod test;
#[cfg(feature = "cli-watch")]
pub mod watch;

use std::io::Write;

use etas_utils::{ProfileHandle, ProfileTreeRenderOptions, render_profile_tree_with_options};

use crate::{
    args::{CliArgs, Command},
    config,
    error::CliError,
    exit::CliExit,
    workspace,
};

#[cfg(any(
    feature = "cli-dump-ast",
    feature = "cli-dump-hir",
    feature = "cli-dump-air"
))]
use crate::args::dump::{DumpArgs, DumpCommand};

pub fn dispatch(
    args: CliArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<CliExit, CliError> {
    dispatch_with_lifecycle(
        args,
        stdout,
        stderr,
        #[cfg(any(feature = "cli-run", feature = "cli-resume"))]
        None,
    )
}

pub(crate) fn dispatch_with_lifecycle(
    args: CliArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    #[cfg(any(feature = "cli-run", feature = "cli-resume"))] lifecycle: Option<
        &interpreter::lifecycle::CommandLifecycle,
    >,
) -> Result<CliExit, CliError> {
    let command_name = command_name(&args.command);
    if command_name != "debug" {
        let workspace = workspace::resolve_workspace(&args.global)?;
        if let Some(config) = config::load_config(&args.global, &workspace)? {
            tracing::debug!(path = %config.path.display(), bytes = config.contents.len(), "loaded etas config");
        }
    }
    let profile = if args.global.profile_out.is_some() || args.global.profile_tree {
        ProfileHandle::enabled(command_name)
    } else {
        ProfileHandle::disabled()
    };
    let mut total_span = profile.span(format!("cli.{command_name}.total"), "cli");
    #[cfg(any(feature = "cli-run", feature = "cli-resume"))]
    if let (Some(owner), Some(path)) = (lifecycle, &args.global.profile_out) {
        owner.profile(path, profile.clone());
    }

    let result = match args.command {
        #[cfg(all(unix, any(feature = "cli-run", feature = "cli-resume")))]
        Command::Debug {
            pid,
            #[cfg(target_os = "linux")]
            memory,
        } => {
            #[cfg(target_os = "linux")]
            if memory {
                return memory_map::query(pid, stdout);
            }
            debug::query(pid, stdout)
        }
        #[cfg(feature = "cli-check")]
        Command::Check(command) => check::run(&args.global, command, &profile, stdout, stderr),
        #[cfg(any(
            feature = "cli-dump-ast",
            feature = "cli-dump-hir",
            feature = "cli-dump-air"
        ))]
        Command::Dump(command) => dispatch_dump(
            &args.global,
            command,
            #[cfg(feature = "abc")]
            &profile,
            stdout,
            stderr,
        ),
        #[cfg(feature = "cli-graph")]
        Command::Graph(command) => graph::run(&args.global, command, stdout, stderr),
        #[cfg(feature = "cli-effects")]
        Command::Effects(command) => effects::run(&args.global, command, &profile, stdout, stderr),
        #[cfg(feature = "cli-policy")]
        Command::Policy(command) => policy::run(&args.global, command, stdout, stderr),
        #[cfg(feature = "cli-pkg")]
        Command::Pkg(command) => pkg::run(&args.global, command, &profile, stdout, stderr),
        #[cfg(feature = "cli-pkg")]
        Command::Std(command) => std_library::run(&args.global, command, &profile, stdout),
        #[cfg(feature = "abc")]
        Command::Compile(command)
            if command.target.is_some()
                || command.profile_generate
                || command.profile_use.is_some() =>
        {
            abc::dispatch(
                &args.global,
                abc::Request::Compile(&command),
                &profile,
                stdout,
                stderr,
            )
        }
        #[cfg(feature = "cli-run")]
        Command::Compile(command) => run::compile(&args.global, command, &profile, stdout, stderr),
        #[cfg(feature = "abc")]
        Command::Exec(command) if command.abc.backend.is_some() => abc::dispatch(
            &args.global,
            abc::Request::Exec(&command),
            &profile,
            stdout,
            stderr,
        ),
        #[cfg(feature = "cli-run")]
        Command::Exec(command) => {
            run::exec(&args.global, command, &profile, lifecycle, stdout, stderr)
        }
        #[cfg(feature = "abc")]
        Command::Run(command) if command.abc.backend.is_some() => abc::dispatch(
            &args.global,
            abc::Request::Run(&command),
            &profile,
            stdout,
            stderr,
        ),
        #[cfg(feature = "cli-run")]
        Command::Run(command) => {
            run::run(&args.global, command, &profile, lifecycle, stdout, stderr)
        }
        #[cfg(feature = "cli-run")]
        Command::Test(command) => {
            test::run(&args.global, command, &profile, lifecycle, stdout, stderr)
        }
        #[cfg(feature = "cli-replay")]
        Command::Replay(command) => replay::run(&args.global, command, stdout, stderr),
        #[cfg(feature = "abc")]
        Command::Resume(command) if command.abc.backend.is_some() => abc::dispatch(
            &args.global,
            abc::Request::Resume(&command),
            &profile,
            stdout,
            stderr,
        ),
        #[cfg(feature = "cli-resume")]
        Command::Resume(command) => {
            resume::run(&args.global, command, &profile, lifecycle, stdout, stderr)
        }
        #[cfg(feature = "cli-watch")]
        Command::Watch(command) => watch::run(&args.global, command, stdout, stderr),
        #[cfg(feature = "cli-repl")]
        Command::Repl(command) => repl::run(&args.global, command, stdout, stderr),
        #[cfg(feature = "cli-lsp")]
        Command::Lsp(command) => lsp::run(&args.global, command, stdout, stderr),
    };

    let status = result
        .as_ref()
        .map_or("error", |exit| exit.profile_status());
    #[cfg(any(feature = "cli-run", feature = "cli-resume"))]
    let status = lifecycle.map_or(status, |owner| owner.status(result.as_ref().ok().copied()));
    total_span.finish(match status {
        "ok" | "waiting" => etas_utils::ProfileSpanStatus::Ok,
        "cancelled" => etas_utils::ProfileSpanStatus::Cancelled,
        "forced" => etas_utils::ProfileSpanStatus::Forced,
        _ => etas_utils::ProfileSpanStatus::Error,
    });
    let report = profile.finish_report(status);
    if let Some(path) = &args.global.profile_out
        && let Some(report) = &report
    {
        #[cfg(any(feature = "cli-run", feature = "cli-resume"))]
        if lifecycle.is_none() {
            interpreter::lifecycle::write_artifact(
                None,
                path,
                serde_json::to_vec_pretty(report)
                    .map_err(|e| CliError::RuntimeState(e.to_string()))?,
            )?;
        }
        #[cfg(not(any(feature = "cli-run", feature = "cli-resume")))]
        etas_utils::write_profile_report(path, report).map_err(|source| CliError::Io {
            path: path.clone(),
            source,
        })?;
    }
    if args.global.profile_tree
        && let Some(report) = &report
    {
        write!(
            stderr,
            "{}",
            render_profile_tree_with_options(
                report,
                ProfileTreeRenderOptions {
                    include_detail: args.global.profile_detail,
                    include_pass_timing: args.global.profile_pass_timing,
                },
            )
        )
        .map_err(|source| CliError::Io {
            path: "<stderr>".into(),
            source,
        })?;
    }
    result
}

fn command_name(command: &Command) -> &'static str {
    match command {
        #[cfg(all(unix, any(feature = "cli-run", feature = "cli-resume")))]
        Command::Debug { .. } => "debug",
        #[cfg(feature = "cli-check")]
        Command::Check(_) => "check",
        #[cfg(any(
            feature = "cli-dump-ast",
            feature = "cli-dump-hir",
            feature = "cli-dump-air"
        ))]
        Command::Dump(_) => "dump",
        #[cfg(feature = "cli-graph")]
        Command::Graph(_) => "graph",
        #[cfg(feature = "cli-effects")]
        Command::Effects(_) => "effects",
        #[cfg(feature = "cli-policy")]
        Command::Policy(_) => "policy",
        #[cfg(feature = "cli-pkg")]
        Command::Pkg(_) => "pkg",
        #[cfg(feature = "cli-pkg")]
        Command::Std(_) => "std",
        #[cfg(feature = "cli-run")]
        Command::Run(_) => "run",
        #[cfg(feature = "cli-run")]
        Command::Test(_) => "test",
        #[cfg(feature = "cli-run")]
        Command::Compile(_) => "compile",
        #[cfg(feature = "cli-run")]
        Command::Exec(_) => "exec",
        #[cfg(feature = "cli-replay")]
        Command::Replay(_) => "replay",
        #[cfg(feature = "cli-resume")]
        Command::Resume(_) => "resume",
        #[cfg(feature = "cli-watch")]
        Command::Watch(_) => "watch",
        #[cfg(feature = "cli-repl")]
        Command::Repl(_) => "repl",
        #[cfg(feature = "cli-lsp")]
        Command::Lsp(_) => "lsp",
    }
}

#[cfg(any(
    feature = "cli-dump-ast",
    feature = "cli-dump-hir",
    feature = "cli-dump-air"
))]
fn dispatch_dump(
    global: &crate::args::global::GlobalOptions,
    args: DumpArgs,
    #[cfg(feature = "abc")] profile: &ProfileHandle,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<CliExit, CliError> {
    match args.command {
        #[cfg(feature = "cli-dump-ast")]
        DumpCommand::Ast(command) => dump_ast::run(global, command, stdout, stderr),
        #[cfg(feature = "cli-dump-hir")]
        DumpCommand::Hir(command) => dump_hir::run(global, command, stdout, stderr),
        #[cfg(feature = "abc")]
        DumpCommand::AbcMap { file } => abc::dispatch(
            global,
            abc::Request::DumpMap(&file),
            profile,
            stdout,
            stderr,
        ),
        #[cfg(feature = "abc")]
        DumpCommand::Fir(command) => abc::dispatch(
            global,
            abc::Request::Dump(&command),
            profile,
            stdout,
            stderr,
        ),
        #[cfg(feature = "cli-dump-air")]
        DumpCommand::Air(command) => dump_air::run(global, command, stdout, stderr),
    }
}

#[cfg(any(
    feature = "cli-dump-air",
    feature = "cli-graph",
    feature = "cli-policy",
    feature = "cli-repl",
    feature = "cli-lsp",
))]
fn unsupported(command: &'static str, reason: &'static str) -> CliError {
    CliError::Unsupported { command, reason }
}
