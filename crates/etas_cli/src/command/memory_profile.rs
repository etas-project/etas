//! Optional startup attribution. Publish each snapshot before the entry starts.
use crate::error::CliError;
use etas_interpreter::api::InterpreterPlan;
use serde_json::{Value, json};
use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub(crate) struct MemoryProfile {
    path: PathBuf,
    checked: Value,
}

impl MemoryProfile {
    pub(crate) fn start(path: PathBuf) -> Result<Self, CliError> {
        let checked = process_totals().map_err(|source| CliError::Io {
            path: path.clone(),
            source,
        })?;
        let profile = Self { path, checked };
        profile
            .publish("checked_program_ready", Value::Null, Value::Null)
            .map_err(|source| CliError::Io {
                path: profile.path.clone(),
                source,
            })?;
        Ok(profile)
    }

    pub(crate) fn plan_ready(&self, plan: &InterpreterPlan) -> Result<(), String> {
        let snapshot = (|| -> io::Result<()> {
            // Read RSS before walking the object graph allocates visitor scratch space.
            let plan_memory = process_totals()?;
            let owners = plan.retained_memory_by_component();
            self.publish("plan_ready", plan_memory, json!(owners))
        })();
        snapshot.map_err(|e| format!("cannot write memory profile {}: {e}", self.path.display()))
    }

    fn publish(&self, stage: &str, plan_memory: Value, owners: Value) -> io::Result<()> {
        let dir = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(
            file.as_file_mut(),
            &json!({
                "schema": "etas.memory-profile.v1", "pid": std::process::id(), "stage": stage,
                "process_bytes": {"checked_program_ready": self.checked, "plan_ready": plan_memory},
                "estimate_method": "etas.retained_size.conservative.v1",
                "estimated_retained_bytes": owners
            }),
        )?;
        file.persist(&self.path)?;
        Ok(())
    }
}

fn process_totals() -> io::Result<Value> {
    #[cfg(target_os = "linux")]
    {
        Ok(json!(super::memory_map::read(std::process::id())?.total))
    }
    #[cfg(not(target_os = "linux"))]
    {
        Ok(Value::Null)
    }
}
