# Profiling scheduler work

Use the release CLI with its matching SDK. The dispatch benchmark makes 8,000
mutable calls to the same agent and prints elapsed milliseconds after each 1,000.
Run it once to warm the compiler cache. Run it again for timings, then collect a
separate scheduler profile.

```sh
etas --no-config run examples/scheduler_dispatch --flow main --allow-effects
etas --no-config --profile-out dispatch.json run examples/scheduler_dispatch --flow main --allow-effects
jq '.counters[] | select(.name | startswith("scheduler."))' dispatch.json
```

To measure the arithmetic separately from the cost of an agent call, run
`etas --no-config run examples/scheduler_dispatch --flow batched_updates --allow-effects`.
Each line times 100 agent calls. Each call performs 1,000 checked integer updates
and publishes one state version. Divide a line by 100 for milliseconds per
1,000 updates. Use this grouping only when readers may observe the result at the
end of each group. The `main` benchmark publishes a version after every update.

Use the same global flag with `exec` to profile a compiled application. A completed
run writes a bounded set of aggregate counters. A run with profiling disabled
takes no scheduler timing samples.

| Counter | Meaning |
| --- | --- |
| `scheduler.maintenance.{calls,total_ns,max_ns}` | Batches of pending closure, cancellation or drain work processed by the dispatcher. An empty queue contributes zero calls and zero elapsed time. |
| `scheduler.ready_selection.{calls,total_ns,max_ns}` | Attempts to choose a runnable task, including attempts that find the ready queue empty. |
| `scheduler.machine_poll.{calls,total_ns,max_ns}` | Time spent executing a scheduled Etas machine until it yields or completes. A dispatch can poll several checked programs. |
| `scheduler.{agent_reap,cancellation,handler_wake,host_drain,resource_drain}.{calls,total_ns,max_ns}` | Breakdown within maintenance. Handler inspection runs for the owners borrowing a cancelled request. |
| `scheduler.peak_live_tasks` | Maximum number of unfinished scheduled tasks during the run. Cached results for repeat awaits are excluded. |
| `scheduler.closed_agent_notifications` | Instance closure or final-request notifications delivered to the reaper. |
| `scheduler.cancellation_candidates` | Scheduled tasks matched by the scope IDs in Host cancellation notifications. |
| `scheduler.cancelled_handler_wakeups` | Parked handler owners woken to abandon a cancelled request. |
| `scheduler.native_resource_drains` | Native resource joins delivered to the Host reactor. |
| `scheduler.host_operation_drains` | Notifications delivered when a task's last outstanding Host operation finishes. |

The durations are monotonic elapsed time. The maximum exposes a long individual
operation that the total can hide. Host I/O waits, compilation and unscheduled
root execution are outside these three phases.

## Inspecting a live process

From a second terminal on the same Unix host, run the following command as the
user who started the Etas process. PID attachment is available during execution
of `run`, `exec`, and `resume`, including runs started without profiling.

```sh
etas debug "$ETAS_PID"
```

The command prints a JSON snapshot from one scheduler safe point. `root` describes
the entry task. `tasks` lists unfinished scheduled tasks with their scope, state,
and, when waiting, a reason and target ID where applicable. `ready_queue` lists task
IDs in queue order before policy selection and admission. For a `host` wait,
match the target ID to `host_operations[].id` to see its kind, such as `model`,
`console`, or `command`. Application data and model prompts are excluded.

Repeat the command to see which waits have cleared. The query wakes a parked
scheduler. If native code holds the coordinator away from a safe point for three
seconds the command reports a timeout. In Rust, keep `invocation.control()`
before executing the invocation and await `control.scheduler_snapshot()` while
the run future is being driven. The method returns `None` after execution ends.

For a stall in a live Linux application, collect user-mode CPU stacks during the
interaction. Keep the CLI executable and its symbols so the stacks resolve.

```sh
perf record -e cpu-clock:u -F 199 --call-graph dwarf -p "$ETAS_PID" -o etas.perf -- sleep 10
perf report -i etas.perf
```

When reporting a regression, include the CLI revision, workload size, batch
times from an unprofiled run and the scheduler counters from a profiled run.
Record which input or provider replies were held during a live sample.

## Event history in resident applications

Ordinary CLI runs count workflow events. JSONL summaries and checkpoint progress
use the number observed over the invocation. For the full ordered history, use
`--trace-out FILE` or `--format json`. Both stream events through a private
temporary file, so storage on disk grows with the requested trace. A forced
shutdown without a full-history output reports how many events were omitted.

Rust embedders that need the full in-memory history can use the default
`RunOptions`. To consume events incrementally, supply a `RunEventObserver`
whose `retain_in_result()` returns `false`. It still receives each event in
order. The final `RunResult.events` is empty in this mode.

Once a settled Host child scope releases its last handle, the Host retains its
operation evidence in batches and spills older batches to a private temporary
SQLite database. The database lasts for the invocation. Requesting a termination
report materializes the complete operation list for that subtree in memory.
