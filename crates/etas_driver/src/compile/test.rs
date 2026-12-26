//! Test entries share discovery, never an executable scope or an authority grant.
use super::{CompileProjectRequest, DriverOptions, RunnableEntry, check_project_interface_once};
use crate::{
    DriverError, LoadProjectRequest, SourceDependencyMode,
    source::{DiscoveredProject, discover_target},
};
use etas_core::{Diagnostic, Severity, SourceFile, SourceId, Span};
use etas_frontend::{EntryPolicy, ModulePath, ProjectEntry, SnapshotDetailLevel};
use etas_hir::HirItem;
use std::path::PathBuf;

pub struct TestSuite {
    project: DiscoveredProject,
    entries: Vec<TestEntry>,
    harness: String,
    pub diagnostics: Vec<Diagnostic>,
}

pub struct TestEntry {
    pub name: String,
    pub span: Span,
    module: Option<ModulePath>,
    flow: String,
}

impl TestSuite {
    pub fn discover(options: &DriverOptions, input: Option<PathBuf>) -> Result<Self, DriverError> {
        let request = LoadProjectRequest {
            paths: input.into_iter().collect(),
            all: false,
            entry_policy: EntryPolicy::Optional,
            flow: None,
            bin: None,
            source_dependency_mode: SourceDependencyMode::MetadataOnly,
        };
        let mut project = discover_target(options, &request, true)?;
        // No executable root is selected yet, even if several modules declare main.
        project.loaded.input.entry = ProjectEntry {
            module: None,
            flow: String::new(),
        };
        let output = check_project_interface_once(
            options,
            CompileProjectRequest {
                input: project.clone().load(options)?.loaded.input,
                snapshot_detail: SnapshotDetailLevel::None,
            },
        )?
        .response
        .output;
        let mut entries = Vec::new();
        if !output
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
        {
            let hir = output
                .checked
                .as_ref()
                .map(|c| &c.hir)
                .or_else(|| output.hir.as_ref().map(|h| &h.hir))
                .ok_or_else(|| {
                    DriverError::FrontendSession("test discovery requires resolved HIR".into())
                })?;
            // Walk declarations, never exports or paths. Multiple annotations and
            // aliases therefore cannot turn one resolved item into two tests.
            for (&id, annotations) in &hir.item_annotations {
                if !annotations
                    .iter()
                    .any(|a| matches!(a.path.segments.as_slice(), [s] if s.name == "test"))
                {
                    continue;
                }
                let Some(HirItem::Flow(flow)) = hir.items.get(id) else {
                    continue;
                };
                // This is the local input snapshot, before loading dependencies or SDK bodies.
                if !project
                    .loaded
                    .input
                    .sources
                    .iter()
                    .any(|s| s.id == flow.span.source)
                {
                    continue;
                }
                let symbol = hir.symbols.get(flow.symbol).ok_or_else(|| {
                    DriverError::FrontendSession("test flow has no symbol".into())
                })?;
                let module = hir.modules_arena[symbol.defining_module]
                    .name
                    .as_ref()
                    .map(|path| ModulePath {
                        segments: path.segments.iter().map(|s| s.name.to_string()).collect(),
                    });
                let name = match &module {
                    Some(path) => format!("{}.{}", path.segments.join("."), symbol.name),
                    None => symbol.name.to_string(),
                };
                entries.push(TestEntry {
                    name,
                    span: flow.span,
                    module,
                    flow: symbol.name.to_string(),
                });
            }
            entries.sort_by(|a, b| a.name.cmp(&b.name));
        }
        let mut harness = String::from("etas_test_entry");
        while project
            .loaded
            .input
            .sources
            .iter()
            .any(|s| s.text.contains(&harness))
        {
            harness.push('_');
        }
        Ok(Self {
            project,
            entries,
            harness,
            diagnostics: output.diagnostics,
        })
    }

    pub fn entries(&self) -> &[TestEntry] {
        &self.entries
    }

    pub fn sources(&self) -> &[(PathBuf, SourceFile)] {
        &self.project.loaded.sources
    }

    pub fn location(&self, source: SourceId, offset: etas_core::TextSize) -> Option<String> {
        let (path, file) = self.sources().iter().find(|(_, file)| file.id == source)?;
        if offset.0 as usize > file.text().len() {
            return None;
        }
        let pos = file.line_index.line_col(offset);
        Some(format!(
            "{}:{}:{}",
            path.display(),
            pos.line + 1,
            pos.col + 1
        ))
    }

