use std::{future::Future, num::NonZeroUsize, pin::Pin, sync::Arc};

use etas_code::descriptor::DescriptorLimits;
use etas_frontend::code::definition::NativeDefinitionStore;
use etas_host::{
    HostError,
    compiler::{CompilerClient, CompilerRequest, CompilerResponse, limits::CompilerResourceLimits},
    execution::OperationContext,
};

use super::{admission::CompilerAdmission, publication::NativeCandidateStore};

#[derive(Clone, Copy, Debug)]
pub struct NativeCompilerConfig {
    pub descriptors: DescriptorLimits,
    pub max_retained_candidates: usize,
    pub max_retained_candidate_bytes: u64,
    pub resources: CompilerResourceLimits,
    pub max_active_workers: NonZeroUsize,
}

impl Default for NativeCompilerConfig {
    fn default() -> Self {
        Self {
            descriptors: Default::default(),
            max_retained_candidates: 64,
            max_retained_candidate_bytes: 256 * 1024 * 1024,
            resources: Default::default(),
            max_active_workers: NonZeroUsize::MIN,
        }
    }
}

#[derive(Clone)]
pub struct NativeCompilerService {
    pub(super) definitions: Arc<NativeDefinitions>,
    pub(super) candidates: Arc<NativeCandidateStore>,
    pub(super) contexts: Arc<
        std::sync::Mutex<
            std::collections::HashMap<
                etas_code::RevisionKey,
                Vec<std::sync::Weak<NativeDefinitionStore>>,
            >,
        >,
    >,
    pub(super) config: NativeCompilerConfig,
    pub(super) admission: Arc<CompilerAdmission>,
    pub(super) package_sources: Option<Arc<super::sources::CompilerPackageSources>>,
}

type DefinitionLoader = dyn Fn() -> Result<Arc<NativeDefinitionStore>, String> + Send + Sync;

pub(super) struct NativeDefinitions {
    ready: std::sync::OnceLock<Result<Arc<NativeDefinitionStore>, String>>,
    loader: Option<Arc<DefinitionLoader>>,
}
impl NativeDefinitions {
    pub(super) fn from_store(store: Arc<NativeDefinitionStore>) -> Self {
        Self {
            ready: std::sync::OnceLock::from(Ok(store)),
            loader: None,
        }
    }

    pub(super) fn get(&self) -> Result<&Arc<NativeDefinitionStore>, String> {
        self.ready
            .get_or_init(|| {
                self.loader
                    .as_ref()
                    .expect("lazy compiler context has a loader")()
            })
            .as_ref()
            .map_err(Clone::clone)
    }
}
impl std::ops::Deref for NativeDefinitions {
    type Target = NativeDefinitionStore;
    fn deref(&self) -> &Self::Target {
        self.get()
            .expect("compiler operation initialized its native context")
    }
}

impl NativeCompilerService {
    pub fn new(definitions: Arc<NativeDefinitionStore>, config: NativeCompilerConfig) -> Self {
        Self {
            definitions: Arc::new(NativeDefinitions {
                ready: std::sync::OnceLock::from(Ok(definitions)),
                loader: None,
            }),
            candidates: Arc::new(NativeCandidateStore::default()),
            contexts: Arc::default(),
            config,
            admission: Arc::new(CompilerAdmission::new(config.max_active_workers)),
            package_sources: None,
        }
    }

    pub fn with_lazy_definitions(
        mut self,
        loader: impl Fn() -> Result<Arc<NativeDefinitionStore>, String> + Send + Sync + 'static,
    ) -> Self {
        self.definitions = Arc::new(NativeDefinitions {
            ready: Default::default(),
            loader: Some(Arc::new(loader)),
        });
        self
    }

    pub fn from_lazy_definitions(
        config: NativeCompilerConfig,
        loader: impl Fn() -> Result<Arc<NativeDefinitionStore>, String> + Send + Sync + 'static,
    ) -> Self {
        Self {
            definitions: Arc::new(NativeDefinitions {
                ready: Default::default(),
                loader: Some(Arc::new(loader)),
            }),
            candidates: Arc::default(),
            contexts: Arc::default(),
            config,
            admission: Arc::new(CompilerAdmission::new(config.max_active_workers)),
            package_sources: None,
        }
    }

    pub(super) fn definitions_for(
        &self,
        reference: &etas_code::definition::DefinitionRef,
    ) -> Result<Arc<NativeDefinitionStore>, HostError> {
        let contexts = self.contexts.lock().expect("native compiler context index");
        if let Some(contexts) = contexts.get(&reference.revision().key()) {
            for context in contexts.iter().filter_map(std::sync::Weak::upgrade) {
                if context.resolve(reference).is_ok() {
                    return Ok(context);
                }
            }
        }
        drop(contexts);
        let context = self
            .definitions
            .get()
            .map_err(|reason| HostError::new(etas_host::HostErrorCode::InvalidRequest, reason))?;
        context
            .resolve(reference)
            .map_err(super::error::definition_error)?;
        Ok(context.clone())
    }

    pub fn with_project_sources(
        mut self,
        loaded: &crate::LoadedDriverProject,
    ) -> Result<Self, crate::DriverError> {
        let checked = self.definitions.catalog().checked_program();
        super::source_definition_origins(loaded, checked)?;
        loaded
            .source_definition_provenance
            .validate_external_definition_origins(checked)?;
        self.package_sources = match (&loaded.package_root, &loaded.package_environment) {
            (Some(root), Some(environment)) => {
                Some(Arc::new(super::sources::CompilerPackageSources {
                    root: root.clone(),
                    environment: environment.clone(),
                }))
            }
            (None, None) => None,
            _ => {
                return Err(crate::DriverError::InvalidInput(
                    "compiler package source provider is incomplete".into(),
                ));
            }
        };
        Ok(self)
    }
}

impl CompilerClient for NativeCompilerService {
    type ExecuteFuture<'a> =
        Pin<Box<dyn Future<Output = Result<CompilerResponse, HostError>> + Send + 'a>>;
    fn execute<'a>(
        &'a self,
        request: CompilerRequest,
        operation: &'a OperationContext,
    ) -> Self::ExecuteFuture<'a> {
        Box::pin(self.dispatch(request, operation))
    }
}
