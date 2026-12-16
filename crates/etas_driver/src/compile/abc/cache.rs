//! The source index points at a verified ABC product. It is independent of
//! frontend snapshots and of the interpreter's application cache.
use super::{DriverOptions, cache_integrity_key, compiler};
use crate::{
    LoadedDriverProject,
    package_env::{external_package_key, stable_external_package_id},
    runtime_source::RuntimeSourceMaterializer,
    std_library::provider::StdProvider,
};

pub(super) fn open(options: &DriverOptions) -> Option<compiler::cache::DiskCache> {
    let etas_frontend::FrontendCacheConfig::Disk { root, access, .. } =
        super::super::session_options(options).ok()?.cache
    else {
        return None;
    };
    let path = root.join("optimizing");
    if !access.can_write() && !path.join("v1/cache.sqlite").is_file() {
        return None;
    }
    compiler::cache::DiskCache::open(
        &path,
        cache_integrity_key(access.can_write())?,
        access.can_read(),
        access.can_write(),
    )
    .ok()
}

pub(super) fn fingerprint(
    options: &DriverOptions,
    loaded: &LoadedDriverProject,
) -> Option<[u8; 32]> {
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
    let mut hash = blake3::Hasher::new_derive_key("etas.driver.abc-source.v2");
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
            &input.sources,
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
    Some(hash.finalize().into())
}
