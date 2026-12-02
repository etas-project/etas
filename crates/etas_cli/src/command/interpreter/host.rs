use std::future::Future;

use etas_effects::{RequirementFact, TraceSpecClauseFact};
use etas_frontend::CheckedProject;
use etas_host::console::{ConsoleRequest, ConsoleResponse, LocalStdioClient};
use etas_host::{
    ApprovalDecision, ApprovalRequest, ApprovalResponse, BrowserProtocolRequest,
    BrowserProtocolResponse, Budget, CommandProcessRequest, CommandProcessResponse, CommandRequest,
    CommandResponse, CostBudget, FilesystemRequest, FilesystemResponse, HostError, HostErrorCode,
    HostRequestId, HostValue, InMemoryMemoryClient, InMemorySessionClient, LocalCommandClient,
    LocalFilesystemClient, LocalStreamClient, LocalTcpClient, LocalTlsClient, MemoryRequest,
    MemoryResponse, ModelRequest, ModelResponse, PolicyClient, PolicyDecision,
    PolicyEvaluationRequest, PolicyResponse, SecretOperation, SecretPayload, SecretRef,
    SecretRequest, SecretResponse, SecretValue, SessionRequest, SessionResponse,
    SqliteMemoryClient, SqliteSessionClient, StreamRequest, StreamResponse, TRACE_SPEC_RUNTIME_REF,
    TcpConnectRequest, TcpConnectResponse, TimeBudget, TlsConnectRequest, TlsConnectResponse,
    TokenBudget, ToolRequest, ToolResponse, TraceSpecRuntimeClient,
    UnsafeAllowAllLocalPolicyClient,
};
use etas_interpreter::{
    api::{EntryPoint, RunOptions, entry_args_from_strings},
    host::{HostFuture, HostServiceAvailability, HostServices},
};
use etas_utils::{ProfileHandle, ProfileSpanStatus};

use crate::error::CliError;

use super::{
    host_config::{
        ApprovalMode, CliHostConfig, CliModelAdapter, CliModelConfig, FilesystemMode, MemoryMode,
        PolicyMode, SecretMode, SessionMode,
    },
    host_tool::{CliToolRouter, unknown_tool_error},
};

#[derive(Clone)]
pub(super) struct CliHost {
    availability: HostServiceAvailability,
    terminal_probe: etas_host::console::terminal::ProbePolicy,
    clipboard: Option<etas_host::LocalClipboardClient>,
    model: Option<CliModelConfig>,
    tool: CliToolRouter,
    memory: Option<CliMemoryClient>,
    session: Option<CliSessionClient>,
    filesystem: Option<LocalFilesystemClient>,
    tcp: Option<LocalTcpClient>,
    stream: Option<LocalStreamClient>,
    tls: Option<LocalTlsClient>,
    secret: Option<EnvSecretClient>,
    command: Option<LocalCommandClient>,
    approval: ApprovalMode,
    policy: PolicyMode,
    policy_local: Option<etas_host::LocalStaticPolicyClient>,
    policy_http: Option<etas_host::HttpPolicyClient>,
    active_trace_specs: Vec<String>,
    trace_spec_facts: Vec<HostValue>,
    unavailable: UnavailableHostServices,
    profile: ProfileHandle,
}

#[derive(Clone, Copy, Default)]
struct UnavailableHostServices;

#[derive(Clone, Debug)]
enum CliMemoryClient {
    InMemory(InMemoryMemoryClient),
    Sqlite(SqliteMemoryClient),
}

#[derive(Clone, Debug)]
enum CliSessionClient {
    InMemory(InMemorySessionClient),
    Sqlite(SqliteSessionClient),
}

impl CliHost {
    pub(super) fn dry_run(profile: ProfileHandle) -> Self {
        Self {
            availability: HostServiceAvailability::default(),
            terminal_probe: Default::default(),
            clipboard: None,
            model: None,
            tool: CliToolRouter::default(),
            memory: None,
            session: None,
            filesystem: None,
            tcp: None,
            stream: None,
            tls: None,
            secret: None,
            command: None,
            approval: ApprovalMode::Deny,
            policy: PolicyMode::DenyUnknown,
            policy_local: None,
            policy_http: None,
            active_trace_specs: Vec::new(),
            trace_spec_facts: Vec::new(),
            unavailable: UnavailableHostServices,
            profile,
        }
    }

