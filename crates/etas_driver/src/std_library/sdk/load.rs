use std::{
    path::{Component, Path, PathBuf},
    sync::{Arc, OnceLock},
};

use etas_frontend::library_hir::{
    LibraryHirImage,
    objects::{LibraryObjectIndex, ObjectUse},
};
use etas_package_metadata::{
    ARTIFACT_SCHEMA_VERSION, MetadataArtifactError, MetadataSectionKind,
    package_metadata_from_package_graph_payload, validate_artifact_schema,
};

use super::{
    EFFECT_ANALYSIS_PATH, INTERPRETER_LAYOUT_PATH, PREPARED_QUERIES_PATH, STD_SDK_SCHEMA,
    STD_TOOLCHAIN_ID, StdSdkManifest, invalid, read_file,
};
use crate::DriverError;

#[derive(Clone, Debug)]
pub struct LoadedStdSdk {
    pub root: PathBuf,
    pub manifest: StdSdkManifest,
    public: Arc<OnceLock<Result<etas_package_metadata::PackageMetadata, String>>>,
    image: Arc<OnceLock<Result<LibraryHirImage, String>>>,
    // Separate from image(): these inputs can only be passed to the frontend
    // for a fresh proof, never published as installed checked facts.
    recheck_input: Option<Arc<LibraryHirImage>>,
    pub(crate) object_index:
        Arc<OnceLock<Result<Arc<etas_frontend::library_hir::objects::LibraryObjectIndex>, String>>>,
    pub(crate) prepared_queries: Option<super::PreparedStdQueries>,
}

impl LoadedStdSdk {
    #[cfg(feature = "abc")]
    pub(crate) fn release_recomputed_analysis(&mut self) {
        // A manifest with prepared queries goes through load_sdk's receipt
        // check. Older SDKs may have an independently trusted analysis.
        if self.prepared_queries.is_some()
            || (self.manifest.effect_analysis_hash.is_some()
                && self.manifest.prepared_queries_hash.is_none())
        {
            return;
        }
        // The provider already validated the complete image and built its
        // query registry. Leave any image shared with another client intact.
        let Some(cache) = Arc::get_mut(&mut self.image) else {
            return;
        };
        if !matches!(cache.get(), Some(Ok(_))) {
            return;
        }
        let mut image = cache
            .take()
            .and_then(Result::ok)
            .expect("validated SDK image");
        image.effects = Arc::default();
        image.effect_registry = Arc::default();
        image.concurrency = Arc::default();
        image.cpu_parallel = Arc::default();
        image.kernels = Arc::default();
        image.semantic_dependencies = Arc::default();
        self.recheck_input = Some(Arc::new(image));
    }

    pub(crate) fn image_for_restore(
        &self,
        installed: bool,
        single_use: bool,
        index: Option<Arc<LibraryObjectIndex>>,
        profile: &etas_utils::ProfileHandle,
    ) -> Result<LibraryHirImage, DriverError> {
        if installed && single_use && self.image.get().is_none() {
            return self.read_image_profiled(profile, ObjectUse::SingleCompilation, index);
        }
        if !installed && let Some(input) = &self.recheck_input {
            return Ok(input.as_ref().clone());
        }
        self.image().cloned()
    }

    pub fn image(&self) -> Result<&LibraryHirImage, DriverError> {
        self.image
            .get_or_init(|| self.read_image().map_err(|e| e.to_string()))
            .as_ref()
            .map_err(invalid)
    }

    pub fn public(&self) -> Result<&etas_package_metadata::PackageMetadata, DriverError> {
        self.public
            .get_or_init(|| self.read_public().map_err(|e| e.to_string()))
            .as_ref()
            .map_err(invalid)
    }

    fn read_image(&self) -> Result<LibraryHirImage, DriverError> {
        self.read_image_profiled(
            &etas_utils::ProfileHandle::disabled(),
            ObjectUse::Reusable,
            None,
        )
    }

