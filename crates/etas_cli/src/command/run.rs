use std::{io::Write, path::PathBuf};

use etas_core::{Diagnostic, DiagnosticCode, EffectDiagnosticCode};
use etas_interpreter::api::{SettledRunResult as RunResult, codec};
use etas_utils::ProfileHandle;

use crate::{
    args::{
        global::GlobalOptions,
        run::{CompileArgs, ExecArgs, ExecutionArgs, RunArgs},
    },
    error::CliError,
    exit::CliExit,
};

pub(crate) fn run(
    global: &GlobalOptions,
    args: RunArgs,
    profile: &ProfileHandle,
    lifecycle: Option<&super::interpreter::lifecycle::CommandLifecycle>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<CliExit, CliError> {
    let optimization_level = args.optimization.level().map_err(CliError::InvalidUsage)?;
    let flow = args.flow.clone().unwrap_or_else(|| "main".to_owned());
    let project_inputs = if args.input.is_empty() {
        vec![
            global
                .workspace
                .clone()
                .unwrap_or_else(|| std::path::PathBuf::from(".")),
        ]
    } else {
        args.input.clone()
    };
    let project_inputs = project_inputs
        .into_iter()
        .map(|path| std::fs::canonicalize(&path).map_err(|source| CliError::Io { path, source }))
        .collect::<Result<Vec<_>, _>>()?;
    let input = RunInput::Source {
        all: args.all,
        optimization_level,
    };
    execute(
        global,
        args.runtime,
        profile,
        lifecycle,
        stdout,
        stderr,
        flow,
        project_inputs,
        input,
    )
}

pub(super) enum RunInput<'a> {
    Source {
        all: bool,
        optimization_level: u8,
    },
    Artifact(
        super::interpreter::CompiledRunInput,
        Option<super::interpreter::CheckpointArtifact>,
    ),
    Test(
        super::interpreter::CompiledRunInput,
        &'a mut Vec<etas_core::Span>,
    ),
}

