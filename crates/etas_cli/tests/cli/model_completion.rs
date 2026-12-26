use super::*;

fn project(url: &str) -> PathBuf {
    package_fixture(
        "model-completion",
        &[
            (
                "etas.toml",
                &format!(
                    r#"
[package]
name = "model-completion"
version = "0.1.0"
[source]
root = "src"
[[bin]]
name = "app"
module = "app.main"
flow = "main"
[runtime]
default_profile = "mock"
[runtime.profiles.mock.model]
adapter = "omlx-openai"
model = "mock"
base_url = {url:?}
[runtime.profiles.mock.policy]
mode = "local-static"
rules = ["model=allow", "agentic=allow", "tool=allow", "console=allow"]
"#
                ),
            ),
            (
                "src/app/main.es",
                r#"
module app.main;
import std.io.println;
tool echo(value: string) -> string ![] { return value; }
@tools([echo])
agent Planner() -> string ![] { return perform infer(Prompt::new()); }
agent Child(input: string) -> string ![] { return perform infer(Prompt::new().user(Public(input))); }
public flow main(args: Array<string>) -> i32 ![Agentic, Error<IOError>] {
    let plan = Planner::run();
    println("NEXT STAGE");
    println(Child::run(plan));
    return 0;
}
public flow single(args: Array<string>) -> i32 ![Agentic, Error<IOError>] {
    println(Planner::run());
    return 0;
}
"#,
            ),
        ],
    )
}

struct ReplyRun {
    code: i32,
    stdout: String,
    stderr: String,
    requests: Vec<serde_json::Value>,
    report: serde_json::Value,
}

fn run_reply(reply: serde_json::Value, flow: &str) -> ReplyRun {
    let (url, server) = typed_output::server(vec![
        reply,
        serde_json::json!({"choices":[{"finish_reason":"stop","message":{"role":"assistant","content":"child ran"}}],"usage":{"prompt_tokens":1,"completion_tokens":1}}),
    ]);
    let root = project(&url);
    let trace = root.join("trace.json");
    let mut command = crate::legacy_cli_command();
    remove_legacy_runtime_host_env(&mut command);
    let (code, stdout, stderr) = run_process_with_command(
        command,
        [
            "run",
            path(&root),
            "--flow",
            flow,
            "--trace-out",
            path(&trace),
        ],
        "",
    );
    shutdown_mock_server(&url);
    let requests = server.join().unwrap();
    let report = serde_json::from_slice(&fs::read(trace).unwrap()).unwrap();
    ReplyRun {
        code,
        stdout,
        stderr,
        requests,
        report,
    }
}