    fn read_image_profiled(
        &self,
        profile: &etas_utils::ProfileHandle,
        usage: ObjectUse,
        index: Option<Arc<LibraryObjectIndex>>,
    ) -> Result<LibraryHirImage, DriverError> {
        let index = match index {
            Some(index) => index,
            None => self.object_index(usage)?,
        };
        profile.counter(
            "std.full_catalog.single_use",
            u64::from(usage == ObjectUse::SingleCompilation),
        );
        let definitions = index.definitions.keys().copied().collect();
        profile.counter(
            "std.full_catalog.visible_definitions",
            index.definitions.len() as u64,
        );
        self.assemble_objects(
            index,
            &definitions,
            profile,
            etas_frontend::DiskCacheAccess::disabled(),
            &self.manifest.identity()?,
            usage,
        )
    }

    fn read_public(&self) -> Result<etas_package_metadata::PackageMetadata, DriverError> {
        let path = self.root.join(&self.manifest.artifact);
        let bytes = read_file(&path)?;
        matches(
            &path,
            "public artifact digest",
            &etas_package_metadata::blake3_hash(&bytes),
            &self.manifest.artifact_hash,
        )?;
        let archive =
            etas_package_metadata::decode_metadata_artifact(&path, &bytes).map_err(invalid)?;
        let graph = archive
            .sections
            .get(&MetadataSectionKind::PackageGraph)
            .ok_or_else(|| invalid("std artifact has no public graph"))?;
        package_metadata_from_package_graph_payload(graph).map_err(invalid)
    }

    pub(crate) fn load_bundle_file(
        &self,
        file: &super::StdBundleFile,
    ) -> Result<Vec<u8>, DriverError> {
        Self::read_bundle_file(&self.root, file)
    }

    pub(super) fn read_bundle_file(
        root: &Path,
        file: &super::StdBundleFile,
    ) -> Result<Vec<u8>, DriverError> {
        let path = relative_file(root, &file.path)?;
        let bytes = read_file(&path)?;
        matches(
            &path,
            "module bundle digest",
            &etas_package_metadata::blake3_hash(&bytes),
            &file.hash,
        )?;
        match &file.base {
            Some(base) => super::delta::decode(&Self::read_bundle_file(root, base)?, &bytes),
            None => Ok(bytes),
        }
    }

    pub(crate) fn load_runtime_layouts(&self) -> Result<Option<std::sync::Arc<[u8]>>, DriverError> {
        let Some(expected) = &self.manifest.interpreter_layout_hash else {
            return Ok(None);
        };
        let path = self.root.join(INTERPRETER_LAYOUT_PATH);
        let bytes = read_file(&path)?;
        matches(
            &path,
            "runtime layouts digest",
            &etas_package_metadata::blake3_hash(&bytes),
            expected,
        )?;
        Ok(Some(bytes.into()))
    }

    pub(crate) fn load_effect_analysis(&self, expected_hash: &str) -> Result<Vec<u8>, DriverError> {
        let path = self.root.join(EFFECT_ANALYSIS_PATH);
        let bytes = read_file(&path)?;
        matches(
            &path,
            "Effect analysis digest",
            etas_package_metadata::blake3_hash(&bytes).as_str(),
            expected_hash,
        )?;
        let mut archive =
            etas_package_metadata::decode_metadata_artifact(&path, &bytes).map_err(invalid)?;
        archive
            .sections
            .remove(&MetadataSectionKind::LibraryBodies)
            .ok_or_else(|| {
                invalid(format!(
                    "{}: installed SDK has no solved Effect analysis",
                    path.display()
                ))
            })
    }
}

/// Load a complete installed std with no handwritten registry construction or
/// per-symbol fallback. Checked-program publication follows in the frontend.
pub fn load_standard_library_sdk(sysroot: &Path) -> Result<LoadedStdSdk, DriverError> {
    load_sdk(sysroot, None, None)
}