    fn console(
        config: CliHostConfig,
        active_trace_specs: Vec<String>,
        trace_spec_facts: Vec<HostValue>,
        profile: ProfileHandle,
    ) -> Result<Self, CliError> {
        let tool =
            CliToolRouter::from_bindings(&config.tool_bindings, config.tool_private_resolution)?;
        let memory = memory_client(&config.memory_mode)?;
        let session = session_client(&config.session_mode)?;
        let network_enabled = !config.program_network_allowlist.is_empty();
        let filesystem_enabled =
            config.filesystem_mode != FilesystemMode::None || !config.filesystem_regions.is_empty();
        let byte_streams =
            (network_enabled || filesystem_enabled).then(etas_host::ByteStreamStore::new);
        let mut workspace_regions = etas_host::WorkspaceRegionRegistry::default();
        for (identity, region) in &config.filesystem_regions {
            workspace_regions
                .insert(identity.clone(), region.root.clone())
                .map_err(|error| CliError::InvalidUsage(error.message))?;
        }
        let filesystem = if filesystem_enabled {
            Some(
                LocalFilesystemClient::new(workspace_regions.clone())
                    .with_streams(byte_streams.clone().unwrap()),
            )
        } else {
            None
        };
        Ok(Self {
            terminal_probe: config.terminal_probe,
            clipboard: Some(etas_host::LocalClipboardClient::default()),
            availability: HostServiceAvailability {
                model: config.model.is_some(),
                console: true,
                time: !config.clock_actions.is_empty(),
                tool: !tool.is_empty(),
                memory: config.memory_mode != MemoryMode::None,
                session: config.session_mode != SessionMode::None,
                filesystem: filesystem.is_some(),
                command: !config.command_allowed_programs.is_empty(),
                network: !config.program_network_allowlist.is_empty(),
                tcp: !config.program_network_allowlist.is_empty(),
                stream: byte_streams.is_some(),
                tls: !config.program_network_allowlist.is_empty(),
                browser: false,
                secret_access: config.secret_mode != SecretMode::None,
                approval: config.approval_mode != ApprovalMode::Deny,
                policy: config.policy_mode != PolicyMode::DenyUnknown
                    || config.policy_local.is_some()
                    || config.policy_http.is_some()
                    || !trace_spec_facts.is_empty(),
                ..HostServiceAvailability::default()
            },
            model: config.model,
            tool,
            memory,
            session,
            filesystem,
            tcp: network_enabled.then(|| LocalTcpClient::new(byte_streams.clone().unwrap())),
            stream: byte_streams.clone().map(LocalStreamClient::new),
            tls: network_enabled.then(|| LocalTlsClient::new(byte_streams.unwrap())),
            secret: (config.secret_mode == SecretMode::Env).then_some(EnvSecretClient),
            command: (!config.command_allowed_programs.is_empty())
                .then(|| LocalCommandClient::with_regions(workspace_regions)),
            approval: config.approval_mode,
            policy: config.policy_mode,
            policy_local: config.policy_local,
            policy_http: config.policy_http.map(|policy| policy.client),
            active_trace_specs,
            trace_spec_facts,
            unavailable: UnavailableHostServices,
            profile,
        })
    }

    fn profiled<'a, T, F>(
        &'a self,
        name: &'static str,
        future: F,
    ) -> HostFuture<'a, Result<T, HostError>>
    where
        T: Send + 'a,
        F: Future<Output = Result<T, HostError>> + Send + 'a,
    {
        let profile = self.profile.clone();
        Box::pin(async move {
            let mut span = profile
                .span(name, "host")
                .unfinished_status(ProfileSpanStatus::Abandoned);
            let result = future.await;
            span.finish(match &result {
                Ok(_) => ProfileSpanStatus::Ok,
                Err(error) if error.code == HostErrorCode::Cancelled => {
                    ProfileSpanStatus::Cancelled
                }
                Err(_) => ProfileSpanStatus::Error,
            });
            result
        })
    }
}

fn memory_client(mode: &MemoryMode) -> Result<Option<CliMemoryClient>, CliError> {
    match mode {
        MemoryMode::None => Ok(None),
        MemoryMode::Memory => Ok(Some(CliMemoryClient::InMemory(InMemoryMemoryClient::new()))),
        MemoryMode::Sqlite { path } => SqliteMemoryClient::open(path)
            .map(CliMemoryClient::Sqlite)
            .map(Some)
            .map_err(|error| {
                CliError::InvalidUsage(format!(
                    "failed to open SQLite memory backend `{}`: {}",
                    path.display(),
                    error.message
                ))
            }),
    }
}

fn session_client(mode: &SessionMode) -> Result<Option<CliSessionClient>, CliError> {
    match mode {
        SessionMode::None => Ok(None),
        SessionMode::Memory => Ok(Some(CliSessionClient::InMemory(
            InMemorySessionClient::new(),
        ))),
        SessionMode::Sqlite { path } => SqliteSessionClient::open(path)
            .map(CliSessionClient::Sqlite)
            .map(Some)
            .map_err(|error| {
                CliError::InvalidUsage(format!(
                    "failed to open SQLite session backend `{}`: {}",
                    path.display(),
                    error.message
                ))
            }),
    }
}

#[derive(Clone, Debug, Default)]
struct EnvSecretClient;

impl EnvSecretClient {
    async fn execute_scoped(
        &self,
        request: SecretRequest,
        operation: &etas_host::execution::OperationContext,
    ) -> Result<SecretResponse, HostError> {
        operation.signal().check()?;
        request.validate()?;
        let result = match &request.operation {
            SecretOperation::Read { key } => match std::env::var(key) {
                Ok(_) => Ok(SecretPayload::Value(SecretValue::new(
                    SecretRef::new(key.clone()),
                    format!("{key}=<redacted>"),
                ))),
                Err(error) => Err(HostError::new(
                    HostErrorCode::ProviderUnavailable,
                    "secret environment variable is not available",
                )
                .with_detail("key", key.clone())
                .with_detail("error", error.to_string())),
            },
            SecretOperation::HmacSha256 { key, body } => match std::env::var(key.id()) {
                Ok(secret) => Ok(SecretPayload::Bytes(
                    hmac_sha256(secret.as_bytes(), body).to_vec(),
                )),
                Err(error) => Err(HostError::new(
                    HostErrorCode::ProviderUnavailable,
                    "secret environment variable is not available",
                )
                .with_detail("key", key.id().to_owned())
                .with_detail("error", error.to_string())),
            },
        };
        Ok(SecretResponse {
            id: request.id,
            result,
        })
    }
}

