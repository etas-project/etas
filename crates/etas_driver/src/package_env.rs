use std::collections::{BTreeMap, BTreeSet};

use etas_frontend::{
    ExternalModuleId, ExternalPackageId, ExternalSymbolId, ModulePath, ProjectEnvironmentInput,
    ProjectExternalActionArgKindInput, ProjectExternalActionSignatureInput,
    ProjectExternalActionSummaryInput, ProjectExternalActionTraceEventSourceInput,
    ProjectExternalActionTraceInput, ProjectExternalAgentSignatureInput,
    ProjectExternalCallableSpecSatisfactionInput, ProjectExternalEffectArgInput,
    ProjectExternalEffectRefInput, ProjectExternalEffectRowInput,
    ProjectExternalEffectSummaryInput, ProjectExternalExportInput,
    ProjectExternalFlowSignatureInput, ProjectExternalLatentFlowSummaryInput,
    ProjectExternalModuleInput, ProjectExternalNamedSignatureInput, ProjectExternalPackageInput,
    ProjectExternalPublicMetadataInput, ProjectExternalReExportInput,
    ProjectExternalRecordFieldInput, ProjectExternalSpecBoundInput, ProjectExternalSpecImplInput,
    ProjectExternalSpecKindInput, ProjectExternalSpecMethodInput,
    ProjectExternalSpecSignatureInput, ProjectExternalToolSchemaInput,
    ProjectExternalToolSignatureInput, ProjectExternalTraceSelectorBoundInput,
    ProjectExternalTraceSelectorOperandInput, ProjectExternalTraceSpecClauseInput,
    ProjectExternalTraceSpecClauseKindInput, ProjectExternalTraceSpecConformanceInput,
    ProjectExternalTraceSpecConformanceTargetInput, ProjectExternalTraceSpecSummaryInput,
    ProjectExternalTypeInput, ProjectExternalTypeSpecSatisfactionInput, ProjectToolBindingInput,
};
use etas_std::StdSymbolKind;

use crate::DriverError;

#[cfg(test)]
mod callback_replay_tests;
#[cfg(test)]
mod default_handlers_tests;
#[cfg(test)]
mod method_contracts_tests;
#[cfg(test)]
mod request_instantiation_tests;

/// Convert a package environment for an explicit legacy session.
/// Artifact sessions must use `frontend_environment_with_std_registry`.
pub fn frontend_environment(
    metadata: etas_package::PackageEnvironmentMetadata,
) -> Result<ProjectEnvironmentInput, DriverError> {
    frontend_environment_with_std_registry(metadata, &etas_std::standard_registry())
}

struct PackageGraph<'a> {
    packages: &'a [ProjectExternalPackageInput],
    std_registry: &'a etas_std::StdRegistry,
}

impl std::ops::Deref for PackageGraph<'_> {
    type Target = [ProjectExternalPackageInput];
    fn deref(&self) -> &Self::Target {
        self.packages
    }
}

/// Resolve std type identities with the same registry as the compilation session.
pub fn frontend_environment_with_std_registry(
    metadata: etas_package::PackageEnvironmentMetadata,
    std_registry: &etas_std::StdRegistry,
) -> Result<ProjectEnvironmentInput, DriverError> {
    let external_packages = external_packages(&metadata)?;
    let graph = PackageGraph {
        packages: &external_packages,
        std_registry,
    };
    let effect_metadata = dependency_effect_metadata(&metadata, &graph)?;
    let dependency_modules = dependency_external_modules(&metadata.dependencies);
    let external_public_metadata = external_public_metadata(&metadata, &graph)?;
    let tool_bindings = project_tool_bindings(&metadata, &graph)?;
    Ok(ProjectEnvironmentInput {
        stable_source_keys: Vec::new(),
        local_source_package: None,
        standalone_source_packages: Vec::new(),
        dependency_source_packages: Vec::new(),
        external_package_dependencies: external_package_dependencies(&metadata, &graph)?,
        external_definition_origins: external_definition_origins(&metadata, &graph)?,
        external_packages: external_packages.clone(),
        external_modules: metadata
            .external_modules
            .into_iter()
            .chain(dependency_modules)
            .filter(|module| !is_builtin_std_module(module))
            .map(|module| external_module_input(module, &graph))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .fold(Vec::new(), dedup_external_module),
        external_public_metadata,
        external_effect_metadata: effect_metadata,
        tool_bindings,
        environment_fingerprint: Some(metadata.metadata_fingerprint),
        external_modules_fingerprint: None,
    })
}

fn external_package_dependencies(
    metadata: &etas_package::PackageEnvironmentMetadata,
    packages: &PackageGraph<'_>,
) -> Result<Vec<etas_frontend::ProjectExternalPackageDependencyInput>, DriverError> {
    let ids = packages
        .iter()
        .map(|package| (external_package_key_from_input(package), package.id))
        .collect::<BTreeMap<_, _>>();
    let mut edges = BTreeSet::new();
    for package in flatten_dependencies(&metadata.dependencies) {
        if is_builtin_dependency(package) {
            continue;
        }
        let owner = ids.get(&external_package_key(package)).ok_or_else(|| {
            DriverError::InvalidInput(
                "dependency graph owner has no prepared package identity".into(),
            )
        })?;
        for dependency in &package.dependencies {
            if is_builtin_dependency(dependency) {
                continue;
            }
            let target = ids.get(&external_package_key(dependency)).ok_or_else(|| {
                DriverError::InvalidInput(
                    "dependency graph target has no prepared package identity".into(),
                )
            })?;
            edges.insert((*owner, *target));
        }
    }
    Ok(edges
        .into_iter()
        .map(
            |(package, dependency)| etas_frontend::ProjectExternalPackageDependencyInput {
                package,
                dependency,
            },
        )
        .collect())
}

fn external_definition_origins(
    metadata: &etas_package::PackageEnvironmentMetadata,
    packages: &PackageGraph<'_>,
) -> Result<Vec<etas_frontend::ProjectExternalDefinitionOriginsInput>, DriverError> {
    let mut seen = BTreeSet::new();
    let mut origins = Vec::new();
    for dependency in flatten_dependencies(&metadata.dependencies) {
        if is_builtin_dependency(dependency) {
            continue;
        }
        let key = external_package_key(dependency);
        if !seen.insert(key.clone()) {
            continue;
        }
        let Some(source) = &dependency.public_metadata.definition_origins else {
            if dependency.public_metadata.definition_descriptors.is_some() {
                return Err(DriverError::InvalidInput(
                    "package definition descriptors have no canonical origin bindings".into(),
                ));
            }
            continue;
        };
        let package = packages
            .iter()
            .find(|package| external_package_key_from_input(package) == key)
            .ok_or_else(|| {
                DriverError::InvalidInput(
                    "definition origin has no matching prepared package".into(),
                )
            })?;
        let mut source = source.clone();
        for module in &mut source.modules {
            module.path = dependency_path(package, &module.path);
        }
        for binding in &mut source.declarations {
            binding.module = dependency_path(package, &binding.module);
        }
        origins.push(etas_frontend::ProjectExternalDefinitionOriginsInput {
            package: package.id,
            origins: source,
            descriptors: dependency
                .public_metadata
                .definition_descriptors
                .clone()
                .map(std::sync::Arc::new),
        });
    }
    Ok(origins)
}

fn project_tool_bindings(
    metadata: &etas_package::PackageEnvironmentMetadata,
    packages: &PackageGraph<'_>,
) -> Result<Vec<ProjectToolBindingInput>, DriverError> {
    metadata
        .tool_bindings
        .iter()
        .map(|binding| {
            let owners = flatten_dependencies(&metadata.dependencies)
                .into_iter()
                .filter(|dependency| dependency.tool_bindings.contains(binding))
                .filter_map(|dependency| {
                    packages.iter().find(|package| {
                        package.name == dependency.identity.name
                            && package.version == dependency.identity.version
                            && package.edition == dependency.identity.edition
                            && package.import_root == dependency.import_root
                    })
                })
                .collect::<Vec<_>>();
            let tool = match owners.as_slice() {
                [] => binding.tool.clone(),
                [owner] => {
                    dependency_path(owner, &path_segments_from_text(&binding.tool)).join(".")
                }
                _ => {
                    return Err(DriverError::InvalidInput(format!(
                        "tool binding `{}` is ambiguous across dependency packages {}",
                        binding.tool,
                        owners
                            .iter()
                            .map(|owner| owner.import_root.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )));
                }
            };
            Ok(ProjectToolBindingInput {
                tool,
                provider: binding.provider.clone(),
                effect_row: binding.effect_row.clone(),
                action_row: binding.action_row.clone(),
            })
        })
        .collect()
}

fn external_packages(
    metadata: &etas_package::PackageEnvironmentMetadata,
) -> Result<Vec<ProjectExternalPackageInput>, DriverError> {
    let mut seen = BTreeMap::<ExternalPackageId, String>::new();
    let mut packages = Vec::new();
    for dependency in flatten_dependencies(&metadata.dependencies) {
        if is_builtin_dependency(dependency) {
            continue;
        }
        let key = external_package_key(dependency);
        let id = stable_external_package_id(&key);
        if let Some(existing) = seen.insert(id, key.clone()) {
            if existing != key {
                return Err(DriverError::InvalidInput(format!(
                    "external package id collision between `{existing}` and `{key}`"
                )));
            }
            continue;
        }
        packages.push(ProjectExternalPackageInput {
            id,
            name: dependency.identity.name.clone(),
            version: dependency.identity.version.clone(),
            edition: dependency.identity.edition.clone(),
            import_root: dependency.import_root.clone(),
            std_compatibility: dependency.std_compatibility.clone(),
        });
    }
    Ok(packages)
}

fn external_public_metadata(
    metadata: &etas_package::PackageEnvironmentMetadata,
    packages: &PackageGraph<'_>,
) -> Result<Vec<ProjectExternalPublicMetadataInput>, DriverError> {
    let mut seen = BTreeMap::<String, ()>::new();
    flatten_dependencies(&metadata.dependencies)
        .into_iter()
        .filter(|dependency| !is_builtin_dependency(dependency))
        .filter_map(|dependency| {
            let key = external_package_key(dependency);
            if seen.insert(key.clone(), ()).is_some() {
                return None;
            }
            let package = packages
                .iter()
                .find(|package| external_package_key_from_input(package) == key)
                .ok_or_else(|| {
                    DriverError::InvalidInput(format!(
                        "external package `{}` with import root `{}` is missing from frontend package identity set",
                        dependency.identity.name, dependency.import_root
                    ))
                });
            Some(package.map(|package| external_public_metadata_with_graph(
                package,
                packages,
                &dependency.public_metadata,
            )))
        })
        .collect()
}

fn flatten_dependencies(
    dependencies: &[etas_package::ResolvedDependency],
) -> Vec<&etas_package::ResolvedDependency> {
    fn walk<'a>(
        dependency: &'a etas_package::ResolvedDependency,
        output: &mut Vec<&'a etas_package::ResolvedDependency>,
    ) {
        output.push(dependency);
        for child in &dependency.dependencies {
            walk(child, output);
        }
    }
    let mut output = Vec::new();
    for dependency in dependencies {
        walk(dependency, &mut output);
    }
    output
}

