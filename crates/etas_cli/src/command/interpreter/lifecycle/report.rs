use crate::{
    args::global::{GlobalOptions, OutputFormat},
    error::CliError,
    exit::CliExit,
};
use etas_host::execution::{CancellationReason, ExternalOutcome, PendingWork};
use etas_interpreter::api::{RunOutcome, SettledRunResult as RunResult, codec::JsonDocument};

pub(crate) enum ControlledRun {
    Finished(Box<RunResult>),
    Forced(ForcedShutdown),
}

pub(crate) struct ForcedShutdown {
    pub(super) exit: CliExit,
    pub(super) trigger: &'static str,
    pub(super) pending: PendingWork,
    pub(super) events: super::EventJournal,
}

impl ForcedShutdown {
    pub(crate) fn json(&self) -> JsonDocument {
        let operations: Vec<_> = self.pending.operations().iter().map(|op| serde_json::json!({
            "id": op.id().as_u64(), "request_id": op.request().map(|id| id.0),
            "dispatched": op.dispatched(), "owner_lost": op.owner_lost(),
            "completed_units": op.completed_units(), "external_outcome": external_outcome(op.outcome()),
        })).collect();
        let mut report = JsonDocument::from(serde_json::json!({
            "schema": etas_interpreter::api::codec::INTERPRETER_REPORT_SCHEMA, "incomplete": true,
            "outcome": {"kind": "cancelled"}, "termination": null, "shutdown": "pending",
            "trigger": self.trigger, "exit_code": self.exit.code(), "events": [],
            "pending_scopes": self.pending.scopes().len(), "pending_operations": operations,
        }));
        if !self.events.has_history() {
            let count = self.events.count();
            report["events_recorded"] = count.into();
            report["events_omitted"] = count.into();
        }
        report
    }
    pub(crate) fn render(
        &self,
        format: OutputFormat,
        stdout: &mut dyn std::io::Write,
        stderr: &mut dyn std::io::Write,
    ) -> Result<CliExit, CliError> {
        let report = self.json();
        match format {
            OutputFormat::Json | OutputFormat::Jsonl => {
                self.events.print_report(stdout, &report)?
            }
            _ => {
                writeln!(stderr,
                "execution stopped waiting ({}); termination unconfirmed: {} scopes, {} operations pending",
                self.trigger,
                self.pending.scopes().len(),
                self.pending.operations().len()
                ).map_err(|source| CliError::Io { path: "<shutdown-report>".into(), source })?;
                self.events.print_report(stderr, &report)?;
            }
        }
        Ok(self.exit)
    }
}

pub(crate) fn write_return_value(
    output: &mut dyn std::io::Write,
    prefix: &str,
    value: Option<&etas_interpreter::api::InterpValue>,
) -> Result<(), CliError> {
    let doc = value
        .map(etas_interpreter::api::codec::report_value_json)
        .transpose()
        .map_err(|error| CliError::RuntimeState(error.to_string()))?;
    write_json_line(
        output,
        prefix,
        doc.as_deref().unwrap_or(&serde_json::Value::Null),
    )
}

pub(crate) fn write_json_line(
    output: &mut dyn std::io::Write,
    prefix: &str,
    value: &serde_json::Value,
) -> Result<(), CliError> {
    use std::io::Write;
    let mut output = std::io::BufWriter::new(output);
    let write = (|| {
        output.write_all(prefix.as_bytes())?;
        etas_interpreter::api::codec::write_json(&mut output, value)?;
        output.write_all(b"\n")?;
        output.flush()
    })();
    write.map_err(|source| CliError::Io {
        path: "<output>".into(),
        source,
    })
}

fn external_outcome(value: Option<&ExternalOutcome>) -> serde_json::Value {
    match value {
        None => serde_json::json!({"kind": "pending"}),
        Some(ExternalOutcome::Unknown) => serde_json::json!({"kind": "unknown"}),
        Some(ExternalOutcome::StorageWrite(evidence)) => {
            serde_json::json!({"kind": "storage_write", "evidence": evidence})
        }
        Some(ExternalOutcome::NotDispatched) => serde_json::json!({"kind": "not_dispatched"}),
        Some(ExternalOutcome::Confirmed) => serde_json::json!({"kind": "confirmed"}),
        Some(ExternalOutcome::Partial { completed_units }) => {
            serde_json::json!({"kind": "partial", "completed_units": completed_units})
        }
        Some(ExternalOutcome::Failed(error)) => {
            serde_json::json!({"kind": "failed", "code": error.code.as_str()})
        }
    }
}