fn hmac_sha256(key: &[u8], body: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut key_block = [0u8; BLOCK];
    if key.len() > BLOCK {
        key_block[..32].copy_from_slice(&sha256(key));
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut inner = [0x36u8; BLOCK];
    let mut outer = [0x5cu8; BLOCK];
    for index in 0..BLOCK {
        inner[index] ^= key_block[index];
        outer[index] ^= key_block[index];
    }
    let mut inner_data = Vec::with_capacity(BLOCK + body.len());
    inner_data.extend_from_slice(&inner);
    inner_data.extend_from_slice(body);
    let inner_hash = sha256(&inner_data);
    let mut outer_data = Vec::with_capacity(BLOCK + inner_hash.len());
    outer_data.extend_from_slice(&outer);
    outer_data.extend_from_slice(&inner_hash);
    sha256(&outer_data)
}

fn sha256(input: &[u8]) -> [u8; 32] {
    const H0: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let mut data = input.to_vec();
    let bit_len = (data.len() as u64) * 8;
    data.push(0x80);
    while data.len() % 64 != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bit_len.to_be_bytes());

    let mut h = H0;
    for chunk in data.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (index, bytes) in chunk.chunks_exact(4).enumerate().take(16) {
            w[index] = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        }
        for index in 16..64 {
            let s0 = w[index - 15].rotate_right(7)
                ^ w[index - 15].rotate_right(18)
                ^ (w[index - 15] >> 3);
            let s1 = w[index - 2].rotate_right(17)
                ^ w[index - 2].rotate_right(19)
                ^ (w[index - 2] >> 10);
            w[index] = w[index - 16]
                .wrapping_add(s0)
                .wrapping_add(w[index - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for index in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[index])
                .wrapping_add(w[index]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (index, word) in h.iter().enumerate() {
        out[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{EnvSecretClient, hmac_sha256};

    #[tokio::test]
    async fn env_secret_adapter_rejects_unauthorized_access_before_provider_lookup() {
        for operation in [
            etas_host::SecretOperation::Read { key: "PATH".into() },
            etas_host::SecretOperation::HmacSha256 {
                key: etas_host::SecretRef::new("PATH"),
                body: vec![],
            },
        ] {
            let request = etas_host::SecretRequest {
                id: etas_host::HostRequestId(1),
                operation,
                authority: etas_host::AuthorityContext::deny_all(),
                trace: etas_host::TraceContext::root(etas_host::TraceId(1)),
                budget: Default::default(),
            };
            let scope = etas_host::execution::ExecutionScope::new();
            let registration = scope
                .register(None, Some(request.id), request.trace.clone())
                .unwrap();
            registration.begin_dispatch().unwrap();
            let error = EnvSecretClient
                .execute_scoped(request, registration.context())
                .await
                .unwrap_err();
            assert_eq!(error.code, etas_host::HostErrorCode::AuthorityDenied);
            registration
                .complete(etas_host::execution::ExternalOutcome::Confirmed, vec![])
                .unwrap();
            scope.finish_body(true).unwrap();
            scope.join().await.unwrap();
        }
    }

    #[test]
    fn hmac_sha256_matches_rfc4231_test_vector() {
        let digest = hmac_sha256(&[0x0b; 20], b"Hi There");
        assert_eq!(
            hex(&digest),
            "b0344c61d8db38535ca8afceaf0bf12b\
             881dc200c9833da726e9376c2e32cff7"
                .replace(' ', "")
        );
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

impl HostServices for CliHost {
    fn compiler<'a>(
        &'a self,
        _operation: etas_host::execution::OperationContext,
        request: etas_host::compiler::CompilerRequest,
    ) -> HostFuture<'a, Result<etas_host::compiler::CompilerResponse, HostError>> {
        self.profiled("host.compiler", async move {
            Err(unavailable(
                request.id,
                "compiler service requires a prepared frozen definition environment",
            ))
        })
    }
    fn availability(&self) -> HostServiceAvailability {
        self.availability
    }

    fn model<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: ModelRequest,
    ) -> HostFuture<'a, Result<ModelResponse, HostError>> {
        self.profiled("host.model", async move {
            let Some(config) = &self.model else {
                return self.unavailable.model(request).await;
            };
            if request.model != config.model
                && !config
                    .allowed_models
                    .as_ref()
                    .is_some_and(|ids| ids.contains(&request.model.0))
            {
                return Err(HostError::new(
                    HostErrorCode::AuthorityDenied,
                    format!(
                        "model '{}' is not authorized by the active model profile",
                        request.model.0
                    ),
                ));
            }
            if config.allowed_models.is_some()
                && request
                    .provider
                    .as_ref()
                    .is_some_and(|p| p != &config.provider)
            {
                return Err(HostError::new(
                    HostErrorCode::AuthorityDenied,
                    "model provider differs from the authorized profile provider",
                ));
            }
            match &config.adapter {
                CliModelAdapter::OpenAi(adapter) => {
                    adapter.complete_scoped(request, &operation).await
                }
                CliModelAdapter::Anthropic(adapter) => {
                    adapter.complete_scoped(request, &operation).await
                }
            }
        })
    }

    fn tool<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: ToolRequest,
    ) -> HostFuture<'a, Result<ToolResponse, HostError>> {
        let future = match self.tool.invoke(operation.clone(), request.clone()) {
            Some(future) => future,
            None => Box::pin(async move { Err(unknown_tool_error(&request)) }),
        };
        self.profiled("host.tool", future)
    }

    fn memory<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: MemoryRequest,
    ) -> HostFuture<'a, Result<MemoryResponse, HostError>> {
        let future: HostFuture<'a, Result<MemoryResponse, HostError>> = match &self.memory {
            Some(CliMemoryClient::InMemory(adapter)) => {
                Box::pin(async move { adapter.execute_scoped(request, &operation).await })
            }
            Some(CliMemoryClient::Sqlite(adapter)) => {
                Box::pin(async move { adapter.execute_scoped(request, &operation).await })
            }
            None => self.unavailable.memory(request),
        };
        self.profiled("host.memory", future)
    }

    fn memory_write<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: etas_host::memory::MemoryWriteRequest,
    ) -> HostFuture<'a, Result<etas_host::memory::MemoryWriteResponse, HostError>> {
        let future: HostFuture<'a, Result<etas_host::memory::MemoryWriteResponse, HostError>> =
            match &self.memory {
                Some(CliMemoryClient::InMemory(adapter)) => {
                    Box::pin(async move { adapter.write_scoped(request, &operation).await })
                }
                Some(CliMemoryClient::Sqlite(adapter)) => {
                    Box::pin(async move { adapter.write_scoped(request, &operation).await })
                }
                None => Box::pin(async move {
                    Err(unavailable(
                        request.id,
                        "memory host adapter is not configured",
                    ))
                }),
            };
        self.profiled("host.memory.write", future)
    }

    fn session<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: SessionRequest,
    ) -> HostFuture<'a, Result<SessionResponse, HostError>> {
        let future: HostFuture<'a, Result<SessionResponse, HostError>> = match &self.session {
            Some(CliSessionClient::InMemory(adapter)) => {
                Box::pin(async move { adapter.execute_scoped(request, &operation).await })
            }
            Some(CliSessionClient::Sqlite(adapter)) => {
                Box::pin(async move { adapter.execute_scoped(request, &operation).await })
            }
            None => self.unavailable.session(request),
        };
        self.profiled("host.session", future)
    }

    fn session_write<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: etas_host::session::SessionWriteRequest,
    ) -> HostFuture<'a, Result<etas_host::session::SessionWriteResponse, HostError>> {
        let future: HostFuture<'a, Result<etas_host::session::SessionWriteResponse, HostError>> =
            match &self.session {
                Some(CliSessionClient::InMemory(adapter)) => {
                    Box::pin(async move { adapter.write_scoped(request, &operation).await })
                }
                Some(CliSessionClient::Sqlite(adapter)) => {
                    Box::pin(async move { adapter.write_scoped(request, &operation).await })
                }
                None => Box::pin(async move {
                    Err(unavailable(
                        request.id,
                        "session host adapter is not configured",
                    ))
                }),
            };
        self.profiled("host.session.write", future)
    }

    fn filesystem<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: FilesystemRequest,
    ) -> HostFuture<'a, Result<FilesystemResponse, HostError>> {
        let future = match &self.filesystem {
            Some(adapter) => {
                Box::pin(async move { adapter.execute_scoped(request, &operation).await })
            }
            None => self.unavailable.filesystem(request),
        };
        self.profiled("host.filesystem", future)
    }

    fn command_review_directory(
        &self,
        request: &CommandRequest,
    ) -> Result<std::path::PathBuf, HostError> {
        self.command
            .as_ref()
            .ok_or_else(|| {
                HostError::new(
                    HostErrorCode::AuthorityDenied,
                    "command Host is unavailable",
                )
            })?
            .review_directory(request)
    }
    fn command<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: CommandRequest,
    ) -> HostFuture<'a, Result<CommandResponse, HostError>> {
        let future = match &self.command {
            Some(adapter) => {
                Box::pin(async move { adapter.execute_scoped(request, &operation).await })
            }
            None => self.unavailable.command(request),
        };
        self.profiled("host.command", future)
    }

    fn command_process<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: CommandProcessRequest,
    ) -> HostFuture<'a, Result<CommandProcessResponse, HostError>> {
        let future = match &self.command {
            Some(adapter) => {
                Box::pin(async move { adapter.execute_process_scoped(request, &operation).await })
            }
            None => self.unavailable.command_process(request),
        };
        self.profiled("host.command.process", future)
    }

    fn tcp<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: TcpConnectRequest,
    ) -> HostFuture<'a, Result<TcpConnectResponse, HostError>> {
        let future = match &self.tcp {
            Some(adapter) => {
                Box::pin(async move { adapter.execute_scoped(request, &operation).await })
            }
            None => self.unavailable.tcp(request),
        };
        self.profiled("host.tcp", future)
    }

    fn stream<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: StreamRequest,
    ) -> HostFuture<'a, Result<StreamResponse, HostError>> {
        let future = match &self.stream {
            Some(adapter) => {
                Box::pin(async move { adapter.execute_scoped(request, &operation).await })
            }
            None => self.unavailable.stream(request),
        };
        self.profiled("host.stream", future)
    }

    fn tls<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: TlsConnectRequest,
    ) -> HostFuture<'a, Result<TlsConnectResponse, HostError>> {
        let future = match &self.tls {
            Some(adapter) => {
                Box::pin(async move { adapter.execute_scoped(request, &operation).await })
            }
            None => self.unavailable.tls(request),
        };
        self.profiled("host.tls", future)
    }

    fn secret<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: SecretRequest,
    ) -> HostFuture<'a, Result<SecretResponse, HostError>> {
        let future = match &self.secret {
            Some(adapter) => {
                Box::pin(async move { adapter.execute_scoped(request, &operation).await })
            }
            None => self.unavailable.secret(request),
        };
        self.profiled("host.secret", future)
    }

    fn browser<'a>(
        &'a self,
        _operation: etas_host::execution::OperationContext,
        request: BrowserProtocolRequest,
    ) -> HostFuture<'a, Result<BrowserProtocolResponse, HostError>> {
        let future = self.unavailable.browser(request);
        self.profiled("host.browser", future)
    }

    fn approval<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: ApprovalRequest,
    ) -> HostFuture<'a, Result<ApprovalResponse, HostError>> {
        let future = async move { approval_decision(self.approval, request, &operation).await };
        self.profiled("host.approval", future)
    }

    fn policy<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: PolicyEvaluationRequest,
    ) -> HostFuture<'a, Result<PolicyResponse, HostError>> {
        let mut request = request;
        if request.authority.policy.active_trace_specs.is_empty() {
            request.authority.policy.active_trace_specs = self.active_trace_specs.clone();
        }
        if request.authority.policy.trace_spec_facts.is_empty() {
            request.authority.policy.trace_spec_facts = self.trace_spec_facts.clone();
        }
        let future = async move {
            if let Some(adapter) = &self.policy_http {
                return adapter.evaluate_scoped(request, &operation).await;
            }
            if let Some(adapter) = &self.policy_local {
                return adapter.evaluate(request).await;
            }
            match self.policy {
                PolicyMode::DenyUnknown => {
                    let adapter = etas_host::DenyUnknownPolicyClient;
                    adapter.evaluate(request).await
                }
                PolicyMode::UnsafeTraceSpecRuntime => {
                    if is_trace_spec_runtime_ref(&request.policy_ref) {
                        let adapter = TraceSpecRuntimeClient;
                        adapter.evaluate(request).await
                    } else {
                        Err(HostError::new(
                            HostErrorCode::ProviderUnavailable,
                            "unsafe trace spec runtime only evaluates trace spec runtime references",
                        )
                        .with_detail("policy_ref", format!("{:?}", request.policy_ref)))
                    }
                }
                PolicyMode::UnsafeAllowLocalStatic => {
                    let adapter = UnsafeAllowAllLocalPolicyClient;
                    adapter.evaluate(request).await
                }
                PolicyMode::UnsafeRequireApprovalLocalStatic => {
                    let approval_id = HostRequestId(request.id.0.saturating_add(10_000_000));
                    Ok(PolicyResponse {
                        id: request.id,
                        decision: PolicyDecision::RequireApproval {
                            request: ApprovalRequest {
                                id: approval_id,
                                reason: format!(
                                    "CLI local policy requires approval for {} boundary",
                                    request.subject.kind
                                ),
                                requested_grants: Vec::new(),
                                trace: request.trace,
                            },
                        },
                    })
                }
                PolicyMode::LocalStatic => Err(HostError::new(
                    HostErrorCode::ProviderUnavailable,
                    "local static policy mode requires configured local policy rules",
                )),
                PolicyMode::Http => Err(HostError::new(
                    HostErrorCode::ProviderUnavailable,
                    "HTTP policy mode requires a configured HTTP policy client",
                )),
            }
        };
        self.profiled("host.policy", future)
    }

    fn console<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: ConsoleRequest,
    ) -> HostFuture<'a, Result<ConsoleResponse, HostError>> {
        let future = async move {
            let adapter = LocalStdioClient::new().with_terminal_probe(self.terminal_probe);
            adapter.execute_scoped(request, &operation).await
        };
        self.profiled("host.console", future)
    }

    fn clipboard<'a>(
        &'a self,
        operation: etas_host::execution::OperationContext,
        request: etas_host::ClipboardRequest,
    ) -> HostFuture<'a, Result<etas_host::ClipboardResponse, HostError>> {
        let future = async move {
            use etas_host::ClipboardClient;
            match &self.clipboard {
                Some(client) => client.write_text(request, &operation).await,
                None => Ok(etas_host::ClipboardResponse {
                    id: request.id,
                    result: Err(etas_host::ClipboardError::Unavailable),
                }),
            }
        };
        self.profiled("host.clipboard", future)
    }
}

