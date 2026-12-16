//! Explicit ABC target. The input must retain checked bodies and evidence.
//! This path does not read or write interpreter application images.
use super::{
    DriverError, DriverOptions, LoadProjectRequest, SourceDependencyMode, StdLinkage, application,
    compile_loaded_run, frontend_session, load_project, record_pipeline_profile,
};
pub use compiler::{AbcBundle, Compilation, Diagnostic, Emit, Product, SourceMap};
use etas_frontend::{CheckedProject, ExecutionTarget, ProjectOutput, SnapshotDetailLevel};
use etas_optimizing::{
    self as compiler, CompileRequest, TargetProfile,
    runtime::{self, RuntimeCatalog},
};
pub use runtime::{Engine, Execution};
use std::{
    fs,
    io::Write,
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

pub struct Settings {
    pub dir: PathBuf,
    pub volatile: bool,
    pub engine: Engine,
    pub policy: Option<PathBuf>,
    pub max_tool_rounds: Option<u32>,
}

fn check_entry(
    options: &DriverOptions,
    mut request: LoadProjectRequest,
) -> Result<ProjectOutput, DriverError> {
    request.source_dependency_mode = SourceDependencyMode::MetadataOnly;
    let loaded = load_project(options, request)?;
    // Dependency overlays can require another revision. Preserve incremental
    // checks for those projects and for any session with disk cache access.
    if !matches!(
        super::session_options(options)?.cache,
        etas_frontend::FrontendCacheConfig::MemoryOnly
    ) || loaded
        .package_environment
        .as_ref()
        .is_some_and(|env| !env.dependencies.is_empty())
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
    let session = frontend_session(options)?;
    let _span = options.profile.span_with_attrs(
        "frontend.check",
        "frontend",
        std::collections::BTreeMap::from([("phase".to_owned(), "metadata".to_owned())]),
    );
    let response = session
        .check_entry_once(loaded.loaded.input, options.profile.is_enabled())
        .map_err(|error| DriverError::FrontendSession(format!("{error:?}")))?;
    record_pipeline_profile(options, &response);
    options.profile.counter("runtime_overlay.iterations", 0);
    Ok(response.output)
}

// Only the checked revision crosses into lowering. Parsed sources, body
// artifacts and the other frontend outputs can be released immediately.
fn checked_input(
    options: &DriverOptions,
    request: LoadProjectRequest,
) -> Result<CheckedProject, Vec<Diagnostic>> {
    let output = check_entry(options, request)
        .map_err(|e| vec![Diagnostic::new("EABC_INPUT", e.to_string())])?;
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
) -> Result<Compilation, Vec<Diagnostic>> {
    options.execution_target = ExecutionTarget::Abc;
    options.residual_target = Some(Default::default());
    options.method_layout_format = None;
    options.std_provider.prepare_for_abc();
    let checked = checked_input(&options, request)?;
    let target = TargetProfile::default();
    let _span = options.profile.span("optimizing.compile", "compiler");
    let session = super::session_options(&options);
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
    if let Ok(session) = session
        && let etas_frontend::FrontendCacheConfig::Disk { root, access, .. } = session.cache
        && (access.can_write() || root.join("optimizing/v1/cache.sqlite").is_file())
        && let Some(secret) = cache_integrity_key(access.can_write())
        && let Ok(mut cache) = compiler::cache::DiskCache::open(
            &root.join("optimizing"),
            secret,
            access.can_read(),
            access.can_write(),
        )
    {
        return cache.compile(req);
    }
    compiler::compile(req)
}

fn display(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub struct Application {
    program: runtime::Program,
    bindings: runtime::HostBindings,
}
pub fn link(bundle: &AbcBundle) -> Result<Application, String> {
    let (program, bindings) = bundle.link_application()?;
    Ok(Application { program, bindings })
}
pub fn run(app: &Application, args: &[String], settings: &Settings) -> Result<Execution, String> {
    let mut policy = runtime::HostPolicy::load(settings.policy.as_deref())?;
    if let Some(rounds) = settings.max_tool_rounds {
        policy = policy.with_max_tool_rounds(rounds);
    }
    if settings.volatile {
        return policy.run_volatile(&app.program, &app.bindings, args, settings.engine);
    }
    policy.run(
        &settings.dir,
        &app.program,
        &app.bindings,
        args,
        settings.engine,
    )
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

pub fn publish(bundle: &AbcBundle, path: &Path) -> Result<String, String> {
    let map = bundle.verified_map_bytes()?;
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(display)?;
    let manifest = serde_json::to_vec(&bundle.manifest).map_err(display)?;
    let mut files = Vec::new();
    for (dest, bytes) in [
        (path.to_owned(), bundle.root.as_slice()),
        (sidecar(path, ".map"), map.as_slice()),
        (sidecar(path, ".manifest.json"), manifest.as_slice()),
    ] {
        let mut f = tempfile::NamedTempFile::new_in(dir).map_err(display)?;
        f.write_all(bytes).map_err(display)?;
        f.as_file().sync_all().map_err(display)?;
        files.push((dest, f));
    }
    // The receipt authenticates both the root and the map via the canonical
    // manifest. The manifest is the commit point and is always published last.
    let hash = digest(&manifest);
    let receipt = application::receipt(hash, true).map_err(display)?;
    fs::write(receipt, []).map_err(display)?;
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
    Ok(Application { program, bindings })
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
