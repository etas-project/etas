use super::*;

#[cfg(target_os = "linux")]
#[test]
fn foreground_batch_uses_one_decision_for_exact_commands() {
    use std::{fs::File, io::Write, os::fd::FromRawFd};
    let project = package_fixture(
        "command-review",
        &[
            (
                "etas.toml",
                include_str!("../fixtures/command-review/etas.toml"),
            ),
            (
                "src/app.es",
                include_str!("../fixtures/command-review/src/app.es"),
            ),
        ],
    );
    for (answers, expected, requests) in [
        ("yes\nno\nno\n", "two,one\ndenied\ndenied\n", 2),
        ("no\n", "batch denied\n", 0),
    ] {
        let (mut master, mut slave) = (-1, -1);
        assert_eq!(
            unsafe {
                libc::openpty(
                    &mut master,
                    &mut slave,
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    std::ptr::null(),
                )
            },
            0
        );
        let mut master = unsafe { File::from_raw_fd(master) };
        let slave = unsafe { File::from_raw_fd(slave) };
        master.write_all(answers.as_bytes()).unwrap();
        let mut cli = source_cli_command();
        remove_legacy_runtime_host_env(&mut cli);
        let output = cli
            .current_dir(&project)
            .env("XDG_STATE_HOME", project.join("state"))
            .args([
                "--no-config",
                "run",
                ".",
                "--allow-effects",
                "--budget-time",
                "10s",
                "--trace-out",
                "report.json",
            ])
            .stdin(slave)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{stderr}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
        assert_eq!(
            stderr.matches("Type `yes` to approve:").count(),
            answers.lines().count()
        );
        let preview: serde_json::Value = serde_json::from_str(
            stderr
                .lines()
                .find_map(|line| line.strip_prefix("1. "))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(Path::new(preview["workspace"].as_str().unwrap()), project);
        assert_eq!(preview["region"], "app.Project");
        let report = read_profile_report(&project.join("report.json"));
        let events = report["events"].as_array().unwrap();
        let decision = events
            .iter()
            .find(|e| e["kind"] == "approval_requested")
            .unwrap();
        let calls: Vec<_> = events
            .iter()
            .filter(|e| e["request_kind"] == "command")
            .collect();
        assert_eq!(calls.len(), requests);
        let mut slots = Vec::new();
        for call in calls {
            let fields = call["payload"].as_array().unwrap();
            let field = |name| {
                fields.iter().find(|f| f["name"] == name).unwrap()["value"]["value"]
                    .as_str()
                    .unwrap()
            };
            assert_eq!(field("approval_batch"), decision["id"].to_string());
            slots.push(field("approval_item"));
        }
        slots.sort();
        if requests == 2 {
            assert_eq!(slots, ["0", "1"]);
        }
    }
}
