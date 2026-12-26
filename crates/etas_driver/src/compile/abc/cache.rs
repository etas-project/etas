//! The source index points at a verified ABC product. It is independent of
//! frontend snapshots and of the interpreter's application cache.
use super::{DriverOptions, cache_integrity_key, compiler};
use crate::{
    LoadedDriverProject,
    package_env::{external_package_key, stable_external_package_id},
    runtime_source::RuntimeSourceMaterializer,
    std_library::provider::StdProvider,
};

pub(super) fn open(
    options: &DriverOptions,
    input: &etas_frontend::ProjectInput,
) -> Option<compiler::cache::DiskCache> {
    let etas_frontend::FrontendCacheConfig::Disk { root, access, .. } =
        super::super::session_options(options).ok()?.cache
    else {
        return None;
    };
    let path = root.join("optimizing");
    if !access.can_write() && !path.join("v1").is_dir() {
        return None;
    }
    // Disable individual revision layers for paired cost measurements.
    // The regular cache mode still controls all reads and writes.
    let (frontend, fir) = match std::env::var("ETAS_ABC_REVISION_CACHE").as_deref() {
        Ok("frontend") => (true, false),
        Ok("fir") => (false, true),
        Ok("none") => (false, false),
        _ => (true, true),
    };
    Some(
        compiler::cache::DiskCache::indexed(
            &path,
            cache_integrity_key(access.can_write())?,
            access.can_read(),
            access.can_write(),
        )
        .for_project(&input.project_root)
        .with_revision_layers(frontend && input.supports_fir_snapshot(), fir)
        .with_profile(options.profile.clone()),
    )
}

#[derive(Clone, Copy)]
pub(super) struct Keys {
    pub source: [u8; 32],
    pub project: [u8; 32],
}

fn keys(mut hash: blake3::Hasher, input: &etas_frontend::ProjectInput) -> Option<Keys> {
    let project = hash.finalize().into();
    serde_json::to_writer(&mut hash, &input.sources).ok()?;
    Some(Keys {
        project,
        source: hash.finalize().into(),
    })
}

// Discovery has read the actual local files and locked package metadata.
// Only skip building the package environment when there are no overlays.
pub(super) fn installed(
    options: &DriverOptions,
    project: &mut crate::source::DiscoveredProject,
    root: &std::path::Path,
    manifest: &crate::std_library::sdk::StdSdkManifest,
) -> Option<Keys> {
    let _span = options.profile.span("abc.source_fingerprint", "compiler");
    let package = &project.package;
    if package
        .package_environment
        .as_ref()
        .is_some_and(crate::package_env::needs_source_overlay)
        || manifest.prepared_queries_hash.is_none()
    {
        return None;
    }
    let identity = manifest.identity().ok()?;
    if !crate::std_library::install_receipt::installed_artifact_is_trusted(&identity) {
        return None;
    }
    let input = &mut project.loaded.input;
    input.options.standard_library_mode = etas_frontend::StandardLibraryMode::Artifact;
    input.options.standard_library_artifact =
        Some(crate::std_library::provider::semantic_identity(manifest).ok()?);
    let mut hash = blake3::Hasher::new_derive_key("etas.driver.abc-installed.v1");
    serde_json::to_writer(
        &mut hash,
        &(
            crate::std_library::install_receipt::toolchain_build()?,
            env!("CARGO_PKG_VERSION"),
            etas_frontend::FRONTEND_COMPILER_VERSION,
            etas_frontend::FRONTEND_ARTIFACT_SCHEMA_VERSION,
            root.canonicalize().ok()?,
            identity,
            package.mode as u8,
            &package.package_root,
            &package.package_environment,
            &input.project_root,
            &input.source_root,
            &input.entry,
            &input.options,
        ),
    )
    .ok()?;
    keys(hash, input)
}

pub(super) fn fingerprint(options: &DriverOptions, loaded: &LoadedDriverProject) -> Option<Keys> {
    let _span = options.profile.span("abc.source_fingerprint", "compiler");
    let input = &loaded.loaded.input;
    // Loading has already validated the SDK version and receipt or source
    // archive. Include all manifest hashes, even prepared-analysis revisions.
    let sdk = match &options.std_provider {
        StdProvider::Artifact(provider) => Some(provider.sdk.manifest.identity().ok()?),
        StdProvider::Legacy => None,
        StdProvider::SourceBootstrap(_) => return None,
    };
    // The metadata-only source set can gain dependency bodies on a later
    // overlay. Verify their actual contents against the lock before reuse.
    let metadata = loaded.package_environment.as_ref();
    if let Some(environment) = metadata {
        let mut reader =
            RuntimeSourceMaterializer::new(loaded.package_root.as_deref()?, environment);
        let mut pending = environment.dependencies.iter().collect::<Vec<_>>();
        while let Some(dependency) = pending.pop() {
            if dependency.source.payload_checksum().is_some() {
                let id = stable_external_package_id(&external_package_key(dependency));
                reader
                    .locked_snapshot(id, &|| Ok::<(), std::convert::Infallible>(()))
                    .ok()?;
            }
            pending.extend(&dependency.dependencies);
        }
    }
    let mut hash = blake3::Hasher::new_derive_key("etas.driver.abc-source.v3");
    serde_json::to_writer(
        &mut hash,
        &(
            crate::std_library::install_receipt::toolchain_build()?,
            env!("CARGO_PKG_VERSION"),
            etas_frontend::FRONTEND_COMPILER_VERSION,
            etas_frontend::FRONTEND_ARTIFACT_SCHEMA_VERSION,
            sdk,
            &input.project_root,
            &input.source_root,
            &input.entry,
            &input.options,
            input.environment.canonical_environment_fingerprint(),
            input
                .environment
                .canonical_dependency_metadata_fingerprints(),
            // Include the locked payload of each transitive dependency, even
            // when its public interface and version have not changed.
            metadata,
        ),
    )
    .ok()?;
    keys(hash, input)
}
