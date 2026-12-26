use super::*;

const MANIFEST: &str = r#"[package]
name = "test-entries"
version = "0.1.0"
edition = "2026"
[source]
root = "src"
"#;

fn run<const N: usize>(args: [&str; N]) -> (i32, String, String) {
    run_process_with_command(legacy_cli_command(), args, "")
}

#[test]
fn test_target_discovers_resolved_items_once_including_private_module_parts() {
    let root = package_fixture(
        "test-target",
        &[
            ("etas.toml", MANIFEST),
            (
                "src/app/core.es",
                "module app.core; flow helper() -> unit { return; } @test public flow beta() -> unit { helper(); }",
            ),
            (
                "src/app/api.es",
                "module app.api; public import app.core.beta;",
            ),
            (
                "tests/app/core/part.es",
                "module app.core; @test flow alpha() -> unit { helper(); }",
            ),
            (
                "tests/demo/checks.es",
                "module demo.checks; @test flow gamma() -> unit { return; }",
            ),
        ],
    );
    let (code, out, err) = run(["test", "--list", path(&root)]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert_eq!(
        out.lines().collect::<Vec<_>>(),
        ["app.core.alpha", "app.core.beta", "demo.checks.gamma"]
    );
    let (code, out, err) = run(["test", "--filter", "core.alpha", path(&root)]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(
        out.contains("app.core.alpha ... ok") && !out.contains("beta"),
        "{out}"
    );
}

#[test]
fn test_root_checks_relative_paths_and_is_excluded_from_production() {
    let root = package_fixture(
        "test-paths",
        &[
            ("etas.toml", MANIFEST),
            (
                "src/app/main.es",
                "module app.main; flow main(args: Array<string>) -> i32 { return 0; }",
            ),
            (
                "tests/demo/checks.es",
                "module demo.wrong; @test flow alpha() -> unit { return; }",
            ),
        ],
    );
    let (code, out, err) = run(["check", "--all", path(&root)]);
    assert_eq!(code, 0, "{out}\n{err}");
    let (code, out, err) = run(["test", "--list", path(&root)]);
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("expected `demo.checks`"), "{err}");
}

#[test]
fn test_failure_is_private_and_does_not_poison_next_scope() {
    let input = fixture(
        "throwing-test",
        r#"
type Unexpected = {message:string};
@test flow failure() -> unit {
    perform Error<Unexpected>::raise(Unexpected {message="private-marker"});
}
@test flow later() { return; }
"#,
    );
    let (code, out, err) = run(["test", "--list", path(&input)]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert_eq!(out, "failure\nlater\n");
    let (code, out, err) = run(["test", path(&input)]);
    assert_eq!(code, 3, "{out}\n{err}");
    assert!(
        out.contains("failure ... FAILED") && out.contains(":4:5") && out.contains("later ... ok"),
        "{out}"
    );
    assert!(!format!("{out}{err}").contains("private-marker"));
}

#[test]
fn json_codec_checks_callback_effects_and_captures_at_construction() {
    for (body, expected) in [
        (
            "return Ok(from_i64(n + previous));",
            "JsonCodec callbacks cannot capture mutable bindings",
        ),
        (
            r#"let observed = handle std.env.platform() with {
                Env::platform() => { resume Platform { os= "fixture", arch= "fixture" }; },
            };
            return Ok(from_i64(n));"#,
            "including handled actions",
        ),
    ] {
        let source = format!(
            r#"import std.json.{{JsonView, JsonCodec, from_i64}};
import std.effects.Env;
import std.env.Platform;
flow main(args: Array<string>) -> i32 {{
    var previous: i64 = 123;
    let codec = JsonCodec<i64> {{
        write= (n: i64) => {{ {body} }},
        read= (doc: JsonView) => {{ return doc.as_i64(); }},
    }};
    return 0;
}}
"#
        );
        let input = fixture("json-codec-invalid", &source);
        let output = source_cli_command()
            .args(["--no-config", "check", path(&input)])
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{err}");
        assert!(err.contains(expected), "{err}");
    }
}