pub(crate) fn compatible_manifest(root: &Path) -> Result<StdSdkManifest, DriverError> {
    let manifest_path = root.join("manifest.json");
    let manifest: StdSdkManifest = serde_json::from_slice(&read_file(&manifest_path)?)
        .map_err(|error| invalid(format!("{}: {error}", manifest_path.display())))?;
    matches(
        &manifest_path,
        "SDK schema",
        &manifest.schema,
        &STD_SDK_SCHEMA,
    )?;
    matches(
        &manifest_path,
        "metadata schema",
        &manifest.metadata_schema,
        &ARTIFACT_SCHEMA_VERSION,
    )?;
    matches(
        &manifest_path,
        "compiler",
        manifest.compiler_version.as_str(),
        etas_frontend::FRONTEND_COMPILER_VERSION,
    )?;
    matches(
        &manifest_path,
        "toolchain",
        manifest.toolchain_id.as_str(),
        STD_TOOLCHAIN_ID,
    )?;
    matches(
        &manifest_path,
        "target",
        manifest.target.as_str(),
        env!("ETAS_STD_TARGET"),
    )?;
    matches(
        &manifest_path,
        "binding ABI",
        manifest.native_binding_abi.as_str(),
        env!("ETAS_STD_NATIVE_ABI"),
    )?;
    matches(
        &manifest_path,
        "std contract",
        manifest.std_contract.as_str(),
        env!("ETAS_STD_CONTRACT"),
    )?;
    matches(&manifest_path, "package", manifest.package.as_str(), "std")?;
    Ok(manifest)
}

