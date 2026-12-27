#![cfg(feature = "abc")]

use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn invoke(root: &Path, args: &[&str]) -> Value {
    expect_exit(root, args, 0)
}

fn command(root: &Path) -> Command {
    let (binary, provider) = if let Some(binary) = std::env::var_os("ETAS_STD_DELIVERY_BINARY") {
        (std::path::PathBuf::from(binary), "artifact")
    } else if cfg!(feature = "cli-pkg") {
        let prefix = root.join("sdk");
        let path = prefix
            .join("bin")
            .join(format!("etas{}", std::env::consts::EXE_SUFFIX));
        if !path.exists() {
            let install = Command::new(env!("CARGO_BIN_EXE_etas"))
                .env("XDG_STATE_HOME", root.join("xdg"))
                .args(["--no-config", "std", "install", "--prefix"])
                .arg(&prefix)
                .output()
                .unwrap();
            assert!(
                install.status.success(),
                "{}",
                String::from_utf8_lossy(&install.stderr)
            );
        }
        (path, "artifact")
    } else {
        (env!("CARGO_BIN_EXE_etas").into(), "legacy")
    };
    let mut command = Command::new(binary);
    command
        .env("XDG_STATE_HOME", root.join("xdg"))
        .current_dir(root)
        .args(["--no-config", "--std-provider", provider]);
    command
}

fn expect_exit(root: &Path, args: &[&str], code: i32) -> Value {
    let output = command(root)
        .args(["--format", "json"])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(code),
        "{args:?}: {}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
#[cfg(any(feature = "cli-pkg", not(feature = "forbid-legacy-std")))]
fn source_dump_compile_and_execution_use_the_same_abc_target() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("main.es"),
        r#"
        flow pick(x: i32) -> i32 { if x > 0 { return 42; } return 0; }
        flow main(args: Array<string>) -> i32 { return pick(1); }
    "#,
    )
    .unwrap();
    let dump = invoke(root, &["dump", "fir", "--optimized", "-O2", "main.es"]);
    assert_eq!(dump["kind"], "fir");
    assert_eq!(dump["optimized"], true);
    assert!(dump["artifact"].as_str().unwrap().starts_with("fir v"));
    let compiled = invoke(
        root,
        &[
            "compile", "--target", "abc", "--jobs", "2", "-O2", "-o", "app.abc", "main.es",
        ],
    );
    assert_eq!(compiled["target"], "abc");
    assert!(root.join("app.abc").is_file());
    let map = invoke(root, &["dump", "abc-map", "app.abc.map"]);
    assert_eq!(map["module"], compiled["sha256"]);
    let origin = map["locations"][0]["origin"].as_u64().unwrap() as usize;
    assert!(map["origins"][origin]["chain"].is_array());
    fs::write(
        root.join("legacy.abc.map"),
        serde_json::to_vec(&map).unwrap(),
    )
    .unwrap();
    assert_eq!(invoke(root, &["dump", "abc-map", "legacy.abc.map"]), map);
    let source = invoke(
        root,
        &["run", "--backend", "abc", "--engine", "interp", "main.es"],
    );
    assert_eq!(source["result"], 42);
    assert_eq!(source["value"]["value"], "42");
    fs::remove_file(root.join("main.es")).unwrap();
    let artifact = invoke(
        root,
        &[
            "exec",
            "--backend",
            "abc",
            "--data-dir",
            "state",
            "--engine",
            "interp",
            "--digest",
            compiled["digest"].as_str().unwrap(),
            "app.abc",
        ],
    );
    assert_eq!(artifact["result"], source["result"]);
    assert_eq!(artifact["status"], "Quiescent");

    if cfg!(feature = "cli-pkg") || std::env::var_os("ETAS_STD_DELIVERY_BINARY").is_some() {
        incremental_entry(root);
        installed_contract_consumers(root);
        unicode_iterator_chain(root);
        bounded_channel_signal(root);
        wait_for_timer(root);
        console_dialogue(root);
        memory_store(root);
        filesystem_region(root);
    }
}

