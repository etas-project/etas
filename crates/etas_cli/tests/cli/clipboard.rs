use super::*;

fn clipboard_project(expect: &str, grant: bool) -> PathBuf {
    let permission = if grant {
        "[runtime.profiles.local.clipboard]\nallow = [\"write_text\"]\n"
    } else {
        ""
    };
    package_fixture(
        "clipboard",
        &[
            (
                "etas.toml",
                &format!(
                    r#"[package]
name = "clipboard"
version = "0.1.0"
edition = "2026"
[source]
root = "src"
[[bin]]
name = "clipboard"
module = "app"
flow = "main"
[runtime]
default_profile = "local"
[runtime.profiles.local.policy]
mode = "local-static"
rules = ["clipboard=allow"]
{permission}
"#
                ),
            ),
            (
                "src/app.es",
                &format!(
                    r#"module app;
import std.host.clipboard.{{write_text, ClipboardError}};
public flow main(args: Array<string>) -> i32 {{
    return match write_text("clipboard-private-77\ttext\nUnicode: e\u{{301}} 中文\n") {{
        Err(ClipboardError.{expect}) => 0,
        _ => 1,
    }};
}}
"#
                ),
            ),
        ],
    )
}

fn run_clipboard(project: &Path) {
    for args in [["pkg", "lock", "."].as_slice(), &["run", "."]] {
        let mut command = source_cli_command();
        remove_legacy_runtime_host_env(&mut command);
        command
            .current_dir(project)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("XDG_RUNTIME_DIR")
            .args(["--no-config", "--format", "json"])
            .args(args);
        if args[0] == "run" {
            command.args(["--trace-out", "clipboard-trace.json"]);
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        if args[0] == "run" {
            let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(result["value"]["value"], "0", "{result}");
            assert!(!String::from_utf8_lossy(&output.stdout).contains("clipboard-private-77"));
            let trace = fs::read_to_string(project.join("clipboard-trace.json")).unwrap();
            assert!(!trace.contains("clipboard-private-77"));
        }
    }
}

#[test]
fn clipboard_write_requires_its_own_profile_grant() {
    run_clipboard(&clipboard_project("Denied", false));
}

#[cfg(target_os = "linux")]
#[test]
fn clipboard_write_on_a_headless_host_is_a_typed_unavailable_result() {
    run_clipboard(&clipboard_project("Unavailable", true));
}