fn is_trace_spec_runtime_ref(value: &HostValue) -> bool {
    matches!(value, HostValue::String(value) if value == TRACE_SPEC_RUNTIME_REF)
}

fn policy_label_terms(label: &str) -> Vec<String> {
    let trimmed = label.trim();
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .unwrap_or(trimmed);
    inner
        .split(',')
        .map(str::trim)
        .filter(|term| !term.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

async fn approval_decision(
    mode: ApprovalMode,
    request: ApprovalRequest,
    operation: &etas_host::execution::OperationContext,
) -> Result<ApprovalResponse, HostError> {
    operation.signal().check()?;
    let id = request.id;
    let decision = match mode {
        ApprovalMode::Deny => Ok(ApprovalDecision::Denied {
            reason: "CLI approval mode denies host approval requests".to_owned(),
        }),
        ApprovalMode::Auto => Ok(ApprovalDecision::Approved {
            grant: etas_host::ApprovalGrant {
                id: request.id,
                grants: request.requested_grants,
            },
        }),
        ApprovalMode::Prompt => {
            if !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
                Ok(ApprovalDecision::Denied {
                    reason: "CLI approval prompt requires an interactive TTY".to_owned(),
                })
            } else {
                let reason = request.reason;
                operation
                    .run_blocking(etas_host::ExecutionBudget::default(), move |_| {
                        use std::io::Write;
                        writeln!(
                            std::io::stderr(),
                            "Etas approval requested: {reason}\nType `yes` to approve:"
                        )
                        .map_err(|error| {
                            HostError::new(
                                HostErrorCode::ProviderUnavailable,
                                format!("cannot write approval prompt: {error}"),
                            )
                        })?;
                        Ok(ApprovalPromptWritten)
                    })
                    .await?;
                let input = LocalStdioClient::new()
                    .read_prompt_line_scoped(operation)
                    .await?;
                if input.trim() == "yes" {
                    Ok(ApprovalDecision::Approved {
                        grant: etas_host::ApprovalGrant {
                            id: request.id,
                            grants: request.requested_grants,
                        },
                    })
                } else {
                    Ok(ApprovalDecision::Denied {
                        reason: "CLI approval prompt denied request".to_owned(),
                    })
                }
            }
        }
    }?;
    Ok(ApprovalResponse { id, decision })
}

struct ApprovalPromptWritten;
impl etas_host::execution::OperationResponse for ApprovalPromptWritten {
    fn external_outcome(&self) -> etas_host::execution::ExternalOutcome {
        etas_host::execution::ExternalOutcome::Confirmed
    }
}

impl UnavailableHostServices {
    fn model(&self, request: ModelRequest) -> HostFuture<'_, Result<ModelResponse, HostError>> {
        Box::pin(async move {
            Err(unavailable(
                request.id,
                "model host adapter is not configured",
            ))
        })
    }

    fn memory(&self, request: MemoryRequest) -> HostFuture<'_, Result<MemoryResponse, HostError>> {
        Box::pin(async move {
            Err(unavailable(
                request.id,
                "memory host adapter is not configured",
            ))
        })
    }

    fn session(
        &self,
        request: SessionRequest,
    ) -> HostFuture<'_, Result<SessionResponse, HostError>> {
        Box::pin(async move {
            Err(unavailable(
                request.id,
                "session host adapter is not configured",
            ))
        })
    }

    fn filesystem(
        &self,
        request: FilesystemRequest,
    ) -> HostFuture<'_, Result<FilesystemResponse, HostError>> {
        Box::pin(async move {
            Err(unavailable(
                request.id,
                "filesystem host adapter is not configured",
            ))
        })
    }

    fn command(
        &self,
        request: CommandRequest,
    ) -> HostFuture<'_, Result<CommandResponse, HostError>> {
        Box::pin(async move {
            Err(unavailable(
                request.id,
                "command host adapter is not configured",
            ))
        })
    }

    fn command_process(
        &self,
        request: CommandProcessRequest,
    ) -> HostFuture<'_, Result<CommandProcessResponse, HostError>> {
        Box::pin(async move {
            Err(unavailable(
                request.id,
                "command process host adapter is not configured",
            ))
        })
    }

    fn tcp(
        &self,
        request: TcpConnectRequest,
    ) -> HostFuture<'_, Result<TcpConnectResponse, HostError>> {
        Box::pin(async move {
            Err(unavailable(
                request.id,
                "TCP host adapter is not configured",
            ))
        })
    }

    fn stream(&self, request: StreamRequest) -> HostFuture<'_, Result<StreamResponse, HostError>> {
        Box::pin(async move {
            Err(unavailable(
                request.id,
                "stream host adapter is not configured",
            ))
        })
    }

    fn tls(
        &self,
        request: TlsConnectRequest,
    ) -> HostFuture<'_, Result<TlsConnectResponse, HostError>> {
        Box::pin(async move {
            Err(unavailable(
                request.id,
                "TLS host adapter is not configured",
            ))
        })
    }

    fn secret(&self, request: SecretRequest) -> HostFuture<'_, Result<SecretResponse, HostError>> {
        Box::pin(async move {
            Err(unavailable(
                request.id,
                "secret host adapter is not configured",
            ))
        })
    }

    fn browser(
        &self,
        request: BrowserProtocolRequest,
    ) -> HostFuture<'_, Result<BrowserProtocolResponse, HostError>> {
        Box::pin(async move {
            Err(unavailable(
                request.id,
                "browser protocol host adapter is not configured",
            ))
        })
    }
}

