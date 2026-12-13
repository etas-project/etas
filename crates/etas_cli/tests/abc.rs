#![cfg(feature = "abc")]

use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn invoke(root: &Path, args: &[&str]) -> Value {
    expect_exit(root, args, 0)
}

fn expect_exit(root: &Path, args: &[&str], code: i32) -> Value {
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
    let output = Command::new(binary)
        .env("XDG_STATE_HOME", root.join("xdg"))
        .current_dir(root)
        .args([
            "--no-config",
            "--std-provider",
            provider,
            "--format",
            "json",
        ])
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
        unicode_iterator_chain(root);
        resume_timer(root);
    }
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

fn resume_timer(root: &Path) {
    fs::write(
        root.join("timer.es"),
        r#"
        import std.runtime.time.{Duration, TimeError};
        flow main(args: Array<string>) -> i32 ![Error<TimeError>] {
            perform std.effects.Clock.sleep(Duration { millis= 2000 });
            return 42;
        }
    "#,
    )
    .unwrap();
    let pending = expect_exit(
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
            "pending.json",
            "timer.es",
        ],
        5,
    );
    assert_eq!(pending["status"], "Waiting");
    let profile: Value =
        serde_json::from_slice(&fs::read(root.join("pending.json")).unwrap()).unwrap();
    assert_eq!(profile["status"], "waiting");
    assert!(pending["deadline_ns"].is_number());
    fs::remove_file(root.join("timer.es")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2050));
    let completed = invoke(
        root,
        &[
            "resume",
            "--backend",
            "abc",
            "--engine",
            "interp",
            "--data-dir",
            "timer",
            pending["procedure_id"].as_str().unwrap(),
        ],
    );
    assert_eq!(completed["procedure_id"], pending["procedure_id"]);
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
