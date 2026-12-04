//! Standalone, checked application entries. Runtime configuration is supplied by exec.
use super::entry::{cache_for_inputs, compile_entry, dependencies_match, restored_entry};
use crate::{
    DriverError, DriverOptions, LoadProjectRequest, RunnableEntry, SourceDependencyMode,
    source::discover_project,
    std_library::{provider::StdProvider, sdk::compatible_manifest},
};
use etas_frontend::{CachedRunEntry, CheckedProgram, DiskCacheAccess, ExternalPackageId};
use etas_utils::ProfileHandle;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const MAGIC: &[u8; 8] = b"ETASAPP3";

#[derive(Serialize, Deserialize)]
struct Header {
    build: String,
    sdk: String,
    inputs: String,
    dependencies: BTreeSet<ExternalPackageId>,
    flow: String,
}

pub enum ApplicationBuild {
    Ready { digest: String, reused: bool },
    Diagnostics(RunnableEntry),
}

struct Image {
    header: Header,
    payload: Vec<u8>,
    digest: blake3::Hash,
}

fn invalid(message: impl Into<String>) -> DriverError {
    DriverError::InvalidInput(message.into())
}

fn io(path: &Path, source: std::io::Error) -> DriverError {
    DriverError::Io {
        path: path.to_owned(),
        source,
    }
}

