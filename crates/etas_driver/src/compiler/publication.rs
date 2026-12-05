use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak},
};

use etas_code::{
    CodeFingerprint, DefinitionKey, RevisionInfo,
    artifact::{CheckedCodeLease, CheckedCodeRef, ExecutionCodeLease, ExecutionCodeRef},
    definition::DefinitionRef,
};
use etas_core::memory::MemoryFootprint;
use etas_frontend::code::service::{CandidatePublisher, CheckedCandidate};
use etas_host::{HostError, HostErrorCode};

use super::{NativeCompilerConfig, NativeCompilerService};

#[derive(etas_core::RetainedSize)]
struct NativeCandidate {
    candidate: CheckedCandidate,
    definition: DefinitionRef,
    execution: Arc<NativeExecution>,
}

impl std::fmt::Debug for NativeCandidate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeCheckedCode")
            .field("revision", self.candidate.revision())
            .finish()
    }
}

#[derive(Debug, etas_core::RetainedSize)]
struct NativeExecution {
    identity: DefinitionKey,
    revision: RevisionInfo,
    fingerprint: CodeFingerprint,
    charged_bytes: u64,
}
impl ExecutionCodeLease for NativeExecution {
    fn identity(&self) -> &DefinitionKey {
        &self.identity
    }
    fn revision(&self) -> &RevisionInfo {
        &self.revision
    }
    fn snapshot_fingerprint(&self) -> CodeFingerprint {
        self.fingerprint
    }
}
struct CandidateEntry {
    candidate: Weak<NativeCandidate>,
    execution: Weak<NativeExecution>,
}
impl CheckedCodeLease for NativeCandidate {
    fn execution_lease(&self) -> ExecutionCodeRef {
        ExecutionCodeRef::from_backend(self.execution.clone())
    }

    fn identity(&self) -> &DefinitionKey {
        self.candidate.identity()
    }
    fn revision(&self) -> &RevisionInfo {
        self.candidate.revision()
    }
    fn snapshot_fingerprint(&self) -> CodeFingerprint {
        self.candidate.snapshot_fingerprint()
    }
}

#[derive(Default)]
pub(super) struct NativeCandidateStore {
    objects: Mutex<HashMap<CodeFingerprint, Vec<CandidateEntry>>>,
}

impl NativeCandidateStore {
    pub(super) fn retain(
        &self,
        candidate: CheckedCandidate,
        definition: DefinitionRef,
        config: NativeCompilerConfig,
        installed_std: Option<&Arc<etas_frontend::StandardLibrary>>,
    ) -> Result<CheckedCodeRef, HostError> {
        let mut objects = self.objects.lock().map_err(lock_error)?;
        objects.retain(|_, bucket| {
            bucket.retain(|item| item.execution.strong_count() != 0);
            !bucket.is_empty()
        });
        let fingerprint = candidate.snapshot_fingerprint();
        let mut live: Vec<_> = objects
            .values()
            .flatten()
            .filter_map(|entry| entry.candidate.upgrade())
            .collect();
        // Do not merge leases across accepted bodies merely because a digest
        // matches. The actual native candidate remains the authority.
        let count: usize = objects.values().map(Vec::len).sum();
        if count >= config.max_retained_candidates {
            return Err(limit_error("retained_candidates"));
        }
        let charged_bytes = exclusive_bytes(
            MemoryFootprint::of(&(&candidate, &definition)),
            installed_std,
        );
        let execution = Arc::new(NativeExecution {
            identity: candidate.identity().clone(),
            revision: candidate.revision().clone(),
            fingerprint,
            charged_bytes,
        });
        let candidate = Arc::new(NativeCandidate {
            candidate,
            definition,
            execution,
        });
        live.push(candidate.clone());
        let retained = MemoryFootprint::of(&live);
        let detached_bytes = objects
            .values()
            .flatten()
            .filter(|entry| entry.candidate.strong_count() == 0)
            .filter_map(|entry| entry.execution.upgrade())
            .map(|execution| execution.charged_bytes)
            .sum::<u64>();
        let retained_bytes =
            exclusive_bytes(retained, installed_std).saturating_add(detached_bytes);
        if retained_bytes > config.max_retained_candidate_bytes {
            return Err(limit_error("retained_candidate_bytes"));
        }
        objects
            .entry(fingerprint)
            .or_default()
            .push(CandidateEntry {
                candidate: Arc::downgrade(&candidate),
                execution: Arc::downgrade(&candidate.execution),
            });
        Ok(CheckedCodeRef::from_backend(candidate))
    }