pub(crate) fn compile(
    global: &GlobalOptions,
    args: CompileArgs,
    profile: &ProfileHandle,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<CliExit, CliError> {
    use etas_driver::compile::application::{self, ApplicationBuild};
    require_installed_std(global)?;
    let options = super::frontend::base_driver_options(global, profile)
        .with_optimization_level(args.optimization.level().map_err(CliError::InvalidUsage)?)
        .map_err(super::frontend::driver_error)?;
    let paths = if args.input.is_empty() {
        vec![global.workspace.clone().unwrap_or_else(|| ".".into())]
    } else {
        args.input
    };
    let request = etas_driver::LoadProjectRequest {
        paths,
        all: args.all,
        entry_policy: etas_frontend::EntryPolicy::Runnable,
        flow: Some(args.flow.unwrap_or_else(|| "main".into())),
        bin: None,
        source_dependency_mode: etas_driver::SourceDependencyMode::MetadataOnly,
    };
    match application::compile(
        options,
        request,
        global.sysroot.as_deref(),
        env!("ETAS_EXECUTABLE_BUILD_ID"),
        &args.output,
        etas_interpreter::encode_runnable_entry,
    )
    .map_err(super::frontend::driver_error)?
    {
        ApplicationBuild::Ready { digest, reused } => {
            let result = if matches!(
                global.format,
                crate::args::global::OutputFormat::Json | crate::args::global::OutputFormat::Jsonl
            ) {
                serde_json::json!({"command":"compile","artifact":args.output,"digest":digest,"reused":reused}).to_string()
            } else {
                format!(
                    "{} {} (blake3:{digest})",
                    if reused { "up to date" } else { "compiled" },
                    args.output.display()
                )
            };
            writeln!(stdout, "{result}").map_err(|source| CliError::Io {
                path: "<stdout>".into(),
                source,
            })?;
            Ok(CliExit::Success)
        }
        ApplicationBuild::Diagnostics(entry) => {
            super::interpreter::render_diagnostics(
                global,
                stderr,
                &entry.sources,
                &entry.diagnostics,
            )?;
            Ok(CliExit::Diagnostics)
        }
    }
}

fn require_installed_std(global: &GlobalOptions) -> Result<(), CliError> {
    if !matches!(
        global.std_provider,
        crate::args::global::StdProviderChoice::Artifact
    ) {
        return Err(CliError::InvalidUsage(
            "compiled applications require the installed SDK".into(),
        ));
    }
    Ok(())
}

pub(crate) fn exec(
    global: &GlobalOptions,
    args: ExecArgs,
    profile: &ProfileHandle,
    lifecycle: Option<&super::interpreter::lifecycle::CommandLifecycle>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<CliExit, CliError> {
    require_installed_std(global)?;
    let loaded = etas_driver::compile::application::load_with_layout(
        &args.artifact,
        env!("ETAS_EXECUTABLE_BUILD_ID"),
        global.sysroot.as_deref(),
        args.digest.as_deref(),
        profile,
        Some(etas_interpreter::METHOD_LAYOUT_FORMAT),
    )
    .map_err(super::frontend::driver_error)?;
    let artifact = if args.runtime.checkpoint_dir.is_some() {
        let path = std::fs::canonicalize(&args.artifact).map_err(|source| CliError::Io {
            path: args.artifact.clone(),
            source,
        })?;
        Some(super::interpreter::CheckpointArtifact {
            path,
            digest: loaded.digest.to_hex().to_string(),
        })
    } else {
        None
    };
    let inputs = vec![
        global
            .workspace
            .clone()
            .unwrap_or_else(|| PathBuf::from(".")),
    ];
    execute(
        global,
        args.runtime,
        profile,
        lifecycle,
        stdout,
        stderr,
        loaded.flow,
        inputs,
        RunInput::Artifact(loaded.entry.into(), artifact),
    )
}

pub(super) fn execute(
    global: &GlobalOptions,
    args: ExecutionArgs,
    profile: &ProfileHandle,
    lifecycle: Option<&super::interpreter::lifecycle::CommandLifecycle>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    flow: String,
    project_inputs: Vec<PathBuf>,
    input: RunInput<'_>,
) -> Result<CliExit, CliError> {
    validate_run_args(&args)?;
    let host_config =
        super::interpreter::runtime_config_for_run(super::interpreter::RuntimeConfigRequest {
            inputs: &project_inputs,
            flow: Some(&flow),
            requested_profile: args.profile.as_deref(),
            runtime_config: args.runtime_config.as_deref(),
            allow_net: &args.allow_net,
            max_call_depth: args.max_call_depth,
            max_tool_rounds: args.max_tool_rounds,
            cpu_threads: args.cpu_threads.as_deref(),
            model_output_encoding: args.model_output_encoding.as_deref(),
        })?;
    if args.print_runtime_profile {
        writeln!(
            stdout,
            "{}",
            serde_json::to_string_pretty(&host_config.runtime_profile_json())
                .expect("runtime profile json serializes")
        )
        .map_err(|source| CliError::Io {
            path: std::path::PathBuf::from("<stdout>"),
            source,
        })?;
        return Ok(CliExit::Success);
    }
    let mut test_sites = None;
    let (mut compiled, all, command, artifact) = match input {
        RunInput::Test(compiled, sites) => {
            test_sites = Some(sites);
            (compiled, false, "test", None)
        }
        RunInput::Artifact(compiled, artifact) => (compiled, false, "exec", artifact),
        RunInput::Source {
            all,
            optimization_level,
        } => (
            super::interpreter::compile_project(
                global,
                profile,
                project_inputs.clone(),
                all,
                Some(flow.clone()),
                optimization_level,
                host_config.compiler_config().filter(|_| !args.dry_run),
                args.checkpoint_dir.is_none(),
            )?,
            all,
            "run",
            None,
        ),
    };
    let plan = compiled.prepare_runtime()?;
    let has_compile_error = super::interpreter::has_error(&compiled.diagnostics);
    let visible_compile_diagnostics = visible_run_diagnostics(global, &compiled.diagnostics);
    super::interpreter::render_diagnostics(
        global,
        stderr,
        &compiled.sources,
        if has_compile_error {
            &compiled.diagnostics
        } else {
            &visible_compile_diagnostics
        },
    )?;
    if has_compile_error {
        render_compile_summary(global, stdout, &compiled)?;
        return Ok(CliExit::Diagnostics);
    }
    let Some(plan) = plan else {
        render_compile_summary(global, stdout, &compiled)?;
        return Ok(CliExit::Diagnostics);
    };

    let replay_keys = super::interpreter::replay_key_provider(
        args.checkpoint_key_dir.as_deref(),
        args.checkpoint_dir.is_some(),
    )?;
    let journal = super::interpreter::lifecycle::EventJournal::for_output(
        global.format,
        args.trace_out.is_some(),
        args.memory_profile_out.clone(),
    )?;
    let result = super::interpreter::run_runtime(
        &plan,
        super::interpreter::RunRequest {
            journal: journal.clone(),
            replay_key_provider: replay_keys.clone(),
            pty_recording: args.pty_recording.clone(),
            dry_run: args.dry_run,
            allow_effects: args.allow_effects,
            budget_overrides: run_budget_overrides(&args)?,
            program_args: args.program_args.clone(),
            definitions: compiled.definitions.clone(),
            compiler: compiled.compiler.clone(),
        },
        host_config.clone(),
        profile,
        lifecycle,
    )?;
    let result = match result {
        super::interpreter::lifecycle::ControlledRun::Finished(result) => result,
        super::interpreter::lifecycle::ControlledRun::Forced(report) => {
            if let Some(path) = &args.trace_out {
                super::interpreter::lifecycle::save_trace(
                    lifecycle,
                    path,
                    report.json().into(),
                    journal.clone(),
                )?;
            }
            return report.render(global.format, stdout, stderr);
        }
    };
    if let Some(sites) = test_sites {
        // A test's error payload and runtime journal may contain private values.
        // Return only source coordinates after the scope has settled.
        for diagnostic in result
            .diagnostics
            .iter()
            .filter(|d| d.severity == etas_core::Severity::Error)
        {
            sites.push(diagnostic.primary.span);
            sites.extend(diagnostic.labels.iter().map(|label| label.span));
        }
        return Ok(super::interpreter::lifecycle::result_exit(&result));
    }
    let source_paths = compiled
        .sources
        .iter()
        .map(|(path, _)| path.clone())
        .collect::<Vec<_>>();
    let report = journal.settled_report(command, &source_paths, &flow, &result, global.format)?;
    if let Some(path) = &args.trace_out {
        super::interpreter::lifecycle::save_trace(
            lifecycle,
            path,
            report.clone(),
            journal.clone(),
        )?;
    }
    if let Some(dir) = &args.checkpoint_dir {
        let runtime_profile = host_config.runtime_profile_json();
        super::interpreter::CheckpointFiles {
            artifact: artifact.as_ref(),
            directory: dir,
            keys: replay_keys.as_ref(),
            lifecycle,
        }
        .write(
            &project_inputs,
            all,
            &flow,
            &result,
            &runtime_profile,
            plan.runtime_program().optimization_level,
        )?;
    }

    super::interpreter::render_diagnostics(global, stderr, &compiled.sources, &result.diagnostics)?;
    super::interpreter::lifecycle::render_cancellation(global, &result, stderr)?;

    let uses_console = plan.runtime_program().entry_uses_console(plan.entry.item);
    render_run_result(
        global,
        stdout,
        &compiled,
        uses_console,
        &result,
        report,
        &journal,
    )?;

    Ok(super::interpreter::lifecycle::result_exit(&result))
}

fn validate_run_args(args: &ExecutionArgs) -> Result<(), CliError> {
    if args.pty_recording.is_some() && args.pty_recording == args.trace_out {
        return Err(CliError::InvalidUsage(
            "the private PTY recording and public trace require separate files".into(),
        ));
    }
    if args.dry_run && args.allow_effects {
        return Err(CliError::InvalidUsage(
            "`etas run --dry-run` cannot be combined with `--allow-effects`".to_owned(),
        ));
    }
    Ok(())
}

fn run_budget_overrides(
    args: &ExecutionArgs,
) -> Result<super::interpreter::RunBudgetOverrides, CliError> {
    Ok(super::interpreter::RunBudgetOverrides {
        tokens: args.budget_tokens,
        max_output_tokens: args.max_output_tokens,
        max_context_tokens: args.max_context_tokens,
        cost: args
            .budget_cost
            .as_deref()
            .map(parse_cost_budget)
            .transpose()?,
        time: args
            .budget_time
            .as_deref()
            .map(parse_time_budget)
            .transpose()?,
    })
}

fn parse_time_budget(value: &str) -> Result<u64, CliError> {
    if let Some(milliseconds) = value.strip_suffix("ms") {
        return parse_u64(milliseconds, "--budget-time");
    }
    if let Some(seconds) = value.strip_suffix('s') {
        return parse_u64(seconds, "--budget-time").and_then(|seconds| {
            seconds.checked_mul(1000).ok_or_else(|| {
                CliError::InvalidUsage("`--budget-time` value is too large".to_owned())
            })
        });
    }
    parse_u64(value, "--budget-time")
}

fn parse_cost_budget(value: &str) -> Result<(u128, String), CliError> {
    let (currency, amount) = value.split_once(':').unwrap_or(("USD", value));
    if currency.is_empty() {
        return Err(CliError::InvalidUsage(
            "`--budget-cost` currency must not be empty".to_owned(),
        ));
    }
    let amount = amount.replace('_', "").parse::<u128>().map_err(|_| {
        CliError::InvalidUsage(
            "`--budget-cost` must be an integer micro-unit amount or CURRENCY:AMOUNT".to_owned(),
        )
    })?;
    Ok((amount, currency.to_owned()))
}

fn parse_u64(value: &str, flag: &str) -> Result<u64, CliError> {
    value
        .replace('_', "")
        .parse::<u64>()
        .map_err(|_| CliError::InvalidUsage(format!("`{flag}` must be a non-negative integer")))
}

fn visible_run_diagnostics(global: &GlobalOptions, diagnostics: &[Diagnostic]) -> Vec<Diagnostic> {
    if global.verbose > 0 {
        return diagnostics.to_vec();
    }

    diagnostics
        .iter()
        .filter(|diagnostic| !is_phase1_runtime_readiness_warning(diagnostic))
        .cloned()
        .collect()
}

fn is_phase1_runtime_readiness_warning(diagnostic: &Diagnostic) -> bool {
    matches!(
        diagnostic.code,
        DiagnosticCode::Effect(EffectDiagnosticCode::RuntimeRequiredInPhase1)
    )
}

fn render_compile_summary(
    global: &GlobalOptions,
    stdout: &mut dyn Write,
    compiled: &super::interpreter::CompiledRunInput,
) -> Result<(), CliError> {
    match global.format {
        crate::args::global::OutputFormat::Json => {
            writeln!(
                stdout,
                "{}",
                serde_json::json!({
                    "command": "run",
                    "diagnostics": super::interpreter::diagnostics_json(&compiled.diagnostics, &compiled.sources),
                })
            )
            .map_err(|source| CliError::Io {
                path: "<stdout>".into(),
                source,
            })?;
        }
        crate::args::global::OutputFormat::Jsonl => {
            for diagnostic in &compiled.diagnostics {
                let Some(diagnostic_json) =
                    super::interpreter::diagnostic_json(diagnostic, &compiled.sources)
                else {
                    continue;
                };
                writeln!(
                    stdout,
                    "{}",
                    serde_json::json!({
                        "type": "diagnostic",
                        "diagnostic": diagnostic_json,
                    })
                )
                .map_err(|source| CliError::Io {
                    path: "<stdout>".into(),
                    source,
                })?;
            }
        }
        crate::args::global::OutputFormat::Human | crate::args::global::OutputFormat::Text => {}
        other => {
            return Err(CliError::InvalidUsage(format!(
                "`--format {other:?}` is not valid for `etas run`"
            )));
        }
    }
    Ok(())
}

fn render_run_result(
    global: &GlobalOptions,
    stdout: &mut dyn Write,
    compiled: &super::interpreter::CompiledRunInput,
    uses_console: bool,
    result: &RunResult,
    report: std::sync::Arc<codec::JsonDocument>,
    journal: &super::interpreter::lifecycle::EventJournal,
) -> Result<(), CliError> {
    match global.format {
        crate::args::global::OutputFormat::Json => {
            journal.print_report(stdout, &report)?;
        }
        crate::args::global::OutputFormat::Jsonl => {
            for diagnostic in &result.diagnostics {
                let Some(diagnostic_json) =
                    super::interpreter::diagnostic_json(diagnostic, &compiled.sources)
                else {
                    continue;
                };
                writeln!(
                    stdout,
                    "{}",
                    serde_json::json!({
                        "type": "diagnostic",
                        "diagnostic": diagnostic_json,
                    })
                )
                .map_err(|source| CliError::Io {
                    path: "<stdout>".into(),
                    source,
                })?;
            }
            let line = codec::JsonDocument::from(serde_json::json!({
                "type": "run_result", "value": null,
                "events": journal.count(), "checkpoints": result.checkpoints.len(),
                "outcome": null, "termination": null,
            }));
            journal.print_summary(stdout, &line, &report)?;
        }
        crate::args::global::OutputFormat::Human | crate::args::global::OutputFormat::Text => {
            if !global.quiet && !uses_console {
                super::interpreter::lifecycle::write_return_value(
                    stdout,
                    "run value: ",
                    result.value(),
                )?;
                writeln!(
                    stdout,
                    "events: {}, checkpoints: {}",
                    journal.count(),
                    result.checkpoints.len()
                )
                .map_err(|source| CliError::Io {
                    path: "<stdout>".into(),
                    source,
                })?;
            }
        }
        other => {
            return Err(CliError::InvalidUsage(format!(
                "`--format {other:?}` is not valid for `etas run`"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_time_budget_accepts_milliseconds_and_seconds() {
        assert_eq!(parse_time_budget("250").unwrap(), 250);
        assert_eq!(parse_time_budget("250ms").unwrap(), 250);
        assert_eq!(parse_time_budget("2s").unwrap(), 2000);
    }

    #[test]
    fn parse_cost_budget_defaults_to_usd_micro_units() {
        assert_eq!(
            parse_cost_budget("1_500").unwrap(),
            (1500, "USD".to_owned())
        );
        assert_eq!(
            parse_cost_budget("EUR:2500").unwrap(),
            (2500, "EUR".to_owned())
        );
    }
}
