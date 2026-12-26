use super::{frontend, interpreter, run};
use crate::{
    args::{
        global::{GlobalOptions, OutputFormat},
        run::TestArgs,
    },
    error::CliError,
    exit::CliExit,
};
use etas_driver::compile::test::TestSuite;
use etas_utils::ProfileHandle;
use serde_json::json;
use std::io::Write;

fn output_error(source: std::io::Error) -> CliError {
    CliError::Io {
        path: "<output>".into(),
        source,
    }
}

pub(super) fn run(
    global: &GlobalOptions,
    args: TestArgs,
    profile: &ProfileHandle,
    lifecycle: Option<&interpreter::lifecycle::CommandLifecycle>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<CliExit, CliError> {
    let runtime = &args.runtime;
    if runtime.dry_run
        || runtime.print_runtime_profile
        || !runtime.program_args.is_empty()
        || runtime.trace_out.is_some()
        || runtime.memory_profile_out.is_some()
        || runtime.pty_recording.is_some()
        || runtime.checkpoint_dir.is_some()
        || runtime.checkpoint_key_dir.is_some()
    {
        return Err(CliError::InvalidUsage("test entries take no arguments and cannot use run-only outputs, checkpoints or --dry-run. Use --list to check without executing".into()));
    }
    #[cfg(feature = "abc")]
    let abc_settings = if args.abc.backend.is_some() {
        super::abc::validate(runtime)?;
        if args.abc.abc_report_out.is_some() {
            return Err(CliError::InvalidUsage(
                "use --format json for the test report".into(),
            ));
        }
        Some(super::abc::settings(
            global,
            &args.abc,
            runtime.max_tool_rounds,
        )?)
    } else {
        None
    };
    let level = args.optimization.level().map_err(CliError::InvalidUsage)?;
    let options = frontend::driver_options_with_optimization(global, profile, Some(level))?;
    let suite =
        TestSuite::discover(&options, args.input.clone()).map_err(frontend::driver_error)?;
    if interpreter::has_error(&suite.diagnostics) {
        interpreter::render_diagnostics(global, stderr, suite.sources(), &suite.diagnostics)?;
        return Ok(CliExit::Diagnostics);
    }
    let input = match &args.input {
        Some(path) => path.clone(),
        None => crate::workspace::resolve_workspace(global)?,
    };
    let mut report = Vec::new();
    let mut exit = CliExit::Success;
    let mut failed = 0;
    for test in suite
        .entries()
        .iter()
        .filter(|entry| args.filter.as_ref().is_none_or(|s| entry.name.contains(s)))
    {
        let mut site = suite.location(test.span.source, test.span.range.start);
        let interpreter_test =
            |stderr: &mut dyn Write, site: &mut Option<String>| -> Result<CliExit, CliError> {
                let entry = suite
                    .compile(&options, test)
                    .map_err(frontend::driver_error)?;
                if interpreter::has_error(&entry.diagnostics) || entry.checked.is_none() {
                    interpreter::render_diagnostics(
                        global,
                        stderr,
                        &entry.sources,
                        &entry.diagnostics,
                    )?;
                    return Ok(CliExit::Diagnostics);
                }
                if args.list {
                    return Ok(CliExit::Success);
                }
                let mut spans = Vec::new();
                let result = run::execute(
                    global,
                    runtime.clone(),
                    profile,
                    lifecycle,
                    &mut std::io::sink(),
                    stderr,
                    test.name.clone(),
                    vec![input.clone()],
                    run::RunInput::Test(entry.into(), &mut spans),
                )?;
                if let Some(location) = spans
                    .iter()
                    .find_map(|span| suite.location(span.source, span.range.start))
                {
                    *site = Some(location);
                }
                Ok(result)
            };
        #[cfg(feature = "abc")]
        let (outcome, reason) = match &abc_settings {
            Some(settings) => run_abc(
                &suite, test, &options, settings, args.list, &mut site, stderr,
            )?,
            None => (interpreter_test(stderr, &mut site)?, None),
        };
        #[cfg(not(feature = "abc"))]
        let (outcome, reason) = (interpreter_test(stderr, &mut site)?, None::<&str>);
        let status = if outcome == CliExit::Success {
            if args.list { "listed" } else { "ok" }
        } else {
            failed += 1;
            if exit == CliExit::Success || outcome == CliExit::Diagnostics {
                exit = outcome;
            }
            "FAILED"
        };
        let mut row = json!({"name": test.name, "status":status, "site":site});
        if let Some(reason) = reason {
            row["reason"] = json!(reason);
        }
        match global.format {
            OutputFormat::Json => {}
            OutputFormat::Jsonl => writeln!(stdout, "{row}").map_err(output_error)?,
            _ if outcome != CliExit::Success => writeln!(
                stdout,
                "{} ... FAILED ({}){}",
                test.name,
                site.as_deref().unwrap_or("unknown site"),
                reason
                    .map(|message| format!(": {message}"))
                    .unwrap_or_default()
            )
            .map_err(output_error)?,
            _ if args.list => writeln!(stdout, "{}", test.name).map_err(output_error)?,
            _ if !global.quiet => writeln!(stdout, "{} ... ok", test.name).map_err(output_error)?,
            _ => {}
        }
        report.push(row);
        if matches!(outcome, CliExit::Interrupted | CliExit::Terminated) {
            exit = outcome;
            break;
        }
    }
    match global.format {
        OutputFormat::Json => writeln!(stdout, "{}", json!({"tests":report, "failed":failed}))
            .map_err(output_error)?,
        OutputFormat::Jsonl => {}
        _ if !args.list && !global.quiet => writeln!(
            stdout,
            "{} passed, {} failed",
            report.len() - failed,
            failed
        )
        .map_err(output_error)?,
        _ => {}
    }
    Ok(exit)
}

#[cfg(feature = "abc")]
fn run_abc(
    suite: &TestSuite,
    test: &etas_driver::compile::test::TestEntry,
    options: &etas_driver::DriverOptions,
    settings: &etas_driver::compile::abc::Settings,
    list: bool,
    site: &mut Option<String>,
    stderr: &mut dyn Write,
) -> Result<(CliExit, Option<&'static str>), CliError> {
    use etas_driver::compile::abc;
    let compilation = match suite.compile_abc(options.clone(), test) {
        Ok(product) => product,
        Err(diagnostics) => {
            for diagnostic in diagnostics {
                writeln!(stderr, "{}: {diagnostic}", test.name).map_err(output_error)?;
            }
            return Ok((CliExit::Diagnostics, None));
        }
    };
    let abc::Product::Abc(bundle) = compilation.product else {
        return Ok((
            CliExit::Diagnostics,
            Some("ABC test compilation did not produce a bundle"),
        ));
    };
    if list {
        return Ok((CliExit::Success, None));
    }
    // Linking and host initialization depend on this entry's reachable effects.
    // A denied grant must not stop later entries or discard the suite report.
    let Ok(program) = abc::link(&bundle) else {
        return Ok((CliExit::RuntimeFailure, Some("ABC test linking failed")));
    };
    let execution = match abc::run(&program, &[], settings) {
        Ok(execution) => execution,
        Err(error) => return Ok((CliExit::RuntimeFailure, Some(abc_host_diagnostic(&error)))),
    };
    if execution.status == "Quiescent"
        && execution.result == Some(0)
        && execution.error.is_none()
        && !execution.in_doubt
    {
        return Ok((CliExit::Success, None));
    }
    if let Some(error) = execution.error
        && let Some(path) = suite.abc_failure_location(options, &bundle.source_map, &error)
    {
        *site = Some(path);
    }
    Ok((CliExit::RuntimeFailure, None))
}

#[cfg(feature = "abc")]
fn abc_host_diagnostic(error: &str) -> &'static str {
    // The host currently exposes unstructured errors. Only echo exact, static
    // grant diagnostics. Other errors may contain guest or private host data.
    const GRANTS: &[&str] = &[
        "ABC Console requires --policy console=true",
        "ABC Terminal requires --policy terminal=true or a terminal.probe configuration",
        "ABC monotonic clock requires --policy clock=true",
        "ABC checkpoint requires an explicit --policy snapshot grant",
        "ABC session leases require an explicit session_leases policy",
        "ABC Memory requires an explicit --policy memory_backend of memory or sqlite",
        "ABC Fs requires an explicit --policy dirs entry for the checked Region type",
    ];
    GRANTS
        .iter()
        .copied()
        .find(|message| *message == error)
        .unwrap_or("ABC test execution failed")
}
