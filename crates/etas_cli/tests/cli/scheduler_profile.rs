use super::*;

#[test]
fn repeated_mutable_agent_dispatch_performs_no_idle_maintenance() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/scheduler_dispatch");
    let root = copy_project_fixture("dispatch-profile", &example);
    let report = root.join("profile.json");
    let (code, out, err) = run_process_with_command(
        source_cli_command(),
        [
            "--no-config",
            "--profile-out",
            path(&report),
            "run",
            path(&root),
            "--flow",
            "main",
            "--allow-effects",
        ],
        "",
    );
    assert_eq!(code, 0, "{out}\n{err}");
    assert_eq!(
        out.lines()
            .filter(|line| line.parse::<u64>().is_ok())
            .count(),
        8
    );
    let profile: serde_json::Value = serde_json::from_slice(&fs::read(report).unwrap()).unwrap();
    let count = |name| {
        profile["counters"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .and_then(|c| c["value"].as_u64())
            .unwrap()
    };
    assert!(count("scheduler.ready_selection.calls") >= 8000);
    assert!(count("scheduler.machine_poll.calls") >= 8000);
    assert_eq!(count("scheduler.peak_live_tasks"), 2);
    assert_eq!(count("scheduler.maintenance.calls"), 0);
    assert_eq!(count("scheduler.maintenance.total_ns"), 0);
}

#[cfg(target_os = "linux")]
#[test]
fn resident_counter_releases_completed_calls_while_spooling_its_trace() {
    use std::io::{BufRead, BufReader};
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/scheduler_dispatch");
    let root = copy_project_fixture("resident-counter", &example);
    fs::write(
        root.join("src/app/main.es"),
        r#"
module app.main;
import std.task.scheduler.SchedulerHandle;
agent Counter = { n: usize };
impl Counter { flow bump(var self) -> unit { self.n = self.n + 1; } }
public flow main(args: Array<string>) -> i32 {
    let counter = Counter { n = 0 };
    return std.task.run((scheduler: SchedulerHandle) => {
        var batch: usize = 0;
        while batch < 2 {
            var i: usize = 0;
            while i < 8000 { counter.bump(); i = i + 1; }
            std.io.println("sample");
            let gate = std.io.read_line();
            batch = batch + 1;
        }
        return 0;
    });
}
"#,
    )
    .unwrap();
    let trace = root.join("trace.json");
    let mut child = source_cli_command()
        .args([
            "--no-config",
            "--format",
            "jsonl",
            "run",
            path(&root),
            "--allow-effects",
            "--trace-out",
            path(&trace),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut samples = Vec::new();
    for _ in 0..2 {
        assert_eq!(lines.next().unwrap().unwrap(), "sample");
        let status = fs::read_to_string(format!("/proc/{}/status", child.id())).unwrap();
        let rss_kib: usize = status
            .lines()
            .find_map(|line| line.strip_prefix("VmRSS:"))
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        samples.push(rss_kib);
        writeln!(child.stdin.as_mut().unwrap()).unwrap();
    }
    let result: serde_json::Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    assert!(child.wait().unwrap().success());
    // Allow allocator noise. The original counter grew by ~148 MiB in this interval.
    assert!(
        samples[1].saturating_sub(samples[0]) < 32 * 1024,
        "VmRSS in KiB: {samples:?}"
    );
    let trace: serde_json::Value = serde_json::from_reader(fs::File::open(trace).unwrap()).unwrap();
    let events = trace["events"].as_array().unwrap().len();
    assert!(events > 100_000);
    assert_eq!(result["events"].as_u64(), Some(events as u64));
}
