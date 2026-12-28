//! ABC execution links the verified bundle without opening a frontend session.
use crate::{
    args::{
        ResumeArgs,
        abc::{Engine, Runtime},
        dump::DumpFirArgs,
        global::{CacheMode, GlobalOptions, OutputFormat},
        optimization::OptimizationArgs,
        run::{CompileArgs, ExecArgs, ExecutionArgs, RunArgs},
    },
    error::CliError,
    exit::CliExit,
};
use etas_driver::{
    LoadProjectRequest, SourceDependencyMode,
    compile::abc::{self, Emit, Execution, Product, Settings},
};
use etas_utils::ProfileHandle;
use serde_json::json;
use std::{
    io::{BufWriter, Write},
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy)]
pub(super) enum Request<'a> {
    Dump(&'a DumpFirArgs),
    DumpMap(&'a Path),
    Compile(&'a CompileArgs),
    Run(&'a RunArgs),
    Exec(&'a ExecArgs),
    Resume(&'a ResumeArgs),
}

pub(super) fn settings(
    global: &GlobalOptions,
    runtime: &Runtime,
    max_tool_rounds: Option<u32>,
) -> Result<Settings, CliError> {
    let dir = match &runtime.data_dir {
        Some(path) => path.clone(),
        None => crate::workspace::resolve_workspace(global)?.join(".etas/abc-runtime"),
    };
    let native_cache = if matches!(global.cache, CacheMode::Off) {
        None
    } else {
        global
            .cache_root
            .clone()
            .or_else(|| {
                std::env::var_os("XDG_CACHE_HOME")
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".cache")))
                    .map(|root| root.join("etas"))
            })
            .map(|root| {
                (
                    root,
                    !matches!(global.cache, CacheMode::WriteOnly),
                    !matches!(global.cache, CacheMode::ReadOnly),
                )
            })
    };
    Ok(Settings {
        native_cache,
        dir,
        volatile: runtime.volatile,
        engine: match runtime.engine.unwrap_or(Engine::Auto) {
            Engine::Interp => abc::Engine::Interp,
            Engine::Auto => abc::Engine::Auto,
            Engine::Jit => abc::Engine::Jit,
        },
        policy: runtime.policy.clone(),
        max_tool_rounds,
    })
}

fn interpreter_flag(name: &str) -> CliError {
    let flag = name.replace('_', "-");
    CliError::InvalidUsage(format!(
        "--{flag} requires the Etas interpreter. Remove --{flag} or omit --backend abc"
    ))
}

// Keep the original command-line spelling in diagnostics and avoid copying
// the guest's entire argument vector while checking interpreter options.
macro_rules! reject_interpreter_options {
    ($args:ident, $($option:ident),+ $(,)?) => {
        $(if $args.$option.is_some() {
            return Err(interpreter_flag(stringify!($option)));
        })+
    };
}

pub(super) fn validate(runtime: &ExecutionArgs) -> Result<(), CliError> {
    if runtime.dry_run {
        return Err(interpreter_flag("dry-run"));
    }
    if runtime.allow_effects {
        return Err(interpreter_flag("allow-effects"));
    }
    if runtime.print_runtime_profile {
        return Err(interpreter_flag("print-runtime-profile"));
    }
    if !runtime.allow_net.is_empty() {
        return Err(interpreter_flag("allow-net"));
    }
    reject_interpreter_options!(
        runtime,
        memory_profile_out,
        profile,
        runtime_config,
        model_output_encoding,
        trace_out,
        pty_recording,
        checkpoint_dir,
        checkpoint_key_dir,
        max_call_depth,
        cpu_threads,
        budget_tokens,
        max_output_tokens,
        max_context_tokens,
        budget_cost,
        budget_time,
    );
    Ok(())
}

// Each write to ProcessOutput is one lifecycle I/O request. In particular,
// formatting JSON token by token would enqueue thousands of tiny requests.
fn json_line(out: &mut dyn Write, value: &impl serde::Serialize) -> Result<(), CliError> {
    let mut output = BufWriter::with_capacity(64 * 1024, out);
    serde_json::to_writer(&mut output, value).map_err(|error| io(error.into()))?;
    output.write_all(b"\n").map_err(io)?;
    output.flush().map_err(io)
}

fn io(source: std::io::Error) -> CliError {
    CliError::Io {
        path: "<output>".into(),
        source,
    }
}

struct CompilerInput<'a> {
    paths: &'a [PathBuf],
    all: bool,
    flow: &'a Option<String>,
    optimization: &'a OptimizationArgs,
    jobs: Option<NonZeroUsize>,
    emit: Emit,
}

struct Output<'a> {
    global: &'a GlobalOptions,
    stdout: &'a mut dyn Write,
    stderr: &'a mut dyn Write,
    phase: &'static str,
}

