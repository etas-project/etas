use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use etas_core::{SourceFile as CoreSourceFile, SourceId};
use etas_frontend::{
    EntryPolicy, LoadedProjectInput, ModulePath, ProjectEntry, ProjectSourceLoadOptions,
    ProjectSourceLoadScope, ProjectSourceLoader, SnapshotDetailLevel, SourceInput, SourceKind,
};
use etas_package::{PreparePackageOptions, prepare_package};

use crate::{
    DriverError, DriverOptions,
    package_env::{external_package_key, stable_external_package_id},
    project_discovery::{
        absolute_input_path, choose_source_project_root, discover_package_root, resolve_workspace,
    },
    runtime_source::RuntimeSourcePlan,
};

mod locked;
#[cfg(test)]
mod tests;
pub(crate) use locked::load_locked_source_project;

#[derive(Clone, Debug)]
pub struct LoadProjectRequest {
    pub paths: Vec<PathBuf>,
    pub all: bool,
    pub entry_policy: EntryPolicy,
    pub flow: Option<String>,
    pub bin: Option<String>,
    pub source_dependency_mode: SourceDependencyMode,
}

#[derive(Clone, Debug, Default)]
pub enum SourceDependencyMode {
    #[default]
    MetadataOnly,
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverProjectMode {
    Package,
    SourceProject,
    SingleFile,
}

#[derive(Clone, Debug)]
pub struct LoadedDriverProject {
    pub loaded: LoadedProjectInput,
    pub package_root: Option<PathBuf>,
    pub package_environment: Option<etas_package::PackageEnvironmentMetadata>,
    pub mode: DriverProjectMode,
    pub(crate) source_definition_provenance: crate::compiler::SourceDefinitionProvenance,
}

pub fn load_project(
    options: &DriverOptions,
    request: LoadProjectRequest,
) -> Result<LoadedDriverProject, DriverError> {
    discover_project(options, &request)?.load(options)
}

/// Files and locked package metadata shared by entry lookup and compilation.
#[derive(Clone)]
pub(crate) struct DiscoveredProject {
    pub(crate) loaded: LoadedProjectInput,
    pub(crate) package: LocalSourceProject,
}

impl DiscoveredProject {
    pub(crate) fn load(self, options: &DriverOptions) -> Result<LoadedDriverProject, DriverError> {
        let environment = if let Some(metadata) = &self.package.package_environment {
            let _span = options
                .profile
                .span("driver.frontend_environment_build", "driver");
            options
                .std_provider
                .frontend_environment(metadata.clone())?
        } else {
            Default::default()
        };
        finish_loaded_project(options, self.loaded, self.package, environment)
    }
}

pub(crate) fn discover_project(
    options: &DriverOptions,
    request: &LoadProjectRequest,
) -> Result<DiscoveredProject, DriverError> {
    discover_target(options, request, false)
}

pub(crate) fn discover_target(
    options: &DriverOptions,
    request: &LoadProjectRequest,
    test_target: bool,
) -> Result<DiscoveredProject, DriverError> {
    let _span = options.profile.span("driver.load_project", "driver");
    let local_project = resolve_project_inputs(options, request)?;
    let import_search_roots =
        import_search_roots(&local_project.project_root, &local_project.roots);
    let source_kind = source_kind(&local_project.roots, request.all);
    let scope = if test_target {
        ProjectSourceLoadScope::TestTarget
    } else if local_project.reflection.retain_bodies.is_empty()
        && local_project.reflection.export_bodies.is_empty()
    {
        project_source_load_scope(request, &local_project.entry)
    } else {
        // Retention names are package-wide metadata roots, not entry call edges.
        // Dependency loading remains metadata-only until frontend requirements.
        ProjectSourceLoadScope::FullSourceTree
    };
    let source_load_span = options.profile.span("driver.source_load", "driver");
    let mut loaded = ProjectSourceLoader::default()
        .load(ProjectSourceLoadOptions {
            project_root: local_project.project_root.clone(),
            roots: local_project.roots.clone(),
            entry: local_project.entry.clone(),
            scope,
            source_kind,
            import_search_roots,
            external_module_roots: standard_external_module_roots(),
        })
        .map_err(|source| DriverError::Io {
            path: local_project.project_root.clone(),
            source,
        })?;
    drop(source_load_span);
    options
        .profile
        .counter("frontend.loaded_source_files", loaded.sources.len() as u64);
    loaded.input.options.entry_policy = request.entry_policy;
    loaded.input.options.reflection = local_project.reflection.clone();
    if let Some(level) = options.optimization_level {
        loaded.input.options.optimization_level = level;
    }
    loaded.input.options.execution_target = options.execution_target;
    if let Some(target) = &options.residual_target {
        loaded.input.options.residual_target = target.clone();
    }
    Ok(DiscoveredProject {
        loaded,
        package: local_project,
    })
}

fn finish_loaded_project(
    options: &DriverOptions,
    mut loaded: LoadedProjectInput,
    local_project: LocalSourceProject,
    environment: etas_frontend::ProjectEnvironmentInput,
) -> Result<LoadedDriverProject, DriverError> {
    let environment_span = options
        .profile
        .span("driver.frontend_environment", "driver");
    loaded.input.environment = environment;
    options.std_provider.configure(&mut loaded.input);
    drop(environment_span);
    append_source_dependency_sources(&mut loaded, &local_project.source_dependencies)?;
    options
        .profile
        .counter("frontend.total_source_files", loaded.sources.len() as u64);
    let source_definition_provenance = crate::compiler::capture_source_definition_provenance(
        local_project.mode,
        local_project.package_root.as_deref(),
        (local_project.mode == DriverProjectMode::SingleFile)
            .then(|| local_project.roots.first())
            .flatten()
            .map(PathBuf::as_path),
        local_project.package_environment.as_ref(),
        &loaded.input,
    )?
    .with_standard_library(&options.std_provider);
    loaded.input.environment.local_source_package =
        source_definition_provenance.local_package_key();
    loaded.input.environment.dependency_source_packages = source_definition_provenance
        .dependency_source_packages()
        .into_iter()
        .filter(|origin| {
            loaded
                .input
                .environment
                .external_packages
                .iter()
                .any(|package| package.id == origin.package)
        })
        .collect();
    if let Some(package_root) = local_project.package_root.as_deref() {
        let package = source_definition_provenance
            .local_package_key()
            .ok_or_else(|| {
                DriverError::InvalidInput("package source has no checked package identity".into())
            })?;
        for source in &loaded.input.sources {
            let (owner, root) = match &source.kind {
                SourceKind::SourceProjectFile | SourceKind::SingleFileInput => {
                    (package, package_root)
                }
                SourceKind::DependencySourceOverlay {
                    package,
                    import_root,
                } => {
                    let mut matches = local_project.source_dependencies.iter().filter(|overlay| {
                        overlay.package == *package && overlay.import_root == *import_root
                    });
                    let overlay = matches.next().ok_or_else(|| {
                        DriverError::InvalidInput("dependency source has no locked snapshot".into())
                    })?;
                    if matches.next().is_some() {
                        return Err(DriverError::InvalidInput(
                            "dependency source has ambiguous locked snapshots".into(),
                        ));
                    }
                    (
                        source_definition_provenance
                            .dependency_package_for(*package, import_root)?,
                        overlay.snapshot.package_root(),
                    )
                }
                _ => continue,
            };
            loaded
                .input
                .environment
                .stable_source_keys
                .push(stable_package_source_key(source, owner, root)?);
        }
    }
    if loaded.input.environment.local_source_package.is_none() {
        loaded.input.environment.standalone_source_packages = loaded
            .input
            .sources
            .iter()
            .filter(|source| {
                matches!(
                    source.kind,
                    SourceKind::SourceProjectFile | SourceKind::SingleFileInput
                )
            })
            .map(|source| {
                Ok(etas_frontend::ProjectStandaloneSourcePackage {
                    source: source.id,
                    package: source_definition_provenance.local_package_for(source)?,
                })
            })
            .collect::<Result<Vec<_>, DriverError>>()?;
    }
    Ok(LoadedDriverProject {
        loaded,
        package_root: local_project.package_root,
        package_environment: local_project.package_environment,
        mode: local_project.mode,
        source_definition_provenance,
    })
}

pub(crate) fn stable_package_source_key(
    source: &etas_frontend::SourceInput,
    package: etas_code::PackageKey,
    package_root: &Path,
) -> Result<etas_frontend::ProjectStableSourceKeyInput, DriverError> {
    let path = source
        .path
        .as_deref()
        .ok_or_else(|| DriverError::InvalidInput("package source has no physical path".into()))?;
    let relative = path.strip_prefix(package_root).map_err(|_| {
        DriverError::InvalidInput("package source is outside its package root".into())
    })?;
    let segments = relative
        .components()
        .map(|part| match part {
            std::path::Component::Normal(part) => part
                .to_str()
                .map(str::to_owned)
                .ok_or_else(|| DriverError::InvalidInput("source path is not UTF-8".into())),
            _ => Err(DriverError::InvalidInput(
                "package source path is not a normalized relative path".into(),
            )),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let key =
        etas_code::StableSourceKey::new(etas_code::StableSourceOrigin::Package(package), &segments)
            .map_err(|_| DriverError::InvalidInput("package source path is invalid".into()))?;
    Ok(etas_frontend::ProjectStableSourceKeyInput {
        source: source.id,
        key,
    })
}

fn project_source_load_scope(
    request: &LoadProjectRequest,
    entry: &ProjectEntry,
) -> ProjectSourceLoadScope {
    if request.entry_policy == EntryPolicy::Runnable && !request.all && entry.module.is_some() {
        ProjectSourceLoadScope::ImportClosureFromEntry
    } else {
        ProjectSourceLoadScope::FullSourceTree
    }
}

pub fn compile_loaded_project(
    options: &DriverOptions,
    loaded: LoadedProjectInput,
    snapshot_detail: SnapshotDetailLevel,
) -> Result<crate::CompileProjectResponse, DriverError> {
    crate::check_project_once(
        options,
        crate::CompileProjectRequest {
            input: loaded.input,
            snapshot_detail,
        },
    )
}

#[derive(Clone, Debug)]
pub(crate) struct LocalSourceProject {
    project_root: PathBuf,
    pub(crate) package_root: Option<PathBuf>,
    roots: Vec<PathBuf>,
    entry: ProjectEntry,
    pub(crate) package_environment: Option<etas_package::PackageEnvironmentMetadata>,
    pub(crate) mode: DriverProjectMode,
    source_dependencies: Vec<SourceDependencyOverlay>,
    reflection: etas_frontend::code::definition::ReflectionOptions,
}

#[derive(Clone, Debug)]
struct SourceDependencyOverlay {
    package: etas_frontend::ExternalPackageId,
    import_root: String,
    source_root: PathBuf,
    source_files: Option<BTreeSet<PathBuf>>,
    snapshot: std::sync::Arc<etas_package::LockedPackageSourceSnapshot>,
}

fn resolve_project_inputs(
    options: &DriverOptions,
    request: &LoadProjectRequest,
) -> Result<LocalSourceProject, DriverError> {
    let _span = options
        .profile
        .span("driver.resolve_project_inputs", "driver");
    let workspace_root = resolve_workspace(options)?;
    if request.paths.is_empty() {
        return resolve_directory_project(options, &workspace_root, request, true);
    }

    let absolute_paths = request
        .paths
        .iter()
        .cloned()
        .map(absolute_input_path)
        .collect::<Result<Vec<_>, _>>()?;

    if absolute_paths.len() == 1 && absolute_paths[0].is_dir() {
        return resolve_directory_project(options, &absolute_paths[0], request, false);
    }

    resolve_single_file_project(options, workspace_root, absolute_paths, request)
}

fn resolve_directory_project(
    options: &DriverOptions,
    root: &Path,
    request: &LoadProjectRequest,
    allow_ancestor_manifest: bool,
) -> Result<LocalSourceProject, DriverError> {
    if let Some(package_root) = directory_package_root(root, allow_ancestor_manifest) {
        let package_span = options.profile.span("package.prepare", "package");
        let prepared = prepare_package(PreparePackageOptions {
            package_root: package_root.clone(),
            selected_bin: request.bin.clone(),
        })?;
        drop(package_span);
        options.profile.counter(
            "package.dependencies",
            prepared.environment.dependencies.len() as u64,
        );
        let entry_span = options.profile.span("driver.package_entry", "driver");
        let entry = entry_from_package(&prepared, request.flow.clone(), request.entry_policy)?;
        drop(entry_span);
        let overlay_span = options
            .profile
            .span("driver.source_dependency_overlays", "driver");
        let source_dependencies = source_dependency_overlays_for_mode(
            &prepared.package_root,
            &prepared.environment.dependencies,
            &request.source_dependency_mode,
        )?;
        drop(overlay_span);
        let package_environment = Some(prepared.environment.clone());
        return Ok(LocalSourceProject {
            project_root: prepared.package_root.clone(),
            package_root: Some(prepared.package_root),
            roots: vec![prepared.source_root],
            entry,
            package_environment,
            mode: DriverProjectMode::Package,
            source_dependencies,
            reflection: reflection_options(&prepared.manifest.reflection),
        });
    }

    let project_root = root.canonicalize().map_err(|source| DriverError::Io {
        path: root.to_path_buf(),
        source,
    })?;
    let source_root = choose_source_project_root(&project_root);
    Ok(LocalSourceProject {
        project_root,
        package_root: None,
        roots: vec![source_root],
        entry: fallback_entry(request.flow.clone()),
        package_environment: None,
        mode: DriverProjectMode::SourceProject,
        source_dependencies: Vec::new(),
        reflection: Default::default(),
    })
}

fn directory_package_root(root: &Path, allow_ancestor_manifest: bool) -> Option<PathBuf> {
    if root.join("etas.toml").is_file() {
        return Some(root.to_path_buf());
    }
    if allow_ancestor_manifest {
        return discover_package_root(root);
    }
    None
}

fn resolve_single_file_project(
    options: &DriverOptions,
    workspace_root: PathBuf,
    paths: Vec<PathBuf>,
    request: &LoadProjectRequest,
) -> Result<LocalSourceProject, DriverError> {
    let package_root = paths.first().and_then(|path| discover_package_root(path));
    if let Some(package_root) = package_root {
        let package_span = options.profile.span("package.prepare", "package");
        let prepared = prepare_package(PreparePackageOptions {
            package_root: package_root.clone(),
            selected_bin: request.bin.clone(),
        })?;
        drop(package_span);
        options.profile.counter(
            "package.dependencies",
            prepared.environment.dependencies.len() as u64,
        );
        let source_dependencies = source_dependency_overlays_for_mode(
            &prepared.package_root,
            &prepared.environment.dependencies,
            &request.source_dependency_mode,
        )?;
        let package_environment = Some(prepared.environment.clone());
        return Ok(LocalSourceProject {
            project_root: prepared.package_root.clone(),
            package_root: Some(prepared.package_root.clone()),
            roots: if prepared.manifest.reflection.retain_bodies.is_empty()
                && prepared.manifest.reflection.export_bodies.is_empty()
            {
                paths
            } else {
                vec![prepared.source_root.clone()]
            },
            entry: entry_from_package(&prepared, request.flow.clone(), request.entry_policy)?,
            package_environment,
            mode: DriverProjectMode::Package,
            source_dependencies,
            reflection: reflection_options(&prepared.manifest.reflection),
        });
    }

    let mode = if paths.len() == 1 && paths[0].is_file() {
        DriverProjectMode::SingleFile
    } else {
        DriverProjectMode::SourceProject
    };
    Ok(LocalSourceProject {
        project_root: workspace_root,
        package_root: None,
        roots: paths,
        entry: fallback_entry(request.flow.clone()),
        package_environment: None,
        mode,
        source_dependencies: Vec::new(),
        reflection: Default::default(),
    })
}

fn reflection_options(
    section: &etas_package::ReflectionSection,
) -> etas_frontend::code::definition::ReflectionOptions {
    etas_frontend::code::definition::ReflectionOptions {
        retain_bodies: section.retain_bodies.clone(),
        export_bodies: section.export_bodies.clone(),
    }
}

fn source_dependency_overlays(
    package_root: &Path,
    dependencies: &[etas_package::ResolvedDependency],
) -> Result<Vec<SourceDependencyOverlay>, DriverError> {
    let mut overlays = Vec::new();
    collect_source_dependency_overlays(
        package_root,
        dependencies,
        &mut overlays,
        &mut Default::default(),
    )?;
    overlays.sort_by(|left, right| {
        left.import_root.cmp(&right.import_root).then_with(|| {
            left.snapshot
                .package_root()
                .cmp(right.snapshot.package_root())
        })
    });
    overlays.dedup_by(|left, right| {
        left.package == right.package
            && left.import_root == right.import_root
            && left.snapshot.package_root() == right.snapshot.package_root()
            && left.snapshot.checksum() == right.snapshot.checksum()
    });
    Ok(overlays)
}

fn source_dependency_overlays_for_mode(
    package_root: &Path,
    dependencies: &[etas_package::ResolvedDependency],
    mode: &SourceDependencyMode,
) -> Result<Vec<SourceDependencyOverlay>, DriverError> {
    match mode {
        SourceDependencyMode::MetadataOnly => Ok(Vec::new()),
        SourceDependencyMode::All => source_dependency_overlays(package_root, dependencies),
    }
}

pub(crate) fn append_runtime_source_dependency_sources(
    loaded: &mut LoadedProjectInput,
    plan: &RuntimeSourcePlan,
) -> Result<Vec<SourceInput>, DriverError> {
    let next = loaded
        .input
        .sources
        .iter()
        .map(|source| source.id.0)
        .max()
        .map_or(Some(0), |id| id.checked_add(1))
        .ok_or_else(|| DriverError::InvalidInput("runtime source identity exhausted".into()))?;
    let sources = plan.source_inputs(next)?;
    let existing = loaded
        .input
        .sources
        .iter()
        .filter_map(|source| source.path.as_ref())
        .collect::<BTreeSet<_>>();
    if sources
        .iter()
        .filter_map(|source| source.path.as_ref())
        .any(|path| existing.contains(path))
    {
        return Err(DriverError::InvalidInput(
            "runtime source patch replaces an existing source".into(),
        ));
    }
    for source in &sources {
        if let Some(path) = &source.path {
            loaded.sources.push((
                path.clone(),
                CoreSourceFile::new(source.id, Some(path.clone()), source.text.clone()),
            ));
        }
    }
    loaded.input.sources.extend(sources.iter().cloned());
    Ok(sources)
}

fn collect_source_dependency_overlays(
    base_package_root: &Path,
    dependencies: &[etas_package::ResolvedDependency],
    output: &mut Vec<SourceDependencyOverlay>,
    budget: &mut etas_package::SourceSnapshotBudget,
) -> Result<(), DriverError> {
    let mut pending = dependencies
        .iter()
        .rev()
        .map(|dependency| (base_package_root.to_owned(), dependency))
        .collect::<Vec<_>>();
    while let Some((owner, dependency)) = pending.pop() {
        if let Some(package_root) = source_dependency_package_root(&owner, dependency)? {
            let checksum = dependency.source.payload_checksum().ok_or_else(|| {
                DriverError::InvalidInput("source dependency has no locked payload checksum".into())
            })?;
            let snapshot = std::sync::Arc::new(
                budget
                    .read_locked(&package_root, checksum, || {
                        Ok::<_, std::convert::Infallible>(())
                    })
                    .map_err(DriverError::SourceSnapshot)?,
            );
            if etas_package::PackageIdentity::current(snapshot.manifest()) != dependency.identity {
                return Err(DriverError::InvalidInput(
                    "locked source package identity differs from its dependency".into(),
                ));
            }
            let source_root = snapshot.package_root().join(snapshot.source_root());
            output.push(SourceDependencyOverlay {
                package: stable_external_package_id(&external_package_key(dependency)),
                import_root: dependency.import_root.clone(),
                source_root,
                source_files: None,
                snapshot,
            });
            pending.extend(
                dependency
                    .dependencies
                    .iter()
                    .rev()
                    .map(|child| (package_root.clone(), child)),
            );
        }
    }
    Ok(())
}

fn source_dependency_package_root(
    base_package_root: &Path,
    dependency: &etas_package::ResolvedDependency,
) -> Result<Option<PathBuf>, DriverError> {
    match &dependency.source {
        etas_package::ResolvedDependencySource::Path { path, .. } => {
            Ok(Some(resolve_dependency_path(base_package_root, path)?))
        }
        etas_package::ResolvedDependencySource::Vendor { path, .. } => {
            Ok(Some(resolve_dependency_path(base_package_root, path)?))
        }
        _ => Ok(None),
    }
}

fn resolve_dependency_path(base_package_root: &Path, path: &str) -> Result<PathBuf, DriverError> {
    let path = PathBuf::from(path);
    let path = if path.is_absolute() {
        path
    } else {
        base_package_root.join(path)
    };
    path.canonicalize()
        .map_err(|source| DriverError::Io { path, source })
}

fn append_source_dependency_sources(
    loaded: &mut LoadedProjectInput,
    dependencies: &[SourceDependencyOverlay],
) -> Result<(), DriverError> {
    if dependencies.is_empty() {
        return Ok(());
    }
    let mut next_id = loaded
        .input
        .sources
        .iter()
        .map(|source| source.id.0)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let mut paths = loaded
        .input
        .sources
        .iter()
        .filter_map(|source| source.path.clone())
        .collect::<BTreeSet<_>>();

    for dependency in dependencies {
        let mut real_paths = match &dependency.source_files {
            Some(source_files) => source_files.iter().cloned().collect::<Vec<_>>(),
            None => dependency
                .snapshot
                .files()
                .filter(|(path, _)| {
                    path.starts_with(dependency.snapshot.source_root())
                        && path.extension().and_then(|ext| ext.to_str()) == Some("es")
                })
                .map(|(path, _)| dependency.snapshot.package_root().join(path))
                .collect(),
        };
        real_paths.sort();
        for real_path in real_paths {
            real_path
                .strip_prefix(&dependency.source_root)
                .map_err(|_| {
                    DriverError::InvalidInput(format!(
                        "dependency source file `{}` is outside source root `{}`",
                        real_path.display(),
                        dependency.source_root.display()
                    ))
                })?;
            if !paths.insert(real_path.clone()) {
                return Err(DriverError::InvalidInput(format!(
                    "source dependency `{}` maps to duplicate source path `{}`",
                    dependency.import_root,
                    real_path.display()
                )));
            }
            let relative = real_path
                .strip_prefix(dependency.snapshot.package_root())
                .map_err(|_| {
                    DriverError::InvalidInput(
                        "runtime source path differs from its locked snapshot".into(),
                    )
                })?;
            let bytes = dependency.snapshot.file(relative).ok_or_else(|| {
                DriverError::InvalidInput(
                    "required runtime source is missing from its locked snapshot".into(),
                )
            })?;
            let text = std::str::from_utf8(bytes)
                .map_err(|_| {
                    DriverError::InvalidInput("locked runtime source is not UTF-8".into())
                })?
                .to_owned();
            let id = SourceId(next_id);
            next_id = next_id.saturating_add(1);
            let source = CoreSourceFile::new(id, Some(real_path.clone()), text.clone());
            loaded.sources.push((real_path.clone(), source));
            loaded.input.sources.push(SourceInput {
                id,
                path: Some(real_path),
                text,
                kind: SourceKind::DependencySourceOverlay {
                    package: dependency.package,
                    import_root: dependency.import_root.clone(),
                },
            });
        }
    }
    Ok(())
}

fn entry_from_package(
    prepared: &etas_package::PreparedPackage,
    flow: Option<String>,
    entry_policy: EntryPolicy,
) -> Result<ProjectEntry, DriverError> {
    if let Some(bin) = &prepared.selected_bin {
        return Ok(ProjectEntry {
            module: Some(ModulePath {
                segments: bin.module.split('.').map(str::to_owned).collect(),
            }),
            flow: flow.unwrap_or_else(|| bin.flow.clone()),
        });
    }
    if let Some(flow) = flow {
        return Err(DriverError::InvalidInput(format!(
            "package `{}` has no selected [[bin]] module for --flow `{flow}`; select a bin or use source/single-file mode",
            prepared.manifest.package.name
        )));
    }
    if entry_policy == EntryPolicy::Runnable {
        return Err(DriverError::InvalidInput(format!(
            "package `{}` has no selected [[bin]] module; select a bin or use source/single-file mode",
            prepared.manifest.package.name
        )));
    }
    Ok(fallback_entry(None))
}

fn fallback_entry(flow: Option<String>) -> ProjectEntry {
    ProjectEntry {
        module: None,
        flow: flow.unwrap_or_else(|| "main".to_owned()),
    }
}

fn source_kind(paths: &[PathBuf], all: bool) -> Option<SourceKind> {
    if all || paths.is_empty() || paths.iter().any(|path| path.is_dir()) {
        Some(SourceKind::SourceProjectFile)
    } else {
        Some(SourceKind::SingleFileInput)
    }
}

fn import_search_roots(project_root: &Path, paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut roots = vec![project_root.to_path_buf()];
    let current_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    for path in paths {
        let absolute = if path.is_absolute() {
            path.clone()
        } else {
            current_dir.join(path)
        };
        if absolute.is_file() {
            if let Some(root) = absolute.parent() {
                roots.push(root.to_path_buf());
            }
        } else if absolute.is_dir() {
            roots.push(absolute);
        }
    }
    roots.sort();
    roots.dedup();
    roots
}

fn standard_external_module_roots() -> Vec<ModulePath> {
    vec![ModulePath {
        segments: vec!["std".to_owned()],
    }]
}