pub(crate) fn render_cancellation(
    global: &GlobalOptions,
    result: &RunResult,
    stderr: &mut dyn std::io::Write,
) -> Result<(), CliError> {
    if !matches!(global.format, OutputFormat::Human | OutputFormat::Text) {
        return Ok(());
    }
    let RunOutcome::Cancelled(cause) = &result.outcome else {
        return Ok(());
    };
    let uncertain = result.termination.uncertain_operations();
    writeln!(stderr, "execution cancelled ({:?}); local work settled: true; uncertain/partial external operations: {uncertain}", cause.reason())
        .map_err(|source| CliError::Io { path: "<stderr>".into(), source })
}

pub(crate) fn result_exit(result: &RunResult) -> CliExit {
    match &result.outcome {
        RunOutcome::Cancelled(cause) => match cause.reason() {
            CancellationReason::Interrupt => CliExit::Interrupted,
            CancellationReason::Terminate => CliExit::Terminated,
            _ => CliExit::RuntimeFailure,
        },
        RunOutcome::Failed(_) => CliExit::RuntimeFailure,
        RunOutcome::Completed(_) => {
            if super::super::has_error(&result.diagnostics)
                || result.termination.has_cleanup_errors()
            {
                CliExit::RuntimeFailure
            } else {
                CliExit::Success
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etas_host::{HostError, HostErrorCode, TraceContext, TraceId, execution::ExecutionScope};
    use etas_interpreter::api::InterpValue;

    #[test]
    fn forced_report_renders_requested_history_and_accounts_for_omitted_events() {
        use etas_interpreter::api::{RunEventObserver, WorkflowEvent};
        let scope = ExecutionScope::new_owned();
        for format in [OutputFormat::Json, OutputFormat::Jsonl] {
            let events = super::super::EventJournal::for_output(format, false, None).unwrap();
            events.observe(&WorkflowEvent::ScopeEntered {
                scope: 1,
                parent: 0,
                concurrency: 1,
            });
            let report = ForcedShutdown {
                exit: CliExit::Interrupted,
                trigger: "second_signal",
                pending: scope.pending().unwrap(),
                events,
            };
            let mut bytes = Vec::new();
            report.render(format, &mut bytes, &mut Vec::new()).unwrap();
            let document: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(document["incomplete"], true);
            assert_eq!(document["termination"], serde_json::Value::Null);
            if format == OutputFormat::Json {
                assert_eq!(document["events"][0]["kind"], "task_scope_entered");
            } else {
                assert_eq!(document["events_recorded"], 1);
                assert_eq!(document["events_omitted"], 1);
                assert_eq!(document["events"], serde_json::json!([]));
            }
        }
        scope.finish_body(false).unwrap();
    }

    fn completed_with_cleanup_error() -> RunResult {
        let scope = ExecutionScope::new_owned();
        let work = scope
            .register(None, None, TraceContext::root(TraceId(1)))
            .unwrap();
        work.begin_dispatch().unwrap();
        work.complete(
            ExternalOutcome::Confirmed,
            vec![HostError::new(
                HostErrorCode::ProviderUnavailable,
                "resource cleanup failed",
            )],
        )
        .unwrap();
        scope.finish_body(true).unwrap();
        RunResult {
            outcome: RunOutcome::Completed(InterpValue::Unit),
            termination: scope.settled().unwrap().unwrap(),
            diagnostics: vec![],
            events: vec![],
            checkpoints: vec![],
        }
    }

    #[test]
    fn completed_language_result_with_cleanup_error_is_runtime_failure() {
        let result = completed_with_cleanup_error();
        assert_eq!(result_exit(&result), CliExit::RuntimeFailure);
        assert!(matches!(result.outcome, RunOutcome::Completed(_)));
    }

    #[test]
    fn cleanup_failure_exit_code_is_observed_by_parent_process() {
        const CHILD: &str = "ETAS_TEST_CLEANUP_EXIT_CHILD";
        if std::env::var_os(CHILD).is_some() {
            std::process::exit(result_exit(&completed_with_cleanup_error()).code());
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "command::interpreter::lifecycle::report::tests::cleanup_failure_exit_code_is_observed_by_parent_process"])
            .env(CHILD, "1").output().unwrap();
        assert_eq!(output.status.code(), Some(3), "{output:?}");
    }
}