#[test]
#[cfg(any(feature = "cli-pkg", not(feature = "forbid-legacy-std")))]
fn named_arguments_follow_the_current_overload_in_every_optimization_level() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for level in ["-O0", "-O1", "-O2", "-O3"] {
        let mut edited = None;
        for (stage, params, mode) in [
            ("base", "x:i32, y:i32", "auto"),
            ("edit", "y:i32, x:i32", "auto"),
            ("hit", "y:i32, x:i32", "auto"),
            ("full", "y:i32, x:i32", "off"),
        ] {
            fs::write(root.join("app.es"), format!(
                "flow choose(value:bool) -> i32 {{ return 0; }}\n\
                 flow choose({params}) -> i32 {{ return x; }}\n\
                 flow main(args:Array<string>) -> i32 {{ let m:i32=5; let n:i32=7; return choose(x=m, y=n); }}\n"
            )).unwrap();
            let result = invoke(
                root,
                &[
                    "--cache",
                    mode,
                    "--cache-root",
                    "cache",
                    "compile",
                    "--target",
                    "abc",
                    level,
                    "-o",
                    "app.abc",
                    "app.es",
                ],
            );
            if stage == "hit" {
                assert_eq!(result["report"]["cache_hits"][0], "abc-source");
            }
            if stage != "base" {
                let files = ["app.abc", "app.abc.map", "app.abc.manifest.json"]
                    .map(|file| fs::read(root.join(file)).unwrap());
                assert_eq!(
                    edited.get_or_insert_with(|| files.clone()),
                    &files,
                    "{level} {stage}"
                );
            }
            let execution = invoke(
                root,
                &[
                    "--cache",
                    "off",
                    "exec",
                    "app.abc",
                    "--backend",
                    "abc",
                    "--engine",
                    "interp",
                    "--volatile",
                ],
            );
            assert_eq!(execution["result"], 5, "{level} {stage}");
        }
    }
}

