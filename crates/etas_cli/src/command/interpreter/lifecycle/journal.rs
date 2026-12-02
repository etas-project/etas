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

#[derive(Debug, Default)]
struct Journal {
    memory: Option<crate::command::memory_profile::MemoryProfile>,
    count: AtomicUsize,
    spool: Option<Mutex<Result<BufWriter<File>, io::Error>>>,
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
        })))
    }

    pub(crate) fn count(&self) -> usize {
        self.0.count.load(Ordering::Relaxed)
    }
    pub(crate) fn has_history(&self) -> bool {
        self.0.spool.is_some()
    }

    pub(crate) fn write_report(
        &self,
        output: &mut dyn Write,
        report: &codec::JsonDocument,
    ) -> io::Result<()> {
        let fields = report
            .as_object()
            .ok_or_else(|| io::Error::other("expected an interpreter report object"))?;
        let mut out = BufWriter::new(output);
        out.write_all(b"{")?;
        for (index, (key, value)) in fields.iter().enumerate() {
            if index != 0 {
                out.write_all(b",")?;
            }
            serde_json::to_writer(&mut out, key)?;
            out.write_all(b":")?;
            if key == "events" {
                out.write_all(b"[")?;
                if let Some(spool) = &self.0.spool {
                    let mut locked = spool
                        .lock()
                        .map_err(|_| io::Error::other("event spool poisoned"))?;
                    let writer = locked
                        .as_mut()
                        .map_err(|e| io::Error::other(e.to_string()))?;
                    writer.flush()?;
                    let file = writer.get_mut();
                    file.rewind()?;
                    let copied = io::copy(file, &mut out);
                    file.seek(io::SeekFrom::End(0))?;
                    copied?;
                }
                out.write_all(b"]")?;
            } else {
                codec::write_json(&mut out, value)?;
            }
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
