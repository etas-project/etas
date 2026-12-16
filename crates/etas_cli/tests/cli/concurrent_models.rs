use super::*;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader},
    net::TcpStream,
    process::Child,
    sync::mpsc,
};

const APP: &str = r#"
module app.main;
import std.io.{println, read_line};
import std.task.{run, start, await, Scheduler};
tool observed() -> string ![] { return "A-tool-result"; }
agent Writer = {};
impl Writer {
    @tools([observed])
    public flow ask(self, text: string, model_id: string) -> string {
        return perform infer<string>(Prompt::new().assistant(text), model = model_id);
    }
}
flow main(args: Array<string>) -> i32 {
    let writer = Writer {};
    return run((scheduler: Scheduler) => {
        let a = start(() => { println(writer.ask("A", args[0])); });
        // The test enters B's model only after A reaches the provider.
        let next = std.text.trim(read_line());
        let b = start(() => { println(writer.ask("B", next)); });
        await(b);
        await(a);
        return 0;
    });
}
flow denied(args: Array<string>) -> i32 {
    println((Writer {}).ask("denied", args[0]));
    return 0;
}
"#;

fn next_request(listener: &TcpListener, app: &mut Child) -> (TcpStream, Value) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        match listener.accept() {
            Ok((mut connection, _)) => {
                let raw = read_http_request(&mut connection);
                let (_, body) = raw.split_once("\r\n\r\n").unwrap();
                return (connection, serde_json::from_str(body).unwrap());
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(
                    app.try_wait().unwrap().is_none(),
                    "CLI exited before the model request"
                );
                assert!(Instant::now() < deadline, "model request timed out");
                thread::sleep(Duration::from_millis(5));
            }
            Err(e) => panic!("mock provider: {e}"),
        }
    }
}

fn reply(stream: &mut TcpStream, reason: &str, message: Value) {
    write_http_json_response(
        stream,
        &json!({
            "choices": [{"finish_reason":reason,"message":message}],
            "usage":{"prompt_tokens":2,"completion_tokens":1}
        })
        .to_string(),
    );
}

#[cfg(unix)]
fn waiting_models(app: &Child) -> Vec<u64> {
    let output = source_cli_command()
        .arg("debug")
        .arg(app.id().to_string())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let snapshot: Value = serde_json::from_slice(&output.stdout).unwrap();
    let tasks = snapshot["tasks"].as_array().unwrap();
    assert!(snapshot["root"]["state"].is_string(), "{snapshot}");
    assert!(snapshot["ready_queue"].is_array(), "{snapshot}");
    snapshot["host_operations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|op| op["kind"] == "model")
        .map(|op| {
            let task = tasks.iter().find(|t| t["id"] == op["task"]).unwrap();
            assert_eq!(task["state"], "waiting", "{snapshot}");
            assert_eq!(
                task["reason"],
                json!({"kind":"host","target":op["id"]}),
                "{snapshot}"
            );
            op["id"].as_u64().unwrap()
        })
        .collect()
}

#[test]
fn one_host_completes_b_while_a_waits_and_keeps_a_for_the_tool_round() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = mock_server_base_url(listener.local_addr().unwrap(), "/v1");
    let root = package_fixture(
        "concurrent-models",
        &[
            (
                "etas.toml",
                &format!(
                    r#"
[package]
name = "concurrent-models"
version = "0.1.0"
[[bin]]
name = "app"
module = "app.main"
flow = "main"
[runtime]
default_profile = "mock"
[runtime.profiles.mock.model]
adapter = "openai"
model = "model-a"
allowed_models = ["model-a", "model-b"]
base_url = {url:?}
allow_private = true
[runtime.profiles.mock.policy]
mode = "local-static"
rules = ["agentic=allow", "model=allow", "tool=allow", "console=allow"]
"#
                ),
            ),
            ("src/app/main.es", APP),
        ],
    );
    let command = || {
        let mut cmd = source_cli_command();
        remove_legacy_runtime_host_env(&mut cmd);
        cmd.env("NO_PROXY", "127.0.0.1")
            .env("no_proxy", "127.0.0.1")
            .current_dir(&root)
            .args(["--no-config", "run", "."]);
        cmd
    };
    let mut app = command()
        .args(["--args", "model-a"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = app.stdout.take().unwrap();
    let (published, output) = mpsc::channel();
    let reader = thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            published.send(line.unwrap()).unwrap();
        }
    });
    let (mut a, first) = next_request(&listener, &mut app);
    assert_eq!(first["model"], "model-a");
    writeln!(app.stdin.take().unwrap(), "model-b").unwrap();
    let (mut b, second) = next_request(&listener, &mut app);
    assert_eq!(second["model"], "model-b");
    #[cfg(unix)]
    let held = {
        let models = waiting_models(&app);
        assert_eq!(models.len(), 2);
        assert_ne!(models[0], models[1]);
        models
    };
    reply(
        &mut b,
        "stop",
        json!({"role":"assistant","content":"B finished"}),
    );
    assert_eq!(
        output.recv_timeout(Duration::from_secs(15)).unwrap(),
        "B finished"
    );

    #[cfg(unix)]
    {
        let remaining = waiting_models(&app);
        assert_eq!(remaining.len(), 1);
        assert!(held.contains(&remaining[0]));
    }

    reply(
        &mut a,
        "tool_calls",
        json!({"role":"assistant", "content":null,
        "tool_calls":[{"id":"a-1","type":"function","function":{"name":"observed","arguments":"{}"}}]}),
    );
    let (mut a2, followup) = next_request(&listener, &mut app);
    assert_eq!(followup["model"], "model-a");
    assert!(
        followup["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["role"] == "tool"
                && m["tool_call_id"] == "a-1"
                && m["content"].as_str().unwrap().contains("A-tool-result")),
        "{followup}"
    );
    reply(
        &mut a2,
        "stop",
        json!({"role":"assistant","content":"A finished"}),
    );
    assert_eq!(
        output.recv_timeout(Duration::from_secs(15)).unwrap(),
        "A finished"
    );
    assert!(app.wait().unwrap().success());
    reader.join().unwrap();

    let rejected = command()
        .args(["--flow", "denied", "--args", "other-model"])
        .output()
        .unwrap();
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr).contains("model 'other-model' is not authorized"),
        "{rejected:?}"
    );
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}