#[test]
fn openai_null_optional_tool_fields_return_text_with_native_tools_enabled() {
    let _guard = lock_model_cli_e2e();
    let ReplyRun {
        code,
        stdout,
        stderr,
        requests,
        report,
    } = run_reply(
        serde_json::json!({
            "choices":[{"finish_reason":"stop","message":{"role":"assistant","content":"finished","tool_calls":null,"function_call":null}}],
            "usage":{"prompt_tokens":10,"completion_tokens":4,"prompt_tokens_details":{"cached_tokens":6},"provider_text":"private-provider-text"},
        }),
        "single",
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert_eq!(stdout, "finished\n");
    assert!(stderr.is_empty(), "{stderr}");
    assert_eq!(requests.len(), 1);
    let metrics = &report["model_metrics"];
    assert_eq!(metrics["schema"], "etas.native-model-metrics.v1");
    let invocation = &metrics["invocations"][0];
    assert_eq!(
        invocation["provider_usage"]["prompt_tokens_details"]["cached_tokens"],
        6
    );
    assert_eq!(invocation["usage"]["output_tokens"], 4);
    assert_eq!(invocation["http_status"], 200);
    assert_eq!(invocation["succeeded"], true);
    let body = requests[0].to_string();
    assert_eq!(invocation["request_bytes"], body.len());
    assert_eq!(
        invocation["request_fingerprint"],
        blake3::hash(body.as_bytes()).to_hex().as_str()
    );
    assert!(!metrics.to_string().contains("private-provider-text"));
    let events = report["events"].as_array().unwrap();
    let started = events
        .iter()
        .find(|e| e["request_kind"] == "model")
        .unwrap();
    let finished = events
        .iter()
        .find(|e| e["kind"] == "host_request_finished" && e["id"] == started["id"])
        .unwrap();
    let timing = &finished["model_timing"];
    let attempts = timing["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    let attempt = &attempts[0];
    let offsets = [
        &attempt["started_us"],
        &attempt["send_started_us"],
        &attempt["headers_us"],
        &attempt["first_body_us"],
        &attempt["body_complete_us"],
        &attempt["finished_us"],
        &timing["decode_started_us"],
        &timing["decode_finished_us"],
        &timing["host_ready_us"],
        &timing["completion_dispatched_us"],
        &finished["duration_micros"],
    ]
    .map(|us| us.as_u64().unwrap());
    assert!(offsets.is_sorted(), "{offsets:?}");
}

#[test]
fn openai_incomplete_completion_never_executes_the_next_stage_or_repairs() {
    let _guard = lock_model_cli_e2e();
    for message in [
        serde_json::json!({"role":"assistant","content":"[\"delegate\",\"Read context.txt\"]","reasoning_content":"SYNTHETIC_PRIVATE_REASONING"}),
        serde_json::json!({"role":"assistant","content":""}),
        serde_json::json!({"role":"assistant","content":null,"tool_calls":[{"id":"partial","type":"function","function":{"name":"echo","arguments":"{\"value\":"}}]}),
    ] {
        let ReplyRun {
            code,
            stdout,
            stderr,
            requests,
            report,
        } = run_reply(
            serde_json::json!({
                "choices":[{"finish_reason":"length","message":message}],
                "usage":{"prompt_tokens":10,"completion_tokens":4,"total_tokens":14},
            }),
            "main",
        );
        assert_eq!(code, 3, "{stdout}\n{stderr}");
        assert!(stderr.contains("IncompleteResponse"), "{stderr}");
        assert!(stdout.is_empty(), "{stdout}");
        assert_eq!(requests.len(), 1, "incomplete response advanced/retried");
        let metric = &report["model_metrics"]["invocations"][0];
        assert_eq!(metric["error_code"], "IncompleteResponse");
        assert_eq!(metric["provider_usage"]["total_tokens"], 14);
        assert_eq!(metric["succeeded"], false);
        assert!(
            !serde_json::to_string(&report)
                .unwrap()
                .contains("SYNTHETIC_PRIVATE_REASONING")
        );
    }
}

#[test]
fn openai_missing_unknown_and_filtered_statuses_do_not_run_followup() {
    let _guard = lock_model_cli_e2e();
    for (reason, code_name) in [
        (None, "InvalidResponse"),
        (Some(serde_json::Value::Null), "InvalidResponse"),
        (
            Some(serde_json::json!("PRIVATE_UNKNOWN_REASON")),
            "InvalidResponse",
        ),
        (
            Some(serde_json::json!("content_filter")),
            "ProviderRejected",
        ),
    ] {
        let mut choice = serde_json::json!({"message":{"role":"assistant","content":"valid text"}});
        if let Some(reason) = reason {
            choice["finish_reason"] = reason;
        }
        let ReplyRun {
            code,
            stdout,
            stderr,
            requests,
            report,
        } = run_reply(
            serde_json::json!({
                "choices":[choice],"usage":{"prompt_tokens":10,"completion_tokens":4}
            }),
            "main",
        );
        assert_eq!(code, 3, "{stdout}\n{stderr}");
        assert!(stderr.contains(code_name), "{stderr}");
        assert!(stdout.is_empty());
        assert_eq!(requests.len(), 1);
        assert!(
            !serde_json::to_string(&report)
                .unwrap()
                .contains("PRIVATE_UNKNOWN_REASON")
        );
    }
}

#[test]
fn source_sdk_returns_model_failure_details_and_continues_after_a_completed_tool() {
    use serde_json::json;
    let _guard = lock_model_cli_e2e();
    let usage = json!({"prompt_tokens": 10, "completion_tokens": 1});
    let (url, server) = typed_output::server_with_status(vec![
        (402, json!({"error":{"message":"PRIVATE_PROVIDER_BODY"}})),
        (
            200,
            json!({"choices":[{"finish_reason":"tool_calls","message":{"role":"assistant","content":null,
            "tool_calls":[{"type":"function","id":"observed-call","function":{"name":"observed","arguments":"{}"}}]}}],"usage":usage}),
        ),
        (200, json!({"choices":[], "usage":usage})),
        (
            200,
            json!({"choices":[{"finish_reason":"stop","message":{"role":"assistant","content":"recovered"}}],"usage":usage}),
        ),
    ]);
    let root = project(&url);
    fs::write(
        root.join("src/app/main.es"),
        r#"
module app.main;
import std.agent.{ModelFailure, try_infer};
import std.io.println;
tool observed() -> string ![Console, Error<IOError>] { println("tool ran"); return "observed"; }
agent Writer = {};
impl Writer {
    @tools([observed])
    public flow ask(self, question: string) -> Result<string, ModelFailure> {
        return try_infer(() => perform infer<string>(Prompt::new().assistant(question)));
    }
}
flow show(outcome: Result<string, ModelFailure>) -> unit {
    match outcome {
        Err(error) => {
            println(error.category);
            match error.http_status {
                Some(status) => { println(std.text.from_u16(status)); },
                None() => {},
            };
            println(error.summary);
        },
        Ok(answer) => { println(answer); },
    };
}
flow main(args: Array<string>) -> i32 {
    let writer = Writer {};
    show(writer.ask("first"));
    show(writer.ask("second"));
    show(writer.ask("third"));
    return 0;
}
"#,
    )
    .unwrap();
    let mut command = source_cli_command();
    remove_legacy_runtime_host_env(&mut command);
    command.env("NO_PROXY", "*");
    let (code, stdout, stderr) = run_process_with_command(
        command,
        ["--no-config", "run", path(&root), "--allow-effects"],
        "",
    );
    shutdown_mock_server(&url);
    let requests = server.join().unwrap();
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert_eq!(
        stdout,
        concat!(
            "http\n402\nThe model provider requires payment.\ntool ran\n",
            "invalid_response\n200\nThe model provider returned an invalid response.\nrecovered\n"
        )
    );
    assert!(!stderr.contains("PRIVATE_PROVIDER_BODY"));
    assert_eq!(requests.len(), 4);
    let messages = requests[2]["messages"].as_array().unwrap();
    assert!(
        messages
            .iter()
            .any(|message| message["role"] == "tool" && message["tool_call_id"] == "observed-call")
    );
}

#[test]
fn source_sdk_delivers_model_text_to_handler_before_final_response() {
    use std::io::{BufRead, BufReader};
    use std::sync::mpsc;

    let _guard = lock_model_cli_e2e();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let root = project(&url);
    fs::write(
        root.join("src/app/main.es"),
        r#"
module app.main;
import std.effects.ModelText;
import std.io.println;

agent Writer = {};
impl Writer {
    public flow ask(self) -> string {
        return perform infer<string>(Prompt::new().assistant("hello"));
    }
}
public flow main(args: Array<string>) -> i32 {
    let writer = Writer {};
    let answer = handle { writer.ask() } with {
        ModelText::delta(request_id, text) => {
            println("delta=" + text);
            resume ();
        },
    };
    println("final=" + answer);
    return 0;
}
"#,
    )
    .unwrap();
    let (seen, first_line) = mpsc::channel();
    let mut cmd = source_cli_command();
    remove_legacy_runtime_host_env(&mut cmd);
    let mut child = cmd
        .env("NO_PROXY", "127.0.0.1,localhost")
        .args(["run", path(&root), "--flow", "main"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let reader = thread::spawn(move || {
        let mut lines = Vec::new();
        for line in BufReader::new(stdout).lines() {
            let line = line.unwrap();
            if line == "delta=one" {
                let _ = seen.send(());
            }
            lines.push(line);
        }
        lines
    });
    listener.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut socket = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                if child.try_wait().unwrap().is_some() {
                    panic!(
                        "{}",
                        String::from_utf8_lossy(&child.wait_with_output().unwrap().stderr)
                    );
                }
                assert!(Instant::now() < deadline, "model request did not arrive");
                thread::sleep(Duration::from_millis(10));
            }
            Err(error) => panic!("{error}"),
        }
    };
    let request = read_http_request(&mut socket);
    let (_, body) = request.split_once("\r\n\r\n").unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(body).unwrap()["stream"],
        true
    );
    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"one\"}}]}\n\n").unwrap();
    let arrived = first_line.recv_timeout(Duration::from_secs(5)).is_ok();
    socket.write_all(b"data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\" two\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n").unwrap();
    drop(socket);
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        arrived,
        "first Handler invocation must run before the provider sends the rest"
    );
    assert_eq!(
        reader.join().unwrap(),
        ["delta=one", "delta= two", "final=one two"]
    );
}
