//! Independently sized JSON sections retain lazy snapshot decoding and let the
//! checked SDK restore unrelated tables concurrently after digest validation.
use super::{DriverError, PreparedStdQueries, invalid};
use etas_code::descriptor::DefinitionDescriptorSet;
use etas_frontend::StandardLibraryInterface;
use std::{sync::Arc, thread};

const MAGIC: &[u8; 8] = b"ETASQRY9";

pub(super) fn encode(queries: &PreparedStdQueries) -> Result<Vec<u8>, DriverError> {
    fn section(bytes: &mut Vec<u8>, value: &impl serde::Serialize) -> Result<(), DriverError> {
        let offset = bytes.len();
        bytes.extend_from_slice(&[0; 4]);
        serde_json::to_writer(&mut *bytes, value).map_err(invalid)?;
        let len = u32::try_from(bytes.len() - offset - 4).map_err(invalid)?;
        bytes[offset..offset + 4].copy_from_slice(&len.to_le_bytes());
        Ok(())
    }
    let mut bytes = MAGIC.to_vec();
    let interface = &queries.interface;
    let descriptors = &interface.descriptors;
    section(&mut bytes, &queries.registry)?;
    section(&mut bytes, &(&descriptors.graph, &descriptors.declarations))?;
    section(&mut bytes, &descriptors.headers)?;
    section(
        &mut bytes,
        &(
            &interface.package,
            &interface.metadata,
            &interface.modules,
            &interface.origins,
        ),
    )?;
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
) -> impl FnOnce() -> Result<T, DriverError> + 'scope {
    let worker = if *workers != 0 {
        *workers -= 1;
        thread::Builder::new()
            .spawn_scoped(scope, move || serde_json::from_slice(bytes))
            .ok()
    } else {
        None
    };
    move || {
        match worker {
            Some(worker) => worker
                .join()
                .map_err(|_| invalid("std query decoder panicked"))?,
            None => serde_json::from_slice(bytes),
        }
        .map_err(invalid)
    }
}

pub(crate) fn decode(bytes: &[u8]) -> Result<PreparedStdQueries, DriverError> {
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
    let mut payload = bytes
        .strip_prefix(MAGIC)
        .ok_or_else(|| invalid("incompatible installed std queries"))?;
    let registry = section(&mut payload)?;
    let graph = section(&mut payload)?;
    let headers = section(&mut payload)?;
    let interface = section(&mut payload)?;
    thread::scope(|scope| {
        let mut workers = thread::available_parallelism().map_or(0, |n| n.get() - 1);
        let headers = start(scope, &mut workers, headers);
        let graph = start(scope, &mut workers, graph);
        let interface = start(scope, &mut workers, interface);
        let registry = start(scope, &mut workers, registry);
        let (
            descriptor_fingerprint,
            signatures,
            imported_signatures,
            behaviors,
            bootstrap_identity,
        ) = serde_json::from_slice(payload).map_err(invalid)?;
        let registry = registry()?;
        let (package, metadata, modules, origins) = interface()?;
        let (graph, declarations) = graph()?;
        let headers = headers()?;
        Ok(PreparedStdQueries {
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
                prepared_external: None,
                signature_fallback: None,
            }),
            signatures,
            imported_signatures,
            behaviors,
            bootstrap_identity,
        })
    })
}
