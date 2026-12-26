use crate::{args::global::OutputFormat, error::CliError};
use etas_interpreter::api::{RunEventObserver, WorkflowEvent, codec};
use std::{
    fs::File,
    io::{self, BufWriter, Seek, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

/// Count ordinary runs. Spool requested full histories to a private, anonymous
/// temporary file so both stdout and a shutdown trace can replay the same bytes.
#[derive(Clone, Debug, Default)]
pub(crate) struct EventJournal(Arc<Journal>);

type Spool = Mutex<Result<BufWriter<File>, io::Error>>;

#[derive(Debug, Default)]
struct Journal {
    termination: std::sync::OnceLock<etas_host::execution::SettledScope>,
    memory: Option<crate::command::memory_profile::MemoryProfile>,
    count: AtomicUsize,
    spool: Option<Spool>,
    model: std::sync::OnceLock<Spool>,
}

impl EventJournal {
    pub(crate) fn for_output(
        format: OutputFormat,
        trace: bool,
        memory_path: Option<std::path::PathBuf>,
    ) -> Result<Self, CliError> {
        let memory = memory_path
            .map(crate::command::memory_profile::MemoryProfile::start)
            .transpose()?;
        if !trace && format != OutputFormat::Json {
            return Ok(Self(Arc::new(Journal {
                memory,
                ..Journal::default()
            })));
        }
        let file = tempfile::tempfile()
            .map_err(|e| CliError::RuntimeState(format!("cannot spool workflow events: {e}")))?;
        Ok(Self(Arc::new(Journal {
            memory,
            count: AtomicUsize::new(0),
            spool: Some(Mutex::new(Ok(BufWriter::with_capacity(64 * 1024, file)))),
            termination: Default::default(),
            model: Default::default(),
        })))
    }

    pub(crate) fn record_model(&self, summary: serde_json::Value) {
        let spool = self
            .0
            .model
            .get_or_init(|| Mutex::new(tempfile::tempfile().map(BufWriter::new)));
        let mut locked = spool.lock().expect("model spool poisoned");
        if let Ok(writer) = locked.as_mut() {
            let result = (|| -> io::Result<()> {
                if writer.stream_position()? != 0 {
                    writer.write_all(b",")?;
                }
                serde_json::to_writer(writer, &summary)?;
                Ok(())
            })();
            if let Err(error) = result {
                *locked = Err(error);
            }
        }
    }

    pub(crate) fn count(&self) -> usize {
        self.0.count.load(Ordering::Relaxed)
    }
    pub(crate) fn has_history(&self) -> bool {
        self.0.spool.is_some()
    }

    pub(crate) fn settled_report(
        &self,
        command: &'static str,
        sources: &[std::path::PathBuf],
        flow: &str,
        result: &etas_interpreter::api::SettledRunResult,
        format: OutputFormat,
    ) -> Result<Arc<codec::JsonDocument>, CliError> {
        if self.has_history() || format == OutputFormat::Jsonl {
            self.0
                .termination
                .set(result.termination.clone())
                .expect("one result per execution journal");
            codec::settled_report_fields(command, sources, flow, result)
                .map(Arc::new)
                .map_err(|e| CliError::RuntimeState(e.to_string()))
        } else {
            Ok(Arc::new(codec::JsonDocument::from(serde_json::Value::Null)))
        }
    }

    pub(crate) fn write_report(
        &self,
        output: &mut dyn Write,
        report: &codec::JsonDocument,
    ) -> io::Result<()> {
        let fields = report
            .as_object()
            .ok_or_else(|| io::Error::other("expected an interpreter report object"))?;
        self.write_fields(output, fields.iter())
    }

    pub(crate) fn print_summary(
        &self,
        output: &mut dyn Write,
        line: &codec::JsonDocument,
        report: &codec::JsonDocument,
    ) -> Result<(), CliError> {
        let fields = line.as_object().expect("run summary is a JSON object");
        self.write_fields(
            output,
            fields.iter().map(|(key, value)| {
                (
                    key,
                    match key.as_str() {
                        "value" | "outcome" | "termination" => &report[key],
                        _ => value,
                    },
                )
            }),
        )
        .map_err(|e| CliError::RuntimeState(format!("cannot write execution summary: {e}")))
    }

    fn write_fields<'a>(
        &self,
        output: &mut dyn Write,
        fields: impl Iterator<Item = (&'a String, &'a serde_json::Value)>,
    ) -> io::Result<()> {
        let mut out = BufWriter::new(output);
        out.write_all(b"{")?;
        for (index, (key, value)) in fields.enumerate() {
            if index != 0 {
                out.write_all(b",")?;
            }
            serde_json::to_writer(&mut out, key)?;
            out.write_all(b":")?;
            if key == "events" && value.is_array() {
                out.write_all(b"[")?;
                if let Some(spool) = &self.0.spool {
                    copy_spool(spool, &mut out)?;
                }
                out.write_all(b"]")?;
            } else if key == "termination"
                && let Some(scope) = self.0.termination.get()
            {
                write_termination(&mut out, value, scope)?;
            } else {
                codec::write_json(&mut out, value)?;
            }
        }
        if let Some(spool) = self.0.model.get() {
            out.write_all(
                br#","model_metrics":{"schema":"etas.native-model-metrics.v1","invocations":["#,
            )?;
            copy_spool(spool, &mut out)?;
            out.write_all(b"]}")?;
        }
        out.write_all(b"}\n")?;
        out.flush()
    }

    pub(crate) fn print_report(
        &self,
        out: &mut dyn Write,
        report: &codec::JsonDocument,
    ) -> Result<(), CliError> {
        self.write_report(out, report)
            .map_err(|e| CliError::RuntimeState(format!("cannot write execution report: {e}")))
    }
}

fn copy_spool(spool: &Spool, out: &mut impl Write) -> io::Result<()> {
    let mut locked = spool
        .lock()
        .map_err(|_| io::Error::other("report spool poisoned"))?;
    let writer = locked
        .as_mut()
        .map_err(|e| io::Error::other(e.to_string()))?;
    writer.flush()?;
    let file = writer.get_mut();
    file.rewind()?;
    let copied = io::copy(file, out);
    file.seek(io::SeekFrom::End(0))?;
    copied?;
    Ok(())
}

fn write_termination(
    out: &mut impl Write,
    fields: &serde_json::Value,
    scope: &etas_host::execution::SettledScope,
) -> io::Result<()> {
    out.write_all(b"{")?;
    for (index, (key, value)) in fields
        .as_object()
        .expect("settled report termination fields")
        .iter()
        .enumerate()
    {
        if index != 0 {
            out.write_all(b",")?;
        }
        serde_json::to_writer(&mut *out, key)?;
        out.write_all(b":")?;
        if key == "operations" {
            out.write_all(b"[")?;
            let mut first = true;
            scope
                .visit_operations(
                    |op| -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
                        if !first {
                            out.write_all(b",")?;
                        }
                        first = false;
                        codec::write_json(&mut *out, &codec::operation_json(&op))?;
                        Ok(())
                    },
                )
                .map_err(io::Error::other)?;
            out.write_all(b"]")?;
        } else {
            codec::write_json(&mut *out, value)?;
        }
    }
    out.write_all(b"}")
}

