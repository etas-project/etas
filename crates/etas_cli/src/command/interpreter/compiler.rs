use std::sync::Arc;

use etas_driver::compiler::NativeCompilerService;
use etas_interpreter::host::{CompilerHost, HostServices};

use crate::error::CliError;

use super::host::CliHost;

pub(super) fn compose_host(
    host: CliHost,
    compiler: Option<NativeCompilerService>,
    config: Option<etas_driver::compiler::NativeCompilerConfig>,
    definitions: Option<Arc<etas_interpreter::api::code::PreparedCodeDefinitions>>,
) -> Result<Box<dyn HostServices>, CliError> {
    let Some(config) = config else {
        return Ok(Box::new(host));
    };
    let compiler = compiler
        .or_else(|| {
            definitions.map(|context| {
                NativeCompilerService::from_lazy_definitions(config, move || {
                    context.native_definitions()
                })
            })
        })
        .ok_or_else(|| {
            CliError::RuntimeState(
                "native compiler requires definitions prepared from the current checked inputs"
                    .into(),
            )
        })?;
    let resolver = Arc::new(compiler.clone());
    Ok(Box::new(
        CompilerHost::new(host, compiler).with_candidate_resolver(resolver),
    ))
}
