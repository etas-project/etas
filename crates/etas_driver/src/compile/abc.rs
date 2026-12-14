//! Explicit ABC target. The input must retain checked bodies and evidence.
//! This path does not read or write interpreter application images.
use super::{DriverOptions, LoadProjectRequest, application, compile_runnable_project_with_loaded};
pub use compiler::{AbcBundle, Compilation, Diagnostic, Emit, Product};
use etas_frontend::{ExecutionTarget, SnapshotDetailLevel};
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
}

pub fn compile(
    options: &DriverOptions,
    request: LoadProjectRequest,
    emit: Emit,
    jobs: NonZeroUsize,
) -> Result<Compilation, Vec<Diagnostic>> {
    let mut options = options.clone();
    options.execution_target = ExecutionTarget::Abc;
    options.residual_target = Some(Default::default());
    options.method_layout_format = None;
    let input = compile_runnable_project_with_loaded(&options, request, SnapshotDetailLevel::Full)
        .map_err(|e| vec![Diagnostic::new("EABC_INPUT", e.to_string())])?;
    let output = input.response.output;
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
    let checked = output
        .checked
        .as_ref()
        .ok_or_else(|| vec![Diagnostic::new("EABC_INPUT", "expected full checked HIR")])?;
    let target = TargetProfile::default();
    let _span = options.profile.span("optimizing.compile", "compiler");
    let req = CompileRequest {
        checked,
        target: &target,
        abi: &RuntimeCatalog,
        emit,
        jobs,
        control: None,
    };
    if let Ok(session) = super::session_options(&options)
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
    bundle.validate(&TargetProfile::default(), &RuntimeCatalog)?;
    let mut bindings = runtime::HostBindings::default();
    for effect in &bundle.manifest.bindings {
        bindings.declare(&effect.interface, &effect.operation, &effect.binding)?;
    }
    Ok(Application {
        program: runtime::link(&bundle.root)?,
        bindings,
    })
}
pub fn run(app: &Application, args: &[String], settings: &Settings) -> Result<Execution, String> {
    let policy = runtime::HostPolicy::load(settings.policy.as_deref())?;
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
pub fn resume(id: &str, settings: &Settings) -> Result<Execution, String> {
    if settings.volatile {
        return Err("--volatile cannot resume a persisted procedure".into());
    }
    let id = runtime::procedure_id(id)?;
    runtime::HostPolicy::load(settings.policy.as_deref())?.resume(
        &settings.dir,
        id,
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
    link(bundle)?;
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(display)?;
    let manifest = serde_json::to_vec(&bundle.manifest).map_err(display)?;
    let map = serde_json::to_vec(&bundle.source_map).map_err(display)?;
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
    let bundle = AbcBundle {
        manifest: serde_json::from_slice(&manifest).map_err(display)?,
        root: fs::read(path).map_err(display)?,
        source_map: serde_json::from_slice(&fs::read(sidecar(path, ".map")).map_err(display)?)
            .map_err(display)?,
        dependencies: Default::default(),
    };
    link(&bundle)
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
