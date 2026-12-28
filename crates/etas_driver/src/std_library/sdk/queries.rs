//! Independently sized query sections retain lazy snapshot decoding and let the
//! checked SDK restore unrelated tables concurrently after digest validation.
use super::{DriverError, PreparedStdQueries, invalid};
use etas_code::descriptor::DefinitionDescriptorSet;
use etas_frontend::StandardLibraryInterface;
use std::{sync::Arc, thread};

const MAGIC: &[u8; 8] = b"ETASQR11";

impl PreparedStdQueries {
    /// Transfer checking evidence to its validated interface. Run-only
    /// providers keep the contracts here for a later checking request.
    pub(crate) fn bind_interface(
        &mut self,
        registry: &Arc<etas_std::StdRegistry>,
    ) -> Arc<StandardLibraryInterface> {
        let contracts = if self.interface.prepared_external.is_some() {
            self.contracts.take()
        } else {
            self.contracts.clone()
        };
        self.interface.restore_installed_contracts(
            registry,
            self.descriptor_fingerprint,
            contracts,
        );
        self.interface.clone()
    }
}

#[derive(Clone, Copy)]
enum Format {
    Binary,
    Json,
}

impl Format {
    fn read<T: serde::de::DeserializeOwned>(self, bytes: &[u8]) -> Result<T, DriverError> {
        match self {
            Self::Json => serde_json::from_slice(bytes).map_err(invalid),
            Self::Binary => {
                let (table, used) = bincode::serde::decode_from_slice(
                    bytes,
                    bincode::config::standard().with_limit::<{ 128 << 20 }>(),
                )
                .map_err(invalid)?;
                if used != bytes.len() {
                    return Err(invalid("trailing bytes in installed std query section"));
                }
                Ok(table)
            }
        }
    }
}

pub(super) fn encode(queries: &PreparedStdQueries) -> Result<Vec<u8>, DriverError> {
    fn section(
        bytes: &mut Vec<u8>,
        format: Format,
        value: &impl serde::Serialize,
    ) -> Result<(), DriverError> {
        let offset = bytes.len();
        bytes.extend_from_slice(&[0; 4]);
        match format {
            Format::Json => serde_json::to_writer(&mut *bytes, value).map_err(invalid)?,
            Format::Binary => {
                bincode::serde::encode_into_std_write(
                    value,
                    &mut *bytes,
                    bincode::config::standard(),
                )
                .map_err(invalid)?;
            }
        }
        let len = u32::try_from(bytes.len() - offset - 4).map_err(invalid)?;
        bytes[offset..offset + 4].copy_from_slice(&len.to_le_bytes());
        Ok(())
    }
    let mut bytes = MAGIC.to_vec();
    let interface = &queries.interface;
    let descriptors = &interface.descriptors;
    section(&mut bytes, Format::Binary, &queries.registry)?;
    section(
        &mut bytes,
        Format::Binary,
        &(&descriptors.graph, &descriptors.declarations),
    )?;
    section(&mut bytes, Format::Binary, &descriptors.headers)?;
    // The external interface includes internally tagged public metadata.
    // Keep that portable representation self-describing.
    section(
        &mut bytes,
        Format::Json,
        &(
            &interface.package,
            &interface.metadata,
            &interface.modules,
            &interface.origins,
        ),
    )?;
    section(&mut bytes, Format::Binary, &queries.contracts)?;
    serde_json::to_writer(
        &mut bytes,
        &(
            &queries.descriptor_fingerprint,
            &queries.signatures,
            &queries.imported_signatures,
            &queries.behaviors,
            &queries.bootstrap_identity,
        ),
    )
    .map_err(invalid)?;
    Ok(bytes)
}

// Start the expensive sections first. Limiting workers also keeps the serial
// path usable when the caller runs on a single CPU or cannot create a thread.
fn start<'scope, T: serde::de::DeserializeOwned + Send + 'scope>(
    scope: &'scope thread::Scope<'scope, '_>,
    workers: &mut usize,
    bytes: &'scope [u8],
    format: Format,
) -> impl FnOnce() -> Result<T, DriverError> + 'scope {
    let worker = if *workers != 0 {
        *workers -= 1;
        thread::Builder::new()
            .spawn_scoped(scope, move || format.read(bytes))
            .ok()
    } else {
        None
    };
    move || match worker {
        Some(worker) => worker
            .join()
            .map_err(|_| invalid("std query decoder panicked"))?,
        None => format.read(bytes),
    }
}

