//! Installed calling interfaces and demand-loaded source behavior graphs.
use super::*;
use etas_code::CallableId;
use etas_frontend::{StandardLibraryBehaviors, StandardLibraryInterface};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Seek, SeekFrom},
    sync::{Arc, OnceLock},
};

// Private cache format for a toolchain-matched, authenticated SDK. The
// portable signatures for a different package slot remain CBOR.
const IMPORT_MAGIC: &[u8; 8] = b"ETASIMP1";

const BEHAVIOR_PATH: &str = "artifacts/std.behaviors";
const BEHAVIOR_MAGIC: &[u8; 8] = b"ETASBEH1";

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Page {
    offset: u64,
    bytes: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct BehaviorEntry {
    pub callable: CallableId,
    pub dependencies: BTreeSet<usize>,
    pub file: StdBundleFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    page: Option<Page>,
    #[serde(skip)]
    decoded: OnceLock<StandardLibraryBehaviors>,
}

pub(super) fn publish(
    output: &mut StdLibraryBuildOutput,
    provider: &super::super::provider::ArtifactStdProvider,
) -> Result<
    (
        Arc<StandardLibraryInterface>,
        StdBundleFile,
        StdBundleFile,
        Vec<BehaviorEntry>,
    ),
    DriverError,
> {
    let signatures = provider.interface.prepare_signatures().map_err(invalid)?;
    let mut bytes = Vec::new();
    ciborium::ser::into_writer(&signatures, &mut bytes).map_err(invalid)?;
    let signatures = output.bundle_store.write(
        &output.out_dir,
        "artifacts/std.signatures.cbor".into(),
        "signatures",
        &bytes,
    )?;
    let imported = provider
        .interface
        .prepare_imported_signatures(provider.registry.clone())
        .map_err(invalid)?;
    let mut bytes = IMPORT_MAGIC.to_vec();
    bincode::serde::encode_into_std_write(&imported, &mut bytes, bincode::config::standard())
        .map_err(invalid)?;
    let imported_signatures = output.bundle_store.write(
        &output.out_dir,
        "artifacts/std.imported-signatures.bin".into(),
        "imported-signatures",
        &bytes,
    )?;
    let mut interface = provider.interface.as_ref().clone();
    let mut records = BTreeMap::<CallableId, StandardLibraryBehaviors>::new();
    for method in std::mem::take(&mut interface.metadata.methods) {
        records
            .entry(CallableId::method(method.identity.clone()))
            .or_default()
            .methods
            .push(method);
    }
    interface.metadata.effect_summaries.retain(|summary| {
        let callable = summary
            .definition
            .clone()
            .and_then(|key| CallableId::declaration(key).ok());
        if let Some(callable) = callable {
            records
                .entry(callable)
                .or_default()
                .summaries
                .push(summary.clone());
            false
        } else {
            true
        }
    });
    let image = provider.sdk.image()?;
    let items = records
        .keys()
        .map(|callable| {
            let item = callable
                .as_method()
                .and_then(|id| image.methods.get(id))
                .or_else(|| {
                    callable
                        .as_declaration()
                        .and_then(|id| image.declarations.get(id))
                })
                .copied()
                .ok_or_else(|| invalid("published behavior has no checked declaration"))?;
            Ok((callable.clone(), item))
        })
        .collect::<Result<BTreeMap<_, _>, DriverError>>()?;
    let indices = records
        .keys()
        .enumerate()
        .map(|(index, callable)| (callable.clone(), index))
        .collect::<BTreeMap<_, _>>();
    let by_item = items
        .iter()
        .map(|(callable, item)| (*item, indices[callable]))
        .collect::<BTreeMap<_, _>>();
    let mut entries = Vec::new();
    let mut archive = BEHAVIOR_MAGIC.to_vec();
    for (callable, behavior) in records {
        let dependencies = image
            .semantic_dependencies
            .closure([etas_frontend::SemanticDependency::Definition(
                items[&callable],
            )])
            .iter()
            .filter_map(|node| match node {
                etas_frontend::SemanticDependency::Definition(item) => by_item.get(item).copied(),
                _ => None,
            })
            .collect();
        // Each immutable page has its own authenticated extent and digest.
        // Sharing the first JSON graph as a delta base used to require reading
        // and hashing it again for almost every selected method.
        let bytes = bincode::serde::encode_to_vec(&behavior, bincode::config::standard())
            .map_err(invalid)?;
        if decode_page(&bytes)? != behavior {
            return Err(invalid("installed std behavior did not round-trip"));
        }
        let page = Page {
            offset: archive.len() as u64,
            bytes: bytes.len(),
        };
        let file = StdBundleFile {
            path: BEHAVIOR_PATH.into(),
            hash: etas_package_metadata::blake3_hash(&bytes),
            base: None,
        };
        archive.extend_from_slice(&bytes);
        entries.push(BehaviorEntry {
            callable,
            dependencies,
            file,
            page: Some(page),
            decoded: OnceLock::new(),
        });
    }
    write_file(&output.out_dir.join(BEHAVIOR_PATH), &archive)?;
    Ok((
        Arc::new(interface),
        signatures,
        imported_signatures,
        entries,
    ))
}

fn decode_page(bytes: &[u8]) -> Result<StandardLibraryBehaviors, DriverError> {
    let (behavior, used) = bincode::serde::decode_from_slice(
        bytes,
        bincode::config::standard().with_limit::<{ 64 << 20 }>(),
    )
    .map_err(invalid)?;
    if used != bytes.len() {
        return Err(invalid("trailing bytes in installed std behavior"));
    }
    Ok(behavior)
}

enum BehaviorRecord<'a> {
    Cached(&'a StandardLibraryBehaviors),
    Encoded(&'a BehaviorEntry, Vec<u8>),
}

impl BehaviorRecord<'_> {
    fn decode(self, resident: bool) -> Result<StandardLibraryBehaviors, DriverError> {
        let (entry, bytes) = match self {
            Self::Cached(behavior) => return Ok(behavior.clone()),
            Self::Encoded(entry, bytes) => (entry, bytes),
        };
        let behavior = if entry.page.is_some() {
            if etas_package_metadata::blake3_hash(&bytes) != entry.file.hash {
                return Err(invalid("installed std behavior digest mismatch"));
            }
            decode_page(&bytes)?
        } else {
            serde_json::from_slice(&bytes).map_err(invalid)?
        };
        if resident {
            let _ = entry.decoded.set(behavior.clone());
        }
        Ok(behavior)
    }
}

#[derive(Debug, etas_core::RetainedSize)]
struct PortableSignatures {
    root: std::path::PathBuf,
    file: StdBundleFile,
}

impl etas_frontend::PortableSignatureSource for PortableSignatures {
    fn read(&self) -> Result<Vec<u8>, String> {
        LoadedStdSdk::read_bundle_file(&self.root, &self.file).map_err(|error| error.to_string())
    }
}

impl LoadedStdSdk {
    pub(crate) fn load_signatures(
        &self,
    ) -> Result<
        (
            Arc<etas_types::PreparedExternalSignatures>,
            etas_frontend::SignatureFallback,
        ),
        DriverError,
    > {
        let queries = self.prepared_queries.as_ref().expect("paired queries");
        self.read_signatures(&queries.signatures, &queries.imported_signatures)
    }

    pub(super) fn read_signatures(
        &self,
        signatures: &StdBundleFile,
        imported: &StdBundleFile,
    ) -> Result<
        (
            Arc<etas_types::PreparedExternalSignatures>,
            etas_frontend::SignatureFallback,
        ),
        DriverError,
    > {
        let _import = etas_utils::compiler_memory::stage("sdk.imported_signatures");
        let bytes = self.load_bundle_file(imported)?;
        let input = if let Some(blob) = bytes.strip_prefix(IMPORT_MAGIC) {
            let (input, consumed) = bincode::serde::decode_from_slice(
                blob,
                bincode::config::standard().with_limit::<{ 64 << 20 }>(),
            )
            .map_err(invalid)?;
            if consumed != blob.len() {
                return Err(invalid("trailing bytes in imported std signatures"));
            }
            input
        } else {
            ciborium::de::from_reader(bytes.as_slice()).map_err(invalid)?
        };
        let fallback = etas_frontend::SignatureFallback(Arc::new(PortableSignatures {
            root: self.root.clone(),
            file: signatures.clone(),
        }));
        Ok((Arc::new(input), fallback))
    }

    pub(crate) fn load_behaviors(
        &self,
        consumer: Option<&etas_frontend::StandardLibraryRequirements>,
        resident: bool,
        profile: &etas_utils::ProfileHandle,
    ) -> Result<StandardLibraryBehaviors, DriverError> {
        let _load = profile.span("std.load_public_behaviors", "std");
        let entries = &self
            .prepared_queries
            .as_ref()
            .expect("paired queries")
            .behaviors;
        let selected = match consumer {
            None => (0..entries.len()).collect::<BTreeSet<_>>(),
            Some(requirements) => {
                let required = requirements.object_roots().map_err(invalid)?;
                let package = self
                    .prepared_queries
                    .as_ref()
                    .expect("paired queries")
                    .interface
                    .origins
                    .package;
                // Publication iterates a BTreeMap in canonical callable order.
                let mut selected = BTreeSet::new();
                for callable in required {
                    let owner = callable
                        .as_method()
                        .map(|method| method.implementation().package())
                        .or_else(|| {
                            callable
                                .as_declaration()
                                .map(|definition| definition.package())
                        });
                    if owner != Some(package) {
                        continue;
                    }
                    let index = entries
                        .binary_search_by(|entry| entry.callable.cmp(&callable))
                        .map_err(|_| {
                            invalid(format!(
                                "installed std callable has no published behavior: {callable:?}"
                            ))
                        })?;
                    selected.insert(index);
                    selected.extend(entries[index].dependencies.iter().copied());
                }
                selected
            }
        };
        profile.counter("std.loaded_public_behaviors", selected.len() as u64);
        let mut result = StandardLibraryBehaviors::default();
        let mut archive = None;
        let mut pending = Vec::with_capacity(selected.len());
        let mut loaded_bytes = 0;
        let mut decoded = 0;
        let path = self.root.join(BEHAVIOR_PATH);
        let io = |source| DriverError::Io {
            path: path.clone(),
            source,
        };
        for index in selected {
            let entry = entries
                .get(index)
                .ok_or_else(|| invalid("unknown std behavior dependency"))?;
            if let Some(behavior) = entry.decoded.get() {
                pending.push(BehaviorRecord::Cached(behavior));
                continue;
            }
            let bytes = if let Some(page) = entry.page {
                if archive.is_none() {
                    let mut file = fs::File::open(&path).map_err(io)?;
                    let mut magic = [0; 8];
                    file.read_exact(&mut magic).map_err(io)?;
                    if &magic != BEHAVIOR_MAGIC {
                        return Err(invalid("incompatible installed std behaviors"));
                    }
                    archive = Some(file);
                }
                let file = archive.as_mut().expect("open behavior archive");
                file.seek(SeekFrom::Start(page.offset)).map_err(io)?;
                let mut bytes = vec![0; page.bytes];
                file.read_exact(&mut bytes).map_err(io)?;
                bytes
            } else {
                self.load_bundle_file(&entry.file)?
            };
            decoded += 1;
            loaded_bytes += bytes.len();
            pending.push(BehaviorRecord::Encoded(entry, bytes));
        }
        profile.counter("std.decoded_public_behaviors", decoded);
        profile.counter("std.public_behavior_bytes", loaded_bytes as u64);
        let mut append = |mut behavior: StandardLibraryBehaviors| {
            result.methods.append(&mut behavior.methods);
            result.summaries.append(&mut behavior.summaries);
        };
        // Compact pages are often smaller than a kilobyte. For these
        // declarations dispatch and cross-worker allocation dominate decode.
        if pending.len() >= 32 && loaded_bytes >= 128 * 1024 {
            let records = etas_utils::CompilerExecutor::for_request(8)
                .try_map(pending, None, |record| Ok(record.decode(resident)))
                .map_err(|error| invalid(error.reason))?;
            for record in records {
                append(record?);
            }
        } else {
            for record in pending {
                append(record.decode(resident)?);
            }
        }
        Ok(result)
    }
}