fn unavailable(id: etas_host::HostRequestId, message: &'static str) -> HostError {
    HostError::new(HostErrorCode::ProviderUnavailable, message)
        .with_detail("request_id", id.0.to_string())
}

pub(crate) struct RunRequest {
    pub journal: super::lifecycle::EventJournal,
    pub replay_key_provider: std::sync::Arc<dyn etas_host::replay::ReplayKeyProvider>,
    pub pty_recording: Option<std::path::PathBuf>,
    pub dry_run: bool,
    pub allow_effects: bool,
    pub budget_overrides: RunBudgetOverrides,
    pub program_args: Vec<String>,
    pub definitions: Option<std::sync::Arc<etas_frontend::code::definition::NativeDefinitionStore>>,
    pub compiler: Option<etas_driver::compiler::NativeCompilerService>,
}

pub(crate) fn run_checked(
    checked: &CheckedProject,
    request: RunRequest,
    config: CliHostConfig,
    profile: &ProfileHandle,
    lifecycle: Option<&super::lifecycle::CommandLifecycle>,
) -> Result<super::lifecycle::ControlledRun, CliError> {
    let RunRequest {
        journal,
        replay_key_provider,
        pty_recording,
        dry_run,
        allow_effects,
        budget_overrides,
        program_args,
        definitions,
        compiler,
    } = request;
    let effects_enabled = allow_effects || config.profile_name.is_some();
    let config = if dry_run || !effects_enabled {
        let mut hostless = CliHostConfig::none();
        hostless.execution_limits = config.execution_limits;
        hostless.cpu_threads = config.cpu_threads;
        hostless.shutdown_grace_ms = config.shutdown_grace_ms;
        hostless
    } else {
        config
    };
    let Some(item) = checked.entry else {
        return Err(CliError::InvalidUsage(
            "checked project does not contain a resolved interpreter entry".to_owned(),
        ));
    };
    let active_trace_specs = active_trace_specs_for_entry(checked, item);
    let trace_spec_facts = trace_spec_facts_for_entry(checked, item);
    if effects_enabled && !config.has_effect_adapters() {
        return Err(CliError::InvalidUsage(
            "`etas run` requires configured host adapters; use `--profile` or `--allow-effects` with legacy `ETAS_HOST_*` configuration"
                .to_owned(),
        ));
    }
    let host = if dry_run {
        CliHost::dry_run(profile.clone())
    } else {
        CliHost::console(
            config.clone(),
            active_trace_specs.clone(),
            trace_spec_facts.clone(),
            profile.clone(),
        )?
    };
    let host = super::compiler::compose_host(host, compiler, config.compiler.is_some())?;
    let entry = EntryPoint { item };
    let entry_args = entry_args_from_strings(checked, program_args);
    let mut options = config.run_options();
    options.pty_recording = pty_recording
        .map(|path| {
            etas_interpreter::api::PtyRecording::create(&path)
                .map_err(|source| CliError::Io { path, source })
        })
        .transpose()?;
    options.replay_key_provider = replay_key_provider;
    options.code_definitions = definitions.map(|definitions| {
        std::sync::Arc::new(etas_interpreter::api::code::PreparedCodeDefinitions::new(
            definitions,
        ))
    });
    options.event_observer = Some(std::sync::Arc::new(journal.clone()));
    options.profile = profile.clone();
    include_source_trace_policy(&mut options, &config, active_trace_specs, trace_spec_facts);
    apply_budget_overrides(&mut options, budget_overrides);
    super::lifecycle::run_controlled(
        config.shutdown_grace_ms,
        etas_interpreter::Interpreter.create_run(
            checked,
            entry,
            entry_args,
            host.as_ref(),
            options,
        ),
        lifecycle,
        &journal,
    )
}