pub(crate) fn decode(
    bytes: &[u8],
    checking: Option<(&super::LoadedStdSdk, &etas_utils::ProfileHandle)>,
) -> Result<PreparedStdQueries, DriverError> {
    fn section<'a>(bytes: &mut &'a [u8]) -> Result<&'a [u8], DriverError> {
        let truncated = || invalid("truncated installed std query section");
        let (len, rest) = bytes.split_first_chunk::<4>().ok_or_else(truncated)?;
        let (chunk, tail) = rest
            .split_at_checked(u32::from_le_bytes(*len) as usize)
            .ok_or_else(truncated)?;
        *bytes = tail;
        Ok(chunk)
    }
    if let Some(legacy) = bytes.strip_prefix(b"ETASQRY8") {
        return serde_json::from_slice(legacy).map_err(invalid);
    }
    let _decode = etas_utils::compiler_memory::stage("sdk.prepared_queries");
    let (mut payload, format) = if let Some(payload) = bytes
        .strip_prefix(MAGIC)
        .or_else(|| bytes.strip_prefix(b"ETASQR10"))
    {
        (payload, Format::Binary)
    } else {
        (
            bytes
                .strip_prefix(b"ETASQRY9")
                .ok_or_else(|| invalid("incompatible installed std queries"))?,
            Format::Json,
        )
    };
    let registry = section(&mut payload)?;
    let graph = section(&mut payload)?;
    let headers = section(&mut payload)?;
    let interface = section(&mut payload)?;
    let evidence = bytes
        .starts_with(MAGIC)
        .then(|| section(&mut payload))
        .transpose()?;
    if let Some((_, profile)) = checking {
        profile.counter(
            "std.queries.descriptor_bytes",
            (graph.len() + headers.len()) as u64,
        );
        profile.counter("std.queries.interface_bytes", interface.len() as u64);
        profile.counter(
            "std.queries.checking_contract_bytes",
            evidence.map_or(0, |bytes| bytes.len() as u64),
        );
    }
    let contracts = evidence
        .map(|bytes| Format::Binary.read(bytes))
        .transpose()?
        .flatten();
    thread::scope(|scope| {
        let mut workers = thread::available_parallelism().map_or(0, |n| n.get() - 1);
        let headers = start(scope, &mut workers, headers, format);
        let graph = start(scope, &mut workers, graph, format);
        let interface = start(scope, &mut workers, interface, Format::Json);
        let registry = start(scope, &mut workers, registry, format);
        let (
            descriptor_fingerprint,
            signatures,
            imported_signatures,
            behaviors,
            bootstrap_identity,
        ) = serde_json::from_slice(payload).map_err(invalid)?;
        // The manifest and complete section table have been authenticated.
        // Decode independent imported signatures on the caller while workers
        // restore the descriptors. Run-only consumers retain lazy loading.
        let (prepared_external, signature_fallback) = match checking {
            Some((sdk, profile)) => {
                let _span = profile.span("std.load_imported_signatures", "std");
                let (external, fallback) =
                    sdk.read_signatures(&signatures, &imported_signatures, profile)?;
                (Some(external), Some(fallback))
            }
            None => (None, None),
        };
        let registry = registry()?;
        let (package, metadata, modules, origins) = interface()?;
        let (graph, declarations) = graph()?;
        let headers = headers()?;
        Ok(PreparedStdQueries {
            contracts,
            descriptor_fingerprint,
            registry,
            interface: Arc::new(StandardLibraryInterface {
                descriptors: Arc::new(DefinitionDescriptorSet {
                    graph,
                    declarations,
                    headers,
                }),
                package,
                metadata,
                modules,
                origins,
                validation: Default::default(),
                prepared_signatures: None,
                prepared_external,
                signature_fallback,
            }),
            signatures,
            imported_signatures,
            behaviors,
            bootstrap_identity,
        })
    })
}
