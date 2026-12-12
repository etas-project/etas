use std::io::Write;

use crate::{
    args::{dump::DumpAirArgs, global::GlobalOptions},
    error::CliError,
    exit::CliExit,
};

pub fn run(
    _global: &GlobalOptions,
    _args: DumpAirArgs,
    _stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> Result<CliExit, CliError> {
    Err(super::unsupported(
        "dump air",
        "use `etas dump fir` or `etas dump fir --optimized` with the ABC feature",
    ))
}
