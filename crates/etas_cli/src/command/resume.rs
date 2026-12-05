use std::io::Write;

use etas_core::{Diagnostic, DiagnosticCode, EffectDiagnosticCode};
use etas_interpreter::api::codec;
use etas_utils::ProfileHandle;

use crate::{
    args::{ResumeArgs, global::GlobalOptions},
    error::CliError,
    exit::CliExit,
};

pub(crate) fn run(
    global: &GlobalOptions,
    args: ResumeArgs,
    profile: &ProfileHandle,
    lifecycle: Option<&super::interpreter::lifecycle::CommandLifecycle>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<CliExit, CliError> {
    let checkpoint_dir = args
        .checkpoint_dir
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let checkpoint_id = args
        .checkpoint_id
        .parse::<u32>()
        .map_err(|_| CliError::InvalidUsage("checkpoint id must be a numeric id".to_owned()))?;
    let checkpoint_path = super::interpreter::checkpoint_path(&checkpoint_dir, checkpoint_id);
    let (checkpoint_json, replay_keys) = super::interpreter::checkpoint_file::read(
        &checkpoint_path,
        args.checkpoint_key_dir.as_deref(),
    )?;
    use super::interpreter::{
        ARTIFACT_CHECKPOINT_SCHEMA, CLI_CHECKPOINT_SCHEMA, CheckpointArtifact,
    };
    let artifact = match checkpoint_json
        .get("cli_schema")
        .and_then(serde_json::Value::as_str)
    {
        Some(CLI_CHECKPOINT_SCHEMA) => None,
        Some(ARTIFACT_CHECKPOINT_SCHEMA) => {
            let application = checkpoint_json.get("application").ok_or_else(|| {
                CliError::InvalidUsage("checkpoint is missing its application reference".into())
            })?;
            Some(
                serde_json::from_value::<CheckpointArtifact>(application.clone()).map_err(|e| {
                    CliError::InvalidUsage(format!("invalid checkpoint application reference: {e}"))
                })?,
            )
        }
        _ => {
            return Err(CliError::InvalidUsage(
                "unsupported CLI checkpoint schema; recreate the checkpoint with the current CLI"
                    .into(),
            ));
        }
    };
    let (source_paths, flow) = codec::sources_and_flow_from_checkpoint_json(&checkpoint_json)
        .map_err(|error| CliError::InvalidUsage(error.to_string()))?;
    let source_load_all = checkpoint_json
        .get("source_load_all")
        .and_then(serde_json::Value::as_bool)
        .ok_or_else(|| {
            CliError::InvalidUsage("checkpoint artifact is missing source-load scope".to_owned())
        })?;
    let optimization_level = checkpoint_json
        .get("optimization_level")
        .and_then(serde_json::Value::as_u64)
        .and_then(|level| u8::try_from(level).ok())
        .ok_or_else(|| {
            CliError::InvalidUsage(
                "checkpoint artifact is missing a valid optimization level".to_owned(),
            )
        })?;
    let checkpoint_profile = checkpoint_json.get("runtime_profile").ok_or_else(|| {
        CliError::InvalidUsage("checkpoint artifact is missing runtime profile metadata".to_owned())
    })?;
    let checkpoint_profile_name = checkpoint_profile
        .get("profile")
        .and_then(serde_json::Value::as_str);
    let checkpoint_max_call_depth = checkpoint_profile
        .get("execution")
        .and_then(|execution| execution.get("max_call_depth"))
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| {
            CliError::InvalidUsage(
                "checkpoint runtime profile is missing a valid execution.max_call_depth".to_owned(),
            )
        })?;
    let checkpoint_max_call_depth = u32::try_from(checkpoint_max_call_depth).map_err(|_| {
        CliError::InvalidUsage(
            "checkpoint runtime profile execution.max_call_depth is too large".to_owned(),
        )
    })?;
    let requested_profile = args.profile.as_deref().or(checkpoint_profile_name);
    let checkpoint_cpu_threads = checkpoint_profile
        .get("execution")
        .and_then(|execution| execution.get("cpu_threads"))
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(1)
        .to_string();
    let checkpoint_max_tool_rounds = checkpoint_profile
        .get("execution")
        .and_then(|execution| execution.get("max_tool_rounds"))
        .and_then(serde_json::Value::as_u64)
        .and_then(|rounds| u32::try_from(rounds).ok())
        .ok_or_else(|| {
            CliError::InvalidUsage(
                "checkpoint runtime profile is missing a valid execution.max_tool_rounds"
                    .to_owned(),
            )
        })?;
    let host_config =
        super::interpreter::runtime_config_for_run(super::interpreter::RuntimeConfigRequest {
            inputs: &source_paths,
            flow: Some(&flow),
            requested_profile,
            runtime_config: args.runtime_config.as_deref(),
            allow_net: &[],
            max_call_depth: args.max_call_depth.or(Some(checkpoint_max_call_depth)),
            max_tool_rounds: args.max_tool_rounds.or(Some(checkpoint_max_tool_rounds)),
            cpu_threads: Some(&checkpoint_cpu_threads),
            model_output_encoding: args.model_output_encoding.as_deref(),
        })?;
    let current_profile = host_config.runtime_profile_json();
    if checkpoint_profile != &current_profile {
        return Err(CliError::InvalidUsage(
            "current host runtime profile is not compatible with the checkpoint".to_owned(),
        ));
    }
    let mut compiled = if let Some(artifact) = artifact {
        let loaded = etas_driver::compile::application::load_with_layout(
            &artifact.path,
            env!("ETAS_EXECUTABLE_BUILD_ID"),
            global.sysroot.as_deref(),
            Some(&artifact.digest),
            profile,
            Some(etas_interpreter::METHOD_LAYOUT_FORMAT),
        )
        .map_err(super::frontend::driver_error)?;
        if loaded.flow != flow {
            return Err(CliError::InvalidUsage(
                "checkpoint flow differs from its compiled application entry".into(),
            ));
        }
        loaded.entry.into()
    } else {
        super::interpreter::compile_project(
            global,
            profile,
            source_paths.clone(),
            source_load_all,
            Some(flow.clone()),
            optimization_level,
            host_config.compiler_config(),
            false,
        )?
    };
    let plan = compiled.prepare_runtime()?;
    let has_compile_error = super::interpreter::has_error(&compiled.diagnostics);
    let visible_compile_diagnostics = visible_resume_diagnostics(global, &compiled.diagnostics);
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
        return Ok(CliExit::Diagnostics);
    }
    let Some(plan) = plan else {
        return Ok(CliExit::Diagnostics);
    };
    let checkpoint =
        codec::SourceCheckpoint::from_document(checkpoint_json, plan.runtime_program())
            .map_err(|error| CliError::InvalidUsage(error.to_string()))?;

    let journal = super::interpreter::lifecycle::EventJournal::for_output(
        global.format,
        args.trace_out.is_some(),
        args.memory_profile_out.clone(),
    )?;
    let result = super::interpreter::resume_runtime(
        &plan,
        super::interpreter::ResumeRequest {
            journal: journal.clone(),
            checkpoint: &checkpoint,
            definitions: compiled.definitions.clone(),
            compiler: compiled.compiler.clone(),
            replay_key_provider: replay_keys,
        },
        host_config,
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
    let report = journal.settled_report("resume", &source_paths, &flow, &result, global.format)?;
    if let Some(path) = &args.trace_out {
        super::interpreter::lifecycle::save_trace(
            lifecycle,
            path,
            report.clone(),
            journal.clone(),
        )?;
    }
    super::interpreter::render_diagnostics(global, stderr, &compiled.sources, &result.diagnostics)?;
    super::interpreter::lifecycle::render_cancellation(global, &result, stderr)?;

    match global.format {
        crate::args::global::OutputFormat::Json => {
            journal.print_report(stdout, &report)?;
        }
        crate::args::global::OutputFormat::Jsonl => {
            let line = codec::JsonDocument::from(serde_json::json!({
                "type": "resume_result", "checkpoint": checkpoint_id, "value": null,
                "events": journal.count(), "checkpoints": result.checkpoints.len(),
                "outcome": null, "termination": null,
            }));
            journal.print_summary(stdout, &line, &report)?;
        }
        crate::args::global::OutputFormat::Human | crate::args::global::OutputFormat::Text => {
            if !global.quiet {
                super::interpreter::lifecycle::write_return_value(
                    stdout,
                    &format!("resumed checkpoint {checkpoint_id}: "),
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
                "`--format {other:?}` is not valid for `etas resume`"
            )));
        }
    }

    Ok(super::interpreter::lifecycle::result_exit(&result))
}

fn visible_resume_diagnostics(
    global: &GlobalOptions,
    diagnostics: &[Diagnostic],
) -> Vec<Diagnostic> {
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
