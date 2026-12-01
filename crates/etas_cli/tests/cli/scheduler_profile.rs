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
