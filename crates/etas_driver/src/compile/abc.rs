//! Explicit ABC target. The input must retain checked bodies and evidence.
//! This path does not read or write interpreter application images.
use super::{
    DriverError, DriverOptions, FrontendSessionOptions, LoadProjectRequest, SourceDependencyMode,
    StdLinkage, application, compile_loaded_run, frontend_session_with_library, load_project,
    record_pipeline_profile,
};
pub use compiler::{AbcBundle, Compilation, Diagnostic, Emit, Product, SourceMap, Training};
use etas_frontend::{CheckedProject, ExecutionTarget, ProjectOutput, SnapshotDetailLevel};
use etas_optimizing::{
    self as compiler, CompileRequest, TargetProfile,
    runtime::{self, RuntimeCatalog},
};
pub use runtime::{Engine, Execution};
use std::{
    fs,
    io::{Read, Write},
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

mod cache;

/// Process setup for the standalone CLI. A verified bundle hit and direct
/// execution never enter the compiler working set.
static COMPILATION_SETUP: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// Register the process-wide setup before issuing any compiler requests.
/// Hosts that manage their own allocator need no registration.
pub fn on_first_compilation(setup: fn()) {
    let _ = COMPILATION_SETUP.set(setup);
}

fn begin_compilation() {
    static START: std::sync::Once = std::sync::Once::new();
    if let Some(setup) = COMPILATION_SETUP.get() {
        START.call_once(*setup);
    }
}

pub struct Settings {
    pub dir: PathBuf,
    pub volatile: bool,
    pub engine: Engine,
    pub policy: Option<PathBuf>,
    pub native_cache: Option<(PathBuf, bool, bool)>,
    pub max_tool_rounds: Option<u32>,
}

fn check_entry(
    options: &DriverOptions,
    loaded: crate::LoadedDriverProject,
    revision: Option<&mut compiler::cache::Revision>,
) -> Result<ProjectOutput, DriverError> {
    // Dependency overlays can require a second checked revision. An
    // independent entry can retire its inference state before linking the
    // SDK even when the driver caches the resulting ABC bundle.
    if loaded
        .package_environment
        .as_ref()
        .is_some_and(crate::package_env::needs_source_overlay)
    {
        return Ok(compile_loaded_run(
            options,
            loaded,
            SnapshotDetailLevel::None,
            StdLinkage::Executable,
        )?
        .response
        .output);
    }
    let session = frontend_session_with_library(
        options,
        StdLinkage::Executable,
        FrontendSessionOptions::memory_only(),
    )?;
    let _span = options.profile.span_with_attrs(
        "frontend.check",
        "frontend",
        std::collections::BTreeMap::from([("phase".to_owned(), "metadata".to_owned())]),
    );
    let timing = options.profile.is_enabled();
    let response = if let Some(rev) = revision.filter(|r| r.persist || r.frontend.is_some()) {
        let previous = rev.frontend.take();
        session
            .check_entry_for_fir_snapshot(
                loaded.loaded.input,
                timing,
                previous,
                rev.persist,
                &options.profile,
            )
            .map(|(response, snapshot)| {
                rev.frontend = snapshot;
                response
            })
    } else {
        session.check_entry_for_fir(loaded.loaded.input, timing)
    }
    .map_err(|error| DriverError::FrontendSession(format!("{error:?}")))?;
    record_pipeline_profile(options, &response);
    options.profile.counter("runtime_overlay.iterations", 0);
    Ok(response.output)
}

// Only the checked revision crosses into lowering. Parsed sources, body
// artifacts and the other frontend outputs can be released immediately.
fn checked_input(
    options: &DriverOptions,
    loaded: crate::LoadedDriverProject,
    revision: Option<&mut compiler::cache::Revision>,
) -> Result<CheckedProject, Vec<Diagnostic>> {
    let output = check_entry(options, loaded, revision)
        .map_err(|e| vec![Diagnostic::new("EABC_INPUT", e.to_string())])?;
    if options.profile.is_enabled()
        && let Some(artifacts) = &output.effect_pipeline_artifacts
    {
        for (name, count) in [
            (
                "effects.external_implementations_bound",
                artifacts.external_implementations.len(),
            ),
            (
                "effects.external_summaries_bound",
                artifacts.external_summaries.len(),
            ),
            (
                "effects.external_defaults_bound",
                artifacts.external_defaults.len(),
            ),
        ] {
            options.profile.counter(name, count as u64);
        }
        for round in &artifacts.rounds {
            let prefix = format!("effects.round.{}", round.number);
            for (key, value) in [
                ("elapsed_ns", round.elapsed_ns),
                ("run_once_ns", round.run_once_ns),
                ("refine_ns", round.refine_ns),
                ("max_component_units", round.max_component_units as u64),
                ("peak_wave_units", round.peak_wave_units as u64),
                ("peak_wave_imports", round.peak_wave_imports as u64),
                ("shared_imports", round.shared_imports as u64),
                ("summary_duplicate_bytes", round.summary_duplicate_bytes),
                ("types_before", round.types_before as u64),
                ("types_after", round.types_after as u64),
                ("changed_expressions", round.changed_expressions as u64),
                ("changed_locals", round.changed_locals as u64),
                ("changed_bindings", round.changed_bindings as u64),
                ("changed_signatures", round.changed_signatures as u64),
                ("affected_units", round.affected_units as u64),
                ("sweeps", round.sweeps as u64),
                ("solved_components", round.solved_components as u64),
                ("reused_components", round.reused_components as u64),
                (
                    "reused_from_previous_round",
                    round.reused_from_previous_round as u64,
                ),
                ("parallel_components", round.parallel_components as u64),
                ("changed_facts", round.changed_facts as u64),
                ("invalidated_owners", round.invalidated_owners as u64),
                ("parallel_candidates", round.parallel_candidates as u64),
                (
                    "parallel_rejected_cost",
                    round.parallel_rejected_cost as u64,
                ),
                (
                    "parallel_rejected_dependency",
                    round.parallel_rejected_dependency as u64,
                ),
                (
                    "parallel_rejected_semantics",
                    round.parallel_rejected_semantics as u64,
                ),
                ("parallel_waves", round.parallel_waves as u64),
                (
                    "parallel_pending_after_narrow",
                    round.parallel_pending_after_narrow as u64,
                ),
                ("parallel_attempted", round.parallel_attempted as u64),
                (
                    "parallel_rejected_isolation",
                    round.parallel_rejected_isolation as u64,
                ),
                (
                    "serial_ready_components",
                    round.serial_ready_components as u64,
                ),
                ("trace_spec_units", round.trace_spec_units as u64),
                (
                    "trace_spec_total_units",
                    round.trace_spec_total_units as u64,
                ),
                (
                    "revision_equivalent_owners",
                    round.revision_equivalent_owners as u64,
                ),
                (
                    "revision_transferred_owners",
                    round.revision_transferred_owners as u64,
                ),
                (
                    "revision_replayed_units",
                    round.revision_replayed_units as u64,
                ),
                ("revision_shared_facts", round.revision_shared_facts as u64),
                (
                    "revision_checked_owners",
                    round.revision_checked_owners as u64,
                ),
                (
                    "revision_reused_owners",
                    round.revision_reused_owners as u64,
                ),
                ("callable_index_builds", round.callable_index_builds as u64),
                ("callable_queries", round.callable_queries as u64),
                (
                    "callable_unique_targets",
                    round.callable_unique_targets as u64,
                ),
                ("callable_cache_hits", round.callable_cache_hits as u64),
                ("callable_clears_unit", round.callable_clears_unit as u64),
                ("callable_clears_loop", round.callable_clears_loop as u64),
                (
                    "callable_clears_component",
                    round.callable_clears_component as u64,
                ),
                (
                    "callable_clears_environment",
                    round.callable_clears_environment as u64,
                ),
                (
                    "callable_clears_projection",
                    round.callable_clears_projection as u64,
                ),
                (
                    "callable_clears_materialize",
                    round.callable_clears_materialize as u64,
                ),
                ("callable_clears_sweep", round.callable_clears_sweep as u64),
                (
                    "metadata_specializations",
                    round.metadata_specializations as u64,
                ),
                (
                    "metadata_repeat_specializations",
                    round.metadata_repeat_specializations as u64,
                ),
                ("method_core_hits", round.method_core_hits as u64),
                ("method_core_entries", round.method_core_entries as u64),
                ("metadata_specialize_ns", round.metadata_specialize_ns),
                (
                    "metadata_repeat_specialize_ns",
                    round.metadata_repeat_specialize_ns,
                ),
                (
                    "descriptor_graphs_validated",
                    round.descriptor_graphs_validated as u64,
                ),
                ("discovery_ns", round.discovery_ns),
                ("parallel_solve_ns", round.parallel_solve_ns),
                ("serial_solve_ns", round.serial_solve_ns),
                ("delta_ns", round.delta_ns),
                ("materialize_ns", round.materialize_ns),
                ("indexes_ns", round.indexes_ns),
                ("standard_methods_ns", round.standard_methods_ns),
                ("external_metadata_ns", round.external_metadata_ns),
                ("revision_match_ns", round.revision_match_ns),
                ("revision_save_ns", round.revision_save_ns),
                ("reused_provenance", u64::from(round.reused_provenance)),
            ] {
                options.profile.counter(format!("{prefix}.{key}"), value);
            }
            for row in &round.invalidations {
                let owner = format!("{prefix}.sweep.{}.owner.{}", row.sweep, row.owner);
                for (kind, &count) in &row.reads {
                    options
                        .profile
                        .counter(format!("{owner}.reads.{kind}"), count as u64);
                }
                for cause in &row.causes {
                    options.profile.counter(format!("{owner}.cause.{cause}"), 1);
                }
                for (key, changed) in [
                    ("summary_changed", row.summary_changed),
                    ("origins_changed", row.origins_changed),
                    ("topology_changed", row.topology_changed),
                ] {
                    options
                        .profile
                        .counter(format!("{owner}.{key}"), u64::from(changed));
                }
            }
        }
    }
    let errors: Vec<_> = output
        .diagnostics
        .iter()
        .filter(|d| d.severity == etas_core::Severity::Error)
        .map(|d| {
            let s = d.primary.span;
            let mut diag = Diagnostic::new("EABC_FRONTEND", format!("{:?} {}", d.code, d.message));
            diag.pass = "frontend".into();
            diag.span = Some(compiler::fir::Origin {
                source: s.source.0,
                start: s.range.start.0,
                end: s.range.end.0,
                chain: vec![],
            });
            diag
        })
        .collect();
    if !errors.is_empty() {
        return Err(errors);
    }
    output
        .checked
        .ok_or_else(|| vec![Diagnostic::new("EABC_INPUT", "expected full checked HIR")])
}

pub fn compile(
    mut options: DriverOptions,
    request: LoadProjectRequest,
    emit: Emit,
    jobs: NonZeroUsize,
    training: Training,
) -> Result<Compilation, Vec<Diagnostic>> {
    configure_target(&mut options);
    let mut request = request;
    request.source_dependency_mode = SourceDependencyMode::MetadataOnly;
    let loaded = load_project(&options, request)
        .map_err(|e| vec![Diagnostic::new("EABC_INPUT", e.to_string())])?;
    compile_loaded(options, loaded, emit, jobs, training)
}

fn input_error(e: DriverError) -> Vec<Diagnostic> {
    vec![Diagnostic::new("EABC_INPUT", e.to_string())]
}

/// As for the HIR entry cache, authenticate the installed SDK before opening
/// its type tables. On a miss, keep the same source snapshot for compilation.
pub fn compile_installed(
    mut options: DriverOptions,
    mut request: LoadProjectRequest,
    emit: Emit,
    jobs: NonZeroUsize,
    training: Training,
    sysroot: Option<&Path>,
) -> Result<Compilation, Vec<Diagnostic>> {
    use crate::std_library::provider::StdProvider;
    configure_target(&mut options);
    request.source_dependency_mode = SourceDependencyMode::MetadataOnly;
    let mut project = crate::source::discover_project(&options, &request).map_err(input_error)?;
    let mut cache = if matches!(training, Training::Off) {
        cache::open(&options, &project.loaded.input)
    } else {
        None
    };
    let root = StdProvider::sysroot(sysroot).map_err(input_error)?;
    let early = if emit == Emit::Abc && cache.is_some() {
        let std = root.join("std");
        let manifest = crate::std_library::sdk::compatible_manifest(&std).map_err(input_error)?;
        cache::installed(&options, &mut project, &std, &manifest).map(|keys| (keys, manifest))
    } else {
        None
    };
    if let (Some(cache), Some((keys, _))) = (&mut cache, &early)
        && let Some(hit) = lookup(&options, cache, *keys, &project.loaded.input.options)
    {
        return Ok(hit);
    }
    // Once the exact product missed, the authenticated revision and the
    // SDK are independent reads. Do not use a speculative result until the
    // loaded SDK and final project options match the discovery snapshot.
    let input = &project.loaded.input.options;
    let profile = &options.profile;
    let (provider, revision) = std::thread::scope(|scope| {
        let reader = match (&mut cache, &early) {
            (Some(cache), Some((keys, _))) if jobs.get() > 1 && cache.can_prefetch_frontend() => {
                std::thread::Builder::new()
                    .spawn_scoped(scope, move || {
                        let _span = profile.span("abc.lookup_revision", "compiler");
                        cache.revision(keys.project, input, &TargetProfile::default())
                    })
                    .ok()
            }
            _ => None,
        };
        let provider = StdProvider::artifact_profiled(Some(&root), profile);
        let revision = reader.map(|r| r.join().unwrap_or_else(|e| std::panic::resume_unwind(e)));
        (provider, revision)
    });
    let initial_options = revision.as_ref().map(|_| input.clone());
    options.std_provider = provider.map_err(input_error)?;
    options.std_provider.prepare_for_abc();
    let loaded = project.load(&options).map_err(input_error)?;
    if let Some((keys, manifest)) = early
        && matches!(&options.std_provider, StdProvider::Artifact(p) if p.sdk.manifest == manifest && p.sdk.prepared_queries.is_some())
    {
        let revision =
            revision.filter(|_| initial_options.as_ref() == Some(&loaded.loaded.input.options));
        return compile_miss(
            options,
            loaded,
            emit,
            jobs,
            training,
            cache,
            Some((keys, revision)),
        );
    }
    compile_cached(options, loaded, emit, jobs, training, cache)
}

fn lookup(
    options: &DriverOptions,
    cache: &mut compiler::cache::DiskCache,
    keys: cache::Keys,
    compile_options: &etas_frontend::ProjectCompileOptions,
) -> Option<Compilation> {
    let _span = options.profile.span("abc.lookup_bundle", "compiler");
    let hit = cache.lookup_abc(
        keys.source,
        compile_options,
        &TargetProfile::default(),
        &RuntimeCatalog,
    )?;
    options.profile.counter("abc.source_cache_hits", 1);
    if options.profile.is_enabled() {
        options.profile.counter("frontend.parsed_source_files", 0);
        options.profile.counter("frontend.reused_parsed_sources", 0);
        super::record_body_counts(options, Default::default(), 0, 0);
    }
    Some(hit)
}

pub(super) fn configure_target(options: &mut DriverOptions) {
    // Without a readable cache the request already needs compilation.
    if matches!(
        options.cache_mode,
        super::DriverCacheMode::Off | super::DriverCacheMode::WriteOnly
    ) {
        begin_compilation();
    }
    options.execution_target = ExecutionTarget::Abc;
    options.residual_target = Some(Default::default());
    options.method_layout_format = None;
    options.std_provider.prepare_for_abc();
}

pub(super) fn compile_loaded(
    options: DriverOptions,
    loaded: crate::LoadedDriverProject,
    emit: Emit,
    jobs: NonZeroUsize,
    training: Training,
) -> Result<Compilation, Vec<Diagnostic>> {
    let cache = if matches!(training, Training::Off) {
        cache::open(&options, &loaded.loaded.input)
    } else {
        None
    };
    compile_cached(options, loaded, emit, jobs, training, cache)
}

fn compile_cached(
    options: DriverOptions,
    loaded: crate::LoadedDriverProject,
    emit: Emit,
    jobs: NonZeroUsize,
    training: Training,
    mut cache: Option<compiler::cache::DiskCache>,
) -> Result<Compilation, Vec<Diagnostic>> {
    let keys = if emit == Emit::Abc && cache.is_some() {
        cache::fingerprint(&options, &loaded)
    } else {
        None
    };
    if let (Some(cache), Some(keys)) = (&mut cache, keys)
        && let Some(hit) = lookup(&options, cache, keys, &loaded.loaded.input.options)
    {
        return Ok(hit);
    }
    compile_miss(
        options,
        loaded,
        emit,
        jobs,
        training,
        cache,
        keys.map(|keys| (keys, None)),
    )
}

fn compile_miss(
    options: DriverOptions,
    loaded: crate::LoadedDriverProject,
    emit: Emit,
    jobs: NonZeroUsize,
    training: Training,
    mut cache: Option<compiler::cache::DiskCache>,
    indexed: Option<(cache::Keys, Option<compiler::cache::Revision>)>,
) -> Result<Compilation, Vec<Diagnostic>> {
    begin_compilation();
    let target = TargetProfile::default();
    let source = indexed.as_ref().map(|(keys, _)| keys.source);
    let mut revision = if let (Some(cache), Some((keys, prepared))) = (&mut cache, indexed)
        && cache.has_revision_layers(&loaded.loaded.input.options)
        && !loaded
            .package_environment
            .as_ref()
            .is_some_and(crate::package_env::needs_source_overlay)
    {
        Some(prepared.unwrap_or_else(|| {
            let _span = options.profile.span("abc.lookup_revision", "compiler");
            cache.revision(keys.project, &loaded.loaded.input.options, &target)
        }))
    } else {
        None
    };
    // Page and scratch admission only. Never change the semantic limits,
    // optimization level, worker pool size, or cache identity with this knob.
    let bytes = std::env::var_os("ETAS_COMPILER_MEMORY_BYTES")
        .map(|value| {
            value
                .to_str()
                .and_then(|s| s.parse::<NonZeroUsize>().ok())
                .ok_or_else(|| {
                    vec![Diagnostic::new(
                        "EABC_INPUT",
                        "ETAS_COMPILER_MEMORY_BYTES must be a positive integer",
                    )]
                })
        })
        .transpose()?
        .map_or(96 << 20, NonZeroUsize::get);
    let executor = etas_utils::CompilerExecutor::for_compilation(jobs.get(), bytes);
    let profile = options.profile.clone();
    let result = executor.scope(|| {
        let checked = checked_input(&options, loaded, revision.as_mut())?;
        let _span = options.profile.span("optimizing.compile", "compiler");
        // The driver retains the SDK restoration caches. Lowering only needs
        // the resolved project and the cache configuration.
        drop(options);
        let req = CompileRequest {
            checked,
            target: &target,
            abi: &RuntimeCatalog,
            emit,
            jobs,
            control: None,
        };
        if let Some(mut cache) = cache {
            return cache.compile_revision(req, source, revision);
        }
        compiler::compile_training(req, training)
    });
    executor.memory_budget().report(&profile);
    result
}

fn display(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub struct Application {
    program: runtime::Program,
    bindings: runtime::HostBindings,
    training: Option<(compiler::TrainingRun, PathBuf)>,
}
pub fn link(bundle: &AbcBundle) -> Result<Application, String> {
    let (program, bindings) = bundle.link_application()?;
    Ok(Application {
        program,
        bindings,
        training: None,
    })
}
pub fn run(app: &Application, args: &[String], settings: &Settings) -> Result<Execution, String> {
    let mut policy = runtime::HostPolicy::load(settings.policy.as_deref())?;
    if settings.engine != Engine::Interp
        && let Some((root, read, write)) = &settings.native_cache
        && let Some(secret) = cache_integrity_key(*write)
    {
        // SAFETY: the application receipt directory is user-private. It holds
        // the local integrity key independently of the untrusted object cache.
        let cache =
            unsafe { runtime::ObjectCache::new(root.join("native/v1"), secret, *read, *write) };
        policy = policy.with_native_cache(cache);
    }
    if let Some(rounds) = settings.max_tool_rounds {
        policy = policy.with_max_tool_rounds(rounds);
    }
    let counts = app.training.as_ref().map(|_| app.program.profile());
    if let Some(counts) = &counts {
        policy = policy.with_profile(counts.clone());
    }
    let result = if settings.volatile {
        policy.run_volatile(&app.program, &app.bindings, args, settings.engine)
    } else {
        policy.run(
            &settings.dir,
            &app.program,
            &app.bindings,
            args,
            settings.engine,
        )
    }?;
    if result.result.is_some()
        && let (Some((run, path)), Some(counts)) = (&app.training, counts)
    {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut file = tempfile::NamedTempFile::new_in(dir).map_err(display)?;
        let summary = run.summarize(counts.snapshot());
        {
            let mut out = std::io::BufWriter::new(&mut file);
            serde_json::to_writer(&mut out, &summary).map_err(display)?;
            out.flush().map_err(display)?;
        }
        file.persist(path).map_err(display)?;
    }
    Ok(result)
}
fn sidecar(path: &Path, extension: &str) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(extension);
    p.into()
}
fn digest(manifest: &[u8]) -> blake3::Hash {
    let mut h = blake3::Hasher::new_derive_key("etas trusted ABC application v1");
    h.update(manifest);
    h.finalize()
}

// A cache hit already owns all three output buffers. Compare the existing
// files in bounded chunks, including an EOF check in case a file grew.
fn matches_output(path: &Path, bytes: &[u8]) -> bool {
    if !path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() == bytes.len() as u64)
    {
        return false;
    }
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut buffer = [0u8; 64 * 1024];
    for expected in bytes.chunks(buffer.len()) {
        let actual = &mut buffer[..expected.len()];
        if file.read_exact(actual).is_err() || actual != expected {
            return false;
        }
    }
    matches!(file.read(&mut buffer[..1]), Ok(0))
}