pub(crate) fn load_sdk(
    sysroot: &Path,
    built: Option<(&StdSdkManifest, LibraryHirImage)>,
    signatures: Option<&etas_utils::ProfileHandle>,
) -> Result<LoadedStdSdk, DriverError> {
    let root = sysroot.join("std");
    let manifest = compatible_manifest(&root)?;
    let manifest_path = root.join("manifest.json");
    if let Some((expected, _)) = &built
        && *expected != &manifest
    {
        return Err(invalid("installed SDK manifest changed during publication"));
    }
    if let Some(expected) = &manifest.prepared_queries_hash
        && super::super::install_receipt::installed_artifact_is_trusted(&manifest.identity()?)
    {
        let path = root.join(PREPARED_QUERIES_PATH);
        let bytes = read_file(&path)?;
        matches(
            &path,
            "prepared queries digest",
            &etas_package_metadata::blake3_hash(&bytes),
            expected,
        )?;
        let mut sdk = LoadedStdSdk {
            root,
            manifest,
            public: Arc::default(),
            image: Arc::default(),
            recheck_input: None,
            object_index: Arc::default(),
            prepared_queries: None,
        };
        sdk.prepared_queries = Some(super::decode_queries(
            &bytes,
            signatures.map(|profile| (&sdk, profile)),
        )?);
        return Ok(sdk);
    }
    let package = etas_package::read_manifest(&root)?;
    matches(
        &manifest_path,
        "package version",
        manifest.version.as_str(),
        package.package.version.as_str(),
    )?;
    matches(
        &manifest_path,
        "edition",
        manifest.edition.as_str(),
        package.package.edition.as_str(),
    )?;
    matches(
        &manifest_path,
        "source digest",
        &manifest.source_payload_hash,
        &etas_package::package_source_payload_hash(&root)?,
    )?;
    matches(
        &manifest_path,
        "manifest digest",
        &manifest.manifest_hash,
        &etas_package::package_manifest_hash(&root)?,
    )?;
    matches(
        &manifest_path,
        "lock digest",
        &manifest.dependency_lock_hash,
        &etas_package::package_dependency_lock_hash(&root)?,
    )?;
    let artifact_path = relative_file(&root, &manifest.artifact)?;
    let bytes = read_file(&artifact_path)?;
    matches(
        &artifact_path,
        "artifact digest",
        &etas_package_metadata::blake3_hash(&bytes),
        &manifest.artifact_hash,
    )?;
    let decoded =
        etas_package_metadata::decode_metadata_artifact(&artifact_path, &bytes).map_err(invalid)?;
    let header = &decoded.header;
    matches(
        &artifact_path,
        "package",
        header.package_id.as_str(),
        manifest.package.as_str(),
    )?;
    matches(
        &artifact_path,
        "version",
        header.package_version.as_str(),
        manifest.version.as_str(),
    )?;
    matches(
        &artifact_path,
        "compiler",
        header.compiler_version.as_str(),
        manifest.compiler_version.as_str(),
    )?;
    matches(
        &artifact_path,
        "source digest",
        &header.source_payload_hash,
        &manifest.source_payload_hash,
    )?;
    matches(
        &artifact_path,
        "manifest digest",
        &header.manifest_hash,
        &manifest.manifest_hash,
    )?;
    matches(
        &artifact_path,
        "lock digest",
        &header.dependency_lock_hash,
        &manifest.dependency_lock_hash,
    )?;
    let mut sdk = LoadedStdSdk {
        root: root.clone(),
        manifest: manifest.clone(),
        public: Arc::default(),
        image: Arc::default(),
        recheck_input: None,
        object_index: Arc::default(),
        prepared_queries: None,
    };
    let image = match built {
        Some((_, image)) => {
            let objects = &manifest.checked_objects;
            for file in [&objects.index, &objects.shared]
                .into_iter()
                .chain(objects.modules.values())
            {
                sdk.load_bundle_file(file)?;
            }
            image
        }
        None => sdk.read_image()?,
    };
    matches(
        &artifact_path,
        "body schema",
        &image.schema,
        &manifest.body_schema,
    )?;
    let owner = etas_code::PackageKey::from_name_and_version(&manifest.package, &manifest.version)
        .map_err(invalid)?;
    if image.package != owner {
        return Err(invalid(format!(
            "{}: checked bodies have a different package owner",
            artifact_path.display()
        )));
    }
    matches(
        &artifact_path,
        "body std contract",
        &image.std_contract,
        &manifest.std_contract,
    )?;
    image
        .native_registry
        .clone()
        .into_registry()
        .map_err(invalid)?;
    let body_sources = image
        .sources
        .iter()
        .map(|source| {
            (
                source.relative_path.clone(),
                etas_package_metadata::blake3_hash(source.text.as_bytes()),
            )
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    if body_sources != manifest.sources {
        return Err(invalid(format!(
            "{}: checked body sources differ from the SDK source index",
            artifact_path.display()
        )));
    }
    for (relative, expected) in &manifest.sources {
        let path = relative_file(&root, relative)?;
        matches(
            &path,
            "source digest",
            &etas_package_metadata::blake3_hash(&read_file(&path)?),
            expected,
        )?;
    }
    validate_artifact_schema(header).map_err(invalid)?;
    let graph = decoded
        .sections
        .get(&MetadataSectionKind::PackageGraph)
        .ok_or_else(|| {
            MetadataArtifactError::invalid(
                &artifact_path,
                "package metadata artifact is missing package_graph section",
            )
        })
        .map_err(invalid)?;
    let public = package_metadata_from_package_graph_payload(graph).map_err(invalid)?;
    sdk.public = Arc::new(OnceLock::from(Ok(public)));
    sdk.image = Arc::new(OnceLock::from(Ok(image)));
    Ok(sdk)
}

pub(super) fn relative_file(root: &Path, path: &Path) -> Result<PathBuf, DriverError> {
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(invalid(format!(
            "{}: SDK file must be relative to {}",
            path.display(),
            root.display()
        )));
    }
    Ok(root.join(path))
}

fn matches<T: PartialEq + std::fmt::Display + ?Sized>(
    path: &Path,
    field: &str,
    actual: &T,
    expected: &T,
) -> Result<(), DriverError> {
    if actual == expected {
        return Ok(());
    }
    Err(invalid(format!(
        "{}: incompatible std {field}: expected `{expected}`, got `{actual}`",
        path.display()
    )))
}
