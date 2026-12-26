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

## Model request timing

For native OpenAI-compatible and Anthropic calls, a JSON execution report or
trace includes `model_metrics.invocations` in completion order. Match records
by `request_id`, including when requests overlap. Each record reports elapsed
milliseconds, request body bytes and BLAKE3 digest after stream options are
applied, HTTP status, token counts and numeric provider usage details. Missing
counts stay null. Tool calls include the tool name and a digest of the decoded
arguments. The metrics omit prompts, headers, output text and raw arguments.
Ordinary runs without a JSON report or trace skip observation. Collecting a
trace uses temporary disk space proportional to its events and model calls.

Capture a native model call with `etas run . --trace-out trace.json`. Each
`host_request_finished` event for a model has a `model_timing` object. Join
it to `host_request_started` using `id`. Offsets are monotonic microseconds
from that model dispatch. Subtract the offsets within one request.

```sh
jq '.events[] | select(.model_timing != null) | {id, duration_micros, model_timing}' trace.json
```

The native OpenAI-compatible and Anthropic adapters record each HTTP attempt
in order. Reached milestones are present even when a response fails to decode.
Unreached milestones are null. An empty body has no first-body timestamp.

| Interval | What the client observed |
| --- | --- |
| `started_us → send_started_us` | Endpoint resolution, HTTP client and request setup |
| `send_started_us → headers_us` | Sending the request and waiting until the HTTP client exposes the response headers |
| `headers_us → first_body_us` | Wait for the first nonempty body chunk |
| `first_body_us → body_complete_us` | Reading the rest of the body through EOF |
| `decode_started_us → decode_finished_us` | Provider JSON parsing and conversion to a model response |
| `decode_finished_us → host_ready_us` | Returning through the Host and the driver observing its future complete |
| `host_ready_us → completion_dispatched_us` | Waiting for the scheduler to start applying the completion |

Each attempt also has a `finished_us` offset. The gap before the next attempt
includes retry backoff. A custom Host can supply its own observations through
`OperationContext::model_timing`; a Host without HTTP instrumentation produces
an empty attempt list. These client-side measurements include local polling and
buffering. Timing the first generated token or separating remote queue time from
inference requires evidence from the provider.

## Compiled working set

On Linux, this benchmark starts a fresh release CLI for each sample. It compiles
two programs separately, leaves their first console read pending, and reads RSS
and anonymous resident memory from the executing process's `smaps_rollup`.
The second program adds 1,000 uncalled flows. Each sample also records time to
READY. Pass a baseline from a separate installed SDK to compare both on the
same machine.

```sh
python3 scripts/ci/benchmark_exec_memory.py --binary /path/to/current/bin/etas \
  --baseline /path/to/baseline/bin/etas --runs 5
```

## Inspecting memory

On Linux, sample a running process from a second shell, including while the
entry is loading or waiting for input. Use the PID visible in the same PID
namespace and a user with permission to read its procfs mappings.

```sh
etas debug "$ETAS_PID" --memory > memory-map.json
jq '.map.groups | map_values(.rss_bytes / 1048576)' memory-map.json
```

The `etas.memory-map.v1` JSON contains totals, groups, and individual mappings
with their names, address ranges, and permissions. All counters are in bytes.
RSS counts resident pages, PSS apportions shared pages, and virtual size includes
reserved address space. Anonymous and private-dirty counters describe pages
within a mapping and can overlap. The heap label covers the kernel's named
heap mapping. Allocators also use anonymous mappings. Sampling reads
`/proc/PID/smaps` from the debugger and requires no startup flags or scheduler
response.

To attribute startup allocations to Etas tables, opt in when launching the app.

```sh
etas exec app.etasrun --profile local --memory-profile-out startup-memory.json
# At the first input wait, in another terminal
jq '.stage, .process_bytes, .estimated_retained_bytes' startup-memory.json
```

`run`, `exec`, and `resume` publish `etas.memory-profile.v1` at two boundaries.
The first report marks availability of the checked program. The second replaces
it atomically when the entry plan is ready, before user code executes.
`process_bytes` contains Linux mapping totals sampled before object traversal
and is null for each phase on other systems. `estimated_retained_bytes` lists
application and SDK table estimates, including HIR, type and effect facts,
record and frame layouts, call arguments, ABI archive backing and linked receiver
slots. The two backing entries count allocated buffers and cells, excluding
heap objects referenced by decoded entries. Other rows use the Etas retained-size accounting model and deduplicate
shared storage within the row. Its hash-table and B-tree size formulas allow
for spare capacity and can substantially overestimate allocator usage.
Shared data can appear in several rows. Summing rows does not yield process RSS.

Execution snapshots omit symbol-indexed summary copies, call-argument solver
inputs, and invocation-equation history. Identical item and unit contracts use
the canonical item table. Solved callable behavior and capture bindings remain
available for native definition consumers.

HIR expression arenas keep common nodes inline and store uncommon large payloads
separately. Record fields remain inline, with optional constructor paths and
injection metadata stored separately. Authored and resolved paths share segments
when their names and source positions agree. Image decoding trims spare arena
capacity before execution; source locations and the serialized HIR format remain
available.

The component walk uses temporary memory and can delay startup when explicitly
enabled. Leave it off for timing and RSS comparisons. The default execution path
has no mapping sampler, allocation hooks, or object-graph traversal.