pub fn publish(bundle: &AbcBundle, path: &Path) -> Result<String, String> {
    let map = bundle.publication_map()?;
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(display)?;
    let manifest = serde_json::to_vec(&bundle.manifest).map_err(display)?;
    let hash = digest(&manifest);
    let mut files = Vec::new();
    let parts = [
        (path.to_owned(), bundle.root.as_slice()),
        (sidecar(path, ".map"), map.as_ref()),
        (sidecar(path, ".manifest.json"), manifest.as_slice()),
    ];
    // Preserve the existing publication only when *all* bytes still match.
    // Otherwise republish the three files with the manifest last.
    let unchanged = parts
        .iter()
        .rev()
        .all(|(dest, bytes)| matches_output(dest, bytes));
    for (dest, bytes) in parts.into_iter().filter(|_| !unchanged) {
        let mut f = tempfile::NamedTempFile::new_in(dir).map_err(display)?;
        f.write_all(bytes).map_err(display)?;
        files.push((dest, f));
    }
    // Like HIR outputs these files are rebuildable. Stage complete writes
    // and use atomic replacement for visibility. A power loss can require
    // recompilation. Loaders authenticate all three files on every open.
    // The receipt authenticates both the root and the map via the canonical
    // manifest. The manifest is the commit point and is always published last.
    let receipt = application::receipt(hash, true).map_err(display)?;
    if !receipt.is_file() {
        fs::write(receipt, []).map_err(display)?;
    }
    for (dest, file) in files {
        file.persist(dest).map_err(display)?;
    }
    Ok(hash.to_hex().to_string())
}