impl Output<'_> {
    fn json(&self) -> bool {
        matches!(self.global.format, OutputFormat::Json | OutputFormat::Jsonl)
    }

    fn runtime_result<T>(
        &mut self,
        phase: &'static str,
        outcome: Result<T, String>,
    ) -> Result<T, CliError> {
        outcome.map_err(|message| {
            self.phase = phase;
            CliError::RuntimeState(format!("ABC {phase} ({message})"))
        })
    }

    fn execution(&mut self, execution: Execution, runtime: &Runtime) -> Result<CliExit, CliError> {
        if let Some(path) = &runtime.abc_report_out {
            let parent = path
                .parent()
                .filter(|d| !d.as_os_str().is_empty())
                .unwrap_or_else(|| std::path::Path::new("."));
            let mut file = tempfile::NamedTempFile::new_in(parent).map_err(io)?;
            serde_json::to_writer(&mut file, &execution)
                .map_err(|e| CliError::RuntimeState(e.to_string()))?;
            file.persist(path).map_err(|e| io(e.error))?;
        }
        let exit = match execution.status.as_str() {
            "Quiescent"
                if execution.result.is_some()
                    && execution.error.is_none()
                    && !execution.in_doubt =>
            {
                CliExit::Success
            }
            "Waiting" => CliExit::Waiting,
            _ => CliExit::RuntimeFailure,
        };
        let result = execution
            .result
            .map(|v| json!({"kind": "number", "type": "i32", "value":v.to_string()}));
        if self.json() {
            let mut value = serde_json::to_value(&execution)
                .map_err(|e| CliError::RuntimeState(e.to_string()))?;
            value["type"] = json!("run_result");
            value["backend"] = json!("abc");
            value["value"] = json!(result);
            json_line(self.stdout, &value)?;
        } else if exit == CliExit::Success {
            if !self.global.quiet
                && let Some(result) = result
            {
                writeln!(self.stdout, "run value: {result}").map_err(io)?;
            }
        } else {
            let out: &mut dyn Write = if exit == CliExit::Waiting {
                self.stdout
            } else {
                self.stderr
            };
            writeln!(
                out,
                "ABC procedure {} {}",
                execution.procedure_id, execution.status
            )
            .map_err(io)?;
            if let Some(deadline) = execution.deadline_ns {
                writeln!(out, "deadline_ns={deadline}").map_err(io)?;
            }
            if execution.in_doubt {
                writeln!(out, "External outcome unknown. Do not resubmit.").map_err(io)?;
            }
            if let Some(message) = execution.error {
                writeln!(out, "{message}").map_err(io)?;
            }
        }
        Ok(exit)
    }

    fn execute(
        &mut self,
        request: Request<'_>,
        profile: &ProfileHandle,
    ) -> Result<CliExit, CliError> {
        if !self.json() && !matches!(self.global.format, OutputFormat::Human | OutputFormat::Text) {
            return Err(CliError::InvalidUsage(
                "ABC output supports human, text, json and jsonl".into(),
            ));
        }
        let input = match request {
            Request::DumpMap(path) => {
                let bytes = std::fs::read(path).map_err(|source| CliError::Io {
                    path: path.to_owned(),
                    source,
                })?;
                let map = self.runtime_result("load", abc::SourceMap::inspect(&bytes))?;
                json_line(self.stdout, &map)?;
                return Ok(CliExit::Success);
            }
            Request::Exec(args) => {
                validate(&args.runtime)?;
                let runtime = settings(self.global, &args.abc, args.runtime.max_tool_rounds)?;
                let program = {
                    let _span = profile.span("abc.load", "abc");
                    self.runtime_result(
                        "load",
                        abc::load_profiled(&args.artifact, args.digest.as_deref(), profile),
                    )?
                };
                let execution = {
                    let _span = profile.span("abc.run", "abc");
                    self.runtime_result(
                        "execute",
                        abc::run(&program, &args.runtime.program_args, &runtime),
                    )?
                };
                return self.execution(execution, &args.abc);
            }
            Request::Resume(args) => {
                reject_interpreter_options!(
                    args,
                    memory_profile_out,
                    trace_out,
                    profile,
                    model_output_encoding,
                    runtime_config,
                    checkpoint_dir,
                    checkpoint_key_dir,
                    max_call_depth,
                    max_tool_rounds,
                );
                self.phase = "resume";
                return Err(CliError::RuntimeState(
                    "ABC procedures now finish in the originating process. To resume a legacy procedure, use the SDK that created it and its original --data-dir.".into(),
                ));
            }
            Request::Dump(args) => CompilerInput {
                paths: &args.input,
                all: args.all,
                flow: &args.flow,
                optimization: &args.optimization,
                jobs: args.jobs,
                emit: if args.optimized {
                    Emit::OptimizedFir
                } else {
                    Emit::Fir
                },
            },
            Request::Compile(args) => CompilerInput {
                paths: &args.input,
                all: args.all,
                flow: &args.flow,
                optimization: &args.optimization,
                jobs: args.jobs,
                emit: Emit::Abc,
            },
            Request::Run(args) => {
                validate(&args.runtime)?;
                CompilerInput {
                    paths: &args.input,
                    all: args.all,
                    flow: &args.flow,
                    optimization: &args.optimization,
                    jobs: args.jobs,
                    emit: Emit::Abc,
                }
            }
        };
        let level = input.optimization.level().map_err(CliError::InvalidUsage)?;
        let options = super::frontend::base_driver_options(self.global, profile)
            .with_optimization_level(level)
            .map_err(super::frontend::driver_error)?;
        let paths = if input.paths.is_empty() {
            vec![crate::workspace::resolve_workspace(self.global)?]
        } else {
            input.paths.to_vec()
        };
        let project = LoadProjectRequest {
            paths,
            all: input.all,
            entry_policy: etas_frontend::EntryPolicy::Runnable,
            flow: Some(input.flow.clone().unwrap_or_else(|| "main".into())),
            bin: None,
            source_dependency_mode: SourceDependencyMode::MetadataOnly,
        };
        let training = match request {
            Request::Compile(args) if args.profile_generate || args.profile_use.is_some() => {
                if level != 3 {
                    return Err(CliError::InvalidUsage(
                        "ABC profile generation and use require -O3".into(),
                    ));
                }
                if let Some(path) = &args.profile_use {
                    let file = std::fs::read(path).map_err(io)?;
                    let profile = serde_json::from_slice(&file).map_err(|e| {
                        CliError::InvalidUsage(format!(
                            "invalid training profile {} ({e})",
                            path.display()
                        ))
                    })?;
                    abc::Training::Use(profile)
                } else {
                    abc::Training::Generate
                }
            }
            _ => abc::Training::Off,
        };
        let jobs = input.jobs.unwrap_or(NonZeroUsize::MIN);
        let result = match self.global.std_provider {
            crate::args::global::StdProviderChoice::Legacy => {
                abc::compile(options, project, input.emit, jobs, training)
            }
            crate::args::global::StdProviderChoice::Artifact => abc::compile_installed(
                options,
                project,
                input.emit,
                jobs,
                training,
                self.global.sysroot.as_deref(),
            ),
        };
        let compiled = match result {
            Ok(compiled) => compiled,
            Err(diagnostics) => {
                match self.global.format {
                    OutputFormat::Json => json_line(
                        self.stderr,
                        &json!({"target":"abc","diagnostics":diagnostics}),
                    )?,
                    OutputFormat::Jsonl => {
                        for diagnostic in diagnostics {
                            json_line(
                                self.stderr,
                                &json!({"type":"diagnostic","target":"abc","diagnostic":diagnostic}),
                            )?;
                        }
                    }
                    _ => {
                        for diagnostic in diagnostics {
                            writeln!(self.stderr, "{diagnostic}").map_err(io)?;
                        }
                    }
                }
                return Ok(CliExit::Diagnostics);
            }
        };
        let report = &compiled.report;
        for (key, count) in [
            (
                "lowering.generic_application_lookups",
                report.generic_application_lookups,
            ),
            (
                "lowering.generic_application_validations",
                report.generic_application_validations,
            ),
            ("fir.body_clone_bytes", report.body_clone_bytes),
            ("fir.analysis_requests", report.analysis_requests),
            ("fir.analysis_cache_hits", report.analysis_cache_hits),
            ("fir.scc_cache_hits", report.scc_cache_hits),
            ("abc.module_verifications", report.module_verifications),
            ("abc.source_map_encodings", report.source_map_encodings),
            (
                "compiler.worker_threads_created",
                report.compiler_worker_threads_created,
            ),
            ("abc.worker_threads_created", report.worker_threads_created),
        ] {
            profile.counter(key, count as u64);
        }
        if profile.is_enabled() {
            profile.counter(
                "fir.sparse_bodies",
                report.passes.iter().map(|p| p.sparse_bodies as u64).sum(),
            );
            profile.counter(
                "fir.sparse_eliminations",
                report
                    .passes
                    .iter()
                    .map(|p| p.sparse_eliminations as u64)
                    .sum(),
            );
            let capacity = &report.capacity;
            profile.counter("abc.capacity.preflight_ns", capacity.preflight_ns);
            profile.counter("abc.capacity.retry_ns", capacity.retry_ns);
            let windows = || {
                std::iter::once(&capacity.initial_windows)
                    .chain(capacity.rounds.iter().map(|r| &r.windows))
            };
            let peak = windows()
                .map(|w| w.peak_range_bytes)
                .max()
                .unwrap_or_default();
            profile.counter(
                "abc.window.count",
                windows().map(|w| w.windows as u64).sum(),
            );
            profile.counter(
                "abc.window.liveness_ns",
                windows().map(|w| w.liveness_ns).sum(),
            );
            profile.counter(
                "abc.window.allocation_ns",
                windows().map(|w| w.allocation_ns).sum(),
            );
            profile.counter(
                "abc.window.estimated_bytes",
                windows().map(|w| w.estimated_bytes as u64).sum(),
            );
            profile.counter(
                "abc.window.range_bytes",
                windows().map(|w| w.range_bytes as u64).sum(),
            );
            profile.counter(
                "abc.window.underestimated_bytes",
                windows().map(|w| w.batch_underestimate_bytes as u64).sum(),
            );
            profile.counter(
                "abc.window.overrun_bytes",
                windows().map(|w| w.batch_overrun_bytes as u64).sum(),
            );
            profile.counter(
                "abc.window.oversized_functions",
                windows().map(|w| w.oversized_functions as u64).sum(),
            );
            profile.counter("abc.window.peak_range_bytes", peak as u64);
        }
        profile.counter("abc.cache_write_ns", report.cache_write_ns);
        match (request, compiled.product) {
            (Request::Compile(args), Product::Abc(bundle)) => {
                let publish = profile.span("abc.publish", "compiler");
                let digest = self.runtime_result("publish", abc::publish(&bundle, &args.output))?;
                drop(publish);
                if self.json() {
                    let _span = profile.span("abc.write_report", "compiler");
                    json_line(
                        self.stdout,
                        &json!({
                            "command":"compile","target":"abc","artifact":args.output,
                            "sha256":bundle.manifest.root_sha256,"digest":digest,"report":compiled.report
                        }),
                    )?;
                } else if !self.global.quiet {
                    writeln!(
                        self.stdout,
                        "compiled {} (blake3:{digest}, sha256:{})",
                        args.output.display(),
                        bundle.manifest.root_sha256
                    )
                    .map_err(io)?;
                }
            }
            (Request::Dump(args), Product::Fir(fir)) => {
                let artifact = fir.dump();
                if self.json() {
                    json_line(
                        self.stdout,
                        &json!({
                            "type":"artifact","kind":"fir","optimized":args.optimized,
                            "optimization_level":level,"artifact":artifact,"report":compiled.report
                        }),
                    )?;
                } else {
                    self.stdout.write_all(artifact.as_bytes()).map_err(io)?;
                }
            }
            (Request::Run(args), Product::Abc(bundle)) => {
                let runtime = settings(self.global, &args.abc, args.runtime.max_tool_rounds)?;
                let program = self.runtime_result("link", abc::link(&bundle))?;
                let execution = self.runtime_result(
                    "execute",
                    abc::run(&program, &args.runtime.program_args, &runtime),
                )?;
                return self.execution(execution, &args.abc);
            }
            _ => {
                return Err(CliError::FrontendSession(
                    "unexpected ABC compiler product".into(),
                ));
            }
        }
        Ok(CliExit::Success)
    }
}

pub(super) fn dispatch(
    global: &GlobalOptions,
    request: Request<'_>,
    profile: &ProfileHandle,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<CliExit, CliError> {
    let mut out = Output {
        global,
        stdout,
        stderr,
        phase: "cli",
    };
    match out.execute(request, profile) {
        Err(error) if out.json() => {
            let code = match error {
                CliError::InvalidUsage(_) => "EABC_USAGE",
                CliError::Io { .. } | CliError::Config { .. } => "EABC_IO",
                CliError::RuntimeState(_) => match out.phase {
                    "load" => "EABC_LOAD",
                    "link" => "EABC_LINK",
                    "publish" => "EABC_PUBLISH",
                    "resume" => "EABC_RESUME",
                    _ => "EABC_RUNTIME",
                },
                _ => "EABC_DRIVER",
            };
            let diagnostic =
                json!({"code":code,"message":error.to_string(),"pass":out.phase,"span":null});
            let value = if global.format == OutputFormat::Json {
                json!({"target":"abc","diagnostics":[diagnostic]})
            } else {
                json!({"type":"diagnostic","target":"abc","diagnostic":diagnostic})
            };
            json_line(out.stderr, &value)?;
            Ok(error.exit())
        }
        result => result,
    }
}