fn receipt_directory(create: bool) -> Result<PathBuf, DriverError> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .ok_or_else(|| invalid("no per-user state directory for compiled application receipts"))?;
    let path = base.join("etas/compiled-applications");
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    if create {
        builder.create(&path).map_err(|e| io(&path, e))?;
    }
    let stat = match fs::symlink_metadata(&path) {
        Ok(stat) => stat,
        Err(error) if !create && error.kind() == std::io::ErrorKind::NotFound => return Ok(path),
        Err(error) => return Err(io(&path, error)),
    };
    if !stat.is_dir() {
        return Err(invalid("application receipt path must be a directory"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if stat.permissions().mode() & 0o077 != 0 {
            return Err(invalid("application receipt directory must be private"));
        }
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        if stat.uid() != rustix::process::geteuid().as_raw() {
            return Err(invalid(
                "application receipt directory belongs to another user",
            ));
        }
    }
    Ok(path)
}

fn receipt(hash: blake3::Hash, create: bool) -> Result<PathBuf, DriverError> {
    Ok(receipt_directory(create)?.join(hash.to_hex().as_str()))
}

impl Image {
    fn read(path: &Path, expected: Option<&str>) -> Result<Self, DriverError> {
        let mut bytes = fs::read(path).map_err(|e| io(path, e))?;
        let digest = blake3::hash(&bytes);
        match expected {
            Some(hash) if blake3::Hash::from_hex(hash).ok() != Some(digest) => {
                return Err(invalid(
                    "application artifact digest differs from the pinned digest",
                ));
            }
            None if !receipt(digest, false)?.is_file() => {
                return Err(invalid(
                    "unrecognized application artifact: compile locally or supply the publisher's trusted --digest",
                ));
            }
            _ => {}
        }
        let data = bytes
            .strip_prefix(MAGIC)
            .ok_or_else(|| invalid("unsupported application artifact format"))?;
        let (size, body) = data
            .split_at_checked(4)
            .ok_or_else(|| invalid("truncated application header"))?;
        let len = u32::from_le_bytes(size.try_into().unwrap()) as usize;
        let (header, _) = body
            .split_at_checked(len)
            .ok_or_else(|| invalid("truncated application metadata"))?;
        let header = serde_json::from_slice(header)
            .map_err(|e| invalid(format!("invalid application metadata: {e}")))?;
        bytes.drain(..MAGIC.len() + 4 + len);
        Ok(Self {
            header,
            payload: bytes,
            digest,
        })
    }
}

fn publish(path: &Path, header: &Header, payload: &[u8]) -> Result<String, DriverError> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
    let tmp = dir.join(format!(
        ".etas-app-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let meta = serde_json::to_vec(header).map_err(|e| invalid(e.to_string()))?;
    let size = u32::try_from(meta.len())
        .map_err(|_| invalid("application metadata exceeds format limit"))?
        .to_le_bytes();
    let mut file = opts.open(&tmp).map_err(|e| io(&tmp, e))?;
    let result = (|| {
        let mut hash = blake3::Hasher::new();
        for part in [MAGIC.as_slice(), &size, &meta, payload] {
            file.write_all(part).map_err(|e| io(&tmp, e))?;
            hash.update(part);
        }
        drop(file);
        let digest = hash.finalize();
        let receipt = receipt(digest, true)?;
        fs::write(&receipt, []).map_err(|e| io(&receipt, e))?;
        fs::rename(&tmp, path).map_err(|e| io(path, e))?;
        Ok(digest.to_hex().to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub fn compile(
    mut options: DriverOptions,
    mut request: LoadProjectRequest,
    sysroot: Option<&Path>,
    build: &str,
    path: &Path,
    encode: impl FnOnce(
        &CheckedProgram,
        &[etas_core::Diagnostic],
        &ProfileHandle,
    ) -> Result<Vec<u8>, String>,
) -> Result<ApplicationBuild, DriverError> {
    request.source_dependency_mode = SourceDependencyMode::MetadataOnly;
    let flow = request.flow.clone().unwrap_or_else(|| "main".into());
    let sysroot = StdProvider::sysroot(sysroot)?;
    let root = sysroot.join("std");
    let manifest = compatible_manifest(&root)?;
    let sdk = manifest.identity()?;
    let project = discover_project(&options, &request)?;
    let inputs = cache_for_inputs(
        &project,
        &root,
        &manifest,
        PathBuf::new(),
        build,
        DiskCacheAccess::Disabled,
    )
    .ok_or_else(|| invalid("cannot fingerprint application build inputs"))?
    .fingerprint();
    if let Ok(previous) = Image::read(path, None)
        && previous.header.inputs == inputs
        && previous.header.sdk == sdk
        && previous.header.build == build
        && previous.header.flow == flow
        && dependencies_match(&project, &previous.header.dependencies)
    {
        options.profile.counter("compile.artifact_hit", 1);
        return Ok(ApplicationBuild::Ready {
            digest: previous.digest.to_hex().to_string(),
            reused: true,
        });
    }
    options.profile.counter("compile.artifact_hit", 0);
    options.std_provider = StdProvider::artifact_for_run(Some(&sysroot), &options.profile)?;
    let result = compile_entry(&options, project, None)?;
    let Some(program) = result.checked.as_ref().filter(|_| {
        !result
            .diagnostics
            .iter()
            .any(|d| d.severity == etas_core::Severity::Error)
    }) else {
        return Ok(ApplicationBuild::Diagnostics(result));
    };
    let _span = options.profile.span("compile.prepare_artifact", "driver");
    let payload = encode(program, &result.diagnostics, &options.profile).map_err(invalid)?;
    let header = Header {
        build: build.into(),
        sdk,
        inputs,
        flow,
        dependencies: CachedRunEntry::dependency_sources(program),
    };
    Ok(ApplicationBuild::Ready {
        digest: publish(path, &header, &payload)?,
        reused: false,
    })
}

pub fn load(
    path: &Path,
    build: &str,
    sysroot: Option<&Path>,
    digest: Option<&str>,
    profile: &ProfileHandle,
) -> Result<(String, RunnableEntry), DriverError> {
    load_with_layout(path, build, sysroot, digest, profile, None)
        .map(|image| (image.flow, image.entry))
}

pub struct LoadedApplication {
    pub flow: String,
    pub entry: RunnableEntry,
    pub digest: blake3::Hash,
}

pub fn load_with_layout(
    path: &Path,
    build: &str,
    sysroot: Option<&Path>,
    digest: Option<&str>,
    profile: &ProfileHandle,
    method_layout: Option<[u8; 8]>,
) -> Result<LoadedApplication, DriverError> {
    let _span = profile.span("exec.load_artifact", "driver");
    let image = Image::read(path, digest)?;
    let identity = compatible_manifest(&StdProvider::sysroot(sysroot)?.join("std"))?.identity()?;
    if image.header.build != build || image.header.sdk != identity {
        return Err(invalid(
            "application artifact requires a different toolchain build or SDK; recompile the application",
        ));
    }
    let checked = match method_layout {
        Some(format) => {
            CachedRunEntry::decode_with_declaration_layout(image.payload, profile, format)
        }
        None => CachedRunEntry::decode_for_execution(image.payload, profile),
    }
    .ok_or_else(|| invalid("cannot restore checked application entry"))?;
    Ok(LoadedApplication {
        flow: image.header.flow,
        entry: restored_entry(checked),
        digest: image.digest,
    })
}