impl RunEventObserver for EventJournal {
    fn retain_in_result(&self) -> bool {
        false
    }

    fn plan_ready(&self, plan: &etas_interpreter::api::InterpreterPlan) -> Result<(), String> {
        if let Some(memory) = &self.0.memory {
            memory.plan_ready(plan)?;
        }
        Ok(())
    }

    fn observe(&self, event: &WorkflowEvent) {
        let index = self.0.count.fetch_add(1, Ordering::Relaxed);
        let Some(spool) = &self.0.spool else { return };
        let mut locked = spool.lock().expect("event spool poisoned");
        if let Ok(writer) = locked.as_mut() {
            let result = (|| {
                if index != 0 {
                    writer.write_all(b",")?;
                }
                let document = codec::event_json(event).map_err(io::Error::other)?;
                document.write_to(writer)
            })();
            if let Err(error) = result {
                *locked = Err(error);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etas_interpreter::api::InterpValue;

    #[test]
    fn journal_streams_deep_events_in_order_to_repeated_reports() {
        let mut value = InterpValue::Bool(true);
        for _ in 0..20_000 {
            value = InterpValue::OptionSome(value.into());
        }
        let journal = EventJournal::for_output(OutputFormat::Json, true, None).unwrap();
        let event = WorkflowEvent::MessageCreated {
            id: "event".into(),
            from: None,
            to: None,
            session: None,
            role: "user".into(),
            created_at: "step-1".into(),
            payload: Box::new(value),
            provenance: None,
        };
        let report = codec::JsonDocument::from(serde_json::json!({"events":[]}));
        for count in 1..=2 {
            journal.observe(&event);
            let mut bytes = Vec::new();
            journal.write_report(&mut bytes, &report).unwrap();
            assert_eq!(
                String::from_utf8(bytes)
                    .unwrap()
                    .matches("option_some")
                    .count(),
                20000 * count
            );
            assert_eq!(journal.count(), count);
        }
    }
}