pub fn load(path: &Path, expected: Option<&str>) -> Result<Application, String> {
    load_profiled(path, expected, &etas_utils::ProfileHandle::disabled())
}

pub fn load_profiled(
    path: &Path,
    expected: Option<&str>,
    profile: &etas_utils::ProfileHandle,
) -> Result<Application, String> {
    let read = profile.span("abc.read_bundle", "abc");
    let manifest = fs::read(sidecar(path, ".manifest.json")).map_err(display)?;
    let hash = digest(&manifest);
    match expected {
        Some(pin) if blake3::Hash::from_hex(pin).ok() != Some(hash) => {
            return Err("ABC manifest differs from the pinned digest".into());
        }
        None if !application::receipt(hash, false)
            .map_err(display)?
            .is_file() =>
        {
            return Err("unrecognized ABC application, compile locally or supply the publisher's trusted --digest".into());
        }
        _ => {}
    }
    let manifest: compiler::Manifest = serde_json::from_slice(&manifest).map_err(display)?;
    let root = fs::read(path).map_err(display)?;
    let map = fs::read(sidecar(path, ".map")).map_err(display)?;
    drop(read);
    let (program, bindings) = manifest.link_bytes(&root, &map, profile)?;
    let training = compiler::TrainingRun::load(&manifest, &program, &map)?.map(|run| {
        let output = path.with_extension("prof");
        (
            run,
            if output == path {
                sidecar(path, ".prof")
            } else {
                output
            },
        )
    });
    Ok(Application {
        program,
        bindings,
        training,
    })
}

// The build tree may be shared or restored from an external cache. A writer
// there cannot cause a new executable to acquire a local application receipt.
fn cache_integrity_key(create: bool) -> Option<[u8; 32]> {
    let dir = application::receipt_directory(create).ok()?;
    let path = dir.join("abc-cache-key-v1");
    if create && !path.exists() {
        let mut file = tempfile::NamedTempFile::new_in(&dir).ok()?;
        let mut secret = [0u8; 32];
        getrandom::fill(&mut secret).ok()?;
        file.write_all(&secret).ok()?;
        if let Err(e) = file.persist_noclobber(&path)
            && e.error.kind() != std::io::ErrorKind::AlreadyExists
        {
            return None;
        }
    }
    fs::read(path).ok()?.try_into().ok()
}