fn dependency_external_modules(
    dependencies: &[etas_package::ResolvedDependency],
) -> Vec<etas_package::PackageExternalModuleMetadata> {
    flatten_dependencies(dependencies)
        .into_iter()
        .filter(|dependency| !is_builtin_dependency(dependency))
        .flat_map(|dependency| {
            dependency
                .public_metadata
                .modules
                .iter()
                .cloned()
                .map(move |mut module| {
                    module.package = Some(etas_package::PackageExternalModuleOwnerMetadata {
                        identity: dependency.identity.clone(),
                        import_root: dependency.import_root.clone(),
                    });
                    module
                })
        })
        .collect()
}

fn dedup_external_module(
    mut modules: Vec<ProjectExternalModuleInput>,
    module: ProjectExternalModuleInput,
) -> Vec<ProjectExternalModuleInput> {
    if !modules.iter().any(|existing| {
        existing.package == module.package
            && existing.id == module.id
            && existing.path == module.path
    }) {
        modules.push(module);
    }
    modules
}

/// Builtin std already comes from the selected SDK. Only external packages
/// can introduce source overlays after the metadata-only discovery step.
#[cfg(feature = "abc")]
pub(crate) fn needs_source_overlay(environment: &etas_package::PackageEnvironmentMetadata) -> bool {
    environment
        .dependencies
        .iter()
        .any(|d| !is_builtin_dependency(d) || !d.dependencies.is_empty())
}

fn is_builtin_dependency(dependency: &etas_package::ResolvedDependency) -> bool {
    dependency.identity.name == "std"
        && matches!(
            dependency.source,
            etas_package::ResolvedDependencySource::Builtin { .. }
        )
}

fn is_builtin_std_module(module: &etas_package::PackageExternalModuleMetadata) -> bool {
    matches!(module.path.first().map(String::as_str), Some("std"))
        && module
            .package
            .as_ref()
            .is_none_or(|owner| owner.identity.name == "std")
}

pub(crate) fn external_package_key(dependency: &etas_package::ResolvedDependency) -> String {
    format!(
        "{}|{}|{}|{}",
        dependency.import_root,
        dependency.identity.name,
        dependency.identity.version,
        dependency.identity.edition
    )
}

fn external_package_key_from_input(package: &ProjectExternalPackageInput) -> String {
    format!(
        "{}|{}|{}|{}",
        package.import_root, package.name, package.version, package.edition
    )
}