    fn resolve(&self, reference: &CheckedCodeRef) -> Result<Arc<NativeCandidate>, HostError> {
        self.objects
            .lock()
            .map_err(lock_error)?
            .get(&reference.snapshot_fingerprint())
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.candidate.upgrade())
            .find(|candidate| reference.is_backed_by(candidate))
            .ok_or_else(|| {
                HostError::new(
                    HostErrorCode::InvalidRequest,
                    "checked code reference is not owned by this compiler service",
                )
            })
    }
}

#[derive(Debug)]
pub enum CandidatePublicationError<E> {
    Reference(HostError),
    Backend(E),
}

impl NativeCompilerService {
    pub fn reflect_compiled(
        &self,
        reference: &CheckedCodeRef,
    ) -> Result<
        DefinitionRef,
        CandidatePublicationError<etas_frontend::code::definition::NativeDefinitionError>,
    > {
        let candidate = self
            .candidates
            .resolve(reference)
            .map_err(CandidatePublicationError::Reference)?;
        self.definitions_for(&candidate.definition)
            .map_err(CandidatePublicationError::Reference)?
            .reflect_checked(
                &candidate.definition,
                &candidate.candidate,
                self.config.descriptors,
            )
            .map_err(CandidatePublicationError::Backend)
    }
    /// Called on the engine's owning executor, never inside the compiler worker.
    /// Preparing an implementation does not execute it or grant it authority.
    pub fn publish<P: CandidatePublisher>(
        &self,
        reference: &CheckedCodeRef,
        publisher: &mut P,
    ) -> Result<P::Artifact, CandidatePublicationError<P::Error>> {
        let candidate = self
            .candidates
            .resolve(reference)
            .map_err(CandidatePublicationError::Reference)?;
        publisher
            .publish(candidate.candidate.clone())
            .map_err(CandidatePublicationError::Backend)
    }
}

impl etas_frontend::code::service::CheckedCandidateResolver for NativeCompilerService {
    fn register_definition_context(
        &self,
        definitions: Arc<etas_frontend::code::definition::NativeDefinitionStore>,
        reference: &DefinitionRef,
    ) -> Result<(), etas_frontend::code::service::CandidateResolutionError> {
        use etas_frontend::code::service::CandidateResolutionError;
        definitions
            .resolve(reference)
            .map_err(|_| CandidateResolutionError::UnownedReference)?;
        let mut contexts = self.contexts.lock().map_err(|_| {
            CandidateResolutionError::Unavailable(
                "native compiler context index is poisoned".into(),
            )
        })?;
        contexts.retain(|_, contexts| {
            contexts.retain(|context| context.strong_count() != 0);
            !contexts.is_empty()
        });
        let contexts = contexts.entry(reference.revision().key()).or_default();
        if !contexts
            .iter()
            .any(|context| context.as_ptr() == Arc::as_ptr(&definitions))
        {
            contexts.push(Arc::downgrade(&definitions));
        }
        Ok(())
    }

    fn resolve_checked_candidate(
        &self,
        reference: &CheckedCodeRef,
    ) -> Result<CheckedCandidate, etas_frontend::code::service::CandidateResolutionError> {
        use etas_frontend::code::service::CandidateResolutionError;
        self.candidates
            .resolve(reference)
            .map(|candidate| candidate.candidate.clone())
            .map_err(|error| {
                if error.code == HostErrorCode::InvalidRequest {
                    CandidateResolutionError::UnownedReference
                } else {
                    CandidateResolutionError::Unavailable(error.message)
                }
            })
    }
}

fn lock_error<T>(_: std::sync::PoisonError<T>) -> HostError {
    HostError::new(
        HostErrorCode::ProviderUnavailable,
        "native checked code store is poisoned",
    )
}
fn limit_error(resource: &'static str) -> HostError {
    HostError::new(
        HostErrorCode::BudgetExceeded,
        "compiler retained output limit exceeded",
    )
    .with_detail("resource", resource)
}

fn exclusive_bytes(
    retained: MemoryFootprint,
    installed_std: Option<&Arc<etas_frontend::StandardLibrary>>,
) -> u64 {
    let Some(library) = installed_std else {
        return retained.estimated_bytes();
    };
    let shared = MemoryFootprint::of(library);
    retained
        .allocations
        .iter()
        .fold(0_u64, |total, allocation| {
            let shared_bytes = shared
                .allocations
                .binary_search_by_key(&allocation.id, |item| item.id)
                .ok()
                .map_or(0, |index| shared.allocations[index].estimated_bytes);
            total.saturating_add(allocation.estimated_bytes.saturating_sub(shared_bytes))
        })
}