pub(crate) struct ResumeRequest<'a> {
    pub journal: super::lifecycle::EventJournal,
    pub checkpoint: &'a etas_interpreter::api::codec::SourceCheckpoint,
    pub definitions: Option<std::sync::Arc<etas_frontend::code::definition::NativeDefinitionStore>>,
    pub compiler: Option<etas_driver::compiler::NativeCompilerService>,
    pub replay_key_provider: std::sync::Arc<dyn etas_host::replay::ReplayKeyProvider>,
}

pub(crate) fn resume_checked(
    checked: &CheckedProject,
    request: ResumeRequest<'_>,
    config: CliHostConfig,
    profile: &ProfileHandle,
    lifecycle: Option<&super::lifecycle::CommandLifecycle>,
) -> Result<super::lifecycle::ControlledRun, CliError> {
    let ResumeRequest {
        journal,
        checkpoint,
        definitions,
        compiler,
        replay_key_provider,
    } = request;
    let active_trace_specs = active_trace_specs_for_entry(checked, checkpoint.entry_item());
    let trace_spec_facts = trace_spec_facts_for_entry(checked, checkpoint.entry_item());
    let host = CliHost::console(
        config.clone(),
        active_trace_specs.clone(),
        trace_spec_facts.clone(),
        profile.clone(),
    )?;
    let host = super::compiler::compose_host(host, compiler, config.compiler.is_some())?;
    let mut options = config.run_options();
    options.replay_key_provider = replay_key_provider;
    options.code_definitions = definitions.map(|definitions| {
        std::sync::Arc::new(etas_interpreter::api::code::PreparedCodeDefinitions::new(
            definitions,
        ))
    });
    options.profile = profile.clone();
    options.event_observer = Some(std::sync::Arc::new(journal.clone()));
    include_source_trace_policy(&mut options, &config, active_trace_specs, trace_spec_facts);
    super::lifecycle::run_controlled(
        config.shutdown_grace_ms,
        etas_interpreter::Interpreter.create_source_resume(
            checked,
            checkpoint,
            host.as_ref(),
            options,
        ),
        lifecycle,
        &journal,
    )
}