    fn project_for(&self, test: &TestEntry) -> Result<DiscoveredProject, DriverError> {
        // Adapt to the existing Array<string> -> i32 ABI inside the declaring
        // part. This preserves private visibility and lets ordinary inference
        // propagate precisely the selected flow's effects to the new entry.
        let mut project = self.project.clone();
        let loaded = &mut project.loaded;
        let source = loaded
            .input
            .sources
            .iter_mut()
            .find(|s| s.id == test.span.source)
            .ok_or_else(|| DriverError::InvalidInput("test has no local source".into()))?;
        let (_, file) = loaded
            .sources
            .iter_mut()
            .find(|(_, f)| f.id == source.id)
            .ok_or_else(|| DriverError::InvalidInput("test has no source map".into()))?;
        let harness = &self.harness;
        source.text.push_str(&format!(
            "\nflow {harness}({harness}_args: Array<string>) -> i32 {{ {}(); return 0; }}\n",
            test.flow,
        ));
        *file = SourceFile::new(source.id, source.path.clone(), source.text.clone());
        loaded.input.entry = ProjectEntry {
            module: test.module.clone(),
            flow: harness.clone(),
        };
        loaded.input.options.entry_policy = EntryPolicy::Runnable;
        Ok(project)
    }

    pub fn compile(
        &self,
        options: &DriverOptions,
        test: &TestEntry,
    ) -> Result<RunnableEntry, DriverError> {
        super::entry::compile_entry(options, self.project_for(test)?, None)
    }

    #[cfg(feature = "abc")]
    pub fn abc_failure_location(
        &self,
        options: &DriverOptions,
        map: &super::abc::SourceMap,
        error: &str,
    ) -> Option<String> {
        // The trap reports the executing module and PC, without a call stack.
        // Only consume coordinates. Guest error text can contain private data.
        let field = |key: &str| error.split_whitespace().find_map(|s| s.strip_prefix(key));
        if field("module=")? != map.module {
            return None;
        }
        let function = field("function=")?.parse::<u32>().ok()?;
        let pc = field("pc=")?.parse::<u32>().ok()?;
        let location = map
            .locations
            .iter()
            .find(|l| l.function == function && l.pc == pc)?;
        let origin = map.origins.get(location.origin.0)?;
        let offset = etas_core::TextSize(origin.start);
        if !origin.chain.iter().any(|label| label == "sdk") {
            return self.location(SourceId(origin.source), offset);
        }
        // SDK and application source IDs are independent. The SDK loader
        // numbers sorted .es source paths starting at one.
        let crate::std_library::provider::StdProvider::Artifact(provider) = &options.std_provider
        else {
            return None;
        };
        let path = provider
            .sdk
            .manifest
            .sources
            .keys()
            .filter(|path| path.extension().is_some_and(|extension| extension == "es"))
            .nth(origin.source.checked_sub(1)? as usize)?;
        let source = std::fs::read_to_string(provider.sdk.root.join(path)).ok()?;
        if origin.end as usize > source.len() {
            return None;
        }
        let pos = etas_core::LineIndex::new(&source).line_col(offset);
        Some(format!(
            "{}:{}:{}",
            path.display(),
            pos.line + 1,
            pos.col + 1
        ))
    }

    #[cfg(feature = "abc")]
    pub fn compile_abc(
        &self,
        mut options: DriverOptions,
        test: &TestEntry,
    ) -> Result<super::abc::Compilation, Vec<super::abc::Diagnostic>> {
        use super::abc;
        abc::configure_target(&mut options);
        let mut project = self
            .project_for(test)
            .map_err(|error| vec![abc::Diagnostic::new("EABC_INPUT", error.to_string())])?;
        project.loaded.input.options.execution_target = options.execution_target;
        project.loaded.input.options.residual_target = Default::default();
        let loaded = project
            .load(&options)
            .map_err(|error| vec![abc::Diagnostic::new("EABC_INPUT", error.to_string())])?;
        abc::compile_loaded(
            options,
            loaded,
            abc::Emit::Abc,
            std::num::NonZeroUsize::MIN,
            abc::Training::Off,
        )
    }
}