pub(crate) fn stable_external_package_id(key: &str) -> ExternalPackageId {
    let digest = blake3::hash(key.as_bytes());
    let bytes = digest.as_bytes();
    ExternalPackageId(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

pub(crate) fn external_public_metadata_input(
    package: &ProjectExternalPackageInput,
    packages: &[ProjectExternalPackageInput],
    metadata: &etas_package::PackagePublicMetadata,
    std_registry: &etas_std::StdRegistry,
) -> ProjectExternalPublicMetadataInput {
    external_public_metadata_with_graph(
        package,
        &PackageGraph {
            packages,
            std_registry,
        },
        metadata,
    )
}

fn external_public_metadata_with_graph(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    metadata: &etas_package::PackagePublicMetadata,
) -> ProjectExternalPublicMetadataInput {
    ProjectExternalPublicMetadataInput {
        constructor_contracts: metadata
            .constructor_contracts
            .iter()
            .map(|contract| {
                let mut contract = contract.clone();
                contract.remap_paths(|kind, path| match kind {
                    etas_package_metadata::CallableValuePathKind::Type => {
                        dependency_type_path(package, packages, path)
                    }
                    etas_package_metadata::CallableValuePathKind::Effect
                        if is_standard_effect_path(path) =>
                    {
                        path.to_vec()
                    }
                    _ => dependency_path_with_graph(package, packages, path),
                });
                contract
            })
            .collect(),
        scoped_callbacks: metadata
            .scoped_callbacks
            .iter()
            .map(|contract| etas_package_metadata::ScopedCallbackContract {
                target: match &contract.target {
                    etas_package_metadata::CallableContractTarget::Item(path) => {
                        etas_package_metadata::CallableContractTarget::Item(
                            dependency_path_with_graph(package, packages, path),
                        )
                    }
                    etas_package_metadata::CallableContractTarget::Method(identity) => {
                        etas_package_metadata::CallableContractTarget::Method(identity.clone())
                    }
                },
                parameters: contract.parameters.clone(),
                resource_boundaries: contract.resource_boundaries.clone(),
            })
            .collect(),
        package: package.id,
        types: metadata
            .types
            .iter()
            .map(|signature| named_signature_input(package, packages, signature))
            .collect(),
        values: metadata
            .values
            .iter()
            .map(|signature| named_signature_input(package, packages, signature))
            .collect(),
        enums: metadata
            .enums
            .iter()
            .map(|signature| named_signature_input(package, packages, signature))
            .collect(),
        flows: metadata
            .flows
            .iter()
            .map(|signature| ProjectExternalFlowSignatureInput {
                definition: signature.definition.clone(),
                parameter_defaults: dependency_parameter_defaults(
                    package,
                    packages,
                    &signature.parameter_defaults,
                ),
                path: dependency_path_with_graph(package, packages, &signature.path),
                generic_params: callable_generic_params_input(
                    package,
                    packages,
                    &signature.generic_params,
                ),
                param_names: signature.param_names.clone(),
                params: signature
                    .params
                    .iter()
                    .map(|param| dependency_type_input_with_graph(package, packages, param))
                    .collect(),
                output: dependency_type_input_with_graph(package, packages, &signature.output),
                effects: signature
                    .effects
                    .as_ref()
                    .map(|row| dependency_effect_row_input(package, packages, row)),
                visibility: signature.visibility.clone(),
            })
            .collect(),
        agents: metadata
            .agents
            .iter()
            .map(|signature| ProjectExternalAgentSignatureInput {
                parameter_defaults: dependency_parameter_defaults(
                    package,
                    packages,
                    &signature.parameter_defaults,
                ),
                path: dependency_path_with_graph(package, packages, &signature.path),
                generic_params: callable_generic_params_input(
                    package,
                    packages,
                    &signature.generic_params,
                ),
                param_names: signature.param_names.clone(),
                input: signature
                    .input
                    .iter()
                    .map(|param| dependency_type_input_with_graph(package, packages, param))
                    .collect(),
                output: signature
                    .output
                    .as_ref()
                    .map(|output| dependency_type_input_with_graph(package, packages, output)),
                effects: signature
                    .effects
                    .as_ref()
                    .map(|row| dependency_effect_row_input(package, packages, row)),
                visibility: signature.visibility.clone(),
            })
            .collect(),
        tools: metadata
            .tools
            .iter()
            .map(|signature| ProjectExternalToolSignatureInput {
                parameter_defaults: dependency_parameter_defaults(
                    package,
                    packages,
                    &signature.parameter_defaults,
                ),
                path: dependency_path_with_graph(package, packages, &signature.path),
                generic_params: callable_generic_params_input(
                    package,
                    packages,
                    &signature.generic_params,
                ),
                param_names: signature.param_names.clone(),
                input: signature
                    .input
                    .iter()
                    .map(|param| dependency_type_input_with_graph(package, packages, param))
                    .collect(),
                output: dependency_type_input_with_graph(package, packages, &signature.output),
                effects: signature
                    .effects
                    .as_ref()
                    .map(|row| dependency_effect_row_input(package, packages, row)),
                visibility: signature.visibility.clone(),
            })
            .collect(),
        tool_schemas: metadata
            .tool_schemas
            .iter()
            .map(|schema| ProjectExternalToolSchemaInput {
                path: dependency_path_with_graph(package, packages, &schema.tool),
                schema_json: schema.schema.to_string(),
            })
            .collect(),
        effects: metadata
            .effects
            .iter()
            .map(|signature| named_signature_input(package, packages, signature))
            .collect(),
        trace_specs: metadata
            .trace_specs
            .iter()
            .map(|signature| named_signature_input(package, packages, signature))
            .collect(),
        spec_signatures: metadata
            .spec_signatures
            .iter()
            .map(|signature| spec_signature_input(package, packages, signature))
            .collect(),
        spec_impls: metadata
            .spec_impls
            .iter()
            .map(|implementation| ProjectExternalSpecImplInput {
                owner: implementation.owner.clone(),
                generic_params: callable_generic_params_input(
                    package,
                    packages,
                    &implementation.generic_params,
                ),
                self_type: dependency_type_input_with_graph(
                    package,
                    packages,
                    &implementation.self_type,
                ),
                spec: dependency_path_with_graph(package, packages, &implementation.spec),
                args: implementation
                    .args
                    .iter()
                    .map(|arg| dependency_type_input_with_graph(package, packages, arg))
                    .collect(),
                methods: implementation.methods.clone(),
            })
            .collect(),
        methods: metadata
            .methods
            .iter()
            .map(|method| {
                let mut method = method.clone();
                method.remap_paths(|kind, path| match kind {
                    etas_package_metadata::CallableValuePathKind::Type => {
                        dependency_type_path(package, packages, path)
                    }
                    etas_package_metadata::CallableValuePathKind::Effect
                        if is_standard_effect_path(path) =>
                    {
                        path.to_vec()
                    }
                    _ => dependency_path_with_graph(package, packages, path),
                });
                method
            })
            .collect(),
        type_spec_satisfactions: metadata
            .type_spec_satisfactions
            .iter()
            .map(|fact| ProjectExternalTypeSpecSatisfactionInput {
                self_type: dependency_type_input_with_graph(package, packages, &fact.self_type),
                spec: dependency_path_with_graph(package, packages, &fact.spec),
                args: fact
                    .args
                    .iter()
                    .map(|arg| dependency_type_input_with_graph(package, packages, arg))
                    .collect(),
            })
            .collect(),
        callable_spec_satisfactions: metadata
            .callable_spec_satisfactions
            .iter()
            .map(|fact| ProjectExternalCallableSpecSatisfactionInput {
                item: dependency_contract_target(package, packages, &fact.item),
                spec: dependency_path_with_graph(package, packages, &fact.spec),
                args: fact
                    .args
                    .iter()
                    .map(|arg| dependency_type_input_with_graph(package, packages, arg))
                    .collect(),
            })
            .collect(),
        trace_spec_conformances: metadata
            .trace_spec_conformances
            .iter()
            .map(|fact| ProjectExternalTraceSpecConformanceInput {
                item: dependency_contract_target(package, packages, &fact.item),
                target: match &fact.target {
                    etas_package::PackageTraceSpecConformanceTargetMetadata::Inline => {
                        ProjectExternalTraceSpecConformanceTargetInput::Inline
                    }
                    etas_package::PackageTraceSpecConformanceTargetMetadata::Named {
                        spec,
                        definition,
                        args,
                    } => ProjectExternalTraceSpecConformanceTargetInput::Named {
                        spec: dependency_path_with_graph(package, packages, spec),
                        definition: definition.clone(),
                        args: args
                            .iter()
                            .map(|arg| dependency_type_input_with_graph(package, packages, arg))
                            .collect(),
                    },
                },
            })
            .collect(),
        actions: metadata
            .actions
            .iter()
            .map(|signature| ProjectExternalActionSignatureInput {
                default_handler_effects: signature
                    .default_handler_effects
                    .as_ref()
                    .map(|row| dependency_effect_row_input(package, packages, row)),
                param_names: signature.param_names.clone(),
                parameter_defaults: dependency_parameter_defaults(
                    package,
                    packages,
                    &signature.parameter_defaults,
                ),
                path: dependency_path_with_graph(package, packages, &signature.path),
                generic_params: callable_generic_params_input(
                    package,
                    packages,
                    &signature.generic_params,
                ),
                params: signature
                    .params
                    .iter()
                    .map(|param| dependency_type_input_with_graph(package, packages, param))
                    .collect(),
                effect_args: signature
                    .effect_args
                    .iter()
                    .map(action_arg_kind_input)
                    .collect(),
                selects_by_owner: signature.selects_by_owner,
                selector_param_names: signature.selector_param_names.clone(),
                selector_defaults: signature
                    .selector_defaults
                    .iter()
                    .map(|arg| {
                        arg.as_ref()
                            .map(|arg| dependency_effect_arg_input(package, packages, arg))
                    })
                    .collect(),
                output: dependency_type_input_with_graph(package, packages, &signature.output),
                returns_never: signature.returns_never,
                visibility: signature.visibility.clone(),
            })
            .collect(),
        effect_summaries: metadata
            .effect_summaries
            .iter()
            .map(|summary| ProjectExternalEffectSummaryInput {
                callable_body: summary
                    .callable_body
                    .as_ref()
                    .map(|graph| dependency_callable_values(package, packages, graph)),
                definition: summary.definition.clone(),
                residual_checks: summary.residual_checks.clone(),
                behavior: summary.behavior.clone(),
                handler_requests: summary.handler_requests.as_ref().map(|template| {
                    etas_frontend::ProjectExternalRequestInstantiationInput {
                        actions: template
                            .actions
                            .iter()
                            .map(
                                |instance| etas_frontend::ProjectExternalActionRequestInput {
                                    injection_name: instance.injection_name.clone(),
                                    signature: instance.signature.as_ref().map(|signature| {
                                        etas_frontend::ProjectExternalActionRequestSignatureInput {
                                            params: signature
                                                .params
                                                .iter()
                                                .map(|ty| {
                                                    dependency_type_input_with_graph(
                                                        package, packages, ty,
                                                    )
                                                })
                                                .collect(),
                                            output: dependency_type_input_with_graph(
                                                package,
                                                packages,
                                                &signature.output,
                                            ),
                                        }
                                    }),
                                    action: dependency_effect_ref_input(
                                        package,
                                        packages,
                                        &instance.action,
                                    ),
                                    type_bindings: instance.type_bindings.as_ref().map(
                                        |bindings| {
                                            bindings
                                                .iter()
                                                .map(|(name, ty)| {
                                                    (
                                                        name.clone(),
                                                        dependency_type_input_with_graph(
                                                            package, packages, ty,
                                                        ),
                                                    )
                                                })
                                                .collect()
                                        },
                                    ),
                                },
                            )
                            .collect(),
                        parameters: template
                            .parameters
                            .iter()
                            .map(
                                |parameter| etas_frontend::ProjectExternalParameterRequestInput {
                                    parameter: dependency_callable_request_target(
                                        package,
                                        packages,
                                        &parameter.parameter,
                                    ),
                                    excluded: parameter
                                        .excluded
                                        .iter()
                                        .map(|effect| {
                                            dependency_effect_ref_input(package, packages, effect)
                                        })
                                        .collect(),
                                },
                            )
                            .collect(),
                    }
                }),
                default_handler_effects: summary.default_handler_effects.as_ref().map(|effects| {
                    etas_frontend::ProjectExternalDefaultHandlerEffectsInput {
                        behavior: effects.behavior.as_ref().map(|behavior| {
                            let mut behavior = behavior.clone();
                            behavior.remap_paths(|kind, path| match kind {
                                etas_package_metadata::CallableValuePathKind::Type => {
                                    dependency_type_path(package, packages, path)
                                }
                                etas_package_metadata::CallableValuePathKind::Effect
                                    if is_standard_effect_path(path) =>
                                {
                                    path.to_vec()
                                }
                                _ => dependency_path_with_graph(package, packages, path),
                            });
                            behavior
                        }),
                        direct_effects: dependency_effect_row_input(
                            package,
                            packages,
                            &effects.direct_effects,
                        ),
                        default_actions: dependency_effect_row_input(
                            package,
                            packages,
                            &effects.default_actions,
                        ),
                        handlers: effects
                            .handlers
                            .iter()
                            .map(|handler| {
                                etas_frontend::ProjectExternalDefaultHandlerContributionInput {
                                    action: dependency_effect_ref_input(
                                        package,
                                        packages,
                                        &handler.action,
                                    ),
                                    produced: dependency_effect_row_input(
                                        package,
                                        packages,
                                        &handler.produced,
                                    ),
                                }
                            })
                            .collect(),
                    }
                }),
                returned_callables: summary
                    .returned_callables
                    .as_ref()
                    .map(|graph| dependency_callable_values(package, packages, graph)),
                item: dependency_path_with_graph(package, packages, &summary.item),
                public_effects: dependency_effect_row_input(
                    package,
                    packages,
                    &summary.public_effects,
                ),
                requested_actions: dependency_effect_row_input(
                    package,
                    packages,
                    &summary.requested_actions,
                ),
                handled_requested_actions: dependency_effect_row_input(
                    package,
                    packages,
                    &summary.handled_requested_actions,
                ),
                latent_flows: summary
                    .latent_flows
                    .iter()
                    .map(|latent| ProjectExternalLatentFlowSummaryInput {
                        residual_checks: latent.residual_checks.clone(),
                        declared_bound: dependency_effect_row_input(
                            package,
                            packages,
                            &latent.declared_bound,
                        ),
                        inferred_effects: dependency_effect_row_input(
                            package,
                            packages,
                            &latent.inferred_effects,
                        ),
                    })
                    .collect(),
                action_trace: dependency_action_trace_input(
                    package,
                    packages,
                    &summary.action_trace,
                ),
            })
            .collect(),
        action_summaries: metadata
            .action_summaries
            .iter()
            .map(|summary| ProjectExternalActionSummaryInput {
                action: dependency_path_with_graph(package, packages, &summary.action),
                args: summary.args.clone(),
            })
            .collect(),
        trace_spec_summaries: metadata
            .trace_spec_summaries
            .iter()
            .map(|summary| ProjectExternalTraceSpecSummaryInput {
                trace_spec: dependency_path_with_graph(package, packages, &summary.trace_spec),
                definition: summary.definition.clone(),
                alternatives: summary
                    .alternatives
                    .iter()
                    .map(|clauses| {
                        clauses
                            .iter()
                            .map(|clause| {
                                dependency_trace_spec_clause_input(package, packages, clause)
                            })
                            .collect()
                    })
                    .collect(),
            })
            .collect(),
        re_exports: metadata
            .re_exports
            .iter()
            .map(|re_export| ProjectExternalReExportInput {
                from: dependency_path_with_graph(package, packages, &re_export.from),
                exported: dependency_path_with_graph(package, packages, &re_export.exported),
            })
            .collect(),
    }
}

fn named_signature_input(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    signature: &etas_package::PackageNamedSignatureMetadata,
) -> ProjectExternalNamedSignatureInput {
    ProjectExternalNamedSignatureInput {
        path: dependency_path_with_graph(package, packages, &signature.path),
        generic_params: callable_generic_params_input(package, packages, &signature.generic_params),
        visibility: signature.visibility.clone(),
        ty: signature
            .ty
            .as_ref()
            .map(|ty| dependency_type_input_with_graph(package, packages, ty)),
    }
}

fn spec_signature_input(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    signature: &etas_package::PackageSpecSignatureMetadata,
) -> ProjectExternalSpecSignatureInput {
    ProjectExternalSpecSignatureInput {
        path: dependency_path_with_graph(package, packages, &signature.path),
        visibility: signature.visibility.clone(),
        kind: match signature.kind {
            etas_package::PackageSpecKindMetadata::Type => ProjectExternalSpecKindInput::Type,
            etas_package::PackageSpecKindMetadata::Callable => {
                ProjectExternalSpecKindInput::Callable
            }
            etas_package::PackageSpecKindMetadata::Trace => ProjectExternalSpecKindInput::Trace,
        },
        param_names: signature.param_names.clone(),
        generic_params: callable_generic_params_input(package, packages, &signature.generic_params),
        callable: signature
            .callable
            .as_ref()
            .map(|callable| ProjectExternalFlowSignatureInput {
                definition: callable.definition.clone(),
                parameter_defaults: dependency_parameter_defaults(
                    package,
                    packages,
                    &callable.parameter_defaults,
                ),
                path: dependency_path_with_graph(package, packages, &callable.path),
                generic_params: callable_generic_params_input(
                    package,
                    packages,
                    &callable.generic_params,
                ),
                param_names: callable.param_names.clone(),
                params: callable
                    .params
                    .iter()
                    .map(|param| dependency_type_input_with_graph(package, packages, param))
                    .collect(),
                output: dependency_type_input_with_graph(package, packages, &callable.output),
                effects: callable
                    .effects
                    .as_ref()
                    .map(|row| dependency_effect_row_input(package, packages, row)),
                visibility: callable.visibility.clone(),
            }),
        methods: signature
            .methods
            .iter()
            .map(|method| ProjectExternalSpecMethodInput {
                name: method.name.clone(),
                updating_receiver: method.updating_receiver,
                receiver_param: method.receiver_param,
                path: dependency_path_with_graph(package, packages, &method.path),
                signature: method.signature.as_ref().map(|callable| {
                    ProjectExternalFlowSignatureInput {
                        definition: callable.definition.clone(),
                        parameter_defaults: dependency_parameter_defaults(
                            package,
                            packages,
                            &callable.parameter_defaults,
                        ),
                        path: dependency_path_with_graph(package, packages, &callable.path),
                        generic_params: callable_generic_params_input(
                            package,
                            packages,
                            &callable.generic_params,
                        ),
                        param_names: callable.param_names.clone(),
                        params: callable
                            .params
                            .iter()
                            .map(|param| dependency_type_input_with_graph(package, packages, param))
                            .collect(),
                        output: dependency_type_input_with_graph(
                            package,
                            packages,
                            &callable.output,
                        ),
                        effects: callable
                            .effects
                            .as_ref()
                            .map(|row| dependency_effect_row_input(package, packages, row)),
                        visibility: callable.visibility.clone(),
                    }
                }),
            })
            .collect(),
        super_specs: signature
            .super_specs
            .iter()
            .map(|bound| ProjectExternalSpecBoundInput {
                spec: dependency_path_with_graph(package, packages, &bound.spec),
                args: bound
                    .args
                    .iter()
                    .map(|arg| dependency_type_input_with_graph(package, packages, arg))
                    .collect(),
            })
            .collect(),
    }
}

fn callable_generic_params_input(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    params: &[etas_package::metadata::PackageCallableGenericParamMetadata],
) -> Vec<etas_frontend::ProjectExternalCallableGenericParamInput> {
    params
        .iter()
        .map(
            |param| etas_frontend::ProjectExternalCallableGenericParamInput {
                requires_copy: param.requires_copy,
                name: param.name.clone(),
                kind: match param.kind {
                    etas_package::metadata::PackageCallableGenericParamKindMetadata::Type => {
                        etas_frontend::ProjectExternalCallableGenericParamKindInput::Type
                    }
                    etas_package::metadata::PackageCallableGenericParamKindMetadata::Effect => {
                        etas_frontend::ProjectExternalCallableGenericParamKindInput::Effect
                    }
                },
                bounds: param
                    .bounds
                    .iter()
                    .map(|bound| etas_frontend::ProjectExternalSpecBoundInput {
                        spec: dependency_path_with_graph(package, packages, &bound.spec),
                        args: bound
                            .args
                            .iter()
                            .map(|arg| dependency_type_input_with_graph(package, packages, arg))
                            .collect(),
                    })
                    .collect(),
            },
        )
        .collect()
}

fn dependency_path(package: &ProjectExternalPackageInput, path: &[String]) -> Vec<String> {
    let import_root = package
        .import_root
        .split('.')
        .filter(|segment| !segment.is_empty())
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>();
    if import_root.is_empty()
        || path.starts_with(&import_root)
        || matches!(path.first().map(String::as_str), Some("std"))
    {
        return path.to_vec();
    }
    import_root
        .into_iter()
        .chain(path.iter().cloned())
        .collect()
}

fn dependency_contract_target(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    target: &etas_package_metadata::CallableContractTarget,
) -> etas_package_metadata::CallableContractTarget {
    match target {
        etas_package_metadata::CallableContractTarget::Item(path) => {
            etas_package_metadata::CallableContractTarget::Item(dependency_path_with_graph(
                package, packages, path,
            ))
        }
        etas_package_metadata::CallableContractTarget::Method(identity) => {
            etas_package_metadata::CallableContractTarget::Method(identity.clone())
        }
    }
}

fn dependency_path_with_graph(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    path: &[String],
) -> Vec<String> {
    if matches!(path.first().map(String::as_str), Some("std"))
        || path_starts_with_any_import_root(path, packages)
    {
        return path.to_vec();
    }
    dependency_path(package, path)
}

fn path_starts_with_any_import_root(path: &[String], packages: &PackageGraph<'_>) -> bool {
    packages.iter().any(|package| {
        let root = package
            .import_root
            .split('.')
            .filter(|segment| !segment.is_empty())
            .collect::<Vec<_>>();
        !root.is_empty()
            && path.len() >= root.len()
            && path
                .iter()
                .zip(root)
                .all(|(segment, root_segment)| segment == root_segment)
    })
}

fn path_segments_from_text(text: &str) -> Vec<String> {
    text.split('.')
        .filter(|segment| !segment.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn is_standard_effect_base(base: &str) -> bool {
    etas_std::is_standard_effect_reference(base)
}

fn dependency_callable_values(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    graph: &etas_package_metadata::CallableValueGraph,
) -> etas_package_metadata::CallableValueGraph {
    use etas_package_metadata::CallableValuePathKind;
    let mut graph = graph.clone();
    graph.remap_paths(|kind, path| match kind {
        CallableValuePathKind::Type => dependency_type_path(package, packages, path),
        CallableValuePathKind::Effect if is_standard_effect_path(path) => path.to_vec(),
        _ => dependency_path_with_graph(package, packages, path),
    });
    graph
}

fn dependency_parameter_defaults(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    defaults: &[etas_package_metadata::ParameterDefault],
) -> Vec<etas_package_metadata::ParameterDefault> {
    defaults
        .iter()
        .map(|default| {
            let mut default = default.clone();
            default.remap_paths(|kind, path| match kind {
                etas_package_metadata::CallableValuePathKind::Type => {
                    dependency_type_path(package, packages, path)
                }
                etas_package_metadata::CallableValuePathKind::Effect
                    if is_standard_effect_path(path) =>
                {
                    path.to_vec()
                }
                _ => dependency_path_with_graph(package, packages, path),
            });
            default
        })
        .collect()
}

fn dependency_callable_request_target(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    target: &etas_package_metadata::CallableRequestTarget,
) -> etas_package_metadata::CallableRequestTarget {
    use etas_package_metadata::CallableValuePathKind;
    let mut target = target.clone();
    target.remap_paths(|kind, path| match kind {
        CallableValuePathKind::Type => dependency_type_path(package, packages, path),
        CallableValuePathKind::Effect if is_standard_effect_path(path) => path.to_vec(),
        _ => dependency_path_with_graph(package, packages, path),
    });
    target
}

fn dependency_effect_row_input(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    row: &etas_package::PackageEffectRowMetadata,
) -> ProjectExternalEffectRowInput {
    ProjectExternalEffectRowInput {
        effects: row
            .effects
            .iter()
            .map(|effect| dependency_effect_ref_input(package, packages, effect))
            .collect(),
        tail: row.tail.clone(),
    }
}

fn dependency_action_trace_input(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    trace: &etas_package::PackageActionTraceMetadata,
) -> ProjectExternalActionTraceInput {
    match trace {
        etas_package::PackageActionTraceMetadata::Empty => ProjectExternalActionTraceInput::Empty,
        etas_package::PackageActionTraceMetadata::Event { action, source } => {
            ProjectExternalActionTraceInput::Event {
                action: dependency_effect_ref_input(package, packages, action),
                source: match source {
                    etas_package::PackageActionTraceEventSourceMetadata::Perform => {
                        ProjectExternalActionTraceEventSourceInput::Perform
                    }
                    etas_package::PackageActionTraceEventSourceMetadata::StdIntrinsic => {
                        ProjectExternalActionTraceEventSourceInput::StdIntrinsic
                    }
                    etas_package::PackageActionTraceEventSourceMetadata::AgentCall => {
                        ProjectExternalActionTraceEventSourceInput::AgentCall
                    }
                    etas_package::PackageActionTraceEventSourceMetadata::ExternalMetadata => {
                        ProjectExternalActionTraceEventSourceInput::ExternalMetadata
                    }
                    etas_package::PackageActionTraceEventSourceMetadata::Transfer => {
                        ProjectExternalActionTraceEventSourceInput::Transfer
                    }
                    etas_package::PackageActionTraceEventSourceMetadata::Unknown => {
                        ProjectExternalActionTraceEventSourceInput::Unknown
                    }
                },
            }
        }
        etas_package::PackageActionTraceMetadata::ParameterCall { parameter } => {
            ProjectExternalActionTraceInput::ParameterCall {
                parameter: dependency_callable_request_target(package, packages, parameter),
            }
        }
        etas_package::PackageActionTraceMetadata::Seq { children } => {
            ProjectExternalActionTraceInput::Seq(
                children
                    .iter()
                    .map(|child| dependency_action_trace_input(package, packages, child))
                    .collect(),
            )
        }
        etas_package::PackageActionTraceMetadata::Choice { children } => {
            ProjectExternalActionTraceInput::Choice(
                children
                    .iter()
                    .map(|child| dependency_action_trace_input(package, packages, child))
                    .collect(),
            )
        }
        etas_package::PackageActionTraceMetadata::DefaultHandler { guards, child } => {
            ProjectExternalActionTraceInput::DefaultHandler {
                guards: guards
                    .iter()
                    .map(|guard| dependency_effect_ref_input(package, packages, guard))
                    .collect(),
                body: Box::new(dependency_action_trace_input(package, packages, child)),
            }
        }
        etas_package::PackageActionTraceMetadata::Recursive { id, child } => {
            ProjectExternalActionTraceInput::Recursive {
                id: *id,
                body: child
                    .as_ref()
                    .map(|body| Box::new(dependency_action_trace_input(package, packages, body))),
            }
        }
        etas_package::PackageActionTraceMetadata::Repeat { child } => {
            ProjectExternalActionTraceInput::Repeat(Box::new(dependency_action_trace_input(
                package, packages, child,
            )))
        }
        etas_package::PackageActionTraceMetadata::UnknownOrder { actions } => {
            ProjectExternalActionTraceInput::UnknownOrder(
                actions
                    .iter()
                    .map(|action| dependency_effect_ref_input(package, packages, action))
                    .collect(),
            )
        }
        etas_package::PackageActionTraceMetadata::Widened {
            actions,
            parameter_calls,
        } => ProjectExternalActionTraceInput::Widened {
            actions: actions
                .iter()
                .map(|action| dependency_effect_ref_input(package, packages, action))
                .collect(),
            parameter_calls: parameter_calls
                .iter()
                .map(|target| dependency_callable_request_target(package, packages, target))
                .collect(),
        },
    }
}

fn dependency_trace_spec_clause_input(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    clause: &etas_package::PackageTraceSpecClauseMetadata,
) -> ProjectExternalTraceSpecClauseInput {
    ProjectExternalTraceSpecClauseInput {
        kind: dependency_trace_spec_clause_kind_input(clause.kind.clone()),
        selector_bounds: clause
            .selector_bounds
            .iter()
            .map(|bound| ProjectExternalTraceSelectorBoundInput {
                operand: match bound.operand {
                    etas_package::PackageTraceSelectorOperandMetadata::Pattern => {
                        ProjectExternalTraceSelectorOperandInput::Pattern
                    }
                    etas_package::PackageTraceSelectorOperandMetadata::Guard => {
                        ProjectExternalTraceSelectorOperandInput::Guard
                    }
                    etas_package::PackageTraceSelectorOperandMetadata::Target => {
                        ProjectExternalTraceSelectorOperandInput::Target
                    }
                    etas_package::PackageTraceSelectorOperandMetadata::Obligation => {
                        ProjectExternalTraceSelectorOperandInput::Obligation
                    }
                },
                effect_path: if is_standard_effect_path(&bound.effect_path) {
                    bound.effect_path.clone()
                } else {
                    dependency_path_with_graph(package, packages, &bound.effect_path)
                },
                argument: bound.argument,
                binding: bound.binding.clone(),
                spec_path: dependency_path_with_graph(package, packages, &bound.spec_path),
                spec_args: bound
                    .spec_args
                    .iter()
                    .map(|ty| dependency_type_input_with_graph(package, packages, ty))
                    .collect(),
            })
            .collect(),
        pattern: clause
            .pattern
            .as_ref()
            .map(|row| dependency_effect_row_input(package, packages, row)),
        guard: clause
            .guard
            .as_ref()
            .map(|row| dependency_effect_row_input(package, packages, row)),
        target: clause
            .target
            .as_ref()
            .map(|row| dependency_effect_row_input(package, packages, row)),
        obligation: clause
            .obligation
            .as_ref()
            .map(|row| dependency_effect_row_input(package, packages, row)),
    }
}

fn dependency_trace_spec_clause_kind_input(
    kind: etas_package::PackageTraceSpecClauseKindMetadata,
) -> ProjectExternalTraceSpecClauseKindInput {
    match kind {
        etas_package::PackageTraceSpecClauseKindMetadata::Allow => {
            ProjectExternalTraceSpecClauseKindInput::Allow
        }
        etas_package::PackageTraceSpecClauseKindMetadata::Deny => {
            ProjectExternalTraceSpecClauseKindInput::Deny
        }
        etas_package::PackageTraceSpecClauseKindMetadata::RequireBefore => {
            ProjectExternalTraceSpecClauseKindInput::RequireBefore
        }
        etas_package::PackageTraceSpecClauseKindMetadata::RequireAfter => {
            ProjectExternalTraceSpecClauseKindInput::RequireAfter
        }
    }
}

fn dependency_effect_ref_input(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    effect: &etas_package::PackageEffectRefMetadata,
) -> ProjectExternalEffectRefInput {
    let path = if is_standard_effect_path(&effect.path) {
        effect.path.clone()
    } else {
        dependency_path_with_graph(package, packages, &effect.path)
    };
    ProjectExternalEffectRefInput {
        path,
        args: effect
            .args
            .iter()
            .map(|arg| dependency_effect_arg_input(package, packages, arg))
            .collect(),
    }
}

fn dependency_effect_arg_input(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    arg: &etas_package::PackageEffectArgMetadata,
) -> ProjectExternalEffectArgInput {
    match arg {
        etas_package::PackageEffectArgMetadata::Type { ty } => ProjectExternalEffectArgInput::Type(
            dependency_type_input_with_graph(package, packages, ty),
        ),
        etas_package::PackageEffectArgMetadata::Path { path } => {
            ProjectExternalEffectArgInput::Path(dependency_path_with_graph(package, packages, path))
        }
        etas_package::PackageEffectArgMetadata::String { value } => {
            ProjectExternalEffectArgInput::String(value.clone())
        }
        etas_package::PackageEffectArgMetadata::Int { value } => {
            ProjectExternalEffectArgInput::Int(value.clone())
        }
        etas_package::PackageEffectArgMetadata::Wildcard => ProjectExternalEffectArgInput::Wildcard,
    }
}

fn effect_row_input(row: &etas_package::PackageEffectRowMetadata) -> ProjectExternalEffectRowInput {
    ProjectExternalEffectRowInput {
        effects: row.effects.iter().map(effect_ref_input).collect(),
        tail: row.tail.clone(),
    }
}

fn effect_ref_input(
    effect: &etas_package::PackageEffectRefMetadata,
) -> ProjectExternalEffectRefInput {
    ProjectExternalEffectRefInput {
        path: effect.path.clone(),
        args: effect.args.iter().map(effect_arg_input).collect(),
    }
}

fn effect_arg_input(arg: &etas_package::PackageEffectArgMetadata) -> ProjectExternalEffectArgInput {
    match arg {
        etas_package::PackageEffectArgMetadata::Type { ty } => {
            ProjectExternalEffectArgInput::Type(type_input(ty))
        }
        etas_package::PackageEffectArgMetadata::Path { path } => {
            ProjectExternalEffectArgInput::Path(path.clone())
        }
        etas_package::PackageEffectArgMetadata::String { value } => {
            ProjectExternalEffectArgInput::String(value.clone())
        }
        etas_package::PackageEffectArgMetadata::Int { value } => {
            ProjectExternalEffectArgInput::Int(value.clone())
        }
        etas_package::PackageEffectArgMetadata::Wildcard => ProjectExternalEffectArgInput::Wildcard,
    }
}

fn action_arg_kind_input(
    kind: &etas_package::PackageEffectActionArgKindMetadata,
) -> ProjectExternalActionArgKindInput {
    match kind {
        etas_package::PackageEffectActionArgKindMetadata::Type => {
            ProjectExternalActionArgKindInput::Type
        }
        etas_package::PackageEffectActionArgKindMetadata::MemoryPlace => {
            ProjectExternalActionArgKindInput::MemoryPlace
        }
        etas_package::PackageEffectActionArgKindMetadata::StaticResourcePath { ty } => {
            ProjectExternalActionArgKindInput::StaticResourcePath { ty: ty.clone() }
        }
        etas_package::PackageEffectActionArgKindMetadata::StringPattern => {
            ProjectExternalActionArgKindInput::StringPattern
        }
    }
}

#[cfg(test)]
fn dependency_type_input(
    package: &ProjectExternalPackageInput,
    ty: &etas_package::PackageTypeMetadata,
) -> ProjectExternalTypeInput {
    let registry = etas_std::standard_registry();
    let graph = PackageGraph {
        packages: std::slice::from_ref(package),
        std_registry: &registry,
    };
    dependency_type_input_with_graph(package, &graph, ty)
}

fn dependency_type_input_with_graph(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    ty: &etas_package::PackageTypeMetadata,
) -> ProjectExternalTypeInput {
    match ty {
        etas_package::PackageTypeMetadata::AgentContext { method } => {
            ProjectExternalTypeInput::AgentContext(method.clone())
        }
        etas_package::PackageTypeMetadata::Existential { bounds } => {
            ProjectExternalTypeInput::Existential {
                bounds: bounds
                    .iter()
                    .map(|bound| ProjectExternalSpecBoundInput {
                        spec: dependency_type_path(package, packages, &bound.spec),
                        args: bound
                            .args
                            .iter()
                            .map(|arg| dependency_type_input_with_graph(package, packages, arg))
                            .collect(),
                    })
                    .collect(),
            }
        }
        etas_package::PackageTypeMetadata::Enum { path, variants } => {
            ProjectExternalTypeInput::Enum {
                path: dependency_type_path(package, packages, path),
                variants: variants
                    .iter()
                    .map(|variant| ProjectExternalRecordFieldInput {
                        name: variant.name.clone(),
                        ty: dependency_type_input_with_graph(package, packages, &variant.ty),
                    })
                    .collect(),
            }
        }
        etas_package::PackageTypeMetadata::Named { path } => {
            ProjectExternalTypeInput::Named(dependency_type_path(package, packages, path))
        }
        etas_package::PackageTypeMetadata::Applied { path, args } => {
            ProjectExternalTypeInput::Applied {
                path: dependency_type_path(package, packages, path),
                args: args
                    .iter()
                    .map(|arg| dependency_type_input_with_graph(package, packages, arg))
                    .collect(),
            }
        }
        etas_package::PackageTypeMetadata::Alias { path, target } => {
            ProjectExternalTypeInput::Alias {
                path: dependency_type_path(package, packages, path),
                target: Box::new(dependency_type_input_with_graph(package, packages, target)),
            }
        }
        etas_package::PackageTypeMetadata::Nominal {
            path,
            representation,
        } => ProjectExternalTypeInput::Nominal {
            path: dependency_type_path(package, packages, path),
            representation: representation.as_ref().map(|representation| {
                Box::new(dependency_type_input_with_graph(
                    package,
                    packages,
                    representation,
                ))
            }),
        },
        etas_package::PackageTypeMetadata::Array { element } => ProjectExternalTypeInput::Array(
            Box::new(dependency_type_input_with_graph(package, packages, element)),
        ),
        etas_package::PackageTypeMetadata::List { element } => ProjectExternalTypeInput::List(
            Box::new(dependency_type_input_with_graph(package, packages, element)),
        ),
        etas_package::PackageTypeMetadata::Map { key, value } => ProjectExternalTypeInput::Map {
            key: Box::new(dependency_type_input_with_graph(package, packages, key)),
            value: Box::new(dependency_type_input_with_graph(package, packages, value)),
        },
        etas_package::PackageTypeMetadata::Set { element } => ProjectExternalTypeInput::Set(
            Box::new(dependency_type_input_with_graph(package, packages, element)),
        ),
        etas_package::PackageTypeMetadata::Range { index } => ProjectExternalTypeInput::Range(
            Box::new(dependency_type_input_with_graph(package, packages, index)),
        ),
        etas_package::PackageTypeMetadata::Slice { element } => ProjectExternalTypeInput::Slice(
            Box::new(dependency_type_input_with_graph(package, packages, element)),
        ),
        etas_package::PackageTypeMetadata::Option { inner } => ProjectExternalTypeInput::Option(
            Box::new(dependency_type_input_with_graph(package, packages, inner)),
        ),
        etas_package::PackageTypeMetadata::Result { ok, err } => ProjectExternalTypeInput::Result {
            ok: Box::new(dependency_type_input_with_graph(package, packages, ok)),
            err: Box::new(dependency_type_input_with_graph(package, packages, err)),
        },
        etas_package::PackageTypeMetadata::Record { fields } => ProjectExternalTypeInput::Record {
            fields: fields
                .iter()
                .map(|field| ProjectExternalRecordFieldInput {
                    name: field.name.clone(),
                    ty: dependency_type_input_with_graph(package, packages, &field.ty),
                })
                .collect(),
        },
        etas_package::PackageTypeMetadata::Tuple { elements } => ProjectExternalTypeInput::Tuple(
            elements
                .iter()
                .map(|element| dependency_type_input_with_graph(package, packages, element))
                .collect(),
        ),
        etas_package::PackageTypeMetadata::Function {
            input,
            output,
            effects,
        } => ProjectExternalTypeInput::Function {
            input: input
                .iter()
                .map(|input| dependency_type_input_with_graph(package, packages, input))
                .collect(),
            output: Box::new(dependency_type_input_with_graph(package, packages, output)),
            effects: effects
                .as_ref()
                .map(|row| dependency_effect_row_input(package, packages, row)),
        },
        etas_package::PackageTypeMetadata::Task { output, effects } => {
            ProjectExternalTypeInput::Task {
                output: Box::new(dependency_type_input_with_graph(package, packages, output)),
                effects: dependency_effect_row_input(package, packages, effects),
            }
        }
        etas_package::PackageTypeMetadata::Handler {
            handled,
            produced,
            result,
        } => ProjectExternalTypeInput::Handler {
            handled: dependency_effect_row_input(package, packages, handled),
            produced: produced
                .as_ref()
                .map(|row| dependency_effect_row_input(package, packages, row)),
            result: result.as_ref().map(|result| {
                Box::new(dependency_type_input_with_graph(package, packages, result))
            }),
        },
        etas_package::PackageTypeMetadata::Trust { wrapper, inner } => {
            ProjectExternalTypeInput::Trust {
                wrapper: wrapper.clone(),
                inner: Box::new(dependency_type_input_with_graph(package, packages, inner)),
            }
        }
        etas_package::PackageTypeMetadata::Message { inner } => ProjectExternalTypeInput::Message(
            Box::new(dependency_type_input_with_graph(package, packages, inner)),
        ),
        etas_package::PackageTypeMetadata::MemorySelection { inner } => {
            ProjectExternalTypeInput::MemorySelection(Box::new(dependency_type_input_with_graph(
                package, packages, inner,
            )))
        }
        etas_package::PackageTypeMetadata::Store { key, value } => {
            ProjectExternalTypeInput::Store {
                key: Box::new(dependency_type_input_with_graph(package, packages, key)),
                value: Box::new(dependency_type_input_with_graph(package, packages, value)),
            }
        }
        etas_package::PackageTypeMetadata::MemoryRegion { schema } => {
            ProjectExternalTypeInput::MemoryRegion(Box::new(dependency_type_input_with_graph(
                package, packages, schema,
            )))
        }
        etas_package::PackageTypeMetadata::ResourceHandle { name, args } => {
            ProjectExternalTypeInput::ResourceHandle {
                name: name.clone(),
                args: args
                    .iter()
                    .map(|arg| dependency_type_input_with_graph(package, packages, arg))
                    .collect(),
            }
        }
        etas_package::PackageTypeMetadata::Primitive { .. }
        | etas_package::PackageTypeMetadata::Var { .. }
        | etas_package::PackageTypeMetadata::Parameter { .. }
        | etas_package::PackageTypeMetadata::Prompt
        | etas_package::PackageTypeMetadata::PromptPart => type_input(ty),
    }
}

fn dependency_type_path(
    package: &ProjectExternalPackageInput,
    packages: &PackageGraph<'_>,
    path: &[String],
) -> Vec<String> {
    if path.first().is_some_and(|part| part == "std") {
        return path.to_vec();
    }
    let standard = packages
        .std_registry
        .lookup_qualified(path)
        .or_else(|| {
            (path.len() == 1)
                .then(|| {
                    packages
                        .std_registry
                        .lookup_prelude_in_namespace(&path[0], etas_std::StdNamespace::Type)
                })
                .flatten()
        })
        .filter(|symbol| symbol.kind == StdSymbolKind::Type);
    if let Some(standard) = standard {
        return standard.qualified_path.clone();
    }
    dependency_path_with_graph(package, packages, path)
}

fn type_input(ty: &etas_package::PackageTypeMetadata) -> ProjectExternalTypeInput {
    match ty {
        etas_package::PackageTypeMetadata::AgentContext { method } => {
            ProjectExternalTypeInput::AgentContext(method.clone())
        }
        etas_package::PackageTypeMetadata::Existential { bounds } => {
            ProjectExternalTypeInput::Existential {
                bounds: bounds
                    .iter()
                    .map(|bound| ProjectExternalSpecBoundInput {
                        spec: bound.spec.clone(),
                        args: bound.args.iter().map(type_input).collect(),
                    })
                    .collect(),
            }
        }
        etas_package::PackageTypeMetadata::Enum { path, variants } => {
            ProjectExternalTypeInput::Enum {
                path: path.clone(),
                variants: variants
                    .iter()
                    .map(|variant| ProjectExternalRecordFieldInput {
                        name: variant.name.clone(),
                        ty: type_input(&variant.ty),
                    })
                    .collect(),
            }
        }
        etas_package::PackageTypeMetadata::Primitive { name } => {
            ProjectExternalTypeInput::Primitive(name.clone())
        }
        etas_package::PackageTypeMetadata::Var { name } => {
            ProjectExternalTypeInput::Var(name.clone())
        }
        etas_package::PackageTypeMetadata::Parameter { owner, position } => {
            ProjectExternalTypeInput::Parameter {
                owner: owner.clone(),
                position: *position,
            }
        }
        etas_package::PackageTypeMetadata::Named { path } => {
            ProjectExternalTypeInput::Named(path.clone())
        }
        etas_package::PackageTypeMetadata::Applied { path, args } => {
            ProjectExternalTypeInput::Applied {
                path: path.clone(),
                args: args.iter().map(type_input).collect(),
            }
        }
        etas_package::PackageTypeMetadata::Alias { path, target } => {
            ProjectExternalTypeInput::Alias {
                path: path.clone(),
                target: Box::new(type_input(target)),
            }
        }
        etas_package::PackageTypeMetadata::Nominal {
            path,
            representation,
        } => ProjectExternalTypeInput::Nominal {
            path: path.clone(),
            representation: representation
                .as_ref()
                .map(|representation| Box::new(type_input(representation))),
        },
        etas_package::PackageTypeMetadata::Array { element } => {
            ProjectExternalTypeInput::Array(Box::new(type_input(element)))
        }
        etas_package::PackageTypeMetadata::List { element } => {
            ProjectExternalTypeInput::List(Box::new(type_input(element)))
        }
        etas_package::PackageTypeMetadata::Map { key, value } => ProjectExternalTypeInput::Map {
            key: Box::new(type_input(key)),
            value: Box::new(type_input(value)),
        },
        etas_package::PackageTypeMetadata::Set { element } => {
            ProjectExternalTypeInput::Set(Box::new(type_input(element)))
        }
        etas_package::PackageTypeMetadata::Range { index } => {
            ProjectExternalTypeInput::Range(Box::new(type_input(index)))
        }
        etas_package::PackageTypeMetadata::Slice { element } => {
            ProjectExternalTypeInput::Slice(Box::new(type_input(element)))
        }
        etas_package::PackageTypeMetadata::Option { inner } => {
            ProjectExternalTypeInput::Option(Box::new(type_input(inner)))
        }
        etas_package::PackageTypeMetadata::Result { ok, err } => ProjectExternalTypeInput::Result {
            ok: Box::new(type_input(ok)),
            err: Box::new(type_input(err)),
        },
        etas_package::PackageTypeMetadata::Record { fields } => ProjectExternalTypeInput::Record {
            fields: fields
                .iter()
                .map(|field| ProjectExternalRecordFieldInput {
                    name: field.name.clone(),
                    ty: type_input(&field.ty),
                })
                .collect(),
        },
        etas_package::PackageTypeMetadata::Tuple { elements } => {
            ProjectExternalTypeInput::Tuple(elements.iter().map(type_input).collect())
        }
        etas_package::PackageTypeMetadata::Function {
            input,
            output,
            effects,
        } => ProjectExternalTypeInput::Function {
            input: input.iter().map(type_input).collect(),
            output: Box::new(type_input(output)),
            effects: effects.as_ref().map(effect_row_input),
        },
        etas_package::PackageTypeMetadata::Task { output, effects } => {
            ProjectExternalTypeInput::Task {
                output: Box::new(type_input(output)),
                effects: effect_row_input(effects),
            }
        }
        etas_package::PackageTypeMetadata::Handler {
            handled,
            produced,
            result,
        } => ProjectExternalTypeInput::Handler {
            handled: effect_row_input(handled),
            produced: produced.as_ref().map(effect_row_input),
            result: result.as_ref().map(|result| Box::new(type_input(result))),
        },
        etas_package::PackageTypeMetadata::Trust { wrapper, inner } => {
            ProjectExternalTypeInput::Trust {
                wrapper: wrapper.clone(),
                inner: Box::new(type_input(inner)),
            }
        }
        etas_package::PackageTypeMetadata::Prompt => ProjectExternalTypeInput::Prompt,
        etas_package::PackageTypeMetadata::PromptPart => ProjectExternalTypeInput::PromptPart,
        etas_package::PackageTypeMetadata::Message { inner } => {
            ProjectExternalTypeInput::Message(Box::new(type_input(inner)))
        }
        etas_package::PackageTypeMetadata::MemorySelection { inner } => {
            ProjectExternalTypeInput::MemorySelection(Box::new(type_input(inner)))
        }
        etas_package::PackageTypeMetadata::Store { key, value } => {
            ProjectExternalTypeInput::Store {
                key: Box::new(type_input(key)),
                value: Box::new(type_input(value)),
            }
        }
        etas_package::PackageTypeMetadata::MemoryRegion { schema } => {
            ProjectExternalTypeInput::MemoryRegion(Box::new(type_input(schema)))
        }
        etas_package::PackageTypeMetadata::ResourceHandle { name, args } => {
            ProjectExternalTypeInput::ResourceHandle {
                name: name.clone(),
                args: args.iter().map(type_input).collect(),
            }
        }
    }
}

fn external_module_input(
    module: etas_package::PackageExternalModuleMetadata,
    packages: &PackageGraph<'_>,
) -> Result<ProjectExternalModuleInput, DriverError> {
    let package = external_package_for_owner(packages, module.package.as_ref())?;
    let path = package
        .and_then(|package_id| packages.iter().find(|candidate| candidate.id == package_id))
        .map_or_else(
            || module.path.clone(),
            |package| dependency_path_with_graph(package, packages, &module.path),
        );
    Ok(ProjectExternalModuleInput {
        package,
        id: ExternalModuleId(module.id),
        path: ModulePath { segments: path },
        exports: module
            .exports
            .into_iter()
            .map(|export| ProjectExternalExportInput {
                symbol: ExternalSymbolId(export.id),
                name: export.name,
                visibility: if export.visibility == "public" {
                    etas_hir::Visibility::Public
                } else {
                    etas_hir::Visibility::Private
                },
            })
            .collect(),
    })
}

fn external_package_for_owner(
    packages: &PackageGraph<'_>,
    owner: Option<&etas_package::PackageExternalModuleOwnerMetadata>,
) -> Result<Option<ExternalPackageId>, DriverError> {
    let Some(owner) = owner else {
        return Ok(None);
    };
    packages
        .iter()
        .find_map(|package| {
            (package.name == owner.identity.name
                && package.version == owner.identity.version
                && package.edition == owner.identity.edition
                && package.import_root == owner.import_root)
                .then_some(package.id)
        })
        .map(Some)
        .ok_or_else(|| {
            DriverError::InvalidInput(format!(
                "external module owner `{}` {} with import root `{}` is not present in resolved package environment",
                owner.identity.name, owner.identity.version, owner.import_root
            ))
        })
}

fn dependency_effect_metadata(
    metadata: &etas_package::PackageEnvironmentMetadata,
    packages: &PackageGraph<'_>,
) -> Result<etas_effects::DependencyEffectMetadata, DriverError> {
    let mut tags = Vec::new();
    for tag in &metadata.effect_metadata.tags {
        tags.push(etas_effects::DependencyEffectTag {
            path: tag.path.clone(),
            runtime_requirement: tag
                .runtime_requirement
                .as_deref()
                .map(runtime_requirement)
                .transpose()?,
        });
    }
    collect_dependency_effect_tags(&metadata.dependencies, packages, &mut tags)?;
    let mut extensions = metadata
        .effect_metadata
        .extensions
        .iter()
        .map(|extension| etas_effects::DependencyEffectExtension {
            package: None,
            child: extension.child.clone(),
            parent: extension.parent.clone(),
        })
        .collect::<Vec<_>>();
    collect_dependency_effect_extensions(&metadata.dependencies, packages, &mut extensions);
    Ok(etas_effects::DependencyEffectMetadata {
        source_bindings: Vec::new(),
        tags,
        actions: Vec::new(),
        extensions,
    })
}

fn collect_dependency_effect_tags(
    dependencies: &[etas_package::ResolvedDependency],
    packages: &PackageGraph<'_>,
    output: &mut Vec<etas_effects::DependencyEffectTag>,
) -> Result<(), DriverError> {
    for dependency in dependencies {
        if is_builtin_dependency(dependency) {
            continue;
        }
        let package = external_package_input_for_dependency(dependency);
        for tag in &dependency.effect_metadata.tags {
            let runtime_requirement = tag
                .runtime_requirement
                .as_deref()
                .map(runtime_requirement)
                .transpose()?;
            output.push(etas_effects::DependencyEffectTag {
                path: dependency_path_with_graph(&package, packages, &tag.path),
                runtime_requirement,
            });
        }
        output.extend(dependency.public_metadata.effects.iter().map(|effect| {
            etas_effects::DependencyEffectTag {
                path: dependency_path_with_graph(&package, packages, &effect.path),
                runtime_requirement: None,
            }
        }));
        collect_dependency_effect_tags(&dependency.dependencies, packages, output)?;
    }
    Ok(())
}

fn collect_dependency_effect_extensions(
    dependencies: &[etas_package::ResolvedDependency],
    packages: &PackageGraph<'_>,
    output: &mut Vec<etas_effects::DependencyEffectExtension>,
) {
    for dependency in dependencies {
        if is_builtin_dependency(dependency) {
            continue;
        }
        let package = external_package_input_for_dependency(dependency);
        output.extend(
            dependency
                .effect_metadata
                .extensions
                .iter()
                .map(|extension| etas_effects::DependencyEffectExtension {
                    package: Some(package.id.0),
                    child: dependency_path_with_graph(&package, packages, &extension.child),
                    parent: if is_standard_effect_path(&extension.parent) {
                        extension.parent.clone()
                    } else {
                        dependency_path_with_graph(&package, packages, &extension.parent)
                    },
                }),
        );
        collect_dependency_effect_extensions(&dependency.dependencies, packages, output);
    }
}

fn external_package_input_for_dependency(
    dependency: &etas_package::ResolvedDependency,
) -> ProjectExternalPackageInput {
    let key = external_package_key(dependency);
    ProjectExternalPackageInput {
        id: stable_external_package_id(&key),
        name: dependency.identity.name.clone(),
        version: dependency.identity.version.clone(),
        edition: dependency.identity.edition.clone(),
        import_root: dependency.import_root.clone(),
        std_compatibility: dependency.std_compatibility.clone(),
    }
}

fn is_standard_effect_path(path: &[String]) -> bool {
    is_standard_effect_base(&path.join("."))
}

fn runtime_requirement(value: &str) -> Result<etas_effects::RuntimeRequirementReason, DriverError> {
    match value {
        "Agentic" => Ok(etas_effects::RuntimeRequirementReason::Agentic),
        "ToolCall" => Ok(etas_effects::RuntimeRequirementReason::ToolCall),
        "HostAuthority" => Ok(etas_effects::RuntimeRequirementReason::HostAuthority),
        "DurableMemory" => Ok(etas_effects::RuntimeRequirementReason::DurableMemory),
        "Approval" => Ok(etas_effects::RuntimeRequirementReason::Approval),
        "Checkpoint" => Ok(etas_effects::RuntimeRequirementReason::Checkpoint),
        "Time" => Ok(etas_effects::RuntimeRequirementReason::Time),
        "Network" => Ok(etas_effects::RuntimeRequirementReason::Network),
        "Console" => Ok(etas_effects::RuntimeRequirementReason::Console),
        "Clipboard" => Ok(etas_effects::RuntimeRequirementReason::Clipboard),
        "Ui" => Ok(etas_effects::RuntimeRequirementReason::Ui),
        "Notification" => Ok(etas_effects::RuntimeRequirementReason::Notification),
        "FileIO" => Ok(etas_effects::RuntimeRequirementReason::FileIO),
        "Command" => Ok(etas_effects::RuntimeRequirementReason::Command),
        "SecretAccess" => Ok(etas_effects::RuntimeRequirementReason::SecretAccess),
        "Compiler" => Ok(etas_effects::RuntimeRequirementReason::Compiler),
        "RuntimeHandler" => Ok(etas_effects::RuntimeRequirementReason::RuntimeHandler),
        other => Err(DriverError::InvalidInput(format!(
            "unknown package effect runtime requirement `{other}`"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_selector_bounds_keep_identity_and_rewrite_dependency_paths() {
        let package = ProjectExternalPackageInput {
            id: ExternalPackageId(7),
            name: "example".into(),
            version: "1".into(),
            edition: "2026".into(),
            import_root: "dep.library".into(),
            std_compatibility: etas_std::StdRegistryVersion::phase1().compatibility_identity(),
        };
        let clause = etas_package::PackageTraceSpecClauseMetadata {
            kind: etas_package::PackageTraceSpecClauseKindMetadata::Allow,
            pattern: None,
            guard: None,
            target: None,
            obligation: None,
            selector_bounds: vec![etas_package::PackageTraceSelectorBoundMetadata {
                operand: etas_package::PackageTraceSelectorOperandMetadata::Pattern,
                effect_path: vec!["Fs".into(), "read".into()],
                argument: 0,
                binding: "R".into(),
                spec_path: vec!["Within".into()],
                spec_args: vec![etas_package::PackageTypeMetadata::Named {
                    path: vec!["ReportsRoot".into()],
                }],
            }],
        };
        let projected = dependency_trace_spec_clause_input(
            &package,
            &PackageGraph {
                packages: std::slice::from_ref(&package),
                std_registry: &etas_std::standard_registry(),
            },
            &clause,
        );
        let [bound] = projected.selector_bounds.as_slice() else {
            panic!("selector bound was lost");
        };
        assert_eq!(
            bound.operand,
            ProjectExternalTraceSelectorOperandInput::Pattern
        );
        assert_eq!(bound.effect_path, ["Fs", "read"]);
        assert_eq!(bound.spec_path, ["dep", "library", "Within"]);
        assert_eq!(
            bound.spec_args,
            [ProjectExternalTypeInput::Named(vec![
                "dep".into(),
                "library".into(),
                "ReportsRoot".into()
            ])]
        );
    }

    #[test]
    fn dependency_types_follow_the_selected_std_prelude() {
        let mut builder = etas_std::StdRegistryBuilder::new(etas_std::StdRegistryVersion::phase1());
        let module = builder.module(&["std", "sdk"], "");
        let error = builder.symbol(
            module,
            "SdkError",
            StdSymbolKind::Type,
            etas_std::StdDecl::Type(etas_std::TypeDecl::generic(
                "SdkError",
                &[],
                etas_std::TypeDeclKind::Struct,
            )),
            "",
        );
        builder.prelude("SdkFailure", error);
        let registry = builder.finish();
        let package = ProjectExternalPackageInput {
            id: ExternalPackageId(7),
            name: "library".into(),
            version: "1.0.0".into(),
            edition: "2026".into(),
            import_root: "vendor.library".into(),
            std_compatibility: registry.version().compatibility_identity(),
        };
        let graph = PackageGraph {
            packages: std::slice::from_ref(&package),
            std_registry: &registry,
        };
        let sdk_type = dependency_type_input_with_graph(
            &package,
            &graph,
            &etas_package::PackageTypeMetadata::Named {
                path: vec!["SdkFailure".into()],
            },
        );
        assert_eq!(
            sdk_type,
            ProjectExternalTypeInput::Named(vec!["std".into(), "sdk".into(), "SdkError".into()])
        );
        let owned_type = dependency_type_input_with_graph(
            &package,
            &graph,
            &etas_package::PackageTypeMetadata::Named {
                path: vec!["LibraryError".into()],
            },
        );
        assert_eq!(
            owned_type,
            ProjectExternalTypeInput::Named(vec![
                "vendor".into(),
                "library".into(),
                "LibraryError".into()
            ])
        );
    }

    #[test]
    fn dependency_type_input_preserves_std_prelude_types_without_package_prefix() {
        let package = ProjectExternalPackageInput {
            id: ExternalPackageId(7),
            name: "edk-algorithm".to_owned(),
            version: "0.1.0".to_owned(),
            edition: "2026".to_owned(),
            import_root: "edk.algorithm".to_owned(),
            std_compatibility: etas_std::StdRegistryVersion::phase1().compatibility_identity(),
        };

        let std_error = dependency_type_input(
            &package,
            &etas_package::PackageTypeMetadata::Named {
                path: vec!["IOError".to_owned()],
            },
        );
        assert_eq!(
            std_error,
            ProjectExternalTypeInput::Named(vec!["std".into(), "io".into(), "IOError".into()])
        );

        let package_error = dependency_type_input(
            &package,
            &etas_package::PackageTypeMetadata::Named {
                path: vec!["HttpError".to_owned()],
            },
        );
        assert_eq!(
            package_error,
            ProjectExternalTypeInput::Named(vec![
                "edk".to_owned(),
                "algorithm".to_owned(),
                "HttpError".to_owned()
            ])
        );
    }

    #[test]
    fn frontend_environment_preserves_typed_action_selectors_for_checked_lowering() {
        let metadata = etas_package::PackageEnvironmentMetadata {
            dependencies: vec![etas_package::ResolvedDependency {
                identity: etas_package::PackageIdentity {
                    name: "typed-errors".to_owned(),
                    version: "0.1.0".to_owned(),
                    edition: "2026".to_owned(),
                },
                std_compatibility: etas_std::StdRegistryVersion::phase1().compatibility_identity(),
                import_root: "errors".to_owned(),
                source: etas_package::ResolvedDependencySource::Vendor {
                    path: ".etas/vendor/errors".to_owned(),
                    checksum: "blake3:00".to_owned(),
                    store: None,
                    definition_origin: None,
                },
                dependencies: Vec::new(),
                public_metadata: etas_package::PackagePublicMetadata {
                    effects: vec![etas_package::PackageNamedSignatureMetadata {
                        generic_params: Vec::new(),
                        path: vec!["errors".to_owned(), "Net".to_owned()],
                        visibility: "public".to_owned(),
                        ty: None,
                    }],
                    actions: vec![etas_package::PackageEffectActionSignatureMetadata {
                        selects_by_owner: false,
                        default_handler_effects: None,
                        param_names: Vec::new(),
                        parameter_defaults: Vec::new(),
                        path: vec!["errors".to_owned(), "Net".to_owned(), "request".to_owned()],
                        generic_params: vec![
                            etas_package::metadata::PackageActionGenericParamMetadata {
                                requires_copy: None,
                                name: "resource".to_owned(),
                                kind: etas_package::metadata::PackageCallableGenericParamKindMetadata::Type,
                                bounds: Vec::new(),
                            },
                        ],
                        params: Vec::new(),
                        effect_args: vec![etas_package::PackageEffectActionArgKindMetadata::Type],
                        selector_param_names: vec!["resource".to_owned()],
                        selector_defaults: vec![Some(
                            etas_package::PackageEffectArgMetadata::Type {
                                ty: etas_package::PackageTypeMetadata::Array {
                                    element: Box::new(
                                        etas_package::PackageTypeMetadata::Primitive {
                                            name: "i32".to_owned(),
                                        },
                                    ),
                                },
                            },
                        )],
                        output: etas_package::PackageTypeMetadata::Primitive {
                            name: "unit".to_owned(),
                        },
                        returns_never: false,
                        visibility: "public".to_owned(),
                    }],
                    ..Default::default()
                },
                effect_metadata: Default::default(),
                tool_bindings: Vec::new(),
            }],
            metadata_fingerprint: "test".to_owned(),
            ..Default::default()
        };

        let environment = frontend_environment(metadata).expect("environment converts");
        assert!(
            environment
                .external_effect_metadata
                .tags
                .iter()
                .any(|tag| tag.path == ["errors", "Net"])
        );
        assert!(environment.external_effect_metadata.actions.is_empty());
        let action = environment
            .external_public_metadata
            .first()
            .and_then(|metadata| metadata.actions.first())
            .expect("typed external action metadata");
        assert!(matches!(
            action.selector_defaults.as_slice(),
            [Some(ProjectExternalEffectArgInput::Type(
                ProjectExternalTypeInput::Array(item)
            ))] if matches!(item.as_ref(), ProjectExternalTypeInput::Primitive(name) if name == "i32")
        ));
    }

    #[test]
    fn frontend_environment_preserves_generic_callable_effect_identity() {
        let generics = vec![
            etas_package::metadata::PackageCallableGenericParamMetadata {
                requires_copy: None,
                name: "R".to_owned(),
                kind: etas_package::metadata::PackageCallableGenericParamKindMetadata::Type,
                bounds: Vec::new(),
            },
            etas_package::metadata::PackageCallableGenericParamMetadata {
                requires_copy: None,
                name: "E".to_owned(),
                kind: etas_package::metadata::PackageCallableGenericParamKindMetadata::Effect,
                bounds: Vec::new(),
            },
        ];
        let generic_effect = etas_package::PackageEffectRowMetadata {
            effects: vec![etas_package::PackageEffectRefMetadata {
                path: vec!["Fs".to_owned(), "read".to_owned()],
                args: vec![etas_package::PackageEffectArgMetadata::Type {
                    ty: etas_package::PackageTypeMetadata::Var {
                        name: "R".to_owned(),
                    },
                }],
            }],
            tail: Some("E".to_owned()),
        };
        let metadata = etas_package::PackageEnvironmentMetadata {
            dependencies: vec![etas_package::ResolvedDependency {
                identity: etas_package::PackageIdentity {
                    name: "generic-fs".to_owned(),
                    version: "0.1.0".to_owned(),
                    edition: "2026".to_owned(),
                },
                std_compatibility: etas_std::StdRegistryVersion::phase1().compatibility_identity(),
                import_root: "dep".to_owned(),
                source: etas_package::ResolvedDependencySource::Vendor {
                    path: ".etas/vendor/generic-fs".to_owned(),
                    checksum: "blake3:00".to_owned(),
                    store: None,
                    definition_origin: None,
                },
                dependencies: Vec::new(),
                public_metadata: etas_package::PackagePublicMetadata {
                    flows: vec![etas_package::PackageFlowSignatureMetadata {
                        definition: None,
                        parameter_defaults: Vec::new(),
                        path: vec!["api".to_owned(), "read".to_owned()],
                        generic_params: generics,
                        param_names: Vec::new(),
                        params: Vec::new(),
                        output: etas_package::PackageTypeMetadata::Primitive {
                            name: "unit".to_owned(),
                        },
                        effects: Some(generic_effect.clone()),
                        visibility: "public".to_owned(),
                    }],
                    effect_summaries: vec![etas_package::PackageEffectSummaryMetadata {
                        callable_body: None,
                        definition: None,
                        residual_checks: vec![],
                        behavior: None,
                        handler_requests: None,
                        returned_callables: None,
                        default_handler_effects: None,
                        item: vec!["api".to_owned(), "read".to_owned()],
                        public_effects: generic_effect.clone(),
                        requested_actions: generic_effect,
                        handled_requested_actions: Default::default(),
                        latent_flows: Vec::new(),
                        action_trace: Default::default(),
                    }],
                    ..Default::default()
                },
                effect_metadata: Default::default(),
                tool_bindings: Vec::new(),
            }],
            metadata_fingerprint: "test".to_owned(),
            ..Default::default()
        };

        let environment = frontend_environment(metadata).expect("environment converts");
        let metadata = environment
            .external_public_metadata
            .first()
            .expect("external metadata should exist");
        let flow = metadata.flows.first().expect("external flow should exist");
        assert_eq!(flow.path, ["dep", "api", "read"]);
        assert_eq!(flow.generic_params.len(), 2);
        assert_eq!(flow.generic_params[0].name, "R");
        assert!(matches!(
            flow.generic_params[1].kind,
            etas_frontend::ProjectExternalCallableGenericParamKindInput::Effect
        ));
        let summary = metadata
            .effect_summaries
            .first()
            .expect("external effect summary should exist");
        assert!(matches!(
            summary.requested_actions.effects[0].args.as_slice(),
            [ProjectExternalEffectArgInput::Type(ProjectExternalTypeInput::Var(name))]
                if name == "R"
        ));
        assert_eq!(summary.requested_actions.tail.as_deref(), Some("E"));
    }

    #[test]
    fn frontend_environment_does_not_project_builtin_std_as_external_package() {
        let std_dependency = etas_package::metadata::builtin_std_dependency(
            etas_package::metadata::BUILTIN_STD_VERSION.to_owned(),
            "2026".to_owned(),
        );
        let metadata = etas_package::PackageEnvironmentMetadata {
            external_modules: std_dependency.public_metadata.modules.clone(),
            dependencies: vec![std_dependency],
            metadata_fingerprint: "test".to_owned(),
            ..Default::default()
        };

        let environment = frontend_environment(metadata).expect("environment converts");
        assert!(
            environment.external_packages.is_empty(),
            "builtin std is compiler-known and must not be exposed as an external package"
        );
        assert!(
            environment.external_modules.is_empty(),
            "builtin std modules must resolve through the frontend std provider"
        );
        assert!(
            environment.external_public_metadata.is_empty(),
            "builtin std public metadata must not create a second external type/effect identity"
        );
        assert!(
            environment.external_effect_metadata.tags.is_empty()
                && environment.external_effect_metadata.actions.is_empty(),
            "builtin std effects/actions are supplied by the effect registry"
        );
    }

    #[test]
    fn frontend_environment_projects_dependency_effect_summary_rows() {
        fn path(segments: &[&str]) -> Vec<String> {
            segments
                .iter()
                .map(|segment| (*segment).to_owned())
                .collect()
        }

        fn effect(
            path: &[&str],
            args: Vec<etas_package::PackageEffectArgMetadata>,
        ) -> etas_package::PackageEffectRefMetadata {
            etas_package::PackageEffectRefMetadata {
                path: path.iter().map(|segment| (*segment).to_owned()).collect(),
                args,
            }
        }

        fn row(
            effects: Vec<etas_package::PackageEffectRefMetadata>,
        ) -> etas_package::PackageEffectRowMetadata {
            etas_package::PackageEffectRowMetadata {
                effects,
                tail: None,
            }
        }

        let metadata = etas_package::PackageEnvironmentMetadata {
            dependencies: vec![etas_package::ResolvedDependency {
                identity: etas_package::PackageIdentity {
                    name: "edk-http".to_owned(),
                    version: "0.1.0".to_owned(),
                    edition: "2026".to_owned(),
                },
                std_compatibility: etas_std::StdRegistryVersion::phase1().compatibility_identity(),
                import_root: "edk.http".to_owned(),
                source: etas_package::ResolvedDependencySource::Vendor {
                    path: ".etas/vendor/edk-http".to_owned(),
                    checksum: "blake3:00".to_owned(),
                    store: None,
                    definition_origin: None,
                },
                dependencies: Vec::new(),
                public_metadata: etas_package::PackagePublicMetadata {
                    effects: vec![etas_package::PackageNamedSignatureMetadata {
                        generic_params: Vec::new(),
                        path: vec!["effects".to_owned(), "EdkHttp".to_owned()],
                        visibility: "public".to_owned(),
                        ty: None,
                    }],
                    actions: vec![etas_package::PackageEffectActionSignatureMetadata {
                        selects_by_owner: false,
                        default_handler_effects: None,
                        param_names: Vec::new(),
                        parameter_defaults: Vec::new(),
                        path: vec![
                            "effects".to_owned(),
                            "EdkHttp".to_owned(),
                            "request".to_owned(),
                        ],
                        generic_params: Vec::new(),
                        params: Vec::new(),
                        effect_args: vec![
                            etas_package::PackageEffectActionArgKindMetadata::StringPattern,
                        ],
                        selector_param_names: vec![String::new()],
                        selector_defaults: vec![None],
                        output: etas_package::PackageTypeMetadata::Primitive {
                            name: "unit".to_owned(),
                        },
                        returns_never: false,
                        visibility: "public".to_owned(),
                    }],
                    effect_summaries: vec![etas_package::PackageEffectSummaryMetadata {
                        callable_body: None,
                        definition: None,
                        residual_checks: vec![],
                        behavior: None,
                        handler_requests: None,
                        returned_callables: None,
                        default_handler_effects: None,
                        item: vec!["client".to_owned(), "request".to_owned()],
                        public_effects: row(vec![
                            effect(
                                &["effects", "EdkHttp", "request"],
                                vec![
                                    etas_package::PackageEffectArgMetadata::String {
                                        value: "GET".to_owned(),
                                    },
                                    etas_package::PackageEffectArgMetadata::Path {
                                        path: path(&["ApiHost"]),
                                    },
                                ],
                            ),
                            effect(
                                &["Error"],
                                vec![etas_package::PackageEffectArgMetadata::Path {
                                    path: path(&["HttpError"]),
                                }],
                            ),
                            effect(&["Network"], Vec::new()),
                        ]),
                        requested_actions: row(vec![
                            effect(&["Console", "stdout_write"], Vec::new()),
                            effect(
                                &["effects", "EdkHttp", "request"],
                                vec![
                                    etas_package::PackageEffectArgMetadata::String {
                                        value: "GET".to_owned(),
                                    },
                                    etas_package::PackageEffectArgMetadata::Path {
                                        path: path(&["ApiHost"]),
                                    },
                                ],
                            ),
                        ]),
                        handled_requested_actions: row(vec![effect(
                            &["Console", "stdout_write"],
                            Vec::new(),
                        )]),
                        latent_flows: vec![etas_package::PackageLatentFlowSummaryMetadata {
                            residual_checks: vec![],
                            declared_bound: row(vec![effect(
                                &["effects", "EdkHttp", "request"],
                                vec![etas_package::PackageEffectArgMetadata::Path {
                                    path: path(&["ApiHost"]),
                                }],
                            )]),
                            inferred_effects: row(vec![effect(
                                &["Error"],
                                vec![etas_package::PackageEffectArgMetadata::Path {
                                    path: path(&["HttpError"]),
                                }],
                            )]),
                        }],
                        action_trace: Default::default(),
                    }],
                    ..Default::default()
                },
                effect_metadata: etas_package::PackageEffectMetadata {
                    extensions: vec![etas_package::PackageEffectExtensionMetadata {
                        child: vec!["effects".to_owned(), "EdkHttp".to_owned()],
                        parent: vec!["Network".to_owned()],
                    }],
                    ..Default::default()
                },
                tool_bindings: Vec::new(),
            }],
            metadata_fingerprint: "test".to_owned(),
            ..Default::default()
        };

        let environment = frontend_environment(metadata).expect("environment converts");
        let summary = environment
            .external_public_metadata
            .first()
            .and_then(|metadata| metadata.effect_summaries.first())
            .expect("projected summary exists");
        assert_eq!(summary.item, ["edk", "http", "client", "request"]);
        assert_eq!(
            summary.public_effects.effects[0].path,
            ["edk", "http", "effects", "EdkHttp", "request"]
        );
        assert_eq!(
            summary.public_effects.effects[0].args,
            [
                ProjectExternalEffectArgInput::String("GET".to_owned()),
                ProjectExternalEffectArgInput::Path(path(&["edk", "http", "ApiHost"]))
            ]
        );
        assert_eq!(summary.public_effects.effects[1].path, ["Error"]);
        assert_eq!(
            summary.public_effects.effects[1].args,
            [ProjectExternalEffectArgInput::Path(path(&[
                "edk",
                "http",
                "HttpError"
            ]))]
        );
        assert_eq!(
            summary.requested_actions.effects[0].path,
            ["Console", "stdout_write"]
        );
        assert_eq!(
            summary.requested_actions.effects[1].path,
            ["edk", "http", "effects", "EdkHttp", "request"]
        );
        assert_eq!(
            summary.handled_requested_actions.effects[0].path,
            ["Console", "stdout_write"]
        );
        assert_eq!(
            summary.latent_flows[0].declared_bound.effects[0].args,
            [ProjectExternalEffectArgInput::Path(path(&[
                "edk", "http", "ApiHost"
            ]))]
        );
        assert_eq!(
            summary.latent_flows[0].inferred_effects.effects[0].args,
            [ProjectExternalEffectArgInput::Path(path(&[
                "edk",
                "http",
                "HttpError"
            ]))]
        );
        assert!(
            environment
                .external_effect_metadata
                .tags
                .iter()
                .any(|tag| tag.path == ["edk", "http", "effects", "EdkHttp"])
        );
        assert!(
            environment
                .external_public_metadata
                .iter()
                .flat_map(|metadata| &metadata.actions)
                .any(|action| action.path == ["edk", "http", "effects", "EdkHttp", "request"])
        );
        assert!(
            environment
                .external_effect_metadata
                .extensions
                .iter()
                .any(|extension| {
                    extension.child == ["edk", "http", "effects", "EdkHttp"]
                        && extension.parent == ["Network"]
                })
        );
    }
}