fn include_source_trace_policy(
    options: &mut RunOptions,
    config: &CliHostConfig,
    active: Vec<String>,
    facts: Vec<HostValue>,
) {
    // Checked source contracts use static proof and residual monitors. Export
    // them as Host policy only when a trace policy adapter was configured.
    // An explicit boundary policy reference remains in config.run_options().
    if config.policy_mode != PolicyMode::DenyUnknown
        || config.policy_local.is_some()
        || config.policy_http.is_some()
    {
        options.host_context.authority.policy.active_trace_specs = active;
        options.host_context.authority.policy.trace_spec_facts = facts;
    }
}

fn active_trace_specs_for_entry(
    checked: &CheckedProject,
    item: etas_hir::HirItemId,
) -> Vec<String> {
    let mut policies = Vec::new();
    if let Some(requirements) = checked.effects.requirements.items.get(&item) {
        policies.extend(requirements.iter().filter_map(trace_spec_reference_name));
    }
    if let Some(trace_spec_facts) = checked.effects.trace_specs.items.get(&item) {
        policies.extend(
            trace_spec_facts
                .iter()
                .filter_map(trace_spec_clause_reference_name),
        );
    }
    if let Some(summary) = checked.effects.item_effects.get(&item) {
        policies.extend(
            summary
                .trace_spec_obligations
                .iter()
                .filter_map(trace_spec_reference_name),
        );
    }
    policies.sort();
    policies.dedup();
    policies
}

fn trace_spec_facts_for_entry(
    checked: &CheckedProject,
    item: etas_hir::HirItemId,
) -> Vec<HostValue> {
    let mut facts = Vec::new();
    if let Some(requirements) = checked.effects.requirements.items.get(&item) {
        facts.extend(
            requirements
                .iter()
                .filter_map(|requirement| match requirement {
                    RequirementFact::TraceSpec(policy) => Some(policy.clone()),
                    _ => None,
                }),
        );
    }
    if let Some(trace_spec_facts) = checked.effects.trace_specs.items.get(&item) {
        facts.extend(trace_spec_facts.iter().cloned());
    }
    if let Some(summary) = checked.effects.item_effects.get(&item) {
        facts.extend(
            summary
                .trace_spec_obligations
                .iter()
                .filter_map(|requirement| match requirement {
                    RequirementFact::TraceSpec(policy) => Some(policy.clone()),
                    _ => None,
                }),
        );
    }
    facts.sort();
    facts.dedup();
    facts
        .iter()
        .map(trace_spec_clause_fact_to_host_value)
        .collect::<Vec<_>>()
}

fn trace_spec_reference_name(fact: &RequirementFact) -> Option<String> {
    match fact {
        RequirementFact::TraceSpec(TraceSpecClauseFact::TraceSpecReference { name }) => {
            Some(name.clone())
        }
        _ => None,
    }
}

fn trace_spec_clause_reference_name(fact: &TraceSpecClauseFact) -> Option<String> {
    match fact {
        TraceSpecClauseFact::TraceSpecReference { name } => Some(name.clone()),
        _ => None,
    }
}