// Both consumers use the same generic method and the SDK's default width
// policy. Each compilation owns its own type slots and source anchors.
fn installed_contract_consumers(root: &Path) {
    for (file, base, text) in [
        ("numbers.es", "pick([41, 42])", r#""A""#),
        ("strings.es", "40", r#"pick(["hi", "there"])"#),
    ] {
        for (mode, output, bonus) in [
            ("read-write", "seed.abc", 1),
            ("read-write", "edited.abc", 0),
            ("off", "fresh.abc", 0),
        ] {
            let source = format!(
                r#"module app;
import std.text.display_width;
flow pick<T>(xs:Array<T>) -> T {{ return xs.get(0).unwrap(); }}
flow main(args:Array<string>) -> i32 {{
    let bonus: i32 = {bonus};
    let width = display_width({text}).unwrap();
    return {base} + i32 {{ bits = width.bits }} + bonus;
}}
"#
            );
            fs::write(root.join(file), source).unwrap();
            invoke(
                root,
                &[
                    "--cache",
                    mode,
                    "--cache-root",
                    "build-cache",
                    "compile",
                    "--target",
                    "abc",
                    "-O2",
                    "-o",
                    output,
                    file,
                ],
            );
        }
        for suffix in ["", ".map", ".manifest.json"] {
            assert_eq!(
                fs::read(root.join(format!("edited.abc{suffix}"))).unwrap(),
                fs::read(root.join(format!("fresh.abc{suffix}"))).unwrap(),
                "{file} {suffix}",
            );
        }
        assert_eq!(
            invoke(
                root,
                &[
                    "exec",
                    "--backend",
                    "abc",
                    "--engine",
                    "interp",
                    "edited.abc"
                ]
            )["result"],
            42
        );
    }
}

fn incremental_entry(root: &Path) {
    let args = [
        "--cache",
        "read-write",
        "--cache-root",
        "build-cache",
        "--profile-out",
        "edit.json",
        "compile",
        "--target",
        "abc",
        "-O2",
        "-o",
        "edit.abc",
        "edit.es",
    ];
    for value in [41, 42] {
        fs::write(root.join("edit.es"), format!(
            "flow pick(x:i32) -> i32 {{ return x + {value}; }}\nflow main(args:Array<string>) -> i32 {{ return pick(0); }}\n"
        )).unwrap();
        invoke(root, &args);
    }
    let profile: Value =
        serde_json::from_slice(&fs::read(root.join("edit.json")).unwrap()).unwrap();
    let count = |name: &str| {
        profile["counters"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["name"] == name)
            .map(|c| c["value"].as_u64().unwrap())
            .sum::<u64>()
    };
    assert_eq!(count("frontend.type_bodies_executed"), 1);
    assert_eq!(count("frontend.type_bodies_reused"), 1);
    assert_eq!(count("abc.source_map_encodings"), 1);
    assert_eq!(count("abc.module_verifications"), 1);
    let hit = invoke(root, &args);
    assert_eq!(hit["report"]["cache_hits"][0], "abc-source");
    assert_eq!(hit["report"]["module_verifications"], 1);
    let clean = invoke(
        root,
        &[
            "--cache",
            "off",
            "compile",
            "--target",
            "abc",
            "-O2",
            "-o",
            "clean.abc",
            "edit.es",
        ],
    );
    assert_eq!(hit["digest"], clean["digest"]);
    assert_eq!(
        invoke(
            root,
            &["exec", "--backend", "abc", "--engine", "interp", "edit.abc"]
        )["result"],
        42
    );
}

fn filesystem_region(root: &Path) {
    fs::create_dir(root.join("project")).unwrap();
    fs::write(
        root.join("sample.es"),
        r#"
        module sample;
        type Project = { marker: unit };
        impl Project ~ std.fs.Region {}
        flow main(args: Array<string>) -> i32 {
            let root = std.fs.root<Project>();
            let path = std.fs.path<Project>("report.txt").unwrap();
            std.fs.write_bytes(path, "draft".utf8);
            std.fs.atomic_replace(path, "final".utf8);
            let stat = std.fs.stat(path);
            let bytes = std.fs.read_bytes(path);
            let files = std.fs.list(root);
            if stat.is_file && stat.len == 5 && bytes == "final".utf8 && files.len() == 1 {
                return 42;
            }
            return 0;
        }
        "#,
    )
    .unwrap();
    fs::write(
        root.join("files.json"),
        r#"{
            "dirs":{"sample.Project":"./project"},
            "writable":["sample.Project"],
            "namespace":["sample.Project"]
        }"#,
    )
    .unwrap();
    let result = invoke(
        root,
        &[
            "run",
            "--backend",
            "abc",
            "--engine",
            "interp",
            "--data-dir",
            "files",
            "--policy",
            "files.json",
            "sample.es",
        ],
    );
    assert_eq!(result["result"], 42);
    assert_eq!(fs::read(root.join("project/report.txt")).unwrap(), b"final");
}

fn memory_store(root: &Path) {
    fs::write(
        root.join("memory.es"),
        r#"
import std.memory.{MemoryRegion, Store};
        type Session = { id: string, messages: Array<string>, label: string, active: bool };
        alias Schema = MemoryRegion<{ Selected: Store<string, Session>, Numbers: Store<i32, i32> }>;
        let Data = std.memory.region<Schema>(stable_id = "abc-test", store = "sessions");
        flow map_and_store(worker: (i32) -> i32 ![]) -> Array<i32> {
            return std.task.map_concurrent([19, 21], (n: i32) => {
                Data.Numbers.put(n, n);
                return worker(n);
            });
        }
        flow main(args: Array<string>) -> i32 {
            let first = Session { id="one", messages=["a", "b"], label="first", active=true };
            let next = Session { id="two", messages=["recent"], label="second", active=false };
            Data.Selected.insert("workspace", first);
            let before = Data.Selected.get("workspace");
            Data.Selected.put("workspace", next);
            let after = Data.Selected.get("workspace");
            let values = map_and_store(n => n + 1);
            if before == Some(first) && after == Some(next)
                && Data.Numbers.get(19) == Some(19) && Data.Numbers.get(21) == Some(21) {
                return values.get(0).unwrap() + values.get(1).unwrap();
            }
            return 0;
        }
        "#,
    )
    .unwrap();
    fs::write(root.join("memory.json"), r#"{"memory_backend":"sqlite"}"#).unwrap();
    let result = invoke(
        root,
        &[
            "run",
            "--backend",
            "abc",
            "--engine",
            "interp",
            "--data-dir",
            "storage",
            "--policy",
            "memory.json",
            "memory.es",
        ],
    );
    assert_eq!(result["result"], 42);
    assert!(root.join("storage/etas-memory.sqlite3").is_file());
}

fn console_dialogue(root: &Path) {
    fs::write(
        root.join("dialogue.es"),
        r#"
        import std.io.{print, read_line};
        flow main(args: Array<string>) -> i32 {
            print("> ");
            let line = read_line();
            print(line);
            return 0;
        }
        "#,
    )
    .unwrap();
    fs::write(root.join("input"), "你好\n").unwrap();
    fs::write(
        root.join("console.json"),
        r#"{"console":true,"retain_console_io":true,"clock":false}"#,
    )
    .unwrap();
    let output = command(root)
        .args([
            "--quiet",
            "run",
            "--backend",
            "abc",
            "--engine",
            "interp",
            "--data-dir",
            "dialogue",
            "--policy",
            "console.json",
            "dialogue.es",
        ])
        .stdin(fs::File::open(root.join("input")).unwrap())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, "> 你好\n".as_bytes());
}

fn bounded_channel_signal(root: &Path) {
    fs::write(
        root.join("signal.es"),
        r#"
        import std.task.{run,start,await,Scheduler};
        import std.task.channel.{Channel,ChannelOps,Sender,Receiver};
        type Signal = { owner: Scheduler, tx: Sender<unit>, rx: Receiver<unit> };
        impl Signal {
            public flow new(owner: Scheduler) -> Signal {
                let channels: ![ChannelOps => []] = Channel::handlers(owner);
                let (tx,rx) = handle { Channel::bounded<unit>(1).unwrap() } with channels;
                return Signal { owner, tx, rx };
            }
            public flow notify(self) -> unit {
                let channels: ![ChannelOps => []] = Channel::handlers(self.owner);
                let sent = handle { self.tx.try_send(()) } with channels;
            }
            public flow wait(self) -> unit {
                let channels: ![ChannelOps => []] = Channel::handlers(self.owner);
                handle { self.rx.recv().unwrap().unwrap() } with channels
            }
        }
        flow main(args: Array<string>) -> i32 {
            return run((owner: Scheduler) => {
                let ready = Signal::new(owner);
                let child = start(() => { ready.notify(); return 42; });
                ready.wait();
                return await(child);
            });
        }
        "#,
    )
    .unwrap();
    let result = invoke(
        root,
        &[
            "run",
            "--backend",
            "abc",
            "--engine",
            "interp",
            "-O2",
            "signal.es",
        ],
    );
    assert_eq!(result["result"], 42);
    assert_eq!(result["status"], "Quiescent");
}

fn unicode_iterator_chain(root: &Path) {
    fs::write(
        root.join("text.es"),
        r#"
        import std.text.{chars, char_count, from_char, trim};
        flow main(args: Array<string>) -> i32 {
            let input = trim(args[0]);
            let selected = chars(input).skip(1).take(3)
                .filter(ch => ch != 'x').map(ch => from_char(ch)).collect();
            let last = match selected.iter().last() { Some(s) => s, None() => "" };
            if char_count(input) == 5 && chars(input).all(ch => !ch.is_whitespace())
                && selected.len() == 2 && selected[0] == "中" && last == "🙂" {
                return 42;
            }
            return 0;
        }
        "#,
    )
    .unwrap();
    let input = "\u{3000}é中x🙂b\u{00a0}";
    let reference = invoke(root, &["run", "text.es", "--args", input]);
    let result = invoke(
        root,
        &[
            "run",
            "--backend",
            "abc",
            "--engine",
            "interp",
            "-O2",
            "text.es",
            "--args",
            input,
        ],
    );
    assert_eq!(reference["value"]["value"], "42");
    assert_eq!(result["value"], reference["value"]);
}

fn wait_for_timer(root: &Path) {
    fs::write(
        root.join("timer.es"),
        r#"
        import std.runtime.time.{Duration, TimeError};
        flow main(args: Array<string>) -> i32 ![Error<TimeError>] {
            perform std.effects.Clock::sleep(Duration { millis= 2000 });
            return 42;
        }
    "#,
    )
    .unwrap();
    let completed = invoke(
        root,
        &[
            "run",
            "--backend",
            "abc",
            "--engine",
            "interp",
            "--data-dir",
            "timer",
            "--profile-out",
            "timer.json",
            "--abc-report-out",
            "execution.json",
            "timer.es",
        ],
    );
    let profile: Value =
        serde_json::from_slice(&fs::read(root.join("timer.json")).unwrap()).unwrap();
    let report: Value =
        serde_json::from_slice(&fs::read(root.join("execution.json")).unwrap()).unwrap();
    assert_eq!(profile["status"], "ok");
    assert_eq!(report["procedure_id"], completed["procedure_id"]);
    assert_eq!(report["status"], "Quiescent");
    assert_eq!(report["model_calls"], 0);
    assert_eq!(completed["result"], 42);
}

#[test]
fn abc_options_are_explicit_and_do_not_redirect_the_default_backend() {
    use clap::Parser;
    use etas_cli::args::{CliArgs, Command};
    let normal = CliArgs::try_parse_from(["etas", "run", "main.es"]).unwrap();
    let Command::Run(run) = normal.command else {
        panic!()
    };
    assert!(run.abc.backend.is_none());
    let resume = CliArgs::try_parse_from([
        "etas",
        "resume",
        "--backend",
        "abc",
        "--engine",
        "auto",
        "--policy",
        "policy.json",
        "--data-dir",
        "state",
        "abc123",
    ])
    .unwrap();
    let Command::Resume(resume) = resume.command else {
        panic!()
    };
    assert_eq!(resume.checkpoint_id, "abc123");
    assert_eq!(resume.abc.policy.as_deref(), Some(Path::new("policy.json")));
    let mut stdout = vec![];
    let mut stderr = vec![];
    let exit = etas_cli::run_with(
        [
            "etas",
            "--format",
            "json",
            "run",
            "--backend",
            "abc",
            "--dry-run",
        ],
        &mut stdout,
        &mut stderr,
    );
    assert_eq!(exit, 2);
    let failure: Value = serde_json::from_slice(&stderr).unwrap();
    assert_eq!(failure["diagnostics"][0]["code"], "EABC_USAGE");
    assert!(
        failure["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains("--dry-run")
    );
    stderr.clear();
    let exit = etas_cli::run_with(
        [
            "etas",
            "--format",
            "jsonl",
            "exec",
            "--backend",
            "abc",
            "missing.abc",
        ],
        &mut stdout,
        &mut stderr,
    );
    assert_eq!(exit, 3);
    let failure: Value = serde_json::from_slice(&stderr).unwrap();
    assert_eq!(failure["diagnostic"]["code"], "EABC_LOAD");
    assert_eq!(failure["diagnostic"]["pass"], "load");
}

#[test]
#[cfg(feature = "cli-pkg")]
fn abc_test_target_settles_each_private_test_and_redacts_failure_payloads() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("assertions.es"),
        r#"import std.test.{assert_true, assert_eq, fail};
@test flow fails() -> unit { fail("private-marker"); }
@test flow passes() -> unit { assert_true(true); assert_eq(1, 1); }
"#,
    )
    .unwrap();
    let list = invoke(
        root,
        &["test", "--backend", "abc", "--list", "assertions.es"],
    );
    assert_eq!(list["failed"], 0);
    assert_eq!(list["tests"][0]["status"], "listed");
    let report = expect_exit(
        root,
        &["test", "--backend", "abc", "--volatile", "assertions.es"],
        3,
    );
    assert_eq!(report["failed"], 1);
    assert_eq!(report["tests"][0]["name"], "fails");
    assert_eq!(report["tests"][0]["status"], "FAILED");
    assert_eq!(report["tests"][1]["status"], "ok");
    assert!(!report.to_string().contains("private-marker"));
}

#[test]
#[cfg(feature = "cli-pkg")]
fn abc_test_target_reports_denied_grants_and_runs_the_next_entry() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("permissions.es"),
        r#"module permissions;
@test flow denied() -> unit { std.io.println("private-marker"); }
@test flow later() -> unit { return; }
"#,
    )
    .unwrap();
    let output = command(root)
        .args([
            "--format",
            "json",
            "test",
            "--backend",
            "abc",
            "--volatile",
            "permissions.es",
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(!stderr.contains("private-marker"));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["failed"], 1, "{report}");
    let denied = &report["tests"][0];
    assert_eq!(denied["name"], "permissions.denied");
    assert_eq!(denied["status"], "FAILED");
    assert!(
        denied["site"]
            .as_str()
            .unwrap()
            .contains("permissions.es:2:")
    );
    assert_eq!(
        denied["reason"],
        "ABC Console requires --policy console=true"
    );
    assert_eq!(report["tests"][1]["name"], "permissions.later");
    assert_eq!(report["tests"][1]["status"], "ok");
    assert!(!report.to_string().contains("private-marker"));
}
