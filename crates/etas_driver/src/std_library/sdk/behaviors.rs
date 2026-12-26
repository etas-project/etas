//! Installed calling interfaces and demand-loaded source behavior graphs.
use super::*;
use etas_code::CallableId;
use etas_frontend::{StandardLibraryBehaviors, StandardLibraryInterface};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

// Private cache format for a toolchain-matched, authenticated SDK. The
// portable signatures for a different package slot remain CBOR.
const IMPORT_MAGIC: &[u8; 8] = b"ETASIMP1";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct BehaviorEntry {
    pub callable: CallableId,
    pub dependencies: BTreeSet<usize>,
    pub file: StdBundleFile,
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
        let bytes = serde_json::to_vec(&behavior).map_err(invalid)?;
        let file = output.bundle_store.write(
            &output.out_dir,
            format!("artifacts/interfaces/{}.json", entries.len()).into(),
            "interface",
            &bytes,
        )?;
        entries.push(BehaviorEntry {
            callable,
            dependencies,
            file,
        });
    }
    Ok((
        Arc::new(interface),
        signatures,
        imported_signatures,
        entries,
    ))
}

impl LoadedStdSdk {
    pub(crate) fn load_signatures(
        &self,
    ) -> Result<(Arc<etas_types::PreparedExternalSignatures>, Arc<Vec<u8>>), DriverError> {
        let queries = self.prepared_queries.as_ref().expect("paired queries");
        self.read_signatures(&queries.signatures, &queries.imported_signatures)
    }

    pub(super) fn read_signatures(
        &self,
        signatures: &StdBundleFile,
        imported: &StdBundleFile,
    ) -> Result<(Arc<etas_types::PreparedExternalSignatures>, Arc<Vec<u8>>), DriverError> {
        std::thread::scope(|scope| {
            // Read and authenticate the portable fallback during signature import.
            // Both files stay lazy for consumers which only open the registry.
            let fallback = std::thread::Builder::new()
                .spawn_scoped(scope, || self.load_bundle_file(signatures));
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
            let fallback = match fallback {
                Ok(worker) => worker
                    .join()
                    .map_err(|_| invalid("std signature reader panicked"))??,
                Err(_) => self.load_bundle_file(signatures)?,
            };
            Ok((Arc::new(input), Arc::new(fallback)))
        })
    }

    pub(crate) fn load_behaviors(
        &self,
        registry: &etas_std::StdRegistry,
        consumer: Option<(&etas_hir::HirProgram, &etas_types::TypeOutput)>,
        profile: &etas_utils::ProfileHandle,
    ) -> Result<StandardLibraryBehaviors, DriverError> {
        let _load = profile.span("std.load_public_behaviors", "std");
        let entries = &self
            .prepared_queries
            .as_ref()
            .expect("paired queries")
            .behaviors;
        let consumer = consumer.filter(|(_, types)| types.facts.definition_operations.is_empty());
        let selected = match consumer {
            None => (0..entries.len()).collect::<BTreeSet<_>>(),
            Some((hir, types)) => {
                let mut required = types
                    .facts
                    .referenced_external_methods()
                    .into_iter()
                    .map(CallableId::method)
                    .collect::<BTreeSet<_>>();
                required.extend(
                    types
                        .facts
                        .value_equality_dependencies(&types.store)
                        .into_iter()
                        .map(CallableId::method),
                );
                required.extend(
                    types
                        .facts
                        .generic_method_dependencies(&types.store)
                        .map_err(invalid)?
                        .into_iter()
                        .map(CallableId::method),
                );
                required.extend(
                    types
                        .facts
                        .library_flow_calls
                        .values()
                        .map(|call| call.callable.clone()),
                );
                // Function values have no call fact; retain their resolved declaration.
                for (_, expression) in hir.exprs.iter() {
                    if let etas_hir::HirExpr::Path(path) = expression
                        && let etas_hir::ResolveResult::Resolved(symbol) = path.resolution
                        && let Some(etas_hir::SymbolDef::ImportAlias { path, .. }) =
                            hir.symbols.get(symbol).map(|s| &s.def)
                        && let Some(symbol) = registry.lookup_qualified(path)
                        && let Some(binding) = registry.body_binding(symbol.id)
                    {
                        required.insert(binding.callable.clone());
                    }
                }
                let package = self
                    .prepared_queries
                    .as_ref()
                    .expect("paired queries")
                    .interface
                    .origins
                    .package;
                let indices = entries
                    .iter()
                    .enumerate()
                    .map(|(index, entry)| (&entry.callable, index))
                    .collect::<BTreeMap<_, _>>();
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
                    let index = *indices.get(&callable).ok_or_else(|| {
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
        for index in selected {
            let bytes = self.load_bundle_file(&entries[index].file)?;
            let mut behavior: StandardLibraryBehaviors =
                serde_json::from_slice(&bytes).map_err(invalid)?;
            result.methods.append(&mut behavior.methods);
            result.summaries.append(&mut behavior.summaries);
        }
        Ok(result)
    }
}