fn trace_spec_clause_fact_to_host_value(fact: &TraceSpecClauseFact) -> HostValue {
    let mut fields = vec![
        (
            "kind".to_owned(),
            HostValue::String(trace_spec_fact_kind(fact)),
        ),
        ("label".to_owned(), HostValue::String(fact.label())),
    ];
    match fact {
        TraceSpecClauseFact::PendingTypedTraceSpecModel => {}
        TraceSpecClauseFact::TraceSpecReference { name } => {
            fields.push(("name".to_owned(), HostValue::String(name.clone())));
        }
        TraceSpecClauseFact::Allow { label, .. } | TraceSpecClauseFact::Deny { label, .. } => {
            fields.push(("target_label".to_owned(), HostValue::String(label.clone())));
            fields.push((
                "target_patterns".to_owned(),
                policy_label_patterns_to_host_value(label),
            ));
        }
        TraceSpecClauseFact::RequireBefore {
            guard_label,
            target_label,
            ..
        } => {
            fields.push((
                "guard_label".to_owned(),
                HostValue::String(guard_label.clone()),
            ));
            fields.push((
                "guard_patterns".to_owned(),
                policy_label_patterns_to_host_value(guard_label),
            ));
            fields.push((
                "target_label".to_owned(),
                HostValue::String(target_label.clone()),
            ));
            fields.push((
                "target_patterns".to_owned(),
                policy_label_patterns_to_host_value(target_label),
            ));
        }
        TraceSpecClauseFact::RequireAfter {
            target_label,
            obligation_label,
            ..
        } => {
            fields.push((
                "target_label".to_owned(),
                HostValue::String(target_label.clone()),
            ));
            fields.push((
                "target_patterns".to_owned(),
                policy_label_patterns_to_host_value(target_label),
            ));
            fields.push((
                "obligation_label".to_owned(),
                HostValue::String(obligation_label.clone()),
            ));
            fields.push((
                "obligation_patterns".to_owned(),
                policy_label_patterns_to_host_value(obligation_label),
            ));
        }
        TraceSpecClauseFact::Limit { count } => {
            fields.push(("count".to_owned(), HostValue::UInt(*count as u128)));
        }
    }
    HostValue::Record(fields)
}

fn policy_label_patterns_to_host_value(label: &str) -> HostValue {
    HostValue::List(
        policy_label_terms(label)
            .into_iter()
            .filter_map(|term| {
                let (base, arg) = term
                    .split_once('[')
                    .map(|(base, rest)| {
                        (
                            base.trim().to_owned(),
                            rest.trim_end_matches(']').trim().to_owned(),
                        )
                    })
                    .unwrap_or((term.trim().to_owned(), String::new()));
                if base.is_empty() {
                    return None;
                }
                let mut fields = Vec::new();
                if let Some((effect, action)) = base.split_once('.') {
                    fields.push(("effect".to_owned(), HostValue::String(effect.to_owned())));
                    fields.push(("action".to_owned(), HostValue::String(action.to_owned())));
                } else {
                    fields.push(("effect".to_owned(), HostValue::String(base)));
                }
                if !arg.is_empty() {
                    fields.push((
                        "args".to_owned(),
                        HostValue::List(
                            arg.split(',')
                                .map(str::trim)
                                .filter(|arg| !arg.is_empty())
                                .map(|arg| HostValue::String(arg.to_owned()))
                                .collect(),
                        ),
                    ));
                }
                Some(HostValue::Record(fields))
            })
            .collect(),
    )
}

fn trace_spec_fact_kind(fact: &TraceSpecClauseFact) -> String {
    match fact {
        TraceSpecClauseFact::PendingTypedTraceSpecModel => "pending_typed_trace_spec_model",
        TraceSpecClauseFact::TraceSpecReference { .. } => "trace_spec_reference",
        TraceSpecClauseFact::Allow { .. } => "allow",
        TraceSpecClauseFact::Deny { .. } => "deny",
        TraceSpecClauseFact::RequireBefore { .. } => "require_before",
        TraceSpecClauseFact::RequireAfter { .. } => "require_after",
        TraceSpecClauseFact::Limit { .. } => "limit",
    }
    .to_owned()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunBudgetOverrides {
    pub tokens: Option<u64>,
    pub max_output_tokens: Option<u64>,
    pub max_context_tokens: Option<u64>,
    pub cost: Option<(u128, String)>,
    pub time: Option<u64>,
}

fn apply_budget_overrides(options: &mut RunOptions, overrides: RunBudgetOverrides) {
    let mut host_limits = options.host_context.budget.limits().clone();
    if let Some(tokens) = overrides.tokens {
        host_limits.tokens = Some(TokenBudget { max_tokens: tokens });
        let budget = options
            .model_policy
            .budget
            .get_or_insert_with(Budget::default);
        budget.tokens = Some(TokenBudget { max_tokens: tokens });
    }
    if let Some(maximum) = overrides.max_output_tokens {
        options.model_policy.options.max_output_tokens = Some(maximum);
    }
    if let Some(maximum) = overrides.max_context_tokens {
        options.model_policy.options.max_context_tokens = Some(maximum);
    }
    if let Some((amount, currency)) = overrides.cost {
        let cost = CostBudget {
            max_micros: amount,
            currency,
        };
        host_limits.cost = Some(cost.clone());
        let budget = options
            .model_policy
            .budget
            .get_or_insert_with(Budget::default);
        budget.cost = Some(cost);
    }
    if let Some(max_millis) = overrides.time {
        let time = TimeBudget { max_millis };
        host_limits.time = Some(time);
        let budget = options
            .model_policy
            .budget
            .get_or_insert_with(Budget::default);
        budget.time = Some(time);
    }
    options.host_context.budget.replace_limits(host_limits);
}
